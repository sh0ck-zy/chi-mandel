//! Sparse validation: compare any scientific field against the direct
//! f64 CPU oracle on a subsampled grid.

use crate::escape::escape_time;
use chi_core::{PixelStatus, ResolvedViewport, ScientificField};
use chi_numerics::Complex64;
use serde::{Deserialize, Serialize};

/// Outcome of comparing sampled pixels against the CPU f64 oracle.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MismatchReport {
    pub samples: u32,
    /// Samples whose status classification differs from the oracle.
    pub status_mismatches: u32,
    /// Escaped-in-both samples whose iteration differs by more than 1.
    pub iteration_mismatches: u32,
    /// Maximum |smooth difference| over escaped-in-both samples.
    pub max_smooth_error: f32,
    /// Pixel coordinates of mismatched samples, for diagnostic overlays.
    pub mismatch_points: Vec<(u32, u32)>,
}

impl MismatchReport {
    pub fn status_mismatch_rate(&self) -> f64 {
        if self.samples == 0 {
            return 0.0;
        }
        f64::from(self.status_mismatches) / f64::from(self.samples)
    }

    pub fn iteration_mismatch_rate(&self) -> f64 {
        if self.samples == 0 {
            return 0.0;
        }
        f64::from(self.iteration_mismatches) / f64::from(self.samples)
    }
}

/// Compare `field` against freshly computed f64 escape-time values on a
/// `stride x stride` subgrid. `field` must have been rendered from
/// exactly this viewport and iteration limit.
pub fn compare_sampled(
    field: &ScientificField,
    viewport: &ResolvedViewport,
    stride: u32,
) -> MismatchReport {
    assert_eq!(field.width, viewport.pixel_width);
    assert_eq!(field.height, viewport.pixel_height);
    let stride = stride.max(1);

    let mut report = MismatchReport {
        samples: 0,
        status_mismatches: 0,
        iteration_mismatches: 0,
        max_smooth_error: 0.0,
        mismatch_points: Vec::new(),
    };

    for py in (0..field.height).step_by(stride as usize) {
        for px in (0..field.width).step_by(stride as usize) {
            let (re, im) = viewport.pixel_center(px, py);
            let oracle = escape_time(Complex64::new(re, im), field.max_iterations);
            let actual = field.get(px, py);
            report.samples += 1;

            if actual.status != oracle.status {
                report.status_mismatches += 1;
                report.mismatch_points.push((px, py));
                continue;
            }
            if actual.status == PixelStatus::Escaped {
                if actual.iteration.abs_diff(oracle.iteration) > 1 {
                    report.iteration_mismatches += 1;
                    report.mismatch_points.push((px, py));
                }
                let err = (actual.smooth - oracle.smooth).abs();
                if err.is_finite() && err > report.max_smooth_error {
                    report.max_smooth_error = err;
                }
            }
        }
    }

    report
}

#[cfg(test)]
mod tests {
    use super::*;
    use chi_core::Viewport;

    #[test]
    fn oracle_agrees_with_itself() {
        let v = Viewport::full_set(64, 64).resolve_f64().expect("resolves");
        let field = crate::render_direct_f64(&v, 300);
        let report = compare_sampled(&field, &v, 4);
        assert_eq!(report.status_mismatches, 0);
        assert_eq!(report.iteration_mismatches, 0);
        assert_eq!(report.max_smooth_error, 0.0);
        assert_eq!(report.samples, 256);
    }

    #[test]
    fn detects_a_corrupted_field() {
        let v = Viewport::full_set(32, 32).resolve_f64().expect("resolves");
        let mut field = crate::render_direct_f64(&v, 300);
        // Corrupt one sampled pixel's classification.
        let i = field.index(0, 0);
        field.statuses[i] = match field.statuses[i] {
            PixelStatus::Escaped => PixelStatus::InteriorCandidate,
            _ => PixelStatus::Escaped,
        };
        let report = compare_sampled(&field, &v, 1);
        assert_eq!(report.status_mismatches, 1);
        assert_eq!(report.mismatch_points, vec![(0, 0)]);
    }
}

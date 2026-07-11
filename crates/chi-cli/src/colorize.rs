//! Colorization of scientific fields for image export.
//!
//! Deliberately separate from the scientific buffers (plan §9.2): color
//! is presentation, not data. This module moves to `chi-render` when
//! that crate exists.

use chi_core::{PixelStatus, ScientificField};

/// Map a scientific field to RGB8, row-major, 3 bytes per pixel.
///
/// - Escaped pixels use a smooth cosine palette over the smooth escape
///   value, so bands do not appear at integer iteration boundaries.
/// - Interior candidates are black.
/// - Unresolved pixels are magenta and numerical failures are red, so a
///   policy violation is impossible to miss in exported images.
pub fn colorize_rgb8(field: &ScientificField) -> Vec<u8> {
    let mut out = Vec::with_capacity(field.statuses.len() * 3);
    for i in 0..field.statuses.len() {
        let rgb = match field.statuses[i] {
            PixelStatus::Escaped => cosine_palette(f64::from(field.smooth[i])),
            PixelStatus::InteriorCandidate => [0, 0, 0],
            PixelStatus::Unresolved => [255, 0, 255],
            PixelStatus::NumericalFailure => [255, 0, 0],
        };
        out.extend_from_slice(&rgb);
    }
    out
}

/// Inigo Quilez-style cosine palette driven by log-scaled smooth value.
fn cosine_palette(smooth: f64) -> [u8; 3] {
    let t = (smooth.max(0.0) + 1.0).ln() * 0.35;
    let channel = |offset: f64| -> u8 {
        let v = 0.5 + 0.5 * (std::f64::consts::TAU * (t + offset)).cos();
        (v * 255.0).round().clamp(0.0, 255.0) as u8
    };
    [channel(0.0), channel(0.1), channel(0.2)]
}

#[cfg(test)]
mod tests {
    use super::*;
    use chi_core::PixelResult;

    #[test]
    fn statuses_get_distinct_marker_colors() {
        let mut field = ScientificField::new(4, 1, 10);
        field.set(
            0,
            0,
            PixelResult {
                status: PixelStatus::Escaped,
                iteration: 3,
                smooth: 2.5,
            },
        );
        field.set(
            1,
            0,
            PixelResult {
                status: PixelStatus::InteriorCandidate,
                iteration: 10,
                smooth: 0.0,
            },
        );
        field.set(
            2,
            0,
            PixelResult {
                status: PixelStatus::Unresolved,
                iteration: 0,
                smooth: 0.0,
            },
        );
        field.set(
            3,
            0,
            PixelResult {
                status: PixelStatus::NumericalFailure,
                iteration: 1,
                smooth: 0.0,
            },
        );

        let rgb = colorize_rgb8(&field);
        assert_eq!(rgb.len(), 12);
        assert_eq!(&rgb[3..6], &[0, 0, 0]);
        assert_eq!(&rgb[6..9], &[255, 0, 255]);
        assert_eq!(&rgb[9..12], &[255, 0, 0]);
    }
}

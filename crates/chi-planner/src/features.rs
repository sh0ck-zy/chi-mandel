//! Tile sampling and feature extraction.

use chi_core::{PixelStatus, ResolvedViewport, TileBounds, TileFeatures};
use chi_cpu::escape_time;
use chi_numerics::Complex64;

/// Sample an `n x n` grid of pixels inside the tile with the CPU f64
/// oracle and summarize the results as planner features.
///
/// Sampling cost is part of planner overhead and is measured by the
/// caller; keep `n` small.
pub fn extract_features(
    viewport: &ResolvedViewport,
    bounds: &TileBounds,
    sample_grid: u32,
    max_iterations: u32,
) -> TileFeatures {
    let n = sample_grid.max(2);
    let mut escaped = 0u32;
    let mut interior = 0u32;
    let mut unresolved = 0u32;
    let mut min_iter = u32::MAX;
    let mut max_iter = 0u32;
    let mut sum = 0.0f64;
    let mut sum_sq = 0.0f64;
    let mut classes: Vec<PixelStatus> = Vec::with_capacity((n * n) as usize);

    for sy in 0..n {
        for sx in 0..n {
            // Spread samples across the tile interior, corners included.
            let px = bounds.pixel_x + (sx * (bounds.width - 1)) / (n - 1).max(1);
            let py = bounds.pixel_y + (sy * (bounds.height - 1)) / (n - 1).max(1);
            let (re, im) = viewport.pixel_center(px, py);
            let r = escape_time(Complex64::new(re, im), max_iterations);
            classes.push(r.status);
            match r.status {
                PixelStatus::Escaped => {
                    escaped += 1;
                    min_iter = min_iter.min(r.iteration);
                    max_iter = max_iter.max(r.iteration);
                    let v = f64::from(r.iteration);
                    sum += v;
                    sum_sq += v * v;
                }
                PixelStatus::InteriorCandidate => {
                    interior += 1;
                    min_iter = min_iter.min(r.iteration);
                    max_iter = max_iter.max(r.iteration);
                }
                _ => unresolved += 1,
            }
        }
    }

    let total = f64::from(n * n);
    let variance = if escaped > 1 {
        let mean = sum / f64::from(escaped);
        let var = (sum_sq / f64::from(escaped) - mean * mean).max(0.0);
        // Normalize by the squared mean so the threshold is scale-free.
        if mean > 0.0 {
            (var / (mean * mean)) as f32
        } else {
            0.0
        }
    } else {
        0.0
    };

    // Boundary complexity: fraction of adjacent sample pairs (in the
    // row-major sample grid) whose classification differs.
    let mut transitions = 0u32;
    let mut pairs = 0u32;
    for sy in 0..n {
        for sx in 0..n {
            let i = (sy * n + sx) as usize;
            if sx + 1 < n {
                pairs += 1;
                if classes[i] != classes[i + 1] {
                    transitions += 1;
                }
            }
            if sy + 1 < n {
                pairs += 1;
                if classes[i] != classes[i + n as usize] {
                    transitions += 1;
                }
            }
        }
    }
    let complexity = if pairs > 0 {
        transitions as f32 / pairs as f32
    } else {
        0.0
    };

    TileFeatures {
        zoom_log10: (3.5 / viewport.width).log10(),
        sampled_escape_min: if min_iter == u32::MAX { 0 } else { min_iter },
        sampled_escape_max: max_iter,
        sampled_escape_variance: variance,
        escaped_fraction: (f64::from(escaped) / total) as f32,
        interior_fraction: (f64::from(interior) / total) as f32,
        unresolved_fraction: (f64::from(unresolved) / total) as f32,
        // Real stability scoring arrives with perturbation (Milestone 6).
        perturbation_stability_score: 1.0,
        estimated_boundary_complexity: complexity,
        cache_hit: false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chi_core::Viewport;

    fn viewport_1024() -> ResolvedViewport {
        Viewport::full_set(1024, 1024)
            .resolve_f64()
            .expect("resolves")
    }

    #[test]
    fn interior_tile_is_uniform_interior() {
        let v = viewport_1024();
        // Center of the frame sits inside the main cardioid.
        let bounds = TileBounds {
            pixel_x: 480,
            pixel_y: 480,
            width: 64,
            height: 64,
        };
        let f = extract_features(&v, &bounds, 5, 500);
        assert_eq!(f.interior_fraction, 1.0);
        assert_eq!(f.escaped_fraction, 0.0);
        assert_eq!(f.estimated_boundary_complexity, 0.0);
    }

    #[test]
    fn far_exterior_tile_is_uniform_escaped() {
        let v = viewport_1024();
        let bounds = TileBounds {
            pixel_x: 0,
            pixel_y: 0,
            width: 64,
            height: 64,
        };
        let f = extract_features(&v, &bounds, 5, 500);
        assert_eq!(f.escaped_fraction, 1.0);
        assert!(f.sampled_escape_max <= 3);
    }

    #[test]
    fn boundary_tile_shows_mixed_classes() {
        let v = viewport_1024();
        // The seahorse valley neck near (-0.75, 0.1) crosses this tile.
        let px = ((-0.75 - (-2.25)) / v.dx) as u32;
        let py = ((1.75 - 0.05) / v.dy) as u32;
        let bounds = TileBounds {
            pixel_x: px - 32,
            pixel_y: py - 32,
            width: 64,
            height: 64,
        };
        let f = extract_features(&v, &bounds, 5, 500);
        assert!(f.escaped_fraction > 0.0);
        assert!(f.interior_fraction > 0.0);
        assert!(f.estimated_boundary_complexity > 0.0);
    }
}

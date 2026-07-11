//! Full-frame direct CPU rendering.

use crate::escape::escape_time;
use chi_core::{ResolvedViewport, ScientificField};
use chi_numerics::Complex64;

/// Render every pixel of the viewport by direct `f64` escape-time
/// iteration. Deterministic: identical inputs produce identical buffers.
pub fn render_direct_f64(viewport: &ResolvedViewport, max_iterations: u32) -> ScientificField {
    let mut field =
        ScientificField::new(viewport.pixel_width, viewport.pixel_height, max_iterations);
    for py in 0..viewport.pixel_height {
        for px in 0..viewport.pixel_width {
            let (re, im) = viewport.pixel_center(px, py);
            field.set(px, py, escape_time(Complex64::new(re, im), max_iterations));
        }
    }
    field
}

#[cfg(test)]
mod tests {
    use super::*;
    use chi_core::{PixelStatus, Viewport};

    fn small_full_set(n: u32) -> ScientificField {
        let v = Viewport::full_set(n, n).resolve_f64().expect("resolves");
        render_direct_f64(&v, 500)
    }

    #[test]
    fn render_is_deterministic() {
        assert_eq!(small_full_set(64), small_full_set(64));
    }

    #[test]
    fn full_set_view_contains_both_interior_and_exterior() {
        let field = small_full_set(64);
        assert!(field.status_fraction(PixelStatus::InteriorCandidate) > 0.05);
        assert!(field.status_fraction(PixelStatus::Escaped) > 0.05);
        assert_eq!(field.status_fraction(PixelStatus::Unresolved), 0.0);
        assert_eq!(field.status_fraction(PixelStatus::NumericalFailure), 0.0);
    }

    #[test]
    fn conjugate_symmetry_over_the_real_axis() {
        // The full-set viewport is symmetric about im = 0, so row r and
        // row (h - 1 - r) must be identical: M(c) = M(conj c).
        let field = small_full_set(64);
        for py in 0..32 {
            for px in 0..64 {
                assert_eq!(
                    field.get(px, py),
                    field.get(px, 63 - py),
                    "asymmetry at ({px}, {py})"
                );
            }
        }
    }
}

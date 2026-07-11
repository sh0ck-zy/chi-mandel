//! Direct escape-time evaluation in `f64`.

use chi_core::{PixelResult, PixelStatus};
use chi_numerics::Complex64;

/// Escape radius squared: a point is known to escape once `|z|^2 > 4`.
pub const ESCAPE_RADIUS_SQR: f64 = 4.0;

/// Evaluate one Mandelbrot pixel by direct `f64` iteration.
///
/// Iterates `z_{n+1} = z_n^2 + c` from `z_0 = 0` and reports the first
/// `n >= 1` with `|z_n|^2 > 4`. Reaching `max_iterations` without
/// escaping yields `InteriorCandidate`. Non-finite intermediate values
/// yield `NumericalFailure` rather than a silently wrong color.
///
/// The smooth escape value follows plan §3.3:
/// `nu = n + 1 - log2(ln |z_n|)`.
pub fn escape_time(c: Complex64, max_iterations: u32) -> PixelResult {
    let mut x = 0.0_f64;
    let mut y = 0.0_f64;

    for n in 1..=max_iterations {
        // z_n = z_{n-1}^2 + c, in real components (plan §2).
        let x2 = x * x;
        let y2 = y * y;
        let next_x = x2 - y2 + c.re;
        let next_y = 2.0 * x * y + c.im;
        x = next_x;
        y = next_y;

        let norm_sqr = x * x + y * y;
        if !norm_sqr.is_finite() {
            return PixelResult {
                status: PixelStatus::NumericalFailure,
                iteration: n,
                smooth: 0.0,
            };
        }
        if norm_sqr > ESCAPE_RADIUS_SQR {
            return PixelResult {
                status: PixelStatus::Escaped,
                iteration: n,
                smooth: smooth_escape(n, norm_sqr),
            };
        }
    }

    PixelResult {
        status: PixelStatus::InteriorCandidate,
        iteration: max_iterations,
        smooth: 0.0,
    }
}

/// Smooth escape value `nu = n + 1 - log2(ln |z_n|)` computed from the
/// squared magnitude at escape (`ln |z| = ln(|z|^2) / 2`).
fn smooth_escape(n: u32, norm_sqr_at_escape: f64) -> f32 {
    let ln_mag = 0.5 * norm_sqr_at_escape.ln();
    (f64::from(n) + 1.0 - ln_mag.ln() / std::f64::consts::LN_2) as f32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn origin_is_interior() {
        let r = escape_time(Complex64::ZERO, 1000);
        assert_eq!(r.status, PixelStatus::InteriorCandidate);
        assert_eq!(r.iteration, 1000);
    }

    #[test]
    fn minus_one_is_interior() {
        // c = -1 is in the period-2 bulb: orbit alternates 0, -1, 0, -1...
        let r = escape_time(Complex64::new(-1.0, 0.0), 10_000);
        assert_eq!(r.status, PixelStatus::InteriorCandidate);
    }

    #[test]
    fn known_escaping_points() {
        // c = 1: orbit 0, 1, 2, 5 -> |z_3|^2 = 25 > 4, escapes at n = 3.
        let r = escape_time(Complex64::new(1.0, 0.0), 1000);
        assert_eq!(r.status, PixelStatus::Escaped);
        assert_eq!(r.iteration, 3);

        // Far outside: |c| > 2 escapes on the first iteration (z_1 = c).
        let r = escape_time(Complex64::new(2.5, 2.5), 1000);
        assert_eq!(r.status, PixelStatus::Escaped);
        assert_eq!(r.iteration, 1);
    }

    #[test]
    fn smooth_value_is_finite_and_near_iteration_count() {
        // Orbit of 0.5 + 0.5i: |z|^2 first exceeds 4 at n = 5.
        let r = escape_time(Complex64::new(0.5, 0.5), 1000);
        assert_eq!(r.status, PixelStatus::Escaped);
        assert_eq!(r.iteration, 5);
        assert!(r.smooth.is_finite());
        // nu should live within a couple of units of the integer count.
        assert!((r.smooth - r.iteration as f32).abs() < 2.0);
    }

    #[test]
    fn conjugate_points_agree() {
        // M(c) = M(conj c): identical iteration counts and smooth values.
        for &(re, im) in &[(0.3, 0.5), (-0.7, 0.3), (-0.1, 0.8), (0.25, 0.6)] {
            let a = escape_time(Complex64::new(re, im), 2000);
            let b = escape_time(Complex64::new(re, -im), 2000);
            assert_eq!(a, b, "conjugate mismatch at ({re}, {im})");
        }
    }
}

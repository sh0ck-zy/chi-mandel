//! Arbitrary-precision escape-time evaluation and the convergence-
//! validated oracle (plan §7.3).

use chi_core::{PixelResult, PixelStatus, Viewport};
use chi_numerics::big::BigComplex;
use chi_numerics::{estimate_precision_bits, parse_decimal, PrecisionGuard};
use rug::Float;

/// Evaluate one Mandelbrot pixel at explicit arbitrary precision.
///
/// Same contract as [`crate::escape_time`], computed with `rug::Float`
/// at the precision carried by `c`. The smooth value is derived from
/// the squared magnitude at escape, converted to `f64` at the end.
pub fn escape_time_big(c: &BigComplex, max_iterations: u32) -> PixelResult {
    let prec = c.precision_bits();
    let mut x = Float::with_val(prec, 0);
    let mut y = Float::with_val(prec, 0);
    let mut x2 = Float::with_val(prec, 0);
    let mut y2 = Float::with_val(prec, 0);

    for n in 1..=max_iterations {
        // y = 2xy + c_im; x = x^2 - y^2 + c_re, reusing buffers.
        y *= &x;
        y *= 2;
        y += &c.im;
        x.assign_from(&x2);
        x -= &y2;
        x += &c.re;

        x2.assign_square_of(&x);
        y2.assign_square_of(&y);

        let norm_sqr = Float::with_val(prec, &x2 + &y2);
        if !norm_sqr.is_finite() {
            return PixelResult {
                status: PixelStatus::NumericalFailure,
                iteration: n,
                smooth: 0.0,
            };
        }
        if norm_sqr > 4 {
            let norm_sqr_f64 = norm_sqr.to_f64();
            return PixelResult {
                status: PixelStatus::Escaped,
                iteration: n,
                smooth: smooth_escape(n, norm_sqr_f64),
            };
        }
    }

    PixelResult {
        status: PixelStatus::InteriorCandidate,
        iteration: max_iterations,
        smooth: 0.0,
    }
}

/// nu = n + 1 - log2(ln |z_n|); duplicated from the f64 path on purpose
/// so each backend is self-contained and testable against the other.
fn smooth_escape(n: u32, norm_sqr_at_escape: f64) -> f32 {
    let ln_mag = 0.5 * norm_sqr_at_escape.ln();
    (f64::from(n) + 1.0 - ln_mag.ln() / std::f64::consts::LN_2) as f32
}

trait AssignHelpers {
    fn assign_from(&mut self, other: &Float);
    fn assign_square_of(&mut self, other: &Float);
}

impl AssignHelpers for Float {
    fn assign_from(&mut self, other: &Float) {
        use rug::Assign;
        self.assign(other);
    }
    fn assign_square_of(&mut self, other: &Float) {
        use rug::Assign;
        self.assign(other * other);
    }
}

/// Result of a convergence-validated oracle evaluation.
#[derive(Debug, Clone, PartialEq)]
pub struct OracleResult {
    pub result: PixelResult,
    /// Precision at which two consecutive evaluations agreed.
    pub converged_at_bits: u32,
    /// Total escape-time evaluations performed.
    pub evaluations: u32,
}

#[derive(Debug, thiserror::Error, PartialEq)]
pub enum OracleError {
    #[error("coordinate parse: {0}")]
    Parse(#[from] chi_numerics::CoordinateParseError),
    #[error("no convergence by {max_bits} bits (last iterations {a} vs {b})")]
    NoConvergence { max_bits: u32, a: u32, b: u32 },
}

/// Evaluate a pixel from decimal-string coordinates, doubling precision
/// until two consecutive precisions agree on status and iteration
/// (plan §7.3). Deterministic: same inputs always take the same path.
pub fn oracle_escape(
    center_re: &str,
    center_im: &str,
    max_iterations: u32,
    initial_bits: u32,
    max_bits: u32,
) -> Result<OracleResult, OracleError> {
    let mut bits = initial_bits.max(16);
    let mut previous: Option<PixelResult> = None;
    let mut evaluations = 0u32;
    let mut last_pair = (0u32, 0u32);

    while bits <= max_bits {
        let c = BigComplex::parse(center_re, center_im, bits)?;
        let result = escape_time_big(&c, max_iterations);
        evaluations += 1;

        if let Some(prev) = previous {
            last_pair = (prev.iteration, result.iteration);
            if prev.status == result.status && prev.iteration == result.iteration {
                return Ok(OracleResult {
                    result,
                    converged_at_bits: bits,
                    evaluations,
                });
            }
        }
        previous = Some(result);
        bits = bits.saturating_mul(2);
    }

    Err(OracleError::NoConvergence {
        max_bits,
        a: last_pair.0,
        b: last_pair.1,
    })
}

/// Deep-zoom pixel mapping without `f64` loss: parse the viewport's
/// decimal strings at `precision_bits` and return the center coordinate
/// of pixel `(px, py)`.
pub fn big_pixel_center(
    viewport: &Viewport,
    px: u32,
    py: u32,
    precision_bits: u32,
) -> Result<BigComplex, chi_numerics::CoordinateParseError> {
    let center_re = parse_decimal(&viewport.center_re, precision_bits)?;
    let center_im = parse_decimal(&viewport.center_im, precision_bits)?;
    let width = parse_decimal(&viewport.width, precision_bits)?;

    let pw = Float::with_val(precision_bits, viewport.pixel_width);
    let ph = Float::with_val(precision_bits, viewport.pixel_height);
    let dx = Float::with_val(precision_bits, &width / &pw);
    // Square pixels: dy == dx (height = width * ph / pw).
    let half_w = Float::with_val(precision_bits, &pw / 2);
    let half_h = Float::with_val(precision_bits, &ph / 2);

    let off_x = Float::with_val(precision_bits, px) + 0.5_f64 - half_w;
    let off_y = Float::with_val(precision_bits, py) + 0.5_f64 - half_h;

    let re = Float::with_val(precision_bits, &center_re + &(off_x * &dx));
    let im = Float::with_val(precision_bits, &center_im - &(off_y * &dx));
    Ok(BigComplex { re, im })
}

/// Recommended precision for a viewport, from its decimal-string width.
pub fn viewport_precision_bits(viewport: &Viewport, guard: &PrecisionGuard) -> u32 {
    // Only the magnitude of the pixel scale matters; f64 parse of the
    // width cannot underflow until ~1e-308, far past MVP depths, and
    // the estimator clamps anyway.
    let width: f64 = viewport.width.trim().parse().unwrap_or(f64::MIN_POSITIVE);
    let scale = width / f64::from(viewport.pixel_width.max(1));
    estimate_precision_bits(scale, guard)
}

#[cfg(test)]
mod tests {
    use super::*;
    use chi_numerics::Complex64;

    #[test]
    fn big_agrees_with_f64_on_shallow_points() {
        for &(re, im) in &[
            (0.5, 0.5),
            (1.0, 0.0),
            (-1.0, 0.0),
            (0.25, 0.55),
            (-0.7, 0.3),
        ] {
            let big = BigComplex::parse(&re.to_string(), &im.to_string(), 128).expect("parses");
            let a = escape_time_big(&big, 2000);
            let b = crate::escape_time(Complex64::new(re, im), 2000);
            assert_eq!(a.status, b.status, "status mismatch at ({re}, {im})");
            assert_eq!(
                a.iteration, b.iteration,
                "iteration mismatch at ({re}, {im})"
            );
            assert!(
                (a.smooth - b.smooth).abs() < 1e-3,
                "smooth mismatch at ({re}, {im}): {} vs {}",
                a.smooth,
                b.smooth
            );
        }
    }

    #[test]
    fn precision_increase_is_deterministic() {
        let c = BigComplex::parse("-0.7436438870371587", "0.1318259042053325", 96).expect("parses");
        let a = escape_time_big(&c, 5000);
        let b = escape_time_big(&c, 5000);
        assert_eq!(a, b);
    }

    #[test]
    fn oracle_converges_on_boundary_point() {
        let r = oracle_escape(
            "-0.743643887037158704752191506012",
            "0.131825904205332516425431533983",
            20_000,
            64,
            4096,
        )
        .expect("oracle converges");
        assert!(r.converged_at_bits >= 128);
        assert!(r.evaluations >= 2);
        // Deterministic: same call, same convergence path.
        let r2 = oracle_escape(
            "-0.743643887037158704752191506012",
            "0.131825904205332516425431533983",
            20_000,
            64,
            4096,
        )
        .expect("oracle converges");
        assert_eq!(r, r2);
    }

    #[test]
    fn big_pixel_center_matches_f64_on_shallow_viewport() {
        let viewport = Viewport::full_set(256, 256);
        let resolved = viewport.resolve_f64().expect("resolves");
        let big = big_pixel_center(&viewport, 17, 200, 128).expect("maps");
        let (re, im) = resolved.pixel_center(17, 200);
        assert!((big.re.to_f64() - re).abs() < 1e-12);
        assert!((big.im.to_f64() - im).abs() < 1e-12);
    }

    #[test]
    fn big_pixel_center_distinguishes_pixels_beyond_f64() {
        // Width 1e-20 over 1000 px: adjacent pixels differ at 1e-23,
        // far below f64's resolution near 0.25.
        let viewport = Viewport {
            center_re: "0.25000000000000000000001".into(),
            center_im: "0".into(),
            width: "0.00000000000000000001".into(),
            pixel_width: 1000,
            pixel_height: 1000,
        };
        let bits = viewport_precision_bits(&viewport, &PrecisionGuard::default());
        assert!(bits >= 128, "estimator gave {bits} bits");
        let a = big_pixel_center(&viewport, 500, 500, bits).expect("maps");
        let b = big_pixel_center(&viewport, 501, 500, bits).expect("maps");
        assert_ne!(a.re, b.re, "adjacent deep pixels must differ");
        // f64 collapses them.
        assert_eq!(a.re.to_f64(), b.re.to_f64());
    }
}

//! Reference orbit computation.

use chi_numerics::big::BigComplex;
use chi_numerics::CoordinateParseError;
use rug::Float;
use serde::{Deserialize, Serialize};
use std::time::Instant;

/// Bump when the orbit computation changes in any observable way; part
/// of every cache key so stale entries can never be served.
pub const ORBIT_FORMULA_VERSION: u32 = 1;

#[derive(Debug, thiserror::Error, PartialEq)]
pub enum OrbitError {
    #[error("reference coordinate: {0}")]
    Parse(#[from] CoordinateParseError),
}

/// A computed reference orbit: `Z_0 = 0`, `Z_{n+1} = Z_n^2 + C`, with
/// each `Z_n` downcast to `f64` for upload. The high-precision state
/// only lives during computation.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ReferenceOrbit {
    /// Persisted decimal-string coordinates of the reference point `C`.
    pub center_re: String,
    pub center_im: String,
    pub precision_bits: u32,
    /// Iteration budget the orbit was computed under.
    pub max_iterations: u32,
    /// `orbit[n]` is `Z_n` in `f64`; `orbit[0]` is always `(0, 0)`.
    pub orbit: Vec<(f64, f64)>,
    /// First `n` with `|Z_n|^2 > 4`, if the reference itself escapes.
    /// The orbit vector ends at that entry.
    pub escaped_at: Option<u32>,
}

/// Timing and size telemetry for one orbit computation, reported
/// separately from render timing (Milestone 5 acceptance).
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct ReferenceTiming {
    pub compute_ms: f64,
    pub orbit_len: u32,
    pub precision_bits: u32,
}

impl ReferenceOrbit {
    /// Orbit as `f32` pairs for the GPU perturbation kernel.
    pub fn as_f32_pairs(&self) -> Vec<[f32; 2]> {
        self.orbit
            .iter()
            .map(|&(re, im)| [re as f32, im as f32])
            .collect()
    }

    pub fn len(&self) -> u32 {
        self.orbit.len() as u32
    }

    pub fn is_empty(&self) -> bool {
        self.orbit.is_empty()
    }
}

/// Compute a reference orbit at explicit precision.
///
/// Deterministic: identical inputs produce identical orbits, including
/// the stored `f64` downcasts.
pub fn compute_reference(
    center_re: &str,
    center_im: &str,
    precision_bits: u32,
    max_iterations: u32,
) -> Result<(ReferenceOrbit, ReferenceTiming), OrbitError> {
    let start = Instant::now();
    let c = BigComplex::parse(center_re, center_im, precision_bits)?;

    let mut x = Float::with_val(precision_bits, 0);
    let mut y = Float::with_val(precision_bits, 0);
    let mut orbit: Vec<(f64, f64)> = Vec::with_capacity(max_iterations as usize + 1);
    orbit.push((0.0, 0.0));
    let mut escaped_at = None;

    for n in 1..=max_iterations {
        // Z_{n+1} = Z_n^2 + C in components, reusing buffers.
        let x2 = Float::with_val(precision_bits, &x * &x);
        let y2 = Float::with_val(precision_bits, &y * &y);
        let xy = Float::with_val(precision_bits, &x * &y);
        x = Float::with_val(precision_bits, &x2 - &y2) + &c.re;
        y = Float::with_val(precision_bits, &xy * 2) + &c.im;

        orbit.push((x.to_f64(), y.to_f64()));

        let norm_sqr =
            Float::with_val(precision_bits, &x * &x) + Float::with_val(precision_bits, &y * &y);
        if norm_sqr > 4 {
            escaped_at = Some(n);
            break;
        }
    }

    let reference = ReferenceOrbit {
        center_re: center_re.trim().to_owned(),
        center_im: center_im.trim().to_owned(),
        precision_bits,
        max_iterations,
        orbit,
        escaped_at,
    };
    let timing = ReferenceTiming {
        compute_ms: start.elapsed().as_secs_f64() * 1e3,
        orbit_len: reference.len(),
        precision_bits,
    };
    Ok((reference, timing))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn orbit_of_origin_is_all_zeros() {
        let (orbit, timing) = compute_reference("0", "0", 128, 100).expect("computes");
        assert_eq!(orbit.escaped_at, None);
        assert_eq!(orbit.len(), 101);
        assert!(orbit.orbit.iter().all(|&(re, im)| re == 0.0 && im == 0.0));
        assert!(timing.compute_ms >= 0.0);
        assert_eq!(timing.orbit_len, 101);
    }

    #[test]
    fn orbit_of_minus_one_alternates() {
        let (orbit, _) = compute_reference("-1", "0", 128, 10).expect("computes");
        assert_eq!(orbit.escaped_at, None);
        for (n, &(re, im)) in orbit.orbit.iter().enumerate() {
            let expected = if n % 2 == 0 { 0.0 } else { -1.0 };
            assert_eq!((re, im), (expected, 0.0), "at n={n}");
        }
    }

    #[test]
    fn escaping_reference_stops_early() {
        // c = 1: Z = 0, 1, 2, 5 -> |Z_3|^2 = 25 > 4.
        let (orbit, _) = compute_reference("1", "0", 128, 100).expect("computes");
        assert_eq!(orbit.escaped_at, Some(3));
        assert_eq!(
            orbit.orbit,
            vec![(0.0, 0.0), (1.0, 0.0), (2.0, 0.0), (5.0, 0.0)]
        );
    }

    #[test]
    fn orbits_are_reproducible() {
        let a = compute_reference(
            "-0.74364388703715870475219150601204828404",
            "0.13182590420533251642543153398306528294",
            256,
            5000,
        )
        .expect("computes")
        .0;
        let b = compute_reference(
            "-0.74364388703715870475219150601204828404",
            "0.13182590420533251642543153398306528294",
            256,
            5000,
        )
        .expect("computes")
        .0;
        assert_eq!(a, b);
    }

    #[test]
    fn f32_upload_matches_orbit() {
        let (orbit, _) = compute_reference("-1", "0", 96, 6).expect("computes");
        let pairs = orbit.as_f32_pairs();
        assert_eq!(pairs.len(), orbit.orbit.len());
        assert_eq!(pairs[1], [-1.0, 0.0]);
    }
}

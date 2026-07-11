//! Coordinate precision estimation (plan §10).

use serde::{Deserialize, Serialize};

/// Guard margins for precision estimation. Provisional values; the
/// convergence validator is the backstop when they prove too tight.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PrecisionGuard {
    pub guard_decimal_digits: f64,
    pub guard_bits: u32,
    /// Never estimate below this many bits.
    pub min_bits: u32,
    /// Hard ceiling to keep runaway estimates bounded.
    pub max_bits: u32,
}

impl Default for PrecisionGuard {
    fn default() -> Self {
        Self {
            guard_decimal_digits: 16.0,
            guard_bits: 32,
            min_bits: 64,
            max_bits: 16_384,
        }
    }
}

/// Estimate the working precision in bits for a given pixel scale
/// (complex units per pixel):
///
/// p_decimal ~= -log10(pixel_scale) + g,   p_bits = ceil(p_decimal * log2(10)) + g_b
pub fn estimate_precision_bits(pixel_scale: f64, guard: &PrecisionGuard) -> u32 {
    let p_decimal = (-pixel_scale.log10()).max(0.0) + guard.guard_decimal_digits;
    let bits = (p_decimal * std::f64::consts::LOG2_10).ceil() as u32 + guard.guard_bits;
    bits.clamp(guard.min_bits, guard.max_bits)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deeper_zoom_needs_more_bits() {
        let g = PrecisionGuard::default();
        let shallow = estimate_precision_bits(1e-3, &g);
        let moderate = estimate_precision_bits(1e-9, &g);
        let deep = estimate_precision_bits(1e-17, &g);
        let extreme = estimate_precision_bits(1e-40, &g);
        assert!(shallow < moderate);
        assert!(moderate < deep);
        assert!(deep < extreme);
    }

    #[test]
    fn known_scale_gives_expected_magnitude() {
        let g = PrecisionGuard::default();
        // pixel scale 1e-17: ~17 digits + 16 guard = 33 digits
        // -> ceil(33 * 3.32) = 110 bits + 32 guard = 142.
        assert_eq!(estimate_precision_bits(1e-17, &g), 142);
    }

    #[test]
    fn estimates_are_clamped() {
        let g = PrecisionGuard::default();
        assert_eq!(estimate_precision_bits(1.0, &g), 86.max(g.min_bits));
        assert_eq!(estimate_precision_bits(1e-300, &g), 1082);
        let tight = PrecisionGuard { max_bits: 256, ..g };
        assert_eq!(estimate_precision_bits(1e-300, &tight), 256);
    }
}

//! Arbitrary-precision complex values backed by `rug` (GMP/MPFR).
//!
//! Precision in bits is explicit at construction (plan §5.2). Decimal
//! strings are the persisted source of truth; parsing them at a chosen
//! precision is the only entry point, so no `f64` round trip can leak in.

use crate::CoordinateParseError;
use rug::ops::CompleteRound;
use rug::Float;

/// A complex number with explicit arbitrary precision.
#[derive(Debug, Clone, PartialEq)]
pub struct BigComplex {
    pub re: Float,
    pub im: Float,
}

impl BigComplex {
    /// Parse decimal-string coordinates at `precision_bits`.
    pub fn parse(re: &str, im: &str, precision_bits: u32) -> Result<Self, CoordinateParseError> {
        Ok(Self {
            re: parse_decimal(re, precision_bits)?,
            im: parse_decimal(im, precision_bits)?,
        })
    }

    pub fn precision_bits(&self) -> u32 {
        self.re.prec()
    }
}

/// Parse one decimal-string coordinate into a `Float` at the given
/// precision. Rejects empty strings, garbage, and non-finite values.
pub fn parse_decimal(s: &str, precision_bits: u32) -> Result<Float, CoordinateParseError> {
    let trimmed = s.trim();
    if trimmed.is_empty() {
        return Err(CoordinateParseError::Empty);
    }
    let incomplete =
        Float::parse(trimmed).map_err(|_| CoordinateParseError::Invalid(trimmed.to_owned()))?;
    let value = incomplete.complete(precision_bits);
    if !value.is_finite() {
        return Err(CoordinateParseError::NotFinite(trimmed.to_owned()));
    }
    Ok(value)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_deep_coordinate_beyond_f64() {
        // 40 significant digits: f64 keeps ~15.9; 200 bits keep ~60.
        let s = "-0.7436438870371587047521915060120482840465";
        let big = parse_decimal(s, 200).expect("parses");
        let back = big.to_string_radix(10, Some(45));
        // Every original digit must survive the round trip.
        // Compare significant digits only (formatting may use exponent
        // notation, which drops the leading integer-part zero).
        let digits = |v: &str| -> String {
            v.chars()
                .filter(|c| c.is_ascii_digit())
                .skip_while(|c| *c == '0')
                .collect()
        };
        let expected = digits(s);
        let actual = digits(&back);
        assert!(
            actual.starts_with(&expected[..40.min(expected.len())]),
            "expected prefix {expected}, got {actual}"
        );
    }

    #[test]
    fn f64_parse_would_lose_those_digits() {
        let s = "-0.7436438870371587047521915060120482840465";
        let lossy: f64 = s.parse().expect("parses as f64");
        let big = parse_decimal(s, 200).expect("parses as big");
        let big_from_f64 = Float::with_val(200, lossy);
        assert_ne!(big, big_from_f64, "f64 must be lossy for 40 digits");
    }

    #[test]
    fn precision_is_explicit_and_deterministic() {
        let a = parse_decimal("0.1", 128).expect("parses");
        let b = parse_decimal("0.1", 128).expect("parses");
        assert_eq!(a, b);
        assert_eq!(a.prec(), 128);
        let c = BigComplex::parse("0.1", "-0.25", 96).expect("parses");
        assert_eq!(c.precision_bits(), 96);
    }

    #[test]
    fn rejects_bad_input() {
        assert!(parse_decimal("", 64).is_err());
        assert!(parse_decimal("zork", 64).is_err());
        assert!(parse_decimal("inf", 64).is_err());
    }
}

//! Numeric types for Ç-Mandel.
//!
//! Owns `Complex64` and coordinate parsing. `BigComplex` (rug) and
//! precision estimation arrive in Milestone 4.

pub mod big;
mod complex64;
pub mod precision;

pub use big::{parse_decimal, BigComplex};
pub use complex64::Complex64;
pub use precision::{estimate_precision_bits, PrecisionGuard};

/// Error parsing a decimal-string coordinate.
#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum CoordinateParseError {
    #[error("empty coordinate string")]
    Empty,
    #[error("invalid decimal coordinate {0:?}")]
    Invalid(String),
    #[error("coordinate {0:?} is not finite in f64")]
    NotFinite(String),
}

/// Parse a decimal-string coordinate into `f64`.
///
/// Deep coordinates are persisted as decimal strings; this lossy view is
/// only valid while the pixel scale is representable in `f64`. The
/// arbitrary-precision path (Milestone 4) parses the same strings without
/// loss.
pub fn parse_coordinate_f64(s: &str) -> Result<f64, CoordinateParseError> {
    let trimmed = s.trim();
    if trimmed.is_empty() {
        return Err(CoordinateParseError::Empty);
    }
    let value: f64 = trimmed
        .parse()
        .map_err(|_| CoordinateParseError::Invalid(trimmed.to_owned()))?;
    if !value.is_finite() {
        return Err(CoordinateParseError::NotFinite(trimmed.to_owned()));
    }
    Ok(value)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_plain_decimals() {
        assert_eq!(parse_coordinate_f64("-0.75"), Ok(-0.75));
        assert_eq!(parse_coordinate_f64(" 2.0 "), Ok(2.0));
    }

    #[test]
    fn rejects_empty_and_garbage() {
        assert_eq!(parse_coordinate_f64(""), Err(CoordinateParseError::Empty));
        assert!(matches!(
            parse_coordinate_f64("abc"),
            Err(CoordinateParseError::Invalid(_))
        ));
        assert!(matches!(
            parse_coordinate_f64("inf"),
            Err(CoordinateParseError::NotFinite(_))
        ));
    }
}

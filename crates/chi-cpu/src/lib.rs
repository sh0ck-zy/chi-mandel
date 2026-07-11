//! CPU compute backends for Ç-Mandel.
//!
//! This crate will own the direct `f64` baseline renderer, the
//! arbitrary-precision oracle, sparse validation, and CPU fallback.
//!
//! Milestone 0 intentionally contains no Mandelbrot mathematics.

pub use chi_core::MOTTO;

#[cfg(test)]
mod tests {
    #[test]
    fn links_against_core() {
        assert!(!super::MOTTO.is_empty());
    }
}

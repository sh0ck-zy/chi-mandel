//! Domain types for the Ç-Mandel adaptive renderer.
//!
//! This crate owns viewport, render request, tile identifiers, pixel
//! results, quality targets, and error states. It must not depend on the
//! UI, on wgpu, or on arbitrary-precision implementation details.
//!
//! Milestone 0 intentionally contains no Mandelbrot mathematics.

/// The project motto, displayed by every user-facing surface.
pub const MOTTO: &str = "Never compute more Mandelbrot than the observation requires.";

/// The milestone currently being implemented, per `PROJECT_PLAN.md`.
pub const CURRENT_MILESTONE: &str = "Milestone 0: repository and setup";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn motto_is_stable() {
        assert!(MOTTO.contains("Mandelbrot"));
    }

    #[test]
    fn milestone_is_declared() {
        assert!(CURRENT_MILESTONE.starts_with("Milestone"));
    }
}

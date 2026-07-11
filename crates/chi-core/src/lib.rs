//! Domain types for the Ç-Mandel adaptive renderer.
//!
//! This crate owns viewport, render request, tile identifiers, pixel
//! results, quality targets, and error states. It must not depend on the
//! UI, on wgpu, or on arbitrary-precision implementation details.

pub mod field;
pub mod request;
pub mod tile;
pub mod viewport;

pub use field::{PixelResult, PixelStatus, ScientificField};
pub use request::{IterationPolicy, QualityTarget, RenderMode, RenderRequest};
pub use tile::{
    ComputeStrategy, ConfidenceLevel, DeltaNumericMode, ErrorEstimate, PlannerReason, ReasonCode,
    ReferenceId, TileBounds, TileDescriptor, TileFeatures, TileId, TilePlan,
};
pub use viewport::{ResolvedViewport, Viewport, ViewportError};

/// The project motto, displayed by every user-facing surface.
pub const MOTTO: &str = "Never compute more Mandelbrot than the observation requires.";

/// The milestone currently being implemented, per `PROJECT_PLAN.md`.
pub const CURRENT_MILESTONE: &str = "Milestone 3: tile system and deterministic planner";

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

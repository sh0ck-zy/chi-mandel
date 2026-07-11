//! Tile identifiers, bounds, features, strategies, and plans.

use crate::field::PixelStatus;
use serde::{Deserialize, Serialize};

/// Identifies a tile at a subdivision level. Level 0 is the base grid;
/// each level halves the tile edge.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct TileId {
    pub level: u8,
    pub x: u32,
    pub y: u32,
}

/// Pixel-space bounds of a tile within a frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct TileBounds {
    pub pixel_x: u32,
    pub pixel_y: u32,
    pub width: u32,
    pub height: u32,
}

impl TileBounds {
    pub fn pixel_count(&self) -> u64 {
        u64::from(self.width) * u64::from(self.height)
    }
}

/// A tile scheduled for planning: identity plus geometry.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct TileDescriptor {
    pub id: TileId,
    pub bounds: TileBounds,
}

/// Features extracted from sparse tile samples, input to the planner.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct TileFeatures {
    pub zoom_log10: f64,
    pub sampled_escape_min: u32,
    pub sampled_escape_max: u32,
    pub sampled_escape_variance: f32,
    pub escaped_fraction: f32,
    pub interior_fraction: f32,
    pub unresolved_fraction: f32,
    pub perturbation_stability_score: f32,
    pub estimated_boundary_complexity: f32,
    pub cache_hit: bool,
}

/// Placeholder until Milestone 5 introduces real reference orbits.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ReferenceId(pub u32);

/// Numeric representation for perturbation deltas (Milestone 6).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DeltaNumericMode {
    F32,
    F64,
}

/// How a tile's pixels get computed (plan §5.8).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ComputeStrategy {
    CpuF64Direct,
    GpuF32Direct,
    CpuBigDirect {
        precision_bits: u32,
    },
    GpuPerturbation {
        reference_id: ReferenceId,
        numeric_mode: DeltaNumericMode,
    },
    /// Fill the tile with a single classified status from uniform
    /// samples; cheap but only Heuristic confidence until validated.
    ClassifyUniform {
        status: PixelStatus,
    },
    Subdivide,
    ReuseCache,
}

impl ComputeStrategy {
    /// Short stable name for telemetry and overlays.
    pub fn name(&self) -> &'static str {
        match self {
            Self::CpuF64Direct => "cpu_f64",
            Self::GpuF32Direct => "gpu_f32",
            Self::CpuBigDirect { .. } => "cpu_big",
            Self::GpuPerturbation { .. } => "gpu_pert",
            Self::ClassifyUniform { .. } => "classify",
            Self::Subdivide => "subdivide",
            Self::ReuseCache => "cache",
        }
    }
}

/// Confidence attached to a tile's result (plan §7.2).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ConfidenceLevel {
    Preview,
    Heuristic,
    CrossChecked,
    VerifiedSamples,
}

/// Predicted error state for a planned tile.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ErrorEstimate {
    pub unresolved_fraction: f32,
    pub sampled_mismatch_fraction: f32,
    pub max_sampled_smooth_error: f32,
    pub confidence: ConfidenceLevel,
}

impl ErrorEstimate {
    pub fn unknown(confidence: ConfidenceLevel) -> Self {
        Self {
            unresolved_fraction: 0.0,
            sampled_mismatch_fraction: 0.0,
            max_sampled_smooth_error: 0.0,
            confidence,
        }
    }
}

/// Why the planner chose a strategy. Every decision must be inspectable
/// (plan §5.9): a stable machine code plus a human-readable detail.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlannerReason {
    pub code: ReasonCode,
    pub detail: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReasonCode {
    FixedBaseline,
    CacheValid,
    UniformInterior,
    UniformExterior,
    ShallowZoomGpu,
    BoundaryComplexSubdivide,
    MaxDepthFallback,
    ValidationFallback,
    DeepZoomBigFloat,
    ModerateDeepPerturbation,
}

/// The planner's decision for one tile.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TilePlan {
    pub tile: TileId,
    pub bounds: TileBounds,
    pub strategy: ComputeStrategy,
    pub max_iterations: u32,
    pub refinement_level: u8,
    pub expected_error: ErrorEstimate,
    pub reason: PlannerReason,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strategy_names_are_stable() {
        assert_eq!(ComputeStrategy::GpuF32Direct.name(), "gpu_f32");
        assert_eq!(ComputeStrategy::Subdivide.name(), "subdivide");
        assert_eq!(
            ComputeStrategy::ClassifyUniform {
                status: PixelStatus::InteriorCandidate
            }
            .name(),
            "classify"
        );
    }

    #[test]
    fn tile_plan_round_trips_through_json() {
        let plan = TilePlan {
            tile: TileId {
                level: 1,
                x: 3,
                y: 2,
            },
            bounds: TileBounds {
                pixel_x: 96,
                pixel_y: 64,
                width: 32,
                height: 32,
            },
            strategy: ComputeStrategy::GpuF32Direct,
            max_iterations: 1500,
            refinement_level: 1,
            expected_error: ErrorEstimate::unknown(ConfidenceLevel::Heuristic),
            reason: PlannerReason {
                code: ReasonCode::ShallowZoomGpu,
                detail: "zoom 10^0.4 within f32 range".to_owned(),
            },
        };
        let json = serde_json::to_string(&plan).expect("serializes");
        let back: TilePlan = serde_json::from_str(&json).expect("deserializes");
        assert_eq!(back, plan);
    }
}

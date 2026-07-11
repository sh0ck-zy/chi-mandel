//! Strategy selection: fixed baseline (V0) and deterministic rules (V1).

use crate::config::PlannerConfig;
use crate::features::extract_features;
use crate::grid::{base_grid, subdivide};
use chi_core::{
    ComputeStrategy, ConfidenceLevel, ErrorEstimate, PixelStatus, PlannerReason, ReasonCode,
    ResolvedViewport, TileDescriptor, TileFeatures, TilePlan,
};
use serde::{Deserialize, Serialize};
use std::time::Instant;

/// A planner decides one tile at a time from its features.
pub trait TilePlanner {
    fn name(&self) -> &'static str;

    fn plan_tile(
        &self,
        viewport: &ResolvedViewport,
        descriptor: &TileDescriptor,
        features: &TileFeatures,
        max_iterations: u32,
    ) -> TilePlan;
}

/// Planner V0: one fixed strategy for every tile. Exists for baselines.
pub struct FixedPlannerV0 {
    pub strategy: ComputeStrategy,
}

impl TilePlanner for FixedPlannerV0 {
    fn name(&self) -> &'static str {
        "fixed-v0"
    }

    fn plan_tile(
        &self,
        _viewport: &ResolvedViewport,
        descriptor: &TileDescriptor,
        _features: &TileFeatures,
        max_iterations: u32,
    ) -> TilePlan {
        TilePlan {
            tile: descriptor.id,
            bounds: descriptor.bounds,
            strategy: self.strategy,
            max_iterations,
            refinement_level: descriptor.id.level,
            expected_error: ErrorEstimate::unknown(ConfidenceLevel::Heuristic),
            reason: PlannerReason {
                code: ReasonCode::FixedBaseline,
                detail: format!("fixed baseline strategy {}", self.strategy.name()),
            },
        }
    }
}

/// Planner V1: deterministic rules over tile features (plan §8.2).
pub struct RulesPlannerV1 {
    pub config: PlannerConfig,
}

impl TilePlanner for RulesPlannerV1 {
    fn name(&self) -> &'static str {
        "rules-v1"
    }

    fn plan_tile(
        &self,
        viewport: &ResolvedViewport,
        descriptor: &TileDescriptor,
        features: &TileFeatures,
        max_iterations: u32,
    ) -> TilePlan {
        let cfg = &self.config;
        let min_edge = descriptor.bounds.width.min(descriptor.bounds.height);
        let can_subdivide = descriptor.id.level < cfg.max_refinement_depth
            && min_edge / 2 >= cfg.min_tile_size
            && min_edge >= 2;

        let (strategy, code, detail, confidence) = if features.cache_hit {
            (
                ComputeStrategy::ReuseCache,
                ReasonCode::CacheValid,
                "valid cached result for identical observation".to_owned(),
                ConfidenceLevel::CrossChecked,
            )
        } else if viewport.width < cfg.cpu_f64_min_width {
            // Below f64 range the f64-sampled features are meaningless
            // (adjacent pixels collapse), so depth overrides every
            // feature-driven rule. One shared reference orbit at the
            // viewport center plus GPU perturbation replaces per-pixel
            // arbitrary precision; the executor validates samples
            // against the big oracle and falls back per tile.
            (
                ComputeStrategy::GpuPerturbation {
                    reference_id: chi_core::ReferenceId(0),
                    numeric_mode: chi_core::DeltaNumericMode::F32,
                },
                ReasonCode::DeepZoomBigFloat,
                format!(
                    "width {:.2e} below f64 range; perturbation against \
                     center reference orbit",
                    viewport.width
                ),
                ConfidenceLevel::Heuristic,
            )
        } else if features.interior_fraction == 1.0 && features.estimated_boundary_complexity == 0.0
        {
            (
                ComputeStrategy::ClassifyUniform {
                    status: PixelStatus::InteriorCandidate,
                },
                ReasonCode::UniformInterior,
                format!(
                    "all {} samples interior candidates; skip full iteration",
                    cfg.sample_grid * cfg.sample_grid
                ),
                ConfidenceLevel::Heuristic,
            )
        } else if features.escaped_fraction == 1.0
            && features.estimated_boundary_complexity == 0.0
            && features.sampled_escape_variance <= cfg.uniform_variance_threshold
        {
            (
                ComputeStrategy::GpuF32Direct,
                ReasonCode::UniformExterior,
                format!(
                    "uniform fast exterior (max sampled escape {}); cheap on GPU",
                    features.sampled_escape_max
                ),
                ConfidenceLevel::Heuristic,
            )
        } else if features.estimated_boundary_complexity > cfg.subdivide_complexity_threshold
            && can_subdivide
        {
            (
                ComputeStrategy::Subdivide,
                ReasonCode::BoundaryComplexSubdivide,
                format!(
                    "boundary complexity {:.2} > {:.2}; refine locally",
                    features.estimated_boundary_complexity, cfg.subdivide_complexity_threshold
                ),
                ConfidenceLevel::Preview,
            )
        } else if viewport.width >= cfg.gpu_f32_min_width {
            (
                ComputeStrategy::GpuF32Direct,
                ReasonCode::ShallowZoomGpu,
                format!(
                    "viewport width {:.2e} within f32 range (>= {:.0e})",
                    viewport.width, cfg.gpu_f32_min_width
                ),
                ConfidenceLevel::Heuristic,
            )
        } else {
            // Below direct-f32 range but above the arbitrary-precision
            // threshold: perturbation deltas stay accurate where
            // absolute f32 coordinates cannot; the executor validates
            // against the f64 oracle here.
            (
                ComputeStrategy::GpuPerturbation {
                    reference_id: chi_core::ReferenceId(0),
                    numeric_mode: chi_core::DeltaNumericMode::F32,
                },
                ReasonCode::ModerateDeepPerturbation,
                format!(
                    "width {:.2e} below f32 range; perturbation against \
                     center reference orbit",
                    viewport.width
                ),
                ConfidenceLevel::Heuristic,
            )
        };

        TilePlan {
            tile: descriptor.id,
            bounds: descriptor.bounds,
            strategy,
            max_iterations,
            refinement_level: descriptor.id.level,
            expected_error: ErrorEstimate {
                unresolved_fraction: features.unresolved_fraction,
                sampled_mismatch_fraction: 0.0,
                max_sampled_smooth_error: 0.0,
                confidence,
            },
            reason: PlannerReason { code, detail },
        }
    }
}

/// Planner overhead, measured (plan Milestone 3 acceptance).
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize)]
pub struct PlanTiming {
    pub sampling_ms: f64,
    pub decide_ms: f64,
    pub tiles_sampled: u32,
}

/// A complete, serializable, deterministic plan for one frame.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FramePlan {
    pub planner: String,
    pub tile_size: u32,
    pub max_iterations: u32,
    pub tiles: Vec<TilePlan>,
    pub timing: PlanTiming,
}

/// Plan a whole frame: build the grid, sample features, decide each
/// tile, and expand `Subdivide` decisions recursively (bounded by the
/// config's max depth — the recursion re-plans children on their own
/// features, so a child may subdivide again or settle).
pub fn plan_frame(
    planner: &(dyn TilePlanner + Sync),
    config: &PlannerConfig,
    viewport: &ResolvedViewport,
    max_iterations: u32,
    is_cached: &(dyn Fn(&TileDescriptor) -> bool + Sync),
) -> FramePlan {
    use rayon::prelude::*;

    let mut wave: Vec<TileDescriptor> = base_grid(
        viewport.pixel_width,
        viewport.pixel_height,
        config.tile_size,
    );
    let mut tiles = Vec::with_capacity(wave.len());
    let mut timing = PlanTiming::default();
    let sample_iters =
        ((f64::from(max_iterations) * config.sample_iteration_fraction) as u32).max(64);

    // Below f64 range, f64 sampling cannot distinguish pixels; skip it
    // entirely (the depth rule decides without features).
    let features_are_meaningful = viewport.width >= config.cpu_f64_min_width;

    // Waves: plan all queued tiles in parallel, then expand subdivide
    // decisions into the next wave. Planner overhead is measured as
    // wall time — the number the user actually pays.
    while !wave.is_empty() {
        let wave_start = Instant::now();
        let planned: Vec<TilePlan> = wave
            .par_iter()
            .map(|descriptor| {
                let mut features = if features_are_meaningful {
                    extract_features(
                        viewport,
                        &descriptor.bounds,
                        config.sample_grid,
                        sample_iters,
                    )
                } else {
                    chi_core::TileFeatures {
                        zoom_log10: (3.5 / viewport.width).log10(),
                        sampled_escape_min: 0,
                        sampled_escape_max: 0,
                        sampled_escape_variance: 0.0,
                        escaped_fraction: 0.0,
                        interior_fraction: 0.0,
                        unresolved_fraction: 1.0,
                        perturbation_stability_score: 0.0,
                        estimated_boundary_complexity: 0.0,
                        cache_hit: false,
                    }
                };
                features.cache_hit = is_cached(descriptor);
                planner.plan_tile(viewport, descriptor, &features, max_iterations)
            })
            .collect();
        timing.sampling_ms += wave_start.elapsed().as_secs_f64() * 1e3;
        timing.tiles_sampled += wave.len() as u32;

        let mut next_wave = Vec::new();
        for (plan, descriptor) in planned.iter().zip(&wave) {
            if plan.strategy == ComputeStrategy::Subdivide {
                next_wave.extend(subdivide(descriptor));
            }
        }
        // Subdivide decisions are kept for inspectability: the overlay
        // and telemetry can show why refinement happened.
        tiles.extend(planned);
        wave = next_wave;
    }

    // Deterministic output order regardless of queue traversal.
    tiles.sort_by_key(|p| (p.tile.level, p.tile.y, p.tile.x));

    FramePlan {
        planner: planner.name().to_owned(),
        tile_size: config.tile_size,
        max_iterations,
        tiles,
        timing,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chi_core::Viewport;

    fn plan_full_set(n: u32) -> FramePlan {
        let viewport = Viewport::full_set(n, n).resolve_f64().expect("resolves");
        let config = PlannerConfig::default();
        let planner = RulesPlannerV1 {
            config: config.clone(),
        };
        plan_frame(&planner, &config, &viewport, 500, &|_| false)
    }

    #[test]
    fn plans_are_deterministic_and_serializable() {
        let a = plan_full_set(256);
        let b = plan_full_set(256);
        let ja = serde_json::to_string(&a.tiles).expect("serializes");
        let jb = serde_json::to_string(&b.tiles).expect("serializes");
        assert_eq!(ja, jb);
    }

    #[test]
    fn full_set_plan_uses_at_least_three_strategies() {
        let plan = plan_full_set(512);
        let mut names: Vec<&str> = plan.tiles.iter().map(|t| t.strategy.name()).collect();
        names.sort_unstable();
        names.dedup();
        assert!(
            names.len() >= 3,
            "expected >= 3 distinct strategies, got {names:?}"
        );
    }

    #[test]
    fn every_decision_has_a_reason() {
        let plan = plan_full_set(256);
        assert!(plan.tiles.iter().all(|t| !t.reason.detail.is_empty()));
    }

    #[test]
    fn subdivision_respects_max_depth() {
        let plan = plan_full_set(512);
        let max_level = plan.tiles.iter().map(|t| t.tile.level).max().unwrap_or(0);
        assert!(max_level <= PlannerConfig::default().max_refinement_depth);
        // Executable plans exclude subdivide markers.
        assert!(plan
            .tiles
            .iter()
            .filter(|t| t.tile.level == max_level && max_level > 0)
            .all(|t| t.strategy != ComputeStrategy::Subdivide
                || t.tile.level < PlannerConfig::default().max_refinement_depth));
    }

    #[test]
    fn cache_hits_reuse() {
        let viewport = Viewport::full_set(128, 128)
            .resolve_f64()
            .expect("resolves");
        let config = PlannerConfig::default();
        let planner = RulesPlannerV1 {
            config: config.clone(),
        };
        let plan = plan_frame(&planner, &config, &viewport, 300, &|_| true);
        assert!(plan
            .tiles
            .iter()
            .all(|t| t.strategy == ComputeStrategy::ReuseCache));
    }

    #[test]
    fn deep_viewport_routes_to_arbitrary_precision() {
        let viewport = chi_core::ResolvedViewport::from_center_f64(
            -0.7436438870371587,
            0.1318259042053325,
            1e-14,
            128,
            128,
        )
        .expect("resolves");
        let config = PlannerConfig::default();
        let planner = RulesPlannerV1 {
            config: config.clone(),
        };
        let plan = plan_frame(&planner, &config, &viewport, 5000, &|_| false);
        // Deep tiles route to GPU perturbation; the executor owns the
        // reference orbit and the full-precision fallback.
        assert!(plan
            .tiles
            .iter()
            .all(|t| matches!(t.strategy, ComputeStrategy::GpuPerturbation { .. })));
        assert!(plan
            .tiles
            .iter()
            .all(|t| t.reason.code == ReasonCode::DeepZoomBigFloat));
    }

    #[test]
    fn planner_overhead_is_measured() {
        let plan = plan_full_set(256);
        assert!(plan.timing.tiles_sampled > 0);
        assert!(plan.timing.sampling_ms > 0.0);
    }
}

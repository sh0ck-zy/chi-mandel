//! Navigation benchmark class G (v0.2 WP5): sequences of dependent
//! frames with shared executor state, per-frame and per-sequence
//! metrics.
//!
//! Isolated-frame benchmarks say nothing about exploration; these
//! sequences measure what a user actually experiences while panning,
//! zooming, and returning.

use crate::runner::{Hardware, QualityMetrics};
use chi_core::Viewport;
use chi_gpu::GpuContext;
use chi_planner::{
    plan_frame, CostSample, FrameObservation, FrameRoute, FrameRouter, HardwareProfile,
    PlannerConfig, RouterV0, RulesPlannerV1,
};
use chi_render::PlanExecutor;
use serde::{Deserialize, Serialize};
use std::time::Instant;

/// One navigation step operation, applied `count` times.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum NavOp {
    /// Shift the center by (dx, dy) as fractions of the current width.
    Pan {
        dx_frac: f64,
        dy_frac: f64,
        count: u32,
    },
    /// Multiply the width by `factor` (zoom in when < 1).
    Zoom { factor: f64, count: u32 },
}

/// A navigation sequence spec: a start viewport plus a script of ops.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NavSequenceSpec {
    pub id: String,
    pub description: String,
    pub start: Viewport,
    pub max_iterations: u32,
    pub ops: Vec<NavOp>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NavSuite {
    pub sequences: Vec<NavSequenceSpec>,
    /// Modes to compare; defaults to all three.
    #[serde(default = "default_modes")]
    pub modes: Vec<NavMode>,
}

fn default_modes() -> Vec<NavMode> {
    vec![NavMode::Direct, NavMode::Adaptive, NavMode::Routed]
}

/// Execution mode for a whole sequence.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NavMode {
    /// Every frame: one monolithic direct GPU dispatch.
    Direct,
    /// Every frame: the tile planner.
    Adaptive,
    /// The deterministic frame router decides per frame.
    Routed,
}

impl NavMode {
    pub fn name(&self) -> &'static str {
        match self {
            Self::Direct => "direct",
            Self::Adaptive => "adaptive",
            Self::Routed => "routed",
        }
    }
}

/// Expand a sequence spec into concrete per-frame viewports.
///
/// Centers evolve in f64, which is exact for the supported navigation
/// depths (>= ~1e-13 width); the spec's decimal strings remain the
/// anchors. The start viewport is frame 0.
pub fn expand_sequence(spec: &NavSequenceSpec) -> Result<Vec<Viewport>, chi_core::ViewportError> {
    let resolved = spec.start.resolve_f64()?;
    let mut center_re = resolved.center_re;
    let mut center_im = resolved.center_im;
    let mut width = resolved.width;

    let mut frames = vec![spec.start.clone()];
    for step in &spec.ops {
        match *step {
            NavOp::Pan {
                dx_frac,
                dy_frac,
                count,
            } => {
                for _ in 0..count {
                    center_re += dx_frac * width;
                    center_im += dy_frac * width;
                    frames.push(viewport_from_f64(&spec.start, center_re, center_im, width));
                }
            }
            NavOp::Zoom { factor, count } => {
                for _ in 0..count {
                    width *= factor;
                    frames.push(viewport_from_f64(&spec.start, center_re, center_im, width));
                }
            }
        }
    }
    Ok(frames)
}

fn viewport_from_f64(template: &Viewport, re: f64, im: f64, width: f64) -> Viewport {
    Viewport {
        center_re: format!("{re:.17e}"),
        center_im: format!("{im:.17e}"),
        width: format!("{width:.17e}"),
        pixel_width: template.pixel_width,
        pixel_height: template.pixel_height,
    }
}

/// Per-frame record (plan WP5 metrics).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NavFrameRecord {
    pub frame: u32,
    pub route: String,
    pub end_to_end_ms: f64,
    pub planning_ms: f64,
    pub gpu_ms: f64,
    pub cpu_ms: f64,
    pub cpu_big_ms: f64,
    pub reference_ms: f64,
    pub validation_ms: f64,
    pub cache_hits: u32,
    pub reused_pixels: u64,
    pub fallback_tiles: u32,
    pub big_pixel_evals: u64,
    pub quality: QualityMetrics,
}

/// Per-sequence aggregate (plan WP5 metrics).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NavSequenceResult {
    pub sequence_id: String,
    pub mode: String,
    pub hardware: Hardware,
    pub frames: Vec<NavFrameRecord>,
    pub median_ms: f64,
    pub p95_ms: f64,
    pub worst_ms: f64,
    pub total_ms: f64,
    pub total_big_evals: u64,
    pub route_switches: u32,
    pub total_cache_hits: u32,
    pub total_reused_pixels: u64,
}

/// Run one sequence in one mode with shared state across frames.
pub fn run_sequence(
    gpu: Option<&GpuContext>,
    spec: &NavSequenceSpec,
    mode: NavMode,
    quality_samples_per_axis: u32,
) -> Result<NavSequenceResult, chi_core::ViewportError> {
    let frames = expand_sequence(spec)?;
    let config = PlannerConfig::default();
    let planner = RulesPlannerV1 {
        config: config.clone(),
    };
    let router = RouterV0::default();
    let hardware = HardwareProfile {
        has_gpu: gpu.is_some(),
    };

    // Unrecorded warmup: GPU pipeline compilation must not be billed to
    // whichever mode happens to run first (fairness, plan §15.3).
    if let Some(context) = gpu {
        if let Ok(resolved) = spec.start.resolve_f64() {
            let _ = chi_gpu::render_direct_f32(context, &resolved, 64);
            let mut warm_field =
                chi_core::ScientificField::new(resolved.pixel_width, resolved.pixel_height, 64);
            let _ = chi_gpu::render_tiles_f32(
                context,
                &resolved,
                &[chi_core::TileBounds {
                    pixel_x: 0,
                    pixel_y: 0,
                    width: resolved.pixel_width.min(64),
                    height: resolved.pixel_height.min(64),
                }],
                64,
                &mut warm_field,
            );
        }
    }

    // Shared across the sequence: this is the point of class G.
    let mut executor = PlanExecutor::new();
    let mut previous_direct: Option<CostSample> = None;
    let mut previous_adaptive: Option<CostSample> = None;
    let mut previous_route: Option<FrameRoute> = None;

    let mut records = Vec::with_capacity(frames.len());
    for (index, viewport) in frames.iter().enumerate() {
        let resolved = viewport.resolve_f64()?;
        let pixels = u64::from(resolved.pixel_width) * u64::from(resolved.pixel_height);

        let route = match mode {
            NavMode::Direct => FrameRoute::DirectGpu,
            NavMode::Adaptive => {
                if resolved.width < 1e-12 {
                    FrameRoute::Perturbation
                } else {
                    FrameRoute::Adaptive
                }
            }
            NavMode::Routed => {
                router
                    .route(
                        &FrameObservation {
                            viewport_width: resolved.width,
                            pixel_width: resolved.pixel_width,
                            pixel_height: resolved.pixel_height,
                            max_iterations: spec.max_iterations,
                            previous_direct,
                            previous_adaptive,
                            previous_route,
                        },
                        &hardware,
                    )
                    .route
            }
        };

        let start = Instant::now();
        let mut record = NavFrameRecord {
            frame: index as u32,
            route: route.name().to_owned(),
            end_to_end_ms: 0.0,
            planning_ms: 0.0,
            gpu_ms: 0.0,
            cpu_ms: 0.0,
            cpu_big_ms: 0.0,
            reference_ms: 0.0,
            validation_ms: 0.0,
            cache_hits: 0,
            reused_pixels: 0,
            fallback_tiles: 0,
            big_pixel_evals: 0,
            quality: QualityMetrics::default(),
        };

        let field = match (route, gpu) {
            (FrameRoute::DirectGpu, Some(context)) => {
                match chi_gpu::render_direct_f32(context, &resolved, spec.max_iterations) {
                    Ok((field, timing)) => {
                        record.gpu_ms = timing.encode_ms + timing.execute_readback_ms;
                        field
                    }
                    Err(_) => chi_cpu::render_direct_f64(&resolved, spec.max_iterations),
                }
            }
            (FrameRoute::DirectGpu, None) => {
                chi_cpu::render_direct_f64(&resolved, spec.max_iterations)
            }
            (FrameRoute::Adaptive | FrameRoute::Perturbation, _) => {
                let plan_start = Instant::now();
                let plan = plan_frame(&planner, &config, &resolved, spec.max_iterations, &|d| {
                    executor.is_cached(&resolved, d.id, spec.max_iterations)
                });
                record.planning_ms = plan_start.elapsed().as_secs_f64() * 1e3;

                let (field, telemetry) =
                    executor.execute_with_source(gpu, &resolved, Some(viewport), &plan);
                record.gpu_ms = telemetry.gpu.total_ms();
                record.cpu_ms = telemetry.cpu_ms + telemetry.classify_ms + telemetry.cache_ms;
                record.cpu_big_ms = telemetry.cpu_big_ms;
                record.reference_ms = telemetry.reference_ms;
                record.validation_ms =
                    telemetry.classify_validation_ms + telemetry.perturbation_validation_ms;
                record.cache_hits = telemetry.cache_hits;
                record.fallback_tiles =
                    telemetry.perturbation_fallbacks + telemetry.classify_fallbacks;
                record.big_pixel_evals = telemetry.big_pixel_evals;
                // Exact-observation reuse: pixels served from cache.
                record.reused_pixels = telemetry
                    .pixels_by_strategy
                    .get("cache")
                    .copied()
                    .unwrap_or(0);
                field
            }
        };
        record.end_to_end_ms = start.elapsed().as_secs_f64() * 1e3;

        // Feed router memory from measured cost.
        let sample = CostSample {
            ms: record.end_to_end_ms,
            pixels,
        };
        match route {
            FrameRoute::DirectGpu => previous_direct = Some(sample),
            _ => previous_adaptive = Some(sample),
        }
        previous_route = Some(route);

        record.quality = crate::runner::measure_quality(
            &field,
            viewport,
            spec.max_iterations,
            quality_samples_per_axis,
        );
        records.push(record);
    }

    let mut sorted: Vec<f64> = records.iter().map(|r| r.end_to_end_ms).collect();
    sorted.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let median_ms = sorted[sorted.len() / 2];
    let p95_ms = sorted[((sorted.len() as f64 * 0.95) as usize).min(sorted.len() - 1)];
    let route_switches = records
        .windows(2)
        .filter(|pair| pair[0].route != pair[1].route)
        .count() as u32;

    Ok(NavSequenceResult {
        sequence_id: spec.id.clone(),
        mode: mode.name().to_owned(),
        hardware: Hardware {
            device: gpu
                .map(|g| g.adapter_name.clone())
                .unwrap_or_else(|| "cpu-only".to_owned()),
            memory_gb: 24,
        },
        median_ms,
        p95_ms,
        worst_ms: sorted.last().copied().unwrap_or_default(),
        total_ms: records.iter().map(|r| r.end_to_end_ms).sum(),
        total_big_evals: records.iter().map(|r| r.big_pixel_evals).sum(),
        route_switches,
        total_cache_hits: records.iter().map(|r| r.cache_hits).sum(),
        total_reused_pixels: records.iter().map(|r| r.reused_pixels).sum(),
        frames: records,
    })
}

/// Markdown summary across sequences and modes.
pub fn to_markdown(results: &[NavSequenceResult]) -> String {
    use std::fmt::Write as _;
    let mut out = String::from("# Navigation benchmark (class G)\n\n");
    if let Some(first) = results.first() {
        let _ = writeln!(out, "Hardware: {}\n", first.hardware.device);
    }
    let mut ids: Vec<&str> = results.iter().map(|r| r.sequence_id.as_str()).collect();
    ids.dedup();
    for id in ids {
        let _ = writeln!(out, "## {id}\n");
        let _ = writeln!(
            out,
            "| mode | median ms | p95 ms | worst ms | total ms | switches | cache hits | reused px | big evals |"
        );
        let _ = writeln!(out, "|---|---|---|---|---|---|---|---|---|");
        for r in results.iter().filter(|r| r.sequence_id == id) {
            let _ = writeln!(
                out,
                "| {} | {:.1} | {:.1} | {:.1} | {:.1} | {} | {} | {} | {} |",
                r.mode,
                r.median_ms,
                r.p95_ms,
                r.worst_ms,
                r.total_ms,
                r.route_switches,
                r.total_cache_hits,
                r.total_reused_pixels,
                r.total_big_evals,
            );
        }
        let _ = writeln!(out);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn spec() -> NavSequenceSpec {
        NavSequenceSpec {
            id: "test-pan".into(),
            description: "tiny pan sequence".into(),
            start: Viewport::full_set(64, 64),
            max_iterations: 200,
            ops: vec![NavOp::Pan {
                dx_frac: 0.05,
                dy_frac: 0.0,
                count: 3,
            }],
        }
    }

    #[test]
    fn expansion_produces_start_plus_steps() {
        let frames = expand_sequence(&spec()).expect("expands");
        assert_eq!(frames.len(), 4);
        // Pan moves the center by 5% of width each step.
        let a = frames[0].resolve_f64().expect("resolves");
        let b = frames[1].resolve_f64().expect("resolves");
        assert!((b.center_re - a.center_re - 0.05 * a.width).abs() < 1e-12);
        assert_eq!(a.width, b.width);
    }

    #[test]
    fn zoom_expansion_shrinks_width() {
        let mut s = spec();
        s.ops = vec![NavOp::Zoom {
            factor: 0.5,
            count: 2,
        }];
        let frames = expand_sequence(&s).expect("expands");
        let w0 = frames[0].resolve_f64().expect("resolves").width;
        let w2 = frames[2].resolve_f64().expect("resolves").width;
        assert!((w2 - w0 * 0.25).abs() < 1e-12);
    }

    #[test]
    fn cpu_only_sequence_runs_and_aggregates() {
        let result = run_sequence(None, &spec(), NavMode::Adaptive, 4).expect("runs");
        assert_eq!(result.frames.len(), 4);
        assert!(result.total_ms > 0.0);
        assert!(result.median_ms <= result.p95_ms);
        assert!(result.p95_ms <= result.worst_ms + 1e-9);
        assert_eq!(result.route_switches, 0);
    }

    #[test]
    fn return_path_hits_the_exact_observation_cache() {
        // A -> B -> A: the third frame re-observes the first exactly.
        let mut s = spec();
        s.ops = vec![
            NavOp::Pan {
                dx_frac: 0.5,
                dy_frac: 0.0,
                count: 1,
            },
            NavOp::Pan {
                dx_frac: -0.5,
                dy_frac: 0.0,
                count: 1,
            },
        ];
        let result = run_sequence(None, &s, NavMode::Adaptive, 4).expect("runs");
        // Frame 2's center equals frame 0's center; the executor cache
        // keys on the resolved viewport, so hits require bit-identical
        // centers. f64 add/sub of the same quantity is exact here.
        assert!(
            result.frames[2].cache_hits > 0,
            "expected exact-observation cache hits on return"
        );
        assert!(result.frames[2].reused_pixels > 0);
    }
}

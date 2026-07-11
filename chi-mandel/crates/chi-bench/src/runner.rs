//! Strategy execution and suite orchestration.

use crate::suite::{BenchCase, StrategyId, Suite};
use chi_core::{PixelStatus, ScientificField, TileBounds, Viewport};
use chi_gpu::GpuContext;
use chi_numerics::PrecisionGuard;
use chi_planner::{plan_frame, PlannerConfig, RulesPlannerV1};
use chi_render::PlanExecutor;
use serde::{Deserialize, Serialize};
use std::time::Instant;

#[derive(Debug, thiserror::Error)]
pub enum BenchError {
    #[error("viewport: {0}")]
    Viewport(#[from] chi_core::ViewportError),
    #[error("gpu: {0}")]
    Gpu(#[from] chi_gpu::GpuError),
    #[error("reference orbit: {0}")]
    Orbit(#[from] chi_reference::OrbitError),
    #[error("strategy {strategy} requires a GPU adapter")]
    NeedsGpu { strategy: &'static str },
}

/// Timing breakdown for one run, in milliseconds (plan §15.4).
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize)]
pub struct TimingMs {
    pub end_to_end: f64,
    pub planning: f64,
    pub reference: f64,
    pub gpu: f64,
    pub cpu_big: f64,
    pub cpu: f64,
    pub validation: f64,
}

/// Work counters for one run.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct WorkCounters {
    pub pixels: u64,
    pub tiles: u32,
    pub big_precision_pixel_evals: u64,
    pub reference_orbits: u32,
    pub fallback_tiles: u32,
    pub pixel_repairs: u32,
    pub cache_hits: u32,
    /// Rough working-set estimate: field buffers plus orbit uploads.
    pub estimated_memory_bytes: u64,
    pub tiles_by_strategy: std::collections::HashMap<String, u32>,
}

/// Sampled quality against the arbitrary-precision oracle.
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize)]
pub struct QualityMetrics {
    pub sample_count: u32,
    pub classification_mismatch_rate: f64,
    pub iteration_mismatch_rate: f64,
    pub max_smooth_error: f32,
    pub unresolved_fraction: f64,
    pub failure_fraction: f64,
}

/// One recorded run of one strategy on one case.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RunRecord {
    pub timing_ms: TimingMs,
    pub work: WorkCounters,
    pub quality: QualityMetrics,
}

/// All recorded runs of one strategy on one case, with medians.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CaseResult {
    pub case_id: String,
    pub class: String,
    pub strategy: String,
    pub commit: String,
    pub hardware: Hardware,
    pub pixel_width: u32,
    pub pixel_height: u32,
    pub max_iterations: u32,
    pub median_end_to_end_ms: f64,
    pub runs: Vec<RunRecord>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Hardware {
    pub device: String,
    pub memory_gb: u32,
}

fn field_memory_bytes(field: &ScientificField) -> u64 {
    (field.statuses.len() * 4 + field.iterations.len() * 4 + field.smooth.len() * 4) as u64
}

/// Execute one strategy once and return the field plus counters.
fn run_once(
    gpu: Option<&GpuContext>,
    case: &BenchCase,
    strategy: StrategyId,
) -> Result<(ScientificField, TimingMs, WorkCounters), BenchError> {
    let viewport = &case.viewport;
    let resolved = viewport.resolve_f64()?;
    let max_iterations = case.max_iterations;
    let mut timing = TimingMs::default();
    let mut work = WorkCounters {
        pixels: u64::from(resolved.pixel_width) * u64::from(resolved.pixel_height),
        ..Default::default()
    };

    let start = Instant::now();
    let field = match strategy {
        StrategyId::CpuF64 => chi_cpu::render_direct_f64(&resolved, max_iterations),
        StrategyId::GpuF32 => {
            let gpu = gpu.ok_or(BenchError::NeedsGpu {
                strategy: "gpu_f32",
            })?;
            let (field, t) = chi_gpu::render_direct_f32(gpu, &resolved, max_iterations)?;
            timing.gpu = t.encode_ms + t.execute_readback_ms;
            field
        }
        StrategyId::CpuBig => {
            let bits = chi_cpu::viewport_precision_bits(viewport, &PrecisionGuard::default());
            let big_start = Instant::now();
            let mut field =
                ScientificField::new(resolved.pixel_width, resolved.pixel_height, max_iterations);
            for py in 0..resolved.pixel_height {
                for px in 0..resolved.pixel_width {
                    let result = match chi_cpu::big_pixel_center(viewport, px, py, bits) {
                        Ok(c) => chi_cpu::escape_time_big(&c, max_iterations),
                        Err(_) => chi_core::PixelResult {
                            status: PixelStatus::NumericalFailure,
                            iteration: 0,
                            smooth: 0.0,
                        },
                    };
                    field.set(px, py, result);
                }
            }
            timing.cpu_big = big_start.elapsed().as_secs_f64() * 1e3;
            work.big_precision_pixel_evals = work.pixels;
            field
        }
        StrategyId::FixedPerturbation => {
            let gpu = gpu.ok_or(BenchError::NeedsGpu {
                strategy: "fixed_perturbation",
            })?;
            let bits = chi_cpu::viewport_precision_bits(viewport, &PrecisionGuard::default());
            let ref_start = Instant::now();
            let (orbit, _t) = chi_reference::compute_reference(
                &viewport.center_re,
                &viewport.center_im,
                bits,
                max_iterations,
            )?;
            timing.reference = ref_start.elapsed().as_secs_f64() * 1e3;
            work.reference_orbits = 1;

            let mut field =
                ScientificField::new(resolved.pixel_width, resolved.pixel_height, max_iterations);
            let tiles = [TileBounds {
                pixel_x: 0,
                pixel_y: 0,
                width: resolved.pixel_width,
                height: resolved.pixel_height,
            }];
            let gpu_phases = chi_gpu::render_tiles_perturbation(
                gpu,
                &resolved,
                &tiles,
                &orbit.as_f32_pairs(),
                orbit.escaped_at.is_some(),
                max_iterations,
                (
                    resolved.pixel_width as f32 / 2.0,
                    resolved.pixel_height as f32 / 2.0,
                ),
                &mut field,
            )?;
            timing.gpu = gpu_phases.total_ms();
            work.estimated_memory_bytes = orbit.orbit.len() as u64 * 16;
            field
        }
        StrategyId::AdaptiveV1 => {
            let config = PlannerConfig::default();
            let planner = RulesPlannerV1 {
                config: config.clone(),
            };
            let plan_start = Instant::now();
            let plan = plan_frame(&planner, &config, &resolved, max_iterations, &|_| false);
            timing.planning = plan_start.elapsed().as_secs_f64() * 1e3;
            work.tiles = plan.tiles.len() as u32;

            // Fresh executor per run: no cache leakage between repeats.
            let mut executor = PlanExecutor::new();
            let (field, telemetry) =
                executor.execute_with_source(gpu, &resolved, Some(viewport), &plan);
            timing.gpu = telemetry.gpu_ms;
            timing.cpu_big = telemetry.cpu_big_ms;
            timing.cpu = telemetry.cpu_ms + telemetry.classify_ms + telemetry.cache_ms;
            timing.validation =
                telemetry.classify_validation_ms + telemetry.perturbation_validation_ms;
            timing.reference = telemetry.reference_ms;
            work.big_precision_pixel_evals = telemetry.big_pixel_evals;
            work.reference_orbits = telemetry.reference_orbits + telemetry.local_reference_orbits;
            work.fallback_tiles = telemetry.perturbation_fallbacks + telemetry.classify_fallbacks;
            work.pixel_repairs = telemetry.pixel_repairs;
            work.cache_hits = telemetry.cache_hits;
            work.tiles_by_strategy = telemetry.tiles_by_strategy;
            field
        }
    };
    timing.end_to_end = start.elapsed().as_secs_f64() * 1e3;
    work.estimated_memory_bytes += field_memory_bytes(&field);

    Ok((field, timing, work))
}

/// Sampled quality vs the big oracle at the viewport's estimated
/// precision. The same oracle judges every strategy: fairness first.
pub(crate) fn measure_quality(
    field: &ScientificField,
    viewport: &Viewport,
    max_iterations: u32,
    samples_per_axis: u32,
) -> QualityMetrics {
    let bits = chi_cpu::viewport_precision_bits(viewport, &PrecisionGuard::default());
    let n = samples_per_axis.max(2);
    let mut q = QualityMetrics::default();
    let mut mismatches = 0u32;
    let mut iter_mismatches = 0u32;

    for sy in 0..n {
        for sx in 0..n {
            let px = (sx * (viewport.pixel_width - 1)) / (n - 1);
            let py = (sy * (viewport.pixel_height - 1)) / (n - 1);
            let Ok(c) = chi_cpu::big_pixel_center(viewport, px, py, bits) else {
                continue;
            };
            let oracle = chi_cpu::escape_time_big(&c, max_iterations);
            let actual = field.get(px, py);
            q.sample_count += 1;

            if actual.status == PixelStatus::Unresolved
                || actual.status == PixelStatus::NumericalFailure
            {
                // Counted below via whole-field fractions; do not also
                // count as mismatch (they are explicit, not wrong).
                continue;
            }
            if actual.status != oracle.status {
                mismatches += 1;
                continue;
            }
            if actual.status == PixelStatus::Escaped {
                if actual.iteration.abs_diff(oracle.iteration) > 1 {
                    iter_mismatches += 1;
                }
                let err = (actual.smooth - oracle.smooth).abs();
                if err.is_finite() && err > q.max_smooth_error {
                    q.max_smooth_error = err;
                }
            }
        }
    }

    if q.sample_count > 0 {
        q.classification_mismatch_rate = f64::from(mismatches) / f64::from(q.sample_count);
        q.iteration_mismatch_rate = f64::from(iter_mismatches) / f64::from(q.sample_count);
    }
    q.unresolved_fraction = field.status_fraction(PixelStatus::Unresolved);
    q.failure_fraction = field.status_fraction(PixelStatus::NumericalFailure);
    q
}

fn git_commit() -> String {
    std::process::Command::new("git")
        .args(["rev-parse", "--short", "HEAD"])
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_owned())
        .unwrap_or_else(|| "unknown".to_owned())
}

fn hardware(gpu: Option<&GpuContext>) -> Hardware {
    Hardware {
        device: gpu
            .map(|g| g.adapter_name.clone())
            .unwrap_or_else(|| "cpu-only".to_owned()),
        memory_gb: 24,
    }
}

/// Run the whole suite: for each case and each applicable strategy,
/// `warmup` unrecorded runs then `repeats` recorded runs.
pub fn run_suite(
    suite: &Suite,
    gpu: Option<&GpuContext>,
    mut progress: impl FnMut(&str),
) -> Vec<CaseResult> {
    let commit = git_commit();
    let hw = hardware(gpu);
    let mut results = Vec::new();

    for case in &suite.cases {
        let strategies = case
            .strategies
            .clone()
            .unwrap_or_else(|| StrategyId::ALL.to_vec());

        for strategy in strategies {
            progress(&format!("{} / {}", case.id, strategy.name()));

            for _ in 0..suite.config.warmup {
                if run_once(gpu, case, strategy).is_err() {
                    break;
                }
            }

            let mut runs = Vec::new();
            let mut failed = false;
            for _ in 0..suite.config.repeats.max(1) {
                match run_once(gpu, case, strategy) {
                    Ok((field, timing, work)) => {
                        let quality = measure_quality(
                            &field,
                            &case.viewport,
                            case.max_iterations,
                            suite.config.quality_samples_per_axis,
                        );
                        runs.push(RunRecord {
                            timing_ms: timing,
                            work,
                            quality,
                        });
                    }
                    Err(err) => {
                        progress(&format!("  skipped {}/{}: {err}", case.id, strategy.name()));
                        failed = true;
                        break;
                    }
                }
            }
            if failed || runs.is_empty() {
                continue;
            }

            let mut end_to_ends: Vec<f64> = runs.iter().map(|r| r.timing_ms.end_to_end).collect();
            end_to_ends.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
            let median = end_to_ends[end_to_ends.len() / 2];

            results.push(CaseResult {
                case_id: case.id.clone(),
                class: case.class.clone(),
                strategy: strategy.name().to_owned(),
                commit: commit.clone(),
                hardware: hw.clone(),
                pixel_width: case.viewport.pixel_width,
                pixel_height: case.viewport.pixel_height,
                max_iterations: case.max_iterations,
                median_end_to_end_ms: median,
                runs,
            });
        }
    }

    results
}

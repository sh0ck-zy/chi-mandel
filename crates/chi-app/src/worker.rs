//! Background render worker: owns the GPU context and the plan
//! executor, coalesces queued jobs to the newest one, and reports
//! results with telemetry.

use chi_core::ResolvedViewport;
use chi_gpu::{GpuContext, GpuError};
use chi_planner::{plan_frame, PlannerConfig, RulesPlannerV1};
use chi_render::PlanExecutor;
use std::sync::mpsc::{Receiver, Sender, TryRecvError};
use std::time::Instant;

/// How the frame gets computed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlannerMode {
    /// Whole frame in one direct GPU f32 pass (Milestone 2 baseline).
    DirectGpu,
    /// Deterministic rules planner over tiles (Milestone 3).
    AdaptiveV1,
}

/// Per-tile info for the strategy overlay and the tile inspector.
#[derive(Debug, Clone)]
pub struct TileOverlayInfo {
    pub bounds: chi_core::TileBounds,
    pub level: u8,
    pub strategy: &'static str,
    pub reason: String,
    pub max_iterations: u32,
}

pub struct RenderJob {
    pub generation: u64,
    pub center_re: f64,
    pub center_im: f64,
    pub width: f64,
    pub pixel_width: u32,
    pub pixel_height: u32,
    pub max_iterations: u32,
    pub mode: PlannerMode,
    pub egui_ctx: eframe::egui::Context,
}

#[derive(Default)]
pub struct RenderOutcome {
    pub generation: u64,
    pub pixel_width: u32,
    pub pixel_height: u32,
    pub rgba: Vec<u8>,
    pub gpu_ms: f64,
    pub cpu_ms: f64,
    pub planning_ms: f64,
    pub colorize_ms: f64,
    pub validate_ms: f64,
    pub samples: u32,
    pub status_mismatch_rate: f64,
    pub iteration_mismatch_rate: f64,
    pub mismatch_points: Vec<(u32, u32)>,
    pub tiles: Vec<TileOverlayInfo>,
    pub strategy_summary: Vec<(String, u32)>,
    pub classify_fallbacks: u32,
    pub cache_hits: u32,
}

pub struct RenderWorker {
    jobs: Sender<RenderJob>,
    results: Receiver<RenderOutcome>,
    pub adapter_name: String,
}

impl RenderWorker {
    pub fn spawn() -> Result<Self, GpuError> {
        let gpu = GpuContext::new()?;
        let adapter_name = format!("{} ({})", gpu.adapter_name, gpu.backend);
        let (job_tx, job_rx) = std::sync::mpsc::channel::<RenderJob>();
        let (result_tx, result_rx) = std::sync::mpsc::channel::<RenderOutcome>();

        std::thread::Builder::new()
            .name("chi-render-worker".to_owned())
            .spawn(move || {
                let mut executor = PlanExecutor::new();
                worker_loop(&gpu, &mut executor, &job_rx, &result_tx);
            })
            .map_err(|e| GpuError::Device(format!("worker thread: {e}")))?;

        Ok(Self {
            jobs: job_tx,
            results: result_rx,
            adapter_name,
        })
    }

    pub fn submit(&self, job: RenderJob) {
        // A closed channel means the worker died; the UI shows stale
        // frames but must not panic.
        let _ = self.jobs.send(job);
    }

    pub fn try_results(&self) -> Vec<RenderOutcome> {
        self.results.try_iter().collect()
    }
}

fn worker_loop(
    gpu: &GpuContext,
    executor: &mut PlanExecutor,
    jobs: &Receiver<RenderJob>,
    results: &Sender<RenderOutcome>,
) {
    while let Ok(mut job) = jobs.recv() {
        // Coalesce: drop every queued job except the newest. This is the
        // cancellation path for superseded requests (plan §9.4).
        loop {
            match jobs.try_recv() {
                Ok(newer) => job = newer,
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => return,
            }
        }

        match execute(gpu, executor, &job) {
            Ok(outcome) => {
                if results.send(outcome).is_err() {
                    return;
                }
                job.egui_ctx.request_repaint();
            }
            Err(err) => {
                tracing::error!(generation = job.generation, error = %err, "render failed");
            }
        }
    }
}

fn execute(
    gpu: &GpuContext,
    executor: &mut PlanExecutor,
    job: &RenderJob,
) -> Result<RenderOutcome, GpuError> {
    let viewport = ResolvedViewport::from_center_f64(
        job.center_re,
        job.center_im,
        job.width,
        job.pixel_width,
        job.pixel_height,
    )
    .map_err(|e| GpuError::Device(format!("viewport: {e}")))?;

    let mut outcome = RenderOutcome {
        generation: job.generation,
        pixel_width: viewport.pixel_width,
        pixel_height: viewport.pixel_height,
        ..Default::default()
    };

    let field = match job.mode {
        PlannerMode::DirectGpu => {
            let (field, timing) = chi_gpu::render_direct_f32(gpu, &viewport, job.max_iterations)?;
            outcome.gpu_ms = timing.encode_ms + timing.execute_readback_ms;
            field
        }
        PlannerMode::AdaptiveV1 => {
            let config = PlannerConfig::default();
            let planner = RulesPlannerV1 {
                config: config.clone(),
            };
            let plan_start = Instant::now();
            let plan = plan_frame(&planner, &config, &viewport, job.max_iterations, &|d| {
                executor.is_cached(&viewport, d.id, job.max_iterations)
            });
            outcome.planning_ms = plan_start.elapsed().as_secs_f64() * 1e3;

            // Lossless-enough coordinate strings for the deep path: the
            // app's live state is f64, so 17 significant digits capture
            // it exactly.
            let persisted = chi_core::Viewport {
                center_re: format!("{:.17e}", job.center_re),
                center_im: format!("{:.17e}", job.center_im),
                width: format!("{:.17e}", job.width),
                pixel_width: viewport.pixel_width,
                pixel_height: viewport.pixel_height,
            };
            let (field, telemetry) =
                executor.execute_with_source(Some(gpu), &viewport, Some(&persisted), &plan);
            outcome.gpu_ms = telemetry.gpu_ms;
            outcome.cpu_ms =
                telemetry.cpu_ms + telemetry.classify_ms + telemetry.classify_validation_ms;
            outcome.classify_fallbacks = telemetry.classify_fallbacks;
            outcome.cache_hits = telemetry.cache_hits;

            let mut summary: Vec<(String, u32)> = telemetry.tiles_by_strategy.into_iter().collect();
            summary.sort_by_key(|(_, count)| std::cmp::Reverse(*count));
            outcome.strategy_summary = summary;

            outcome.tiles = plan
                .tiles
                .iter()
                .map(|t| TileOverlayInfo {
                    bounds: t.bounds,
                    level: t.tile.level,
                    strategy: t.strategy.name(),
                    reason: t.reason.detail.clone(),
                    max_iterations: t.max_iterations,
                })
                .collect();
            field
        }
    };

    let colorize_start = Instant::now();
    outcome.rgba = chi_render::colorize_rgba8(&field);
    outcome.colorize_ms = colorize_start.elapsed().as_secs_f64() * 1e3;

    // Sparse validation against the CPU f64 oracle: cheap relative to
    // the frame, and it keeps mismatch telemetry always-on. Below f64
    // range the f64 oracle itself is invalid, so validation is skipped
    // (the executor already validates deep tiles against the big oracle).
    if job.width >= 1e-12 {
        let validate_start = Instant::now();
        let stride = (viewport.pixel_width / 48).max(8);
        let report = chi_cpu::compare_sampled(&field, &viewport, stride);
        outcome.validate_ms = validate_start.elapsed().as_secs_f64() * 1e3;
        outcome.samples = report.samples;
        outcome.status_mismatch_rate = report.status_mismatch_rate();
        outcome.iteration_mismatch_rate = report.iteration_mismatch_rate();
        outcome.mismatch_points = report.mismatch_points;
    }

    Ok(outcome)
}

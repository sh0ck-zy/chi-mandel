//! Background render worker: owns the GPU context and the plan
//! executor, coalesces queued jobs to the newest one, and reports
//! two-phase results (preview first, then validation) with a full
//! per-frame telemetry report (v0.2 WP1).

use chi_core::ResolvedViewport;
use chi_gpu::{GpuContext, GpuError};
use chi_planner::{
    plan_frame, CostSample, FrameObservation, FrameRoute, FrameRouter, HardwareProfile,
    PlannerConfig, RouterV0, RulesPlannerV1,
};
use chi_render::PlanExecutor;
use chi_telemetry::FrameReport;
use std::sync::mpsc::{Receiver, Sender, TryRecvError};
use std::time::Instant;

/// How the frame gets computed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlannerMode {
    /// The deterministic frame router picks the route (v0.2 WP2).
    Auto,
    /// Whole frame in one direct GPU f32 pass (baseline).
    DirectGpu,
    /// Deterministic rules planner over tiles.
    AdaptiveV1,
}

/// Recent measured costs feeding the router's predictions.
#[derive(Debug, Clone, Copy, Default)]
struct RouteMemory {
    previous_direct: Option<CostSample>,
    previous_adaptive: Option<CostSample>,
    previous_route: Option<FrameRoute>,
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

/// Worker messages: a preview arrives as soon as pixels exist; the
/// validated message finalizes telemetry for the same generation.
pub enum RenderOutcome {
    Preview {
        generation: u64,
        pixel_width: u32,
        pixel_height: u32,
        rgba: Vec<u8>,
        tiles: Vec<TileOverlayInfo>,
        strategy_summary: Vec<(String, u32)>,
    },
    Validated {
        generation: u64,
        report: Box<FrameReport>,
        mismatch_points: Vec<(u32, u32)>,
    },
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
                let mut rgba_buffer: Vec<u8> = Vec::new();
                let mut memory = RouteMemory::default();
                worker_loop(
                    &gpu,
                    &mut executor,
                    &mut rgba_buffer,
                    &mut memory,
                    &job_rx,
                    &result_tx,
                );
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
    rgba_buffer: &mut Vec<u8>,
    memory: &mut RouteMemory,
    jobs: &Receiver<RenderJob>,
    results: &Sender<RenderOutcome>,
) {
    while let Ok(mut job) = jobs.recv() {
        // Coalesce: drop every queued job except the newest. This is the
        // cancellation path for superseded requests.
        loop {
            match jobs.try_recv() {
                Ok(newer) => job = newer,
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => return,
            }
        }

        if let Err(err) = execute(gpu, executor, rgba_buffer, memory, &job, results) {
            tracing::error!(generation = job.generation, error = %err, "render failed");
        }
        job.egui_ctx.request_repaint();
    }
}

fn execute(
    gpu: &GpuContext,
    executor: &mut PlanExecutor,
    rgba_buffer: &mut Vec<u8>,
    memory: &mut RouteMemory,
    job: &RenderJob,
    results: &Sender<RenderOutcome>,
) -> Result<(), GpuError> {
    let request_start = Instant::now();
    let viewport = ResolvedViewport::from_center_f64(
        job.center_re,
        job.center_im,
        job.width,
        job.pixel_width,
        job.pixel_height,
    )
    .map_err(|e| GpuError::Device(format!("viewport: {e}")))?;

    let mut report = FrameReport {
        generation: job.generation,
        pixel_width: viewport.pixel_width,
        pixel_height: viewport.pixel_height,
        max_iterations: job.max_iterations,
        viewport_width: job.width,
        ..Default::default()
    };
    let mut tiles_overlay = Vec::new();
    let mut strategy_summary = Vec::new();

    // Route selection: manual modes force a route; Auto asks the
    // deterministic router with recent measured costs (v0.2 WP2).
    let (route, route_reason) = match job.mode {
        PlannerMode::DirectGpu => (FrameRoute::DirectGpu, "manual mode selection".to_owned()),
        PlannerMode::AdaptiveV1 => (FrameRoute::Adaptive, "manual mode selection".to_owned()),
        PlannerMode::Auto => {
            let router = RouterV0::default();
            let decision = router.route(
                &FrameObservation {
                    viewport_width: job.width,
                    pixel_width: viewport.pixel_width,
                    pixel_height: viewport.pixel_height,
                    max_iterations: job.max_iterations,
                    previous_direct: memory.previous_direct,
                    previous_adaptive: memory.previous_adaptive,
                    previous_route: memory.previous_route,
                },
                &HardwareProfile { has_gpu: true },
            );
            (decision.route, decision.reason)
        }
    };
    report.route.route = route.name().to_owned();
    report.route.reason = route_reason;

    let compute_start = Instant::now();
    let field = match route {
        FrameRoute::DirectGpu => {
            let (field, timing) = chi_gpu::render_direct_f32(gpu, &viewport, job.max_iterations)?;
            report.gpu = timing.phases();
            report.leaf_tiles = 1;
            report
                .pixels_by_strategy
                .insert("gpu_f32".to_owned(), field.statuses.len() as u64);
            field
        }
        FrameRoute::Adaptive | FrameRoute::Perturbation => {
            let config = PlannerConfig::default();
            let planner = RulesPlannerV1 {
                config: config.clone(),
            };
            let plan_start = Instant::now();
            let plan = plan_frame(&planner, &config, &viewport, job.max_iterations, &|d| {
                executor.is_cached(&viewport, d.id, job.max_iterations)
            });
            report.planning_ms = plan_start.elapsed().as_secs_f64() * 1e3;

            // Coverage consistency (WP1 acceptance): leaves tile the
            // frame exactly once. Checked in debug; a violation is a
            // planner bug that must never ship silently.
            #[cfg(debug_assertions)]
            {
                let leaves = plan
                    .tiles
                    .iter()
                    .filter(|t| t.strategy != chi_core::ComputeStrategy::Subdivide)
                    .map(|t| t.bounds);
                if let Err(err) = chi_telemetry::check_coverage(
                    leaves,
                    viewport.pixel_width,
                    viewport.pixel_height,
                ) {
                    tracing::error!(error = %err, "plan coverage violation");
                }
            }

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

            report.gpu = telemetry.gpu;
            report.cpu_ms = telemetry.cpu_ms + telemetry.classify_ms + telemetry.cache_ms;
            report.cpu_big_ms = telemetry.cpu_big_ms;
            report.reference_ms = telemetry.reference_ms;
            report.validation_ms =
                telemetry.classify_validation_ms + telemetry.perturbation_validation_ms;
            report.fallback_tiles = telemetry.perturbation_fallbacks + telemetry.classify_fallbacks;
            report.repaired_pixels = telemetry.pixel_repairs;
            report.big_pixel_evals = telemetry.big_pixel_evals;
            report.cache_hits = telemetry.cache_hits;
            report.pixels_by_strategy = telemetry.pixels_by_strategy;
            report.leaf_tiles = plan
                .tiles
                .iter()
                .filter(|t| t.strategy != chi_core::ComputeStrategy::Subdivide)
                .count() as u32;
            report.subdivision_markers = plan.tiles.len() as u32 - report.leaf_tiles;

            let mut summary: Vec<(String, u32)> = telemetry.tiles_by_strategy.into_iter().collect();
            summary.sort_by_key(|(_, count)| std::cmp::Reverse(*count));
            strategy_summary = summary;

            tiles_overlay = plan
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

    // Feed the router's memory with the measured compute cost.
    let compute_ms = compute_start.elapsed().as_secs_f64() * 1e3;
    let pixels = u64::from(viewport.pixel_width) * u64::from(viewport.pixel_height);
    let sample = CostSample {
        ms: compute_ms,
        pixels,
    };
    match route {
        FrameRoute::DirectGpu => memory.previous_direct = Some(sample),
        FrameRoute::Adaptive | FrameRoute::Perturbation => memory.previous_adaptive = Some(sample),
    }
    memory.previous_route = Some(route);

    report.unresolved_fraction = field.status_fraction(chi_core::PixelStatus::Unresolved);
    report.failure_fraction = field.status_fraction(chi_core::PixelStatus::NumericalFailure);

    // Preview phase: colorize and ship pixels before validation.
    report.colorize = chi_render::colorize_rgba8_into(&field, rgba_buffer);
    report.first_image_ms = request_start.elapsed().as_secs_f64() * 1e3;
    if results
        .send(RenderOutcome::Preview {
            generation: job.generation,
            pixel_width: viewport.pixel_width,
            pixel_height: viewport.pixel_height,
            rgba: rgba_buffer.clone(),
            tiles: tiles_overlay,
            strategy_summary,
        })
        .is_err()
    {
        return Ok(());
    }
    job.egui_ctx.request_repaint();

    // Validation phase: sparse f64-oracle comparison where the f64
    // oracle is valid (deep tiles were already big-oracle validated by
    // the executor).
    let mut mismatch_points = Vec::new();
    if job.width >= 1e-12 {
        let validate_start = Instant::now();
        let stride = (viewport.pixel_width / 48).max(8);
        let cmp = chi_cpu::compare_sampled(&field, &viewport, stride);
        report.validation_ms += validate_start.elapsed().as_secs_f64() * 1e3;
        report.validation_samples = cmp.samples;
        report.status_mismatch_rate = cmp.status_mismatch_rate();
        report.iteration_mismatch_rate = cmp.iteration_mismatch_rate();
        mismatch_points = cmp.mismatch_points;
    }
    report.validated_ms = request_start.elapsed().as_secs_f64() * 1e3;

    let _ = results.send(RenderOutcome::Validated {
        generation: job.generation,
        report: Box::new(report),
        mismatch_points,
    });
    Ok(())
}

//! Background render worker: owns the GPU context, coalesces queued
//! jobs to the newest one, and reports results with telemetry.

use chi_core::ResolvedViewport;
use chi_gpu::{GpuContext, GpuError};
use std::sync::mpsc::{Receiver, Sender, TryRecvError};
use std::time::Instant;

pub struct RenderJob {
    pub generation: u64,
    pub center_re: f64,
    pub center_im: f64,
    pub width: f64,
    pub pixel_width: u32,
    pub pixel_height: u32,
    pub max_iterations: u32,
    pub egui_ctx: eframe::egui::Context,
}

pub struct RenderOutcome {
    pub generation: u64,
    pub pixel_width: u32,
    pub pixel_height: u32,
    pub rgba: Vec<u8>,
    pub encode_ms: f64,
    pub execute_readback_ms: f64,
    pub colorize_ms: f64,
    pub validate_ms: f64,
    pub samples: u32,
    pub status_mismatch_rate: f64,
    pub iteration_mismatch_rate: f64,
    pub mismatch_points: Vec<(u32, u32)>,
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
            .spawn(move || worker_loop(&gpu, &job_rx, &result_tx))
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

fn worker_loop(gpu: &GpuContext, jobs: &Receiver<RenderJob>, results: &Sender<RenderOutcome>) {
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

        match execute(gpu, &job) {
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

fn execute(gpu: &GpuContext, job: &RenderJob) -> Result<RenderOutcome, GpuError> {
    let viewport = ResolvedViewport::from_center_f64(
        job.center_re,
        job.center_im,
        job.width,
        job.pixel_width,
        job.pixel_height,
    )
    .map_err(|e| GpuError::Device(format!("viewport: {e}")))?;

    let (field, timing) = chi_gpu::render_direct_f32(gpu, &viewport, job.max_iterations)?;

    let colorize_start = Instant::now();
    let rgba = chi_render::colorize_rgba8(&field);
    let colorize_ms = colorize_start.elapsed().as_secs_f64() * 1e3;

    // Sparse validation against the CPU f64 oracle: cheap relative to
    // the frame, and it keeps mismatch telemetry always-on.
    let validate_start = Instant::now();
    let stride = (viewport.pixel_width / 48).max(8);
    let report = chi_cpu::compare_sampled(&field, &viewport, stride);
    let validate_ms = validate_start.elapsed().as_secs_f64() * 1e3;

    Ok(RenderOutcome {
        generation: job.generation,
        pixel_width: viewport.pixel_width,
        pixel_height: viewport.pixel_height,
        rgba,
        encode_ms: timing.encode_ms,
        execute_readback_ms: timing.execute_readback_ms,
        colorize_ms,
        validate_ms,
        samples: report.samples,
        status_mismatch_rate: report.status_mismatch_rate(),
        iteration_mismatch_rate: report.iteration_mismatch_rate(),
        mismatch_points: report.mismatch_points,
    })
}

//! Ç-Mandel desktop research UI.
//!
//! v0.2 WP1: two-phase display (preview, then validation), full frame
//! telemetry ("where did every millisecond go?"), and JSONL session
//! recording for navigation analysis.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod worker;

use chi_telemetry::{FrameReport, SessionWriter};
use eframe::egui;
use std::time::Instant;
use worker::{PlannerMode, RenderJob, RenderOutcome, RenderWorker, TileOverlayInfo};

fn main() -> eframe::Result {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info")),
        )
        .init();

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Ç-Mandel")
            .with_inner_size([1440.0, 900.0]),
        ..Default::default()
    };

    eframe::run_native(
        "Ç-Mandel",
        options,
        Box::new(|_cc| Ok(Box::new(ChiApp::new()))),
    )
}

struct ChiApp {
    worker: Result<RenderWorker, String>,
    // Live navigation state in f64; valid for the shallow/moderate zooms
    // this app supports. Deep-zoom persistence stays decimal-string.
    center_re: f64,
    center_im: f64,
    width: f64,
    max_iterations: u32,
    mode: PlannerMode,
    show_mismatch_overlay: bool,
    show_tile_overlay: bool,
    generation: u64,
    request_started: Option<Instant>,
    render_pixels: (u32, u32),
    texture: Option<egui::TextureHandle>,
    texture_generation: u64,
    texture_ready_ms: f64,
    upload_ms: f64,
    mismatch_points: Vec<(u32, u32)>,
    tiles: Vec<TileOverlayInfo>,
    selected_tile: Option<TileOverlayInfo>,
    strategy_summary: Vec<(String, u32)>,
    report: Option<FrameReport>,
    stale_dropped: u64,
    session: Option<SessionWriter>,
    session_error: Option<String>,
    adapter: String,
}

fn strategy_color(strategy: &str) -> egui::Color32 {
    match strategy {
        "gpu_f32" => egui::Color32::from_rgb(80, 160, 255),
        "classify" => egui::Color32::from_rgb(80, 220, 120),
        "cpu_f64" => egui::Color32::from_rgb(255, 170, 60),
        "cpu_big" => egui::Color32::from_rgb(255, 80, 80),
        "gpu_pert" => egui::Color32::from_rgb(0, 220, 220),
        "cache" => egui::Color32::from_rgb(190, 120, 255),
        "subdivide" => egui::Color32::from_rgb(255, 255, 100),
        _ => egui::Color32::GRAY,
    }
}

impl ChiApp {
    fn new() -> Self {
        let worker = RenderWorker::spawn().map_err(|e| e.to_string());
        let adapter = worker
            .as_ref()
            .map(|w| w.adapter_name.clone())
            .unwrap_or_else(|_| "unavailable".to_owned());
        Self {
            worker,
            center_re: -0.5,
            center_im: 0.0,
            width: 3.5,
            max_iterations: 1000,
            mode: PlannerMode::Auto,
            show_mismatch_overlay: false,
            show_tile_overlay: true,
            generation: 0,
            request_started: None,
            render_pixels: (0, 0),
            texture: None,
            texture_generation: 0,
            texture_ready_ms: 0.0,
            upload_ms: 0.0,
            mismatch_points: Vec::new(),
            tiles: Vec::new(),
            selected_tile: None,
            strategy_summary: Vec::new(),
            report: None,
            stale_dropped: 0,
            session: None,
            session_error: None,
            adapter,
        }
    }

    fn request_render(&mut self, ctx: &egui::Context, pixels: (u32, u32)) {
        let Ok(worker) = &self.worker else { return };
        self.generation += 1;
        self.request_started = Some(Instant::now());
        self.render_pixels = pixels;
        worker.submit(RenderJob {
            generation: self.generation,
            center_re: self.center_re,
            center_im: self.center_im,
            width: self.width,
            pixel_width: pixels.0,
            pixel_height: pixels.1,
            max_iterations: self.max_iterations,
            mode: self.mode,
            egui_ctx: ctx.clone(),
        });
    }

    fn apply_outcome(&mut self, ctx: &egui::Context, outcome: RenderOutcome) {
        match outcome {
            RenderOutcome::Preview {
                generation,
                pixel_width,
                pixel_height,
                rgba,
                tiles,
                strategy_summary,
            } => {
                // Cancellation policy: a result older than the newest
                // request is stale and must never overwrite it.
                if generation < self.generation {
                    self.stale_dropped += 1;
                    return;
                }
                let upload_start = Instant::now();
                let image = egui::ColorImage::from_rgba_unmultiplied(
                    [pixel_width as usize, pixel_height as usize],
                    &rgba,
                );
                match &mut self.texture {
                    Some(texture) => texture.set(image, egui::TextureOptions::LINEAR),
                    None => {
                        self.texture = Some(ctx.load_texture(
                            "mandelbrot",
                            image,
                            egui::TextureOptions::LINEAR,
                        ));
                    }
                }
                self.upload_ms = upload_start.elapsed().as_secs_f64() * 1e3;
                self.texture_ready_ms = self
                    .request_started
                    .map(|t| t.elapsed().as_secs_f64() * 1e3)
                    .unwrap_or_default();
                self.texture_generation = generation;
                self.tiles = tiles;
                self.strategy_summary = strategy_summary;
                self.selected_tile = None;
            }
            RenderOutcome::Validated {
                generation,
                mut report,
                mismatch_points,
            } => {
                if generation < self.generation {
                    self.stale_dropped += 1;
                    return;
                }
                self.mismatch_points = mismatch_points;
                // Texture upload happened in the preview phase of this
                // same generation; fold it into the final report.
                if generation == self.texture_generation {
                    report.texture_ready_ms = self.texture_ready_ms;
                    report.colorize.upload_ms = self.upload_ms;
                }
                if let Some(session) = &mut self.session {
                    if let Err(err) = session.write(&report) {
                        self.session_error = Some(err.to_string());
                        self.session = None;
                    }
                }
                self.report = Some(*report);
            }
        }
    }

    fn toggle_session(&mut self) {
        if self.session.is_some() {
            self.session = None;
            return;
        }
        let path = std::path::PathBuf::from(format!(
            "results/sessions/session-gen{}.jsonl",
            self.generation
        ));
        match SessionWriter::open(&path) {
            Ok(writer) => {
                self.session = Some(writer);
                self.session_error = None;
            }
            Err(err) => self.session_error = Some(err.to_string()),
        }
    }

    fn side_panel(&mut self, ctx: &egui::Context) {
        egui::SidePanel::right("telemetry")
            .default_width(310.0)
            .show(ctx, |ui| {
                ui.heading("Ç-Mandel");
                ui.label(chi_core::MOTTO);
                ui.label(chi_core::CURRENT_MILESTONE);
                ui.separator();

                ui.label(format!("GPU: {}", self.adapter));
                if let Err(err) = &self.worker {
                    ui.colored_label(egui::Color32::RED, format!("GPU unavailable: {err}"));
                }
                ui.separator();

                ui.label("Viewport");
                ui.monospace(format!("re {:+.15}", self.center_re));
                ui.monospace(format!("im {:+.15}", self.center_im));
                ui.monospace(format!("w  {:.3e}", self.width));
                ui.monospace(format!("zoom 10^{:.2}", (3.5 / self.width).log10()));

                let mut changed = false;
                ui.separator();
                let mode_before = self.mode;
                egui::ComboBox::from_label("Planner")
                    .selected_text(match self.mode {
                        PlannerMode::Auto => "Auto (frame router)",
                        PlannerMode::DirectGpu => "Direct GPU (baseline)",
                        PlannerMode::AdaptiveV1 => "Adaptive rules-v1",
                    })
                    .show_ui(ui, |ui| {
                        ui.selectable_value(
                            &mut self.mode,
                            PlannerMode::Auto,
                            "Auto (frame router)",
                        );
                        ui.selectable_value(
                            &mut self.mode,
                            PlannerMode::DirectGpu,
                            "Direct GPU (baseline)",
                        );
                        ui.selectable_value(
                            &mut self.mode,
                            PlannerMode::AdaptiveV1,
                            "Adaptive rules-v1",
                        );
                    });
                changed |= self.mode != mode_before;

                ui.label("Max iterations");
                changed |= ui
                    .add(egui::Slider::new(&mut self.max_iterations, 100..=20000).logarithmic(true))
                    .changed();
                ui.checkbox(&mut self.show_tile_overlay, "Strategy overlay");
                ui.checkbox(&mut self.show_mismatch_overlay, "Mismatch overlay");
                ui.horizontal(|ui| {
                    if ui
                        .button(if self.session.is_some() {
                            "Stop session recording"
                        } else {
                            "Record session (JSONL)"
                        })
                        .clicked()
                    {
                        self.toggle_session();
                    }
                    if let Some(session) = &self.session {
                        ui.label(format!("{} frames", session.frames_written));
                    }
                });
                if let Some(err) = &self.session_error {
                    ui.colored_label(egui::Color32::RED, format!("session: {err}"));
                }
                if ui.button("Reset view").clicked() {
                    self.center_re = -0.5;
                    self.center_im = 0.0;
                    self.width = 3.5;
                    changed = true;
                }
                if changed {
                    self.request_render(ctx, self.render_pixels);
                }

                ui.separator();
                ui.label("Frame report");
                if let Some(r) = &self.report {
                    ui.monospace(format!("route       {}", r.route.route));
                    ui.label(format!("reason: {}", r.route.reason));
                    ui.monospace(format!("first img   {:7.2} ms", r.first_image_ms));
                    ui.monospace(format!("tex ready   {:7.2} ms", r.texture_ready_ms));
                    ui.monospace(format!("validated   {:7.2} ms", r.validated_ms));
                    ui.separator();
                    ui.monospace(format!("planning    {:7.2} ms", r.planning_ms));
                    ui.monospace(format!(
                        "gpu e/w/r   {:5.2}/{:5.2}/{:5.2}",
                        r.gpu.encode_ms, r.gpu.wait_ms, r.gpu.readback_ms
                    ));
                    ui.monospace(format!(
                        "gpu batches {:3} dispatches {:5}",
                        r.gpu.batches, r.gpu.dispatches
                    ));
                    ui.monospace(format!("cpu         {:7.2} ms", r.cpu_ms));
                    ui.monospace(format!("cpu big     {:7.2} ms", r.cpu_big_ms));
                    ui.monospace(format!("reference   {:7.2} ms", r.reference_ms));
                    ui.monospace(format!("validation  {:7.2} ms", r.validation_ms));
                    ui.monospace(format!(
                        "colorize a/p/u {:4.2}/{:5.2}/{:5.2}",
                        r.colorize.alloc_ms, r.colorize.palette_ms, r.colorize.upload_ms
                    ));
                    ui.monospace(format!("unattributed{:7.2} ms", r.unattributed_ms()));
                    ui.separator();
                    ui.monospace(format!(
                        "leaves {:5}  subdiv {:4}",
                        r.leaf_tiles, r.subdivision_markers
                    ));
                    ui.monospace(format!(
                        "samples {:4} mism {:.4}/{:.4}",
                        r.validation_samples, r.status_mismatch_rate, r.iteration_mismatch_rate
                    ));
                    ui.monospace(format!(
                        "fallbk {:3} repair {:4} big {:5}",
                        r.fallback_tiles, r.repaired_pixels, r.big_pixel_evals
                    ));
                    ui.monospace(format!(
                        "cache hits {:4}  unresolved {:.4}",
                        r.cache_hits, r.unresolved_fraction
                    ));
                }
                ui.monospace(format!("generation  {:7}", self.generation));
                ui.monospace(format!("stale drop  {:7}", self.stale_dropped));
                if self.texture_generation < self.generation {
                    ui.spinner();
                }

                if !self.strategy_summary.is_empty() {
                    ui.separator();
                    ui.label("Tiles by strategy");
                    for (name, count) in &self.strategy_summary {
                        ui.horizontal(|ui| {
                            let (rect, _) = ui
                                .allocate_exact_size(egui::vec2(10.0, 10.0), egui::Sense::hover());
                            ui.painter().rect_filled(rect, 2.0, strategy_color(name));
                            ui.monospace(format!("{name:<10} {count}"));
                        });
                    }
                }

                if let Some(tile) = &self.selected_tile {
                    ui.separator();
                    ui.label("Tile inspector");
                    ui.monospace(format!(
                        "level {} @ ({}, {}) {}x{}",
                        tile.level,
                        tile.bounds.pixel_x,
                        tile.bounds.pixel_y,
                        tile.bounds.width,
                        tile.bounds.height
                    ));
                    ui.monospace(format!("strategy: {}", tile.strategy));
                    ui.monospace(format!("iterations: {}", tile.max_iterations));
                    ui.label(format!("reason: {}", tile.reason));
                }
            });
    }
}

impl eframe::App for ChiApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        // Drain any completed renders first.
        let outcomes: Vec<RenderOutcome> = match &self.worker {
            Ok(worker) => worker.try_results(),
            Err(_) => Vec::new(),
        };
        for outcome in outcomes {
            self.apply_outcome(ctx, outcome);
        }

        self.side_panel(ctx);

        egui::CentralPanel::default().show(ctx, |ui| {
            let size = ui.available_size();
            let (rect, response) = ui.allocate_exact_size(size, egui::Sense::click_and_drag());

            let pixels = (
                (rect.width() * ctx.pixels_per_point()).round() as u32,
                (rect.height() * ctx.pixels_per_point()).round() as u32,
            );
            if pixels.0 == 0 || pixels.1 == 0 {
                return;
            }

            // First frame, or panel resized: request at the new size.
            if self.render_pixels != pixels {
                self.request_render(ctx, pixels);
            }

            let mut changed = false;
            // Complex units per screen point at display scale.
            let units_per_point = self.width / f64::from(rect.width());

            if response.dragged() {
                let delta = response.drag_delta();
                if delta != egui::Vec2::ZERO {
                    self.center_re -= f64::from(delta.x) * units_per_point;
                    self.center_im += f64::from(delta.y) * units_per_point;
                    changed = true;
                }
            }

            if response.clicked() {
                if let Some(pos) = response.interact_pointer_pos() {
                    let (pw, ph) = self.render_pixels;
                    let px = ((pos.x - rect.min.x) / rect.width() * pw as f32) as u32;
                    let py = ((pos.y - rect.min.y) / rect.height() * ph as f32) as u32;
                    // Deepest (leaf) tile containing the click wins.
                    self.selected_tile = self
                        .tiles
                        .iter()
                        .filter(|t| {
                            t.strategy != "subdivide"
                                && px >= t.bounds.pixel_x
                                && px < t.bounds.pixel_x + t.bounds.width
                                && py >= t.bounds.pixel_y
                                && py < t.bounds.pixel_y + t.bounds.height
                        })
                        .max_by_key(|t| t.level)
                        .cloned();
                }
            }

            if let Some(pointer) = response.hover_pos() {
                let (scroll, zoom_gesture) =
                    ui.input(|i| (i.raw_scroll_delta.y, f64::from(i.zoom_delta())));
                let mut factor = 1.0 / zoom_gesture;
                if scroll != 0.0 {
                    factor *= (0.9985_f64).powf(f64::from(scroll));
                }
                if (factor - 1.0).abs() > 1e-9 {
                    // Keep the complex point under the cursor fixed.
                    let frac_x = f64::from(pointer.x - rect.min.x) / f64::from(rect.width());
                    let frac_y = f64::from(pointer.y - rect.min.y) / f64::from(rect.height());
                    let height = self.width * f64::from(rect.height()) / f64::from(rect.width());
                    let cursor_re = self.center_re + (frac_x - 0.5) * self.width;
                    let cursor_im = self.center_im - (frac_y - 0.5) * height;
                    self.width *= factor;
                    let new_height = height * factor;
                    self.center_re = cursor_re - (frac_x - 0.5) * self.width;
                    self.center_im = cursor_im + (frac_y - 0.5) * new_height;
                    changed = true;
                }
            }

            if changed {
                self.request_render(ctx, pixels);
            }

            let painter = ui.painter_at(rect);
            match &self.texture {
                Some(texture) => {
                    painter.image(
                        texture.id(),
                        rect,
                        egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                        egui::Color32::WHITE,
                    );
                }
                None => {
                    painter.rect_filled(rect, 0.0, egui::Color32::from_gray(24));
                    painter.text(
                        rect.center(),
                        egui::Align2::CENTER_CENTER,
                        if self.worker.is_ok() {
                            "rendering..."
                        } else {
                            "GPU unavailable"
                        },
                        egui::FontId::proportional(16.0),
                        egui::Color32::from_gray(180),
                    );
                }
            }

            let (pw, ph) = self.render_pixels;
            let to_screen = |px: u32, py: u32| -> egui::Pos2 {
                egui::pos2(
                    rect.min.x + rect.width() * px as f32 / pw as f32,
                    rect.min.y + rect.height() * py as f32 / ph as f32,
                )
            };

            if self.show_tile_overlay && pw > 0 && ph > 0 {
                for tile in &self.tiles {
                    if tile.strategy == "subdivide" {
                        continue;
                    }
                    let min = to_screen(tile.bounds.pixel_x, tile.bounds.pixel_y);
                    let max = to_screen(
                        tile.bounds.pixel_x + tile.bounds.width,
                        tile.bounds.pixel_y + tile.bounds.height,
                    );
                    painter.rect_stroke(
                        egui::Rect::from_min_max(min, max),
                        0.0,
                        egui::Stroke::new(1.0_f32, strategy_color(tile.strategy)),
                        egui::StrokeKind::Inside,
                    );
                }
                if let Some(tile) = &self.selected_tile {
                    let min = to_screen(tile.bounds.pixel_x, tile.bounds.pixel_y);
                    let max = to_screen(
                        tile.bounds.pixel_x + tile.bounds.width,
                        tile.bounds.pixel_y + tile.bounds.height,
                    );
                    painter.rect_stroke(
                        egui::Rect::from_min_max(min, max),
                        0.0,
                        egui::Stroke::new(2.5_f32, egui::Color32::WHITE),
                        egui::StrokeKind::Inside,
                    );
                }
            }

            if self.show_mismatch_overlay && !self.mismatch_points.is_empty() && pw > 0 && ph > 0 {
                for &(px, py) in &self.mismatch_points {
                    painter.circle_stroke(
                        to_screen(px, py),
                        3.0,
                        egui::Stroke::new(1.5_f32, egui::Color32::RED),
                    );
                }
            }
        });
    }
}

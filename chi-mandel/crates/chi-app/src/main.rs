//! Ç-Mandel desktop research UI.
//!
//! Milestone 3: adaptive planner mode with strategy overlay and a
//! per-tile research inspector, on top of the Milestone 2 interactive
//! GPU navigation (pan/zoom, cancellation, mismatch telemetry).

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod worker;

use eframe::egui;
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

struct Telemetry {
    gpu_ms: f64,
    cpu_ms: f64,
    planning_ms: f64,
    colorize_ms: f64,
    validate_ms: f64,
    samples: u32,
    status_mismatch_rate: f64,
    iteration_mismatch_rate: f64,
    strategy_summary: Vec<(String, u32)>,
    classify_fallbacks: u32,
    cache_hits: u32,
    stale_dropped: u64,
}

struct ChiApp {
    worker: Result<RenderWorker, String>,
    // Live navigation state in f64; valid for the shallow/moderate zooms
    // this milestone supports. Deep-zoom persistence stays decimal-string.
    center_re: f64,
    center_im: f64,
    width: f64,
    max_iterations: u32,
    mode: PlannerMode,
    show_mismatch_overlay: bool,
    show_tile_overlay: bool,
    generation: u64,
    render_pixels: (u32, u32),
    texture: Option<egui::TextureHandle>,
    texture_generation: u64,
    mismatch_points: Vec<(u32, u32)>,
    tiles: Vec<TileOverlayInfo>,
    selected_tile: Option<TileOverlayInfo>,
    telemetry: Option<Telemetry>,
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
            mode: PlannerMode::AdaptiveV1,
            show_mismatch_overlay: false,
            show_tile_overlay: true,
            generation: 0,
            render_pixels: (0, 0),
            texture: None,
            texture_generation: 0,
            mismatch_points: Vec::new(),
            tiles: Vec::new(),
            selected_tile: None,
            telemetry: None,
            adapter,
        }
    }

    fn request_render(&mut self, ctx: &egui::Context, pixels: (u32, u32)) {
        let Ok(worker) = &self.worker else { return };
        self.generation += 1;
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
        // Cancellation policy: a result older than the newest request is
        // stale and must never overwrite a newer viewport (plan §9.4).
        if outcome.generation < self.generation {
            if let Some(t) = &mut self.telemetry {
                t.stale_dropped += 1;
            }
            return;
        }
        let image = egui::ColorImage::from_rgba_unmultiplied(
            [outcome.pixel_width as usize, outcome.pixel_height as usize],
            &outcome.rgba,
        );
        match &mut self.texture {
            Some(texture) => texture.set(image, egui::TextureOptions::LINEAR),
            None => {
                self.texture =
                    Some(ctx.load_texture("mandelbrot", image, egui::TextureOptions::LINEAR));
            }
        }
        self.texture_generation = outcome.generation;
        self.mismatch_points = outcome.mismatch_points;
        self.tiles = outcome.tiles;
        self.selected_tile = None;
        let stale_dropped = self.telemetry.as_ref().map_or(0, |t| t.stale_dropped);
        self.telemetry = Some(Telemetry {
            gpu_ms: outcome.gpu_ms,
            cpu_ms: outcome.cpu_ms,
            planning_ms: outcome.planning_ms,
            colorize_ms: outcome.colorize_ms,
            validate_ms: outcome.validate_ms,
            samples: outcome.samples,
            status_mismatch_rate: outcome.status_mismatch_rate,
            iteration_mismatch_rate: outcome.iteration_mismatch_rate,
            strategy_summary: outcome.strategy_summary,
            classify_fallbacks: outcome.classify_fallbacks,
            cache_hits: outcome.cache_hits,
            stale_dropped,
        });
    }

    fn side_panel(&mut self, ctx: &egui::Context) {
        egui::SidePanel::right("telemetry")
            .default_width(300.0)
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
                        PlannerMode::DirectGpu => "Direct GPU (baseline)",
                        PlannerMode::AdaptiveV1 => "Adaptive rules-v1",
                    })
                    .show_ui(ui, |ui| {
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
                ui.label("Telemetry");
                if let Some(t) = &self.telemetry {
                    ui.monospace(format!("planning    {:7.2} ms", t.planning_ms));
                    ui.monospace(format!("gpu         {:7.2} ms", t.gpu_ms));
                    ui.monospace(format!("cpu         {:7.2} ms", t.cpu_ms));
                    ui.monospace(format!("colorize    {:7.2} ms", t.colorize_ms));
                    ui.monospace(format!("validate    {:7.2} ms", t.validate_ms));
                    ui.monospace(format!("samples     {:7}", t.samples));
                    ui.monospace(format!("status mism {:7.4}", t.status_mismatch_rate));
                    ui.monospace(format!("iter mism   {:7.4}", t.iteration_mismatch_rate));
                    ui.monospace(format!("cache hits  {:7}", t.cache_hits));
                    ui.monospace(format!("cls fallbk  {:7}", t.classify_fallbacks));
                    ui.monospace(format!("stale drop  {:7}", t.stale_dropped));
                    if !t.strategy_summary.is_empty() {
                        ui.separator();
                        ui.label("Tiles by strategy");
                        for (name, count) in &t.strategy_summary {
                            ui.horizontal(|ui| {
                                let (rect, _) = ui.allocate_exact_size(
                                    egui::vec2(10.0, 10.0),
                                    egui::Sense::hover(),
                                );
                                ui.painter().rect_filled(rect, 2.0, strategy_color(name));
                                ui.monospace(format!("{name:<10} {count}"));
                            });
                        }
                    }
                }
                ui.monospace(format!("generation  {:7}", self.generation));
                if self.texture_generation < self.generation {
                    ui.spinner();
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

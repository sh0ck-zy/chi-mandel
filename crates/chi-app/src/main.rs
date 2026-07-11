//! Ç-Mandel desktop research UI.
//!
//! Milestone 0 shows the project title, motto, current milestone, and a
//! placeholder viewport. No Mandelbrot mathematics yet.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use eframe::egui;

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
            .with_inner_size([1024.0, 768.0]),
        ..Default::default()
    };

    eframe::run_native(
        "Ç-Mandel",
        options,
        Box::new(|_cc| Ok(Box::new(ChiApp::default()))),
    )
}

#[derive(Default)]
struct ChiApp {}

impl eframe::App for ChiApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        egui::TopBottomPanel::top("header").show(ctx, |ui| {
            ui.heading("Ç-Mandel");
            ui.label(chi_core::MOTTO);
            ui.label(chi_core::CURRENT_MILESTONE);
        });

        egui::CentralPanel::default().show(ctx, |ui| {
            let (rect, _response) =
                ui.allocate_exact_size(ui.available_size(), egui::Sense::hover());
            let painter = ui.painter_at(rect);
            painter.rect_filled(rect, 0.0, egui::Color32::from_gray(24));
            painter.rect_stroke(
                rect.shrink(8.0),
                4.0,
                egui::Stroke::new(1.0_f32, egui::Color32::from_gray(96)),
                egui::StrokeKind::Inside,
            );
            painter.text(
                rect.center(),
                egui::Align2::CENTER_CENTER,
                "Viewport placeholder — rendering arrives in Milestone 1 (CPU) and Milestone 2 (GPU).",
                egui::FontId::proportional(16.0),
                egui::Color32::from_gray(180),
            );
        });
    }
}

//! The per-frame report.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// GPU time split by phase, per batch, summed over the frame.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub struct GpuPhaseTiming {
    /// Command encoding and pipeline/bind setup on the CPU timeline.
    pub encode_ms: f64,
    /// Submit until the mapped staging buffer is ready (GPU execution
    /// plus scheduling; Metal exposes no finer split through wgpu here).
    pub wait_ms: f64,
    /// Copying mapped bytes into the scientific field.
    pub readback_ms: f64,
    /// Number of dispatch calls issued.
    pub dispatches: u32,
    /// Number of queue submissions (batches).
    pub batches: u32,
}

impl GpuPhaseTiming {
    pub fn total_ms(&self) -> f64 {
        self.encode_ms + self.wait_ms + self.readback_ms
    }

    pub fn accumulate(&mut self, other: &GpuPhaseTiming) {
        self.encode_ms += other.encode_ms;
        self.wait_ms += other.wait_ms;
        self.readback_ms += other.readback_ms;
        self.dispatches += other.dispatches;
        self.batches += other.batches;
    }
}

/// Colorization cost split.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub struct ColorizeTiming {
    /// Output buffer allocation (0 when a persistent buffer is reused).
    pub alloc_ms: f64,
    /// Palette math over all pixels.
    pub palette_ms: f64,
    /// Texture preparation/upload (measured at the display layer).
    pub upload_ms: f64,
}

/// Frame-router decision, present from WP2 onward.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct RouteInfo {
    pub route: String,
    pub reason: String,
}

/// Everything one frame cost, and what it produced.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct FrameReport {
    pub generation: u64,
    pub pixel_width: u32,
    pub pixel_height: u32,
    pub max_iterations: u32,
    pub viewport_width: f64,
    pub route: RouteInfo,

    // --- primary user metrics (v0.2 WP1) ---
    /// Request to colorized pixels ready for texture upload.
    pub first_image_ms: f64,
    /// Request to validation complete (fallbacks included).
    pub validated_ms: f64,
    /// Request to texture uploaded (filled by the display layer).
    pub texture_ready_ms: f64,

    // --- phase breakdown ---
    pub planning_ms: f64,
    pub gpu: GpuPhaseTiming,
    pub cpu_ms: f64,
    pub cpu_big_ms: f64,
    pub reference_ms: f64,
    pub validation_ms: f64,
    pub colorize: ColorizeTiming,

    // --- work counters ---
    pub leaf_tiles: u32,
    pub subdivision_markers: u32,
    pub pixels_by_strategy: HashMap<String, u64>,
    pub validation_samples: u32,
    pub fallback_tiles: u32,
    pub repaired_pixels: u32,
    pub big_pixel_evals: u64,
    pub cache_hits: u32,
    /// Pixels reused from the spatial cache (WP4).
    pub reused_pixels: u64,

    // --- quality ---
    pub status_mismatch_rate: f64,
    pub iteration_mismatch_rate: f64,
    pub unresolved_fraction: f64,
    pub failure_fraction: f64,
}

impl FrameReport {
    /// Milliseconds not attributed to any measured phase; large values
    /// mean the report is lying and instrumentation must improve.
    pub fn unattributed_ms(&self) -> f64 {
        self.validated_ms
            - (self.planning_ms
                + self.gpu.total_ms()
                + self.cpu_ms
                + self.cpu_big_ms
                + self.reference_ms
                + self.validation_ms
                + self.colorize.alloc_ms
                + self.colorize.palette_ms)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn report_round_trips_as_json_line() {
        let mut report = FrameReport {
            generation: 7,
            pixel_width: 640,
            pixel_height: 480,
            validated_ms: 12.5,
            planning_ms: 2.0,
            ..Default::default()
        };
        report
            .pixels_by_strategy
            .insert("gpu_f32".to_owned(), 307_200);
        let line = serde_json::to_string(&report).expect("serializes");
        assert!(!line.contains('\n'));
        let back: FrameReport = serde_json::from_str(&line).expect("deserializes");
        assert_eq!(back.generation, 7);
        assert_eq!(back.pixels_by_strategy["gpu_f32"], 307_200);
    }

    #[test]
    fn unattributed_time_is_the_residual() {
        let report = FrameReport {
            validated_ms: 10.0,
            planning_ms: 2.0,
            cpu_ms: 3.0,
            ..Default::default()
        };
        assert!((report.unattributed_ms() - 5.0).abs() < 1e-12);
    }
}

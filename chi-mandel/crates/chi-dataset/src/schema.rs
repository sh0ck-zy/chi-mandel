//! Dataset schema: suite declaration (input) and manifest (output).

use serde::{Deserialize, Serialize};

/// Bump on any observable change to exported bytes or semantics.
pub const SCHEMA_VERSION: u32 = 1;

/// A location family: one anchor coordinate expanded into a viewport
/// pyramid. Families are the unit of train/test splitting (track doc
/// §7.4) — never split levels of one family across sets.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FamilySpec {
    pub family_id: String,
    /// Workload class: full_set, exterior, interior, boundary,
    /// moderate_deep, filament, minibrot...
    pub class: String,
    pub center_re: String,
    pub center_im: String,
    /// Width of pyramid level 0, as a decimal string.
    pub base_width: String,
    /// Number of pyramid levels; level i has width base_width / 2^i.
    pub levels: u32,
    pub pixel_width: u32,
    pub pixel_height: u32,
    pub max_iterations: u32,
}

/// Input suite for the exporter.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DatasetSuite {
    pub name: String,
    pub families: Vec<FamilySpec>,
}

/// Per-sample metadata, serialized as metadata.json inside the sample
/// directory and echoed in the manifest.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SampleMeta {
    pub sample_id: String,
    pub family_id: String,
    pub class: String,
    pub level: u32,
    /// Exact decimal coordinate strings — never f64 (track restrictions).
    pub center_re: String,
    pub center_im: String,
    pub width: String,
    pub zoom_log10: f64,
    pub pixel_width: u32,
    pub pixel_height: u32,
    pub max_iterations: u32,
    pub precision_bits: u32,
    /// Which teacher produced the field: "cpu_f64" or "cpu_big".
    pub teacher: String,
    pub parent_sample_id: Option<String>,
    pub child_sample_ids: Vec<String>,
    /// Fraction of pixels flagged by the boundary-importance mask.
    pub boundary_fraction: f64,
    pub status_counts: StatusCounts,
    /// FNV-1a checksums of each exported array's raw little-endian
    /// bytes, for Python round-trip verification.
    pub checksums: Checksums,
    /// Spot values at deterministic pixel positions for strong
    /// round-trip verification (positions: corners and center).
    pub spot_checks: Vec<SpotCheck>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct StatusCounts {
    pub escaped: u64,
    pub interior_candidate: u64,
    pub unresolved: u64,
    pub numerical_failure: u64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Checksums {
    pub status: String,
    pub iterations: String,
    pub iter_norm: String,
    pub smooth_norm: String,
    pub valid_smooth: String,
    pub boundary: String,
    pub confidence: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SpotCheck {
    pub px: u32,
    pub py: u32,
    pub status: u8,
    pub iteration: u32,
    pub smooth_norm: f32,
}

/// Top-level manifest.json.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DatasetManifest {
    pub schema_version: u32,
    pub name: String,
    pub generator: GeneratorDescriptor,
    pub channels: Vec<ChannelDescriptor>,
    pub samples: Vec<SampleMeta>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GeneratorDescriptor {
    pub formula: String,
    pub escape_radius_sqr: f64,
    pub smooth_formula: String,
    pub renderer_commit: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChannelDescriptor {
    pub file: String,
    pub dtype: String,
    pub description: String,
}

pub fn channel_descriptors() -> Vec<ChannelDescriptor> {
    let mk = |file: &str, dtype: &str, description: &str| ChannelDescriptor {
        file: file.to_owned(),
        dtype: dtype.to_owned(),
        description: description.to_owned(),
    };
    vec![
        mk(
            "status.npy",
            "u1",
            "0=escaped 1=interior_candidate 2=unresolved 3=numerical_failure",
        ),
        mk(
            "iterations.npy",
            "u4",
            "escape iteration n (max_iterations for non-escaped)",
        ),
        mk("iter_norm.npy", "f4", "q = n / n_max in [0,1]"),
        mk(
            "smooth_norm.npy",
            "f4",
            "u = log(1+nu) / log(1+nu_max) for escaped pixels, 0 elsewhere; see valid_smooth",
        ),
        mk(
            "valid_smooth.npy",
            "u1",
            "1 where smooth_norm is a valid escaped-pixel value",
        ),
        mk(
            "boundary.npy",
            "f4",
            "boundary importance in [0,1]: 3x3 mean of classification-transition indicator",
        ),
        mk(
            "confidence.npy",
            "u1",
            "teacher confidence: 2=exact-rendered, 0=unresolved/failed pixel",
        ),
    ]
}

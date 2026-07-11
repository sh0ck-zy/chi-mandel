//! Dataset export: render each pyramid level with the exact teacher and
//! write versioned, chunk-per-sample NPY arrays plus metadata.

use crate::npy::{write_npy_f32, write_npy_u32, write_npy_u8};
use crate::schema::{
    channel_descriptors, Checksums, DatasetManifest, DatasetSuite, GeneratorDescriptor, SampleMeta,
    SpotCheck, StatusCounts, SCHEMA_VERSION,
};
use chi_core::{PixelStatus, ScientificField, Viewport};
use chi_numerics::PrecisionGuard;
use std::fs::File;
use std::io::BufWriter;
use std::path::Path;

#[derive(Debug, thiserror::Error)]
pub enum ExportError {
    #[error("viewport: {0}")]
    Viewport(#[from] chi_core::ViewportError),
    #[error("writing {path}: {source}")]
    Io {
        path: String,
        source: std::io::Error,
    },
    #[error("serializing metadata: {0}")]
    Json(#[from] serde_json::Error),
    #[error("width {0:?} is not a decimal number")]
    BadWidth(String),
}

#[derive(Debug, Clone, Copy)]
pub struct ExportProgress {
    pub samples_done: u32,
    pub samples_total: u32,
}

/// FNV-1a over raw bytes, hex-encoded; mirrored by the Python reader.
fn fnv1a_hex(bytes: &[u8]) -> String {
    let mut h: u64 = 0xcbf29ce484222325;
    for &b in bytes {
        h ^= u64::from(b);
        h = h.wrapping_mul(0x100000001b3);
    }
    format!("{h:016x}")
}

/// Halve a decimal-string width `level` times without going through
/// f64: parse at generous precision and divide by 2^level exactly.
fn width_at_level(base_width: &str, level: u32) -> Result<String, ExportError> {
    let parsed = chi_numerics::parse_decimal(base_width, 256)
        .map_err(|_| ExportError::BadWidth(base_width.to_owned()))?;
    let scaled = parsed >> level; // division by 2^level is exact
    Ok(scaled.to_string())
}

/// Render one sample with the exact teacher. Below f64 pixel resolution
/// the arbitrary-precision path is used; both are direct (no planner,
/// no perturbation): the dataset must be teacher-grade.
fn render_teacher(viewport: &Viewport, max_iterations: u32) -> (ScientificField, String, u32) {
    let resolved = viewport
        .resolve_f64()
        .expect("suite viewports are validated before rendering");
    let bits = chi_cpu::viewport_precision_bits(viewport, &PrecisionGuard::default());
    if resolved.width >= 1e-12 {
        (
            chi_cpu::render_direct_f64(&resolved, max_iterations),
            "cpu_f64".to_owned(),
            53,
        )
    } else {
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
        (field, "cpu_big".to_owned(), bits)
    }
}

struct Channels {
    status: Vec<u8>,
    iterations: Vec<u32>,
    iter_norm: Vec<f32>,
    smooth_norm: Vec<f32>,
    valid_smooth: Vec<u8>,
    boundary: Vec<f32>,
    confidence: Vec<u8>,
}

/// Derive the training channels from a scientific field (track doc §4).
fn derive_channels(field: &ScientificField) -> Channels {
    let len = field.statuses.len();
    let w = field.width as usize;
    let h = field.height as usize;
    let n_max = field.max_iterations as f32;

    let status: Vec<u8> = field.statuses.iter().map(|s| *s as u8).collect();
    let iterations = field.iterations.clone();
    let iter_norm: Vec<f32> = field.iterations.iter().map(|n| *n as f32 / n_max).collect();

    // u = log(1+nu) / log(1+nu_max), valid only for escaped pixels.
    let nu_max = f64::from(field.max_iterations) + 1.0;
    let log_nu_max = (1.0 + nu_max).ln();
    let mut smooth_norm = vec![0.0f32; len];
    let mut valid_smooth = vec![0u8; len];
    for i in 0..len {
        if field.statuses[i] == PixelStatus::Escaped {
            let nu = f64::from(field.smooth[i]).max(0.0);
            smooth_norm[i] = ((1.0 + nu).ln() / log_nu_max) as f32;
            valid_smooth[i] = 1;
        }
    }

    // Boundary importance: indicator of 4-neighbor classification
    // transitions, then a 3x3 box mean to spread importance one pixel
    // outward (track doc §8.2 boundary weighting).
    let escaped: Vec<bool> = field
        .statuses
        .iter()
        .map(|s| *s == PixelStatus::Escaped)
        .collect();
    let mut transition = vec![0.0f32; len];
    for y in 0..h {
        for x in 0..w {
            let i = y * w + x;
            let here = escaped[i];
            let differs = (x + 1 < w && escaped[i + 1] != here)
                || (x > 0 && escaped[i - 1] != here)
                || (y + 1 < h && escaped[i + w] != here)
                || (y > 0 && escaped[i - w] != here);
            if differs {
                transition[i] = 1.0;
            }
        }
    }
    let mut boundary = vec![0.0f32; len];
    for y in 0..h {
        for x in 0..w {
            let mut sum = 0.0f32;
            let mut count = 0.0f32;
            for dy in -1i64..=1 {
                for dx in -1i64..=1 {
                    let nx = x as i64 + dx;
                    let ny = y as i64 + dy;
                    if nx >= 0 && ny >= 0 && (nx as usize) < w && (ny as usize) < h {
                        sum += transition[ny as usize * w + nx as usize];
                        count += 1.0;
                    }
                }
            }
            boundary[y * w + x] = sum / count;
        }
    }

    let confidence: Vec<u8> = field
        .statuses
        .iter()
        .map(|s| match s {
            PixelStatus::Escaped | PixelStatus::InteriorCandidate => 2,
            _ => 0,
        })
        .collect();

    Channels {
        status,
        iterations,
        iter_norm,
        smooth_norm,
        valid_smooth,
        boundary,
        confidence,
    }
}

fn write_channels(
    dir: &Path,
    field: &ScientificField,
    ch: &Channels,
) -> Result<Checksums, ExportError> {
    let io_err = |path: &Path, source: std::io::Error| ExportError::Io {
        path: path.display().to_string(),
        source,
    };
    let (w, h) = (field.width, field.height);

    let mut sums = Checksums::default();
    let write = |name: &str,
                     writer: &dyn Fn(&mut Vec<u8>) -> std::io::Result<()>|
     -> Result<String, ExportError> {
        let path = dir.join(name);
        let mut buffer = Vec::new();
        writer(&mut buffer).map_err(|e| io_err(&path, e))?;
        std::fs::write(&path, &buffer).map_err(|e| io_err(&path, e))?;
        Ok(fnv1a_hex(&buffer))
    };

    sums.status = write("status.npy", &|b| write_npy_u8(b, h, w, &ch.status))?;
    sums.iterations = write("iterations.npy", &|b| {
        write_npy_u32(b, h, w, &ch.iterations)
    })?;
    sums.iter_norm = write("iter_norm.npy", &|b| write_npy_f32(b, h, w, &ch.iter_norm))?;
    sums.smooth_norm = write("smooth_norm.npy", &|b| {
        write_npy_f32(b, h, w, &ch.smooth_norm)
    })?;
    sums.valid_smooth = write("valid_smooth.npy", &|b| {
        write_npy_u8(b, h, w, &ch.valid_smooth)
    })?;
    sums.boundary = write("boundary.npy", &|b| write_npy_f32(b, h, w, &ch.boundary))?;
    sums.confidence = write("confidence.npy", &|b| write_npy_u8(b, h, w, &ch.confidence))?;
    Ok(sums)
}

fn renderer_commit() -> String {
    std::process::Command::new("git")
        .args(["rev-parse", "--short", "HEAD"])
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_owned())
        .unwrap_or_else(|| "unknown".to_owned())
}

/// Export a whole suite. Deterministic: identical suite + commit yields
/// byte-identical arrays and checksums.
pub fn export_dataset(
    suite: &DatasetSuite,
    output_dir: &Path,
    mut progress: impl FnMut(ExportProgress),
) -> Result<DatasetManifest, ExportError> {
    let io_err = |path: &Path, source: std::io::Error| ExportError::Io {
        path: path.display().to_string(),
        source,
    };
    std::fs::create_dir_all(output_dir).map_err(|e| io_err(output_dir, e))?;

    let samples_total: u32 = suite.families.iter().map(|f| f.levels).sum();
    let mut samples_done = 0u32;
    let mut samples = Vec::new();

    for family in &suite.families {
        let mut level_ids: Vec<String> = Vec::new();
        for level in 0..family.levels {
            level_ids.push(format!("{}-L{level}", family.family_id));
        }

        for level in 0..family.levels {
            let width = width_at_level(&family.base_width, level)?;
            let viewport = Viewport {
                center_re: family.center_re.clone(),
                center_im: family.center_im.clone(),
                width: width.clone(),
                pixel_width: family.pixel_width,
                pixel_height: family.pixel_height,
            };
            // Validate before the expensive render.
            let resolved = viewport.resolve_f64()?;

            let (field, teacher, precision_bits) = render_teacher(&viewport, family.max_iterations);
            let channels = derive_channels(&field);

            let sample_id = &level_ids[level as usize];
            let dir = output_dir.join(sample_id);
            std::fs::create_dir_all(&dir).map_err(|e| io_err(&dir, e))?;
            let checksums = write_channels(&dir, &field, &channels)?;

            let spot_positions = [
                (0, 0),
                (field.width - 1, 0),
                (0, field.height - 1),
                (field.width - 1, field.height - 1),
                (field.width / 2, field.height / 2),
            ];
            let spot_checks = spot_positions
                .iter()
                .map(|&(px, py)| {
                    let i = field.index(px, py);
                    SpotCheck {
                        px,
                        py,
                        status: channels.status[i],
                        iteration: channels.iterations[i],
                        smooth_norm: channels.smooth_norm[i],
                    }
                })
                .collect();

            let mut status_counts = StatusCounts::default();
            for s in &field.statuses {
                match s {
                    PixelStatus::Escaped => status_counts.escaped += 1,
                    PixelStatus::InteriorCandidate => status_counts.interior_candidate += 1,
                    PixelStatus::Unresolved => status_counts.unresolved += 1,
                    PixelStatus::NumericalFailure => status_counts.numerical_failure += 1,
                }
            }
            let boundary_fraction = channels.boundary.iter().filter(|v| **v > 0.0).count() as f64
                / channels.boundary.len() as f64;

            let meta = SampleMeta {
                sample_id: sample_id.clone(),
                family_id: family.family_id.clone(),
                class: family.class.clone(),
                level,
                center_re: family.center_re.clone(),
                center_im: family.center_im.clone(),
                width,
                zoom_log10: (3.5 / resolved.width).log10(),
                pixel_width: field.width,
                pixel_height: field.height,
                max_iterations: family.max_iterations,
                precision_bits,
                teacher,
                parent_sample_id: (level > 0).then(|| level_ids[level as usize - 1].clone()),
                child_sample_ids: level_ids
                    .get(level as usize + 1)
                    .map(|id| vec![id.clone()])
                    .unwrap_or_default(),
                boundary_fraction,
                status_counts,
                checksums,
                spot_checks,
            };
            let meta_path = dir.join("metadata.json");
            let file = File::create(&meta_path).map_err(|e| io_err(&meta_path, e))?;
            serde_json::to_writer_pretty(BufWriter::new(file), &meta)?;
            samples.push(meta);

            samples_done += 1;
            progress(ExportProgress {
                samples_done,
                samples_total,
            });
        }
    }

    let manifest = DatasetManifest {
        schema_version: SCHEMA_VERSION,
        name: suite.name.clone(),
        generator: GeneratorDescriptor {
            formula: "z_{n+1} = z_n^2 + c".to_owned(),
            escape_radius_sqr: chi_cpu::ESCAPE_RADIUS_SQR,
            smooth_formula: "nu = n + 1 - log2(ln|z_n|); u = ln(1+nu)/ln(1+nu_max)".to_owned(),
            renderer_commit: renderer_commit(),
        },
        channels: channel_descriptors(),
        samples,
    };
    let manifest_path = output_dir.join("manifest.json");
    let file = File::create(&manifest_path).map_err(|e| io_err(&manifest_path, e))?;
    serde_json::to_writer_pretty(BufWriter::new(file), &manifest)?;
    Ok(manifest)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn width_halving_is_exact_and_parseable() {
        let level0: f64 = width_at_level("3.5", 0)
            .expect("ok")
            .parse()
            .expect("parses");
        assert_eq!(level0, 3.5);
        let half: f64 = width_at_level("1", 1).expect("ok").parse().expect("parses");
        assert_eq!(half, 0.5);
        // Division by 2^level is exact in binary floating point.
        let deep: f64 = width_at_level("0.00000000000001", 4)
            .expect("ok")
            .parse()
            .expect("parses");
        assert_eq!(deep, 1e-14 / 16.0);
    }

    #[test]
    fn derive_channels_matches_field_semantics() {
        let viewport = Viewport::full_set(32, 32).resolve_f64().expect("resolves");
        let field = chi_cpu::render_direct_f64(&viewport, 200);
        let ch = derive_channels(&field);
        // Escaped pixels have valid smooth in [0, 1]; others are zero.
        for i in 0..ch.status.len() {
            if ch.status[i] == 0 {
                assert_eq!(ch.valid_smooth[i], 1);
                assert!(ch.smooth_norm[i] >= 0.0 && ch.smooth_norm[i] <= 1.0);
                assert_eq!(ch.confidence[i], 2);
            } else {
                assert_eq!(ch.valid_smooth[i], 0);
                assert_eq!(ch.smooth_norm[i], 0.0);
            }
            assert!(ch.iter_norm[i] >= 0.0 && ch.iter_norm[i] <= 1.0);
            assert!(ch.boundary[i] >= 0.0 && ch.boundary[i] <= 1.0);
        }
        // The full-set view definitely has a boundary somewhere.
        assert!(ch.boundary.iter().any(|v| *v > 0.0));
    }
}

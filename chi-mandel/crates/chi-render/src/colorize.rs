//! Colorization of scientific fields for display and export.
//!
//! Color is presentation, not data (plan §9.2): these functions read the
//! scientific buffers and never feed anything back into them.

use chi_core::{PixelStatus, ScientificField};

/// Map a scientific field to RGB8, row-major, 3 bytes per pixel.
///
/// - Escaped pixels use a smooth cosine palette over the smooth escape
///   value, so bands do not appear at integer iteration boundaries.
/// - Interior candidates are black.
/// - Unresolved pixels are magenta and numerical failures are red, so a
///   policy violation is impossible to miss in exported images.
pub fn colorize_rgb8(field: &ScientificField) -> Vec<u8> {
    let mut out = Vec::with_capacity(field.statuses.len() * 3);
    for i in 0..field.statuses.len() {
        out.extend_from_slice(&pixel_rgb(field, i));
    }
    out
}

/// Same palette as [`colorize_rgb8`] but RGBA8 (alpha 255), matching
/// texture upload formats.
pub fn colorize_rgba8(field: &ScientificField) -> Vec<u8> {
    let mut out = Vec::new();
    colorize_rgba8_into(field, &mut out);
    out
}

/// Colorize into a persistent buffer, reporting allocation and palette
/// time separately (v0.2 WP1/WP3). Reusing `out` across frames makes
/// `alloc_ms` zero after the first frame; palette math runs in
/// parallel over rows (WP3 optimized CPU fallback — the scientific
/// buffers are never touched and no GPU readback is added).
pub fn colorize_rgba8_into(
    field: &ScientificField,
    out: &mut Vec<u8>,
) -> chi_telemetry::ColorizeTiming {
    use rayon::prelude::*;

    let mut timing = chi_telemetry::ColorizeTiming::default();
    let needed = field.statuses.len() * 4;

    let alloc_start = std::time::Instant::now();
    if out.len() != needed {
        out.resize(needed, 0);
        timing.alloc_ms = alloc_start.elapsed().as_secs_f64() * 1e3;
    }

    let palette_start = std::time::Instant::now();
    let row_bytes = field.width as usize * 4;
    out.par_chunks_mut(row_bytes)
        .enumerate()
        .for_each(|(row, chunk)| {
            let base = row * field.width as usize;
            for (col, pixel) in chunk.chunks_exact_mut(4).enumerate() {
                let rgb = pixel_rgb(field, base + col);
                pixel[0] = rgb[0];
                pixel[1] = rgb[1];
                pixel[2] = rgb[2];
                pixel[3] = 255;
            }
        });
    timing.palette_ms = palette_start.elapsed().as_secs_f64() * 1e3;
    timing
}

fn pixel_rgb(field: &ScientificField, i: usize) -> [u8; 3] {
    match field.statuses[i] {
        PixelStatus::Escaped => cosine_palette(f64::from(field.smooth[i])),
        PixelStatus::InteriorCandidate => [0, 0, 0],
        PixelStatus::Unresolved => [255, 0, 255],
        PixelStatus::NumericalFailure => [255, 0, 0],
    }
}

/// Inigo Quilez-style cosine palette driven by log-scaled smooth value.
fn cosine_palette(smooth: f64) -> [u8; 3] {
    let t = (smooth.max(0.0) + 1.0).ln() * 0.35;
    let channel = |offset: f64| -> u8 {
        let v = 0.5 + 0.5 * (std::f64::consts::TAU * (t + offset)).cos();
        (v * 255.0).round().clamp(0.0, 255.0) as u8
    };
    [channel(0.0), channel(0.1), channel(0.2)]
}

#[cfg(test)]
mod tests {
    use super::*;
    use chi_core::PixelResult;

    #[test]
    fn statuses_get_distinct_marker_colors() {
        let mut field = ScientificField::new(4, 1, 10);
        field.set(
            0,
            0,
            PixelResult {
                status: PixelStatus::Escaped,
                iteration: 3,
                smooth: 2.5,
            },
        );
        field.set(
            1,
            0,
            PixelResult {
                status: PixelStatus::InteriorCandidate,
                iteration: 10,
                smooth: 0.0,
            },
        );
        field.set(
            2,
            0,
            PixelResult {
                status: PixelStatus::Unresolved,
                iteration: 0,
                smooth: 0.0,
            },
        );
        field.set(
            3,
            0,
            PixelResult {
                status: PixelStatus::NumericalFailure,
                iteration: 1,
                smooth: 0.0,
            },
        );

        let rgb = colorize_rgb8(&field);
        assert_eq!(rgb.len(), 12);
        assert_eq!(&rgb[3..6], &[0, 0, 0]);
        assert_eq!(&rgb[6..9], &[255, 0, 255]);
        assert_eq!(&rgb[9..12], &[255, 0, 0]);
    }

    #[test]
    fn rgba_matches_rgb_with_alpha() {
        let mut field = ScientificField::new(2, 1, 10);
        field.set(
            0,
            0,
            PixelResult {
                status: PixelStatus::Escaped,
                iteration: 5,
                smooth: 4.2,
            },
        );
        let rgb = colorize_rgb8(&field);
        let rgba = colorize_rgba8(&field);
        assert_eq!(rgba.len(), 8);
        assert_eq!(&rgba[0..3], &rgb[0..3]);
        assert_eq!(rgba[3], 255);
    }
}

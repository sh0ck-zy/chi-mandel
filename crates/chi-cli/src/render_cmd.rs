//! The `render` subcommand: direct CPU render to PNG plus optional
//! scientific buffer export.

use crate::colorize::colorize_rgb8;
use chi_core::Viewport;
use std::fs::File;
use std::io::BufWriter;
use std::time::Instant;

#[derive(clap::Args)]
pub struct RenderArgs {
    /// Center real coordinate as a decimal string.
    #[arg(long, allow_hyphen_values = true)]
    pub center_re: String,
    /// Center imaginary coordinate as a decimal string.
    #[arg(long, allow_hyphen_values = true)]
    pub center_im: String,
    /// Viewport width in complex units as a decimal string.
    #[arg(long)]
    pub width: String,
    /// Output size, e.g. 1920x1080.
    #[arg(long, default_value = "1024x768")]
    pub size: String,
    /// Maximum iterations.
    #[arg(long, default_value_t = 1000)]
    pub iterations: u32,
    /// Quality target: preview, interactive, final, verified.
    #[arg(long, default_value = "final")]
    pub quality: String,
    /// Output PNG path.
    #[arg(long)]
    pub output: String,
    /// Also write the scientific field as JSON next to the PNG.
    #[arg(long, default_value_t = false)]
    pub export_field: bool,
}

#[derive(Debug, thiserror::Error)]
pub enum RenderCmdError {
    #[error("invalid --size {0:?}; expected WIDTHxHEIGHT, e.g. 1920x1080")]
    BadSize(String),
    #[error(transparent)]
    Viewport(#[from] chi_core::ViewportError),
    #[error("quality: {0}")]
    Quality(String),
    #[error("writing {path}: {source}")]
    Io {
        path: String,
        source: std::io::Error,
    },
    #[error("encoding PNG {path}: {source}")]
    Png {
        path: String,
        source: png::EncodingError,
    },
    #[error("serializing scientific field: {0}")]
    Json(#[from] serde_json::Error),
}

pub fn run(args: &RenderArgs) -> Result<(), RenderCmdError> {
    let (pixel_width, pixel_height) = parse_size(&args.size)?;
    let _quality: chi_core::QualityTarget =
        args.quality.parse().map_err(RenderCmdError::Quality)?;

    let viewport = Viewport {
        center_re: args.center_re.clone(),
        center_im: args.center_im.clone(),
        width: args.width.clone(),
        pixel_width,
        pixel_height,
    };
    let resolved = viewport.resolve_f64()?;

    let start = Instant::now();
    let field = chi_cpu::render_direct_f64(&resolved, args.iterations);
    let render_seconds = start.elapsed().as_secs_f64();

    let megapixels = f64::from(pixel_width) * f64::from(pixel_height) / 1.0e6;
    println!(
        "rendered {pixel_width}x{pixel_height} ({megapixels:.2} MP) at {} iterations in {:.3} s — {:.2} MP/s",
        args.iterations,
        render_seconds,
        megapixels / render_seconds,
    );

    write_png(&args.output, &field)?;
    println!("wrote {}", args.output);

    if args.export_field {
        let field_path = format!("{}.field.json", args.output.trim_end_matches(".png"));
        let file = File::create(&field_path).map_err(|source| RenderCmdError::Io {
            path: field_path.clone(),
            source,
        })?;
        serde_json::to_writer(BufWriter::new(file), &field)?;
        println!("wrote {field_path}");
    }

    Ok(())
}

fn parse_size(size: &str) -> Result<(u32, u32), RenderCmdError> {
    let bad = || RenderCmdError::BadSize(size.to_owned());
    let (w, h) = size.split_once(['x', 'X']).ok_or_else(bad)?;
    let width: u32 = w.trim().parse().map_err(|_| bad())?;
    let height: u32 = h.trim().parse().map_err(|_| bad())?;
    if width == 0 || height == 0 {
        return Err(bad());
    }
    Ok((width, height))
}

fn write_png(path: &str, field: &chi_core::ScientificField) -> Result<(), RenderCmdError> {
    let rgb = colorize_rgb8(field);
    let file = File::create(path).map_err(|source| RenderCmdError::Io {
        path: path.to_owned(),
        source,
    })?;
    let mut encoder = png::Encoder::new(BufWriter::new(file), field.width, field.height);
    encoder.set_color(png::ColorType::Rgb);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder
        .write_header()
        .map_err(|source| RenderCmdError::Png {
            path: path.to_owned(),
            source,
        })?;
    writer
        .write_image_data(&rgb)
        .map_err(|source| RenderCmdError::Png {
            path: path.to_owned(),
            source,
        })?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_size_accepts_wxh() {
        assert!(matches!(parse_size("1920x1080"), Ok((1920, 1080))));
        assert!(matches!(parse_size("64X64"), Ok((64, 64))));
        assert!(parse_size("1920").is_err());
        assert!(parse_size("0x100").is_err());
    }
}

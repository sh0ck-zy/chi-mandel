//! The `navigate` subcommand: run navigation (class G) sequences.

use chi_bench::navigation::{run_sequence, to_markdown, NavSequenceResult};
use chi_bench::NavSuite;
use chi_gpu::GpuContext;

#[derive(clap::Args)]
pub struct NavArgs {
    /// Path to a navigation suite JSON file.
    #[arg(long)]
    pub suite: String,
    /// Output JSON path (all per-frame records).
    #[arg(long)]
    pub output: String,
    /// Also write a Markdown summary here.
    #[arg(long)]
    pub report: Option<String>,
}

#[derive(Debug, thiserror::Error)]
pub enum NavCmdError {
    #[error("reading {path}: {source}")]
    Io {
        path: String,
        source: std::io::Error,
    },
    #[error("parsing suite {path}: {source}")]
    Parse {
        path: String,
        source: serde_json::Error,
    },
    #[error("viewport: {0}")]
    Viewport(#[from] chi_core::ViewportError),
    #[error("serializing results: {0}")]
    Serialize(#[from] serde_json::Error),
}

pub fn run(args: &NavArgs) -> Result<(), NavCmdError> {
    let text = std::fs::read_to_string(&args.suite).map_err(|source| NavCmdError::Io {
        path: args.suite.clone(),
        source,
    })?;
    let suite: NavSuite = serde_json::from_str(&text).map_err(|source| NavCmdError::Parse {
        path: args.suite.clone(),
        source,
    })?;

    let gpu = match GpuContext::new() {
        Ok(gpu) => {
            eprintln!("GPU: {} ({})", gpu.adapter_name, gpu.backend);
            Some(gpu)
        }
        Err(err) => {
            eprintln!("no GPU adapter ({err}); running CPU-only");
            None
        }
    };

    let started = std::time::Instant::now();
    let mut results: Vec<NavSequenceResult> = Vec::new();
    for spec in &suite.sequences {
        for mode in &suite.modes {
            eprintln!("running {} / {}", spec.id, mode.name());
            let result = run_sequence(gpu.as_ref(), spec, *mode, 6)?;
            eprintln!(
                "  median {:.1} ms, p95 {:.1} ms, total {:.1} ms, {} switches, {} cache hits",
                result.median_ms,
                result.p95_ms,
                result.total_ms,
                result.route_switches,
                result.total_cache_hits,
            );
            results.push(result);
        }
    }
    eprintln!(
        "navigation suite finished in {:.1} s",
        started.elapsed().as_secs_f64()
    );

    let write = |path: &str, content: &str| -> Result<(), NavCmdError> {
        if let Some(parent) = std::path::Path::new(path).parent() {
            std::fs::create_dir_all(parent).map_err(|source| NavCmdError::Io {
                path: path.to_owned(),
                source,
            })?;
        }
        std::fs::write(path, content).map_err(|source| NavCmdError::Io {
            path: path.to_owned(),
            source,
        })?;
        eprintln!("wrote {path}");
        Ok(())
    };

    write(&args.output, &serde_json::to_string_pretty(&results)?)?;
    if let Some(report) = &args.report {
        write(report, &to_markdown(&results))?;
    }
    Ok(())
}

//! The `benchmark` subcommand: run a suite, export JSON/CSV/Markdown.

use chi_bench::{run_suite, Suite};
use chi_gpu::GpuContext;

#[derive(clap::Args)]
pub struct BenchArgs {
    /// Path to a benchmark suite JSON file.
    #[arg(long)]
    pub suite: String,
    /// Output JSON path.
    #[arg(long)]
    pub output: String,
    /// Also write a flat CSV here.
    #[arg(long)]
    pub csv: Option<String>,
    /// Also write a Markdown report here.
    #[arg(long)]
    pub report: Option<String>,
    /// Override the suite's recorded repeats.
    #[arg(long)]
    pub repeats: Option<u32>,
    /// Override the suite's warmup runs.
    #[arg(long)]
    pub warmup: Option<u32>,
}

#[derive(Debug, thiserror::Error)]
pub enum BenchCmdError {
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
    #[error("serializing results: {0}")]
    Serialize(#[from] serde_json::Error),
}

pub fn run(args: &BenchArgs) -> Result<(), BenchCmdError> {
    let text = std::fs::read_to_string(&args.suite).map_err(|source| BenchCmdError::Io {
        path: args.suite.clone(),
        source,
    })?;
    let mut suite = Suite::from_json(&text).map_err(|source| BenchCmdError::Parse {
        path: args.suite.clone(),
        source,
    })?;
    if let Some(repeats) = args.repeats {
        suite.config.repeats = repeats;
    }
    if let Some(warmup) = args.warmup {
        suite.config.warmup = warmup;
    }

    let gpu = match GpuContext::new() {
        Ok(gpu) => {
            eprintln!("GPU: {} ({})", gpu.adapter_name, gpu.backend);
            Some(gpu)
        }
        Err(err) => {
            eprintln!("no GPU adapter ({err}); GPU strategies will be skipped");
            None
        }
    };

    let started = std::time::Instant::now();
    let results = run_suite(&suite, gpu.as_ref(), |msg| eprintln!("running {msg}"));
    eprintln!(
        "suite finished: {} results in {:.1} s",
        results.len(),
        started.elapsed().as_secs_f64()
    );

    let write = |path: &str, content: &str| -> Result<(), BenchCmdError> {
        if let Some(parent) = std::path::Path::new(path).parent() {
            std::fs::create_dir_all(parent).map_err(|source| BenchCmdError::Io {
                path: path.to_owned(),
                source,
            })?;
        }
        std::fs::write(path, content).map_err(|source| BenchCmdError::Io {
            path: path.to_owned(),
            source,
        })?;
        eprintln!("wrote {path}");
        Ok(())
    };

    write(&args.output, &serde_json::to_string_pretty(&results)?)?;
    if let Some(csv_path) = &args.csv {
        write(csv_path, &chi_bench::to_csv(&results))?;
    }
    if let Some(report_path) = &args.report {
        write(report_path, &chi_bench::to_markdown(&results))?;
    }
    Ok(())
}

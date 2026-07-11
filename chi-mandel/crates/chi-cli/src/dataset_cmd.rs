//! The `dataset` subcommand: export teacher-grade scientific fields for
//! the compression track (C0).

use chi_dataset::{export_dataset, DatasetSuite};
use std::path::Path;

#[derive(clap::Args)]
pub struct DatasetArgs {
    /// Path to a dataset suite JSON file (see fixtures/datasets/).
    #[arg(long)]
    pub suite: String,
    /// Output dataset directory.
    #[arg(long)]
    pub output: String,
}

#[derive(Debug, thiserror::Error)]
pub enum DatasetCmdError {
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
    #[error(transparent)]
    Export(#[from] chi_dataset::ExportError),
}

pub fn run(args: &DatasetArgs) -> Result<(), DatasetCmdError> {
    let text = std::fs::read_to_string(&args.suite).map_err(|source| DatasetCmdError::Io {
        path: args.suite.clone(),
        source,
    })?;
    let suite: DatasetSuite =
        serde_json::from_str(&text).map_err(|source| DatasetCmdError::Parse {
            path: args.suite.clone(),
            source,
        })?;

    let started = std::time::Instant::now();
    let manifest = export_dataset(&suite, Path::new(&args.output), |p| {
        eprintln!("exported {}/{}", p.samples_done, p.samples_total);
    })?;
    eprintln!(
        "dataset {} written to {} — {} samples, schema v{}, in {:.1} s",
        manifest.name,
        args.output,
        manifest.samples.len(),
        manifest.schema_version,
        started.elapsed().as_secs_f64(),
    );
    Ok(())
}

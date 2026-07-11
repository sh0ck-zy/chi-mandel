//! The `inspect-plan` subcommand: show the planner's decisions for a
//! render request without executing them.

use chi_core::RenderRequest;
use chi_planner::{plan_frame, PlannerConfig, RulesPlannerV1};
use std::collections::BTreeMap;

#[derive(clap::Args)]
pub struct InspectArgs {
    /// Path to a render request JSON file (see fixtures/viewports/).
    #[arg(long)]
    pub request: String,
    /// Write the full serialized plan JSON here (defaults to stdout).
    #[arg(long)]
    pub output: Option<String>,
}

#[derive(Debug, thiserror::Error)]
pub enum InspectError {
    #[error("reading {path}: {source}")]
    Io {
        path: String,
        source: std::io::Error,
    },
    #[error("parsing request {path}: {source}")]
    Parse {
        path: String,
        source: serde_json::Error,
    },
    #[error(transparent)]
    Viewport(#[from] chi_core::ViewportError),
    #[error("serializing plan: {0}")]
    Serialize(#[from] serde_json::Error),
}

pub fn run(args: &InspectArgs) -> Result<(), InspectError> {
    let text = std::fs::read_to_string(&args.request).map_err(|source| InspectError::Io {
        path: args.request.clone(),
        source,
    })?;
    let request: RenderRequest =
        serde_json::from_str(&text).map_err(|source| InspectError::Parse {
            path: args.request.clone(),
            source,
        })?;
    let viewport = request.viewport.resolve_f64()?;

    let config = PlannerConfig::default();
    let planner = RulesPlannerV1 {
        config: config.clone(),
    };
    let plan = plan_frame(
        &planner,
        &config,
        &viewport,
        request.max_iterations.max_iterations,
        &|_| false,
    );

    let mut by_strategy: BTreeMap<&'static str, u32> = BTreeMap::new();
    for tile in &plan.tiles {
        *by_strategy.entry(tile.strategy.name()).or_default() += 1;
    }

    eprintln!(
        "planner {} — {} tiles ({} sampled), sampling {:.2} ms, decide {:.3} ms",
        plan.planner,
        plan.tiles.len(),
        plan.timing.tiles_sampled,
        plan.timing.sampling_ms,
        plan.timing.decide_ms,
    );
    for (name, count) in &by_strategy {
        eprintln!("  {name:<10} {count}");
    }

    let json = serde_json::to_string_pretty(&plan)?;
    match &args.output {
        Some(path) => {
            std::fs::write(path, json).map_err(|source| InspectError::Io {
                path: path.clone(),
                source,
            })?;
            eprintln!("wrote {path}");
        }
        None => println!("{json}"),
    }
    Ok(())
}

//! Ç-Mandel command-line interface.

mod inspect_cmd;
mod render_cmd;

use clap::{Parser, Subcommand};

#[derive(Parser)]
#[command(
    name = "chi-cli",
    about = "Ç-Mandel: research-grade adaptive Mandelbrot renderer",
    long_about = "Ç-Mandel command-line interface.\n\nNever compute more Mandelbrot than the observation requires.",
    version
)]
struct Cli {
    #[command(subcommand)]
    command: Option<Command>,
}

#[derive(Subcommand)]
enum Command {
    /// Render a viewport to an image and scientific buffers.
    Render(render_cmd::RenderArgs),
    /// Run a benchmark suite and export results.
    Benchmark {
        /// Path to a benchmark suite JSON file.
        #[arg(long)]
        suite: String,
        /// Output JSON path.
        #[arg(long)]
        output: String,
    },
    /// Show the planner's tile plan for a render request without executing it.
    InspectPlan(inspect_cmd::InspectArgs),
}

fn main() -> std::process::ExitCode {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info")),
        )
        .init();

    let cli = Cli::parse();

    match cli.command {
        None => {
            println!("Ç-Mandel — {}", chi_core::MOTTO);
            println!("{}", chi_core::CURRENT_MILESTONE);
            println!("Run `chi-cli --help` for available commands.");
            std::process::ExitCode::SUCCESS
        }
        Some(Command::Render(args)) => match render_cmd::run(&args) {
            Ok(()) => std::process::ExitCode::SUCCESS,
            Err(err) => {
                eprintln!("render failed: {err}");
                std::process::ExitCode::FAILURE
            }
        },
        Some(Command::Benchmark { .. }) => not_yet("benchmark", "Milestone 8"),
        Some(Command::InspectPlan(args)) => match inspect_cmd::run(&args) {
            Ok(()) => std::process::ExitCode::SUCCESS,
            Err(err) => {
                eprintln!("inspect-plan failed: {err}");
                std::process::ExitCode::FAILURE
            }
        },
    }
}

fn not_yet(command: &str, milestone: &str) -> std::process::ExitCode {
    eprintln!("`{command}` is not implemented yet; it arrives in {milestone}.");
    eprintln!("Current: {}", chi_core::CURRENT_MILESTONE);
    std::process::ExitCode::FAILURE
}

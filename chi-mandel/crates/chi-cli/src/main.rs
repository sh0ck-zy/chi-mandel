//! Ç-Mandel command-line interface.

mod bench_cmd;
mod dataset_cmd;
mod inspect_cmd;
mod nav_cmd;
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
    Benchmark(bench_cmd::BenchArgs),
    /// Show the planner's tile plan for a render request without executing it.
    InspectPlan(inspect_cmd::InspectArgs),
    /// Export a teacher-grade scientific-field dataset (compression track).
    Dataset(dataset_cmd::DatasetArgs),
    /// Run navigation (class G) sequences with per-frame telemetry.
    Navigate(nav_cmd::NavArgs),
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
        Some(Command::Benchmark(args)) => match bench_cmd::run(&args) {
            Ok(()) => std::process::ExitCode::SUCCESS,
            Err(err) => {
                eprintln!("benchmark failed: {err}");
                std::process::ExitCode::FAILURE
            }
        },
        Some(Command::InspectPlan(args)) => match inspect_cmd::run(&args) {
            Ok(()) => std::process::ExitCode::SUCCESS,
            Err(err) => {
                eprintln!("inspect-plan failed: {err}");
                std::process::ExitCode::FAILURE
            }
        },
        Some(Command::Dataset(args)) => match dataset_cmd::run(&args) {
            Ok(()) => std::process::ExitCode::SUCCESS,
            Err(err) => {
                eprintln!("dataset export failed: {err}");
                std::process::ExitCode::FAILURE
            }
        },
        Some(Command::Navigate(args)) => match nav_cmd::run(&args) {
            Ok(()) => std::process::ExitCode::SUCCESS,
            Err(err) => {
                eprintln!("navigation benchmark failed: {err}");
                std::process::ExitCode::FAILURE
            }
        },
    }
}

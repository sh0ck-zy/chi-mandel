//! Ç-Mandel command-line interface.
//!
//! Milestone 0 provides the command skeleton only. Subcommands return an
//! explicit "not implemented" error until their milestone lands.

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
    Render {
        /// Center real coordinate as a decimal string.
        #[arg(long)]
        center_re: String,
        /// Center imaginary coordinate as a decimal string.
        #[arg(long)]
        center_im: String,
        /// Viewport width in complex units as a decimal string.
        #[arg(long)]
        width: String,
        /// Output size, e.g. 1920x1080.
        #[arg(long, default_value = "1024x768")]
        size: String,
        /// Maximum iterations.
        #[arg(long, default_value_t = 1000)]
        iterations: u32,
        /// Quality target: preview, interactive, final, verified.
        #[arg(long, default_value = "final")]
        quality: String,
        /// Output PNG path.
        #[arg(long)]
        output: String,
    },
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
    InspectPlan {
        /// Path to a render request JSON file.
        #[arg(long)]
        request: String,
    },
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
        Some(Command::Render { .. }) => not_yet("render", "Milestone 1"),
        Some(Command::Benchmark { .. }) => not_yet("benchmark", "Milestone 8"),
        Some(Command::InspectPlan { .. }) => not_yet("inspect-plan", "Milestone 3"),
    }
}

fn not_yet(command: &str, milestone: &str) -> std::process::ExitCode {
    eprintln!("`{command}` is not implemented yet; it arrives in {milestone}.");
    eprintln!("Current: {}", chi_core::CURRENT_MILESTONE);
    std::process::ExitCode::FAILURE
}

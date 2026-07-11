//! Benchmark framework (plan §15, Milestone 8).
//!
//! Runs fixed baselines and the adaptive planner over a declared suite
//! of workload cases with warmups and repeats, samples quality against
//! the arbitrary-precision oracle, and exports JSON, CSV, and a
//! Markdown report.

mod export;
pub mod navigation;
mod runner;
mod suite;

pub use export::{to_csv, to_markdown};
pub use navigation::{run_sequence, NavMode, NavSequenceSpec, NavSuite};
pub use runner::{run_suite, BenchError, CaseResult, RunRecord};
pub use suite::{BenchCase, StrategyId, Suite, SuiteConfig};

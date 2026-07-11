//! Render orchestration for Ç-Mandel.
//!
//! Owns colorization (strictly separate from the scientific buffers)
//! and frame-plan execution with the tile cache.

pub mod colorize;
pub mod executor;

pub use colorize::{colorize_rgb8, colorize_rgba8, colorize_rgba8_into};
pub use executor::{ExecutionTelemetry, PlanExecutor};

//! Render orchestration for Ç-Mandel.
//!
//! Milestone 2: owns colorization, kept strictly separate from the
//! scientific buffers. Tile queueing, progressive refinement, and
//! compositing arrive with the tile system.

pub mod colorize;

pub use colorize::{colorize_rgb8, colorize_rgba8};

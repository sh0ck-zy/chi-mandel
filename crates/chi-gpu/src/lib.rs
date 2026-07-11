//! GPU compute backends for Ç-Mandel via wgpu on Metal.
//!
//! Owns wgpu initialization, compute pipelines, buffers, dispatch, and
//! readback. Scientific buffers come back to the CPU; colorization and
//! planning live elsewhere.

mod context;
mod direct;
mod perturbation;
mod tiled;

pub use context::{GpuContext, GpuError};
pub use direct::{render_direct_f32, DirectGpuTiming};
pub use perturbation::render_tiles_perturbation;
pub use tiled::render_tiles_f32;

//! CPU compute backends for Ç-Mandel.
//!
//! Owns the direct `f64` baseline renderer. The arbitrary-precision
//! oracle, sparse validation, and CPU fallback arrive in Milestone 4.

pub mod escape;
pub mod render;

pub use escape::{escape_time, ESCAPE_RADIUS_SQR};
pub use render::render_direct_f64;

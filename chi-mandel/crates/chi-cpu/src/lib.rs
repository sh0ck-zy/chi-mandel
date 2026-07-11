//! CPU compute backends for Ç-Mandel.
//!
//! Owns the direct `f64` baseline renderer. The arbitrary-precision
//! oracle, sparse validation, and CPU fallback arrive in Milestone 4.

pub mod big_escape;
pub mod escape;
pub mod render;
pub mod validate;

pub use big_escape::{
    big_pixel_center, escape_time_big, oracle_escape, viewport_precision_bits, OracleError,
    OracleResult,
};
pub use escape::{escape_time, ESCAPE_RADIUS_SQR};
pub use render::render_direct_f64;
pub use validate::{compare_sampled, MismatchReport};

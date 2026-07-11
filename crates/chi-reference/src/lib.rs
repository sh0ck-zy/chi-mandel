//! High-precision reference orbits (plan §3.1, Milestone 5).
//!
//! A reference orbit is the expensive part of perturbation rendering:
//! one arbitrary-precision escape iteration whose per-step values are
//! stored in hardware floats so the GPU can compute cheap local deltas
//! against them.

mod cache;
mod orbit;

pub use cache::{OrbitCache, OrbitKey};
pub use orbit::{compute_reference, OrbitError, ReferenceOrbit, ReferenceTiming};

//! Adaptive planning for Ç-Mandel.
//!
//! The planner samples tiles, extracts features, and selects a compute
//! strategy per tile with an inspectable reason. It never invokes wgpu
//! directly: execution belongs to chi-render and the backends.

pub mod config;
pub mod features;
pub mod grid;
pub mod planner;

pub use config::PlannerConfig;
pub use features::extract_features;
pub use grid::base_grid;
pub use planner::{plan_frame, FixedPlannerV0, FramePlan, PlanTiming, RulesPlannerV1, TilePlanner};

//! Structured frame telemetry (v0.2 WP1).
//!
//! One `FrameReport` answers: *where did every millisecond go?*
//! Reports serialize to JSON lines so navigation sessions can be
//! exported and analyzed offline.

mod coverage;
mod report;
mod session;

pub use coverage::{check_coverage, CoverageError};
pub use report::{ColorizeTiming, FrameReport, GpuPhaseTiming, RouteInfo};
pub use session::SessionWriter;

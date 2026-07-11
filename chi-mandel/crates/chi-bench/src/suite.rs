//! Suite declaration: cases, strategies, and run configuration.

use chi_core::Viewport;
use serde::{Deserialize, Serialize};

/// The strategies under comparison (plan Milestone 8 baselines A-E).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StrategyId {
    /// A: direct f64 on the CPU, whole frame.
    CpuF64,
    /// B: direct f32 on the GPU, whole frame.
    GpuF32,
    /// C: per-pixel arbitrary precision, whole frame.
    CpuBig,
    /// D: fixed single-reference perturbation, whole frame, no retries.
    FixedPerturbation,
    /// E: the Ç adaptive rules planner with executor fallbacks.
    AdaptiveV1,
}

impl StrategyId {
    pub const ALL: [StrategyId; 5] = [
        StrategyId::CpuF64,
        StrategyId::GpuF32,
        StrategyId::CpuBig,
        StrategyId::FixedPerturbation,
        StrategyId::AdaptiveV1,
    ];

    pub fn name(&self) -> &'static str {
        match self {
            Self::CpuF64 => "cpu_f64",
            Self::GpuF32 => "gpu_f32",
            Self::CpuBig => "cpu_big",
            Self::FixedPerturbation => "fixed_perturbation",
            Self::AdaptiveV1 => "chi_rules_v1",
        }
    }
}

/// One workload case: a requested observation plus which strategies to
/// run (defaults to all that are meaningful at its depth).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BenchCase {
    pub id: String,
    /// Workload class (plan §15.1): full_set, fast_exterior, interior,
    /// boundary, moderate_deep, extreme_deep.
    pub class: String,
    pub viewport: Viewport,
    pub max_iterations: u32,
    /// Restrict strategies for this case (e.g. skip CpuBig where it
    /// would take minutes). Omitted = all.
    #[serde(default)]
    pub strategies: Option<Vec<StrategyId>>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(default)]
pub struct SuiteConfig {
    /// Unrecorded warmup runs per (case, strategy).
    pub warmup: u32,
    /// Recorded runs per (case, strategy); medians are reported.
    pub repeats: u32,
    /// Approximate quality samples per axis (n x n grid).
    pub quality_samples_per_axis: u32,
}

impl Default for SuiteConfig {
    fn default() -> Self {
        Self {
            warmup: 1,
            repeats: 3,
            quality_samples_per_axis: 8,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Suite {
    #[serde(default)]
    pub config: SuiteConfig,
    pub cases: Vec<BenchCase>,
}

impl Suite {
    pub fn from_json(text: &str) -> Result<Self, serde_json::Error> {
        serde_json::from_str(text)
    }
}

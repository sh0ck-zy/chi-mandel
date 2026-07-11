//! Planner configuration. All thresholds are provisional and
//! benchmark-driven (plan §16); nothing is hard-coded in the rules.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PlannerConfig {
    /// Base tile edge in pixels.
    pub tile_size: u32,
    /// Tiles smaller than this never subdivide.
    pub min_tile_size: u32,
    /// Maximum subdivision depth below the base grid.
    pub max_refinement_depth: u8,
    /// Samples per tile edge (n x n grid).
    pub sample_grid: u32,
    /// A tile is "uniform" when every sample agrees in classification
    /// and normalized escape variance is below this threshold.
    pub uniform_variance_threshold: f32,
    /// Viewports wider than this are shallow enough for direct GPU f32.
    pub gpu_f32_min_width: f64,
    /// Viewports wider than this can still be mapped and iterated in
    /// f64; below it, tiles need arbitrary precision.
    pub cpu_f64_min_width: f64,
    /// Normalized boundary complexity above which a tile subdivides.
    pub subdivide_complexity_threshold: f32,
    /// Iteration budget used for tile sampling, as a fraction of the
    /// request's max iterations (sampling must stay cheap).
    pub sample_iteration_fraction: f64,
}

impl Default for PlannerConfig {
    fn default() -> Self {
        Self {
            tile_size: 64,
            min_tile_size: 8,
            max_refinement_depth: 4,
            sample_grid: 5,
            uniform_variance_threshold: 0.02,
            gpu_f32_min_width: 1e-5,
            cpu_f64_min_width: 1e-12,
            // With a 5x5 sample grid (40 adjacent pairs), one boundary
            // crossing produces ~0.12-0.2; refine anything above that.
            subdivide_complexity_threshold: 0.12,
            sample_iteration_fraction: 1.0,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_config_is_sane() {
        let c = PlannerConfig::default();
        assert!(c.tile_size >= c.min_tile_size);
        assert!(c.sample_grid >= 2);
        assert!(c.sample_iteration_fraction > 0.0 && c.sample_iteration_fraction <= 1.0);
    }
}

//! Cheap frame router (v0.2 WP2): decide in microseconds whether a
//! frame is worth planning at all.
//!
//! The router is deliberately pure: hysteresis state (previous route,
//! previous measured costs) travels inside the observation, so the
//! same inputs always produce the same decision.

use serde::{Deserialize, Serialize};

/// Frame-level execution route.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum FrameRoute {
    /// One monolithic direct GPU dispatch.
    DirectGpu,
    /// Tile planner + executor.
    Adaptive,
    /// Deep path: reference orbit + perturbation (via the planner's
    /// depth rule, whose planning cost is trivial below f64 range).
    Perturbation,
}

impl FrameRoute {
    pub fn name(&self) -> &'static str {
        match self {
            Self::DirectGpu => "DirectGpu",
            Self::Adaptive => "Adaptive",
            Self::Perturbation => "Perturbation",
        }
    }
}

/// Cheap per-frame inputs: nothing here may require touching pixels.
#[derive(Debug, Clone, Copy)]
pub struct FrameObservation {
    pub viewport_width: f64,
    pub pixel_width: u32,
    pub pixel_height: u32,
    pub max_iterations: u32,
    /// Most recent measured direct-route compute cost, with the pixel
    /// count it was measured at (for resolution scaling).
    pub previous_direct: Option<CostSample>,
    /// Most recent measured adaptive-route compute cost.
    pub previous_adaptive: Option<CostSample>,
    /// The route taken for the previous frame (hysteresis anchor).
    pub previous_route: Option<FrameRoute>,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct CostSample {
    pub ms: f64,
    pub pixels: u64,
}

impl CostSample {
    /// Scale a measured cost to a different frame size. Compute cost is
    /// roughly linear in pixels for a fixed view.
    pub fn scaled_to(&self, pixels: u64) -> f64 {
        if self.pixels == 0 {
            return self.ms;
        }
        self.ms * pixels as f64 / self.pixels as f64
    }
}

/// Hardware facts the router may consult.
#[derive(Debug, Clone, Copy)]
pub struct HardwareProfile {
    pub has_gpu: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RouteDecision {
    pub route: FrameRoute,
    pub reason: String,
}

pub trait FrameRouter {
    fn route(&self, observation: &FrameObservation, hardware: &HardwareProfile) -> RouteDecision;
}

/// Router V0 thresholds. Benchmark-derived: v0.1 measured the adaptive
/// floor at ~10 ms of direct work (experiment-v1 break-even), so the
/// enter/exit pair brackets it with hysteresis to prevent flapping.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct RouterConfig {
    /// Predicted direct cost above which planning becomes worthwhile.
    pub enter_adaptive_ms: f64,
    /// Predicted direct cost below which we return to direct.
    pub exit_to_direct_ms: f64,
    /// Below this viewport width, direct f32 is numerically invalid and
    /// the deep (perturbation) path is mandatory.
    pub deep_width: f64,
}

impl Default for RouterConfig {
    fn default() -> Self {
        Self {
            enter_adaptive_ms: 8.0,
            exit_to_direct_ms: 5.0,
            deep_width: 1e-12,
        }
    }
}

/// Deterministic router V0 (plan WP2 policy).
#[derive(Debug, Clone, Default)]
pub struct RouterV0 {
    pub config: RouterConfig,
}

impl FrameRouter for RouterV0 {
    fn route(&self, obs: &FrameObservation, hardware: &HardwareProfile) -> RouteDecision {
        let cfg = &self.config;

        // Depth overrides everything: direct f32 cannot even map pixels.
        if obs.viewport_width < cfg.deep_width {
            return RouteDecision {
                route: FrameRoute::Perturbation,
                reason: format!(
                    "width {:.2e} below f64 range; deep path mandatory",
                    obs.viewport_width
                ),
            };
        }

        if !hardware.has_gpu {
            return RouteDecision {
                route: FrameRoute::Adaptive,
                reason: "no GPU adapter; adaptive CPU execution".to_owned(),
            };
        }

        let pixels = u64::from(obs.pixel_width) * u64::from(obs.pixel_height);
        let Some(direct) = obs.previous_direct else {
            // Bootstrap: probe with the cheap route and let the
            // measurement drive the next decision.
            return RouteDecision {
                route: FrameRoute::DirectGpu,
                reason: "no direct-cost history; probing with direct GPU".to_owned(),
            };
        };
        let predicted_direct = direct.scaled_to(pixels);

        // Hysteresis: the switch-in threshold is higher than the
        // switch-out threshold, so costs near the break-even do not
        // cause route flapping.
        let currently_adaptive = obs.previous_route == Some(FrameRoute::Adaptive);
        let choose_adaptive = if currently_adaptive {
            predicted_direct >= cfg.exit_to_direct_ms
        } else {
            predicted_direct > cfg.enter_adaptive_ms
        };

        if choose_adaptive {
            let benefit = obs
                .previous_adaptive
                .map(|a| format!("; recent adaptive cost {:.1} ms", a.scaled_to(pixels)))
                .unwrap_or_default();
            RouteDecision {
                route: FrameRoute::Adaptive,
                reason: format!(
                    "predicted direct cost {predicted_direct:.1} ms above {:.0} ms threshold{benefit}",
                    if currently_adaptive {
                        cfg.exit_to_direct_ms
                    } else {
                        cfg.enter_adaptive_ms
                    }
                ),
            }
        } else {
            RouteDecision {
                route: FrameRoute::DirectGpu,
                reason: format!("shallow viewport; recent direct cost {predicted_direct:.1} ms"),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const GPU: HardwareProfile = HardwareProfile { has_gpu: true };

    fn obs(width: f64) -> FrameObservation {
        FrameObservation {
            viewport_width: width,
            pixel_width: 1024,
            pixel_height: 768,
            max_iterations: 1000,
            previous_direct: None,
            previous_adaptive: None,
            previous_route: None,
        }
    }

    #[test]
    fn deep_views_always_route_to_perturbation() {
        let router = RouterV0::default();
        let decision = router.route(&obs(1e-14), &GPU);
        assert_eq!(decision.route, FrameRoute::Perturbation);
        // Even with a cheap direct history: depth is not negotiable.
        let mut observation = obs(1e-14);
        observation.previous_direct = Some(CostSample {
            ms: 1.0,
            pixels: 1024 * 768,
        });
        assert_eq!(
            router.route(&observation, &GPU).route,
            FrameRoute::Perturbation
        );
    }

    #[test]
    fn bootstrap_probes_with_direct() {
        let router = RouterV0::default();
        let decision = router.route(&obs(3.5), &GPU);
        assert_eq!(decision.route, FrameRoute::DirectGpu);
        assert!(decision.reason.contains("probing"));
    }

    #[test]
    fn cheap_direct_history_stays_direct() {
        let router = RouterV0::default();
        let mut observation = obs(3.5);
        observation.previous_direct = Some(CostSample {
            ms: 2.2,
            pixels: 1024 * 768,
        });
        assert_eq!(
            router.route(&observation, &GPU).route,
            FrameRoute::DirectGpu
        );
    }

    #[test]
    fn expensive_direct_history_switches_to_adaptive() {
        let router = RouterV0::default();
        let mut observation = obs(0.005);
        observation.previous_direct = Some(CostSample {
            ms: 20.0,
            pixels: 1024 * 768,
        });
        let decision = router.route(&observation, &GPU);
        assert_eq!(decision.route, FrameRoute::Adaptive);
        assert!(decision.reason.contains("above"));
    }

    #[test]
    fn hysteresis_prevents_flapping_between_thresholds() {
        let router = RouterV0::default();
        // Cost between exit (5) and enter (8) thresholds.
        let mut observation = obs(0.05);
        observation.previous_direct = Some(CostSample {
            ms: 6.5,
            pixels: 1024 * 768,
        });

        // Coming from direct: stays direct (6.5 <= 8).
        observation.previous_route = Some(FrameRoute::DirectGpu);
        assert_eq!(
            router.route(&observation, &GPU).route,
            FrameRoute::DirectGpu
        );

        // Coming from adaptive: stays adaptive (6.5 >= 5).
        observation.previous_route = Some(FrameRoute::Adaptive);
        assert_eq!(router.route(&observation, &GPU).route, FrameRoute::Adaptive);
    }

    #[test]
    fn cost_prediction_scales_with_resolution() {
        let router = RouterV0::default();
        let mut observation = obs(3.5);
        // 2 ms at a quarter of the pixels predicts 8+ ms at full size.
        observation.previous_direct = Some(CostSample {
            ms: 2.5,
            pixels: (1024 * 768) / 4,
        });
        let decision = router.route(&observation, &GPU);
        assert_eq!(decision.route, FrameRoute::Adaptive);
    }

    #[test]
    fn no_gpu_routes_adaptive() {
        let router = RouterV0::default();
        let decision = router.route(&obs(3.5), &HardwareProfile { has_gpu: false });
        assert_eq!(decision.route, FrameRoute::Adaptive);
    }
}

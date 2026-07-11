//! Render requests and quality targets.

use crate::viewport::Viewport;
use serde::{Deserialize, Serialize};

/// How many iterations a render may spend per pixel.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct IterationPolicy {
    pub max_iterations: u32,
}

/// Requested quality/effort tier (plan §5.5).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum QualityTarget {
    Preview,
    Interactive,
    Final,
    Verified,
}

impl std::str::FromStr for QualityTarget {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.to_ascii_lowercase().as_str() {
            "preview" => Ok(Self::Preview),
            "interactive" => Ok(Self::Interactive),
            "final" => Ok(Self::Final),
            "verified" => Ok(Self::Verified),
            other => Err(format!(
                "unknown quality target {other:?}; expected preview|interactive|final|verified"
            )),
        }
    }
}

/// What kind of output the caller wants.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum RenderMode {
    /// Scientific buffers only.
    Scientific,
    /// Scientific buffers plus a colorized image.
    Image,
}

/// A complete requested observation.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RenderRequest {
    pub viewport: Viewport,
    pub max_iterations: IterationPolicy,
    pub quality: QualityTarget,
    pub latency_target_ms: Option<f64>,
    pub mode: RenderMode,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quality_parses_case_insensitively() {
        assert_eq!("FINAL".parse::<QualityTarget>(), Ok(QualityTarget::Final));
        assert!("ultra".parse::<QualityTarget>().is_err());
    }

    #[test]
    fn request_round_trips_through_json() {
        let request = RenderRequest {
            viewport: Viewport::full_set(640, 480),
            max_iterations: IterationPolicy {
                max_iterations: 1000,
            },
            quality: QualityTarget::Final,
            latency_target_ms: None,
            mode: RenderMode::Image,
        };
        let json = serde_json::to_string_pretty(&request).expect("serializes");
        let back: RenderRequest = serde_json::from_str(&json).expect("deserializes");
        assert_eq!(back, request);
    }
}

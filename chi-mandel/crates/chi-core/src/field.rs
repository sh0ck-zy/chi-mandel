//! Scientific result buffers, separate from any colorization.

use serde::{Deserialize, Serialize};

/// Classification of a single pixel's computation outcome.
///
/// Status is stored explicitly; it must never be encoded only through
/// color (plan §7.1).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[repr(u32)]
pub enum PixelStatus {
    /// The orbit exceeded the escape radius at the recorded iteration.
    Escaped = 0,
    /// Reached the iteration limit without escaping. Not a proof of
    /// membership, hence "candidate".
    InteriorCandidate = 1,
    /// The computation could not produce a trusted answer under the
    /// current strategy.
    Unresolved = 2,
    /// A numeric failure (non-finite value, overflow) was detected.
    NumericalFailure = 3,
}

/// Result of evaluating one pixel.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct PixelResult {
    pub status: PixelStatus,
    /// For `Escaped`: the first iteration `n` with `|z_n|^2 > 4`.
    /// For `InteriorCandidate`: the iteration limit.
    pub iteration: u32,
    /// Smooth escape value `nu = n + 1 - log2(ln |z_n|)` for escaped
    /// pixels; `0.0` otherwise.
    pub smooth: f32,
}

/// A rectangular buffer of scientific results, row-major from the top-left.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ScientificField {
    pub width: u32,
    pub height: u32,
    pub max_iterations: u32,
    pub statuses: Vec<PixelStatus>,
    pub iterations: Vec<u32>,
    pub smooth: Vec<f32>,
}

impl ScientificField {
    pub fn new(width: u32, height: u32, max_iterations: u32) -> Self {
        let len = width as usize * height as usize;
        Self {
            width,
            height,
            max_iterations,
            statuses: vec![PixelStatus::Unresolved; len],
            iterations: vec![0; len],
            smooth: vec![0.0; len],
        }
    }

    pub fn index(&self, px: u32, py: u32) -> usize {
        debug_assert!(px < self.width && py < self.height);
        py as usize * self.width as usize + px as usize
    }

    pub fn set(&mut self, px: u32, py: u32, result: PixelResult) {
        let i = self.index(px, py);
        self.statuses[i] = result.status;
        self.iterations[i] = result.iteration;
        self.smooth[i] = result.smooth;
    }

    pub fn get(&self, px: u32, py: u32) -> PixelResult {
        let i = self.index(px, py);
        PixelResult {
            status: self.statuses[i],
            iteration: self.iterations[i],
            smooth: self.smooth[i],
        }
    }

    /// Fraction of pixels with the given status.
    pub fn status_fraction(&self, status: PixelStatus) -> f64 {
        if self.statuses.is_empty() {
            return 0.0;
        }
        let count = self.statuses.iter().filter(|s| **s == status).count();
        count as f64 / self.statuses.len() as f64
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn field_starts_unresolved() {
        let f = ScientificField::new(4, 2, 100);
        assert_eq!(f.statuses.len(), 8);
        assert_eq!(f.status_fraction(PixelStatus::Unresolved), 1.0);
    }

    #[test]
    fn set_get_round_trips() {
        let mut f = ScientificField::new(3, 3, 100);
        let r = PixelResult {
            status: PixelStatus::Escaped,
            iteration: 42,
            smooth: 41.5,
        };
        f.set(2, 1, r);
        assert_eq!(f.get(2, 1), r);
        assert_eq!(f.index(2, 1), 5);
    }
}

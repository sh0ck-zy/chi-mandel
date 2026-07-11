//! Reference orbit cache with explicit, testable invalidation.

use crate::orbit::{
    compute_reference, OrbitError, ReferenceOrbit, ReferenceTiming, ORBIT_FORMULA_VERSION,
};
use std::collections::HashMap;
use std::sync::Arc;

/// Everything that identifies an orbit. Any difference is a miss:
/// changing coordinates, precision, iteration budget, or the formula
/// version can never serve a stale orbit.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct OrbitKey {
    pub center_re: String,
    pub center_im: String,
    pub precision_bits: u32,
    pub max_iterations: u32,
    pub formula_version: u32,
}

impl OrbitKey {
    pub fn new(center_re: &str, center_im: &str, precision_bits: u32, max_iterations: u32) -> Self {
        Self {
            center_re: center_re.trim().to_owned(),
            center_im: center_im.trim().to_owned(),
            precision_bits,
            max_iterations,
            formula_version: ORBIT_FORMULA_VERSION,
        }
    }
}

#[derive(Default)]
pub struct OrbitCache {
    entries: HashMap<OrbitKey, Arc<ReferenceOrbit>>,
    pub hits: u64,
    pub misses: u64,
}

impl OrbitCache {
    pub fn new() -> Self {
        Self::default()
    }

    /// Fetch or compute the orbit for a key. Returns the orbit and the
    /// computation timing (None on a cache hit — the orbit cost nothing).
    pub fn get_or_compute(
        &mut self,
        key: &OrbitKey,
    ) -> Result<(Arc<ReferenceOrbit>, Option<ReferenceTiming>), OrbitError> {
        if let Some(orbit) = self.entries.get(key) {
            self.hits += 1;
            return Ok((Arc::clone(orbit), None));
        }
        self.misses += 1;
        let (orbit, timing) = compute_reference(
            &key.center_re,
            &key.center_im,
            key.precision_bits,
            key.max_iterations,
        )?;
        let orbit = Arc::new(orbit);
        self.entries.insert(key.clone(), Arc::clone(&orbit));
        Ok((orbit, Some(timing)))
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn clear(&mut self) {
        self.entries.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RE: &str = "-0.7436438870371587";
    const IM: &str = "0.1318259042053325";

    #[test]
    fn identical_key_hits() {
        let mut cache = OrbitCache::new();
        let key = OrbitKey::new(RE, IM, 128, 1000);
        let (first, timing) = cache.get_or_compute(&key).expect("computes");
        assert!(timing.is_some(), "first fetch computes");
        let (second, timing) = cache.get_or_compute(&key).expect("hits");
        assert!(timing.is_none(), "second fetch is a cache hit");
        assert!(Arc::ptr_eq(&first, &second));
        assert_eq!(cache.hits, 1);
        assert_eq!(cache.misses, 1);
    }

    #[test]
    fn any_key_component_change_invalidates() {
        let mut cache = OrbitCache::new();
        let base = OrbitKey::new(RE, IM, 128, 1000);
        cache.get_or_compute(&base).expect("computes");

        let variants = [
            OrbitKey::new("-0.7436438870371588", IM, 128, 1000),
            OrbitKey::new(RE, "0.1318259042053326", 128, 1000),
            OrbitKey::new(RE, IM, 256, 1000),
            OrbitKey::new(RE, IM, 128, 2000),
            OrbitKey {
                formula_version: ORBIT_FORMULA_VERSION + 1,
                ..base.clone()
            },
        ];
        for key in variants {
            let (_, timing) = cache.get_or_compute(&key).expect("computes");
            assert!(timing.is_some(), "changed key must recompute: {key:?}");
        }
        assert_eq!(cache.misses, 6);
        assert_eq!(cache.hits, 0);
    }

    #[test]
    fn whitespace_in_coordinates_does_not_split_the_cache() {
        let mut cache = OrbitCache::new();
        cache
            .get_or_compute(&OrbitKey::new(" -1 ", "0", 96, 50))
            .expect("computes");
        let (_, timing) = cache
            .get_or_compute(&OrbitKey::new("-1", " 0", 96, 50))
            .expect("hits");
        assert!(timing.is_none());
    }
}

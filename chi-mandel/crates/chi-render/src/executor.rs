//! Frame plan execution: dispatch each tile to its planned backend,
//! validate heuristic classifications, and maintain the tile cache.

use chi_core::{
    ComputeStrategy, PixelResult, PixelStatus, ResolvedViewport, ScientificField, TileBounds,
    TileId, TilePlan,
};
use chi_cpu::escape_time;
use chi_gpu::GpuContext;
use chi_numerics::Complex64;
use chi_planner::FramePlan;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::time::Instant;

/// Identity of a tile result: the exact observation it answers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
struct CacheKey {
    center_re_bits: u64,
    center_im_bits: u64,
    width_bits: u64,
    pixel_width: u32,
    pixel_height: u32,
    tile: TileId,
    max_iterations: u32,
}

impl CacheKey {
    fn new(viewport: &ResolvedViewport, tile: TileId, max_iterations: u32) -> Self {
        Self {
            center_re_bits: viewport.center_re.to_bits(),
            center_im_bits: viewport.center_im.to_bits(),
            width_bits: viewport.width.to_bits(),
            pixel_width: viewport.pixel_width,
            pixel_height: viewport.pixel_height,
            tile,
            max_iterations,
        }
    }
}

#[derive(Debug, Clone)]
struct CachedTile {
    bounds: TileBounds,
    statuses: Vec<PixelStatus>,
    iterations: Vec<u32>,
    smooth: Vec<f32>,
}

/// Per-strategy execution counts for telemetry.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ExecutionTelemetry {
    pub tiles_by_strategy: HashMap<String, u32>,
    pub pixels_by_strategy: HashMap<String, u64>,
    pub gpu: chi_telemetry::GpuPhaseTiming,
    pub gpu_ms: f64,
    pub cpu_ms: f64,
    pub cpu_big_ms: f64,
    /// Arbitrary-precision pixel evaluations performed (the expensive
    /// work the Ç hypothesis tries to avoid).
    pub big_pixel_evals: u64,
    pub classify_ms: f64,
    pub cache_ms: f64,
    pub classify_validation_ms: f64,
    /// Reference orbit computation time (reported separately, plan M5).
    pub reference_ms: f64,
    pub reference_orbits: u32,
    pub orbit_cache_hits: u32,
    pub perturbation_validation_ms: f64,
    /// Perturbation tiles that entered the bounded retry chain.
    pub perturbation_fallbacks: u32,
    /// Local (tile-center) reference orbits computed during retries.
    pub local_reference_orbits: u32,
    /// Retries that escalated to doubled precision.
    pub precision_increases: u32,
    /// Individual glitched pixels repaired with the big oracle.
    pub pixel_repairs: u32,
    /// Classified tiles whose validation samples disagreed and were
    /// recomputed with the CPU f64 fallback.
    pub classify_fallbacks: u32,
    pub cache_hits: u32,
}

/// Executes frame plans and owns the tile result cache.
pub struct PlanExecutor {
    cache: HashMap<CacheKey, CachedTile>,
    orbit_cache: chi_reference::OrbitCache,
    /// Samples per classified tile used to double-check classification.
    classify_validation_samples: u32,
    max_cache_tiles: usize,
}

impl Default for PlanExecutor {
    fn default() -> Self {
        Self::new()
    }
}

impl PlanExecutor {
    pub fn new() -> Self {
        Self {
            cache: HashMap::new(),
            orbit_cache: chi_reference::OrbitCache::new(),
            classify_validation_samples: 8,
            max_cache_tiles: 16_384,
        }
    }

    /// True when a tile's result for this exact observation is cached.
    pub fn is_cached(
        &self,
        viewport: &ResolvedViewport,
        tile: TileId,
        max_iterations: u32,
    ) -> bool {
        self.cache
            .contains_key(&CacheKey::new(viewport, tile, max_iterations))
    }

    /// Execute a frame plan into a scientific field.
    ///
    /// Every pixel of the frame ends covered because the planner emits a
    /// leaf plan for every region (subdivide markers carry no pixels).
    pub fn execute(
        &mut self,
        gpu: Option<&GpuContext>,
        viewport: &ResolvedViewport,
        plan: &FramePlan,
    ) -> (ScientificField, ExecutionTelemetry) {
        self.execute_with_source(gpu, viewport, None, plan)
    }

    /// Like [`Self::execute`], with the persisted decimal-string
    /// viewport available so `CpuBigDirect` tiles can map pixels without
    /// `f64` loss. Without `source`, big tiles degrade to f64.
    pub fn execute_with_source(
        &mut self,
        gpu: Option<&GpuContext>,
        viewport: &ResolvedViewport,
        source: Option<&chi_core::Viewport>,
        plan: &FramePlan,
    ) -> (ScientificField, ExecutionTelemetry) {
        let mut field = ScientificField::new(
            viewport.pixel_width,
            viewport.pixel_height,
            plan.max_iterations,
        );
        let mut telemetry = ExecutionTelemetry::default();

        let mut gpu_tiles: Vec<&TilePlan> = Vec::new();
        let mut perturbation_tiles: Vec<&TilePlan> = Vec::new();

        for tile_plan in &plan.tiles {
            *telemetry
                .tiles_by_strategy
                .entry(tile_plan.strategy.name().to_owned())
                .or_default() += 1;
            if tile_plan.strategy != ComputeStrategy::Subdivide {
                *telemetry
                    .pixels_by_strategy
                    .entry(tile_plan.strategy.name().to_owned())
                    .or_default() += tile_plan.bounds.pixel_count();
            }

            match tile_plan.strategy {
                ComputeStrategy::ReuseCache => {
                    let start = Instant::now();
                    let key = CacheKey::new(viewport, tile_plan.tile, tile_plan.max_iterations);
                    if let Some(cached) = self.cache.get(&key) {
                        blit_tile(&mut field, cached);
                        telemetry.cache_hits += 1;
                    } else {
                        // Planner believed a cache entry existed but it
                        // does not: recompute honestly on CPU.
                        render_tile_cpu_f64(&mut field, viewport, tile_plan);
                    }
                    telemetry.cache_ms += start.elapsed().as_secs_f64() * 1e3;
                }
                ComputeStrategy::ClassifyUniform { status } => {
                    let start = Instant::now();
                    fill_tile(
                        &mut field,
                        &tile_plan.bounds,
                        status,
                        tile_plan.max_iterations,
                    );
                    telemetry.classify_ms += start.elapsed().as_secs_f64() * 1e3;

                    // Validation fallback: sample the classified tile
                    // against the f64 oracle; any disagreement forces a
                    // full recompute. Heuristics never ship unchecked.
                    let vstart = Instant::now();
                    if !self.classification_holds(viewport, tile_plan, status) {
                        render_tile_cpu_f64(&mut field, viewport, tile_plan);
                        telemetry.classify_fallbacks += 1;
                    }
                    telemetry.classify_validation_ms += vstart.elapsed().as_secs_f64() * 1e3;
                }
                ComputeStrategy::CpuF64Direct => {
                    let start = Instant::now();
                    render_tile_cpu_f64(&mut field, viewport, tile_plan);
                    telemetry.cpu_ms += start.elapsed().as_secs_f64() * 1e3;
                }
                ComputeStrategy::CpuBigDirect { precision_bits } => {
                    let start = Instant::now();
                    match source {
                        Some(persisted) => {
                            render_tile_cpu_big(&mut field, persisted, tile_plan, precision_bits);
                            telemetry.big_pixel_evals += tile_plan.bounds.pixel_count();
                        }
                        None => {
                            // No lossless coordinates available: degrade
                            // to f64 rather than fabricate precision.
                            render_tile_cpu_f64(&mut field, viewport, tile_plan);
                        }
                    }
                    telemetry.cpu_big_ms += start.elapsed().as_secs_f64() * 1e3;
                }
                ComputeStrategy::GpuF32Direct => {
                    gpu_tiles.push(tile_plan);
                }
                ComputeStrategy::GpuPerturbation { .. } => {
                    perturbation_tiles.push(tile_plan);
                }
                ComputeStrategy::Subdivide => {
                    // Marker only: children carry the pixels.
                }
            }
        }

        if !gpu_tiles.is_empty() {
            let bounds: Vec<TileBounds> = gpu_tiles.iter().map(|t| t.bounds).collect();
            match gpu {
                Some(context) => {
                    match chi_gpu::render_tiles_f32(
                        context,
                        viewport,
                        &bounds,
                        plan.max_iterations,
                        &mut field,
                    ) {
                        Ok(t) => {
                            telemetry.gpu.accumulate(&t);
                            telemetry.gpu_ms += t.total_ms();
                        }
                        Err(err) => {
                            // GPU failure: CPU fallback, never a blank tile.
                            tracing::warn!(error = %err, "GPU tile batch failed; CPU fallback");
                            let start = Instant::now();
                            for tile_plan in &gpu_tiles {
                                render_tile_cpu_f64(&mut field, viewport, tile_plan);
                            }
                            telemetry.cpu_ms += start.elapsed().as_secs_f64() * 1e3;
                        }
                    }
                }
                None => {
                    let start = Instant::now();
                    for tile_plan in &gpu_tiles {
                        render_tile_cpu_f64(&mut field, viewport, tile_plan);
                    }
                    telemetry.cpu_ms += start.elapsed().as_secs_f64() * 1e3;
                }
            }
        }

        if !perturbation_tiles.is_empty() {
            self.execute_perturbation(
                gpu,
                viewport,
                source,
                plan,
                &perturbation_tiles,
                &mut field,
                &mut telemetry,
            );
        }

        self.store_in_cache(viewport, plan, &field);
        (field, telemetry)
    }

    /// Perturbation path: one reference orbit at the viewport center,
    /// GPU deltas, big-oracle sample validation, per-tile fallback.
    #[allow(clippy::too_many_arguments)]
    fn execute_perturbation(
        &mut self,
        gpu: Option<&GpuContext>,
        viewport: &ResolvedViewport,
        source: Option<&chi_core::Viewport>,
        plan: &FramePlan,
        tiles: &[&TilePlan],
        field: &mut ScientificField,
        telemetry: &mut ExecutionTelemetry,
    ) {
        let Some(persisted) = source else {
            // Without lossless coordinates there is no valid reference;
            // degrade to f64 rather than fabricate precision.
            let start = Instant::now();
            for tile_plan in tiles {
                render_tile_cpu_f64(field, viewport, tile_plan);
            }
            telemetry.cpu_ms += start.elapsed().as_secs_f64() * 1e3;
            return;
        };

        let precision_bits = chi_numerics::estimate_precision_bits(
            viewport.dx,
            &chi_numerics::PrecisionGuard::default(),
        );

        let orbit_key = chi_reference::OrbitKey::new(
            &persisted.center_re,
            &persisted.center_im,
            precision_bits,
            plan.max_iterations,
        );
        let orbit = match self.orbit_cache.get_or_compute(&orbit_key) {
            Ok((orbit, timing)) => {
                if let Some(t) = timing {
                    telemetry.reference_ms += t.compute_ms;
                    telemetry.reference_orbits += 1;
                } else {
                    telemetry.orbit_cache_hits += 1;
                }
                orbit
            }
            Err(err) => {
                tracing::warn!(error = %err, "reference orbit failed; big fallback");
                let start = Instant::now();
                for tile_plan in tiles {
                    render_tile_cpu_big(field, persisted, tile_plan, precision_bits);
                    telemetry.big_pixel_evals += tile_plan.bounds.pixel_count();
                }
                telemetry.cpu_big_ms += start.elapsed().as_secs_f64() * 1e3;
                return;
            }
        };

        let bounds: Vec<TileBounds> = tiles.iter().map(|t| t.bounds).collect();
        let center_pixel = (
            viewport.pixel_width as f32 / 2.0,
            viewport.pixel_height as f32 / 2.0,
        );
        let gpu_ok = match gpu {
            Some(context) => match chi_gpu::render_tiles_perturbation(
                context,
                viewport,
                &bounds,
                &orbit.as_f32_pairs(),
                orbit.escaped_at.is_some(),
                plan.max_iterations,
                center_pixel,
                field,
            ) {
                Ok(t) => {
                    telemetry.gpu.accumulate(&t);
                    telemetry.gpu_ms += t.total_ms();
                    true
                }
                Err(err) => {
                    tracing::warn!(error = %err, "perturbation batch failed; big fallback");
                    false
                }
            },
            None => false,
        };

        if !gpu_ok {
            let start = Instant::now();
            for tile_plan in tiles {
                render_tile_cpu_big(field, persisted, tile_plan, precision_bits);
                telemetry.big_pixel_evals += tile_plan.bounds.pixel_count();
            }
            telemetry.cpu_big_ms += start.elapsed().as_secs_f64() * 1e3;
            return;
        }

        // Bounded retry chain per suspect tile (Milestone 7): local
        // reference orbit, then increased precision, then exhaustive
        // arbitrary precision. Predictions never ship unchecked, and
        // the loop cannot recurse: each attempt is strictly stronger
        // and the chain has a fixed length.
        let vstart = Instant::now();
        for tile_plan in tiles {
            let unresolved = count_unresolved(field, &tile_plan.bounds);
            let suspect = unresolved > 0
                || !self.perturbation_holds(persisted, tile_plan, precision_bits, field);
            if !suspect {
                continue;
            }
            self.retry_tile(
                gpu,
                viewport,
                persisted,
                tile_plan,
                precision_bits,
                field,
                telemetry,
            );
        }
        telemetry.perturbation_validation_ms += vstart.elapsed().as_secs_f64() * 1e3;
    }

    /// Bounded fallback chain for one suspect perturbation tile:
    ///
    /// 1. local reference orbit at the tile center, same precision;
    /// 2. local reference orbit at doubled precision;
    /// 3. per-pixel arbitrary precision (terminal — cannot fail to
    ///    produce an explicit status).
    ///
    /// After each perturbation attempt, residual glitched pixels are
    /// repaired individually with the big oracle when few, otherwise
    /// the chain continues. No attempt repeats: termination is by
    /// construction.
    #[allow(clippy::too_many_arguments)]
    fn retry_tile(
        &mut self,
        gpu: Option<&GpuContext>,
        viewport: &ResolvedViewport,
        persisted: &chi_core::Viewport,
        tile_plan: &TilePlan,
        precision_bits: u32,
        field: &mut ScientificField,
        telemetry: &mut ExecutionTelemetry,
    ) {
        telemetry.perturbation_fallbacks += 1;
        let bounds = tile_plan.bounds;
        let max_pixel_repairs = (bounds.pixel_count() / 20).max(16);

        // Where f64 pixel mapping is still exact, retries cannot beat a
        // direct f64 recompute (the disagreement comes from f32 delta
        // rounding, which local references do not fix): terminal f64.
        let f64_valid = persisted
            .width
            .trim()
            .parse::<f64>()
            .is_ok_and(|w| w >= 1e-12);
        if f64_valid {
            let start = Instant::now();
            render_tile_cpu_f64(field, viewport, tile_plan);
            telemetry.cpu_ms += start.elapsed().as_secs_f64() * 1e3;
            return;
        }

        for (attempt, bits) in [(1u32, precision_bits), (2, precision_bits * 2)] {
            let Some(context) = gpu else { break };
            // Local reference at the tile's center pixel.
            let cx = bounds.pixel_x + bounds.width / 2;
            let cy = bounds.pixel_y + bounds.height / 2;
            let Ok(center) = chi_cpu::big_pixel_center(persisted, cx, cy, bits) else {
                break;
            };
            let key = chi_reference::OrbitKey::new(
                &center.re.to_string(),
                &center.im.to_string(),
                bits,
                tile_plan.max_iterations,
            );
            let orbit = match self.orbit_cache.get_or_compute(&key) {
                Ok((orbit, timing)) => {
                    if let Some(t) = timing {
                        telemetry.reference_ms += t.compute_ms;
                        telemetry.local_reference_orbits += 1;
                    } else {
                        telemetry.orbit_cache_hits += 1;
                    }
                    orbit
                }
                Err(_) => break,
            };
            if attempt == 2 {
                telemetry.precision_increases += 1;
            }

            let ok = chi_gpu::render_tiles_perturbation(
                context,
                viewport,
                &[bounds],
                &orbit.as_f32_pairs(),
                orbit.escaped_at.is_some(),
                tile_plan.max_iterations,
                (cx as f32 + 0.5, cy as f32 + 0.5),
                field,
            )
            .map(|t| {
                telemetry.gpu.accumulate(&t);
                telemetry.gpu_ms += t.total_ms();
            })
            .is_ok();
            if !ok {
                break;
            }

            let unresolved = count_unresolved(field, &bounds);
            if u64::from(unresolved) <= max_pixel_repairs
                && self.perturbation_holds(persisted, tile_plan, bits, field)
            {
                if unresolved > 0 {
                    self.repair_unresolved_pixels(persisted, tile_plan, bits, field, telemetry);
                }
                return;
            }
        }

        // Terminal fallback: exhaustive arbitrary precision.
        let start = Instant::now();
        render_tile_cpu_big(field, persisted, tile_plan, precision_bits * 2);
        telemetry.big_pixel_evals += bounds.pixel_count();
        telemetry.cpu_big_ms += start.elapsed().as_secs_f64() * 1e3;
    }

    /// Recompute each remaining unresolved pixel of a tile with the big
    /// oracle. Terminal per pixel: the result is an explicit status.
    fn repair_unresolved_pixels(
        &mut self,
        persisted: &chi_core::Viewport,
        tile_plan: &TilePlan,
        precision_bits: u32,
        field: &mut ScientificField,
        telemetry: &mut ExecutionTelemetry,
    ) {
        let bounds = &tile_plan.bounds;
        for ly in 0..bounds.height {
            for lx in 0..bounds.width {
                let px = bounds.pixel_x + lx;
                let py = bounds.pixel_y + ly;
                if field.get(px, py).status != PixelStatus::Unresolved {
                    continue;
                }
                let result = match chi_cpu::big_pixel_center(persisted, px, py, precision_bits) {
                    Ok(c) => chi_cpu::escape_time_big(&c, tile_plan.max_iterations),
                    Err(_) => chi_core::PixelResult {
                        status: PixelStatus::NumericalFailure,
                        iteration: 0,
                        smooth: 0.0,
                    },
                };
                field.set(px, py, result);
                telemetry.big_pixel_evals += 1;
                telemetry.pixel_repairs += 1;
            }
        }
    }

    /// Oracle spot check of a perturbation-rendered tile. Uses the f64
    /// oracle where f64 pixel mapping is still exact (cheap), the big
    /// oracle below that.
    fn perturbation_holds(
        &self,
        persisted: &chi_core::Viewport,
        tile_plan: &TilePlan,
        precision_bits: u32,
        field: &ScientificField,
    ) -> bool {
        // f64 mapping resolves distinct pixels down to this width; the
        // planner uses the same threshold (PlannerConfig::cpu_f64_min_width).
        const F64_ORACLE_MIN_WIDTH: f64 = 1e-12;
        let f64_ok = persisted
            .width
            .trim()
            .parse::<f64>()
            .is_ok_and(|w| w >= F64_ORACLE_MIN_WIDTH);
        let resolved = if f64_ok {
            persisted.resolve_f64().ok()
        } else {
            None
        };

        let bounds = &tile_plan.bounds;
        let n = 4u32;
        // Tolerance policy: any status disagreement fails; iteration
        // drift beyond +-3 fails; more than one sample drifting beyond
        // +-1 fails. Chaotic boundary pixels legitimately drift a
        // little under f32 delta rounding — a full-precision recompute
        // for a one-count drift would burn the savings the planner
        // exists to create, while real glitches move counts far more.
        let mut small_drifts = 0u32;
        for k in 0..n {
            let px = bounds.pixel_x + ((2 * k + 1) * bounds.width) / (2 * n);
            let py = bounds.pixel_y + ((2 * (n - 1 - k) + 1) * bounds.height) / (2 * n);
            let actual = field.get(px, py);
            if actual.status == PixelStatus::Unresolved {
                return false;
            }
            let oracle = match &resolved {
                Some(viewport) => {
                    let (re, im) = viewport.pixel_center(px, py);
                    escape_time(Complex64::new(re, im), tile_plan.max_iterations)
                }
                None => {
                    let Ok(c) = chi_cpu::big_pixel_center(persisted, px, py, precision_bits) else {
                        return false;
                    };
                    chi_cpu::escape_time_big(&c, tile_plan.max_iterations)
                }
            };
            if actual.status != oracle.status {
                return false;
            }
            let drift = actual.iteration.abs_diff(oracle.iteration);
            if drift > 3 {
                return false;
            }
            if drift > 1 {
                small_drifts += 1;
                if small_drifts > 1 {
                    return false;
                }
            }
        }
        true
    }

    /// Check a classified tile's samples against the f64 oracle.
    fn classification_holds(
        &self,
        viewport: &ResolvedViewport,
        tile_plan: &TilePlan,
        status: PixelStatus,
    ) -> bool {
        let bounds = &tile_plan.bounds;
        let n = self.classify_validation_samples;
        for k in 0..n {
            // Deterministic low-discrepancy-ish diagonal sample pattern,
            // offset from the planner's corner-anchored grid so
            // validation does not resample the same points.
            let px = bounds.pixel_x + ((2 * k + 1) * bounds.width) / (2 * n);
            let py = bounds.pixel_y + ((2 * (n - 1 - k) + 1) * bounds.height) / (2 * n);
            let (re, im) = viewport.pixel_center(px, py);
            let oracle = escape_time(Complex64::new(re, im), tile_plan.max_iterations);
            if oracle.status != status {
                return false;
            }
        }
        true
    }

    fn store_in_cache(
        &mut self,
        viewport: &ResolvedViewport,
        plan: &FramePlan,
        field: &ScientificField,
    ) {
        if self.cache.len() > self.max_cache_tiles {
            self.cache.clear();
        }
        for tile_plan in &plan.tiles {
            if tile_plan.strategy == ComputeStrategy::Subdivide {
                continue;
            }
            let key = CacheKey::new(viewport, tile_plan.tile, tile_plan.max_iterations);
            self.cache
                .entry(key)
                .or_insert_with(|| extract_tile(field, &tile_plan.bounds));
        }
    }
}

fn count_unresolved(field: &ScientificField, bounds: &TileBounds) -> u32 {
    let mut count = 0;
    for ly in 0..bounds.height {
        for lx in 0..bounds.width {
            if field.get(bounds.pixel_x + lx, bounds.pixel_y + ly).status == PixelStatus::Unresolved
            {
                count += 1;
            }
        }
    }
    count
}

fn fill_tile(field: &mut ScientificField, bounds: &TileBounds, status: PixelStatus, iter: u32) {
    let iteration = match status {
        PixelStatus::InteriorCandidate => iter,
        _ => 0,
    };
    for ly in 0..bounds.height {
        for lx in 0..bounds.width {
            field.set(
                bounds.pixel_x + lx,
                bounds.pixel_y + ly,
                PixelResult {
                    status,
                    iteration,
                    smooth: 0.0,
                },
            );
        }
    }
}

fn render_tile_cpu_big(
    field: &mut ScientificField,
    persisted: &chi_core::Viewport,
    plan: &TilePlan,
    precision_bits: u32,
) {
    let bounds = &plan.bounds;
    for ly in 0..bounds.height {
        for lx in 0..bounds.width {
            let px = bounds.pixel_x + lx;
            let py = bounds.pixel_y + ly;
            let result = match chi_cpu::big_pixel_center(persisted, px, py, precision_bits) {
                Ok(c) => chi_cpu::escape_time_big(&c, plan.max_iterations),
                Err(_) => chi_core::PixelResult {
                    status: PixelStatus::NumericalFailure,
                    iteration: 0,
                    smooth: 0.0,
                },
            };
            field.set(px, py, result);
        }
    }
}

fn render_tile_cpu_f64(field: &mut ScientificField, viewport: &ResolvedViewport, plan: &TilePlan) {
    let bounds = &plan.bounds;
    for ly in 0..bounds.height {
        for lx in 0..bounds.width {
            let px = bounds.pixel_x + lx;
            let py = bounds.pixel_y + ly;
            let (re, im) = viewport.pixel_center(px, py);
            field.set(
                px,
                py,
                escape_time(Complex64::new(re, im), plan.max_iterations),
            );
        }
    }
}

fn extract_tile(field: &ScientificField, bounds: &TileBounds) -> CachedTile {
    let mut statuses = Vec::with_capacity(bounds.pixel_count() as usize);
    let mut iterations = Vec::with_capacity(bounds.pixel_count() as usize);
    let mut smooth = Vec::with_capacity(bounds.pixel_count() as usize);
    for ly in 0..bounds.height {
        for lx in 0..bounds.width {
            let r = field.get(bounds.pixel_x + lx, bounds.pixel_y + ly);
            statuses.push(r.status);
            iterations.push(r.iteration);
            smooth.push(r.smooth);
        }
    }
    CachedTile {
        bounds: *bounds,
        statuses,
        iterations,
        smooth,
    }
}

fn blit_tile(field: &mut ScientificField, cached: &CachedTile) {
    let bounds = &cached.bounds;
    let mut i = 0usize;
    for ly in 0..bounds.height {
        for lx in 0..bounds.width {
            field.set(
                bounds.pixel_x + lx,
                bounds.pixel_y + ly,
                PixelResult {
                    status: cached.statuses[i],
                    iteration: cached.iterations[i],
                    smooth: cached.smooth[i],
                },
            );
            i += 1;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chi_core::Viewport;
    use chi_planner::{plan_frame, PlannerConfig, RulesPlannerV1};

    fn run_plan(n: u32, max_iter: u32) -> (ScientificField, ExecutionTelemetry, PlanExecutor) {
        let viewport = Viewport::full_set(n, n).resolve_f64().expect("resolves");
        let config = PlannerConfig::default();
        let planner = RulesPlannerV1 {
            config: config.clone(),
        };
        let plan = plan_frame(&planner, &config, &viewport, max_iter, &|_| false);
        let mut executor = PlanExecutor::new();
        let (field, telemetry) = executor.execute(None, &viewport, &plan);
        (field, telemetry, executor)
    }

    #[test]
    fn executed_plan_covers_every_pixel() {
        let (field, _, _) = run_plan(256, 300);
        assert_eq!(field.status_fraction(PixelStatus::Unresolved), 0.0);
    }

    #[test]
    fn executed_plan_matches_direct_render_on_samples() {
        let viewport = Viewport::full_set(256, 256)
            .resolve_f64()
            .expect("resolves");
        let (field, _, _) = run_plan(256, 300);
        let report = chi_cpu::compare_sampled(&field, &viewport, 8);
        // ClassifyUniform can differ from the oracle only inside a tile
        // whose 25 planner samples and 8 validation samples all agreed;
        // allow a very small residual.
        assert!(
            report.status_mismatch_rate() < 0.005,
            "status mismatch {:.4}",
            report.status_mismatch_rate()
        );
    }

    #[test]
    fn deep_zoom_executes_with_arbitrary_precision() {
        // Width 1e-14 over 32 px: pixel scale ~3e-16, below f64's
        // resolution near this center (an escaping region at ~360
        // iterations, probed with the big oracle).
        let persisted = chi_core::Viewport {
            center_re: "-0.235125".into(),
            center_im: "0.827215".into(),
            width: "0.00000000000001".into(),
            pixel_width: 32,
            pixel_height: 32,
        };
        let resolved = persisted.resolve_f64().expect("resolves");
        let config = PlannerConfig::default();
        let planner = RulesPlannerV1 {
            config: config.clone(),
        };
        let plan = plan_frame(&planner, &config, &resolved, 3000, &|_| false);
        assert!(plan
            .tiles
            .iter()
            .all(|t| matches!(t.strategy, ComputeStrategy::GpuPerturbation { .. })));

        // Without a GPU the executor must fall back to the big path.
        let mut executor = PlanExecutor::new();
        let (field, telemetry) =
            executor.execute_with_source(None, &resolved, Some(&persisted), &plan);
        assert_eq!(field.status_fraction(PixelStatus::Unresolved), 0.0);
        assert_eq!(telemetry.big_pixel_evals, 32 * 32);
        assert!(field.status_fraction(PixelStatus::Escaped) > 0.99);

        // Identity spot-check: the executed result must equal a direct
        // big evaluation at the executor's estimated precision.
        let precision_bits = chi_numerics::estimate_precision_bits(
            resolved.dx,
            &chi_numerics::PrecisionGuard::default(),
        );
        for &(px, py) in &[(0u32, 0u32), (17, 5), (31, 31)] {
            let c = chi_cpu::big_pixel_center(&persisted, px, py, precision_bits).expect("maps");
            let expected = chi_cpu::escape_time_big(&c, plan.max_iterations);
            assert_eq!(field.get(px, py), expected, "pixel ({px}, {py})");
        }
    }

    #[test]
    fn deep_zoom_uses_gpu_perturbation_when_available() {
        let Ok(gpu) = chi_gpu::GpuContext::new() else {
            eprintln!("skipping: no GPU adapter available");
            return;
        };
        let persisted = chi_core::Viewport {
            center_re: "-0.235125".into(),
            center_im: "0.827215".into(),
            width: "0.00000000000001".into(),
            pixel_width: 64,
            pixel_height: 64,
        };
        let resolved = persisted.resolve_f64().expect("resolves");
        let config = PlannerConfig::default();
        let planner = RulesPlannerV1 {
            config: config.clone(),
        };
        let plan = plan_frame(&planner, &config, &resolved, 3000, &|_| false);

        let mut executor = PlanExecutor::new();
        let (field, telemetry) =
            executor.execute_with_source(Some(&gpu), &resolved, Some(&persisted), &plan);

        assert_eq!(telemetry.reference_orbits, 1, "one center orbit computed");
        assert!(telemetry.gpu_ms > 0.0, "perturbation ran on GPU");
        assert_eq!(
            telemetry.big_pixel_evals, 0,
            "no full-precision tiles when perturbation validates"
        );
        assert_eq!(field.status_fraction(PixelStatus::Unresolved), 0.0);
        assert!(field.status_fraction(PixelStatus::Escaped) > 0.99);

        // Second identical frame: tile cache serves everything; the
        // orbit is not recomputed.
        let plan2 = plan_frame(&planner, &config, &resolved, 3000, &|d| {
            executor.is_cached(&resolved, d.id, 3000)
        });
        let (field2, telemetry2) =
            executor.execute_with_source(Some(&gpu), &resolved, Some(&persisted), &plan2);
        assert!(telemetry2.cache_hits > 0);
        assert_eq!(telemetry2.reference_orbits, 0);
        assert_eq!(field, field2);
    }

    #[test]
    fn glitched_pixels_are_repaired_to_explicit_states() {
        let persisted = chi_core::Viewport {
            center_re: "-0.235125".into(),
            center_im: "0.827215".into(),
            width: "0.00000000000001".into(),
            pixel_width: 32,
            pixel_height: 32,
        };
        let plan_tile = TilePlan {
            tile: chi_core::TileId {
                level: 0,
                x: 0,
                y: 0,
            },
            bounds: TileBounds {
                pixel_x: 0,
                pixel_y: 0,
                width: 32,
                height: 32,
            },
            strategy: ComputeStrategy::GpuPerturbation {
                reference_id: chi_core::ReferenceId(0),
                numeric_mode: chi_core::DeltaNumericMode::F32,
            },
            max_iterations: 1000,
            refinement_level: 0,
            expected_error: chi_core::ErrorEstimate::unknown(chi_core::ConfidenceLevel::Heuristic),
            reason: chi_core::PlannerReason {
                code: chi_core::ReasonCode::DeepZoomBigFloat,
                detail: "test".into(),
            },
        };

        // Simulate a perturbation output with glitched pixels.
        let mut field = ScientificField::new(32, 32, 1000);
        let mut telemetry = ExecutionTelemetry::default();
        let mut executor = PlanExecutor::new();
        executor.repair_unresolved_pixels(&persisted, &plan_tile, 128, &mut field, &mut telemetry);

        // Every pixel must end in an explicit terminal state.
        assert_eq!(field.status_fraction(PixelStatus::Unresolved), 0.0);
        assert_eq!(telemetry.pixel_repairs, 32 * 32);
        assert_eq!(telemetry.big_pixel_evals, 32 * 32);
        // The oracle classifies; nothing may remain in a limbo state.
        for py in 0..32 {
            for px in 0..32 {
                let s = field.get(px, py).status;
                assert!(
                    matches!(
                        s,
                        PixelStatus::Escaped
                            | PixelStatus::InteriorCandidate
                            | PixelStatus::NumericalFailure
                    ),
                    "pixel ({px},{py}) ended {s:?}"
                );
            }
        }
    }

    #[test]
    fn second_frame_reuses_cache() {
        let viewport = Viewport::full_set(128, 128)
            .resolve_f64()
            .expect("resolves");
        let config = PlannerConfig::default();
        let planner = RulesPlannerV1 {
            config: config.clone(),
        };
        let mut executor = PlanExecutor::new();

        let plan1 = plan_frame(&planner, &config, &viewport, 300, &|_| false);
        let (field1, t1) = executor.execute(None, &viewport, &plan1);
        assert_eq!(t1.cache_hits, 0);

        let plan2 = plan_frame(&planner, &config, &viewport, 300, &|d| {
            executor.is_cached(&viewport, d.id, 300)
        });
        let (field2, t2) = executor.execute(None, &viewport, &plan2);
        assert!(t2.cache_hits > 0, "expected cache hits on identical frame");
        assert_eq!(field1, field2, "cache must not change results");
    }
}

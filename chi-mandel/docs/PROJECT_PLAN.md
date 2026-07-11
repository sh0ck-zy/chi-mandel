# Ç-Mandel: Complete Project Plan

> **Revision 2, 11 July 2026:** The project now includes a learned fractal-compression track inspired by the inverse IFS/collage problem described by Michael Barnsley. The exact renderer remains the teacher and verifier. The new track attempts to learn compact generative programs for multiscale Mandelbrot scientific fields, with explicit residuals and uncertainty. See `FRACTAL_COMPRESSION_TRACK.md`.


## 0. Executive decision

Build a local research renderer first, not a product, not a new operating system, and not new hardware.

The project will run on the existing MacBook Pro M4 Pro with 24 GB unified memory.

The initial stack is:

- Rust for the engine and tooling;
- `wgpu` for GPU compute through Metal;
- WGSL compute shaders;
- `rug` for CPU arbitrary precision;
- `egui`/`eframe` for an inspectable desktop UI;
- a deterministic adaptive planner before any learned planner.

The codebase must make it possible to add a direct Metal backend later, but direct Metal is not the starting point. The first risk is whether the Ç planning hypothesis creates measurable gains, not whether the lowest-level API can be optimized by another 10%.

---

# 1. Research thesis

## 1.1 Project motto

> **Never compute more Mandelbrot than the observation requires.**

## 1.2 Narrow hypothesis

Given:

- a viewport `V`;
- output resolution `R`;
- an iteration policy `I`;
- an acceptable error or quality policy `ε`;
- a latency target `τ`;
- available compute and memory budget `B`;

an adaptive planner can choose a local execution plan:

\[
\Pi_\chi(V,R,I,\epsilon,\tau,B) \rightarrow P
\]

where `P` specifies, per tile:

- numeric representation;
- compute backend;
- reference orbit;
- perturbation strategy;
- subdivision level;
- iteration limit;
- refinement policy;
- fallback policy;
- confidence or validation state.

The renderer executes:

\[
\operatorname{Render}(P)
\rightarrow
(\text{image},\text{telemetry},\text{uncertainty map})
\]

## 1.3 What this would prove

If successful, the project would support this computational proposition:

> An observation-conditioned, adaptive, local representation can avoid materializing unnecessary work in a complex deterministic system.

It would not prove:

- that Ç is quantum;
- that the universe is a GPU;
- that the universe is computational;
- that the Mandelbrot set has been mathematically solved;
- that arbitrary states can always be compressed;
- that the implementation is state of the art without external comparison.

## 1.4 Core hypotheses

### H1: Adaptive precision

Most pixels should use cheap arithmetic. Expensive arithmetic should be reserved for the fraction that requires it.

### H2: Adaptive representation

A high-precision reference orbit plus local perturbations can replace independent high-precision iteration for nearby pixels.

### H3: Adaptive spatial work

Uniform or easy regions can be classified or computed cheaply, while difficult boundary regions receive recursive refinement.

### H4: Observation conditioning

The best strategy depends on viewport, resolution, quality target, iteration policy, and latency target. There is no single best strategy for every requested observation.

### H5: Learned planning

After deterministic planning and a benchmark dataset exist, a learned cost model may select better plans than static thresholds on held-out workload families.

### H6: Learned fractal program

A compact code containing self-similar transforms, a shared implicit decoder, and sparse residuals may represent a multiscale Mandelbrot scientific field more efficiently than explicit samples.

### H7: Verified generative decoding

A learned code can provide a fast predicted preview while an exact renderer selectively verifies and corrects regions according to calibrated uncertainty.

These hypotheses are specified in `FRACTAL_COMPRESSION_TRACK.md`.

## 1.5 Falsification

The project does not support the Ç hypothesis for this domain if fair experiments show that:

- planner overhead cancels saved work;
- output quality or correctness becomes worse;
- gains exist only against intentionally weak baselines;
- gains disappear against fixed modern perturbation strategies;
- results depend on a few hand-picked locations;
- the adaptive strategy regresses badly on ordinary views;
- there is no stable break-even region where adaptivity is useful.

A negative result is still a valid research result.

---

# 2. Why Mandelbrot is the right first laboratory

The Mandelbrot set is defined by a tiny rule but produces unbounded visible complexity.

For each complex parameter:

\[
c=x+iy
\]

start with:

\[
z_0=0
\]

and iterate:

\[
z_{n+1}=z_n^2+c
\]

In real components:

\[
x_{n+1}=x_n^2-y_n^2+c_x
\]

\[
y_{n+1}=2x_ny_n+c_y
\]

A point is known to escape when:

\[
|z_n|^2=x_n^2+y_n^2>4
\]

The renderer can avoid a square root by comparing squared magnitude with `4`.

The Mandelbrot set is useful because:

- different pixels require different iteration counts;
- neighboring pixels share structure;
- deep zooms need increasing coordinate precision;
- the boundary is difficult while many other regions are easy;
- GPU parallelism is natural;
- the result is immediately visible;
- performance, memory, expensive precision work, and error can all be measured.

---

# 3. Deep-zoom mathematics

## 3.1 Reference orbit

Choose a high-precision reference point:

\[
C
\]

Compute its orbit on CPU:

\[
Z_0=0
\]

\[
Z_{n+1}=Z_n^2+C
\]

## 3.2 Perturbation

For a nearby pixel:

\[
c=C+\delta c
\]

and:

\[
z_n=Z_n+\delta z_n
\]

then:

\[
\delta z_{n+1}
=
2Z_n\delta z_n
+
(\delta z_n)^2
+
\delta c
\]

with:

\[
\delta z_0=0
\]

The CPU computes the expensive high-precision reference orbit once.

The GPU computes many cheaper local perturbation orbits in parallel.

This is the first concrete manifestation of Ç:

\[
\text{shared generative structure}
+
\text{local difference}
\rightarrow
\text{requested observation}
\]

## 3.3 Smooth escape value

For color-independent scientific output, store escape iteration and status. Smooth escape can be computed separately using a documented variant such as:

\[
\nu
=
n+1-\log_2(\log|z_n|)
\]

The exact formula implementation must be tested and separated from palette mapping.

## 3.4 Numerical policy

Do not try to implement arbitrary-precision arithmetic on the GPU in V1.

Use:

- CPU arbitrary precision for reference orbits and correctness samples;
- GPU `f32` direct iteration for shallow and moderate views;
- GPU low-precision perturbations relative to the reference orbit;
- explicit unresolved or unstable flags;
- CPU fallback only where necessary.

Future numeric modes may include a scaled representation:

```rust
pub struct ScaledComplex32 {
    pub mantissa_re: f32,
    pub mantissa_im: f32,
    pub exponent: i32,
}
```

Do not implement this until a benchmark fixture demonstrates that plain low-precision deltas are the limiting factor.

---

# 4. Technology and repository

## 4.1 Repository structure

```text
chi-mandel/
├── Cargo.toml
├── Cargo.lock
├── README.md
├── LICENSE
├── docs/
│   ├── VISION.md
│   ├── PROJECT_PLAN.md
│   ├── RESEARCH_LOG.md
│   └── ADR/
├── crates/
│   ├── chi-core/
│   ├── chi-numerics/
│   ├── chi-reference/
│   ├── chi-planner/
│   ├── chi-cpu/
│   ├── chi-gpu/
│   ├── chi-render/
│   ├── chi-telemetry/
│   ├── chi-bench/
│   ├── chi-cli/
│   └── chi-app/
├── shaders/
│   ├── escape_time.wgsl
│   ├── perturbation.wgsl
│   ├── classify_tile.wgsl
│   └── colorize.wgsl
├── fixtures/
│   ├── viewports/
│   ├── golden/
│   └── benchmark-suites/
├── scripts/
│   ├── setup_macos.sh
│   ├── benchmark.sh
│   └── export_report.py
└── .github/
    └── workflows/
        └── ci.yml
```

Start with fewer crates if necessary, but preserve these architectural boundaries.

## 4.2 Responsibilities

### `chi-core`

Owns:

- domain types;
- viewport;
- render request;
- tile identifiers;
- pixel results;
- quality target;
- error states.

Must not depend on UI, wgpu, or arbitrary-precision implementation details.

### `chi-numerics`

Owns:

- `Complex64`;
- `BigComplex`;
- coordinate parsing;
- precision estimation;
- future scaled numeric types.

### `chi-reference`

Owns:

- high-precision reference orbit generation;
- reference cache;
- conversion to GPU upload representation;
- validation.

### `chi-planner`

Owns:

- tile sampling;
- feature extraction;
- strategy selection;
- cost estimation;
- replanning;
- refinement and fallback decisions.

Must not invoke wgpu directly.

### `chi-cpu`

Owns:

- direct `f64` baseline;
- arbitrary-precision oracle;
- sparse validation;
- CPU fallback.

### `chi-gpu`

Owns:

- wgpu initialization;
- Metal adapter selection;
- compute pipelines;
- buffers;
- shader dispatch;
- readback;
- GPU timing where available.

### `chi-render`

Owns:

- render orchestration;
- tile queue;
- cancellation;
- progressive refinement;
- compositing.

### `chi-telemetry`

Owns:

- structured events;
- planner traces;
- benchmark records;
- JSON and CSV export.

### `chi-app`

Owns:

- UI;
- navigation;
- diagnostic overlays;
- saved locations.

---

# 5. Core domain types

## 5.1 `Complex64`

```rust
pub struct Complex64 {
    pub re: f64,
    pub im: f64,
}
```

Implement explicit arithmetic and tests.

## 5.2 `BigComplex`

```rust
pub struct BigComplex {
    pub re: rug::Float,
    pub im: rug::Float,
}
```

Precision in bits must be explicit at construction.

## 5.3 `Viewport`

Persist deep coordinates as decimal strings:

```rust
pub struct Viewport {
    pub center_re: String,
    pub center_im: String,
    pub width: String,
    pub pixel_width: u32,
    pub pixel_height: u32,
}
```

Never persist deep coordinates as `f64`.

Derived values:

\[
\Delta_x=
\frac{\text{width}}{\text{pixel width}}
\]

\[
\text{height}
=
\text{width}
\cdot
\frac{\text{pixel height}}{\text{pixel width}}
\]

\[
\Delta_y=
\frac{\text{height}}{\text{pixel height}}
\]

## 5.4 `RenderRequest`

```rust
pub struct RenderRequest {
    pub viewport: Viewport,
    pub max_iterations: IterationPolicy,
    pub quality: QualityTarget,
    pub latency_target_ms: Option<f64>,
    pub mode: RenderMode,
}
```

## 5.5 Quality

First version:

```rust
pub enum QualityTarget {
    Preview,
    Interactive,
    Final,
    Verified,
}
```

Later:

```rust
pub struct ErrorBudget {
    pub max_escape_mismatch_rate: f64,
    pub max_smooth_iteration_error: f64,
    pub unresolved_pixel_policy: UnresolvedPixelPolicy,
}
```

## 5.6 Tiles

Start with configurable `64 x 64` tiles.

```rust
pub struct TileId {
    pub level: u8,
    pub x: u32,
    pub y: u32,
}

pub struct TileBounds {
    pub pixel_x: u32,
    pub pixel_y: u32,
    pub width: u32,
    pub height: u32,
}
```

## 5.7 Tile features

```rust
pub struct TileFeatures {
    pub zoom_log10: f64,
    pub sampled_escape_min: u32,
    pub sampled_escape_max: u32,
    pub sampled_escape_variance: f32,
    pub escaped_fraction: f32,
    pub interior_fraction: f32,
    pub unresolved_fraction: f32,
    pub perturbation_stability_score: f32,
    pub estimated_boundary_complexity: f32,
    pub cache_hit: bool,
}
```

## 5.8 Strategies

```rust
pub enum ComputeStrategy {
    CpuF64Direct,
    GpuF32Direct,
    CpuBigDirect {
        precision_bits: u32,
    },
    GpuPerturbation {
        reference_id: ReferenceId,
        numeric_mode: DeltaNumericMode,
    },
    Subdivide,
    ReuseCache,
}
```

## 5.9 Tile plan

```rust
pub struct TilePlan {
    pub tile: TileId,
    pub strategy: ComputeStrategy,
    pub max_iterations: u32,
    pub refinement_level: u8,
    pub expected_error: ErrorEstimate,
    pub reason: PlannerReason,
}
```

Every decision must have an inspectable reason.

---

# 6. Backend and planner contracts

## 6.1 Compute backend

```rust
#[async_trait]
pub trait ComputeBackend: Send + Sync {
    fn name(&self) -> &'static str;

    fn capabilities(&self) -> BackendCapabilities;

    async fn execute(
        &self,
        batch: TileBatch,
        context: &ExecutionContext,
    ) -> Result<TileBatchResult, ComputeError>;
}
```

Initial backends:

```text
CpuF64Backend
CpuBigBackend
WgpuDirectBackend
WgpuPerturbationBackend
```

Possible later backends:

```text
NativeMetalBackend
CudaBackend
RemoteBackend
```

## 6.2 Planner

```rust
pub trait Planner {
    fn plan(
        &self,
        request: &RenderRequest,
        tile: &TileDescriptor,
        features: &TileFeatures,
        hardware: &HardwareProfile,
    ) -> TilePlan;

    fn replan(
        &self,
        previous: &TilePlan,
        outcome: &TileOutcome,
    ) -> TilePlan;
}
```

The planner predicts. The execution and validation layers report actual results.

## 6.3 State machine

```text
Requested
   │
   ▼
Planned
   │
   ▼
Queued
   │
   ▼
Executing
   │
   ├── accepted ──► Complete
   │
   ├── uncertain ─► Refine
   │
   ├── unstable ──► Replan
   │
   └── failed ────► Fallback
```

Per tile:

```rust
pub enum TileState {
    Requested,
    Planned(TilePlan),
    Queued,
    Executing,
    Accepted(TileResult),
    NeedsRefinement(RefinementReason),
    NeedsReplan(ReplanReason),
    Failed(ComputeError),
}
```

---

# 7. Error and validation model

V1 uses operational validation, not a claim of complete mathematical certification.

## 7.1 Pixel status

```rust
#[repr(u32)]
pub enum PixelStatus {
    Escaped = 0,
    InteriorCandidate = 1,
    Unresolved = 2,
    NumericalFailure = 3,
}
```

Do not encode status only through color.

## 7.2 Tile error estimate

```rust
pub struct ErrorEstimate {
    pub unresolved_fraction: f32,
    pub sampled_mismatch_fraction: f32,
    pub max_sampled_smooth_error: f32,
    pub confidence: ConfidenceLevel,
}

pub enum ConfidenceLevel {
    Preview,
    Heuristic,
    CrossChecked,
    VerifiedSamples,
}
```

## 7.3 Validation process

For selected pixels:

1. compute with arbitrary precision;
2. repeat at higher precision;
3. require convergence;
4. compare escape status;
5. compare escape iteration;
6. compare smooth escape value for escaped points.

Record:

- classification mismatch;
- iteration mismatch;
- smooth-value absolute error;
- unresolved;
- numerical failure.

## 7.4 Perturbation instability

The perturbation kernel must mark a pixel unresolved rather than silently colorize a wrong result.

Initial checks:

- non-finite value;
- magnitude collapse relative to reference;
- delta growth beyond a configurable stability ratio;
- sampled disagreement with the arbitrary-precision oracle.

For unresolved work, planner actions are:

1. subdivide tile;
2. create a local reference orbit;
3. increase reference precision;
4. fall back to CPU arbitrary precision.

Use a bounded retry policy. No infinite loops.

---

# 8. Planner versions

## 8.1 Planner V0: fixed baseline

One strategy for the whole frame.

Needed only for comparison.

## 8.2 Planner V1: deterministic rules

Example:

```text
if valid cache exists:
    reuse cache

else if zoom is shallow and quality is preview or interactive:
    GPU f32 direct

else if tile samples are uniform:
    classify or use reduced work

else if a valid reference exists and perturbation is stable:
    GPU perturbation

else if tile complexity is high and tile > minimum size:
    subdivide

else:
    CPU arbitrary-precision fallback
```

All thresholds live in configuration.

## 8.3 Planner V2: cost model

Collect actual outcomes and estimate:

\[
\operatorname{cost}(s,t)
=
\alpha \cdot \text{runtime}
+
\beta \cdot \text{memory}
+
\gamma \cdot \text{error penalty}
\]

for strategy `s` and tile `t`.

Choose the minimum predicted feasible cost.

## 8.4 Planner V3: learned planner

Only after a benchmark dataset exists.

Features:

- tile features;
- viewport features;
- quality target;
- hardware profile;
- historical outcomes.

Targets:

- runtime;
- error;
- unresolved fraction;
- fallback count;
- memory estimate.

Begin with interpretable models:

- gradient-boosted trees;
- random forest;
- small decision tree distilled from a stronger model.

Do not begin with a neural network.

Always keep the deterministic fallback.

---

# 9. GPU pipeline

## 9.1 Buffers

Inputs:

- viewport transform;
- tile descriptors;
- iteration limit;
- reference orbit;
- planner strategy parameters.

Outputs:

- escape iteration;
- smooth escape value;
- pixel status;
- diagnostic flags.

## 9.2 Stages

1. optional tile sampling/classification;
2. direct iteration or perturbation;
3. diagnostic reduction;
4. colorization;
5. display.

Keep scientific output separate from color.

## 9.3 Dispatch

Start with one GPU thread per pixel.

Benchmark threadgroup candidates:

- `8 x 8`;
- `16 x 8`;
- `16 x 16`;
- `32 x 8`.

Query actual adapter limits. Do not assume a universal optimum.

## 9.4 Cancellation

- every viewport change increments a render generation;
- every queued job carries generation ID;
- stale results are discarded;
- UI never blocks on a complete render;
- central visible tiles and coarse previews are prioritized.

---

# 10. Precision estimation

A starting estimate for coordinate precision:

\[
p_{decimal}
\approx
-\log_{10}(\text{pixel scale})+g
\]

where `g` is a configurable guard margin.

Convert to bits:

\[
p_{bits}
=
\left\lceil
p_{decimal}\log_2(10)
\right\rceil
+g_b
\]

Initial guard values are provisional and must be stress-tested.

If validation fails, increase precision and recompute.

---

# 11. Caching

Cache keys include:

- formula version;
- viewport coordinates;
- resolution;
- iteration policy;
- numeric strategy;
- reference identity;
- quality target.

Layers:

1. reference orbit cache;
2. tile scientific result cache;
3. previous-frame reuse;
4. colorized texture cache.

For interactive zoom:

- reproject previous frame immediately;
- mark it as temporary;
- refine asynchronously;
- never treat reprojection as a verified result.

---

# 12. UI

The UI is a research instrument.

## 12.1 Navigation

- pan;
- scroll or pinch zoom;
- click to center;
- reset full set;
- back/forward history;
- save location;
- load saved location.

## 12.2 Controls

- max iterations;
- quality target;
- planner mode;
- palette;
- tile size;
- diagnostics toggle;
- pause refinement.

## 12.3 Diagnostic overlays

- strategy by tile;
- tile boundaries;
- subdivision depth;
- iteration heatmap;
- unresolved pixels;
- fallback pixels;
- error/confidence state;
- cache hits;
- render time by tile;
- reference orbit region.

## 12.4 Telemetry panel

Display:

- end-to-end frame time;
- planning time;
- GPU time;
- CPU arbitrary-precision time;
- tiles by strategy;
- reference orbit count;
- high-precision work avoided;
- unresolved count;
- fallback count;
- cache hit rate;
- estimated working memory.

## 12.5 Research inspector

Selecting a tile shows:

```text
Tile: level=2 x=18 y=7
Strategy: GPU perturbation
Reason: stable reference and predicted lower cost
Iterations: 2400
Reference: ref-003
Fallbacks: 0
Confidence: VerifiedSamples
Runtime: 0.42 ms
```

Ç must be inspectable.

---

# 13. CLI

Examples:

```bash
cargo run -p chi-cli -- render \
  --center-re "-0.743643887037151" \
  --center-im "0.131825904205330" \
  --width "0.00000000000001" \
  --size 1920x1080 \
  --iterations 5000 \
  --quality final \
  --output out.png
```

```bash
cargo run -p chi-cli -- benchmark \
  --suite fixtures/benchmark-suites/core.json \
  --output results/run-001.json
```

```bash
cargo run -p chi-cli -- inspect-plan \
  --request fixtures/viewports/seahorse.json
```

---

# 14. Milestone roadmap

## Milestone 0: repository and setup

Deliver:

- Rust workspace;
- initial crates;
- CI;
- setup script;
- CLI help;
- app window;
- research log.

Acceptance:

```bash
cargo fmt --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo run -p chi-app
cargo run -p chi-cli -- --help
```

all succeed.

Do not implement Mandelbrot yet.

## Milestone 1: correct CPU renderer

Deliver:

- `Complex64`;
- viewport mapping;
- direct escape-time renderer;
- smooth escape values;
- PNG export;
- deterministic fixtures.

Tests:

- complex square;
- one iteration;
- known escaping points;
- known interior points;
- viewport corners;
- aspect ratio;
- conjugate symmetry:

\[
M(c)=M(\overline c)
\]

Acceptance:

- deterministic scientific buffers;
- correct image output;
- megapixels/second benchmark.

## Milestone 2: direct GPU renderer

Deliver:

- wgpu Metal initialization;
- one thread per pixel;
- GPU `f32` escape iteration;
- egui display;
- pan and zoom;
- cancellation.

Validation:

- sampled GPU vs CPU `f64` comparison;
- mismatch telemetry;
- diagnostic mismatch overlay.

Acceptance:

- interactive 1080p navigation on M4 Pro;
- no stale frame overwrites a newer viewport;
- defined tolerance met on shallow/moderate fixture suite.

## Milestone 3: tile system and deterministic planner

Deliver:

- configurable tile grid;
- tile samples;
- easy/difficult classification;
- cache, GPU direct, subdivision, and validation fallback;
- planner overlay.

Acceptance:

- serializable deterministic plans;
- planner overhead measured;
- decisions include reasons.

## Milestone 4: arbitrary-precision oracle

Deliver:

- decimal-string coordinate persistence;
- `rug` iteration;
- precision estimator;
- sparse validation;
- high-precision fallback.

Acceptance:

- deep coordinates survive save/load;
- precision can be increased deterministically;
- selected values converge as precision rises;
- high-precision cost is measured.

## Milestone 5: reference orbit

Deliver:

- center reference point;
- high-precision orbit;
- cache;
- GPU upload representation;
- telemetry.

Acceptance:

- reproducible reference;
- correct cache invalidation;
- separate reference computation timing.

## Milestone 6: GPU perturbation

Implement:

\[
\delta z_{n+1}
=
2Z_n\delta z_n
+
(\delta z_n)^2
+
\delta c
\]

Deliver:

- perturbation shader;
- escape output;
- instability flags;
- unresolved status.

Acceptance:

- one curated deep zoom renders correctly;
- selected pixels match arbitrary precision under policy;
- faster than arbitrary-precision per-pixel baseline;
- no detected failure is silently accepted.

## Milestone 7: replanning and fallback

Deliver:

- recursive subdivision;
- local reference orbit;
- precision increase;
- arbitrary-precision fallback;
- bounded retries.

Acceptance:

Every pixel ends as:

- accepted;
- explicitly unresolved;
- explicit failure.

No infinite loops.

## Milestone 8: benchmark framework

Baselines:

A. CPU `f64` direct.

B. GPU `f32` direct.

C. CPU arbitrary precision direct.

D. Fixed one-reference perturbation.

E. Ç adaptive rules planner.

Metrics:

- end-to-end time;
- planning time;
- reference time;
- GPU time;
- CPU high-precision time;
- peak memory estimate;
- high-precision pixel evaluations;
- tiles by strategy;
- fallbacks;
- unresolved fraction;
- mismatch rate;
- smooth-value error.

Acceptance:

- one command runs suite;
- JSON and CSV export;
- generated Markdown report;
- warmups and repeated runs.

## Milestone 9: experiment V1

Compare fixed perturbation and adaptive planning across:

- shallow views;
- uniform interior;
- fast exterior;
- ordinary boundary;
- moderate deep zoom;
- extreme deep zoom;
- high-iteration regions;
- navigation sequences.

Predeclared success gates:

Minimum interesting:

- at least `1.5x` median speedup on one difficult workload class;
- at least `50%` fewer arbitrary-precision pixel evaluations;
- equivalent sampled correctness;
- no more than `15%` regression on easy workloads.

Strong:

- at least `2x` median speedup across the deep-zoom suite;
- at least `75%` fewer expensive high-precision pixel evaluations;
- lower memory or better interactivity;
- gains persist on held-out viewport families.

Output:

`reports/experiment-v1.md`

Conclusion must be one of:

- supported;
- partially supported;
- unsupported.

## Milestone 10: cost model

Use benchmark history to predict runtime, error, fallback rate, and memory.

Choose lowest predicted feasible cost.

Acceptance:

- train/test split by viewport family;
- no near-duplicate frame leakage;
- compare with deterministic planner;
- report calibration.

## Milestone 11: learned planner

Only if Milestone 10 has predictive signal.

Start with tree models.

Requirements:

- feature importance;
- held-out evaluation;
- deterministic fallback;
- simple runtime export.

## Milestone 12: research release

Deliver:

- tagged release;
- reproducible benchmarks;
- technical report;
- video demo;
- public limitations;
- next-step decision about native Metal or generalized fractals.

---

# 15. Benchmark plan

## 15.1 Workload classes

### A. Full set

Purpose:

- shallow baseline;
- GPU throughput;
- planner overhead.

### B. Fast exterior

Purpose:

- rapid escape;
- detect wasted iteration work.

### C. Interior

Purpose:

- high iteration pressure;
- tile classification opportunity.

### D. Ordinary boundary

Purpose:

- mixed easy and difficult pixels;
- subdivision value.

### E. Moderate deep zoom

Purpose:

- transition away from direct floating point;
- reference-orbit value.

### F. Extreme deep zoom

Purpose:

- arbitrary precision;
- perturbation stability;
- fallback behavior.

### G. Navigation sequence

Purpose:

- previous-frame reuse;
- cache;
- interactive latency;
- progressive refinement.

Each class contains multiple locations.

Do not tune thresholds on test locations.

## 15.2 Dataset split

Use:

- tuning set;
- validation set;
- held-out test set.

Split by location family, not individual frame.

## 15.3 Fairness

- same resolution;
- same max-iteration policy;
- same scientific output target;
- same machine;
- GPU warmup;
- randomized strategy order;
- repeated runs;
- medians and dispersion;
- planner time included;
- reference cost reported separately and included end-to-end.

## 15.4 Metrics JSON

```json
{
  "case_id": "deep-001",
  "strategy": "chi-rules-v1",
  "commit": "...",
  "hardware": {
    "device": "Apple M4 Pro",
    "memory_gb": 24
  },
  "timing_ms": {
    "end_to_end": 0,
    "planning": 0,
    "reference": 0,
    "gpu": 0,
    "cpu_big": 0,
    "readback": 0,
    "colorize": 0
  },
  "work": {
    "pixels": 0,
    "tiles": 0,
    "iterations": 0,
    "big_precision_pixel_evals": 0,
    "reference_orbits": 0,
    "fallback_pixels": 0,
    "cache_hits": 0
  },
  "quality": {
    "sample_count": 0,
    "classification_mismatch_rate": 0,
    "max_smooth_error": 0,
    "unresolved_fraction": 0
  }
}
```

## 15.5 Required charts

1. end-to-end time by strategy;
2. speedup vs baseline;
3. expensive precision work by strategy;
4. error by strategy;
5. planner overhead;
6. speedup vs zoom depth;
7. speedup vs boundary complexity;
8. fallback fraction;
9. working-memory estimate;
10. navigation latency.

## 15.6 Ablations

Run Ç with components disabled:

- no subdivision;
- no cache;
- no adaptive precision;
- no reference reuse;
- no local reference;
- no cost model.

This identifies the source of any gain.

## 15.7 Interpretation

Do not report only average speedup.

Report:

- where Ç wins;
- where it loses;
- break-even points;
- pathological regions;
- threshold sensitivity;
- quality failures;
- planner overhead.

---

# 16. Configuration

Use checked-in TOML:

```toml
[tile]
size = 64
min_size = 8
max_refinement_depth = 4

[iterations]
preview = 512
interactive = 2048
final = 10000

[precision]
guard_decimal_digits = 16
guard_bits = 32

[planner]
version = "rules-v1"
sample_grid = 5
uniform_variance_threshold = 0.02
unresolved_refine_threshold = 0.001

[gpu]
preferred_threadgroup_x = 16
preferred_threadgroup_y = 16
```

All values are provisional and benchmark-driven.

---

# 17. macOS setup

Initial setup script should check and install prerequisites where appropriate.

Expected commands:

```bash
xcode-select --install
brew install rustup cmake pkg-config gmp mpfr libmpc
rustup default stable
rustup component add rustfmt clippy
```

The script must be idempotent and explain missing prerequisites.

---

# 18. Research log

Create `docs/RESEARCH_LOG.md` and append entries. Do not rewrite old entries.

Template:

```text
Date:
Commit:
Question:
Hypothesis:
Change:
Benchmark:
Result:
Interpretation:
Decision:
Next:
```

Initial entry:

```text
Date: 2026-07-11

Question:
Can the Ç principle be made falsifiable in a visual deterministic system?

Hypothesis:
An observation-conditioned adaptive renderer can reduce unnecessary Mandelbrot computation by selecting representation, precision, and refinement per region.

Current formulation:
Never compute more Mandelbrot than the observation requires.

Initial experiment:
Compare fixed rendering strategies with a deterministic tile-adaptive planner at equal sampled correctness.

Decision:
Start with correctness, GPU direct rendering, arbitrary-precision reference generation, perturbation, and only then adaptive planning.
```

---

# 19. Non-goals for V1

Do not build:

- arbitrary fractal formulas;
- Julia sets;
- distributed rendering;
- cloud execution;
- QPU integration;
- a neural planner;
- native Metal backend;
- video export;
- AI-generated palettes;
- exact universal membership proof;
- full mathematical interior certification;
- a plugin system;
- a commercial product.

---

# 20. Definition of done for first research release

The release is complete when:

1. app runs locally on M4 Pro;
2. shallow zooms render interactively on GPU;
3. CPU `f64` baseline exists;
4. CPU arbitrary-precision oracle exists;
5. deep coordinates persist without `f64` loss;
6. high-precision reference orbit exists;
7. GPU perturbation renders a curated deep case;
8. unstable pixels are marked and refined or safely fall back;
9. deterministic planner selects at least three strategies;
10. diagnostic overlays expose every tile decision;
11. benchmark suite compares fixed and adaptive strategies;
12. results export to JSON and CSV;
13. experiment report states whether H1-H4 are supported.

---

# 21. Stop conditions

Pause and reassess if:

- arbitrary-precision integration dominates effort without enabling perturbation;
- wgpu blocks the required numeric representation;
- planner overhead is consistently larger than savings;
- gains disappear against a modern fixed perturbation implementation;
- scope drifts into UI polish before the experiment;
- results cannot be validated reproducibly.

---

# 22. Immediate next action

Do not start by implementing the fractal.

Start with Milestone 0 using `CODEX_MASTER_PROMPT.md`.

After Milestone 0 is clean, implement Milestone 1 only.
---

# 18. Learned fractal-compression extension

The documentary-inspired inverse-compression direction is now a first-class research track.

Read `FRACTAL_COMPRESSION_TRACK.md` before implementing any ML or compression work.

The key design is:

\[
\boxed{\text{Ç}=G+T+R}
\]

- `G` is the exact Mandelbrot generator and reference-orbit machinery;
- `T` is a learned transform graph or implicit representation;
- `R` is sparse residual correction, uncertainty, and exact fallback.

The model must train on scientific fields, not arbitrary RGB palettes. The exact renderer remains the source of truth. Generated detail is labeled predicted until verified.


# χ-Mandel v0.2 Research Plan

## Release theme

**Route cheaply. Reuse spatially. Measure end to end.**

## Research question

Can χ preserve its advantages on expensive observations while avoiding detailed planning on cheap observations and reusing work across nearby navigation frames?

## Main hypothesis

A two-level runtime:

```text
cheap frame router

        ↓

direct monolithic GPU
or
adaptive tile planner
```

combined with a coordinate-anchored spatial cache will improve interactive navigation latency without reducing the declared correctness policy.

## Why now

V0.1 found:

- adaptivity helps on selected expensive or heterogeneous views;
- adaptivity loses on cheap views;
- the cache only helps on exact repeated observations;
- isolated-frame benchmarks do not represent exploration;
- colorization and display overhead can be large.

V0.2 attacks only these measured weaknesses.

## Non-goals

Do not implement:

- SIREN;
- PIFS;
- learned compression;
- neural planner;
- native Metal rewrite;
- generalized fractals;
- 3D simulation;
- quantum simulation;
- cloud execution.

## WP1: Telemetry cleanup

### Goal

Explain where every millisecond goes.

### Add

- request-to-texture-ready end-to-end time;
- time to first displayed image;
- time to validated image;
- GPU encode, wait, and readback where measurable;
- colorization allocation, palette, and upload timing;
- leaf tile count;
- subdivision marker count;
- GPU batch/dispatch count;
- pixels by strategy;
- validation sample count;
- fallback and repair pixel count;
- frame resolution;
- JSONL export for navigation sessions.

### Acceptance

A single frame report answers:

> Where did every millisecond go?

Consistency checks must verify that leaf pixels cover the frame.

## WP2: Cheap frame router

### Goal

Skip detailed tile planning when one direct GPU dispatch is cheaper.

### Add

```rust
pub enum FrameRoute {
    DirectGpu,
    Adaptive,
    Perturbation,
}
```

and:

```rust
pub trait FrameRouter {
    fn route(
        &self,
        observation: &FrameObservation,
        hardware: &HardwareProfile,
    ) -> RouteDecision;
}
```

### Router V0

Deterministic only.

Cheap inputs:

- viewport width;
- pixel scale;
- resolution;
- max iterations;
- previous direct-frame time;
- previous adaptive-frame time;
- float precision regime;
- exact frame cache availability.

Initial policy:

```text
below f64 threshold
    → perturbation/deep path

shallow + recent direct cost below threshold
    → direct GPU

otherwise
    → adaptive
```

Use hysteresis to avoid route flapping.

Example:

```text
enter adaptive above 8 ms predicted direct cost
return to direct below 5 ms
```

Thresholds must be benchmark-derived.

### UI

Show:

```text
Route: DirectGpu
Reason: shallow viewport; recent direct cost 2.3 ms
```

### Gate

Easy-frame regression versus direct GPU:

- required ≤ 15%;
- target ≤ 5%.

Retain at least 90% of v0.1 adaptive benefit where it previously won.

## WP3: GPU colorization

### Goal

Remove CPU colorization as a major frame cost.

Preferred path:

```text
scientific GPU output
    ↓
GPU colorization shader
    ↓
display texture
```

Fallback:

- parallel CPU colorization;
- persistent RGBA allocation;
- no repeated full-buffer allocation.

Keep scientific data separate from presentation.

### Gate

At screenshot-scale resolution:

- colorization at least 5× faster;
- no scientific result changes;
- no new full-frame readback solely for color.

This is an engineering optimization, not evidence for χ.

## WP4: Coordinate-anchored spatial cache

### Goal

Reuse world-space regions during pan and zoom.

### Current problem

The cache key identifies an exact frame:

```text
center
width
resolution
tile id
iterations
```

A small pan produces new keys.

### New concept

Cache chunks by:

```text
complex-plane bounds
level of detail / sample spacing
iteration budget
formula version
numeric method
validation status
scientific channels
```

Possible key:

```rust
pub struct SpatialTileKey {
    pub level: i32,
    pub world_x: i64,
    pub world_y: i64,
    pub max_iterations: u32,
    pub formula_version: u32,
}
```

The real coordinate design must remain safe at supported zoom depths. Do not force deep coordinates into an unsafe `f64` grid.

### Reuse modes

1. exact same samples: reuse as final;
2. shifted viewport at same scale: copy overlap;
3. coarser cache: preview only, then refine;
4. finer cache: downsample only when valid.

### Confidence

Every cached tile carries:

```text
Preview
Heuristic
CrossChecked
VerifiedSamples
ExactComputed
```

A lower-confidence tile cannot silently satisfy a stronger request.

### Gate

For a 20-frame pan with at least 70% overlap:

- target ≥ 50% median pixel reuse after frame 1;
- target ≥ 2× lower time to first useful image;
- no material increase in sampled mismatch.

## WP5: Navigation benchmark class G

### Sequences

G1 shallow pan:

```text
full set
→ 20 small horizontal pans
```

G2 boundary zoom:

```text
Seahorse region
→ 15 zoom steps
```

G3 mixed:

```text
zoom
→ pan
→ zoom
→ pan back
→ zoom out
```

G4 deep pan:

```text
known deep location
→ small pans at fixed depth
```

G5 return path:

```text
A → B → C → B → A
```

### Metrics

Per frame:

- route;
- first-image latency;
- validated-image latency;
- end-to-end time;
- reused pixel fraction;
- cache hit fraction;
- planning time;
- GPU time;
- colorization/display time;
- fallback work;
- sampled correctness.

Per sequence:

- median;
- p95;
- worst frame;
- total compute;
- total exact evaluations;
- route switches.

## WP6: Formal ablations

Variants:

```text
A0 direct GPU

A1 adaptive full

A2 no classification

A3 no subdivision

A4 no cache

A5 no validation, experiment only

A6 frame router + adaptive

A7 A6 + spatial cache

A8 A7 + GPU colorization
```

Classify each component as:

```text
helps
neutral
hurts
depends on workload
```

## WP7: Held-out families

Create at least:

```text
development: 10 families
validation:   5 families
held-out:    10 families
```

Keep related zooms and pans in one split.

Include:

- fast exterior;
- stable interior;
- cardioid edge;
- bulb edge;
- ordinary boundary;
- filaments;
- mini-Mandelbrot neighborhood;
- moderate deep;
- extreme deep;
- difficult reference behavior.

No threshold changes after viewing held-out results.

## WP8: External baseline reconnaissance

Document how mature deep-zoom renderers handle:

- reference selection;
- perturbation;
- series approximation;
- glitches;
- caching;
- GPU execution.

Then choose one reproducible comparison.

Do not claim state of the art before this is complete.

## Implementation order

```text
1. telemetry cleanup

2. frame router

3. navigation benchmark skeleton

4. GPU colorization

5. spatial cache

6. class G benchmark runs

7. ablations

8. held-out evaluation

9. external baseline report

10. experiment-v2 report
```

Instrumentation comes before optimization so every effect is measurable.

## Predeclared gates

### G1 Easy-frame protection

\[
T_{\chi-route}\leq1.15T_{	ext{direct}}
\]

Target:

\[
T_{\chi-route}\leq1.05T_{	ext{direct}}
\]

### G2 Difficult-frame retention

Retain at least 90% of the v0.1 adaptive benefit on classes where v0.1 won.

### G3 Navigation reuse

On overlapping sequences:

- median reuse ≥ 50% after frame 1;
- time to first useful image improves by ≥ 2×.

### G4 Correctness

No material increase in:

- sampled status mismatch;
- sampled iteration mismatch;
- unresolved fraction;
- numerical failure fraction.

### G5 Observability

Every route, reuse, validation, and fallback remains inspectable.

### G6 Held-out result

At least one meaningful improvement persists on held-out families.

## Failure criteria

V0.2 is unsupported if:

- the router cannot protect easy frames;
- cache overhead exceeds saved work;
- reuse causes unacceptable correctness failures;
- gains disappear on held-out families;
- only colorization improves while adaptive computation remains unhelpful.

The final case is still useful engineering, but not evidence for χ.

## Deliverables

- project-purpose document;
- codebase guide;
- V1 audit;
- this plan;
- updated telemetry schema;
- deterministic frame router;
- GPU colorization or documented optimized fallback;
- spatial cache;
- class G suite;
- ablation report;
- held-out suite;
- `reports/experiment-v2.md`;
- updated append-only research log;
- short demo showing route decisions and cache reuse.

## Decision after v0.2

Proceed to approximation + uncertainty + selective exact correction only if:

- routing works;
- navigation reuse works;
- correctness remains controlled;
- the architecture exposes a clear place for a predictor.

Move to a dynamic 2D/3D field if the important remaining question is transfer to time-dependent simulation.

Pause Mandelbrot if improvements are renderer-specific and no transferable mechanism remains.

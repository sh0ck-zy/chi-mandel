# χ-Mandel Codebase Guide

## The complete flow

When you pan or zoom:

```text
mouse input
    ↓
chi-app changes center and width
    ↓
RenderJob
    ↓
RenderWorker keeps the newest job
    ↓
viewport is resolved
    ↓

DirectGpu mode:
    one full-frame GPU render

AdaptiveV1 mode:
    chi-planner builds FramePlan
    chi-render executes strategies
    validators inspect uncertain work
    bounded fallbacks repair it

    ↓
ScientificField
    ↓
CPU colorization
    ↓
RGBA texture
    ↓
egui image + overlays + telemetry
```

## Workspace map

### `chi-core`

Shared domain language.

Defines:

- viewports;
- render requests;
- scientific fields;
- pixel status and results;
- tiles and tile features;
- compute strategies;
- plans, reasons, error, and confidence.

Read this first whenever a type name is unfamiliar.

### `chi-numerics`

Numeric representations and precision policy.

Owns:

- ordinary complex arithmetic;
- arbitrary-precision complex values;
- decimal coordinate parsing;
- precision estimation.

Important: deep coordinates are persisted as decimal strings, not only as `f64`.

### `chi-cpu`

Correct reference implementations and oracle.

Contains:

- direct `f64` iteration;
- arbitrary-precision iteration;
- pixel mapping;
- sampled comparisons.

The CPU path is both a renderer and a validator/fallback for optimized paths.

### `chi-gpu`

Large parallel work through wgpu on Metal.

Main modes:

1. Direct iteration

```text
pixel coordinate
    → z = z² + c
    → escape result
```

2. Perturbation

```text
high-precision reference orbit
    +
small GPU delta per pixel
    → deep-zoom result
```

### `chi-reference`

Computes and caches a high-precision reference orbit:

\[
Z_0=0
\]

\[
Z_{n+1}=Z_n^2+C
\]

One expensive orbit can support many nearby pixels through cheap perturbations.

### `chi-planner`

The main χ decision layer.

Current process:

1. split the frame into 64×64 base tiles;
2. sample each tile on a 5×5 grid;
3. extract features;
4. select a strategy;
5. recursively subdivide difficult boundaries down to 8×8;
6. emit a deterministic `FramePlan`.

Current strategies:

- cache reuse;
- uniform classification;
- GPU f32;
- GPU perturbation;
- CPU f64;
- CPU arbitrary precision;
- subdivision.

Simplified decision tree:

```text
cached?
    → reuse

too deep for f64 coordinates?
    → perturbation

all samples interior?
    → classify interior

uniform exterior?
    → GPU direct

complex boundary and can subdivide?
    → subdivide

shallow enough?
    → GPU direct

otherwise
    → perturbation
```

Why planning costs time:

Every meaningful tile is sampled with CPU Mandelbrot iterations before its strategy is selected.

### `chi-render`

Executes the plan and enforces the safety policy.

It owns:

- GPU batching;
- classification validation;
- perturbation validation;
- bounded retries;
- CPU and big-float fallbacks;
- tile result cache;
- colorization.

Example:

```text
planner:
"tile appears uniformly interior"

executor:
fill it cheaply

validator:
sample different points

if disagreement:
recompute with CPU f64
```

Perturbation path:

```text
compute/reuse reference orbit
    ↓
GPU delta render
    ↓
detect unresolved or suspicious tiles
    ↓
validate against f64 or big oracle
    ↓
local reference, higher precision,
pixel repair, or exact fallback
```

### `chi-bench`

Runs repeatable strategy comparisons and exports JSON, CSV, and Markdown.

Current families:

- CPU f64;
- GPU direct;
- CPU arbitrary precision;
- fixed perturbation;
- adaptive planner.

### `chi-cli`

Scriptable interface for:

- rendering;
- benchmarking;
- inspecting plans.

### `chi-app`

Interactive research UI.

Owns:

- pan and zoom;
- planner selection;
- iteration control;
- image texture;
- strategy overlay;
- mismatch overlay;
- telemetry;
- tile inspection.

The UI is an instrument around the engine, not the scientific engine itself.

## What the screenshot means

The telemetry shown in the app is approximately:

```text
planning
gpu
cpu
colorize
validate
```

Interpretation:

- `planning`: tile sampling and decisions;
- `gpu`: GPU encoding/execution/readback as currently measured;
- `cpu`: CPU fallback work;
- `colorize`: full scientific-field to RGBA conversion on CPU;
- `validate`: sampled validation.

The current colorization is a full CPU pass and allocation per frame, so it can become a large cost at high resolution.

The strategy counts include subdivision markers. A `subdivide` entry explains why a parent was refined; its children do the actual pixel work.

## Current cache limitation

The current cache key includes:

- exact viewport center;
- exact width;
- output resolution;
- tile id;
- iteration budget.

Therefore:

```text
same exact frame
    → cache hit

small pan or zoom
    → mostly new keys
    → cache miss
```

V0.2 should introduce world-space or coordinate-anchored reuse.

## Correctness model

The system does not prove exact membership.

Statuses are:

```text
Escaped
InteriorCandidate
Unresolved
NumericalFailure
```

`InteriorCandidate` means "did not escape within the current iteration budget", not "proved to belong to the set".

The runtime uses:

- sample validation;
- iteration tolerance;
- explicit unresolved states;
- bounded repair and fallback.

## Read these files first

1. `crates/chi-planner/src/planner.rs`
2. `crates/chi-render/src/executor.rs`
3. `crates/chi-app/src/worker.rs`
4. `crates/chi-reference/src/orbit.rs`
5. the WGSL shader files

## Practical learning exercises

### Exercise 1

Run direct GPU mode and observe timing without adaptive decisions.

### Exercise 2

Run adaptive mode on the full set. Inspect:

- one exterior tile;
- one interior tile;
- one boundary tile.

Read each planner reason.

### Exercise 3

Open `planner.rs` and find the exact branch that produced each reason.

### Exercise 4

Zoom until perturbation is selected. Observe:

- reference orbit count;
- orbit cache;
- fallback count;
- unresolved count.

### Exercise 5

Render the exact same frame twice. Observe cache hits.

### Exercise 6

Pan slightly. Observe how reuse collapses.

This demonstrates why spatial caching is a v0.2 objective.

## Rule for future features

Every new subsystem must answer:

1. Which stage does it change?
2. Which metric should improve?
3. Which failure mode does it introduce?
4. How will it be validated?

No new major subsystem should be added until its place is clear in:

```text
observation
    ↓
representation choice
    ↓
execution
    ↓
validation
    ↓
result
```

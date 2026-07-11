# Codex Master Prompt

You are implementing **Ç-Mandel**, a research-grade adaptive Mandelbrot renderer for a MacBook Pro with Apple M4 Pro and 24 GB unified memory.

Read `PROJECT_PLAN.md` completely before changing code.

## Mission

Build a renderer that tests this hypothesis:

> Given a viewport, resolution, quality target, and compute budget, an adaptive planner can avoid unnecessary Mandelbrot computation by selecting numeric representation, compute strategy, and refinement locally while preserving an explicit correctness policy.

The project motto is:

> Never compute more Mandelbrot than the observation requires.

## Scientific boundaries

Do not claim that the project:

- proves the universe is computational;
- proves a quantum theory;
- solves exact Mandelbrot membership;
- is state of the art before fair external benchmarks exist.

The first goal is a falsifiable computational experiment.

## Required technology

- Rust workspace.
- `wgpu` compute using the Metal backend on macOS.
- `rug` on CPU for arbitrary-precision values and reference orbits.
- `egui`/`eframe` for the desktop interface.
- `serde` for persisted requests, plans, fixtures, and telemetry.
- `tracing` for structured instrumentation.
- Criterion plus a custom end-to-end benchmark runner.

Use the latest mutually compatible stable crate versions available at implementation time and commit `Cargo.lock`.

## Learned fractal-compression track

The project now includes `FRACTAL_COMPRESSION_TRACK.md`.

Rules:

- the exact renderer is always the teacher and verifier;
- train on scientific Mandelbrot fields, not colorized RGB;
- generated fine detail is prediction until exact validation;
- implement classical PIFS before claiming a learned improvement;
- implement an INR baseline before the proposed hybrid;
- keep Python/PyTorch research code under `research/chi-codec`;
- use the Apple MPS backend when supported;
- do not begin training before Core Milestone 4 and a validated dataset exporter;
- do not replace the exact equation with an opaque network;
- the proposed hybrid representation is `G + T + R`.

## Required implementation order

Implement only the current milestone from `PROJECT_PLAN.md`.

Do not jump ahead to:

- learned planners;
- qutrits;
- cloud execution;
- native Metal;
- generalized fractal formulas;
- UI polish not required by the current milestone.

At the end of every milestone:

1. run `cargo fmt --check`;
2. run `cargo clippy --workspace --all-targets -- -D warnings`;
3. run `cargo test --workspace`;
4. run the milestone benchmark;
5. update `docs/RESEARCH_LOG.md`;
6. summarize files changed, tests, benchmark results, limitations, and next milestone.

## Engineering requirements

- Scientific result buffers must be separate from colorization.
- Deep viewport coordinates must be persisted as decimal strings, never as `f64`.
- Every approximation must expose status and diagnostics.
- Unresolved, unstable, or numerically failed pixels must never silently appear as valid.
- Planner decisions must include a human-readable reason.
- Planner thresholds must be configurable.
- Every optimization needs a benchmark.
- No `unwrap()` in library code unless a documented invariant makes it safe.
- Use typed errors.
- Avoid unsafe Rust unless a benchmark and an architecture decision record justify it.
- Add unit tests for mathematical primitives and property tests where useful.
- Keep the planner independent from the GPU implementation.

## First task: Milestone 0 only

1. Create the Rust workspace.
2. Add initial crates:
   - `chi-core`;
   - `chi-cpu`;
   - `chi-cli`;
   - `chi-app`.
3. Add formatting, linting, test, and CI configuration.
4. Create an idempotent `scripts/setup_macos.sh`.
5. Make `chi-cli --help` work.
6. Make `chi-app` open a window containing:
   - title `Ç-Mandel`;
   - subtitle `Never compute more Mandelbrot than the observation requires.`;
   - current milestone;
   - placeholder viewport.
7. Create `docs/RESEARCH_LOG.md` using the template from the plan.
8. Run all checks.
9. Do not implement Mandelbrot mathematics during Milestone 0.

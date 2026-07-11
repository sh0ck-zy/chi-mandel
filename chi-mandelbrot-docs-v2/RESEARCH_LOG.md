# Ç-Mandel Research Log

Append entries. Do not rewrite history.

## Entry 000

Date: 2026-07-11

Question:

Can the Ç principle be made falsifiable in a visual deterministic system?

Hypothesis:

An observation-conditioned adaptive renderer can reduce unnecessary Mandelbrot computation by selecting representation, precision, and refinement per region.

Current formulation:

> Never compute more Mandelbrot than the observation requires.

Initial experiment:

Compare fixed rendering strategies with a deterministic tile-adaptive planner at equal sampled correctness.

Decision:

Start with correctness, GPU direct rendering, arbitrary-precision reference generation, perturbation, and only then adaptive planning.
---

## Entry 001

**Date:** 2026-07-11

**Question:** Can the inverse fractal-compression idea be combined with Ç and modern learning?

**New hypothesis:**

\[
\text{Ç}=G+T+R
\]

- `G` is the known exact Mandelbrot generator;
- `T` is a learned multiscale transform program;
- `R` is residual correction and uncertainty.

**Critical correction:** Infinite decode resolution is not infinite recovered truth. Fine detail generated beyond observed samples is a prediction. Mandelbrot gives us an exact oracle with which to measure this prediction.

**Decision:**

- keep the exact renderer as teacher and verifier;
- add a classical PIFS baseline;
- add a per-tile SIREN baseline;
- only then test a learned hybrid transform graph;
- train on scientific fields, never palette RGB;
- label all generated regions as predicted until verified.

**Next:** Complete the exact teacher pipeline before implementing the compression dataset exporter.


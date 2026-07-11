# Ç-Mandel

**Never compute more Mandelbrot than the observation requires.**

Ç-Mandel is a research engineering project for a MacBook Pro with Apple M4 Pro and 24 GB unified memory.

The project tests whether an observation-conditioned adaptive renderer can reduce unnecessary work by selecting precision, representation, reference orbits, compute backend, and refinement locally while preserving an explicit correctness policy.

## Start here

1. Read `PROJECT_PLAN.md`.
2. Give `CODEX_MASTER_PROMPT.md` to Codex.
3. Implement one milestone at a time.
4. Run tests and benchmarks after every milestone.
5. Keep the research log append-only.

## Scientific boundary

The first version does not claim that Ç is quantum, explains the universe, or solves exact Mandelbrot membership.

It tests a narrower claim:

> A renderer conditioned on the requested observation can avoid materializing unnecessary computation while preserving a defined quality and validation policy.
## Learned fractal-compression track

The V2 plan adds an inverse-compression experiment inspired by the Collage Theorem and modern implicit neural representations.

The project now asks both:

1. Can Ç avoid unnecessary Mandelbrot computation?
2. Can Ç learn a compact generative program for multiscale Mandelbrot structure and use exact computation only for verification and residual correction?

Read `FRACTAL_COMPRESSION_TRACK.md`.

The proposed representation is:

```text
G = exact Mandelbrot generator
T = learned transforms / implicit structure
R = residual corrections + uncertainty
```

The exact renderer remains the source of truth. Predicted detail is never treated as exact until verified.


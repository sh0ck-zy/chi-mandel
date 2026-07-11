# Ç-Mandel Research Log

Append-only. Do not rewrite old entries.

---

Date: 2026-07-11
Commit: (initial)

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

---

Date: 2026-07-11
Commit: (milestone 1)

Question:
Is the direct CPU escape-time renderer correct and deterministic?

Hypothesis:
A direct f64 renderer with explicit pixel status and a documented smooth
escape formula provides a trustworthy baseline for all later strategies.

Change:
Added chi-numerics (Complex64, coordinate parsing), chi-core domain types
(Viewport with decimal-string coordinates, RenderRequest, ScientificField
with explicit PixelStatus), chi-cpu direct f64 escape-time renderer with
smooth escape nu = n + 1 - log2(ln|z_n|), CLI render command with PNG
export separated from scientific buffers, golden-hash fixtures, and a
criterion benchmark.

Benchmark:
render_direct_f64 256x256 full set @ 500 iterations: ~9.5 ms,
~6.9 MP/s single-threaded (M4 Pro, release). CLI end-to-end 1024x768
full set @ 1000 iterations: 0.30 s (2.6 MP/s including PNG encode).

Result:
All tests pass: complex square, one iteration z1 = c, known
escaping/interior points, viewport corners, aspect ratio, conjugate
symmetry M(c) = M(conj c), determinism, golden hashes for full set and
seahorse valley. Visual output verified for both fixtures.

Interpretation:
Baseline A (CPU f64 direct) exists and is trustworthy. Throughput is
unremarkable by design: single-threaded, no SIMD, no adaptivity. That is
the point of a baseline.

Decision:
Proceed to Milestone 2 (direct GPU renderer via wgpu/Metal).

Next:
GPU f32 escape iteration, egui display, pan/zoom, cancellation, sampled
GPU-vs-CPU mismatch telemetry.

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

---

Date: 2026-07-11
Commit: (milestone 2)

Question:
Can direct f32 GPU escape iteration deliver interactive navigation with
measured (not assumed) agreement with the CPU f64 oracle?

Hypothesis:
One GPU thread per pixel with explicit status output meets interactive
latency at 1080p-class resolutions, with small classification mismatch
on shallow views and growing mismatch at depth (motivating perturbation).

Change:
Added chi-gpu (wgpu 30/Metal context, escape_time.wgsl compute pipeline,
readback), chi-render (colorization split from CLI), sparse validation
in chi-cpu (compare_sampled vs f64 oracle), and rewrote chi-app:
background render worker with job coalescing, render generations for
cancellation, pan/scroll/pinch zoom, mismatch overlay, telemetry panel.

Benchmark:
1150x890 @ 1000 iters full set: encode 0.75 ms, GPU+readback 38 ms,
colorize 19 ms, validate 0.7 ms (1950 samples). Fixture tolerances:
full-set-512 status mismatch 0.0001 (tol 0.02); seahorse-256 iter
mismatch 0.0798 (tol 0.15), status mismatch 0.0000 (tol 0.08).

Result:
All workspace tests pass. GPU tests skip cleanly when no adapter exists.
App verified visually: correct full-set render, live telemetry, M4 Pro
Metal adapter selected.

Interpretation:
Direct f32 GPU is a valid interactive path for shallow views. The
moderate-zoom iteration mismatch (8%) confirms f32's depth limit and
motivates reference orbits + perturbation (Milestones 5-6). Colorize
(19 ms CPU) is the next latency hotspot if interactivity degrades.

Decision:
Proceed to Milestone 3 (tile system and deterministic planner).

Next:
Tile grid, tile sampling/features, easy/difficult classification,
planner V1 rules with inspectable reasons, planner overlay in app.

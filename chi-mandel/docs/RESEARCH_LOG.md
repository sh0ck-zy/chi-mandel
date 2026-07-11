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

---

Date: 2026-07-11
Commit: (milestone 3)

Question:
Can a deterministic tile planner select locally appropriate strategies
with inspectable reasons and measured overhead?

Hypothesis:
Sparse per-tile sampling (5x5 f64 escapes) gives features (class
fractions, escape variance, boundary transition rate) sufficient to
route tiles to classify / GPU / subdivide / cache with low overhead.

Change:
chi-core tile types (TileId/Bounds/Features/Plan, ComputeStrategy,
PlannerReason with stable codes); chi-planner (base grid, subdivision,
feature extraction, FixedPlannerV0, RulesPlannerV1, plan_frame with
measured PlanTiming); chi-gpu render_tiles_f32 (single pass, dynamic
uniform offsets, computes only planned tiles); chi-render PlanExecutor
(classify fill + validation fallback via 8 oracle samples, CPU f64
tiles, batched GPU tiles, exact-observation tile cache); CLI
inspect-plan; app planner mode + strategy overlay + tile inspector.

Benchmark:
1024x768 @ 1000 iters full set, rules-v1: 920 planned tiles, sampling
28.1 ms, decide 0.14 ms. App frame: planning 24 ms, gpu 98 ms, cpu
2.8 ms; status mismatch 0.0000; 1 classify fallback caught by
validation. Second identical frame: full cache reuse (test-verified).

Result:
Plans are deterministic and serializable (byte-identical JSON across
runs), every decision carries a reason, subdivision is bounded, and the
executed adaptive frame matches the oracle on samples (<0.5% status
mismatch allowed, observed 0.0000-0.005).

Interpretation:
The planner works and is inspectable, but adaptive GPU execution (many
small dispatches, 98 ms) currently loses to one full-frame dispatch
(38 ms) on shallow views: per-dispatch overhead dominates. This is the
expected honest baseline for the Milestone 8/9 experiments; the win
must come from avoided interior iteration and (later) avoided
arbitrary-precision work, and batching can be improved.

Decision:
Proceed to Milestone 4 (arbitrary-precision oracle via rug).

Next:
Decimal-string persistence end-to-end, rug-based escape iteration,
precision estimator, convergence validation, high-precision cost
measurement.

---

Date: 2026-07-11
Commit: (milestone 4)

Question:
Does the arbitrary-precision oracle preserve deep coordinates, converge
deterministically, and what does it cost?

Hypothesis:
Decimal-string persistence + rug (MPFR) iteration with a pixel-scale
precision estimator and doubling-precision convergence check gives a
trustworthy deep-zoom ground truth.

Change:
chi-numerics: BigComplex (explicit precision), parse_decimal (no f64
round trip), precision estimator p_bits = ceil((-log10(scale)+16) *
log2(10)) + 32, clamped [64, 16384]. chi-cpu: escape_time_big with
buffer-reusing MPFR loop, oracle_escape (double precision until two
consecutive evaluations agree on status+iteration), big_pixel_center
(lossless deep pixel mapping). Planner: depth rule (width < 1e-12)
overrides feature rules — f64-sampled features are meaningless below
f64 resolution — and routes to CpuBigDirect with estimated bits;
feature sampling skipped there. Executor: real big path when the
persisted decimal-string viewport is provided; big_pixel_evals counted.

Benchmark:
Boundary point, 5000-iteration budget: f64 7.4 us/eval; big 64 bits
245 us, 128 bits 339 us, 256 bits 495 us, 512+ higher. Arbitrary
precision is ~35-70x f64 — quantifying exactly what the planner must
avoid.

Result:
40-digit coordinates survive parse/format byte-for-byte (f64 provably
loses them); adjacent pixels at width 1e-20 are distinct in big and
collapse in f64; oracle converges deterministically on a boundary
point (>=128 bits, >=2 evaluations, identical across runs); deep
32x32 tile executes entirely via CpuBigDirect and spot-checks equal
direct big evaluation.

Interpretation:
Ground truth for deep zooms exists and its cost is measured. A full
1024x768 frame at 5000 iters via big floats alone would take ~4 min —
reference orbits + GPU perturbation (Milestones 5-6) are the only
route to interactive deep zooms, exactly as the plan predicts.

Decision:
Proceed to Milestone 5 (reference orbits).

Next:
High-precision center orbit, orbit cache keyed on coordinate+precision+
iterations, f32/f64 GPU upload representation, orbit timing telemetry.

---

Date: 2026-07-11
Commit: (milestone 5)

Question:
Can reference orbits be computed reproducibly, cached with airtight
invalidation, and timed separately from rendering?

Change:
New chi-reference crate: compute_reference (high-precision Z_{n+1} =
Z_n^2 + C with per-step f64 downcasts for upload, early stop if the
reference escapes), ReferenceOrbit with f32 upload pairs, OrbitCache
keyed on (coords, precision, iterations, formula version) with
hit/miss counters, ReferenceTiming reported separately.

Result:
Orbit unit tests pass on analytically known orbits (0, -1 alternation,
c=1 escape at n=3), reproducibility is bit-exact, every key component
change invalidates, whitespace normalization avoids cache splits.

Decision:
Proceed to Milestone 6 (GPU perturbation shader).

---

Date: 2026-07-11
Commit: (milestone 6)

Question:
Does GPU perturbation against one center reference orbit reproduce the
arbitrary-precision oracle at deep zooms, and how much cheaper is it?

Hypothesis:
dz' = 2*Z*dz + dz^2 + dc in f32 against an f64-downcast reference orbit
is exact enough (with Pauldelbrot glitch detection marking the rest
unresolved) to replace per-pixel big floats below f64 range.

Change:
shaders/perturbation.wgsl (delta iteration, escape on |Z+dz|^2 > 4,
glitch when |z|^2 < 1e-6 |Z|^2 -> Unresolved, NaN -> NumericalFailure,
orbit-end handling); chi-gpu render_tiles_perturbation (orbit storage
buffer + batched tile dispatch); planner deep rule now GpuPerturbation;
executor: OrbitCache integration (reference_ms reported separately),
big-oracle sample validation per perturbation tile with full-precision
tile recompute on any disagreement, big fallback when GPU/source
missing; app worker passes 17-digit coordinate strings and skips the
f64 validator below 1e-12 (it is invalid there).

Benchmark (64x64 @ 3000 iters, width 1e-14):
escaping case: orbit 0.3 ms + GPU 136 ms (includes pipeline build) vs
projected full-frame oracle 329 ms. interior case: orbit 1.5 ms + GPU
5.7 ms vs projected oracle 2545 ms (~440x). All 64 sampled pixels match
the oracle exactly in both cases; zero unresolved, zero failures.

Result:
Milestone acceptance met: curated deep zooms render correctly, sampled
pixels match arbitrary precision under the policy (status equal,
iteration within 1), the path beats the per-pixel oracle, and glitches
can only surface as explicit Unresolved status.

Interpretation:
This is the first large observable Ç win: shared generative structure
(one high-precision orbit) plus local differences (f32 deltas) replaces
per-pixel high-precision work at ~2 orders of magnitude lower cost.

Decision:
Proceed to Milestone 7 (replanning and bounded fallback).

---

Date: 2026-07-11
Commit: (milestone 7)

Question:
Can every suspect perturbation tile terminate in an explicit state
through a bounded fallback chain?

Change:
Executor retry chain per suspect tile (validation failure or any
glitched pixel): (1) local reference orbit at the tile center at the
same precision, (2) local reference at doubled precision, (3) terminal
per-pixel arbitrary precision. Residual glitched pixels after a
successful attempt are repaired individually with the big oracle when
few. render_tiles_perturbation gained an explicit reference-pixel
parameter so local orbits anchor correctly. Telemetry now counts
perturbation_fallbacks, local_reference_orbits, precision_increases,
pixel_repairs.

Result:
No attempt repeats and the chain has fixed length: termination by
construction (no infinite loops). Unit test drives the repair path over
a fully-unresolved tile: all 1024 pixels end Escaped /
InteriorCandidate / NumericalFailure, none remain Unresolved. Deep
frame tests: zero unresolved, zero failures, cache reuse intact.

Decision:
Proceed to Milestone 8 (benchmark framework).

---

Date: 2026-07-11
Commit: (milestone 8)

Question:
Does one command produce a fair, repeatable comparison of baselines
A-E with exportable metrics?

Change:
New chi-bench crate: Suite JSON (cases with workload classes, per-case
strategy lists), runner with warmups + repeats and medians, quality
sampled against the big oracle at estimated precision (same judge for
every strategy), JSON/CSV/Markdown export. CLI benchmark subcommand.
fixtures/benchmark-suites/core.json covers classes A-F. Navigation
sequences (class G) deferred to a later suite revision.

Benchmark (core suite, commit 05af4dd, M4 Pro, 3 repeats + 1 warmup,
19.6 s total):
- extreme-deep-escaping: cpu_big 448 ms; fixed pert 1.1 ms; adaptive
  2.2 ms (~200-400x, zero big evals, zero unresolved).
- extreme-deep-seahorse: cpu_big 3596 ms; fixed 4.4 ms; adaptive 11 ms.
- interior: adaptive 1.9 ms beats everything incl. gpu_f32 2.7 ms
  (113x vs cpu_f64) via validated classification.
- fast-exterior: fixed perturbation leaves 30% unresolved (reference
  escapes at n=3, orbit ends); adaptive avoids by planning GPU direct.
- full-set / moderate-deep: adaptive 22-26 ms LOSES to gpu_f32 2.2 ms;
  per-tile CPU sampling dominates. This is the falsification signal
  §1.5 warns about ("planner overhead cancels saved work") on easy
  views, to be attacked before the Milestone 9 verdict.

Decision:
Reduce planner overhead (parallel sampling), then run experiment V1
and write the honest verdict against the predeclared gates.

---

Date: 2026-07-11
Commit: (milestone 9)

Question:
Experiment V1 — does adaptive planning beat fixed strategies at equal
sampled correctness (predeclared gates, plan §14)?

Change:
Parallel (rayon) wave-based planning; moderate-deep band now routes to
GPU perturbation (f32 deltas stay accurate where absolute f32 mapping
collapses); validation tolerance policy (status must match; iteration
drift <=3, at most one sample >1) so chaotic one-count drift does not
trigger disproportionate full-precision recomputes; terminal fallback
is depth-appropriate (f64 direct while exact, big below). Benchmark
CSV gained cpu/validation columns. Report: reports/experiment-v1.md.

Benchmark (core-run-004):
interior: adaptive 0.9 ms (3.1x vs fixed perturbation, 233x vs cpu_f64).
boundary: 1.3 ms (1.4x vs fixed). extreme deep: 1.9/12.2 ms vs cpu_big
447/3568 ms with ZERO big evals (fixed pert is faster still but ships
30.5% unresolved pixels on fast-exterior and uncorrected drift at
moderate depth). Easy frames: adaptive 12.5 ms vs 2.2-3.3 ms — planner
overhead is real and unamortized there.

Result:
Gates G1 (>=1.5x on a difficult class), G2 (>=50% fewer big evals;
achieved 100%), G3 (equivalent correctness; adaptive is strictly
cleaner) met. G4 (<=15% easy-workload regression) NOT met.

Interpretation:
Conclusion: PARTIALLY SUPPORTED. H1-H3 supported; H4 supported
directionally with a measured conditioning-cost floor. The failure
mode is precisely the one predeclared in §1.5 and it is localized:
frames whose direct cost is ~2 ms cannot pay for ~10 ms of planning.
Break-even is around ~10 ms of direct work per frame.

Decision:
Definition of done items 1-13 (§20) are now satisfied. Record release
notes; remaining plan milestones (10-12: cost model, learned planner,
release packaging) proceed beyond the first research result.

---

Date: 2026-07-11
Commit: (v0.1.0)

First research release.

Definition of done (plan §20), verified on Apple M4 Pro:
 1. app runs locally — yes (window verified, Metal adapter).
 2. shallow zooms render interactively on GPU — yes (~2 ms/frame direct).
 3. CPU f64 baseline — yes (chi-cpu).
 4. CPU arbitrary-precision oracle — yes (rug/MPFR, convergence-checked).
 5. deep coordinates persist without f64 loss — yes (decimal strings,
    40-digit round-trip test).
 6. high-precision reference orbit — yes (chi-reference, cached).
 7. GPU perturbation renders curated deep cases — yes (oracle-exact at
    width 1e-14).
 8. unstable pixels marked and refined or safely fall back — yes
    (glitch status, bounded retry chain, pixel repair).
 9. deterministic planner selects >= 3 strategies — yes (test-enforced).
10. diagnostic overlays expose every tile decision — yes (strategy
    overlay + tile inspector with reasons).
11. benchmark suite compares fixed and adaptive — yes (chi-bench A-E).
12. JSON and CSV export — yes.
13. experiment report states H1-H4 status — yes
    (reports/experiment-v1.md: partially supported; G1-G3 met, G4 not).

Verification: cargo fmt --check clean; clippy -D warnings clean;
81 tests pass in release mode; CLI and app launch.

Known limitations (public): navigation-class benchmarks absent; cache
reuses exact re-observations only; ablations pending; the fixed
perturbation baseline is in-repo, not an external reference renderer;
no video demo yet. Milestones 10-12 (cost model, learned planner,
release packaging beyond the tag) remain future work per plan.

Next-step decision (per Milestone 12): pursue planner-overhead
reduction and the cost model (M10) before any native Metal port or
generalized fractals — the measured bottleneck is conditioning cost,
not backend overhead.
## Entry 002

Date: 2026-07-11

Question:

What should be learned from v0.1 before adding learned compression, 3D simulation, or quantum simulation?

Audit:

The current runtime is a real and inspectable adaptive renderer. It demonstrates strategy specialization, validated spatial classification, deep-zoom perturbation, and bounded exact fallback.

The v0.1 evidence is preliminary:

- adaptivity helps on selected expensive and heterogeneous workloads;
- adaptivity loses on cheap frames because planning and tiled execution cost more than one monolithic GPU dispatch;
- deep speedups versus per-pixel arbitrary precision primarily validate reference-orbit perturbation, not a novel planner speedup;
- the cache only reuses identical observations;
- navigation, ablations, held-out families, and external baselines remain untested.

Decision:

Do not begin learned fractal compression yet.

Define v0.2 around:

1. cheap frame-level routing;
2. end-to-end telemetry;
3. GPU colorization;
4. coordinate-anchored spatial reuse;
5. navigation benchmark class G;
6. formal ablations;
7. held-out evaluation;
8. external baseline reconnaissance.

Updated notation:

\[
\chi(S,Q,\epsilon,B)=R^*
\]

where `R*` is the smallest sufficient representation and execution plan known to the runtime for answering observation `Q` about system `S` within error policy `ε` and resource budget `B`.

Project statement:

> χ is not the full state. χ is the state and computation required by the question.

Next:

Implement telemetry cleanup and the deterministic frame router before modifying the tile planner or adding machine learning.

---

Date: 2026-07-12
Commit: (compression track C0)

Change:
Compression-track C0 dataset bridge built and validated BEFORE the
Entry 002 pause decision reached this workspace: chi-dataset crate
(minimal deterministic NPY writer, schema v1 manifest, FNV-1a
checksums, spot checks, boundary/confidence masks, pyramid families
with exact halved decimal widths), chi-cli `dataset` subcommand,
fixture suite (6 families / 17 samples), and research/chi-codec Python
package (reader with mandatory checksum+semantic validation, torch/MPS
detection: torch 2.13, MPS available; inspection report generator).
Round-trip Rust->Python verified by 7 pytest tests including a
corruption-detection test. Zero non-finite values across the fixture.

Decision:
Per Entry 002 and V0_2_RESEARCH_PLAN.md, learned compression is paused.
The dataset bridge stays as-is (unused by v0.2) and v0.2 work begins:
telemetry cleanup first, then the deterministic frame router.

---

Date: 2026-07-12
Commit: (v0.2 WP1)

Question:
Where does every millisecond of a frame go?

Change:
chi-telemetry crate: FrameReport (first-image / texture-ready /
validated milestones, GPU encode/wait/readback split with batch and
dispatch counts, colorize alloc/palette/upload split, work counters,
unattributed_ms residual), JSONL SessionWriter, check_coverage (leaf
tiles must tile the frame exactly once — gap/overlap/out-of-bounds all
detected, tested). GPU batch functions now return phase timings.
Executor accumulates GpuPhaseTiming. Colorize gained a persistent-
buffer variant with alloc/palette split. App worker is two-phase:
Preview (pixels ship before validation) then Validated (full report);
app records sessions to results/sessions/*.jsonl on demand and shows
the full frame report.

Result (first live report, full-set adaptive, ~2.4 MP retina frame):
planning 9.2 ms; GPU encode/wait/readback 60/89/8.5 ms across 1868
dispatches in 1 batch; cpu 3.4 ms; validation 17.2 ms; colorize
palette 55 ms; unattributed 19.7 ms. The report immediately confirms
v0.1's diagnosis quantitatively: per-dispatch overhead and CPU
colorization dominate adaptive frames, exactly what WP2 (router) and
WP3 (GPU colorization) attack.

Decision:
WP1 acceptance met (single-frame attribution + coverage consistency +
JSONL sessions). Proceed to WP2 (deterministic frame router).

---

Date: 2026-07-12
Commit: (v0.2 WP2)

Question:
Can a frame-level router skip detailed planning when one direct GPU
dispatch is cheaper?

Change:
chi-planner router module: FrameRoute {DirectGpu, Adaptive,
Perturbation}, FrameRouter trait, deterministic RouterV0. Policy: deep
width (<1e-12) mandates the perturbation path; no GPU mandates
adaptive; no cost history bootstraps by probing direct; otherwise the
previous measured direct cost (scaled linearly to the current pixel
count) is compared against hysteresis thresholds (enter adaptive above
8 ms predicted direct cost, return below 5 ms — bracketing the ~10 ms
break-even measured in experiment V1). The router is pure: hysteresis
state travels in the observation. Worker: Auto mode (default) feeds
the router with measured compute costs per route; UI shows route and
reason (WP2 requirement).

Result:
7 router unit tests cover depth override, bootstrap probing, cheap/
expensive history, hysteresis non-flapping between thresholds,
resolution scaling of predictions, and no-GPU fallback. Live app
verified: first frame routes DirectGpu with reason "no direct-cost
history; probing with direct GPU", 1 batch / 1 dispatch.

Interpretation:
The frame report now shows colorization (palette ~58 ms at retina
resolution) as the dominant easy-frame cost — WP3's target. The G1
gate (easy-frame regression <=15%) will be measured end-to-end in the
class G runs after WP3-WP5.

Decision:
Proceed to WP5 skeleton (navigation benchmark) per the plan's
implementation order, then WP3 (GPU colorization).

---

Date: 2026-07-12
Commit: (v0.2 WP5 skeleton)

Question:
What does exploration actually cost per mode (direct / adaptive /
routed) across the class G sequences?

Change:
chi-bench navigation module: sequence specs (start viewport + pan/zoom
op script) expanded deterministically; run_sequence shares the
executor, orbit cache, and router memory across frames; per-frame
records (route, phase times, cache hits, reused pixels, big evals,
sampled quality) and per-sequence aggregates (median/p95/worst/total,
route switches). Unrecorded GPU warmup so pipeline compilation is not
billed to the first mode. CLI `navigate` subcommand; suite
fixtures/benchmark-suites/navigation-g.json with G1-G5.

Result (baseline run, nav-baseline-002):
- G1 shallow pan: routed 25-27 ms total ~= direct 35 ms; adaptive
  169 ms. Router protects easy frames (gate G1 direction confirmed).
- G2 zoom / G3 mixed: routed within ~4% of direct; adaptive 3-7x.
- G4 deep pan (width 1e-13): direct is FAST BUT WRONG — 100% sampled
  iteration mismatch (f32 collapse); routed takes the perturbation
  path: ~3.7 ms/frame and exact. Correct-and-fast beats fast-and-wrong.
- G5 return path: adaptive reuses 393k pixels via 588 exact-observation
  cache hits on the way back, yet still loses to direct overall —
  planning overhead again. The spatial cache (WP4) must make reuse pay
  on *overlapping* (not just identical) frames.

Decision:
WP5 skeleton complete. Next per plan order: WP3 GPU colorization, then
WP4 spatial cache, then full class G runs for experiment V2.

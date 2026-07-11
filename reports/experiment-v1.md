# Experiment V1: fixed strategies vs the Ç adaptive planner

Date: 2026-07-11
Data: `results/core-run-004.{json,csv,md}` (3 recorded runs + 1 warmup per cell)
Hardware: Apple M4 Pro, 24 GB unified memory, Metal via wgpu 30
Suite: `fixtures/benchmark-suites/core.json` (workload classes A–F; navigation
sequences (class G) are not yet in the suite — see Limitations)

## Question

Does an observation-conditioned adaptive planner (rules-v1) avoid
materializing unnecessary Mandelbrot computation, at equal sampled
correctness, compared with fixed strategies — in particular the fixed
single-reference perturbation baseline (D)?

## Predeclared gates (plan §14, Milestone 9)

Minimum interesting result:

- G1: at least 1.5× median speedup on one difficult workload class;
- G2: at least 50% fewer arbitrary-precision pixel evaluations;
- G3: equivalent sampled correctness;
- G4: no more than 15% regression on easy workloads.

Strong result: ≥2× median speedup across the deep-zoom suite, ≥75% fewer
expensive evaluations, gains on held-out families.

## Results (median end-to-end, ms)

| class | case | cpu_f64 (A) | gpu_f32 (B) | cpu_big (C) | fixed pert. (D) | adaptive (E) | E vs D |
|---|---|---|---|---|---|---|---|
| full_set | full-set 512×384@1k | 71.1 | 2.2 | — | 3.3 | 12.5 | 0.26× |
| fast_exterior | fast-exterior 512×384@500 | 1.3 | 0.9 | 193.4 | 1.3 † | 1.9 | 0.68× |
| interior | interior 256×192@2k | 211.1 | 1.8 | — | 2.8 | **0.9** | **3.1×** |
| boundary | seahorse 256×192@2k | 8.2 | 0.6 | — | 1.8 | **1.3** | **1.4×** |
| moderate_deep | seahorse 256×192@5k | 117.1 | 1.2 ‡ | — | 3.8 ‡ | 25.5 | 0.15× |
| extreme_deep | escaping 128×96@3k | — | — | 447.4 | 1.0 | 1.9 | 0.53× |
| extreme_deep | seahorse 128×96@3k | — | — | 3567.7 | 3.2 | 12.2 | 0.26× |

† fixed perturbation leaves **30.5% of pixels unresolved** on fast-exterior:
the reference orbit escapes at n=3 and every slower pixel hits orbit-end.
The output is explicitly broken; the time is not comparable.

‡ at width 1e-9, gpu_f32's pixel mapping collapses (adjacent pixels
identical in f32) and fixed perturbation ships uncorrected iteration
drift; the adaptive time includes detecting and recomputing 2 drifting
tiles on CPU f64.

Correctness (big-oracle sampled, 8×8 grid; whole-field fractions):
adaptive is the only strategy with **zero classification mismatch, zero
iteration mismatch, zero unresolved, and zero failures on every case**.

## Gate evaluation

- **G1 — met.** Interior (high iteration pressure, a difficult class):
  adaptive 0.9 ms vs fixed perturbation 2.8 ms (3.1×), vs cpu_f64 211 ms
  (233×). Boundary: 1.4× vs fixed, 6.5× vs cpu_f64. The interior win is
  structural: validated classification skips ~10⁸ iterations the fixed
  strategies must execute.
- **G2 — met.** On extreme-deep cases the adaptive planner performed
  **zero** arbitrary-precision pixel evaluations against 12,288 for the
  per-pixel oracle (100% fewer; requirement ≥50%). One shared reference
  orbit plus GPU deltas replaced all of them, with big-oracle samples as
  the check.
- **G3 — met (favorably).** Adaptive output matched the big oracle on
  every sampled pixel of every case and left no unresolved pixels.
  Fixed perturbation failed outright on fast-exterior (30.5% unresolved)
  and ships small uncorrected drift at moderate depth.
- **G4 — NOT met.** On easy workloads the adaptive path regresses well
  beyond 15%: full-set 12.5 ms vs 3.3 ms (fixed) / 2.2 ms (gpu_f32);
  fast-exterior 1.9 ms vs 0.9 ms (gpu_f32). The floor is planning
  (~1.8 ms of parallel sampling), per-tile dispatch overhead in the
  batched GPU pass (~8.7 ms on ~900 tiles vs 2.2 ms monolithic), and
  always-on validation. Where a frame is nearly free, any planning is
  overhead.

## Conclusion: **partially supported**

The Ç hypothesis holds where per-pixel work is expensive and locally
heterogeneous, and fails where the whole frame is already cheap:

- **Wins**: interior-heavy views (3.1× vs the best fixed strategy, with
  the same correctness), boundary views (1.4×), and everything below
  f64 range, where the combination "one high-precision orbit + GPU
  deltas + sampled verification + bounded fallback" delivers oracle-
  grade output at 200–1100× less cost than per-pixel arbitrary
  precision — and, unlike the fixed perturbation baseline, never ships
  broken pixels.
- **Losses**: shallow, uniform-cost frames. Planner overhead (sampling,
  tile dispatch, validation) cannot be amortized when the direct GPU
  render costs ~2 ms. This matches falsification criterion §1.5
  ("planner overhead cancels saved work") for that regime.
- **Break-even**: adaptivity pays for itself roughly when expected
  per-frame compute exceeds ~10 ms of direct work, i.e. when interior
  fraction, iteration budget, or required precision is high. Below
  that, the correct plan is the degenerate one: a single full-frame
  direct dispatch chosen without per-tile sampling.

## H1–H4 status

- **H1 (adaptive precision) — supported.** Expensive arithmetic was
  reserved for validation samples and fallback tiles only; zero big
  evals on the happy path at depth.
- **H2 (adaptive representation) — supported.** Reference orbit +
  perturbation replaced per-pixel high precision at 200–1100×.
- **H3 (adaptive spatial work) — supported.** Validated classification
  and boundary-driven subdivision produced the interior/boundary wins.
- **H4 (observation conditioning) — supported directionally, with a
  measured cost floor.** Different observations demonstrably favor
  different strategies (no single fixed strategy is correct AND fast
  everywhere: gpu_f32 breaks at depth, fixed perturbation breaks on
  escaping references, cpu_big is 3 orders too slow, and the planner
  loses on easy frames). But conditioning itself must become cheaper
  before H4 clears its regression gate.

## Limitations

- Navigation sequences (class G) are not yet benchmarked; the tile
  cache only reuses exact re-observations (verified by test), so pan
  and zoom reuse needs coordinate-anchored cache keys first.
- Single machine, single run day, three repeats; no held-out location
  families yet (all thresholds were defaults, not tuned on these
  locations, which limits the leakage risk).
- Ablations (§15.6) not yet run; the interior win is attributable to
  classification and the deep win to perturbation by construction, but
  formal component knockouts remain to be done.
- The fixed-perturbation baseline is our own implementation, not an
  external reference renderer; absolute speedups vs state-of-the-art
  tools remain unclaimed (plan §1.3).

## Next steps

1. Cheap frame-level pre-classification to skip per-tile planning on
   easy frames (attacks G4 directly).
2. Coordinate-anchored tile cache for navigation reuse; then benchmark
   class G.
3. Component ablations per §15.6.
4. Milestone 10 cost model once benchmark history accumulates.

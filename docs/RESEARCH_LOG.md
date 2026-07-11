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

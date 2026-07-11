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

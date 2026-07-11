# χ-Mandel Experiment V1 Audit

## Purpose

Separate:

- what the experiment demonstrates;
- what it suggests;
- what it does not justify.

## Original question

> Does an observation-conditioned adaptive planner avoid unnecessary Mandelbrot work at comparable sampled correctness relative to fixed internal strategies?

Predeclared gates:

- G1: at least 1.5× speedup on one difficult class;
- G2: at least 50% fewer arbitrary-precision pixel evaluations;
- G3: equivalent sampled correctness;
- G4: no more than 15% regression on easy workloads.

Reported result:

```text
G1 met
G2 met
G3 met
G4 not met
```

The conclusion "partially supported" is appropriate.

## What is supported

### Different observations favor different methods

The implemented strategies have different valid regimes:

- direct GPU is extremely fast on shallow views;
- ordinary floats lose coordinate resolution at sufficient depth;
- fixed perturbation can fail when the reference is unsuitable;
- per-pixel arbitrary precision is expensive;
- validated uniform classification can skip huge iteration budgets.

This supports observation-conditioned routing.

### Uniform interior classification saves real work

On the interior workload, large regions are classified and validated without iterating every pixel to the full budget.

This is a genuine spatial-work optimization.

It still needs broader testing on held-out interior and near-boundary families.

### Reference orbit plus perturbation avoids per-pixel big-float work

The runtime uses:

```text
one high-precision orbit
+
many GPU delta orbits
+
sampled validation
+
bounded fallback
```

This is a real saving relative to brute-force arbitrary precision.

It validates integration of a known deep-zoom technique. It does not, by itself, prove a new algorithm.

### Failures are exposed and repaired

Unresolved and numerical failures are not silently presented as valid.

The system validates and falls back.

This engineering property is important for future approximate models.

## What is not yet supported

### The 200–1100× figures are not planner speedups

Those figures compare perturbation with per-pixel arbitrary precision.

They primarily show the advantage of reference-orbit perturbation over brute-force big-float rendering.

They do not show that χ is 200–1100× faster than a strong modern deep-zoom renderer.

### Adaptive is not generally dominant

On cheap frames, one monolithic GPU dispatch is much faster than planning thousands of local decisions.

The current design therefore does not support:

> Always use the adaptive planner.

The likely design is:

> Use a cheap router to decide whether planning is worth its own cost.

### No external state-of-the-art comparison exists

The fixed perturbation baseline is internal.

Before novelty or state-of-the-art claims:

- compare with a mature renderer, or
- reproduce a recognized modern method with matched quality.

### Generalization is unproven

There are no held-out viewport families.

A stronger experiment needs:

```text
development families
validation families
held-out test families
```

Related zooms and pans from one region must remain in one split.

### Sampled correctness is not exactness

Zero mismatch on declared samples does not prove every pixel is correct.

Use:

> zero mismatches on the declared validation samples

not:

> exact image

unless stronger verification is added.

### Navigation is not measured

Real use is sequential:

```text
zoom
pan
zoom
return
```

The current cache only reuses identical observations, so isolated-frame benchmarks say little about exploration performance.

## Timing questions for v0.2

Clarify whether each timer includes:

### Planning

- grid creation;
- sampling;
- recursive waves;
- decisions;
- cache lookup.

### GPU

- encoding;
- submission;
- waiting;
- execution;
- readback.

### CPU

- fallbacks;
- classification;
- composition.

### Colorization

- RGBA allocation;
- palette math;
- texture preparation/upload.

### End to end

Primary user metrics should be:

```text
request
    → first displayed image

request
    → validated final image
```

## Required ablations

Run:

1. direct GPU;
2. full adaptive;
3. adaptive without classification;
4. adaptive without subdivision;
5. adaptive without cache;
6. adaptive without validation, experimental only;
7. router + adaptive;
8. router + adaptive + spatial cache;
9. previous variant + GPU colorization.

Report:

- end-to-end time;
- planner time;
- GPU time;
- CPU time;
- colorization time;
- unresolved fraction;
- sampled mismatch;
- tile and dispatch counts;
- big-float evaluations.

## Fair baselines

### Shallow

One monolithic direct GPU dispatch with the same scientific output and presentation path.

### Deep

Fixed perturbation with:

- suitable reference policy;
- reference cost included;
- same validation;
- same correction policy.

### General

Use:

- same resolution;
- same iteration budget;
- same output definition;
- same samples;
- warmups;
- randomized order;
- enough repetitions;
- median and dispersion;
- full end-to-end timing.

## Result classification

### Engineering

Strong.

The code integrates GPU rendering, arbitrary precision, reference orbits, perturbation, planning, validation, fallback, UI observability, and benchmarks.

### Scientific

Promising but preliminary.

Supported:

> adaptive selection has useful regimes.

Not supported:

> χ is generally better than existing renderers.

### Transfer

Not established.

Nothing yet proves transfer to learned compression, 3D physics, or quantum simulation.

Transferable ingredients are:

- observation-conditioned routing;
- multiple representations;
- explicit uncertainty;
- selective validation;
- bounded exact fallback.

These must be retested in every new domain.

## Defensible public claim

> χ-Mandel is an inspectable adaptive-rendering research prototype. Initial internal benchmarks show useful gains on selected expensive and heterogeneous views, while planner overhead makes it slower on cheap frames.

Avoid:

- "χ is proven";
- "1100× faster than existing renderers";
- "this proves quantum applicability".

## Decision

Proceed to v0.2 only to close measured weaknesses:

1. cheap-frame routing;
2. navigation reuse;
3. timing clarity;
4. ablations;
5. held-out evaluation.

Do not start learned compression yet.

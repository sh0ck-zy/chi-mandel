# Ç-Mandel V2: Learned Fractal Program and Compression Track

## 0. Why this track was added

The original Ç-Mandel plan focused on adaptive computation:

> Never compute more Mandelbrot than the observation requires.

The documentary discussion of Michael Barnsley's fractal image compression introduces a second, complementary question:

> Can we infer a compact generative program from an observed multiscale structure, instead of storing every sample explicitly?

This is the inverse problem behind fractal compression.

Classical fractal compression searches for contractive transformations whose repeated application reconstructs an approximation of the target image. Modern implicit neural representations instead store a learned coordinate-to-signal function in network weights.

Ç-Mandel V2 combines both ideas with the fact that the Mandelbrot set has a known exact generator:

\[
z_{n+1}=z_n^2+c
\]

The renderer therefore has something natural-image compression does not have:

- an exact law;
- an unlimited teacher;
- arbitrarily many ground-truth samples;
- exact evaluation at unseen scales, subject to finite computational precision;
- a way to verify whether generated detail is real or merely plausible.

This makes Mandelbrot a controlled laboratory for learned generative compression.

---

# 1. Important scientific correction

A decoded fractal image may have unlimited *renderable resolution*, but that does not mean it recovers unlimited original information.

When a fractal code generates detail beyond the source resolution, that detail is an extrapolation implied by the fitted transformations.

For natural images, the missing detail is unknowable.

For Mandelbrot, the exact equation can be evaluated at the new coordinates. Therefore we can measure:

\[
\text{predicted detail}
\quad\text{versus}\quad
\text{true Mandelbrot detail}
\]

This distinction is central to the project.

The learned codec must never silently label generated detail as exact.

Every decoded region has one of these statuses:

```text
Predicted
Cross-checked
Corrected
Verified samples
Exact-rendered
Unresolved
```

---

# 2. Revised Ç thesis

Ç-Mandel now tests two linked hypotheses.

## H-Render

An observation-conditioned planner can reduce unnecessary computation by selecting precision, representation, and refinement locally.

## H-Code

A multiscale Mandelbrot field can be represented by a compact generative program containing reusable transformations, learned functions, and sparse residual corrections.

The combined system is:

\[
\boxed{
\text{Ç representation}
=
G+T+R
}
\]

where:

\[
G=
\text{known exact generator}
\]

\[
T=
\text{learned reusable structure}
\]

\[
R=
\text{residual corrections and uncertainty}
\]

For Mandelbrot:

### G: exact generator

\[
z_{n+1}=z_n^2+c
\]

plus:

- viewport;
- precision policy;
- reference orbits;
- iteration policy.

### T: learned structural code

May contain:

- self-similar tile transforms;
- source-to-range mappings;
- rotations and reflections;
- coordinate transforms;
- photometric/scalar transforms;
- recurrent transform graph;
- implicit neural field;
- compact latent codes;
- reusable motifs across scales.

### R: residual and verification layer

Contains:

- residual coefficients;
- exception tiles;
- uncertain boundary regions;
- exact correction patches;
- error estimates;
- verification samples.

The goal is not to remove `G`.

The goal is to learn where `T` provides a cheap approximation and use `R` to prevent the approximation from becoming untrustworthy.

---

# 3. Mathematical basis

## 3.1 Iterated function systems

Let:

\[
\mathcal{W}
=
\{w_1,w_2,\ldots,w_N\}
\]

be contractive maps on a complete metric space.

Define the Hutchinson operator:

\[
W(A)
=
\bigcup_{i=1}^{N}w_i(A)
\]

Under the contraction assumptions, there is a unique attractor:

\[
A^*=W(A^*)
\]

The code stores the maps rather than all points of the attractor.

## 3.2 Collage theorem intuition

For a target set `L`, if:

\[
L
\approx
W(L)
\]

then the attractor of `W` is close to `L`.

A standard bound has the form:

\[
d(L,A^*)
\leq
\frac{d(L,W(L))}{1-s}
\]

where:

- `d` is an appropriate metric;
- `s<1` is the maximum contraction factor.

The inverse problem is:

> Given the target, find a compact family of transformations whose collage is close to the target.

That search was the hard part in classical fractal compression.

## 3.3 Partitioned fractal image coding

Split a field into range blocks `R_i`.

For each range block, search for a larger domain block `D_j` and a transform:

\[
\hat R_i(p)
=
a_i D_j(T_i(p))
+
b_i
\]

where:

- `T_i` is a geometric transform;
- `a_i` is a scalar/contrast transform;
- `b_i` is an offset.

The code stores:

```text
range block
source domain block
geometric transform
scale
offset
```

rather than every pixel.

## 3.4 Modern implicit neural representation

Instead of storing a pixel grid:

\[
F[x,y]
\]

learn:

\[
f_\theta(x,y)
\rightarrow
F(x,y)
\]

and store the parameters:

\[
\theta
\]

A periodic coordinate network such as a SIREN is a natural baseline because Mandelbrot fields contain fine and multiscale spatial structure.

The network is an approximation, not a replacement for the exact Mandelbrot law.

---

# 4. What must be learned

Do not train primarily on colorized RGB images.

The colors in Mandelbrot visualizations are arbitrary presentation choices.

Train on scientific fields.

## Required channels

### Channel 0: point status

```text
0 = escaped
1 = bounded candidate at current iteration limit
2 = unresolved
3 = numerical failure
```

For model training, use a binary escaped/non-escaped target only where the teacher is sufficiently trusted.

### Channel 1: normalized smooth escape value

For escaped points:

\[
u
=
\frac{\log(1+\nu)}
{\log(1+\nu_{\max})}
\]

Store a mask indicating where this channel is valid.

### Channel 2: normalized escape iteration

\[
q
=
\frac{n}
{n_{\max}}
\]

### Optional future channels

- log magnitude at escape;
- derivative magnitude;
- distance estimate;
- orbit trap features;
- local uncertainty;
- perturbation stability;
- boundary proximity.

Colorization is always downstream.

---

# 5. The proposed Ç Fractal Code

## 5.1 Logical format

```rust
pub struct ChiFractalCode {
    pub version: u32,
    pub viewport: ViewportSpec,
    pub field_spec: ScientificFieldSpec,
    pub generator: GeneratorDescriptor,
    pub seed: SeedRepresentation,
    pub transform_graph: Vec<TransformNode>,
    pub residuals: ResidualStore,
    pub uncertainty: UncertaintyModel,
    pub verification: VerificationManifest,
}
```

## 5.2 Transform node

```rust
pub struct TransformNode {
    pub target_tile: TileId,
    pub source: SourceReference,
    pub coordinate_transform: CoordinateTransform,
    pub channel_transform: ChannelTransform,
    pub recurrence_weight: f32,
    pub residual_code: Option<ResidualCodeId>,
    pub predicted_error: ErrorEstimate,
}
```

## 5.3 Source reference

A source can be:

```text
another tile in the same scale
an ancestor tile
a neighboring scale
a reusable motif dictionary entry
an implicit neural field
an exact reference-orbit feature
```

## 5.4 Residual store

Residuals must be sparse and progressive.

Possible representations:

```text
small dense patch
wavelet coefficients
low-rank residual
quantized latent vector
exact correction tile
```

The first implementation should use a simple dense residual tile or wavelet coefficients before adding learned residuals.

---

# 6. Three codec baselines

The project must compare the proposed method against progressively stronger baselines.

## Baseline C0: explicit field

Store the scientific field directly.

Formats:

- raw;
- PNG only for visual reference;
- lossless compressed array;
- standard image codec for scalar visualization.

This establishes the uncompressed and conventional-compression cost.

## Baseline C1: classical partitioned IFS

Implement a simple PIFS encoder.

Initial restrictions:

- square tiles;
- domain blocks twice the range size;
- eight square symmetries:
  - identity;
  - rotations;
  - reflections;
- least-squares scalar scale and offset;
- quadtree range partitioning;
- deterministic exhaustive search on small fixtures;
- approximate nearest-neighbor search only later.

Output:

```text
domain index
symmetry
scale
offset
range size
```

Purpose:

- reproduce the 1990s idea honestly;
- establish encode time, decode time, ratio, and distortion;
- expose where classical self-similarity works and fails.

## Baseline C2: per-tile implicit neural representation

Fit a small coordinate network:

\[
f_\theta(u,v)
\rightarrow
\hat F(u,v)
\]

Initial model:

- SIREN;
- two coordinate inputs;
- configurable hidden width/depth;
- multiple scientific output channels.

Store quantized weights.

Measure:

- fit time;
- parameter count;
- serialized bits;
- decode throughput;
- distortion;
- unseen-resolution behavior.

## Proposed C3: Ç hybrid transform code

Combine:

```text
classical self-similar transform graph

+

shared neural decoder

+

small per-tile latent

+

sparse residual

+

uncertainty
```

A possible decoder is:

\[
\hat F_R(p)
=
A_i
F_D(T_i p)
+
b_i
+
r_\phi(p,z_i)
\]

where:

- `F_D` is the source field;
- `T_i` is the geometric transform;
- `A_i,b_i` transform channels;
- `z_i` is a compact tile latent;
- `r_\phi` is a shared residual decoder.

This preserves interpretability from fractal coding while adding modern learned residual capacity.

---

# 7. Training architecture

## 7.1 Separate ML research stack

Keep the exact renderer in Rust.

Create:

```text
research/
└── chi-codec/
    ├── pyproject.toml
    ├── configs/
    ├── src/
    │   └── chi_codec/
    │       ├── data/
    │       ├── models/
    │       ├── losses/
    │       ├── training/
    │       ├── evaluation/
    │       └── export/
    ├── tests/
    ├── notebooks/
    └── reports/
```

Use:

- Python;
- PyTorch;
- MPS backend on Apple Silicon;
- NumPy;
- Zarr or another chunked array format;
- matplotlib for research plots.

The Rust project remains the source of truth for exact data generation.

The Python project consumes exported scientific fields and later exports model parameters.

Do not embed Python into the renderer during the first experiments.

## 7.2 Dataset generator

Add a Rust CLI command:

```bash
chi dataset generate \
  --suite fixtures/datasets/train.json \
  --output datasets/mandelbrot-v1
```

Each sample contains:

```text
sample id
ancestor family id
viewport coordinates
zoom depth
resolution
max iterations
precision bits
scientific field channels
validity masks
boundary mask
teacher confidence
parent/child relationships
```

## 7.3 Multiscale sampling

Each location family should include a viewport pyramid:

```text
level 0
level 1
level 2
...
level N
```

For each level, render at several resolutions.

The dataset must include:

- full-set regions;
- exterior;
- interior;
- ordinary boundary;
- mini-Mandelbrots;
- filaments;
- Seahorse Valley;
- Elephant Valley;
- deep-zoom locations;
- difficult perturbation/glitch locations.

## 7.4 Split policy

Split by location family or ancestor region.

Do not place adjacent zooms from the same family across training and test sets.

Otherwise the model may memorize local textures.

---

# 8. Training objectives

## 8.1 Rate-distortion objective

\[
\mathcal L
=
D(F,\hat F)
+
\lambda R(C)
\]

where:

- `D` is scientific distortion;
- `R(C)` estimates code length.

## 8.2 Scientific distortion

Use a weighted objective:

\[
D
=
\lambda_sL_{\text{status}}
+
\lambda_\nu L_{\text{smooth}}
+
\lambda_bL_{\text{boundary}}
+
\lambda_mL_{\text{multiscale}}
\]

### Status loss

For trusted labels:

\[
L_{\text{status}}
=
\operatorname{BCE}
(y_{\text{escape}},\hat y_{\text{escape}})
\]

Use stronger weighting near the boundary.

### Smooth-field loss

\[
L_{\text{smooth}}
=
\operatorname{Huber}
(u,\hat u)
\]

only on valid escaped pixels.

### Boundary-weighted loss

Create a boundary importance map `w(p)`.

\[
L_{\text{boundary}}
=
\sum_p
w(p)
\left\|
F(p)-\hat F(p)
\right\|
\]

### Multiscale consistency

If `D_s` downsamples:

\[
L_{\text{multiscale}}
=
\left\|
D_s(\hat F_{2s})
-
\hat F_s
\right\|
\]

This discourages inconsistent detail across zoom levels.

## 8.3 Contractivity/stability regularization

If the decoder is recurrent:

\[
F^{k+1}
=
\mathcal D_\phi(F^k,C)
\]

penalize unstable growth.

The exact mathematical condition depends on the chosen operator.

Do not claim a Collage Theorem guarantee for a neural decoder unless its contractivity assumptions are actually proven.

## 8.4 Exact-correction cost

The hybrid system should minimize the amount of exact correction needed:

\[
L_{\text{correction}}
=
\frac{
\text{exactly recomputed pixels or tiles}
}{
\text{total pixels or tiles}
}
\]

This connects compression to the runtime hypothesis.

---

# 9. Learned encoder

The expensive part of classical fractal compression is the inverse search.

The modern opportunity is to amortize that search.

Train an encoder:

\[
E_\psi(R_i,\mathcal D)
\rightarrow
\{
j,
T_i,
A_i,
b_i,
z_i,
\sigma_i
\}
\]

where:

- `R_i` is a target range tile;
- `\mathcal D` is the candidate source dictionary;
- `j` chooses a source;
- `T_i` chooses a transform;
- `A_i,b_i` transform channels;
- `z_i` is residual latent;
- `\sigma_i` predicts uncertainty.

Start in stages.

### Stage E0

No learned encoder.

Exhaustive deterministic search.

### Stage E1

Classifier/ranker proposes top-k source blocks and transforms.

Exact fitting selects the final candidate.

### Stage E2

Encoder predicts transforms and latent residual directly.

### Stage E3

Meta-learned encoder adapts quickly to a new viewport family.

Do not begin with E2 or E3.

---

# 10. Runtime integration

The codec does not replace the renderer.

It becomes a proposal and acceleration layer.

## Decode-first rendering

```text
viewport requested

↓

load or infer compact Ç code

↓

decode immediate approximation

↓

display predicted preview

↓

estimate uncertainty

↓

exact renderer verifies high-value regions

↓

correct residuals

↓

promote regions to verified status
```

## Tile policy

```text
low predicted error
→ use decoded preview

medium error
→ exact sample validation

high error near boundary
→ exact tile computation

known transform match
→ decode from source tile

repeated viewport
→ cache code and correction
```

## UI status overlay

Use distinct overlays for:

```text
blue = predicted
green = cross-checked
dark green = exact-rendered
orange = correction pending
red = disagreement
magenta = unresolved
```

The default artistic image must not misleadingly show these colors. They are a research overlay.

---

# 11. Experiments

## Experiment C1: classical fractal compression reproduction

Question:

Can classical PIFS compress Mandelbrot scientific fields better than generic image baselines at comparable distortion?

Measure:

- bits per pixel;
- encode time;
- decode time;
- classification mismatch;
- smooth-field error;
- boundary error.

## Experiment C2: INR representation

Question:

Can a small coordinate network represent a tile or viewport more compactly than explicit storage?

Measure:

- parameter bits;
- training time;
- decode throughput;
- rate-distortion;
- arbitrary-resolution error;
- cross-scale consistency.

## Experiment C3: learned inverse search

Question:

Can a learned ranker reduce PIFS encoding time without reducing quality?

Measure:

- candidate-search reduction;
- top-k recall;
- final distortion;
- encode speedup.

## Experiment C4: Ç hybrid

Question:

Does:

\[
G+T+R
\]

outperform:

- explicit field;
- classical PIFS;
- INR alone;
- exact rendering alone;

for interactive exploration under a defined quality target?

Measure:

- time to first image;
- time to verified image;
- exact compute fraction;
- transmitted/stored bytes;
- correction fraction;
- final correctness.

## Experiment C5: unseen zoom prediction

Question:

Can the code predict structure at a finer unseen scale?

Important:

The goal is not merely a visually plausible image.

Compare against exact Mandelbrot rendering.

Report:

- classification error;
- boundary displacement;
- scientific-field error;
- percentage of generated detail requiring correction.

---

# 12. Success criteria

## Minimum useful result

At least one of:

- smaller representation than direct scientific-field storage at comparable error;
- faster time to useful preview than exact rendering;
- learned search at least 5x faster than exhaustive PIFS search at comparable quality;
- at least 50% of a deep viewport accepted without exact per-pixel recomputation under the chosen validation policy.

## Strong result

A hybrid code that:

- gives an immediate high-quality preview;
- uses at least 4x fewer stored/transmitted bytes than a strong baseline;
- reduces exact computation by at least 75%;
- preserves boundary classification after correction;
- generalizes to held-out location families.

## Research-level result

A new learned recursive representation that produces a better rate-distortion-compute frontier than:

- classical PIFS;
- standalone INR;
- conventional compressed scientific fields;

and exposes calibrated uncertainty that reliably predicts where exact correction is needed.

---

# 13. Failure modes

## Hallucinated detail

The decoder invents attractive but false structures.

Mitigation:

- scientific-field training;
- exact validation;
- uncertainty;
- boundary weighting;
- explicit predicted status.

## Memorization

Train and test zooms from the same region leak into each other.

Mitigation:

- family-level split;
- held-out location families;
- coordinate randomization;
- report nearest training region.

## Slow encoding

Per-image optimization costs more than direct rendering.

Mitigation:

- measure encode amortization;
- learned initialization;
- learned candidate ranker;
- use codec only for repeated exploration/storage/transmission.

## Spectral bias or loss of sharp boundary detail

Mitigation:

- periodic activations;
- multiscale encoding;
- boundary-weighted loss;
- residual corrections;
- exact fallback.

## Unstable recurrent decoding

Mitigation:

- deterministic iteration limit;
- stability checks;
- contractive transforms where applicable;
- no unsupported theorem claims.

## Beautiful but useless result

Compression may make attractive zooms without improving storage, latency, or exact compute.

Mitigation:

- predeclare quantitative metrics;
- benchmark against modern baselines;
- separate visual demo from scientific result.

---

# 14. Revised implementation order

The exact renderer remains mandatory.

Do not begin ML before a trusted teacher exists.

## Core track

```text
M0 repository
M1 CPU exact renderer
M2 GPU direct renderer
M3 tile system
M4 arbitrary-precision oracle
```

## Compression track

```text
C0 dataset exporter
C1 explicit compression baselines
C2 classical PIFS encoder/decoder
C3 per-tile SIREN baseline
C4 learned source/transform ranker
C5 Ç hybrid G+T+R codec
C6 uncertainty and exact correction
C7 runtime integration
```

## Deep-render track

```text
D0 reference orbit
D1 perturbation
D2 glitch detection
D3 adaptive replanning
```

The tracks reunite at:

```text
Ç runtime

=

exact generator
+
adaptive renderer
+
learned fractal code
+
verification
```

---

# 15. First Codex task for this track

Do not implement training yet.

After Core Milestone 4 is complete:

1. add a `chi-dataset` Rust crate or CLI module;
2. export scientific fields, masks, metadata, and multiscale relationships;
3. define the dataset schema;
4. generate a tiny deterministic fixture dataset;
5. create the Python `research/chi-codec` project;
6. implement only the dataset reader and visual inspection tool;
7. verify that Python reconstruction matches Rust-exported arrays;
8. document the first compression experiment.

The first trained model should be the small per-tile SIREN baseline only after the dataset pipeline is validated.

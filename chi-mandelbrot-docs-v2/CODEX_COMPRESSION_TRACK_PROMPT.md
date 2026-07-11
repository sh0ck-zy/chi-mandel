# Codex Prompt: Ç-Mandel Compression Track Bootstrap

Use this prompt only after Core Milestone 4 from `PROJECT_PLAN.md` is complete.

Read:

1. `PROJECT_PLAN.md`
2. `FRACTAL_COMPRESSION_TRACK.md`
3. `RESEARCH_LOG.md`

## Mission

Create the trusted dataset bridge required for the learned fractal-compression track.

Do not train a model yet.

## Tasks

1. Add a deterministic scientific-field dataset exporter to the Rust project.
2. Export:
   - viewport metadata;
   - exact decimal coordinate strings;
   - resolution;
   - iteration limit;
   - precision bits;
   - point status;
   - normalized escape iteration;
   - normalized smooth escape field;
   - validity masks;
   - boundary-importance mask;
   - teacher confidence;
   - parent/child multiscale relationships.
3. Use a chunked, documented dataset format suitable for Python.
4. Add schema versioning.
5. Create a tiny fixture dataset with:
   - full set;
   - exterior;
   - interior;
   - ordinary boundary;
   - one moderate deep zoom.
6. Create `research/chi-codec` with:
   - `pyproject.toml`;
   - package layout;
   - dataset reader;
   - validation tests;
   - visualization script.
7. Use PyTorch only for tensor loading in this milestone. Do not create or train SIREN yet.
8. Detect Apple MPS availability and report it, but keep CPU fallback.
9. Verify round-trip agreement between Rust-exported values and Python-loaded values.
10. Generate a dataset inspection report containing:
    - channel ranges;
    - invalid values;
    - status counts;
    - boundary-pixel fraction;
    - example scientific-field plots.
11. Update `RESEARCH_LOG.md`.

## Restrictions

- no RGB training targets;
- no learned model;
- no unversioned binary format;
- no deep coordinates stored as float64;
- no claim that the dataset gives exact membership for unresolved bounded candidates;
- no silent NaN/Inf handling.

## Completion report

Return:

- files changed;
- schema;
- commands;
- tests;
- sample statistics;
- MPS availability;
- blockers;
- next recommended step.

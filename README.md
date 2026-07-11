# Ç-Mandel

**Never compute more Mandelbrot than the observation requires.**

Ç-Mandel is a research engineering project for a MacBook Pro with Apple M4 Pro and 24 GB unified memory. It tests whether an observation-conditioned adaptive renderer can reduce unnecessary work by selecting precision, representation, reference orbits, compute backend, and refinement locally while preserving an explicit correctness policy.

## Layout

- `crates/` — the Rust workspace (`chi-core`, `chi-cpu`, `chi-cli`, `chi-app`, more added per milestone).
- `docs/` — vision, project plan, append-only research log, architecture decision records.
- `shaders/` — WGSL compute shaders (from Milestone 2).
- `fixtures/` — viewports, golden outputs, benchmark suites.
- `scripts/` — macOS setup and benchmark helpers.

## Getting started

```bash
./scripts/setup_macos.sh
cargo run -p chi-cli -- --help
cargo run -p chi-app
```

## Checks

```bash
cargo fmt --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

## Scientific boundary

This project does not claim that Ç is quantum, explains the universe, or solves exact Mandelbrot membership. It tests a narrower claim:

> A renderer conditioned on the requested observation can avoid materializing unnecessary computation while preserving a defined quality and validation policy.

See `docs/PROJECT_PLAN.md` for the full plan and `docs/RESEARCH_LOG.md` for the append-only experiment log.

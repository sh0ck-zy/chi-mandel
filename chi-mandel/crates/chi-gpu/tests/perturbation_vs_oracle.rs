//! Milestone 6 acceptance: curated deep zooms render correctly by GPU
//! perturbation, sampled pixels match the arbitrary-precision oracle,
//! the path is faster than per-pixel big floats, and no failure is
//! silently accepted.

use chi_core::{PixelStatus, ScientificField, TileBounds, Viewport};
use chi_gpu::GpuContext;
use chi_numerics::PrecisionGuard;
use std::time::Instant;

struct DeepCase {
    name: &'static str,
    center_re: &'static str,
    center_im: &'static str,
    width: &'static str,
    max_iterations: u32,
}

const CASES: &[DeepCase] = &[
    DeepCase {
        // Escaping region (~360 iterations) at width 1e-14.
        name: "escaping-1e14",
        center_re: "-0.235125",
        center_im: "0.827215",
        width: "0.00000000000001",
        max_iterations: 3000,
    },
    DeepCase {
        // Seahorse-valley deep point: non-escaping window at this budget.
        name: "interior-1e14",
        center_re: "-0.74364388703715870475219150601204828404",
        center_im: "0.13182590420533251642543153398306528294",
        width: "0.00000000000001",
        max_iterations: 3000,
    },
];

fn run_case(gpu: &GpuContext, case: &DeepCase) {
    let n = 64u32;
    let viewport = Viewport {
        center_re: case.center_re.into(),
        center_im: case.center_im.into(),
        width: case.width.into(),
        pixel_width: n,
        pixel_height: n,
    };
    let resolved = viewport.resolve_f64().expect("resolves");
    let bits = chi_cpu::viewport_precision_bits(&viewport, &PrecisionGuard::default());

    let orbit_start = Instant::now();
    let (orbit, _timing) =
        chi_reference::compute_reference(case.center_re, case.center_im, bits, case.max_iterations)
            .expect("orbit computes");
    let orbit_ms = orbit_start.elapsed().as_secs_f64() * 1e3;

    let mut field = ScientificField::new(n, n, case.max_iterations);
    let tiles = [TileBounds {
        pixel_x: 0,
        pixel_y: 0,
        width: n,
        height: n,
    }];
    let pert_start = Instant::now();
    let gpu_phases = chi_gpu::render_tiles_perturbation(
        gpu,
        &resolved,
        &tiles,
        &orbit.as_f32_pairs(),
        orbit.escaped_at.is_some(),
        case.max_iterations,
        (n as f32 / 2.0, n as f32 / 2.0),
        &mut field,
    )
    .expect("perturbation renders");
    let gpu_ms = gpu_phases.total_ms();
    let pert_total_ms = pert_start.elapsed().as_secs_f64() * 1e3;

    // Sampled comparison against the arbitrary-precision oracle.
    let mut samples = 0u32;
    let mut matches = 0u32;
    let mut unresolved = 0u32;
    let oracle_start = Instant::now();
    for py in (0..n).step_by(8) {
        for px in (0..n).step_by(8) {
            let c = chi_cpu::big_pixel_center(&viewport, px, py, bits).expect("maps");
            let oracle = chi_cpu::escape_time_big(&c, case.max_iterations);
            let actual = field.get(px, py);
            samples += 1;
            if actual.status == PixelStatus::Unresolved {
                unresolved += 1;
                continue;
            }
            if actual.status == oracle.status && actual.iteration.abs_diff(oracle.iteration) <= 1 {
                matches += 1;
            } else {
                eprintln!(
                    "{}: mismatch at ({px},{py}): pert {:?}@{} vs oracle {:?}@{}",
                    case.name, actual.status, actual.iteration, oracle.status, oracle.iteration
                );
            }
        }
    }
    let oracle_ms = oracle_start.elapsed().as_secs_f64() * 1e3;
    let oracle_per_pixel_ms = oracle_ms / f64::from(samples);
    let projected_full_oracle_ms = oracle_per_pixel_ms * f64::from(n * n);

    let resolved_samples = samples - unresolved;
    eprintln!(
        "{}: {} samples ({} unresolved), {}/{} resolved match; orbit {:.1} ms, \
         gpu {:.1} ms (total {:.1} ms); projected full-frame oracle {:.0} ms",
        case.name,
        samples,
        unresolved,
        matches,
        resolved_samples,
        orbit_ms,
        gpu_ms,
        pert_total_ms,
        projected_full_oracle_ms,
    );

    // Policy: every resolved sample agrees with the oracle; glitches are
    // marked, never silently wrong; and the whole tile is bounded.
    assert_eq!(
        matches, resolved_samples,
        "{}: resolved perturbation pixels must match the oracle",
        case.name
    );
    let unresolved_fraction = field.status_fraction(PixelStatus::Unresolved);
    assert!(
        unresolved_fraction < 0.2,
        "{}: unresolved fraction {unresolved_fraction:.3} too high",
        case.name
    );
    assert_eq!(field.status_fraction(PixelStatus::NumericalFailure), 0.0);

    // Faster than the per-pixel arbitrary-precision baseline: compare
    // orbit+GPU against the projected oracle cost for the same frame.
    assert!(
        orbit_ms + pert_total_ms < projected_full_oracle_ms,
        "{}: perturbation ({:.1} ms) not faster than projected oracle ({:.0} ms)",
        case.name,
        orbit_ms + pert_total_ms,
        projected_full_oracle_ms,
    );
}

#[test]
fn curated_deep_zooms_match_oracle_and_beat_it() {
    let Ok(gpu) = GpuContext::new() else {
        eprintln!("skipping: no GPU adapter available");
        return;
    };
    for case in CASES {
        run_case(&gpu, case);
    }
}

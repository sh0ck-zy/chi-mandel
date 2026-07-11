//! Tolerance policy for the direct f32 GPU path, checked against the
//! CPU f64 oracle on the shallow/moderate fixture suite.
//!
//! Tests skip (with a note) when no GPU adapter is available, so CI
//! without Metal still passes.

use chi_core::Viewport;
use chi_cpu::validate::compare_sampled;
use chi_gpu::GpuContext;

struct Tolerance {
    max_status_mismatch_rate: f64,
    max_iteration_mismatch_rate: f64,
}

fn check_fixture(name: &str, viewport: Viewport, max_iterations: u32, tolerance: Tolerance) {
    let Ok(gpu) = GpuContext::new() else {
        eprintln!("skipping {name}: no GPU adapter available");
        return;
    };
    let resolved = viewport.resolve_f64().expect("fixture resolves");
    let (field, timing) =
        chi_gpu::render_direct_f32(&gpu, &resolved, max_iterations).expect("GPU render succeeds");

    let report = compare_sampled(&field, &resolved, 4);
    eprintln!(
        "{name}: {} samples, status mismatch {:.4}, iter mismatch {:.4}, \
         max smooth err {:.3}, encode {:.2} ms, exec+readback {:.2} ms",
        report.samples,
        report.status_mismatch_rate(),
        report.iteration_mismatch_rate(),
        report.max_smooth_error,
        timing.encode_ms,
        timing.execute_readback_ms,
    );

    assert!(
        report.status_mismatch_rate() <= tolerance.max_status_mismatch_rate,
        "{name}: status mismatch rate {:.4} exceeds tolerance {:.4}",
        report.status_mismatch_rate(),
        tolerance.max_status_mismatch_rate,
    );
    assert!(
        report.iteration_mismatch_rate() <= tolerance.max_iteration_mismatch_rate,
        "{name}: iteration mismatch rate {:.4} exceeds tolerance {:.4}",
        report.iteration_mismatch_rate(),
        tolerance.max_iteration_mismatch_rate,
    );
}

#[test]
fn shallow_full_set_meets_tolerance() {
    check_fixture(
        "full-set-512",
        Viewport::full_set(512, 512),
        500,
        Tolerance {
            max_status_mismatch_rate: 0.02,
            max_iteration_mismatch_rate: 0.05,
        },
    );
}

#[test]
fn moderate_seahorse_meets_tolerance() {
    check_fixture(
        "seahorse-256",
        Viewport {
            center_re: "-0.74364388703715870475".into(),
            center_im: "0.13182590420533251642".into(),
            width: "0.005".into(),
            pixel_width: 256,
            pixel_height: 256,
        },
        2000,
        Tolerance {
            // f32 pixel mapping error grows with zoom; the boundary is
            // dense here, so allow more classification drift.
            max_status_mismatch_rate: 0.08,
            max_iteration_mismatch_rate: 0.15,
        },
    );
}

#[test]
fn gpu_field_has_no_unresolved_or_failed_pixels_on_shallow_view() {
    let Ok(gpu) = GpuContext::new() else {
        eprintln!("skipping: no GPU adapter available");
        return;
    };
    let resolved = Viewport::full_set(256, 256)
        .resolve_f64()
        .expect("resolves");
    let (field, _) = chi_gpu::render_direct_f32(&gpu, &resolved, 300).expect("renders");
    assert_eq!(
        field.status_fraction(chi_core::PixelStatus::Unresolved),
        0.0
    );
    assert_eq!(
        field.status_fraction(chi_core::PixelStatus::NumericalFailure),
        0.0
    );
}

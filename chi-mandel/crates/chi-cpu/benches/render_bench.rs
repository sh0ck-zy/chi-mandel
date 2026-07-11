//! Megapixels/second benchmark for the direct f64 CPU renderer.

use chi_core::Viewport;
use criterion::{criterion_group, criterion_main, Criterion, Throughput};
use std::hint::black_box;

fn bench_render_direct_f64(c: &mut Criterion) {
    let mut group = c.benchmark_group("render_direct_f64");

    for (name, viewport, iters) in [
        ("full_set_256", Viewport::full_set(256, 256), 500),
        (
            "seahorse_256",
            Viewport {
                center_re: "-0.74364388703715870475".into(),
                center_im: "0.13182590420533251642".into(),
                width: "0.005".into(),
                pixel_width: 256,
                pixel_height: 256,
            },
            2000,
        ),
    ] {
        let resolved = viewport.resolve_f64().expect("fixture resolves");
        group.throughput(Throughput::Elements(
            u64::from(resolved.pixel_width) * u64::from(resolved.pixel_height),
        ));
        group.bench_function(name, |b| {
            b.iter(|| black_box(chi_cpu::render_direct_f64(&resolved, iters)));
        });
    }

    group.finish();
}

criterion_group!(benches, bench_render_direct_f64);
criterion_main!(benches);

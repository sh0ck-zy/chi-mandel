//! WP3 gate: colorization must be at least 5x faster than the v0.1
//! sequential implementation at screenshot-scale resolution.

use chi_core::Viewport;
use criterion::{criterion_group, criterion_main, Criterion};
use std::hint::black_box;

fn bench_colorize(c: &mut Criterion) {
    // Screenshot-scale: a retina-resolution frame (~2.4 MP).
    let viewport = Viewport::full_set(1920, 1248)
        .resolve_f64()
        .expect("resolves");
    let field = chi_cpu::render_direct_f64(&viewport, 300);

    let mut group = c.benchmark_group("colorize_2_4mp");

    // v0.1 baseline shape: fresh allocation + sequential palette
    // (colorize_rgb8 remains the sequential reference implementation).
    group.bench_function("sequential_alloc", |b| {
        b.iter(|| black_box(chi_render::colorize_rgb8(black_box(&field))));
    });

    // WP3 path: persistent buffer + parallel rows.
    let mut persistent = Vec::new();
    group.bench_function("parallel_persistent", |b| {
        b.iter(|| {
            let timing = chi_render::colorize_rgba8_into(black_box(&field), &mut persistent);
            black_box(timing);
        });
    });

    group.finish();
}

criterion_group!(benches, bench_colorize);
criterion_main!(benches);

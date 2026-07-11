//! Cost of arbitrary-precision pixel evaluations, per precision tier.
//! This is the expensive work the Ç planner tries to avoid; its price
//! must be measured, not assumed.

use chi_numerics::BigComplex;
use criterion::{criterion_group, criterion_main, Criterion};
use std::hint::black_box;

fn bench_big_escape(c: &mut Criterion) {
    let mut group = c.benchmark_group("escape_time_big");
    // A slow-escaping boundary point: representative of expensive pixels.
    let re = "-0.743643887037158704752191506012";
    let im = "0.131825904205332516425431533983";
    let max_iterations = 5_000;

    for bits in [64u32, 128, 256, 512, 1024] {
        let point = BigComplex::parse(re, im, bits).expect("parses");
        group.bench_function(format!("{bits}_bits"), |b| {
            b.iter(|| black_box(chi_cpu::escape_time_big(&point, max_iterations)));
        });
    }

    // The f64 baseline for the same point, for the cost ratio.
    group.bench_function("f64_baseline", |b| {
        let c64 = chi_numerics::Complex64::new(
            re.parse().expect("f64 parses"),
            im.parse().expect("f64 parses"),
        );
        b.iter(|| black_box(chi_cpu::escape_time(c64, max_iterations)));
    });

    group.finish();
}

criterion_group!(benches, bench_big_escape);
criterion_main!(benches);

//! Golden-buffer regression tests: the scientific output for fixed
//! fixtures must never change silently.
//!
//! The golden hash files are committed. If an intentional algorithm
//! change alters the output, delete the hash file, re-run the tests to
//! regenerate it, and record the change in docs/RESEARCH_LOG.md.

use chi_core::Viewport;
use std::path::PathBuf;

/// FNV-1a over the scientific buffers (statuses, iterations, smooth bits).
fn field_hash(field: &chi_core::ScientificField) -> u64 {
    const OFFSET: u64 = 0xcbf29ce484222325;
    const PRIME: u64 = 0x100000001b3;
    let mut h = OFFSET;
    let mut eat = |byte: u8| {
        h ^= u64::from(byte);
        h = h.wrapping_mul(PRIME);
    };
    for s in &field.statuses {
        eat(*s as u8);
    }
    for i in &field.iterations {
        for b in i.to_le_bytes() {
            eat(b);
        }
    }
    for s in &field.smooth {
        for b in s.to_bits().to_le_bytes() {
            eat(b);
        }
    }
    h
}

fn golden_path(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/golden")
        .join(name)
}

fn check_golden(name: &str, viewport: Viewport, max_iterations: u32) {
    let resolved = viewport.resolve_f64().expect("fixture resolves");
    let field = chi_cpu::render_direct_f64(&resolved, max_iterations);
    let hash = format!("{:016x}", field_hash(&field));

    let path = golden_path(name);
    if path.exists() {
        let expected = std::fs::read_to_string(&path).expect("read golden");
        assert_eq!(
            hash,
            expected.trim(),
            "scientific output changed for {name}; if intentional, delete \
             {path:?}, re-run, and log the change in docs/RESEARCH_LOG.md"
        );
    } else {
        std::fs::write(&path, format!("{hash}\n")).expect("write golden");
        eprintln!("generated new golden hash {path:?} = {hash}");
    }
}

#[test]
fn golden_full_set_128() {
    check_golden(
        "full-set-128x128-500.fnv1a",
        Viewport::full_set(128, 128),
        500,
    );
}

#[test]
fn golden_seahorse_valley_96() {
    let viewport = Viewport {
        center_re: "-0.74364388703715870475".into(),
        center_im: "0.13182590420533251642".into(),
        width: "0.005".into(),
        pixel_width: 96,
        pixel_height: 96,
    };
    check_golden("seahorse-96x96-2000.fnv1a", viewport, 2000);
}

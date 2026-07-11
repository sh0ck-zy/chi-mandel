//! CSV and Markdown export of benchmark results.

use crate::runner::CaseResult;
use std::collections::BTreeMap;
use std::fmt::Write as _;

/// Flatten results to CSV, one row per recorded run.
pub fn to_csv(results: &[CaseResult]) -> String {
    let mut out = String::from(
        "case_id,class,strategy,run,end_to_end_ms,planning_ms,reference_ms,gpu_ms,cpu_big_ms,cpu_ms,validation_ms,\
         pixels,tiles,big_pixel_evals,reference_orbits,fallback_tiles,pixel_repairs,cache_hits,\
         memory_bytes,samples,classification_mismatch_rate,iteration_mismatch_rate,\
         max_smooth_error,unresolved_fraction,failure_fraction\n",
    );
    for result in results {
        for (i, run) in result.runs.iter().enumerate() {
            let _ = writeln!(
                out,
                "{},{},{},{},{:.3},{:.3},{:.3},{:.3},{:.3},{:.3},{:.3},{},{},{},{},{},{},{},{},{},{:.6},{:.6},{:.4},{:.6},{:.6}",
                result.case_id,
                result.class,
                result.strategy,
                i,
                run.timing_ms.end_to_end,
                run.timing_ms.planning,
                run.timing_ms.reference,
                run.timing_ms.gpu,
                run.timing_ms.cpu_big,
                run.timing_ms.cpu,
                run.timing_ms.validation,
                run.work.pixels,
                run.work.tiles,
                run.work.big_precision_pixel_evals,
                run.work.reference_orbits,
                run.work.fallback_tiles,
                run.work.pixel_repairs,
                run.work.cache_hits,
                run.work.estimated_memory_bytes,
                run.quality.sample_count,
                run.quality.classification_mismatch_rate,
                run.quality.iteration_mismatch_rate,
                run.quality.max_smooth_error,
                run.quality.unresolved_fraction,
                run.quality.failure_fraction,
            );
        }
    }
    out
}

/// Human-readable Markdown report grouped by case, with speedups
/// against the CPU f64 baseline where it ran.
pub fn to_markdown(results: &[CaseResult]) -> String {
    let mut out = String::new();
    let _ = writeln!(out, "# Ç-Mandel benchmark report\n");
    if let Some(first) = results.first() {
        let _ = writeln!(
            out,
            "Commit `{}` — {} ({} GB)\n",
            first.commit, first.hardware.device, first.hardware.memory_gb
        );
    }

    let mut by_case: BTreeMap<&str, Vec<&CaseResult>> = BTreeMap::new();
    for result in results {
        by_case.entry(&result.case_id).or_default().push(result);
    }

    for (case_id, case_results) in by_case {
        let Some(first) = case_results.first() else {
            continue;
        };
        let _ = writeln!(
            out,
            "## {case_id} ({}) — {}x{} @ {} iterations\n",
            first.class, first.pixel_width, first.pixel_height, first.max_iterations
        );
        let baseline = case_results
            .iter()
            .find(|r| r.strategy == "cpu_f64")
            .map(|r| r.median_end_to_end_ms);

        let _ = writeln!(
            out,
            "| strategy | median ms | speedup vs cpu_f64 | big evals | ref orbits | fallbacks | unresolved | mismatch |",
        );
        let _ = writeln!(out, "|---|---|---|---|---|---|---|---|");
        for result in &case_results {
            let median_run = result
                .runs
                .iter()
                .min_by(|a, b| {
                    (a.timing_ms.end_to_end - result.median_end_to_end_ms)
                        .abs()
                        .partial_cmp(&(b.timing_ms.end_to_end - result.median_end_to_end_ms).abs())
                        .unwrap_or(std::cmp::Ordering::Equal)
                })
                .expect("nonempty runs");
            let speedup = baseline
                .map(|b| format!("{:.2}x", b / result.median_end_to_end_ms))
                .unwrap_or_else(|| "-".to_owned());
            let _ = writeln!(
                out,
                "| {} | {:.1} | {} | {} | {} | {} | {:.4} | {:.4} |",
                result.strategy,
                result.median_end_to_end_ms,
                speedup,
                median_run.work.big_precision_pixel_evals,
                median_run.work.reference_orbits,
                median_run.work.fallback_tiles,
                median_run.quality.unresolved_fraction,
                median_run.quality.classification_mismatch_rate,
            );
        }
        let _ = writeln!(out);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::runner::{Hardware, QualityMetrics, RunRecord, TimingMs, WorkCounters};

    fn dummy_result(strategy: &str, median: f64) -> CaseResult {
        CaseResult {
            case_id: "case-1".into(),
            class: "full_set".into(),
            strategy: strategy.into(),
            commit: "abc1234".into(),
            hardware: Hardware {
                device: "Test GPU".into(),
                memory_gb: 24,
            },
            pixel_width: 64,
            pixel_height: 64,
            max_iterations: 100,
            median_end_to_end_ms: median,
            runs: vec![RunRecord {
                timing_ms: TimingMs {
                    end_to_end: median,
                    ..Default::default()
                },
                work: WorkCounters::default(),
                quality: QualityMetrics::default(),
            }],
        }
    }

    #[test]
    fn csv_has_one_row_per_run_plus_header() {
        let results = vec![
            dummy_result("cpu_f64", 10.0),
            dummy_result("chi_rules_v1", 5.0),
        ];
        let csv = to_csv(&results);
        assert_eq!(csv.lines().count(), 3);
        assert!(csv.starts_with("case_id,"));
    }

    #[test]
    fn markdown_reports_speedup_vs_baseline() {
        let results = vec![
            dummy_result("cpu_f64", 10.0),
            dummy_result("chi_rules_v1", 5.0),
        ];
        let md = to_markdown(&results);
        assert!(md.contains("2.00x"), "report:\n{md}");
        assert!(md.contains("## case-1"));
    }
}

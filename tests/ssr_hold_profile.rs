//! SSR hold (LN) wall-time + precision gate.
//!
//! Default: precision vs #7-head reference (abs error ≤ 0.005 on SR and 6 components).
//! Manual P95: `cargo test --release --test ssr_hold_profile -- --ignored --nocapture`

use std::time::Instant;

use rust_sr_calculator::cross_matrix::CrossMatrixProvider;
use rust_sr_calculator::sr::{SrConfig, SrOutput, SRCalculator, COMPONENT_COUNT};

const ABS_EPS: f64 = 0.005;
const RUNS: usize = 48;
const WARMUP: usize = 4;

/// Reference outputs captured on PR #7 head (`d589dcb`) before the hold-LN speedups, same synth fixtures.
const REF_4K_HOLD0: (f64, [f64; COMPONENT_COUNT]) =
    (4.019114610319_f64, [2.59, 4.02, 2.93, 0.0, 0.0, 0.0]);
const REF_4K_HOLD05: (f64, [f64; COMPONENT_COUNT]) =
    (9.508508274447_f64, [1.5, 3.09, 3.25, 9.51, 5.7, 7.06]);
const REF_7K_HOLD0: (f64, [f64; COMPONENT_COUNT]) =
    (3.922513298537_f64, [3.92, 2.41, 3.05, 0.0, 0.0, 0.0]);
const REF_7K_HOLD05: (f64, [f64; COMPONENT_COUNT]) =
    (9.201616069056_f64, [2.33, 1.79, 3.34, 9.2, 5.46, 5.94]);

fn synth_notes(keys: usize, hold: f64) -> Vec<(i32, i32, i32)> {
    let mut notes = Vec::new();
    let mut time = 0.0_f64;
    let mut seed = 17_i32;
    for row in 0..3000 {
        seed = seed.wrapping_mul(1103515245).wrapping_add(12345);
        let size = 1 + (seed >> 16).unsigned_abs() as usize % keys.min(3);
        for _ in 0..size {
            seed = seed.wrapping_mul(1103515245).wrapping_add(12345);
            let col = (seed >> 16).unsigned_abs() as usize % keys;
            let is_hold = (seed & 7) < (hold * 8.0) as i32;
            let end = if is_hold {
                time + 200.0 + ((seed >> 8).unsigned_abs() as f64 % 900.0)
            } else {
                time
            };
            let head = time.round() as i32;
            let tail = if is_hold { end.round() as i32 } else { -1 };
            notes.push((col as i32, head, tail));
        }
        time += 100.0 + (row % 5) as f64 * 25.0;
    }
    notes
}

fn run_ssr(keys: usize, hold: f64) -> SrOutput {
    let notes = synth_notes(keys, hold);
    let cross = CrossMatrixProvider::get_matrix(keys as i32).expect("cross matrix");
    SRCalculator::calculate_with_components(
        &notes,
        keys as i32,
        8.0,
        cross,
        SrConfig::EZ_DEFAULT,
    )
    .expect("ssr")
}

fn assert_within(label: &str, got: SrOutput, (ref_sr, ref_comp): (f64, [f64; COMPONENT_COUNT])) {
    let sr_err = (got.sr - ref_sr).abs();
    assert!(
        sr_err <= ABS_EPS,
        "{label} SR abs error {sr_err} > {ABS_EPS} (got {:.12} ref {:.12})",
        got.sr,
        ref_sr
    );
    for i in 0..COMPONENT_COUNT {
        let err = (got.components[i] - ref_comp[i]).abs();
        assert!(
            err <= ABS_EPS,
            "{label} component[{i}] abs error {err} > {ABS_EPS} (got {} ref {})",
            got.components[i],
            ref_comp[i]
        );
    }
}

fn percentile(sorted_ms: &[f64], p: f64) -> f64 {
    if sorted_ms.is_empty() {
        return 0.0;
    }
    let idx = ((p / 100.0) * (sorted_ms.len() as f64 - 1.0)).round() as usize;
    sorted_ms[idx.min(sorted_ms.len() - 1)]
}

fn measure(keys: usize, hold: f64) -> (f64, f64, f64, SrOutput) {
    let notes = synth_notes(keys, hold);
    let cross = CrossMatrixProvider::get_matrix(keys as i32).expect("cross matrix");
    for _ in 0..WARMUP {
        let _ = SRCalculator::calculate_with_components(
            &notes,
            keys as i32,
            8.0,
            cross,
            SrConfig::EZ_DEFAULT,
        )
        .unwrap();
    }

    let mut samples = Vec::with_capacity(RUNS);
    let mut last = None;
    for _ in 0..RUNS {
        let t0 = Instant::now();
        let out = SRCalculator::calculate_with_components(
            &notes,
            keys as i32,
            8.0,
            cross,
            SrConfig::EZ_DEFAULT,
        )
        .unwrap();
        samples.push(t0.elapsed().as_secs_f64() * 1000.0);
        last = Some(out);
    }
    samples.sort_by(|a, b| a.total_cmp(b));
    let median = percentile(&samples, 50.0);
    let p95 = percentile(&samples, 95.0);
    let mean = samples.iter().sum::<f64>() / samples.len() as f64;
    (median, p95, mean, last.unwrap())
}

#[test]
fn ssr_hold_fixtures_match_reference_within_0_005() {
    assert_within("4K hold=0", run_ssr(4, 0.0), REF_4K_HOLD0);
    assert_within("4K hold=0.5", run_ssr(4, 0.5), REF_4K_HOLD05);
    assert_within("7K hold=0", run_ssr(7, 0.0), REF_7K_HOLD0);
    assert_within("7K hold=0.5", run_ssr(7, 0.5), REF_7K_HOLD05);
}

#[test]
#[ignore = "manual SSR hold P95 profile"]
fn profile_ssr_hold_p95() {
    for &(keys, hold, label) in &[
        (4usize, 0.0, "4K hold=0"),
        (4, 0.5, "4K hold=0.5"),
        (7, 0.0, "7K hold=0"),
        (7, 0.5, "7K hold=0.5"),
    ] {
        let (median, p95, mean, out) = measure(keys, hold);
        eprintln!(
            "P95|{label}|median_ms={median:.3}|p95_ms={p95:.3}|mean_ms={mean:.3}|sr={:.12}|comp={:?}",
            out.sr, out.components
        );
    }
}

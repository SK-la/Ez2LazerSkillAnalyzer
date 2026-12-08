//! SSR hold (LN) wall-time + precision gate.
//!
//! Owner-directed single-pass finalise (no 6× per-component `finalise_difficulty`):
//! - `sr` must match tip `5901ad3` within [`ABS_EPS`].
//! - Components use power-mean-share semantics; fused goldens catch regressions of that path.
//! - Tip (legacy 6-sort) component drift is intentional and asserted ≤ [`TIP_COMP_DRIFT_MAX`].
//!
//! Manual P95: `cargo test --release --test ssr_hold_profile -- --ignored --nocapture`

use std::time::Instant;

use rust_sr_calculator::cross_matrix::CrossMatrixProvider;
use rust_sr_calculator::sr::{SrConfig, SrOutput, SRCalculator, COMPONENT_COUNT};

const ABS_EPS: f64 = 0.005;
/// Max abs drift vs tip `5901ad3` 6-sort radar after the intentional single-pass redesign.
/// Measured worst on these fixtures is 0.15 (4K hold=0.5 Anchor); keep a one-cent headroom.
const TIP_COMP_DRIFT_MAX: f64 = 0.16;
const RUNS: usize = 48;
const WARMUP: usize = 4;

/// Tip `5901ad3` outputs (legacy 6× component finalise).
const TIP_4K_HOLD0: (f64, [f64; COMPONENT_COUNT]) =
    (4.019114610319_f64, [2.59, 4.02, 2.93, 0.0, 0.0, 0.0]);
const TIP_4K_HOLD05: (f64, [f64; COMPONENT_COUNT]) =
    (9.508508274447_f64, [1.5, 3.09, 3.25, 9.51, 5.7, 7.06]);
const TIP_7K_HOLD0: (f64, [f64; COMPONENT_COUNT]) =
    (3.922513298537_f64, [3.92, 2.41, 3.05, 0.0, 0.0, 0.0]);
const TIP_7K_HOLD05: (f64, [f64; COMPONENT_COUNT]) =
    (9.201616069056_f64, [2.33, 1.79, 3.34, 9.2, 5.46, 5.94]);

/// Single-pass fused component goldens (power-mean share of total SR, then normalise).
const FUSED_4K_HOLD0: [f64; COMPONENT_COUNT] = [2.61, 4.02, 2.98, 0.0, 0.0, 0.0];
const FUSED_4K_HOLD05: [f64; COMPONENT_COUNT] = [1.49, 3.09, 3.27, 9.51, 5.75, 6.91];
const FUSED_7K_HOLD0: [f64; COMPONENT_COUNT] = [3.92, 2.45, 3.04, 0.0, 0.0, 0.0];
const FUSED_7K_HOLD05: [f64; COMPONENT_COUNT] = [2.3, 1.88, 3.34, 9.2, 5.5, 5.84];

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

fn max_abs_diff(a: &[f64], b: &[f64]) -> f64 {
    a.iter()
        .zip(b.iter())
        .map(|(x, y)| (x - y).abs())
        .fold(0.0_f64, f64::max)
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
fn ssr_hold_single_pass_precision_gates() {
    let cases = [
        ("4K hold=0", run_ssr(4, 0.0), TIP_4K_HOLD0, FUSED_4K_HOLD0),
        ("4K hold=0.5", run_ssr(4, 0.5), TIP_4K_HOLD05, FUSED_4K_HOLD05),
        ("7K hold=0", run_ssr(7, 0.0), TIP_7K_HOLD0, FUSED_7K_HOLD0),
        ("7K hold=0.5", run_ssr(7, 0.5), TIP_7K_HOLD05, FUSED_7K_HOLD05),
    ];

    let mut worst_tip_comp = 0.0_f64;
    for (label, got, (tip_sr, tip_comp), fused_comp) in cases {
        let sr_err = (got.sr - tip_sr).abs();
        let fused_err = max_abs_diff(&got.components, &fused_comp);
        let tip_comp_err = max_abs_diff(&got.components, &tip_comp);
        worst_tip_comp = worst_tip_comp.max(tip_comp_err);
        eprintln!(
            "PREC|{label}|sr_err={sr_err:.6}|fused_comp_err={fused_err:.6}|tip_comp_err={tip_comp_err:.6}|got={:?}|fused={fused_comp:?}|tip={tip_comp:?}",
            got.components
        );
        assert!(
            sr_err <= ABS_EPS,
            "{label} SR abs error {sr_err} > {ABS_EPS} vs tip 5901ad3"
        );
        assert!(
            fused_err <= ABS_EPS,
            "{label} fused component regression {fused_err} > {ABS_EPS}"
        );
        // Intentional: single-pass power-mean radar ≠ tip 6-sort finalise within ABS_EPS.
        assert!(
            tip_comp_err <= TIP_COMP_DRIFT_MAX,
            "{label} tip component drift {tip_comp_err} > intentional max {TIP_COMP_DRIFT_MAX}"
        );
    }
    eprintln!(
        "PREC|tip_component_drift_max={worst_tip_comp:.6} (intentional single-pass; gate ≤ {TIP_COMP_DRIFT_MAX})"
    );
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

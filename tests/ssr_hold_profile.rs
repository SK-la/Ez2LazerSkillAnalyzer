//! SSR skill-first regression and hold (LN) wall-time probe.
//!
//! The semantic change is deliberate: six feature-domain skills now aggregate into performance before SR.
//! Preview.4 SR values are logged only as delta context; they are not a rejection gate.
//!
//! Manual P95: `cargo test --release --test ssr_hold_profile -- --ignored --nocapture`

use std::time::Instant;

use rust_sr_calculator::cross_matrix::CrossMatrixProvider;
use rust_sr_calculator::sr::{SKILL_COUNT, SRCalculator, SrConfig, SrOutput};

const RUNS: usize = 48;
const WARMUP: usize = 4;

/// Preview.4 star ratings for the same synthetic chart generator; informational only after skill-first redesign.
const PREVIEW4_SR: [f64; 4] = [
    4.019114610319,
    9.508508274447,
    3.922513298537,
    9.201616069056,
];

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
    SRCalculator::calculate_with_skills(&notes, keys as i32, 8.0, cross, SrConfig::EZ_DEFAULT)
        .expect("ssr")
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
        let _ = SRCalculator::calculate_with_skills(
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
        let out = SRCalculator::calculate_with_skills(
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
fn ssr_skill_first_outputs_are_finite_and_deterministic() {
    let cases = [
        ("4K hold=0", 4usize, 0.0),
        ("4K hold=0.5", 4, 0.5),
        ("7K hold=0", 7, 0.0),
        ("7K hold=0.5", 7, 0.5),
    ];

    for (index, (label, keys, hold)) in cases.into_iter().enumerate() {
        let got = run_ssr(keys, hold);
        let repeated = run_ssr(keys, hold);
        assert!(got.sr.is_finite() && got.sr > 0.0, "{label} SR is invalid");
        assert_eq!(got.skills().len(), SKILL_COUNT);
        assert_eq!(got.sr.to_bits(), repeated.sr.to_bits());
        for (axis, (&skill, &repeat_skill)) in
            got.skills().iter().zip(repeated.skills()).enumerate()
        {
            assert!(
                skill.is_finite() && skill >= 0.0,
                "{label} skill {axis} is invalid: {skill}"
            );
            assert_eq!(skill.to_bits(), repeat_skill.to_bits());
        }
        eprintln!(
            "SKILL|{label}|sr={:.6}|preview4_delta={:.6}|skills={:?}",
            got.sr,
            got.sr - PREVIEW4_SR[index],
            got.skills()
        );
    }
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
            "P95|{label}|median_ms={median:.3}|p95_ms={p95:.3}|mean_ms={mean:.3}|sr={:.12}|skills={:?}",
            out.sr,
            out.skills()
        );
    }
}

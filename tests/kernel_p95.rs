//! Kernel P95 probe (typed inputs, no .osu encode). Not a published API.
//! cargo test --release --test kernel_p95 -- --ignored --nocapture

use std::path::PathBuf;
use std::time::Instant;

use rust_sr_calculator::chart_system::{analyze_chart_system, ChartSystemId};
use rust_sr_calculator::cross_matrix::CrossMatrixProvider;
use rust_sr_calculator::csi_features::{EzChartFeatureExtractor, EzManiaChartInput};
use rust_sr_calculator::csi_patterns::EzPatternAnalyzer;
use rust_sr_calculator::key_patterns::EzKeyPatternUnit;
use rust_sr_calculator::mania::ManiaNote;
use rust_sr_calculator::mina::MinaEngine;
use rust_sr_calculator::ppp_mania::EzPPPMania;
use rust_sr_calculator::sr::{SrConfig, SRCalculator};

const WARMUP: usize = 5;
const RUNS: usize = 120;

#[test]
#[ignore = "manual perf probe"]
fn report_kernel_p95() {
    let path = std::env::var("EZ_KERNEL_P95_OUT").unwrap_or_else(|_| {
        PathBuf::from(std::env::temp_dir())
            .join("ez-rust-kernel-p95.tsv")
            .to_string_lossy()
            .into_owned()
    });
    let mut out = String::from("side\tsystem\tfixture\tmedian_ms\tp95_ms\n");
    for &(keys, hold) in &[(4usize, 0.0), (4, 0.5), (7, 0.0), (7, 0.5)] {
        let fixture = format!("{keys}K hold={hold}");
        let notes = synth_notes(keys, hold);
        let timing_points = vec![(0.0, 500.0), (60_000.0, 400.0), (120_000.0, 375.0)];
        let total_length_ms = notes
            .iter()
            .map(|n| n.end_time_ms)
            .fold(0.0_f64, f64::max);
        let chart = EzManiaChartInput {
            key_count: keys,
            bpm: 150.0,
            total_length_ms,
            notes: &notes,
            timing_points: &timing_points,
        };

        let engine = MinaEngine::shared().unwrap();
        let rows = rust_sr_calculator::mina::convert_rows(&notes);
        let _ = engine.calculate_chart_raw(&rows, keys, 1.0).unwrap();
        let (med, p95) = measure(WARMUP, RUNS, || {
            let _ = engine.calculate_chart_raw(&rows, keys, 1.0).unwrap();
        });
        record(&mut out, "rust", "Mina", &fixture, med, p95);

        let cross = CrossMatrixProvider::get_matrix(keys as i32).unwrap();
        let sr_notes: Vec<(i32, i32, i32)> = notes
            .iter()
            .map(|n| {
                let head = n.start_time_ms.round() as i32;
                let tail = if n.end_time_ms > n.start_time_ms {
                    n.end_time_ms.round() as i32
                } else {
                    -1
                };
                (n.column as i32, head, tail)
            })
            .collect();
        let _ = SRCalculator::calculate_with_components(
            &sr_notes,
            keys as i32,
            8.0,
            cross,
            SrConfig::EZ_DEFAULT,
        )
        .unwrap();
        let (med, p95) = measure(WARMUP, RUNS, || {
            let _ = SRCalculator::calculate_with_components(
                &sr_notes,
                keys as i32,
                8.0,
                cross,
                SrConfig::EZ_DEFAULT,
            )
            .unwrap();
        });
        record(&mut out, "rust", "SSR", &fixture, med, p95);

        let _ = EzKeyPatternUnit::compute(chart);
        let (med, p95) = measure(WARMUP, RUNS, || {
            let _ = EzKeyPatternUnit::compute(chart);
        });
        record(&mut out, "rust", "KeyPattern", &fixture, med, p95);

        let _ = EzChartFeatureExtractor::extract(chart, 1.0).unwrap();
        let _ = EzPatternAnalyzer::analyze(chart, 1.0);
        let (med, p95) = measure(WARMUP, RUNS, || {
            let _ = EzChartFeatureExtractor::extract(chart, 1.0).unwrap();
            let _ = EzPatternAnalyzer::analyze(chart, 1.0);
        });
        record(&mut out, "rust", "CSI-core", &fixture, med, p95);

        let _ = EzPPPMania::calculate(&notes, 1.0);
        let (med, p95) = measure(WARMUP, RUNS, || {
            let _ = EzPPPMania::calculate(&notes, 1.0);
        });
        record(&mut out, "rust", "PPP", &fixture, med, p95);

        // Pack path including .osu parse for reference only.
        let bytes = synth_osu(keys, hold);
        let _ = analyze_chart_system(&bytes, ChartSystemId::Mina, 1.0, None).unwrap();
        let (med, p95) = measure(WARMUP, RUNS, || {
            let _ = analyze_chart_system(&bytes, ChartSystemId::Mina, 1.0, None).unwrap();
        });
        record(&mut out, "rust", "MinaPack", &fixture, med, p95);
    }
    std::fs::write(path, &out).unwrap();
    eprintln!("{out}");
}

fn record(out: &mut String, side: &str, system: &str, fixture: &str, med: f64, p95: f64) {
    let line = format!("{side}\t{system}\t{fixture}\t{med:.3}\t{p95:.3}\n");
    eprint!("KERNEL|{side}|{system}|{fixture}|med={med:.3}|p95={p95:.3}\n");
    out.push_str(&line);
}

fn measure(warmup: usize, runs: usize, mut body: impl FnMut()) -> (f64, f64) {
    for _ in 0..warmup {
        body();
    }
    let mut samples = Vec::with_capacity(runs);
    for _ in 0..runs {
        let start = Instant::now();
        body();
        samples.push(start.elapsed().as_secs_f64() * 1000.0);
    }
    samples.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let median = if runs % 2 == 1 {
        samples[runs / 2]
    } else {
        (samples[runs / 2 - 1] + samples[runs / 2]) / 2.0
    };
    let p95_index = ((runs as f64 * 0.95).ceil() as usize).saturating_sub(1).min(runs - 1);
    (median, samples[p95_index])
}

fn synth_notes(key_count: usize, hold_ratio: f64) -> Vec<ManiaNote> {
    let mut notes = Vec::new();
    let mut time = 0.0_f64;
    let mut seed = 17_i32;
    for row in 0..3000 {
        seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12_345);
        let size = 1 + ((seed >> 16).unsigned_abs() as usize % key_count.min(3));
        for _ in 0..size {
            seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12_345);
            let column = (seed >> 16).unsigned_abs() as usize % key_count;
            let is_hold = (seed & 7) < (hold_ratio * 8.0) as i32;
            let end = if is_hold {
                time + 200.0 + ((seed >> 8).unsigned_abs() % 900) as f64
            } else {
                time
            };
            notes.push(ManiaNote {
                start_time_ms: time,
                end_time_ms: end,
                column,
            });
        }
        time += 100.0 + (row % 5) as f64 * 25.0;
    }
    notes
}

fn synth_osu(key_count: usize, hold_ratio: f64) -> Vec<u8> {
    let notes = synth_notes(key_count, hold_ratio);
    let mut text = String::with_capacity(256 + notes.len() * 40);
    text.push_str("osu file format v14\n[General]\nMode:3\n[Difficulty]\nCircleSize:");
    text.push_str(&key_count.to_string());
    text.push_str(
        "\n[TimingPoints]\n0,500,4,1,0,100,1,0\n60000,400,4,1,0,100,1,0\n120000,375,4,1,0,100,1,0\n[HitObjects]\n",
    );
    for note in &notes {
        let x = ((note.column as f64 + 0.5) * 512.0 / key_count as f64).round() as i32;
        if note.end_time_ms > note.start_time_ms {
            text.push_str(&format!(
                "{x},192,{:.3},128,0,{:.3}:0:0:0:0:\n",
                note.start_time_ms, note.end_time_ms
            ));
        } else {
            text.push_str(&format!("{x},192,{:.3},1,0\n", note.start_time_ms));
        }
    }
    text.into_bytes()
}

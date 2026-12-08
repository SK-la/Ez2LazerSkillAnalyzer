use rust_sr_calculator::SRAPI;
use rust_sr_calculator::parser::OsuParser;
use rust_sr_calculator::sr::{SRCalculator, SrConfig};
use std::hint::black_box;
use std::path::Path;
use std::time::Instant;

const WARMUP_RUNS: usize = 8;
const SAMPLES: usize = 40;

fn measure(mut calculate: impl FnMut() -> f64, runs_per_sample: usize) -> (f64, f64, f64) {
    for _ in 0..WARMUP_RUNS {
        black_box(calculate());
    }

    let mut samples = Vec::with_capacity(SAMPLES);
    for _ in 0..SAMPLES {
        let start = Instant::now();
        let mut checksum = 0.0;
        for _ in 0..runs_per_sample {
            checksum += black_box(calculate());
        }
        black_box(checksum);
        samples.push(start.elapsed().as_secs_f64() * 1_000_000.0 / runs_per_sample as f64);
    }

    samples.sort_by(f64::total_cmp);
    let median = (samples[SAMPLES / 2 - 1] + samples[SAMPLES / 2]) / 2.0;
    let p95 = samples[(SAMPLES - 1) * 95 / 100];
    let mean = samples.iter().sum::<f64>() / SAMPLES as f64;

    (median, p95, mean)
}

fn main() {
    println!(
        "case,keys,notes,ln_notes,runs_per_sample,core_sr,file_sr,core_median_us,core_p95_us,core_mean_us,file_median_us,file_p95_us,file_mean_us"
    );

    for input in std::env::args_os().skip(1) {
        let path = Path::new(&input);
        let path_text = path.to_string_lossy();
        let mut parser = OsuParser::new(&path_text);
        parser.process().expect("failed to parse beatmap");
        let parsed = parser.get_parsed_data();
        let label = path.file_name().unwrap_or_default().to_string_lossy();
        let ln_count = parsed
            .note_types
            .iter()
            .filter(|&&note_type| note_type == 128)
            .count();
        let runs_per_sample = match parsed.columns.len() {
            0..=1_000 => 25,
            1_001..=5_000 => 10,
            5_001..=10_000 => 5,
            _ => 2,
        };
        let sr =
            SRCalculator::calculate_sr_from_parsed_data_with_config(&parsed, SrConfig::EZ_DEFAULT)
                .expect("SSR core failed");
        let file_sr = SRAPI::calculate_sr(&path_text).expect("file-path SSR failed");
        let core_timing = measure(
            || {
                SRCalculator::calculate_sr_from_parsed_data_with_config(
                    &parsed,
                    SrConfig::EZ_DEFAULT,
                )
                .expect("SSR core failed")
            },
            runs_per_sample,
        );
        let file_timing = measure(
            || SRAPI::calculate_sr(&path_text).expect("file-path SSR failed"),
            runs_per_sample,
        );

        println!(
            "{label},{},{},{ln_count},{runs_per_sample},{sr:.6},{file_sr:.6},{:.3},{:.3},{:.3},{:.3},{:.3},{:.3}",
            parsed.column_count,
            parsed.columns.len(),
            core_timing.0,
            core_timing.1,
            core_timing.2,
            file_timing.0,
            file_timing.1,
            file_timing.2
        );
    }
}

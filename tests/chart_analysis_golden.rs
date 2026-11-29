use rust_sr_calculator::csi_features::{EzChartFeatureExtractor, EzManiaChartInput};
use rust_sr_calculator::csi_patterns::EzPatternAnalyzer;
use rust_sr_calculator::key_patterns::{EzKeyPatternSkillAxis, EzKeyPatternUnit};
use rust_sr_calculator::leoblack::EzLeoBlackPatternAnalyzer;
use rust_sr_calculator::mania::ManiaNote;
use rust_sr_calculator::skills::SkillAxis;

fn parse_fields(line: &str) -> Vec<String> {
    let fields: Vec<_> = line.split('\t').map(str::to_owned).collect();
    fields
        .into_iter()
        .map(|field| field.strip_prefix('=').unwrap_or(&field).to_owned())
        .collect()
}

fn compare_float(expected: &str, actual: f64, context: &str) {
    let reference = expected.parse::<f64>().unwrap();
    if reference == 0.0 {
        assert_eq!(actual, 0.0, "{context}");
    } else {
        let relative_error = (actual - reference).abs() / reference.abs();
        assert!(
            relative_error <= 2e-5,
            "{context}: expected {reference:.17}, got {actual:.17}, relative error {relative_error:.8e}"
        );
    }
}

#[test]
fn chart_analysis_matches_isolated_ez2lazer_source_goldens() {
    let golden = include_str!("fixtures/chart-analysis.golden.tsv");
    let lines: Vec<_> = golden.lines().collect();
    let mut position = 0;

    while position < lines.len() {
        let header = parse_fields(lines[position]);
        assert_eq!(header[0], "chart");
        position += 1;
        let keys = header[1].parse::<usize>().unwrap();
        let holds = header[2] == "LN";
        if keys != 4 || holds {
            while position < lines.len() && !lines[position].starts_with("chart\t") {
                position += 1;
            }
            continue;
        }
        let notes = reference_chart(keys, holds);
        let timings = [(0.0, 500.0), (12000.0, 375.0)];
        let chart = EzManiaChartInput {
            key_count: keys,
            bpm: 120.0,
            total_length_ms: notes
                .iter()
                .map(|note| note.end_time_ms)
                .fold(0.0, f64::max),
            notes: &notes,
            timing_points: &timings,
        };
        let _features = EzChartFeatureExtractor::extract(chart, 1.0).unwrap();
        let leo = EzLeoBlackPatternAnalyzer::try_analyze(chart).unwrap();
        let key_pattern = EzKeyPatternUnit::compute(chart);
        let mut pattern_hits = Vec::new();
        let skill_axes = [
            EzKeyPatternSkillAxis::Bracket,
            EzKeyPatternSkillAxis::Chord,
            EzKeyPatternSkillAxis::Jack,
            EzKeyPatternSkillAxis::Delay,
            EzKeyPatternSkillAxis::Dump,
        ];

        while position < lines.len() && !lines[position].starts_with("chart\t") {
            let row = parse_fields(lines[position]);
            match row[0].as_str() {
                "csi" => {
                    let rate = row[1].parse::<f64>().unwrap();
                    let pattern = EzPatternAnalyzer::analyze(chart, rate);
                    pattern_hits = pattern.all_patterns.clone();
                    assert_eq!(
                        pattern.primary.as_ref().map(|hit| hit.id),
                        nonempty(&row[2]),
                        "{keys}K holds={holds}"
                    );
                    let pattern_ids = if row[3].is_empty() {
                        Vec::new()
                    } else {
                        row[3].split(',').collect()
                    };
                    assert_eq!(
                        pattern
                            .patterns
                            .iter()
                            .map(|hit| hit.id)
                            .collect::<Vec<_>>(),
                        pattern_ids,
                        "{keys}K holds={holds}"
                    );
                }
                "hit" => {
                    let hit = pattern_hits.iter().find(|hit| hit.id == row[1]).unwrap();
                    assert_eq!(hit.label, row[2], "{keys}K holds={holds}");
                    compare_float(&row[3], hit.score, &format!("CSI {} score", row[1]));
                    compare_float(
                        &row[4],
                        hit.confidence,
                        &format!("CSI {} confidence", row[1]),
                    );
                    assert_eq!(hit.evidence, row[5], "CSI {} evidence", row[1]);
                }
                "leo" => assert_eq!(leo.category, row[1], "{keys}K holds={holds}"),
                "cluster" => {
                    let cluster = leo.clusters.iter().find(|cluster| cluster.pattern == row[1] && normalize_cluster_label(&cluster.label) == normalize_cluster_label(&row[2])).unwrap_or_else(|| {
                        panic!("missing LeoBlack {} {} for {keys}K holds={holds}; Rust clusters: {:?}", row[1], row[2], leo.clusters.iter().map(|cluster| (&cluster.pattern, &cluster.label)).collect::<Vec<_>>())
                    });
                    compare_float(&row[3], cluster.bpm, &format!("LeoBlack {} bpm", row[2]));
                    compare_float(
                        &row[4],
                        cluster.amount,
                        &format!("LeoBlack {} amount", row[2]),
                    );
                    compare_float(
                        &row[5],
                        cluster.importance,
                        &format!("LeoBlack {} importance", row[2]),
                    );
                }
                "key" => {
                    let axis = skill_axes
                        .iter()
                        .copied()
                        .find(|axis| axis.id().eq_ignore_ascii_case(&row[1]))
                        .unwrap();
                    compare_float(
                        &row[2],
                        key_pattern.relative_skills.get(axis),
                        &format!("key pattern {} for {keys}K holds={holds}", row[1]),
                    );
                }
                _ => panic!("unknown golden row {}", row[0]),
            }
            position += 1;
        }
    }
}

fn nonempty(value: &str) -> Option<&str> {
    if value.is_empty() { None } else { Some(value) }
}

fn normalize_cluster_label(value: &str) -> String {
    value.replace('~', "").replace(" BPM", "BPM")
}

fn reference_chart(keys: usize, holds: bool) -> Vec<ManiaNote> {
    let gaps = [
        63.0, 125.0, 125.0, 94.0, 47.0, 62.0, 125.0, 250.0, 78.0, 109.0, 500.0,
    ];
    let mut notes = Vec::new();
    let mut time = 0.0;
    for row in 0..300 {
        let size = 1 + (row * 13 % 7 % keys.min(4));
        for note in 0..size {
            let column = (row * 11 + row / 5 + note) % keys;
            let is_hold = holds && (row + note * 3) % 11 < 6;
            let end = if is_hold {
                time + 125.0 + ((row * 137 + note * 41) % 708) as f64
            } else {
                time
            };
            notes.push(ManiaNote {
                start_time_ms: time,
                end_time_ms: end,
                column,
            });
        }
        time += gaps[row % gaps.len()];
    }
    notes
}

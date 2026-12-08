use crate::cross_matrix::CrossMatrixProvider;
use crate::parser::ParsedData;

#[derive(Clone, Copy, PartialEq)]
enum SmoothMode {
    Sum,
    Average,
}

const SKILL_PERFORMANCE_EXPONENT: f64 = 1.5;
const SKILL_PERFORMANCE_SCALE: f64 = 1.203;
const LONG_NOTE_PERFORMANCE_SCALE: f64 = 0.25;
const JACK_SKILL_FACTOR: f64 = 0.146_578_551_296_125;
const BURST_SKILL_FACTOR: f64 = 0.153_657_790_753_971;
const SKILL_HISTOGRAM_INITIAL_BUCKET_WIDTH: f64 = 0.001;
const SKILL_HISTOGRAM_INITIAL_BUCKETS: usize = 8_192;
const SKILL_HISTOGRAM_MAX_BUCKETS: usize = 65_536;
const SKILL_HISTOGRAM_MIN_CORNERS: usize = 4_096;

/// Number of independent ratings, in Bracket, Jack, Burst, LN Hold, LN Release, Anchor order.
pub const SKILL_COUNT: usize = 6;

/// Legacy count name retained for the fixed-layout SR ABI.
pub const COMPONENT_COUNT: usize = SKILL_COUNT;

/// Tunables the host owns. Ez passes its own values so the rating matches the C# reference; the legacy
/// file-path entry keeps the defaults this port started with.
#[derive(Clone, Copy)]
pub struct SrConfig {
    pub rescale_threshold: f64,
    pub ln_multiplier: f64,
}

impl SrConfig {
    /// The values Ez2Lazer produces and persists (C# `RescaleHighThreshold` / `LnIntegralMultiplier`).
    pub const EZ_DEFAULT: SrConfig = SrConfig {
        rescale_threshold: 8.0,
        ln_multiplier: 5.5,
    };

    /// The original defaults of this port, kept for the file-path entry so its behaviour does not change.
    pub const LEGACY_DEFAULT: SrConfig = SrConfig {
        rescale_threshold: 9.0,
        ln_multiplier: 6.0,
    };
}

#[derive(Clone, Copy)]
pub struct SrOutput {
    pub sr: f64,
    /// Legacy field name for the independent ratings returned by [`Self::skills`].
    pub components: [f64; COMPONENT_COUNT],
}

impl SrOutput {
    /// Independent skill ratings in canonical SSR axis order.
    pub fn skills(&self) -> &[f64; SKILL_COUNT] {
        &self.components
    }
}

pub struct SRCalculator;

/// `(column, head_ms, tail_ms)`, with `tail = -1` for a tap.
pub type SrNote = (i32, i32, i32);

impl SRCalculator {
    /// Star rating only, from a parsed `.osu`. Kept for the standalone/file-path use case.
    pub fn calculate_sr_from_parsed_data(data: &ParsedData) -> Result<f64, String> {
        Self::calculate_sr_from_parsed_data_with_config(data, SrConfig::LEGACY_DEFAULT)
    }

    /// Star rating from a parsed `.osu` with host-selected tuning, matching the configurable C# engine.
    ///
    /// The legacy file-path API retains its original 9.0 / 6.0 defaults. Ez2Lazer callers should pass the tuning
    /// read for that calculation (fallback 8.0 / 5.5) instead of relying on process-global defaults.
    pub fn calculate_sr_from_parsed_data_with_config(
        data: &ParsedData,
        config: SrConfig,
    ) -> Result<f64, String> {
        let note_seq = build_note_seq(data);
        let cross = CrossMatrixProvider::get_matrix(data.column_count)
            .ok_or_else(|| format!("No cross matrix for {}k", data.column_count))?;
        Ok(Self::calculate_with_skills(&note_seq, data.column_count, data.od, cross, config)?.sr)
    }

    /// Legacy entry point retained for Rust callers; the returned values are independent skills.
    #[deprecated(note = "Use calculate_with_skills")]
    pub fn calculate_with_components(
        notes: &[SrNote],
        k: i32,
        od: f64,
        cross: &[f64],
        config: SrConfig,
    ) -> Result<SrOutput, String> {
        Self::calculate_with_skills(notes, k, od, cross, config)
    }

    /// Calculates independent skills, combines them into performance, then derives star rating.
    ///
    /// The caller owns the integer rounding (including any clock-rate division) and the cross matrix, so the
    /// numbers arriving here are the ones being rated and odd key modes are not gated out by this module.
    pub fn calculate_with_skills(
        notes: &[SrNote],
        k: i32,
        od: f64,
        cross: &[f64],
        config: SrConfig,
    ) -> Result<SrOutput, String> {
        if !(1..=18).contains(&k) {
            return Err(format!("Unsupported key count: {k}"));
        }

        let expected_cross = (k + 1) as usize;

        if cross.len() < expected_cross {
            return Err(format!(
                "Cross matrix for {k}k has {} values, expected at least {expected_cross}",
                cross.len()
            ));
        }

        let zero = SrOutput {
            sr: 0.0,
            components: [0.0; COMPONENT_COUNT],
        };

        if notes.is_empty() {
            return Ok(zero);
        }

        // Sort by (start_time, column) as in Python
        let mut note_seq = notes.to_vec();
        note_seq.sort_by(|a, b| a.1.cmp(&b.1).then(a.0.cmp(&b.0)));

        // Hit leniency x - exactly as in Python
        let x = 0.3 * ((64.5 - (od * 3.0).ceil()) / 500.0).sqrt();
        let x = x.min(0.6 * (x - 0.09) + 0.09);

        // Group notes by column while retaining each note's per-column index. This must not be reconstructed by
        // matching head timestamps later: duplicate heads can have distinct direct successors.
        let mut note_seq_by_column: Vec<Vec<(i32, i32, i32)>> = vec![vec![]; k as usize];
        let mut column_indices = vec![0usize; k as usize];
        let mut tail_seq = Vec::new();
        for &note in &note_seq {
            let col = note.0.max(0).min((k - 1) as i32) as usize;
            let column_index = column_indices[col];
            column_indices[col] += 1;
            note_seq_by_column[col].push(note);
            if note.2 >= 0 {
                tail_seq.push((note, column_index));
            }
        }

        // LN sequences
        let ln_seq: Vec<(i32, i32, i32)> = note_seq
            .iter()
            .filter(|&&(_, _, t)| t >= 0)
            .cloned()
            .collect();
        tail_seq.sort_by(|(a, _), (b, _)| a.2.cmp(&b.2)); // Stable tail-time order, like C# OrderBy.

        // Calculate T
        let t = note_seq.iter().map(|&(_, h, t)| h.max(t)).max().unwrap() + 1;

        let (all_corners, base_corners, a_corners) = Self::get_corners(t, &note_seq);

        // Get key usage
        let key_usage = Self::get_key_usage(k, t, &note_seq, &base_corners);
        let active_masks = Self::derive_active_masks(&key_usage);

        let key_usage_400 = Self::get_key_usage_400(k, t, &note_seq, &base_corners);
        let anchor = Self::compute_anchor(k, &key_usage_400, &base_corners);

        // Compute Jbar and delta_ks
        let (delta_ks, jbar) = Self::compute_jbar(k, &note_seq_by_column, &base_corners, x);

        // Compute Xbar. The cross matrix is the caller's (or the shared table's), not a copy local to this
        // function: it must be the same table the host validated.
        let xbar = Self::compute_xbar(
            k,
            x,
            &note_seq_by_column,
            &active_masks,
            &base_corners,
            cross,
        );

        // One pass produces burst, LN-hold, and anchored curves for the independent skill terms.
        let ln_rep = if !ln_seq.is_empty() {
            Some(Self::build_ln_representation(&ln_seq, t))
        } else {
            None
        };

        let (burst_base, ln_usage_base, pbar_base) = Self::compute_pbar_variants(
            x,
            &note_seq,
            ln_rep.as_ref(),
            &anchor,
            &base_corners,
            config.ln_multiplier,
        );

        let burst_bar = Self::interp_values(&all_corners, &base_corners, &burst_base);
        let ln_usage_bar = Self::interp_values(&all_corners, &base_corners, &ln_usage_base);
        let pbar = Self::interp_values(&all_corners, &base_corners, &pbar_base);

        // Compute Abar
        let abar = Self::compute_abar(k, &delta_ks, &active_masks, &a_corners, &base_corners);

        // Compute Rbar
        let rbar = Self::compute_rbar(x, &note_seq_by_column, &tail_seq, &base_corners);

        // Compute C and Ks
        let (c_arr, ks_arr) = Self::compute_c_and_ks(k, &note_seq, &key_usage, &base_corners);

        // Final SR calculation
        let jbar_interp = Self::interp_values(&all_corners, &base_corners, &jbar);
        let xbar_interp = Self::interp_values(&all_corners, &base_corners, &xbar);
        let abar_interp = Self::interp_values(&all_corners, &a_corners, &abar);
        let rbar_interp = Self::interp_values(&all_corners, &base_corners, &rbar);
        let c_arr_interp = Self::step_interp(&all_corners, &base_corners, &c_arr);
        let ks_arr_interp = Self::step_interp(&all_corners, &base_corners, &ks_arr);

        let sr = Self::calculate_final_sr(
            &jbar_interp,
            &xbar_interp,
            &pbar,
            &abar_interp,
            &rbar_interp,
            &c_arr_interp,
            &ks_arr_interp,
            &note_seq,
            &ln_seq,
            &all_corners,
            &burst_bar,
            &ln_usage_bar,
            config,
        );

        Ok(sr)
    }

    fn get_corners(t: i32, note_seq: &[(i32, i32, i32)]) -> (Vec<f64>, Vec<f64>, Vec<f64>) {
        // Flat collect + sort/dedup beats BTreeSet here: event cardinality is large and we only need order once.
        let mut seeds = Vec::with_capacity(note_seq.len() * 2 + 2);
        seeds.push(0);
        seeds.push(t);
        for &(_, h, tail) in note_seq {
            seeds.push(h);
            if tail >= 0 {
                seeds.push(tail);
            }
        }
        seeds.sort_unstable();
        seeds.dedup();

        let mut corners_base = Vec::with_capacity(seeds.len() * 4);
        for &s in &seeds {
            corners_base.push(s);
            corners_base.push(s + 501);
            corners_base.push(s - 499);
            corners_base.push(s + 1);
        }
        corners_base.retain(|&s| s >= 0 && s <= t);
        corners_base.sort_unstable();
        corners_base.dedup();
        let corners_base_vec: Vec<f64> = corners_base.iter().map(|&s| s as f64).collect();

        let mut corners_a = Vec::with_capacity(seeds.len() * 3);
        for &s in &seeds {
            corners_a.push(s);
            corners_a.push(s + 1000);
            corners_a.push(s - 1000);
        }
        corners_a.retain(|&s| s >= 0 && s <= t);
        corners_a.sort_unstable();
        corners_a.dedup();
        let a_corners: Vec<f64> = corners_a.iter().map(|&s| s as f64).collect();

        let mut all_corners =
            Vec::with_capacity(corners_base_vec.len() + a_corners.len());
        all_corners.extend_from_slice(&corners_base_vec);
        all_corners.extend_from_slice(&a_corners);
        all_corners.sort_unstable_by(|a, b| a.total_cmp(b));
        all_corners.dedup();

        (all_corners, corners_base_vec, a_corners)
    }

    fn build_ln_representation(
        ln_seq: &[(i32, i32, i32)],
        t: i32,
    ) -> (Vec<f64>, Vec<f64>, Vec<f64>) {
        let mut changes = vec![];
        for &(_k, h, tail) in ln_seq {
            let t0 = (h + 60).min(tail) as f64;
            let t1 = (h + 120).min(tail) as f64;
            changes.push((t0, 1.3));
            changes.push((t1, -1.3 + 1.0));
            changes.push((tail as f64, -1.0));
        }
        changes.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap());

        let mut points: Vec<f64> = vec![0.0, t as f64];
        for &(t, _) in &changes {
            points.push(t);
        }
        points.sort_by(|a, b| a.partial_cmp(b).unwrap());
        points.dedup();

        let mut values = vec![];
        let mut cumsum = vec![0.0];
        let mut curr: f64 = 0.0;
        let mut change_idx = 0;

        for i in 0..points.len() - 1 {
            let t_curr = points[i];
            while change_idx < changes.len() && changes[change_idx].0 <= t_curr {
                curr += changes[change_idx].1;
                change_idx += 1;
            }
            let v = curr.min(2.5 + 0.5 * curr);
            values.push(v);
            let seg_length = points[i + 1] - points[i];
            cumsum.push(cumsum.last().unwrap() + seg_length * v);
        }

        (points, cumsum, values)
    }
    /// Bitmask per corner: bit `col` set when that key is active. Key count is capped at 18 by the calculator.
    fn derive_active_masks(key_usage: &[Vec<bool>]) -> Vec<u32> {
        let length = key_usage[0].len();
        let mut masks = vec![0u32; length];
        for col in 0..key_usage.len() {
            let bit = 1u32 << col;
            let usage = &key_usage[col];
            for i in 0..length {
                if usage[i] {
                    masks[i] |= bit;
                }
            }
        }
        masks
    }

    fn get_key_usage(
        k: i32,
        total_time: i32,
        note_seq: &[(i32, i32, i32)],
        base_corners: &[f64],
    ) -> Vec<Vec<bool>> {
        let mut key_usage = vec![vec![false; base_corners.len()]; k as usize];
        for &(col, h, tail) in note_seq {
            let start = (h - 150).max(0) as f64;
            let end = if tail >= 0 {
                ((tail + 150) as f64).min(total_time as f64 - 1.0)
            } else {
                ((h + 150) as f64).min(total_time as f64 - 1.0)
            };
            let left = Self::bisect_left(base_corners, start);
            let right = Self::bisect_left(base_corners, end);
            for idx in left..right {
                key_usage[col as usize][idx] = true;
            }
        }
        key_usage
    }

    fn add_falloff_contribution(
        usage: &mut [Vec<f64>],
        col: usize,
        base_corners: &[f64],
        range: std::ops::Range<usize>,
        ref_time: f64,
    ) {
        for idx in range {
            let offset = base_corners[idx] - ref_time;
            let falloff_contribution = 3.75 / (400.0 * 400.0) * offset * offset;
            let value = 3.75 - falloff_contribution;
            let clamped = value.max(0.0);
            usage[col][idx] += clamped;
        }
    }

    fn get_key_usage_400(
        k: i32,
        _total_time: i32,
        note_seq: &[(i32, i32, i32)],
        base_corners: &[f64],
    ) -> Vec<Vec<f64>> {
        let mut usage = vec![vec![0.0; base_corners.len()]; k as usize];
        for &(col, h, tail) in note_seq {
            let start_time = h.max(0) as f64;
            let end_time = if tail < 0 {
                h as f64
            } else {
                (tail as f64).min(base_corners[base_corners.len() - 1].max(0.0))
            };
            let left400_idx = Self::bisect_left(base_corners, start_time - 400.0);
            let left_idx = Self::bisect_left(base_corners, start_time);
            let right_idx = Self::bisect_left(base_corners, end_time);
            let right400_idx = Self::bisect_left(base_corners, end_time + 400.0);

            let duration = end_time - start_time;
            let clamped_duration = duration.min(1500.0);
            let extension = clamped_duration / 150.0;
            let contribution = 3.75 + extension;

            for idx in left_idx..right_idx {
                usage[col as usize][idx] += contribution;
            }

            Self::add_falloff_contribution(
                &mut usage,
                col as usize,
                base_corners,
                left400_idx..left_idx,
                start_time,
            );
            Self::add_falloff_contribution(
                &mut usage,
                col as usize,
                base_corners,
                right_idx..right400_idx,
                end_time,
            );
        }
        usage
    }

    fn compute_anchor(k: i32, key_usage_400: &[Vec<f64>], base_corners: &[f64]) -> Vec<f64> {
        let mut anchor = vec![0.0; base_corners.len()];
        for i in 0..base_corners.len() {
            let mut counts: Vec<f64> = (0..k as usize).map(|col| key_usage_400[col][i]).collect();
            counts.sort_by(|a, b| b.partial_cmp(a).unwrap());
            let non_zero: Vec<f64> = counts.into_iter().filter(|&c| c > 0.0).collect();
            if non_zero.len() <= 1 {
                anchor[i] = 0.0;
                continue;
            }
            let mut walk = 0.0;
            let mut max_walk = 0.0;
            for idx in 0..non_zero.len() - 1 {
                let current = non_zero[idx];
                let next = non_zero[idx + 1];
                let ratio = next / current;
                let offset = 0.5 - ratio;
                let offset_penalty = 4.0 * offset * offset;
                let damping = 1.0 - offset_penalty;
                walk += current * damping;
                max_walk += current;
            }
            let value = walk / max_walk.max(1e-9);
            anchor[i] = 1.0 + (value - 0.18).min(5.0 * (value - 0.22).powf(3.0));
        }
        anchor
    }

    fn compute_jbar(
        k: i32,
        note_seq_by_column: &[Vec<(i32, i32, i32)>],
        base_corners: &[f64],
        x: f64,
    ) -> (Vec<Vec<f64>>, Vec<f64>) {
        let mut j_ks = vec![vec![0.0; base_corners.len()]; k as usize];
        let mut delta_ks = vec![vec![1e9; base_corners.len()]; k as usize];

        let x_pow_025 = x.powf(0.25);
        let lambda1_x = 0.11 * x_pow_025;
        for col in 0..k as usize {
            let notes = &note_seq_by_column[col];
            // Notes are time-ordered, so corner cursors only advance.
            let mut left_idx = 0usize;
            let mut right_idx = 0usize;
            for i in 0..notes.len().saturating_sub(1) {
                let (_, h1, _) = notes[i];
                let (_, h2, _) = notes[i + 1];
                let delta = 0.001 * (h2 - h1) as f64;

                if delta < 1e-9 {
                    continue;
                }

                let abs_delta = (delta - 0.08).abs();
                let temp = 0.15 + abs_delta;
                let temp4 = temp * temp * temp * temp;
                let jack = 1.0 - 7e-5 / temp4;
                let val = 1.0 / (delta * (delta + lambda1_x)) * jack;

                let h1f = h1 as f64;
                let h2f = h2 as f64;
                while left_idx < base_corners.len() && base_corners[left_idx] < h1f {
                    left_idx += 1;
                }
                if right_idx < left_idx {
                    right_idx = left_idx;
                }
                while right_idx < base_corners.len() && base_corners[right_idx] < h2f {
                    right_idx += 1;
                }

                let j_row = &mut j_ks[col];
                let d_row = &mut delta_ks[col];
                for j in left_idx..right_idx {
                    j_row[j] = val;
                    d_row[j] = f64::min(d_row[j], delta);
                }
            }
        }

        // Smooth each column's J_ks
        let mut jbar_ks = vec![vec![0.0; base_corners.len()]; k as usize];
        for col in 0..k as usize {
            jbar_ks[col] =
                Self::smooth_on_corners(&j_ks[col], base_corners, 500.0, 0.001, SmoothMode::Sum);
        }

        // Aggregate across columns
        let mut jbar = vec![0.0; base_corners.len()];
        let key_count = k as usize;
        for i in 0..base_corners.len() {
            let mut weighted_sum = 0.0_f64;
            let mut total_weight = 0.0_f64;
            for col in 0..key_count {
                let val = jbar_ks[col][i].max(0.0);
                let weight = 1.0 / f64::max(delta_ks[col][i], 1e-9);
                // val^5 via multiplies; val is non-negative.
                let v2 = val * val;
                weighted_sum += v2 * v2 * val * weight;
                total_weight += weight;
            }
            let combined = if total_weight <= 0.0 {
                0.0
            } else {
                weighted_sum / total_weight
            };
            jbar[i] = combined.max(0.0).powf(0.2);
        }

        (delta_ks, jbar)
    }

    fn compute_xbar(
        k: i32,
        x: f64,
        note_seq_by_column: &[Vec<(i32, i32, i32)>],
        active_masks: &[u32],
        base_corners: &[f64],
        cross: &[f64],
    ) -> Vec<f64> {
        // `cross` holds k + 1 coefficients for this key mode; the caller validated its length.
        let matrix = cross;

        let mut x_ks = vec![vec![0.0; base_corners.len()]; (k + 1) as usize];
        let mut fast_cross = vec![vec![0.0; base_corners.len()]; (k + 1) as usize];

        for col in 0..(k + 1) as usize {
            let mut notes_in_pair = vec![];
            if col == 0 {
                if !note_seq_by_column.is_empty() {
                    notes_in_pair = note_seq_by_column[0].clone();
                }
            } else if col == k as usize {
                if !note_seq_by_column.is_empty() {
                    notes_in_pair = note_seq_by_column[k as usize - 1].clone();
                }
            } else {
                let left_col = col - 1;
                let right_col = col;
                let mut left_notes = if left_col < note_seq_by_column.len() {
                    note_seq_by_column[left_col].clone()
                } else {
                    vec![]
                };
                let mut right_notes = if right_col < note_seq_by_column.len() {
                    note_seq_by_column[right_col].clone()
                } else {
                    vec![]
                };
                left_notes.append(&mut right_notes);
                left_notes.sort_by(|a, b| a.1.cmp(&b.1));
                notes_in_pair = left_notes;
            }

            for i in 1..notes_in_pair.len() {
                let (_, h1, _) = notes_in_pair[i - 1];
                let (_, h2, _) = notes_in_pair[i];
                let delta = 0.001 * (h2 - h1) as f64;
                let max_xd = x.max(delta);
                let mut val = 0.16 / (max_xd * max_xd);

                let left_idx = base_corners.partition_point(|&x| x < h1 as f64);
                let right_idx = base_corners.partition_point(|&x| x < h2 as f64);

                let idx_start = left_idx.min(active_masks.len().saturating_sub(1));
                let idx_end = right_idx.min(active_masks.len().saturating_sub(1));
                let mask_start = active_masks[idx_start];
                let mask_end = active_masks[idx_end];

                let condition1 = if col == 0 {
                    true
                } else {
                    let bit = 1u32 << (col - 1);
                    (mask_start & bit) == 0 && (mask_end & bit) == 0
                };
                let bit_col = 1u32 << col;
                let condition2 = (mask_start & bit_col) == 0 && (mask_end & bit_col) == 0;
                if condition1 || condition2 {
                    val *= 1.0 - matrix[col];
                }

                let cross_val =
                    (0.4 * (delta.max(0.06).max(0.75 * x)).powf(-2.0) - 80.0).max(0.0);
                for j in left_idx..right_idx {
                    x_ks[col][j] = val;
                    fast_cross[col][j] = cross_val;
                }
            }
        }

        let mut x_base = vec![0.0; base_corners.len()];
        for i in 0..base_corners.len() {
            for col in 0..(k + 1) as usize {
                x_base[i] += x_ks[col][i] * matrix[col];
            }
            for col in 0..k as usize {
                let left_contrib = fast_cross[col][i] * matrix[col];
                let right_contrib = fast_cross[col + 1][i] * matrix[col + 1];
                x_base[i] += (left_contrib * right_contrib).max(0.0).sqrt();
            }
        }

        Self::smooth_on_corners(&x_base, base_corners, 500.0, 0.001, SmoothMode::Sum)
    }

    fn ln_sum(a: f64, b: f64, ln_rep: &(Vec<f64>, Vec<f64>, Vec<f64>)) -> f64 {
        let (points, cumsum, values) = ln_rep;

        // Upper bound - 1, as in the reference: the segment containing a point is the one that starts at or before it.
        let i = (points.partition_point(|&x| x <= a) as i64) - 1;
        let j = (points.partition_point(|&x| x <= b) as i64) - 1;

        let start = i.max(0) as usize;
        let end = (j.max(0) as usize).max(start);

        if end >= values.len() || start >= values.len() {
            return 0.0;
        }

        if start == end {
            return (b - a) * values[start];
        }

        let mut total = 0.0;
        total += (points[start + 1] - a) * values[start];
        total += cumsum[end] - cumsum[start + 1];
        total += (b - points[end]) * values[end];

        total
    }

    /// One pass over the note sequence producing the three bar curves the result needs.
    ///
    /// * `burst`: no hold contribution, neutral anchor.
    /// * `ln_usage`: hold contribution, neutral anchor.
    /// * `anchored`: hold contribution, real anchor - this is the curve the star rating itself uses.
    ///
    /// A neutral anchor of `1.0` makes the "min(anchored, limit)" clamp a no-op, so those two curves are the raw
    /// increment; that is why they can share the loop instead of repeating it three times.
    fn compute_pbar_variants(
        x: f64,
        note_seq: &[(i32, i32, i32)],
        ln_rep: Option<&(Vec<f64>, Vec<f64>, Vec<f64>)>,
        anchor: &[f64],
        base_corners: &[f64],
        ln_multiplier: f64,
    ) -> (Vec<f64>, Vec<f64>, Vec<f64>) {
        let n = base_corners.len();
        let mut p_burst = vec![0.0; n];
        let mut p_ln = vec![0.0; n];
        let mut p_anchored = vec![0.0; n];

        for i in 0..note_seq.len().saturating_sub(1) {
            let (_, h1, _) = note_seq[i];
            let (_, h2, _) = note_seq[i + 1];
            let delta_time = (h2 - h1) as f64;

            if delta_time < 1e-9 {
                let inv_x = 1.0 / x.max(1e-6);
                let spike_base = 0.02 * (4.0 * inv_x - 24.0);

                // A non-positive base has no fourth root; the reference skips the spike entirely.
                if spike_base <= 0.0 {
                    continue;
                }

                let spike = 1000.0 * spike_base.powf(0.25);
                let left_idx = base_corners.partition_point(|&c| c < h1 as f64);
                let right_idx = base_corners.partition_point(|&c| c <= h1 as f64);

                for j in left_idx..right_idx {
                    if j < n {
                        p_burst[j] += spike;
                        p_ln[j] += spike;
                        p_anchored[j] += spike;
                    }
                }

                continue;
            }

            let delta = 0.001 * delta_time;
            let ln_sum_val = if let Some(rep) = ln_rep {
                Self::ln_sum(h1 as f64, h2 as f64, rep)
            } else {
                0.0
            };
            let ln_value = 1.0 + ln_multiplier * 0.001 * ln_sum_val;

            let mut b_val = 1.0;
            let temp_val = 7.5 / delta;
            if temp_val > 160.0 && temp_val < 360.0 {
                // distance is squared, as in the reference; using the signed value flips the sign of the correction.
                let shifted = temp_val - 160.0;
                let distance = temp_val - 360.0;
                b_val = 1.0 + 1.7e-7 * shifted * distance * distance;
            }

            let (inc_burst, inc_ln) = if delta < 2.0 * x / 3.0 {
                let temp = 1.0 - 24.0 * (delta - x / 2.0).powi(2) / x;
                let magnitude = 1.0 / delta * (0.08 / x * temp).powf(0.25);
                (magnitude * b_val.max(1.0), magnitude * b_val.max(ln_value))
            } else {
                let temp = 1.0 - 24.0 * (x / 6.0).powi(2) / x;
                let magnitude = 1.0 / delta * (0.08 / x * temp).powf(0.25);
                (magnitude * b_val.max(1.0), magnitude * b_val.max(ln_value))
            };

            let limit_ln = inc_ln.max(inc_ln * 2.0 - 10.0);

            let left_idx = base_corners.partition_point(|&c| c < h1 as f64);
            let right_idx = base_corners.partition_point(|&c| c < h2 as f64);

            for j in left_idx..right_idx {
                if j >= n {
                    break;
                }

                p_burst[j] += inc_burst;
                p_ln[j] += inc_ln;

                let anchored_value = if j < anchor.len() {
                    inc_ln * anchor[j]
                } else {
                    inc_ln
                };
                p_anchored[j] += anchored_value.min(limit_ln);
            }
        }

        (
            Self::smooth_on_corners(&p_burst, base_corners, 500.0, 0.001, SmoothMode::Sum),
            Self::smooth_on_corners(&p_ln, base_corners, 500.0, 0.001, SmoothMode::Sum),
            Self::smooth_on_corners(&p_anchored, base_corners, 500.0, 0.001, SmoothMode::Sum),
        )
    }

    fn compute_abar(
        _k: i32,
        delta_ks: &[Vec<f64>],
        active_masks: &[u32],
        a_corners: &[f64],
        base_corners: &[f64],
    ) -> Vec<f64> {
        let mut a_step = vec![1.0; a_corners.len()];
        for i in 0..a_corners.len() {
            let s = a_corners[i];
            let idx = Self::bisect_left(base_corners, s);
            let idx = idx.min(active_masks.len().saturating_sub(1));
            let mut mask = active_masks[idx];
            let mut prev: Option<usize> = None;
            let mut col = 0usize;
            while mask != 0 {
                if (mask & 1) != 0 {
                    if let Some(c0) = prev {
                        let c1 = col;
                        let delta_gap = (delta_ks[c0][idx] - delta_ks[c1][idx]).abs();
                        let max_delta = delta_ks[c0][idx].max(delta_ks[c1][idx]);
                        let offset = (max_delta - 0.11).max(0.0);
                        let offset_contribution = 0.4 * offset;
                        let diff = delta_gap + offset_contribution;
                        if diff < 0.02 {
                            let factor_base = max_delta;
                            let factor_contribution = 0.5 * factor_base;
                            let factor = 0.75 + factor_contribution;
                            a_step[i] *= factor.min(1.0);
                        } else if diff < 0.07 {
                            let factor_base = max_delta;
                            let growth = 5.0 * diff;
                            let factor_contribution = 0.5 * factor_base;
                            let factor = 0.65 + growth + factor_contribution;
                            a_step[i] *= factor.min(1.0);
                        }
                    }
                    prev = Some(col);
                }
                mask >>= 1;
                col += 1;
            }
        }
        Self::smooth_on_corners(&a_step, a_corners, 250.0, 0.0, SmoothMode::Average)
    }

    fn compute_rbar(
        x: f64,
        note_seq_by_column: &[Vec<(i32, i32, i32)>],
        tail_seq: &[(SrNote, usize)],
        base_corners: &[f64],
    ) -> Vec<f64> {
        let mut i_vals = vec![0.0; tail_seq.len()];

        for i in 0..tail_seq.len() {
            let ((column, h_i, t_i), column_index) = tail_seq[i];
            let column_notes = &note_seq_by_column[column as usize];
            let next_note_time = column_notes
                .get(column_index + 1)
                .map(|note| note.1)
                .unwrap_or(1_000_000_000);

            let i_h = 0.001 * ((t_i - h_i - 80) as f64).abs() / x;
            let i_t = 0.001 * ((next_note_time - t_i - 80) as f64).abs() / x;
            i_vals[i] = 2.0 / (2.0 + (-5.0 * (i_h - 0.75)).exp() + (-5.0 * (i_t - 0.75)).exp());
        }

        let mut r = vec![0.0; base_corners.len()];

        for i in 0..tail_seq.len().saturating_sub(1) {
            let (_, _, t_i) = tail_seq[i].0;
            let (_, _, t_next) = tail_seq[i + 1].0;
            let delta_r = 0.001 * (t_next - t_i) as f64;
            let r_val = 0.08 * delta_r.powf(-0.5) / x * (1.0 + 0.8 * (i_vals[i] + i_vals[i + 1]));

            let left_idx = base_corners.partition_point(|&x| x < t_i as f64);
            let right_idx = base_corners.partition_point(|&x| x < t_next as f64);

            for s in left_idx..right_idx {
                if s < r.len() {
                    r[s] = f64::max(r[s], r_val);
                }
            }
        }

        Self::smooth_on_corners(&r, base_corners, 500.0, 0.001, SmoothMode::Sum)
    }

    fn compute_c_and_ks(
        k: i32,
        note_seq: &[(i32, i32, i32)],
        key_usage: &[Vec<bool>],
        base_corners: &[f64],
    ) -> (Vec<f64>, Vec<f64>) {
        let mut note_times: Vec<f64> = note_seq.iter().map(|&(_, h, _)| h as f64).collect();
        note_times.sort_by(|a, b| a.partial_cmp(b).unwrap());

        let mut c_step = vec![0.0; base_corners.len()];
        for i in 0..base_corners.len() {
            let left = base_corners[i] - 500.0;
            let right = base_corners[i] + 500.0;
            let left_index = Self::bisect_left(&note_times, left);
            let right_index = Self::bisect_left(&note_times, right);
            c_step[i] = (right_index - left_index) as f64;
        }

        let mut ks_step = vec![0.0; base_corners.len()];
        for i in 0..base_corners.len() {
            let mut active_count = 0;
            for col in 0..k as usize {
                if key_usage[col][i] {
                    active_count += 1;
                }
            }
            ks_step[i] = active_count.max(1) as f64;
        }

        (c_step, ks_step)
    }

    fn interp_values(new_x: &[f64], old_x: &[f64], old_vals: &[f64]) -> Vec<f64> {
        if new_x.is_empty() {
            return Vec::new();
        }
        if old_x.is_empty() {
            return vec![0.0; new_x.len()];
        }

        // Both axes are sorted; walk them together instead of binary-searching every sample.
        // Cursor `idx` is always the largest index with old_x[idx] < x (same as partition_point - 1).
        let mut out = Vec::with_capacity(new_x.len());
        let mut idx = 0usize;
        let last = old_x.len() - 1;
        for &x in new_x {
            if x <= old_x[0] {
                out.push(old_vals[0]);
                continue;
            }
            if x >= old_x[last] {
                out.push(old_vals[last]);
                continue;
            }
            while idx + 1 < old_x.len() && old_x[idx + 1] < x {
                idx += 1;
            }
            let denom = old_x[idx + 1] - old_x[idx];
            let frac = (x - old_x[idx]) / denom;
            out.push(old_vals[idx] + frac * (old_vals[idx + 1] - old_vals[idx]));
        }
        out
    }

    fn step_interp(new_x: &[f64], old_x: &[f64], old_vals: &[f64]) -> Vec<f64> {
        // Upper bound, not lower bound: at an exact corner the reference reads that corner's step, and the corners
        // are shared between the two arrays by construction.
        if new_x.is_empty() {
            return Vec::new();
        }
        if old_x.is_empty() {
            return vec![0.0; new_x.len()];
        }

        let mut out = Vec::with_capacity(new_x.len());
        let mut idx = 0usize;
        for &x in new_x {
            while idx + 1 < old_x.len() && old_x[idx + 1] <= x {
                idx += 1;
            }
            // Equivalent to partition_point(|&val| val <= x).saturating_sub(1).
            out.push(old_vals[idx.min(old_vals.len() - 1)]);
        }
        out
    }

    fn cumulative_sum(x: &[f64], f: &[f64]) -> Vec<f64> {
        let mut f_cum = vec![0.0; x.len()];
        for i in 1..x.len() {
            f_cum[i] = f_cum[i - 1] + f[i - 1] * (x[i] - x[i - 1]);
        }
        f_cum
    }

    fn smooth_on_corners(
        f: &[f64],
        x: &[f64],
        window: f64,
        scale: f64,
        mode: SmoothMode,
    ) -> Vec<f64> {
        let n = x.len();
        if n == 0 {
            return Vec::new();
        }

        let f_cum = Self::cumulative_sum(x, f);
        let mut g = vec![0.0; n];

        // s increases across corners, so the clipped window bounds are non-decreasing and the
        // partition cursors only move forward (O(n) instead of O(n log n) binary searches).
        let mut ia = 0usize;
        let mut ib = 0usize;
        let x0 = x[0];
        let x_last = x[n - 1];
        let cum_last = f_cum[n - 1];

        for i in 0..n {
            let s = x[i];
            let a = (s - window).max(x0);
            let b = (s + window).min(x_last);

            while ia + 1 < n && x[ia + 1] < a {
                ia += 1;
            }
            while ib + 1 < n && x[ib + 1] < b {
                ib += 1;
            }

            let integral_a = if a <= x0 {
                0.0
            } else if a >= x_last {
                cum_last
            } else {
                f_cum[ia] + f[ia] * (a - x[ia])
            };
            let integral_b = if b <= x0 {
                0.0
            } else if b >= x_last {
                cum_last
            } else {
                f_cum[ib] + f[ib] * (b - x[ib])
            };
            let integral = integral_b - integral_a;

            if mode == SmoothMode::Average {
                g[i] = integral / (b - a).max(1e-9);
            } else {
                g[i] = integral * scale;
            }
        }
        g
    }

    fn calculate_final_sr(
        jbar: &[f64],
        xbar: &[f64],
        pbar: &[f64],
        abar: &[f64],
        rbar: &[f64],
        c_arr: &[f64],
        ks_arr: &[f64],
        note_seq: &[(i32, i32, i32)],
        ln_seq: &[(i32, i32, i32)],
        all_corners: &[f64],
        burst_bar: &[f64],
        ln_usage_bar: &[f64],
        config: SrConfig,
    ) -> SrOutput {
        let n = all_corners.len();
        let use_histogram = n >= SKILL_HISTOGRAM_MIN_CORNERS;
        let mut effective_weights = if use_histogram {
            Vec::new()
        } else {
            Vec::with_capacity(n)
        };
        let mut skill_curves = if use_histogram {
            Vec::new()
        } else {
            Vec::with_capacity(n)
        };
        let mut histogram =
            use_histogram.then(|| vec![0.0; SKILL_HISTOGRAM_INITIAL_BUCKETS * SKILL_COUNT]);
        let mut histogram_bucket_count = SKILL_HISTOGRAM_INITIAL_BUCKETS;
        let mut histogram_bucket_width = SKILL_HISTOGRAM_INITIAL_BUCKET_WIDTH;
        let mut fifth_moment_numerators = [0.0; SKILL_COUNT];
        let mut total_weight = 0.0;
        let has_long_notes = !ln_seq.is_empty();

        for i in 0..n {
            let gap = if n <= 1 {
                0.0
            } else if i == 0 {
                (all_corners[1] - all_corners[0]) / 2.0
            } else if i + 1 == n {
                (all_corners[n - 1] - all_corners[n - 2]) / 2.0
            } else {
                (all_corners[i + 1] - all_corners[i - 1]) / 2.0
            };
            let weight = Self::positive_weight(c_arr[i] * gap);
            if !use_histogram {
                effective_weights.push(weight);
            }
            total_weight += weight;

            let coordination = Self::coordination_power(abar[i], ks_arr[i]);
            let burst_coordination = pow_two_thirds(abar[i]);
            let limited_jack = jbar[i].min(8.0 + 0.85 * jbar[i]);
            // Fold the 3/2 difficulty term and 2/3 skill transform into one scale factor.
            let jack_skill = JACK_SKILL_FACTOR * coordination * limited_jack;
            let burst_skill =
                BURST_SKILL_FACTOR * burst_coordination * Self::finite_nonnegative(burst_bar[i]);
            let (hold_skill, release_skill, anchor_skill) = if has_long_notes {
                let burst_term =
                    Self::burst_term_with_coord(burst_bar[i], 0.0, burst_coordination, c_arr[i]);
                let hold_term =
                    Self::burst_term_with_coord(ln_usage_bar[i], 0.0, burst_coordination, c_arr[i]);
                let anchored_term =
                    Self::burst_term_with_coord(pbar[i], 0.0, burst_coordination, c_arr[i]);
                let actual_term =
                    Self::burst_term_with_coord(pbar[i], rbar[i], burst_coordination, c_arr[i]);

                (
                    Self::direct_term_skill((hold_term - burst_term).max(0.0)),
                    Self::direct_term_skill((actual_term - anchored_term).max(0.0)),
                    Self::direct_term_skill((anchored_term - hold_term).max(0.0)),
                )
            } else {
                (0.0, 0.0, 0.0)
            };

            let mut corner_skills = [
                Self::direct_term_skill(xbar[i]) * coordination,
                jack_skill,
                burst_skill,
                hold_skill,
                release_skill,
                anchor_skill,
            ];

            for (axis, skill) in corner_skills.iter_mut().enumerate() {
                *skill = Self::finite_nonnegative(*skill);
                if weight > 0.0 {
                    let squared = *skill * *skill;
                    fifth_moment_numerators[axis] += squared * squared * *skill * weight;
                    if let Some(histogram) = histogram.as_mut() {
                        Self::add_skill_histogram_sample(
                            histogram,
                            &mut histogram_bucket_count,
                            &mut histogram_bucket_width,
                            axis,
                            *skill,
                            weight,
                        );
                    }
                }
            }

            if !use_histogram {
                skill_curves.push(corner_skills);
            }
        }

        let total_weight = total_weight.max(1e-9);
        let skills = if let Some(histogram) = histogram.as_ref() {
            Self::finalise_histogram_skills(
                histogram,
                histogram_bucket_count,
                histogram_bucket_width,
                &fifth_moment_numerators,
                total_weight,
            )
        } else {
            Self::finalise_skills_exact(
                &skill_curves,
                &effective_weights,
                &fifth_moment_numerators,
                total_weight,
            )
        };
        let performance = Self::aggregate_skill_performance(&skills);
        let sr =
            Self::finalise_star_rating(performance, note_seq, ln_seq, config.rescale_threshold);

        SrOutput {
            sr,
            components: skills,
        }
    }

    fn direct_term_skill(term: f64) -> f64 {
        0.27 * pow_two_thirds(Self::finite_nonnegative(term))
    }

    fn aggregate_skill_performance(skills: &[f64; SKILL_COUNT]) -> f64 {
        let core = [skills[1], skills[2], skills[5]]
            .iter()
            .map(|&skill| safe_pow(Self::finite_nonnegative(skill), SKILL_PERFORMANCE_EXPONENT))
            .sum::<f64>()
            .powf(1.0 / SKILL_PERFORMANCE_EXPONENT);
        let long_note = skills[3..5]
            .iter()
            .map(|&skill| safe_pow(Self::finite_nonnegative(skill), SKILL_PERFORMANCE_EXPONENT))
            .sum::<f64>()
            .powf(1.0 / SKILL_PERFORMANCE_EXPONENT);

        SKILL_PERFORMANCE_SCALE
            * (Self::finite_nonnegative(skills[0]) + core + LONG_NOTE_PERFORMANCE_SCALE * long_note)
    }

    fn finalise_star_rating(
        performance: f64,
        note_seq: &[(i32, i32, i32)],
        ln_seq: &[(i32, i32, i32)],
        rescale_threshold: f64,
    ) -> f64 {
        if !performance.is_finite() || performance <= 0.0 {
            return 0.0;
        }

        let note_count = Self::note_count_boost(note_seq, ln_seq);
        let mut sr = performance * note_count / (note_count + 60.0);
        sr = Self::rescale_high(sr, rescale_threshold);
        sr * 0.975
    }

    fn add_skill_histogram_sample(
        histogram: &mut Vec<f64>,
        bucket_count: &mut usize,
        bucket_width: &mut f64,
        axis: usize,
        skill: f64,
        weight: f64,
    ) {
        // Grow first, then coarsen only at the cap while preserving accumulated weights.
        while skill >= *bucket_count as f64 * *bucket_width {
            if *bucket_count < SKILL_HISTOGRAM_MAX_BUCKETS {
                let old_bucket_count = *bucket_count;
                let new_bucket_count = (old_bucket_count * 2).min(SKILL_HISTOGRAM_MAX_BUCKETS);
                let mut expanded = vec![0.0; new_bucket_count * SKILL_COUNT];
                for skill_axis in 0..SKILL_COUNT {
                    let old_start = skill_axis * old_bucket_count;
                    let new_start = skill_axis * new_bucket_count;
                    expanded[new_start..new_start + old_bucket_count]
                        .copy_from_slice(&histogram[old_start..old_start + old_bucket_count]);
                }
                *histogram = expanded;
                *bucket_count = new_bucket_count;
            } else {
                let bucket_count = *bucket_count;
                for skill_axis in 0..SKILL_COUNT {
                    let start = skill_axis * bucket_count;
                    for bucket in 0..bucket_count / 2 {
                        histogram[start + bucket] =
                            histogram[start + bucket * 2] + histogram[start + bucket * 2 + 1];
                    }
                    histogram[start + bucket_count / 2..start + bucket_count].fill(0.0);
                }
                *bucket_width *= 2.0;
            }
        }

        let bucket = (skill / *bucket_width) as usize;
        histogram[axis * *bucket_count + bucket] += weight;
    }

    fn finalise_histogram_skills(
        histogram: &[f64],
        bucket_count: usize,
        bucket_width: f64,
        fifth_moment_numerators: &[f64; SKILL_COUNT],
        total_weight: f64,
    ) -> [f64; SKILL_COUNT] {
        const TARGETS: [f64; 8] = [0.815, 0.825, 0.835, 0.845, 0.915, 0.925, 0.935, 0.945];

        let mut ratings = [0.0; SKILL_COUNT];
        for axis in 0..SKILL_COUNT {
            if fifth_moment_numerators[axis] <= 0.0 {
                continue;
            }

            let start = axis * bucket_count;
            let percentiles = Self::weighted_histogram_percentiles(
                &histogram[start..start + bucket_count],
                total_weight,
                &TARGETS,
                bucket_width,
            );
            ratings[axis] = Self::compose_skill_rating(
                fifth_moment_numerators[axis],
                total_weight,
                &percentiles,
            );
        }
        ratings
    }

    fn finalise_skills_exact(
        skill_curves: &[[f64; SKILL_COUNT]],
        weights: &[f64],
        fifth_moment_numerators: &[f64; SKILL_COUNT],
        total_weight: f64,
    ) -> [f64; SKILL_COUNT] {
        const TARGETS: [f64; 8] = [0.815, 0.825, 0.835, 0.845, 0.915, 0.925, 0.935, 0.945];

        let mut ratings = [0.0; SKILL_COUNT];
        let mut order = Vec::with_capacity(skill_curves.len());
        for axis in 0..SKILL_COUNT {
            if fifth_moment_numerators[axis] <= 0.0 {
                continue;
            }

            order.clear();
            order.extend(skill_curves.iter().zip(weights).enumerate().map(
                |(index, (corner, &weight))| (corner[axis], Self::positive_weight(weight), index),
            ));
            order.sort_unstable_by(|left, right| {
                left.0
                    .total_cmp(&right.0)
                    .then_with(|| left.2.cmp(&right.2))
            });

            let percentiles = Self::weighted_exact_percentiles(&order, total_weight, &TARGETS);
            ratings[axis] = Self::compose_skill_rating(
                fifth_moment_numerators[axis],
                total_weight,
                &percentiles,
            );
        }

        ratings
    }

    fn weighted_histogram_percentiles(
        histogram: &[f64],
        total_weight: f64,
        targets: &[f64; 8],
        bucket_width: f64,
    ) -> [f64; 8] {
        let mut values = [0.0; 8];
        let mut next_target = 0;
        let mut cumulative_weight = 0.0;

        for (bucket, &weight) in histogram.iter().enumerate() {
            cumulative_weight += weight;
            while next_target < targets.len()
                && cumulative_weight >= targets[next_target] * total_weight
            {
                values[next_target] = (bucket as f64 + 0.5) * bucket_width;
                next_target += 1;
            }
        }

        let last_bucket = histogram
            .iter()
            .rposition(|&weight| weight > 0.0)
            .unwrap_or(0);
        let last_value = (last_bucket as f64 + 0.5) * bucket_width;
        for value in &mut values[next_target..] {
            *value = last_value;
        }

        values
    }

    fn weighted_exact_percentiles(
        order: &[(f64, f64, usize)],
        total_weight: f64,
        targets: &[f64; 8],
    ) -> [f64; 8] {
        let mut values = [0.0; 8];
        let mut next_target = 0;
        let mut cumulative_weight = 0.0;

        for &(skill, weight, _) in order {
            cumulative_weight += weight;
            while next_target < targets.len()
                && cumulative_weight >= targets[next_target] * total_weight
            {
                values[next_target] = skill;
                next_target += 1;
            }
            if next_target == targets.len() {
                break;
            }
        }

        let last_skill = order.last().map_or(0.0, |item| item.0);
        for value in &mut values[next_target..] {
            *value = last_skill;
        }

        values
    }

    fn compose_skill_rating(
        weighted_fifth_numerator: f64,
        total_weight: f64,
        percentiles: &[f64; 8],
    ) -> f64 {
        let percentile83 = percentiles[..4].iter().sum::<f64>() / 4.0;
        let percentile93 = percentiles[4..].iter().sum::<f64>() / 4.0;
        let weighted_mean = (weighted_fifth_numerator / total_weight).max(0.0).powf(0.2);

        0.25 * 0.88 * percentile93 + 0.2 * 0.94 * percentile83 + 0.55 * weighted_mean
    }

    fn positive_weight(weight: f64) -> f64 {
        if weight.is_finite() && weight > 0.0 {
            weight
        } else {
            0.0
        }
    }

    fn finite_nonnegative(value: f64) -> f64 {
        if value.is_finite() && value > 0.0 {
            value
        } else {
            0.0
        }
    }

    /// Coordination power shared by every term: unsupported columns zero the whole term rather than dividing.
    fn coordination_power(abar: f64, active_columns: f64) -> f64 {
        if abar <= 0.0 {
            0.0
        } else {
            abar.powf(3.0 / active_columns.max(1e-6))
        }
    }

    fn burst_term_with_coord(
        burst_value: f64,
        release_value: f64,
        coordination: f64,
        density: f64,
    ) -> f64 {
        let component = 0.8 * burst_value + release_value * 35.0 / (density + 8.0);
        0.6 * safe_pow(coordination * component, 1.5)
    }

    fn note_count_boost(note_seq: &[(i32, i32, i32)], ln_seq: &[(i32, i32, i32)]) -> f64 {
        let mut total_notes = note_seq.len() as f64;
        for &(_, h, t) in ln_seq {
            if t >= 0 {
                let len = (t - h).min(1000) as f64;
                total_notes += 0.5 * (len / 200.0);
            }
        }
        total_notes
    }

    fn bisect_left(arr: &[f64], target: f64) -> usize {
        let mut low = 0;
        let mut high = arr.len();

        while low < high {
            let mid = (low + high) / 2;
            if arr[mid] < target {
                low = mid + 1;
            } else {
                high = mid;
            }
        }
        low
    }

    fn rescale_high(sr: f64, threshold: f64) -> f64 {
        if sr <= threshold {
            sr
        } else {
            threshold + (sr - threshold) * (1.0 / 1.2)
        }
    }
}

/// Round to two decimals, half away from zero - the rounding the radar axes use.
pub fn round2(value: f64) -> f64 {
    (value * 100.0).round() / 100.0
}

fn safe_pow(value: f64, exponent: f64) -> f64 {
    if value <= 0.0 {
        0.0
    } else if (exponent - 1.5).abs() <= f64::EPSILON {
        // Fast path for the shared 1.5-power feature and performance terms.
        value * value.sqrt()
    } else {
        value.powf(exponent)
    }
}

fn pow_two_thirds(value: f64) -> f64 {
    if value <= 0.0 {
        0.0
    } else {
        // x^(2/3) == (x^2)^(1/3)
        (value * value).cbrt()
    }
}

/// `(column, head_ms, tail_ms)` from a parsed `.osu`, with `tail = -1` for a tap.
fn build_note_seq(data: &ParsedData) -> Vec<SrNote> {
    data.columns
        .iter()
        .enumerate()
        .map(|(i, &col)| {
            let h = data.note_starts[i];
            let t = if data.note_types[i] == 128 {
                data.note_ends[i]
            } else {
                -1
            };
            (col, h, t)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::{LONG_NOTE_PERFORMANCE_SCALE, SKILL_COUNT, SKILL_PERFORMANCE_SCALE, SRCalculator};

    #[test]
    fn performance_aggregates_core_and_long_note_domains_separately() {
        let skills = [2.0, 3.0, 4.0, 5.0, 6.0, 7.0];
        let core = (3.0_f64.powf(1.5) + 4.0_f64.powf(1.5) + 7.0_f64.powf(1.5)).powf(2.0 / 3.0);
        let long_note = (5.0_f64.powf(1.5) + 6.0_f64.powf(1.5)).powf(2.0 / 3.0);
        let expected =
            SKILL_PERFORMANCE_SCALE * (2.0 + core + LONG_NOTE_PERFORMANCE_SCALE * long_note);

        assert_eq!(skills.len(), SKILL_COUNT);
        assert!((SRCalculator::aggregate_skill_performance(&skills) - expected).abs() < 1e-12);
    }

    #[test]
    fn anchor_skill_is_not_discounted_as_a_long_note_axis() {
        let skills = [0.0, 0.0, 0.0, 1.0, 0.0, 4.0];
        let expected = SKILL_PERFORMANCE_SCALE * (4.0 + LONG_NOTE_PERFORMANCE_SCALE);

        assert!((SRCalculator::aggregate_skill_performance(&skills) - expected).abs() < 1e-12);
    }

    #[test]
    fn histogram_skill_ratings_stay_within_quantile_error_bound() {
        const TARGETS: [f64; 8] = [0.815, 0.825, 0.835, 0.845, 0.915, 0.925, 0.935, 0.945];

        let mut curves = Vec::with_capacity(4_096);
        let mut weights = Vec::with_capacity(4_096);
        let mut fifth_moments = [0.0; SKILL_COUNT];
        let mut total_weight = 0.0;
        let mut histogram = vec![0.0; super::SKILL_HISTOGRAM_INITIAL_BUCKETS * SKILL_COUNT];
        let mut bucket_count = super::SKILL_HISTOGRAM_INITIAL_BUCKETS;
        let mut bucket_width = super::SKILL_HISTOGRAM_INITIAL_BUCKET_WIDTH;

        for i in 0..4_096 {
            let base = ((i * 37) % 2_500) as f64 * 0.001;
            let mut corner = [0.0; SKILL_COUNT];
            for (axis, skill) in corner.iter_mut().enumerate() {
                *skill = (base + axis as f64 * 0.173) % 2.5;
            }
            let weight = 1.0 + (i % 7) as f64 * 0.1;
            for (axis, &skill) in corner.iter().enumerate() {
                let squared = skill * skill;
                fifth_moments[axis] += squared * squared * skill * weight;
                SRCalculator::add_skill_histogram_sample(
                    &mut histogram,
                    &mut bucket_count,
                    &mut bucket_width,
                    axis,
                    skill,
                    weight,
                );
            }
            total_weight += weight;
            curves.push(corner);
            weights.push(weight);
        }

        let histogram_ratings = SRCalculator::finalise_histogram_skills(
            &histogram,
            bucket_count,
            bucket_width,
            &fifth_moments,
            total_weight,
        );

        for axis in 0..SKILL_COUNT {
            let mut order = curves
                .iter()
                .zip(&weights)
                .enumerate()
                .map(|(index, (corner, &weight))| (corner[axis], weight, index))
                .collect::<Vec<_>>();
            order.sort_unstable_by(|left, right| {
                left.0
                    .total_cmp(&right.0)
                    .then_with(|| left.2.cmp(&right.2))
            });
            let exact_percentiles =
                SRCalculator::weighted_exact_percentiles(&order, total_weight, &TARGETS);
            let exact_rating = SRCalculator::compose_skill_rating(
                fifth_moments[axis],
                total_weight,
                &exact_percentiles,
            );

            assert!(
                (histogram_ratings[axis] - exact_rating).abs() < 0.001,
                "axis {axis}: histogram={} exact={exact_rating}",
                histogram_ratings[axis]
            );
        }
    }

    #[test]
    fn skill_histogram_grows_without_dropping_existing_weight() {
        let mut histogram = vec![0.0; super::SKILL_HISTOGRAM_INITIAL_BUCKETS * SKILL_COUNT];
        let mut bucket_count = super::SKILL_HISTOGRAM_INITIAL_BUCKETS;
        let mut bucket_width = super::SKILL_HISTOGRAM_INITIAL_BUCKET_WIDTH;

        SRCalculator::add_skill_histogram_sample(
            &mut histogram,
            &mut bucket_count,
            &mut bucket_width,
            0,
            1.25,
            2.0,
        );
        SRCalculator::add_skill_histogram_sample(
            &mut histogram,
            &mut bucket_count,
            &mut bucket_width,
            1,
            9.5,
            3.0,
        );

        assert_eq!(bucket_count, super::SKILL_HISTOGRAM_INITIAL_BUCKETS * 2);
        assert_eq!(bucket_width, super::SKILL_HISTOGRAM_INITIAL_BUCKET_WIDTH);
        assert_eq!(histogram.iter().sum::<f64>(), 5.0);
    }

    #[test]
    fn rbar_uses_the_direct_same_column_successor_for_duplicate_heads() {
        let column_notes = vec![vec![(0, 100, 200), (0, 100, 300), (0, 400, -1)]];
        let tail_notes = vec![((0, 100, 200), 0), ((0, 100, 300), 1)];
        let corners = vec![0.0, 100.0, 200.0, 300.0, 400.0, 500.0];
        let x = 0.1;

        let actual = SRCalculator::compute_rbar(x, &column_notes, &tail_notes, &corners);

        let release_leniency = |tail: i32, next_head: i32| {
            let before = 0.001 * ((tail - 100 - 80) as f64).abs() / x;
            let after = 0.001 * ((next_head - tail - 80) as f64).abs() / x;
            2.0 / (2.0 + (-5.0 * (before - 0.75)).exp() + (-5.0 * (after - 0.75)).exp())
        };
        let first_release = release_leniency(200, 100);
        let second_release = release_leniency(300, 400);
        let delta: f64 = 0.001 * (300.0 - 200.0);
        let unsmoothed =
            0.08 * delta.powf(-0.5) / x * (1.0 + 0.8 * (first_release + second_release));
        let expected_at_200 = unsmoothed * 0.1;

        assert!((actual[2] - expected_at_200).abs() < 1e-12);
    }
}

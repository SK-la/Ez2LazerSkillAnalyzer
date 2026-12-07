//! Chart-side system packs: axes + skill tags + optional SR/PP for Mina, SSR, KeyPattern, and PPP.
//!
//! CSI is intentionally separate (`ez_analyze_csi_chart`). Skill tags here are each system's own
//! tag product (prominent axes with relative strength), not CSI pattern classifications.

use crate::attributes::ManiaDifficultyAttributes;
use crate::beatmap::{GameMode, OsuBeatmap};
use crate::catch_converter::CatchBeatmapConverter;
use crate::cross_matrix::CrossMatrixProvider;
use crate::csi_features::EzManiaChartInput;
use crate::key_patterns::{EzKeyPatternSkillAxis, EzKeyPatternUnit};
use crate::mania::ManiaNote;
use crate::mania_converter::ManiaBeatmapConverter;
use crate::mania_performance::ManiaPerformanceCalculator;
use crate::mina::{MinaEngine, MinaError, MinaRow, MAX_KEY_COUNT, MIN_KEY_COUNT};
use crate::mods::Mod;
use crate::normalization::normalize;
use crate::osu_converter::{OsuBeatmapConverter, PlayableObject};
use crate::ppp_mania::EzPPPMania;
use crate::ppp_osu::{EzPPPOsu, OsuPppObjectKind};
use crate::ppp_performance::EzPppPerformance;
use crate::ppp_taiko_catch::{EzPPPCatch, EzPPPTaiko};
use crate::score::{HitResult, ScoreInfo};
use crate::skills::{
    EzMinaSkillAxis, EzPPPCatchSkillAxis, EzPPPManiaSkillAxis, EzPPPOSUSkillMetric,
    EzPPPTaikoSkillAxis, EzSunnySrSkillAxis, SkillAxis,
};
use crate::sr::{SrConfig, SRCalculator};
use crate::sr_patterns::EzSunnySrSkillRadar;
use crate::taiko_converter::TaikoBeatmapConverter;

/// Storage / ABI identifiers for the four chart-side skill systems.
#[repr(i32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChartSystemId {
    Mina = 0,
    Ssr = 1,
    KeyPattern = 2,
    Ppp = 3,
}

impl ChartSystemId {
    pub const fn storage_id(self) -> &'static str {
        match self {
            Self::Mina => "mina",
            Self::Ssr => "ssr",
            Self::KeyPattern => "ezpattern",
            Self::Ppp => "ppp",
        }
    }

    pub fn try_from_i32(value: i32) -> Option<Self> {
        match value {
            0 => Some(Self::Mina),
            1 => Some(Self::Ssr),
            2 => Some(Self::KeyPattern),
            3 => Some(Self::Ppp),
            _ => None,
        }
    }
}

/// Fixed divisor from Mina overall to the star scale Ez stores as MinaSR.
pub const MINA_STAR_DIVISOR: f64 = 4.5;

/// Display floor for Mina skill tags, matching `EzMinaPlayerSkillModeData.DISPLAY_MIN`.
pub const MINA_TAG_DISPLAY_MIN: f64 = 1.0;

pub const MAX_CHART_AXES: usize = 16;
pub const MAX_CHART_TAGS: usize = 16;
pub const SKILL_ID_CAPACITY: usize = 48;

#[derive(Clone, Debug, PartialEq)]
pub struct ChartAxisValue {
    pub skill_id: &'static str,
    pub value: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ChartTagValue {
    pub tag_id: &'static str,
    pub value: f64,
    pub relative: f64,
}

/// One system's chart-side pack: axes, skill tags, and optional independent SR/PP.
#[derive(Clone, Debug, PartialEq)]
pub struct ChartSystemPack {
    pub system: ChartSystemId,
    pub ruleset_id: i32,
    pub key_count: Option<i32>,
    pub rate: f64,
    pub axes: Vec<ChartAxisValue>,
    pub tags: Vec<ChartTagValue>,
    pub sr: Option<f64>,
    pub pp: Option<f64>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChartSystemError {
    InvalidInput,
    ParseFailed,
    Unrateable,
    CalculationFailed,
    EngineFailed,
}

impl ChartSystemError {
    pub const fn status(self) -> i32 {
        match self {
            Self::InvalidInput => -1,
            Self::ParseFailed => -2,
            Self::Unrateable => -6,
            Self::CalculationFailed => -4,
            Self::EngineFailed => -5,
        }
    }
}

/// Analyzes one chart-side system from UTF-8 `.osu` bytes.
pub fn analyze_chart_system(
    bytes: &[u8],
    system: ChartSystemId,
    rate: f64,
    ruleset_id: Option<i32>,
) -> Result<ChartSystemPack, ChartSystemError> {
    if bytes.is_empty() || !rate.is_finite() || !(0.01..=10.0).contains(&rate) {
        return Err(ChartSystemError::InvalidInput);
    }
    let beatmap = OsuBeatmap::parse_bytes(bytes).map_err(|_| ChartSystemError::ParseFailed)?;
    match system {
        ChartSystemId::Mina => analyze_mina(&beatmap, rate),
        ChartSystemId::Ssr => analyze_ssr(&beatmap, rate),
        ChartSystemId::KeyPattern => analyze_keypattern(&beatmap, rate),
        ChartSystemId::Ppp => {
            let target = ruleset_id.unwrap_or(beatmap.mode as i32);
            analyze_ppp(&beatmap, rate, target)
        }
    }
}

fn analyze_mina(beatmap: &OsuBeatmap, rate: f64) -> Result<ChartSystemPack, ChartSystemError> {
    if beatmap.mode != GameMode::Mania {
        return Err(ChartSystemError::Unrateable);
    }
    let (notes, keys) = mania_notes(beatmap)?;
    analyze_mina_notes(&notes, keys, rate)
}

/// Mina pack from already-converted playable notes (skips `.osu` parse).
pub fn analyze_mina_notes(
    notes: &[ManiaNote],
    keys: usize,
    rate: f64,
) -> Result<ChartSystemPack, ChartSystemError> {
    if !rate.is_finite() || !(0.01..=10.0).contains(&rate) {
        return Err(ChartSystemError::InvalidInput);
    }
    if !(MIN_KEY_COUNT..=MAX_KEY_COUNT).contains(&keys) {
        return Err(ChartSystemError::Unrateable);
    }
    let engine = MinaEngine::shared().map_err(|_| ChartSystemError::EngineFailed)?;
    let vector = match engine.calculate_chart(notes, keys, rate as f32) {
        Ok(vector) => vector,
        Err(MinaError::UnsupportedKeyCount(_)) | Err(MinaError::TooFewRows(_)) => {
            return Err(ChartSystemError::Unrateable);
        }
        Err(MinaError::InvalidRate) | Err(MinaError::InvalidGoal) => {
            return Err(ChartSystemError::InvalidInput);
        }
        Err(MinaError::ChordTooWide { .. }) | Err(MinaError::Runtime(_)) => {
            return Err(ChartSystemError::EngineFailed);
        }
    };
    pack_mina_vector(vector, keys, rate, notes.len() as i32)
}

/// Mina pack from MinaCalc rows (host already joined chords).
pub fn analyze_mina_rows(
    rows: &[MinaRow],
    keys: usize,
    rate: f64,
) -> Result<ChartSystemPack, ChartSystemError> {
    if !rate.is_finite() || !(0.01..=10.0).contains(&rate) {
        return Err(ChartSystemError::InvalidInput);
    }
    if !(MIN_KEY_COUNT..=MAX_KEY_COUNT).contains(&keys) {
        return Err(ChartSystemError::Unrateable);
    }
    let engine = MinaEngine::shared().map_err(|_| ChartSystemError::EngineFailed)?;
    let vector = match engine.calculate_chart_rows(rows, keys, rate as f32) {
        Ok(vector) => vector,
        Err(MinaError::UnsupportedKeyCount(_)) | Err(MinaError::TooFewRows(_)) => {
            return Err(ChartSystemError::Unrateable);
        }
        Err(MinaError::InvalidRate) | Err(MinaError::InvalidGoal) => {
            return Err(ChartSystemError::InvalidInput);
        }
        Err(MinaError::ChordTooWide { .. }) | Err(MinaError::Runtime(_)) => {
            return Err(ChartSystemError::EngineFailed);
        }
    };
    // Hit count for PP is approximate when only rows are known: one hit per active column bit.
    let hits = rows
        .iter()
        .map(|row| row.column_mask.count_ones() as i32)
        .sum();
    pack_mina_vector(vector, keys, rate, hits)
}

fn pack_mina_vector(
    vector: crate::skills::SkillVector<EzMinaSkillAxis>,
    keys: usize,
    rate: f64,
    hits: i32,
) -> Result<ChartSystemPack, ChartSystemError> {
    if is_zero_vector(vector.as_slice()) {
        return Err(ChartSystemError::Unrateable);
    }

    let axes: Vec<_> = EzMinaSkillAxis::ALL
        .iter()
        .map(|axis| ChartAxisValue {
            skill_id: axis.id(),
            value: vector.get(*axis),
        })
        .collect();
    let tags = skill_tags_from_axes(
        EzMinaSkillAxis::ALL
            .iter()
            .copied()
            .filter(|axis| axis.in_radar())
            .map(|axis| (axis.id(), vector.get(axis), MINA_TAG_DISPLAY_MIN)),
    );
    let overall = vector.get(EzMinaSkillAxis::Overall);
    let sr = (overall > 0.0 && overall.is_finite()).then_some(overall / MINA_STAR_DIVISOR);
    let pp = sr.and_then(|star| mania_perfect_pp(star, hits));

    Ok(ChartSystemPack {
        system: ChartSystemId::Mina,
        ruleset_id: GameMode::Mania as i32,
        key_count: Some(keys as i32),
        rate,
        axes,
        tags,
        sr,
        pp,
    })
}

fn analyze_ssr(beatmap: &OsuBeatmap, rate: f64) -> Result<ChartSystemPack, ChartSystemError> {
    if beatmap.mode != GameMode::Mania {
        return Err(ChartSystemError::Unrateable);
    }
    let (notes, keys) = mania_notes(beatmap)?;
    let od = beatmap.difficulty.overall_difficulty.unwrap_or(0.0);
    analyze_ssr_notes(&notes, keys, od, rate)
}

/// SSR pack from playable notes (skips `.osu` parse). Times are still divided by `rate`.
pub fn analyze_ssr_notes(
    notes: &[ManiaNote],
    keys: usize,
    od: f64,
    rate: f64,
) -> Result<ChartSystemPack, ChartSystemError> {
    if !rate.is_finite() || !(0.01..=10.0).contains(&rate) {
        return Err(ChartSystemError::InvalidInput);
    }
    if !(1..=18).contains(&keys) || notes.is_empty() {
        return Err(ChartSystemError::Unrateable);
    }

    let sr_notes = to_sr_notes(notes, rate);
    let cross = CrossMatrixProvider::get_matrix(keys as i32)
        .ok_or(ChartSystemError::Unrateable)?;
    let output = SRCalculator::calculate_with_components(
        &sr_notes,
        keys as i32,
        od,
        cross,
        SrConfig::EZ_DEFAULT,
    )
    .map_err(|_| ChartSystemError::CalculationFailed)?;
    let sunny = EzSunnySrSkillRadar::from_output(&output).ok_or(ChartSystemError::Unrateable)?;
    if is_zero_vector(sunny.skills.as_slice()) && sunny.star_rating <= 0.0 {
        return Err(ChartSystemError::Unrateable);
    }

    let axes: Vec<_> = EzSunnySrSkillAxis::ALL
        .iter()
        .map(|axis| ChartAxisValue {
            skill_id: axis.id(),
            value: sunny.skills.get(*axis),
        })
        .collect();
    let tags = skill_tags_from_axes(
        EzSunnySrSkillAxis::ALL
            .iter()
            .copied()
            .map(|axis| (axis.id(), sunny.skills.get(axis), 0.0)),
    );
    let sr = (sunny.star_rating.is_finite() && sunny.star_rating >= 0.0)
        .then_some(sunny.star_rating);
    let pp = sr.and_then(|star| mania_perfect_pp(star, notes.len() as i32));

    Ok(ChartSystemPack {
        system: ChartSystemId::Ssr,
        ruleset_id: GameMode::Mania as i32,
        key_count: Some(keys as i32),
        rate,
        axes,
        tags,
        sr,
        pp,
    })
}

fn analyze_keypattern(beatmap: &OsuBeatmap, rate: f64) -> Result<ChartSystemPack, ChartSystemError> {
    if beatmap.mode != GameMode::Mania {
        return Err(ChartSystemError::Unrateable);
    }
    let (notes, keys) = mania_notes(beatmap)?;
    let timing_points: Vec<(f64, f64)> = beatmap
        .timing_points
        .iter()
        .filter(|point| point.uninherited)
        .map(|point| (point.time, point.beat_length))
        .collect();
    analyze_keypattern_notes(&notes, keys, &timing_points, rate)
}

/// KeyPattern pack from playable notes (skips `.osu` parse). Returns relative 0–10 axes.
pub fn analyze_keypattern_notes(
    notes: &[ManiaNote],
    keys: usize,
    timing_points: &[(f64, f64)],
    rate: f64,
) -> Result<ChartSystemPack, ChartSystemError> {
    if !rate.is_finite() || !(0.01..=10.0).contains(&rate) {
        return Err(ChartSystemError::InvalidInput);
    }
    let beat_length = timing_points
        .first()
        .map(|point| point.1)
        .filter(|value| value.is_finite() && *value > 0.0)
        .unwrap_or(500.0);
    let bpm = 60_000.0 / beat_length;
    let total_length_ms = notes
        .iter()
        .map(|note| note.end_time_ms)
        .fold(0.0_f64, f64::max);
    let chart = EzManiaChartInput {
        key_count: keys,
        bpm,
        total_length_ms,
        notes,
        timing_points,
    };
    let analysis = EzKeyPatternUnit::compute(chart);
    if analysis.note_count == 0 {
        return Err(ChartSystemError::Unrateable);
    }

    let skills = &analysis.relative_skills;
    let axes: Vec<_> = EzKeyPatternSkillAxis::ALL
        .iter()
        .map(|axis| ChartAxisValue {
            skill_id: axis.id(),
            value: skills.get(*axis),
        })
        .collect();
    let tags = skill_tags_from_axes(
        EzKeyPatternSkillAxis::ALL
            .iter()
            .copied()
            .map(|axis| (axis.id(), skills.get(axis), 0.0)),
    );

    Ok(ChartSystemPack {
        system: ChartSystemId::KeyPattern,
        ruleset_id: GameMode::Mania as i32,
        key_count: Some(keys as i32),
        rate,
        axes,
        tags,
        sr: None,
        pp: None,
    })
}

fn analyze_ppp(
    beatmap: &OsuBeatmap,
    rate: f64,
    target_ruleset_id: i32,
) -> Result<ChartSystemPack, ChartSystemError> {
    let mods = rate_mods(rate);
    let target = GameMode::try_from(target_ruleset_id).map_err(|_| ChartSystemError::Unrateable)?;
    match target {
        GameMode::Standard => analyze_ppp_osu(beatmap, &mods, rate),
        GameMode::Taiko => analyze_ppp_taiko(beatmap, &mods, rate),
        GameMode::Catch => analyze_ppp_catch(beatmap, &mods, rate),
        GameMode::Mania => analyze_ppp_mania(beatmap, rate),
    }
}

fn analyze_ppp_mania(beatmap: &OsuBeatmap, rate: f64) -> Result<ChartSystemPack, ChartSystemError> {
    if beatmap.mode != GameMode::Mania {
        return Err(ChartSystemError::Unrateable);
    }
    let (notes, keys) = mania_notes(beatmap)?;
    analyze_ppp_mania_notes(&notes, keys, rate)
}

/// Mania PPP pack from playable notes (skips `.osu` parse).
pub fn analyze_ppp_mania_notes(
    notes: &[ManiaNote],
    keys: usize,
    rate: f64,
) -> Result<ChartSystemPack, ChartSystemError> {
    if !rate.is_finite() || !(0.01..=10.0).contains(&rate) {
        return Err(ChartSystemError::InvalidInput);
    }
    if notes.is_empty() || keys == 0 {
        return Err(ChartSystemError::Unrateable);
    }
    let skills = EzPPPMania::calculate(notes, rate);
    let star = skills.get(EzPPPManiaSkillAxis::StarRating);
    if !star.is_finite() || star <= 0.0 {
        return Err(ChartSystemError::Unrateable);
    }
    let axes = vec![ChartAxisValue {
        skill_id: EzPPPManiaSkillAxis::Strain.id(),
        value: skills.get(EzPPPManiaSkillAxis::Strain),
    }];
    let tags = skill_tags_from_axes([(
        EzPPPManiaSkillAxis::Strain.id(),
        skills.get(EzPPPManiaSkillAxis::Strain),
        0.0,
    )]);
    let pp = {
        let value = EzPppPerformance::mania(&skills, notes.len() as i32, false, false);
        (value.is_finite() && value > 0.0).then_some(value)
    };
    Ok(ChartSystemPack {
        system: ChartSystemId::Ppp,
        ruleset_id: GameMode::Mania as i32,
        key_count: Some(keys as i32),
        rate,
        axes,
        tags,
        sr: Some(star),
        pp,
    })
}

fn analyze_ppp_osu(
    beatmap: &OsuBeatmap,
    mods: &[Mod],
    rate: f64,
) -> Result<ChartSystemPack, ChartSystemError> {
    let normalized = normalize(beatmap).map_err(|_| ChartSystemError::ParseFailed)?;
    if normalized.mode != GameMode::Standard {
        return Err(ChartSystemError::Unrateable);
    }
    let stack_leniency = beatmap.general.stack_leniency.unwrap_or(0.7) as f32;
    let playable = OsuBeatmapConverter::convert(&normalized, stack_leniency, mods)
        .map_err(|_| ChartSystemError::CalculationFailed)?;
    let objects: Vec<_> = playable.iter().map(PlayableObject::to_ppp_object).collect();
    let skills = EzPPPOsu::calculate(&objects, mods);
    let star = skills.get(EzPPPOSUSkillMetric::StarRating);
    if !star.is_finite() || star <= 0.0 || is_zero_vector(skills.as_slice()) {
        return Err(ChartSystemError::Unrateable);
    }

    let axes: Vec<_> = EzPPPOSUSkillMetric::ALL
        .iter()
        .copied()
        .filter(|axis| *axis != EzPPPOSUSkillMetric::StarRating)
        .map(|axis| ChartAxisValue {
            skill_id: axis.id(),
            value: skills.get(axis),
        })
        .collect();
    let tags = skill_tags_from_axes(
        EzPPPOSUSkillMetric::ALL
            .iter()
            .copied()
            .filter(|axis| axis.in_radar())
            .map(|axis| (axis.id(), skills.get(axis), 0.0)),
    );

    let circle_count = objects
        .iter()
        .filter(|object| object.kind == OsuPppObjectKind::Circle)
        .count() as i32;
    let total_hits = objects.len() as i32;
    let od = beatmap.difficulty.overall_difficulty.unwrap_or(5.0);
    let great_window = (80.0 - 6.0 * od).max(1.0);
    let pp = {
        let value = EzPppPerformance::osu(
            &skills,
            total_hits,
            circle_count,
            great_window / rate.max(0.01),
            mods.iter().any(|m| matches!(m, Mod::Hidden)),
            mods.iter().any(|m| matches!(m, Mod::Flashlight)),
        );
        (value.is_finite() && value > 0.0).then_some(value)
    };

    Ok(ChartSystemPack {
        system: ChartSystemId::Ppp,
        ruleset_id: GameMode::Standard as i32,
        key_count: None,
        rate,
        axes,
        tags,
        sr: Some(star),
        pp,
    })
}

fn analyze_ppp_taiko(
    beatmap: &OsuBeatmap,
    mods: &[Mod],
    rate: f64,
) -> Result<ChartSystemPack, ChartSystemError> {
    let normalized = normalize(beatmap).map_err(|_| ChartSystemError::ParseFailed)?;
    let notes = TaikoBeatmapConverter::convert(&normalized, mods)
        .map_err(|_| ChartSystemError::CalculationFailed)?;
    if notes.is_empty() {
        return Err(ChartSystemError::Unrateable);
    }
    let skills = EzPPPTaiko::calculate(&notes, rate);
    let star = skills.get(EzPPPTaikoSkillAxis::StarRating);
    if !star.is_finite() || star <= 0.0 {
        return Err(ChartSystemError::Unrateable);
    }
    let axes: Vec<_> = EzPPPTaikoSkillAxis::ALL
        .iter()
        .copied()
        .filter(|axis| *axis != EzPPPTaikoSkillAxis::StarRating)
        .map(|axis| ChartAxisValue {
            skill_id: axis.id(),
            value: skills.get(axis),
        })
        .collect();
    let tags = skill_tags_from_axes(
        EzPPPTaikoSkillAxis::ALL
            .iter()
            .copied()
            .filter(|axis| axis.in_radar())
            .map(|axis| (axis.id(), skills.get(axis), 0.0)),
    );
    let od = beatmap.difficulty.overall_difficulty.unwrap_or(5.0);
    let great = (50.0 - 3.0 * od).max(1.0) / rate.max(0.01);
    let ok = (120.0 - 6.0 * od).max(1.0) / rate.max(0.01);
    let is_convert = beatmap.mode != GameMode::Taiko;
    let pp = {
        let value = EzPppPerformance::taiko(
            &skills,
            notes.len() as i32,
            great,
            ok,
            mods.iter().any(|m| matches!(m, Mod::Hidden)),
            mods.iter().any(|m| matches!(m, Mod::Easy)),
            mods.iter().any(|m| matches!(m, Mod::HardRock)),
            mods.iter().any(|m| matches!(m, Mod::Flashlight)),
            is_convert,
        );
        (value.is_finite() && value > 0.0).then_some(value)
    };
    Ok(ChartSystemPack {
        system: ChartSystemId::Ppp,
        ruleset_id: GameMode::Taiko as i32,
        key_count: None,
        rate,
        axes,
        tags,
        sr: Some(star),
        pp,
    })
}

fn analyze_ppp_catch(
    beatmap: &OsuBeatmap,
    mods: &[Mod],
    rate: f64,
) -> Result<ChartSystemPack, ChartSystemError> {
    let normalized = normalize(beatmap).map_err(|_| ChartSystemError::ParseFailed)?;
    let (objects, combo_objects, half_width) = CatchBeatmapConverter::convert(&normalized, mods)
        .map_err(|_| ChartSystemError::CalculationFailed)?;
    if objects.len() < 2 {
        return Err(ChartSystemError::Unrateable);
    }
    let skills = EzPPPCatch::calculate(&objects, half_width, rate);
    let star = skills.get(EzPPPCatchSkillAxis::StarRating);
    if !star.is_finite() || star <= 0.0 {
        return Err(ChartSystemError::Unrateable);
    }
    let axes = vec![ChartAxisValue {
        skill_id: EzPPPCatchSkillAxis::Movement.id(),
        value: skills.get(EzPPPCatchSkillAxis::Movement),
    }];
    let tags = skill_tags_from_axes([(
        EzPPPCatchSkillAxis::Movement.id(),
        skills.get(EzPPPCatchSkillAxis::Movement),
        0.0,
    )]);
    let ar = beatmap.difficulty.approach_rate.unwrap_or(5.0);
    let pp = {
        let value = EzPppPerformance::catch_chart(
            &skills,
            ar,
            objects.len() as i32,
            combo_objects,
            mods.iter().any(|m| matches!(m, Mod::Hidden)),
            mods.iter().any(|m| matches!(m, Mod::Flashlight)),
            mods.iter().any(|m| matches!(m, Mod::NoFail)),
        );
        (value.is_finite() && value > 0.0).then_some(value)
    };
    Ok(ChartSystemPack {
        system: ChartSystemId::Ppp,
        ruleset_id: GameMode::Catch as i32,
        key_count: None,
        rate,
        axes,
        tags,
        sr: Some(star),
        pp,
    })
}

fn mania_notes(beatmap: &OsuBeatmap) -> Result<(Vec<ManiaNote>, usize), ChartSystemError> {
    let normalized = normalize(beatmap).map_err(|_| ChartSystemError::ParseFailed)?;
    ManiaBeatmapConverter::convert(&normalized, &[]).map_err(|_| ChartSystemError::CalculationFailed)
}

fn rate_mods(rate: f64) -> Vec<Mod> {
    if (rate - 1.0).abs() < f64::EPSILON {
        Vec::new()
    } else {
        vec![Mod::RateAdjust { rate }]
    }
}

fn to_sr_notes(notes: &[ManiaNote], rate: f64) -> Vec<(i32, i32, i32)> {
    let rate = rate.max(0.01);
    notes
        .iter()
        .map(|note| {
            let head = (note.start_time_ms / rate).round() as i32;
            let tail = if note.end_time_ms > note.start_time_ms {
                (note.end_time_ms / rate).round() as i32
            } else {
                -1
            };
            (note.column as i32, head, tail)
        })
        .collect()
}

fn mania_perfect_pp(star_rating: f64, total_hits: i32) -> Option<f64> {
    if !star_rating.is_finite() || star_rating <= 0.0 || total_hits <= 0 {
        return None;
    }
    let mut score = ScoreInfo {
        max_combo: total_hits,
        accuracy: 1.0,
        ..ScoreInfo::default()
    };
    score.statistics.set(HitResult::Perfect, total_hits);
    let attributes = ManiaDifficultyAttributes {
        mods: Vec::new(),
        star_rating,
        max_combo: total_hits,
    };
    let pp = ManiaPerformanceCalculator::calculate(&score, &attributes);
    (pp.total.is_finite() && pp.total > 0.0).then_some(pp.total)
}

fn skill_tags_from_axes(
    axes: impl IntoIterator<Item = (&'static str, f64, f64)>,
) -> Vec<ChartTagValue> {
    let eligible: Vec<_> = axes
        .into_iter()
        .filter(|(_, value, minimum)| value.is_finite() && *value > 0.0 && *value >= *minimum)
        .collect();
    let shared_maximum = eligible
        .iter()
        .map(|(_, value, _)| *value)
        .fold(0.0_f64, f64::max);
    let mut tags: Vec<_> = eligible
        .into_iter()
        .map(|(id, value, _)| ChartTagValue {
            tag_id: id,
            value,
            relative: if shared_maximum > 0.0 {
                value / shared_maximum
            } else {
                0.0
            },
        })
        .collect();
    tags.sort_by(|left, right| {
        right
            .relative
            .total_cmp(&left.relative)
            .then_with(|| left.tag_id.cmp(&right.tag_id))
    });
    tags.truncate(MAX_CHART_TAGS);
    tags
}

fn is_zero_vector(values: &[f64]) -> bool {
    values.iter().all(|value| *value == 0.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mania_fixture() -> &'static [u8] {
        include_bytes!("../tests/fixtures/mania-diffcalc-test.osu")
    }

    #[test]
    fn mina_pack_returns_axes_tags_and_sr_pp() {
        let pack = analyze_chart_system(mania_fixture(), ChartSystemId::Mina, 1.0, None).unwrap();
        assert_eq!(pack.system, ChartSystemId::Mina);
        assert_eq!(pack.system.storage_id(), "mina");
        assert_eq!(pack.axes.len(), 8);
        assert_eq!(pack.axes[0].skill_id, "overall");
        assert!(pack.sr.unwrap() > 0.0);
        assert!(pack.pp.unwrap() > 0.0);
        assert!(!pack.tags.is_empty());
        assert!(pack.tags.iter().all(|tag| tag.relative > 0.0 && tag.relative <= 1.0 + 1e-9));
    }

    #[test]
    fn ssr_pack_returns_sunny_axes_and_ratings() {
        let pack = analyze_chart_system(mania_fixture(), ChartSystemId::Ssr, 1.0, None).unwrap();
        assert_eq!(pack.system.storage_id(), "ssr");
        assert_eq!(pack.axes.len(), 6);
        assert_eq!(pack.axes[0].skill_id, "bracket");
        assert!(pack.sr.unwrap() > 0.0);
        assert!(pack.pp.unwrap() > 0.0);
    }

    #[test]
    fn keypattern_pack_has_null_sr_pp_and_ezpattern_id() {
        let pack =
            analyze_chart_system(mania_fixture(), ChartSystemId::KeyPattern, 1.0, None).unwrap();
        assert_eq!(pack.system.storage_id(), "ezpattern");
        assert_eq!(pack.axes.len(), 5);
        assert_eq!(pack.axes[0].skill_id, "Bracket");
        assert!(pack.sr.is_none());
        assert!(pack.pp.is_none());
        assert!(!pack.tags.is_empty());
    }

    #[test]
    fn ppp_mania_pack_returns_strain_and_scalars() {
        let pack = analyze_chart_system(mania_fixture(), ChartSystemId::Ppp, 1.0, Some(3)).unwrap();
        assert_eq!(pack.system.storage_id(), "ppp");
        assert_eq!(pack.axes.len(), 1);
        assert_eq!(pack.axes[0].skill_id, "strain");
        assert!(pack.sr.unwrap() > 0.0);
        assert!(pack.pp.unwrap() > 0.0);
    }

    #[test]
    fn unsupported_ruleset_is_unrateable_not_transient() {
        let osu = include_bytes!("../tests/fixtures/osu-diffcalc-test.osu");
        let err = analyze_chart_system(osu, ChartSystemId::Mina, 1.0, None).unwrap_err();
        assert_eq!(err, ChartSystemError::Unrateable);
        assert_eq!(err.status(), -6);
    }

    #[test]
    fn ppp_osu_pack_returns_metric_axes_and_scalars() {
        let osu = include_bytes!("../tests/fixtures/osu-diffcalc-test.osu");
        let pack = analyze_chart_system(osu, ChartSystemId::Ppp, 1.0, Some(0)).unwrap();
        assert_eq!(pack.system.storage_id(), "ppp");
        assert_eq!(pack.ruleset_id, 0);
        assert!(pack.key_count.is_none());
        assert!(pack.axes.iter().any(|axis| axis.skill_id == "aim"));
        assert!(pack.axes.iter().all(|axis| axis.skill_id != "star_rating"));
        assert!(pack.sr.unwrap() > 0.0);
        assert!(pack.pp.unwrap() > 0.0);
    }
}

#ifndef EZ2LAZER_SKILL_ANALYZER_H
#define EZ2LAZER_SKILL_ANALYZER_H

#include <stddef.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

/* Legacy UTF-8 file-path API. The path is exactly length bytes and is not NUL-terminated. */
double ez_calculate_sr_for_file(const char *path_utf8, size_t length);

typedef struct EzSrNote {
    int32_t col;
    int32_t head;
    int32_t tail; /* -1 for a tap; all times are milliseconds. */
} EzSrNote;

typedef struct EzSrResult {
    double sr;
    double components[6]; /* Legacy field name: independent Bracket, Jack, Burst, LN Hold, LN Release, Anchor skills. */
    uint32_t component_count;
} EzSrResult;

typedef struct EzSrConfig {
    double rescale_threshold;
    double ln_multiplier;
} EzSrConfig;

enum EzSrStatus {
    EZ_SR_OK = 0,
    EZ_SR_ERR_NULL = -1,
    EZ_SR_ERR_KEY_COUNT = -2,
    EZ_SR_ERR_CROSS_MATRIX = -3,
    EZ_SR_ERR_COMPUTE = -4
};

/* `notes` has count entries; `cross` has key_count + 1 doubles; `out` is written on success. */
int32_t ez_calculate_sr(const EzSrNote *notes, size_t count, int32_t key_count, double od,
                        const double *cross, EzSrConfig config, EzSrResult *out);
/* Returns a process-lifetime matrix pointer, or NULL for unsupported key counts (valid: 1..18). */
const double *ez_get_sr_cross_matrix(int32_t key_count);
size_t ez_get_sr_cross_matrix_length(int32_t key_count);

typedef struct EzChartDifficulty {
    double star_rating;
    int32_t max_combo;
    int32_t ruleset_id; /* Standard=0, Taiko=1, Catch=2, Mania=3. */
} EzChartDifficulty;

typedef struct EzMinaAxes {
    double axes[8]; /* Overall, Stream, Jumpstream, Handstream, Stamina, Jack, Chordjack, Technical. */
} EzMinaAxes;

typedef struct EzCsiPatternValue {
    uint32_t pattern_id;
    double score;
    double confidence;
} EzCsiPatternValue;

enum EzCsiPatternId {
    EZ_CSI_RC_CHORDSTREAM = 0,
    EZ_CSI_RC_BRACKET = 1,
    EZ_CSI_RC_DELAY = 2,
    EZ_CSI_RC_STREAM = 3,
    EZ_CSI_RC_JACK = 4,
    EZ_CSI_RC_TECH = 5,
    EZ_CSI_RC_LN = 6,
    EZ_CSI_RC_CHORDJACK = 7,
    EZ_CSI_RC_SPEEDJACK = 8,
    EZ_CSI_RC_HANDJACK = 9,
    EZ_CSI_RC_JUMPSTREAM = 10,
    EZ_CSI_RC_HANDSTREAM = 11,
    EZ_CSI_RC_DUMPSTREAM = 12,
    EZ_CSI_RC_QUADSTREAM = 13,
    EZ_CSI_LN_DENSITY = 0x100,
    EZ_CSI_LN_OVERLAP = 0x101,
    EZ_CSI_LN_RELEASE = 0x102,
    EZ_CSI_LN_CHORD = 0x103,
    EZ_CSI_LN_HOLD_P90 = 0x104,
    EZ_CSI_LN_GENERAL = 0x105,
    EZ_CSI_LN_INVERSE = 0x106,
    EZ_CSI_LN_RELEASE_SUBTYPE = 0x107,
    EZ_CSI_LN_TECH = 0x108,
    EZ_CSI_PATTERN_LN_AGGREGATE = 0x200
};

typedef struct EzCsiAnalysis {
    uint32_t key_count;
    uint32_t note_count;
    double duration_ms;
    double metrics[51];
    uint32_t selected_pattern_count;
    uint32_t all_pattern_count;
    uint32_t primary_pattern_id; /* UINT32_MAX when no primary pattern exists. */
    uint32_t warnings; /* Bit 0: too little source-note data. */
    EzCsiPatternValue selected_patterns[32];
    EzCsiPatternValue all_patterns[32];
} EzCsiAnalysis;

/* EzCsiAnalysis.metrics indices follow this enum in order. */
enum EzCsiMetricIndex {
    EZ_CSI_METRIC_KEY_COUNT = 0,
    EZ_CSI_METRIC_NOTE_COUNT = 1,
    EZ_CSI_METRIC_DURATION_MS = 2,
    EZ_CSI_METRIC_HOLD_RATIO = 3,
    EZ_CSI_METRIC_CHORD_RATIO = 4,
    EZ_CSI_METRIC_TWO_NOTE_CHORD_RATIO = 5,
    EZ_CSI_METRIC_PEAK_NPS_1S = 6,
    EZ_CSI_METRIC_PEAK_NPS_5S = 7,
    EZ_CSI_METRIC_NPS_5S_P50 = 8,
    EZ_CSI_METRIC_NPS_5S_P90 = 9,
    EZ_CSI_METRIC_NPS_5S_P95 = 10,
    EZ_CSI_METRIC_SUSTAINED_NPS_10S = 11,
    EZ_CSI_METRIC_SUSTAINED_NPS_30S = 12,
    EZ_CSI_METRIC_SUSTAINED_NPS_60S = 13,
    EZ_CSI_METRIC_ACTIVE_NPS = 14,
    EZ_CSI_METRIC_LONG_GAP_RATIO = 15,
    EZ_CSI_METRIC_LONG_GAP_COUNT = 16,
    EZ_CSI_METRIC_JACK_PRESSURE = 17,
    EZ_CSI_METRIC_STREAM_PRESSURE = 18,
    EZ_CSI_METRIC_JUMPSTREAM_PRESSURE = 19,
    EZ_CSI_METRIC_CHORDJACK_PRESSURE = 20,
    EZ_CSI_METRIC_CHORD_COLUMN_OVERLAP_RATIO = 21,
    EZ_CSI_METRIC_ADJACENT_COLUMN_REHIT_SHARE = 22,
    EZ_CSI_METRIC_TWO_BACK_COLUMN_REHIT_SHARE = 23,
    EZ_CSI_METRIC_TWO_BACK_COLUMN_REHIT_EXCESS = 24,
    EZ_CSI_METRIC_TECH_PRESSURE = 25,
    EZ_CSI_METRIC_ROW_BURST_PRESSURE = 26,
    EZ_CSI_METRIC_FAST_ROW_RATIO = 27,
    EZ_CSI_METRIC_ROW_INTERVAL_ENTROPY = 28,
    EZ_CSI_METRIC_OFF_GRID_ROW_SHARE = 29,
    EZ_CSI_METRIC_PATTERN_VARIETY = 30,
    EZ_CSI_METRIC_ROW_PATTERN_ENTROPY = 31,
    EZ_CSI_METRIC_ROW_PATTERN_VARIETY = 32,
    EZ_CSI_METRIC_REPEATED_ROW_PATTERN_RATIO = 33,
    EZ_CSI_METRIC_ALTERNATING_ROW_PATTERN_RATIO = 34,
    EZ_CSI_METRIC_ROW_PATTERN_CHANGE_RATE = 35,
    EZ_CSI_METRIC_ROW_MOTIF_REPEAT_RATIO = 36,
    EZ_CSI_METRIC_RHYTHM_MOTIF_REPEAT_RATIO = 37,
    EZ_CSI_METRIC_ADJACENT_MOTIF_REPEAT_RATIO = 38,
    EZ_CSI_METRIC_STRAIN_SPIKINESS = 39,
    EZ_CSI_METRIC_SUSTAINED_PRESSURE_RATIO = 40,
    EZ_CSI_METRIC_ANCHOR_PRESSURE = 41,
    EZ_CSI_METRIC_LN_RELEASE_PRESSURE = 42,
    EZ_CSI_METRIC_LN_DENSITY = 43,
    EZ_CSI_METRIC_LN_OVERLAP_PRESSURE = 44,
    EZ_CSI_METRIC_LN_CHORD_PRESSURE = 45,
    EZ_CSI_METRIC_LN_HOLD_DURATION_AVG = 46,
    EZ_CSI_METRIC_LN_HOLD_DURATION_P90 = 47,
    EZ_CSI_METRIC_CHORD_SIZE_CHANGE_RATE = 48,
    EZ_CSI_METRIC_DIRECTION_CHANGE_RATE = 49,
    EZ_CSI_METRIC_STAMINA_PRESSURE = 50
};

typedef struct EzScoreInput {
    int32_t statistics[18]; /* Perfect, Great, Good, Ok, Meh, Miss, Geki, Katu, LargeTickHit, LargeTickMiss, SmallTickHit, SmallTickMiss, SliderTailHit, SliderTailMiss, IgnoreHit, IgnoreMiss, StrongGreat, StrongOk. */
    int32_t max_combo;
    int64_t total_score;
    int64_t legacy_total_score;
    double accuracy; /* 0..1 fraction. */
    uint32_t classic_slider_accuracy; /* 0=default, 1=force classic, 2=disable. */
    uint32_t difficulty_adjustment_mask; /* HP, CS, OD, AR, slider multiplier, slider tick rate. */
    double difficulty_adjustment_values[6];
} EzScoreInput;

typedef struct EzScorePerformance {
    int32_t ruleset_id;
    int32_t max_combo;
    double difficulty_star_rating;
    double total;
    double difficulty;
    double aim;
    double speed;
    double accuracy_pp;
    double flashlight;
    double reading;
    double effective_miss_count;
    double speed_deviation;
    double combo_based_estimated_miss_count;
    double score_based_estimated_miss_count;
    double aim_estimated_slider_breaks;
    double speed_estimated_slider_breaks;
    double estimated_unstable_rate;
} EzScorePerformance;

typedef struct EzTargetChartDifficulty {
    double star_rating;
    int32_t max_combo;
    int32_t source_ruleset_id;
    int32_t target_ruleset_id;
} EzTargetChartDifficulty;

enum EzAnalysisStatus {
    EZ_ANALYSIS_OK = 0,
    EZ_ANALYSIS_INVALID_INPUT = -1,
    EZ_ANALYSIS_PARSE_FAILED = -2,
    EZ_ANALYSIS_UNSUPPORTED = -3,
    EZ_ANALYSIS_CALCULATION_FAILED = -4,
    EZ_ANALYSIS_ENGINE_FAILED = -5,
    /* Permanently unrateable for this system (unsupported keymode / zero vector). Host may settle. */
    EZ_ANALYSIS_UNRATEABLE = -6
};

enum EzChartSystemId {
    EZ_CHART_SYSTEM_MINA = 0,       /* storage id: mina */
    EZ_CHART_SYSTEM_SSR = 1,        /* storage id: ssr */
    EZ_CHART_SYSTEM_KEYPATTERN = 2, /* storage id: ezpattern */
    EZ_CHART_SYSTEM_PPP = 3         /* storage id: ppp */
};

#define EZ_CHART_SKILL_ID_CAPACITY 48
#define EZ_MAX_CHART_AXES 16
#define EZ_MAX_CHART_TAGS 16
#define EZ_CHART_PACK_HAS_SR 1u
#define EZ_CHART_PACK_HAS_PP 2u

typedef struct EzChartSkillAxisValue {
    char skill_id[EZ_CHART_SKILL_ID_CAPACITY]; /* NUL-terminated UTF-8. */
    double value;
} EzChartSkillAxisValue;

/* Skill-tag product for one system. Not CSI pattern classification. */
typedef struct EzChartSkillTagValue {
    char tag_id[EZ_CHART_SKILL_ID_CAPACITY];
    double value;
    double relative; /* 0..1 relative strength within the taggable axes. */
} EzChartSkillTagValue;

/*
 * Chart-side pack for one analysis system: axes + skill tags + optional SR/PP.
 * key_count is -1 when the system is not mania-sliced.
 * flags bit0 = has_sr, bit1 = has_pp. KeyPattern clears both.
 */
typedef struct EzChartSystemPack {
    int32_t system;
    int32_t ruleset_id;
    int32_t key_count;
    uint32_t flags;
    double rate;
    double sr;
    double pp;
    uint32_t axis_count;
    uint32_t tag_count;
    EzChartSkillAxisValue axes[EZ_MAX_CHART_AXES];
    EzChartSkillTagValue tags[EZ_MAX_CHART_TAGS];
} EzChartSystemPack;

enum EzConversionStatus {
    EZ_CONVERSION_OK = 0,
    EZ_CONVERSION_INVALID_INPUT = -1,
    EZ_CONVERSION_PARSE_FAILED = -2,
    EZ_CONVERSION_UNSUPPORTED = -3,
    EZ_CONVERSION_CALCULATION_FAILED = -4
};

enum EzModFlag {
    EZ_MOD_NO_FAIL = 1ULL << 0,
    EZ_MOD_EASY = 1ULL << 1,
    EZ_MOD_TOUCH_DEVICE = 1ULL << 2,
    EZ_MOD_HIDDEN = 1ULL << 3,
    EZ_MOD_HARD_ROCK = 1ULL << 4,
    EZ_MOD_SUDDEN_DEATH = 1ULL << 5,
    EZ_MOD_PERFECT = 1ULL << 6,
    EZ_MOD_DOUBLE_TIME = 1ULL << 7,
    EZ_MOD_NIGHTCORE = 1ULL << 8,
    EZ_MOD_HALF_TIME = 1ULL << 9,
    EZ_MOD_DAYCORE = 1ULL << 10,
    EZ_MOD_FLASHLIGHT = 1ULL << 11,
    EZ_MOD_RELAX = 1ULL << 12,
    EZ_MOD_AUTOPILOT = 1ULL << 13,
    EZ_MOD_SPUN_OUT = 1ULL << 14,
    EZ_MOD_AUTOPLAY = 1ULL << 15,
    EZ_MOD_SCORE_V2 = 1ULL << 16,
    EZ_MOD_MIRROR = 1ULL << 17,
    EZ_MOD_CLASSIC = 1ULL << 18
};

int32_t ez_calculate_chart_difficulty(const uint8_t *input, size_t length,
                                      double clock_rate, EzChartDifficulty *out);
int32_t ez_calculate_score_performance(const uint8_t *input, size_t length, double rate,
                                       uint64_t mod_flags, const EzScoreInput *score,
                                       EzScorePerformance *out);
int32_t ez_calculate_mina_chart_axes(const uint8_t *input, size_t length, float rate,
                                     EzMinaAxes *out);
int32_t ez_analyze_csi_chart(const uint8_t *input, size_t length, double bpm, double rate,
                             EzCsiAnalysis *out);
int32_t ez_calculate_chart_difficulty_for_ruleset(const uint8_t *input, size_t length,
                                                  int32_t target_ruleset_id, double clock_rate,
                                                  EzTargetChartDifficulty *out);

/* Unified chart-system pack API. ruleset_id may be -1 to use the beatmap's native ruleset (PPP). */
int32_t ez_analyze_chart_system(const uint8_t *input, size_t length, int32_t system, double rate,
                                int32_t ruleset_id, EzChartSystemPack *out);
int32_t ez_analyze_mina(const uint8_t *input, size_t length, double rate, EzChartSystemPack *out);
int32_t ez_analyze_ssr(const uint8_t *input, size_t length, double rate, EzChartSystemPack *out);
int32_t ez_analyze_keypattern(const uint8_t *input, size_t length, double rate,
                              EzChartSystemPack *out);
int32_t ez_analyze_ppp(const uint8_t *input, size_t length, double rate, int32_t ruleset_id,
                       EzChartSystemPack *out);

/* Typed note / row ABI: skip host .osu encode and library parse. */
typedef struct EzManiaNote {
    double start_time_ms;
    double end_time_ms;
    int32_t column;
    int32_t _pad;
} EzManiaNote;

typedef struct EzMinaRow {
    uint32_t column_mask;
    float time_seconds;
} EzMinaRow;

typedef struct EzTimingPoint {
    double time_ms;
    double beat_length_ms;
} EzTimingPoint;

int32_t ez_analyze_mina_rows(const EzMinaRow *rows, size_t count, int32_t key_count, double rate,
                             EzChartSystemPack *out);
int32_t ez_analyze_ssr_notes(const EzManiaNote *notes, size_t count, int32_t key_count, double od,
                             double rate, EzChartSystemPack *out);
int32_t ez_analyze_keypattern_notes(const EzManiaNote *notes, size_t count, int32_t key_count,
                                    const EzTimingPoint *timing_points, size_t timing_count,
                                    double rate, EzChartSystemPack *out);
int32_t ez_analyze_ppp_mania_notes(const EzManiaNote *notes, size_t count, int32_t key_count,
                                   double rate, EzChartSystemPack *out);
int32_t ez_analyze_csi_notes(const EzManiaNote *notes, size_t count, int32_t key_count, double bpm,
                             const EzTimingPoint *timing_points, size_t timing_count, double rate,
                             EzCsiAnalysis *out);

#ifdef __cplusplus
}
#endif

#if defined(__cplusplus)
#define EZ2LAZER_STATIC_ASSERT(condition, message) static_assert(condition, message)
#else
#define EZ2LAZER_STATIC_ASSERT(condition, message) _Static_assert(condition, message)
#endif

EZ2LAZER_STATIC_ASSERT(sizeof(EzSrNote) == 12, "EzSrNote ABI size");
EZ2LAZER_STATIC_ASSERT(sizeof(EzSrResult) == 64, "EzSrResult ABI size");
EZ2LAZER_STATIC_ASSERT(sizeof(EzSrConfig) == 16, "EzSrConfig ABI size");
EZ2LAZER_STATIC_ASSERT(sizeof(EzChartDifficulty) == 16, "EzChartDifficulty ABI size");
EZ2LAZER_STATIC_ASSERT(sizeof(EzMinaAxes) == 64, "EzMinaAxes ABI size");
EZ2LAZER_STATIC_ASSERT(sizeof(EzCsiPatternValue) == 24, "EzCsiPatternValue ABI size");
EZ2LAZER_STATIC_ASSERT(sizeof(EzCsiAnalysis) == 1976, "EzCsiAnalysis ABI size");
EZ2LAZER_STATIC_ASSERT(sizeof(EzScoreInput) == 160, "EzScoreInput ABI size");
EZ2LAZER_STATIC_ASSERT(sizeof(EzScorePerformance) == 128, "EzScorePerformance ABI size");
EZ2LAZER_STATIC_ASSERT(sizeof(EzTargetChartDifficulty) == 24, "EzTargetChartDifficulty ABI size");
EZ2LAZER_STATIC_ASSERT(sizeof(EzChartSkillAxisValue) == 56, "EzChartSkillAxisValue ABI size");
EZ2LAZER_STATIC_ASSERT(sizeof(EzChartSkillTagValue) == 64, "EzChartSkillTagValue ABI size");
EZ2LAZER_STATIC_ASSERT(sizeof(EzChartSystemPack) == 1968, "EzChartSystemPack ABI size");
EZ2LAZER_STATIC_ASSERT(sizeof(EzManiaNote) == 24, "EzManiaNote ABI size");
EZ2LAZER_STATIC_ASSERT(sizeof(EzMinaRow) == 8, "EzMinaRow ABI size");
EZ2LAZER_STATIC_ASSERT(sizeof(EzTimingPoint) == 16, "EzTimingPoint ABI size");
EZ2LAZER_STATIC_ASSERT(offsetof(EzCsiAnalysis, metrics) == 16, "EzCsiAnalysis.metrics ABI offset");
EZ2LAZER_STATIC_ASSERT(offsetof(EzCsiAnalysis, selected_patterns) == 440, "EzCsiAnalysis.selected_patterns ABI offset");
EZ2LAZER_STATIC_ASSERT(offsetof(EzCsiAnalysis, all_patterns) == 1208, "EzCsiAnalysis.all_patterns ABI offset");
EZ2LAZER_STATIC_ASSERT(offsetof(EzScoreInput, difficulty_adjustment_values) == 112, "EzScoreInput.difficulty_adjustment_values ABI offset");
EZ2LAZER_STATIC_ASSERT(offsetof(EzChartSystemPack, rate) == 16, "EzChartSystemPack.rate ABI offset");
EZ2LAZER_STATIC_ASSERT(offsetof(EzChartSystemPack, axes) == 48, "EzChartSystemPack.axes ABI offset");
EZ2LAZER_STATIC_ASSERT(offsetof(EzChartSystemPack, tags) == 944, "EzChartSystemPack.tags ABI offset");

#undef EZ2LAZER_STATIC_ASSERT
#endif

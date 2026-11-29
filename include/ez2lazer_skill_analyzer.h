#ifndef EZ2LAZER_SKILL_ANALYZER_H
#define EZ2LAZER_SKILL_ANALYZER_H

#include <stddef.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

/* Legacy UTF-8 file-path API. The path is exactly length bytes and is not NUL-terminated. */
double calculate_sr_from_osu_file(const char *path_utf8, size_t length);

typedef struct EzSrNote {
    int32_t col;
    int32_t head;
    int32_t tail; /* -1 for a tap; all times are milliseconds. */
} EzSrNote;

typedef struct EzSrResult {
    double sr;
    double components[6]; /* Bracket, Jack, Burst, LongNoteUsage, LongNoteRelease, Anchor. */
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
int32_t ez_sr_calculate(const EzSrNote *notes, size_t count, int32_t key_count, double od,
                        const double *cross, EzSrConfig config, EzSrResult *out);
/* Returns a process-lifetime matrix pointer, or NULL for unsupported key counts (valid: 1..18). */
const double *ez_sr_cross_matrix(int32_t key_count);
size_t ez_sr_cross_matrix_len(int32_t key_count);

typedef struct EzChartDifficultyV1 {
    double star_rating;
    int32_t max_combo;
    int32_t ruleset_id; /* Standard=0, Taiko=1, Catch=2, Mania=3. */
} EzChartDifficultyV1;

typedef struct EzMinaAxesV1 {
    double axes[8]; /* Overall, Stream, Jumpstream, Handstream, Stamina, Jack, Chordjack, Technical. */
} EzMinaAxesV1;

typedef struct EzCsiPatternValueV1 {
    uint32_t pattern_id;
    double score;
    double confidence;
} EzCsiPatternValueV1;

enum EzCsiPatternIdV1 {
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

typedef struct EzCsiAnalysisV1 {
    uint32_t key_count;
    uint32_t note_count;
    double duration_ms;
    double metrics[51];
    uint32_t selected_pattern_count;
    uint32_t all_pattern_count;
    uint32_t primary_pattern_id; /* UINT32_MAX when no primary pattern exists. */
    uint32_t warnings; /* Bit 0: too little source-note data. */
    EzCsiPatternValueV1 selected_patterns[32];
    EzCsiPatternValueV1 all_patterns[32];
} EzCsiAnalysisV1;

/* EzCsiAnalysisV1.metrics indices follow this enum in order. */
enum EzCsiMetricIndexV1 {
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

typedef struct EzScoreInputV1 {
    int32_t statistics[18]; /* Perfect, Great, Good, Ok, Meh, Miss, Geki, Katu, LargeTickHit, LargeTickMiss, SmallTickHit, SmallTickMiss, SliderTailHit, SliderTailMiss, IgnoreHit, IgnoreMiss, StrongGreat, StrongOk. */
    int32_t max_combo;
    int64_t total_score;
    int64_t legacy_total_score;
    double accuracy; /* 0..1 fraction. */
    uint32_t classic_slider_accuracy; /* 0=default, 1=force classic, 2=disable. */
    uint32_t difficulty_adjustment_mask; /* HP, CS, OD, AR, slider multiplier, slider tick rate. */
    double difficulty_adjustment_values[6];
} EzScoreInputV1;

typedef struct EzScorePerformanceV1 {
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
} EzScorePerformanceV1;

typedef struct EzTargetChartDifficultyV1 {
    double star_rating;
    int32_t max_combo;
    int32_t source_ruleset_id;
    int32_t target_ruleset_id;
} EzTargetChartDifficultyV1;

enum EzAnalysisStatus {
    EZ_ANALYSIS_OK = 0,
    EZ_ANALYSIS_INVALID_INPUT = -1,
    EZ_ANALYSIS_PARSE_FAILED = -2,
    EZ_ANALYSIS_UNSUPPORTED = -3,
    EZ_ANALYSIS_CALCULATION_FAILED = -4,
    EZ_ANALYSIS_ENGINE_FAILED = -5
};

enum EzConversionStatus {
    EZ_CONVERSION_OK = 0,
    EZ_CONVERSION_INVALID_INPUT = -1,
    EZ_CONVERSION_PARSE_FAILED = -2,
    EZ_CONVERSION_UNSUPPORTED = -3,
    EZ_CONVERSION_CALCULATION_FAILED = -4
};

enum EzModFlagV1 {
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

int32_t ez_chart_difficulty_from_bytes_v1(const uint8_t *input, size_t length, double clock_rate,
                                           EzChartDifficultyV1 *out);
int32_t ez_score_performance_from_bytes_v1(const uint8_t *input, size_t length, double rate,
                                            uint64_t mod_flags, const EzScoreInputV1 *score,
                                            EzScorePerformanceV1 *out);
int32_t ez_mina_chart_axes_from_bytes_v1(const uint8_t *input, size_t length, float rate,
                                         EzMinaAxesV1 *out);
int32_t ez_csi_chart_analysis_from_bytes_v1(const uint8_t *input, size_t length, double bpm,
                                            double rate, EzCsiAnalysisV1 *out);
int32_t ez_chart_difficulty_for_ruleset_from_bytes_v1(const uint8_t *input, size_t length,
                                                       int32_t target_ruleset_id, double clock_rate,
                                                       EzTargetChartDifficultyV1 *out);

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
EZ2LAZER_STATIC_ASSERT(sizeof(EzChartDifficultyV1) == 16, "EzChartDifficultyV1 ABI size");
EZ2LAZER_STATIC_ASSERT(sizeof(EzMinaAxesV1) == 64, "EzMinaAxesV1 ABI size");
EZ2LAZER_STATIC_ASSERT(sizeof(EzCsiPatternValueV1) == 24, "EzCsiPatternValueV1 ABI size");
EZ2LAZER_STATIC_ASSERT(sizeof(EzCsiAnalysisV1) == 1976, "EzCsiAnalysisV1 ABI size");
EZ2LAZER_STATIC_ASSERT(sizeof(EzScoreInputV1) == 160, "EzScoreInputV1 ABI size");
EZ2LAZER_STATIC_ASSERT(sizeof(EzScorePerformanceV1) == 128, "EzScorePerformanceV1 ABI size");
EZ2LAZER_STATIC_ASSERT(sizeof(EzTargetChartDifficultyV1) == 24, "EzTargetChartDifficultyV1 ABI size");
EZ2LAZER_STATIC_ASSERT(offsetof(EzCsiAnalysisV1, metrics) == 16, "EzCsiAnalysisV1.metrics ABI offset");
EZ2LAZER_STATIC_ASSERT(offsetof(EzCsiAnalysisV1, selected_patterns) == 440, "EzCsiAnalysisV1.selected_patterns ABI offset");
EZ2LAZER_STATIC_ASSERT(offsetof(EzCsiAnalysisV1, all_patterns) == 1208, "EzCsiAnalysisV1.all_patterns ABI offset");
EZ2LAZER_STATIC_ASSERT(offsetof(EzScoreInputV1, difficulty_adjustment_values) == 112, "EzScoreInputV1.difficulty_adjustment_values ABI offset");

#undef EZ2LAZER_STATIC_ASSERT
#endif
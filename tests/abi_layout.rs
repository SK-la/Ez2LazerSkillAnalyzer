use std::mem::{align_of, offset_of, size_of};

use rust_sr_calculator::analysis_ffi::{
    EzChartDifficultyV1, EzCsiAnalysisV1, EzCsiPatternValueV1, EzMinaAxesV1, EzScoreInputV1,
    EzScorePerformanceV1,
};
use rust_sr_calculator::conversion_ffi::EzTargetChartDifficultyV1;
use rust_sr_calculator::ffi::{EzSrConfig, EzSrNote, EzSrResult};

#[test]
fn exported_struct_layouts_match_the_published_c_abi() {
    assert_eq!((size_of::<EzSrNote>(), align_of::<EzSrNote>()), (12, 4));
    assert_eq!((size_of::<EzSrResult>(), align_of::<EzSrResult>()), (64, 8));
    assert_eq!((size_of::<EzSrConfig>(), align_of::<EzSrConfig>()), (16, 8));
    assert_eq!(
        (
            size_of::<EzChartDifficultyV1>(),
            align_of::<EzChartDifficultyV1>()
        ),
        (16, 8)
    );
    assert_eq!(
        (size_of::<EzMinaAxesV1>(), align_of::<EzMinaAxesV1>()),
        (64, 8)
    );
    assert_eq!(
        (
            size_of::<EzCsiPatternValueV1>(),
            align_of::<EzCsiPatternValueV1>()
        ),
        (24, 8)
    );
    assert_eq!(
        (size_of::<EzCsiAnalysisV1>(), align_of::<EzCsiAnalysisV1>()),
        (1976, 8)
    );
    assert_eq!(
        (size_of::<EzScoreInputV1>(), align_of::<EzScoreInputV1>()),
        (160, 8)
    );
    assert_eq!(
        (
            size_of::<EzScorePerformanceV1>(),
            align_of::<EzScorePerformanceV1>()
        ),
        (128, 8)
    );
    assert_eq!(
        (
            size_of::<EzTargetChartDifficultyV1>(),
            align_of::<EzTargetChartDifficultyV1>()
        ),
        (24, 8)
    );

    assert_eq!(offset_of!(EzCsiAnalysisV1, metrics), 16);
    assert_eq!(offset_of!(EzCsiAnalysisV1, selected_pattern_count), 424);
    assert_eq!(offset_of!(EzCsiAnalysisV1, selected_patterns), 440);
    assert_eq!(offset_of!(EzCsiAnalysisV1, all_patterns), 1208);
    assert_eq!(offset_of!(EzScoreInputV1, max_combo), 72);
    assert_eq!(offset_of!(EzScoreInputV1, total_score), 80);
    assert_eq!(
        offset_of!(EzScoreInputV1, difficulty_adjustment_values),
        112
    );
    assert_eq!(offset_of!(EzScorePerformanceV1, difficulty_star_rating), 8);
    assert_eq!(offset_of!(EzTargetChartDifficultyV1, source_ruleset_id), 12);
    assert_eq!(offset_of!(EzTargetChartDifficultyV1, target_ruleset_id), 16);
}

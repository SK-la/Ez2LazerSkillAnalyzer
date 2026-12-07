use std::mem::{align_of, offset_of, size_of};

use rust_sr_calculator::analysis_ffi::{
    EzChartDifficulty, EzChartSkillAxisValue, EzChartSkillTagValue, EzChartSystemPack,
    EzCsiAnalysis, EzCsiPatternValue, EzManiaNote, EzMinaAxes, EzMinaRow, EzScoreInput,
    EzScorePerformance, EzTimingPoint,
};
use rust_sr_calculator::conversion_ffi::EzTargetChartDifficulty;
use rust_sr_calculator::ffi::{EzSrConfig, EzSrNote, EzSrResult};

#[test]
fn exported_struct_layouts_match_the_published_c_abi() {
    assert_eq!((size_of::<EzSrNote>(), align_of::<EzSrNote>()), (12, 4));
    assert_eq!((size_of::<EzSrResult>(), align_of::<EzSrResult>()), (64, 8));
    assert_eq!((size_of::<EzSrConfig>(), align_of::<EzSrConfig>()), (16, 8));
    assert_eq!(
        (
            size_of::<EzChartDifficulty>(),
            align_of::<EzChartDifficulty>()
        ),
        (16, 8)
    );
    assert_eq!(
        (size_of::<EzMinaAxes>(), align_of::<EzMinaAxes>()),
        (64, 8)
    );
    assert_eq!(
        (
            size_of::<EzCsiPatternValue>(),
            align_of::<EzCsiPatternValue>()
        ),
        (24, 8)
    );
    assert_eq!(
        (size_of::<EzCsiAnalysis>(), align_of::<EzCsiAnalysis>()),
        (1976, 8)
    );
    assert_eq!(
        (size_of::<EzScoreInput>(), align_of::<EzScoreInput>()),
        (160, 8)
    );
    assert_eq!(
        (
            size_of::<EzScorePerformance>(),
            align_of::<EzScorePerformance>()
        ),
        (128, 8)
    );
    assert_eq!(
        (
            size_of::<EzTargetChartDifficulty>(),
            align_of::<EzTargetChartDifficulty>()
        ),
        (24, 8)
    );
    assert_eq!(
        (
            size_of::<EzChartSkillAxisValue>(),
            align_of::<EzChartSkillAxisValue>()
        ),
        (56, 8)
    );
    assert_eq!(
        (
            size_of::<EzChartSkillTagValue>(),
            align_of::<EzChartSkillTagValue>()
        ),
        (64, 8)
    );
    assert_eq!(
        (
            size_of::<EzChartSystemPack>(),
            align_of::<EzChartSystemPack>()
        ),
        (1968, 8)
    );
    assert_eq!((size_of::<EzManiaNote>(), align_of::<EzManiaNote>()), (24, 8));
    assert_eq!((size_of::<EzMinaRow>(), align_of::<EzMinaRow>()), (8, 4));
    assert_eq!(
        (size_of::<EzTimingPoint>(), align_of::<EzTimingPoint>()),
        (16, 8)
    );

    assert_eq!(offset_of!(EzCsiAnalysis, metrics), 16);
    assert_eq!(offset_of!(EzCsiAnalysis, selected_pattern_count), 424);
    assert_eq!(offset_of!(EzCsiAnalysis, selected_patterns), 440);
    assert_eq!(offset_of!(EzCsiAnalysis, all_patterns), 1208);
    assert_eq!(offset_of!(EzScoreInput, max_combo), 72);
    assert_eq!(offset_of!(EzScoreInput, total_score), 80);
    assert_eq!(
        offset_of!(EzScoreInput, difficulty_adjustment_values),
        112
    );
    assert_eq!(offset_of!(EzScorePerformance, difficulty_star_rating), 8);
    assert_eq!(offset_of!(EzTargetChartDifficulty, source_ruleset_id), 12);
    assert_eq!(offset_of!(EzTargetChartDifficulty, target_ruleset_id), 16);
    assert_eq!(offset_of!(EzChartSystemPack, rate), 16);
    assert_eq!(offset_of!(EzChartSystemPack, axis_count), 40);
    assert_eq!(offset_of!(EzChartSystemPack, axes), 48);
    assert_eq!(offset_of!(EzChartSystemPack, tags), 944);
}

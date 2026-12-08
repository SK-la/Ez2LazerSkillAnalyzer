using System.Runtime.InteropServices;

namespace Ez2LazerSkillAnalyzer;

/// <summary>Raised when a native analysis function returns a nonzero status.</summary>
public sealed class AnalyzerException : Exception
{
    internal AnalyzerException(string operation, int statusCode)
        : base($"{operation} failed with native status {statusCode}.")
    {
        Operation = operation;
        StatusCode = statusCode;
    }

    public string Operation { get; }
    public int StatusCode { get; }
}

/// <summary>A Mania note encoded for the native SR calculation. Times are milliseconds; a tap uses TailMs = -1.</summary>
[StructLayout(LayoutKind.Sequential)]
public readonly struct SrNote
{
    public SrNote(int column, int headMs, int tailMs = -1)
    {
        Column = column;
        HeadMs = headMs;
        TailMs = tailMs;
    }

    public readonly int Column;
    public readonly int HeadMs;
    public readonly int TailMs;
}

/// <summary>Playable Mania note for typed chart-system entry points. Taps use EndTimeMs == StartTimeMs.</summary>
[StructLayout(LayoutKind.Sequential)]
public readonly struct ManiaNote
{
    public ManiaNote(double startTimeMs, double endTimeMs, int column)
    {
        StartTimeMs = startTimeMs;
        EndTimeMs = endTimeMs;
        Column = column;
        _pad = 0;
    }

    public readonly double StartTimeMs;
    public readonly double EndTimeMs;
    public readonly int Column;
    private readonly int _pad;
}

/// <summary>One MinaCalc chord row: column mask and time in seconds.</summary>
[StructLayout(LayoutKind.Sequential)]
public readonly struct MinaRow
{
    public MinaRow(uint columnMask, float timeSeconds)
    {
        ColumnMask = columnMask;
        TimeSeconds = timeSeconds;
    }

    public readonly uint ColumnMask;
    public readonly float TimeSeconds;
}

/// <summary>Uninherited timing point for KeyPattern / CSI note ABI.</summary>
[StructLayout(LayoutKind.Sequential)]
public readonly struct TimingPoint
{
    public TimingPoint(double timeMs, double beatLengthMs)
    {
        TimeMs = timeMs;
        BeatLengthMs = beatLengthMs;
    }

    public readonly double TimeMs;
    public readonly double BeatLengthMs;
}

/// <summary>SR tuning values. Nonpositive values use the Rust engine defaults.</summary>
[StructLayout(LayoutKind.Sequential)]
public readonly struct SrConfig
{
    public SrConfig(double rescaleThreshold, double longNoteMultiplier)
    {
        RescaleThreshold = rescaleThreshold;
        LongNoteMultiplier = longNoteMultiplier;
    }

    public readonly double RescaleThreshold;
    public readonly double LongNoteMultiplier;
}

/// <summary>Star rating and independent skill ratings in Rust ABI order.</summary>
public readonly record struct SrResult(double StarRating, double[] Components)
{
    /// <summary>Independent SSR skill ratings. <see cref="Components"/> remains as a compatibility alias.</summary>
    public double[] Skills => Components;
}

/// <summary>Difficulty attributes calculated for the chart's current ruleset.</summary>
public readonly record struct ChartDifficulty(double StarRating, int MaxCombo, int RulesetId);

/// <summary>Difficulty attributes calculated after converting to another ruleset.</summary>
public readonly record struct TargetChartDifficulty(double StarRating, int MaxCombo, int SourceRulesetId, int TargetRulesetId);

/// <summary>Chart-side Mania skill axes calculated by MinaCalc.</summary>
public readonly record struct MinaAxes(
    double Overall,
    double Stream,
    double Jumpstream,
    double Handstream,
    double Stamina,
    double Jack,
    double Chordjack,
    double Technical);

/// <summary>Chart-side analysis systems exposed by <see cref="SkillAnalyzer.ChartSystem"/>.</summary>
public enum ChartSystemId
{
    Mina = 0,
    Ssr = 1,
    KeyPattern = 2,
    Ppp = 3,
}

/// <summary>One skill axis value in a chart-system pack.</summary>
public readonly record struct ChartSkillAxis(string SkillId, double Value);

/// <summary>One skill-tag value for a chart system. Not a CSI pattern hit.</summary>
public readonly record struct ChartSkillTag(string TagId, double Value, double Relative);

/// <summary>
/// Chart-side pack for one analysis system: axes, skill tags, and optional independent SR/PP.
/// Storage system ids are <c>mina</c>, <c>ssr</c>, <c>ezpattern</c>, and <c>ppp</c>.
/// KeyPattern leaves <see cref="StarRating"/> and <see cref="PerformancePoints"/> null.
/// </summary>
public sealed record ChartSystemPack(
    ChartSystemId System,
    string SystemId,
    int RulesetId,
    int? KeyCount,
    double Rate,
    IReadOnlyList<ChartSkillAxis> Axes,
    IReadOnlyList<ChartSkillTag> Tags,
    double? StarRating,
    double? PerformancePoints);

/// <summary>Pattern identifiers emitted by the CSI chart analysis.</summary>
public enum CsiPatternId : uint
{
    RcChordstream = 0,
    RcBracket = 1,
    RcDelay = 2,
    RcStream = 3,
    RcJack = 4,
    RcTechnical = 5,
    RcLongNote = 6,
    RcChordjack = 7,
    RcSpeedjack = 8,
    RcHandjack = 9,
    RcJumpstream = 10,
    RcHandstream = 11,
    RcDumpstream = 12,
    RcQuadstream = 13,
    LongNoteDensity = 0x100,
    LongNoteOverlap = 0x101,
    LongNoteRelease = 0x102,
    LongNoteChord = 0x103,
    LongNoteHoldP90 = 0x104,
    LongNoteGeneral = 0x105,
    LongNoteInverse = 0x106,
    LongNoteReleaseSubtype = 0x107,
    LongNoteTechnical = 0x108,
    LongNoteAggregate = 0x200,
}

/// <summary>One CSI pattern classification and its score and confidence.</summary>
public readonly record struct CsiPatternValue(CsiPatternId PatternId, double Score, double Confidence);
/// <summary>Indices in the <see cref="CsiAnalysis.Metrics"/> array.</summary>
public enum CsiMetricIndex
{
    KeyCount = 0,
    NoteCount = 1,
    DurationMs = 2,
    HoldRatio = 3,
    ChordRatio = 4,
    TwoNoteChordRatio = 5,
    PeakNps1S = 6,
    PeakNps5S = 7,
    Nps5SP50 = 8,
    Nps5SP90 = 9,
    Nps5SP95 = 10,
    SustainedNps10S = 11,
    SustainedNps30S = 12,
    SustainedNps60S = 13,
    ActiveNps = 14,
    LongGapRatio = 15,
    LongGapCount = 16,
    JackPressure = 17,
    StreamPressure = 18,
    JumpstreamPressure = 19,
    ChordjackPressure = 20,
    ChordColumnOverlapRatio = 21,
    AdjacentColumnRehitShare = 22,
    TwoBackColumnRehitShare = 23,
    TwoBackColumnRehitExcess = 24,
    TechnicalPressure = 25,
    RowBurstPressure = 26,
    FastRowRatio = 27,
    RowIntervalEntropy = 28,
    OffGridRowShare = 29,
    PatternVariety = 30,
    RowPatternEntropy = 31,
    RowPatternVariety = 32,
    RepeatedRowPatternRatio = 33,
    AlternatingRowPatternRatio = 34,
    RowPatternChangeRate = 35,
    RowMotifRepeatRatio = 36,
    RhythmMotifRepeatRatio = 37,
    AdjacentMotifRepeatRatio = 38,
    StrainSpikiness = 39,
    SustainedPressureRatio = 40,
    AnchorPressure = 41,
    LongNoteReleasePressure = 42,
    LongNoteDensity = 43,
    LongNoteOverlapPressure = 44,
    LongNoteChordPressure = 45,
    LongNoteHoldDurationAverage = 46,
    LongNoteHoldDurationP90 = 47,
    ChordSizeChangeRate = 48,
    DirectionChangeRate = 49,
    StaminaPressure = 50,
}

/// <summary>CSI chart metrics and RC/LN pattern analysis.</summary>
public sealed record CsiAnalysis(
    uint KeyCount,
    uint NoteCount,
    double DurationMs,
    double[] Metrics,
    uint SelectedPatternCount,
    uint AllPatternCount,
    CsiPatternId? PrimaryPatternId,
    uint WarningFlags,
    CsiPatternValue[] SelectedPatterns,
    CsiPatternValue[] AllPatterns);

/// <summary>Performance attributes calculated for the submitted score.</summary>
public readonly record struct ScorePerformance(
    int RulesetId,
    int MaxCombo,
    double DifficultyStarRating,
    double TotalPp,
    double DifficultyPp,
    double AimPp,
    double SpeedPp,
    double AccuracyPp,
    double FlashlightPp,
    double ReadingPp,
    double EffectiveMissCount,
    double SpeedDeviation,
    double ComboBasedEstimatedMissCount,
    double ScoreBasedEstimatedMissCount,
    double AimEstimatedSliderBreaks,
    double SpeedEstimatedSliderBreaks,
    double EstimatedUnstableRate);
/// <summary>Direct managed bindings for Ez2LazerSkillAnalyzer's native C ABI.</summary>
/// <remarks>
/// Beatmap methods pin the caller's byte span for the duration of the native call; they do not serialize or copy it.
/// The SR method similarly pins the caller's <see cref="SrNote"/> span. The Rust library parses beatmap bytes itself.
/// </remarks>
public static unsafe class SkillAnalyzer
{
    private const int CsiMetricCount = 51;
    private const int CsiPatternCapacity = 32;
    private const int ChartSkillIdCapacity = 48;
    private const int MaxChartAxes = 16;
    private const int MaxChartTags = 16;
    private const uint ChartPackHasSr = 1;
    private const uint ChartPackHasPp = 2;

    static SkillAnalyzer()
    {
        RequireSize<SrNote>(12);
        RequireSize<SrConfig>(16);
        RequireSize<NativeSrResult>(64);
        RequireOffset<NativeSrResult>(nameof(NativeSrResult.ComponentCount), 56);
        RequireSize<NativeChartDifficulty>(16);
        RequireOffset<NativeChartDifficulty>(nameof(NativeChartDifficulty.MaxCombo), 8);
        RequireSize<NativeMinaAxes>(64);
        RequireSize<NativeCsiPatternValue>(24);
        RequireOffset<NativeCsiPatternValue>(nameof(NativeCsiPatternValue.Score), 8);
        RequireSize<NativeCsiAnalysis>(1976);
        RequireOffset<NativeCsiAnalysis>(nameof(NativeCsiAnalysis.Metrics), 16);
        RequireOffset<NativeCsiAnalysis>(nameof(NativeCsiAnalysis.SelectedPatterns), 440);
        RequireOffset<NativeCsiAnalysis>(nameof(NativeCsiAnalysis.AllPatterns), 1208);
        RequireSize<NativeScoreInput>(160);
        RequireOffset<NativeScoreInput>(nameof(NativeScoreInput.TotalScore), 80);
        RequireOffset<NativeScoreInput>(nameof(NativeScoreInput.DifficultyAdjustmentValues), 112);
        RequireSize<NativeScorePerformance>(128);
        RequireOffset<NativeScorePerformance>(nameof(NativeScorePerformance.DifficultyStarRating), 8);
        RequireSize<NativeTargetChartDifficulty>(24);
        RequireOffset<NativeTargetChartDifficulty>(nameof(NativeTargetChartDifficulty.TargetRulesetId), 16);
        RequireSize<NativeChartSkillAxisValue>(56);
        RequireSize<NativeChartSkillTagValue>(64);
        RequireSize<NativeChartSystemPack>(1968);
        RequireOffset<NativeChartSystemPack>(nameof(NativeChartSystemPack.Rate), 16);
        RequireOffset<NativeChartSystemPack>(nameof(NativeChartSystemPack.Axes), 48);
        RequireOffset<NativeChartSystemPack>(nameof(NativeChartSystemPack.Tags), 944);
        RequireSize<ManiaNote>(24);
        RequireSize<MinaRow>(8);
        RequireSize<TimingPoint>(16);
    }
    /// <summary>Calculates native-ruleset difficulty from an in-memory UTF-8 .osu buffer.</summary>
    public static ChartDifficulty ChartDifficulty(ReadOnlySpan<byte> beatmap, double clockRate = 1d)
    {
        NativeChartDifficulty output = default;
        int status;
        byte empty = 0;
        fixed (byte* pinned = beatmap)
        {
            byte* input = pinned == null ? &empty : pinned;
            status = NativeMethods.CalculateChartDifficulty(input, (nuint)beatmap.Length, clockRate, &output);
        }

        ThrowIfFailed("ChartDifficulty", status);
        return new ChartDifficulty(output.StarRating, output.MaxCombo, output.RulesetId);
    }

    /// <summary>Calculates difficulty after converting the chart to the requested ruleset.</summary>
    public static TargetChartDifficulty ConvertDifficulty(ReadOnlySpan<byte> beatmap, int targetRulesetId, double clockRate = 1d)
    {
        NativeTargetChartDifficulty output = default;
        int status;
        byte empty = 0;
        fixed (byte* pinned = beatmap)
        {
            byte* input = pinned == null ? &empty : pinned;
            status = NativeMethods.CalculateChartDifficultyForRuleset(input, (nuint)beatmap.Length, targetRulesetId, clockRate, &output);
        }

        ThrowIfFailed("ConvertDifficulty", status);
        return new TargetChartDifficulty(output.StarRating, output.MaxCombo, output.SourceRulesetId, output.TargetRulesetId);
    }

    /// <summary>Calculates the chart-side Mina axes for an in-memory Mania .osu buffer.</summary>
    public static MinaAxes MinaAxes(ReadOnlySpan<byte> beatmap, float rate = 1f)
    {
        NativeMinaAxes output = default;
        int status;
        byte empty = 0;
        fixed (byte* pinned = beatmap)
        {
            byte* input = pinned == null ? &empty : pinned;
            status = NativeMethods.CalculateMinaChartAxes(input, (nuint)beatmap.Length, rate, &output);
        }

        ThrowIfFailed("MinaAxes", status);
        double* values = output.Values;
        return new MinaAxes(values[0], values[1], values[2], values[3], values[4], values[5], values[6], values[7]);
    }

    /// <summary>
    /// Calculates one chart-system pack (axes + skill tags + optional SR/PP) from UTF-8 .osu bytes.
    /// Status <c>-6</c> (<c>UNRATEABLE</c>) means the host may settle permanently; other nonzero statuses are transient.
    /// </summary>
    public static ChartSystemPack ChartSystem(ReadOnlySpan<byte> beatmap, ChartSystemId system, double rate = 1d, int rulesetId = -1)
    {
        NativeChartSystemPack output = default;
        int status;
        byte empty = 0;
        fixed (byte* pinned = beatmap)
        {
            byte* input = pinned == null ? &empty : pinned;
            status = NativeMethods.AnalyzeChartSystem(input, (nuint)beatmap.Length, (int)system, rate, rulesetId, &output);
        }

        ThrowIfFailed("ChartSystem", status);
        return CopyChartSystemPack(in output);
    }

    /// <summary>Mina chart pack (axes, skill tags, MinaSR, MinaPP).</summary>
    public static ChartSystemPack Mina(ReadOnlySpan<byte> beatmap, double rate = 1d)
        => ChartSystem(beatmap, ChartSystemId.Mina, rate);

    /// <summary>Mina chart pack from MinaCalc rows (skips .osu encode/parse).</summary>
    public static ChartSystemPack Mina(ReadOnlySpan<MinaRow> rows, int keyCount, double rate = 1d)
    {
        NativeChartSystemPack output = default;
        int status;
        fixed (MinaRow* pinned = rows)
        {
            status = NativeMethods.AnalyzeMinaRows(pinned, (nuint)rows.Length, keyCount, rate, &output);
        }

        ThrowIfFailed("MinaRows", status);
        return CopyChartSystemPack(in output);
    }

    /// <summary>Sunny/SSR chart pack (axes, skill tags, SunnySR, SunnyPP).</summary>
    public static ChartSystemPack Ssr(ReadOnlySpan<byte> beatmap, double rate = 1d)
        => ChartSystem(beatmap, ChartSystemId.Ssr, rate);

    /// <summary>Sunny/SSR chart pack from playable Mania notes (skips .osu encode/parse).</summary>
    public static ChartSystemPack Ssr(ReadOnlySpan<ManiaNote> notes, int keyCount, double od, double rate = 1d)
    {
        NativeChartSystemPack output = default;
        int status;
        fixed (ManiaNote* pinned = notes)
        {
            status = NativeMethods.AnalyzeSsrNotes(pinned, (nuint)notes.Length, keyCount, od, rate, &output);
        }

        ThrowIfFailed("SsrNotes", status);
        return CopyChartSystemPack(in output);
    }

    /// <summary>KeyPattern (<c>ezpattern</c>) chart pack. Star and PP are always null.</summary>
    public static ChartSystemPack KeyPattern(ReadOnlySpan<byte> beatmap, double rate = 1d)
        => ChartSystem(beatmap, ChartSystemId.KeyPattern, rate);

    /// <summary>KeyPattern chart pack from playable Mania notes (skips .osu encode/parse).</summary>
    public static ChartSystemPack KeyPattern(
        ReadOnlySpan<ManiaNote> notes,
        int keyCount,
        ReadOnlySpan<TimingPoint> timingPoints,
        double rate = 1d)
    {
        NativeChartSystemPack output = default;
        int status;
        fixed (ManiaNote* notesPinned = notes)
        fixed (TimingPoint* timingPinned = timingPoints)
        {
            status = NativeMethods.AnalyzeKeypatternNotes(
                notesPinned,
                (nuint)notes.Length,
                keyCount,
                timingPinned,
                (nuint)timingPoints.Length,
                rate,
                &output);
        }

        ThrowIfFailed("KeyPatternNotes", status);
        return CopyChartSystemPack(in output);
    }

    /// <summary>PPP chart pack for the beatmap's native ruleset, or <paramref name="rulesetId"/> when non-negative.</summary>
    public static ChartSystemPack Ppp(ReadOnlySpan<byte> beatmap, double rate = 1d, int rulesetId = -1)
        => ChartSystem(beatmap, ChartSystemId.Ppp, rate, rulesetId);

    /// <summary>Mania PPP chart pack from playable notes (skips .osu encode/parse).</summary>
    public static ChartSystemPack PppMania(ReadOnlySpan<ManiaNote> notes, int keyCount, double rate = 1d)
    {
        NativeChartSystemPack output = default;
        int status;
        fixed (ManiaNote* pinned = notes)
        {
            status = NativeMethods.AnalyzePppManiaNotes(pinned, (nuint)notes.Length, keyCount, rate, &output);
        }

        ThrowIfFailed("PppManiaNotes", status);
        return CopyChartSystemPack(in output);
    }

    /// <summary>Calculates CSI metrics and patterns for an in-memory Mania .osu buffer.</summary>
    public static CsiAnalysis Csi(ReadOnlySpan<byte> beatmap, double bpm, double rate = 1d)
    {
        NativeCsiAnalysis output = default;
        int status;
        byte empty = 0;
        fixed (byte* pinned = beatmap)
        {
            byte* input = pinned == null ? &empty : pinned;
            status = NativeMethods.AnalyzeCsiChart(input, (nuint)beatmap.Length, bpm, rate, &output);
        }

        ThrowIfFailed("Csi", status);
        return CopyCsiAnalysis(output);
    }

    /// <summary>CSI metrics and patterns from playable Mania notes (skips .osu encode/parse).</summary>
    public static CsiAnalysis Csi(
        ReadOnlySpan<ManiaNote> notes,
        int keyCount,
        double bpm,
        ReadOnlySpan<TimingPoint> timingPoints,
        double rate = 1d)
    {
        NativeCsiAnalysis output = default;
        int status;
        fixed (ManiaNote* notesPinned = notes)
        fixed (TimingPoint* timingPinned = timingPoints)
        {
            status = NativeMethods.AnalyzeCsiNotes(
                notesPinned,
                (nuint)notes.Length,
                keyCount,
                bpm,
                timingPinned,
                (nuint)timingPoints.Length,
                rate,
                &output);
        }

        ThrowIfFailed("CsiNotes", status);
        return CopyCsiAnalysis(output);
    }

    private static CsiAnalysis CopyCsiAnalysis(NativeCsiAnalysis output)
    {
        var metrics = new double[CsiMetricCount];
        double* values = output.Metrics;
        for (int i = 0; i < metrics.Length; i++)
            metrics[i] = values[i];
        CsiPatternValue[] selected = CopyPatterns((NativeCsiPatternValue*)output.SelectedPatterns, output.SelectedPatternCount);
        CsiPatternValue[] all = CopyPatterns((NativeCsiPatternValue*)output.AllPatterns, output.AllPatternCount);

        CsiPatternId? primary = output.PrimaryPatternId == uint.MaxValue ? null : (CsiPatternId)output.PrimaryPatternId;
        return new CsiAnalysis(output.KeyCount, output.NoteCount, output.DurationMs, metrics,
            output.SelectedPatternCount, output.AllPatternCount, primary, output.Warnings, selected, all);
    }

    /// <summary>
    /// Calculates score performance. Statistics must contain the 18 counters documented by the C ABI; adjustment
    /// values may be empty or contain HP, CS, OD, AR, slider multiplier, and slider tick rate in that order.
    /// </summary>
    public static ScorePerformance ScorePerformance(
        ReadOnlySpan<byte> beatmap,
        double rate,
        ulong modFlags,
        ReadOnlySpan<int> statistics,
        int maxCombo,
        long totalScore,
        long legacyTotalScore,
        double accuracy,
        uint classicSliderAccuracy = 0,
        uint difficultyAdjustmentMask = 0,
        ReadOnlySpan<double> difficultyAdjustmentValues = default)
    {
        if (statistics.Length != 18)
            throw new ArgumentException("Exactly 18 score statistics are required.", nameof(statistics));
        if (difficultyAdjustmentValues.Length is not (0 or 6))
            throw new ArgumentException("Difficulty adjustment values must be empty or contain exactly 6 entries.", nameof(difficultyAdjustmentValues));

        NativeScoreInput score = default;
        int* destination = score.Statistics;
        statistics.CopyTo(new Span<int>(destination, 18));
        score.MaxCombo = maxCombo;
        score.TotalScore = totalScore;
        score.LegacyTotalScore = legacyTotalScore;
        score.Accuracy = accuracy;
        score.ClassicSliderAccuracy = classicSliderAccuracy;
        score.DifficultyAdjustmentMask = difficultyAdjustmentMask;
        if (!difficultyAdjustmentValues.IsEmpty)
        {
            double* adjustmentDestination = score.DifficultyAdjustmentValues;
            difficultyAdjustmentValues.CopyTo(new Span<double>(adjustmentDestination, 6));
        }

        NativeScorePerformance output = default;
        int status;
        byte empty = 0;
        fixed (byte* pinned = beatmap)
        {
            byte* input = pinned == null ? &empty : pinned;
            status = NativeMethods.CalculateScorePerformance(input, (nuint)beatmap.Length, rate, modFlags, &score, &output);
        }

        ThrowIfFailed("ScorePerformance", status);
        return new ScorePerformance(output.RulesetId, output.MaxCombo, output.DifficultyStarRating, output.Total,
            output.Difficulty, output.Aim, output.Speed, output.Accuracy, output.Flashlight, output.Reading,
            output.EffectiveMissCount, output.SpeedDeviation, output.ComboBasedEstimatedMissCount,
            output.ScoreBasedEstimatedMissCount, output.AimEstimatedSliderBreaks, output.SpeedEstimatedSliderBreaks,
            output.EstimatedUnstableRate);
    }

    /// <summary>
    /// Calculates SR from host-parsed Mania notes. The note span is pinned and passed directly to Rust. If cross is
    /// empty, the Rust library's process-lifetime default matrix is used; otherwise it must contain keyCount + 1 values.
    /// </summary>
    public static SrResult SR(ReadOnlySpan<SrNote> notes, int keyCount, double od, SrConfig config = default, ReadOnlySpan<double> cross = default)
    {
        NativeSrResult output = default;
        int status;
        SrNote emptyNote = default;
        fixed (SrNote* pinnedNotes = notes)
        {
            SrNote* notePointer = pinnedNotes == null ? &emptyNote : pinnedNotes;
            if (cross.IsEmpty)
            {
                double* matrix = NativeMethods.GetSrCrossMatrix(keyCount);
                nuint matrixLength = NativeMethods.GetSrCrossMatrixLength(keyCount);
                if (matrix == null || matrixLength != (nuint)(keyCount + 1))
                    throw new ArgumentOutOfRangeException(nameof(keyCount), "The native analyzer does not support this key count.");
                status = NativeMethods.CalculateSr(notePointer, (nuint)notes.Length, keyCount, od, matrix, config, &output);
            }
            else
            {
                if (cross.Length != keyCount + 1)
                    throw new ArgumentException("The cross matrix must contain keyCount + 1 values.", nameof(cross));
                fixed (double* matrix = cross)
                    status = NativeMethods.CalculateSr(notePointer, (nuint)notes.Length, keyCount, od, matrix, config, &output);
            }
        }

        ThrowIfFailed("SR", status);
        if (output.ComponentCount > 6)
            throw new InvalidOperationException("The native analyzer returned more SR skills than the ABI allows.");
        var skills = new double[output.ComponentCount];
        double* values = output.Components;
        for (int i = 0; i < skills.Length; i++)
            skills[i] = values[i];
        return new SrResult(output.StarRating, skills);
    }

    private static CsiPatternValue[] CopyPatterns(NativeCsiPatternValue* values, uint count)
    {
        if (count > CsiPatternCapacity)
            throw new InvalidOperationException("The native analyzer returned more CSI patterns than the ABI allows.");
        var result = new CsiPatternValue[count];
        for (int i = 0; i < result.Length; i++)
        {
            NativeCsiPatternValue item = values[i];
            result[i] = new CsiPatternValue((CsiPatternId)item.PatternId, item.Score, item.Confidence);
        }
        return result;
    }

    private static ChartSystemPack CopyChartSystemPack(in NativeChartSystemPack output)
    {
        if (output.AxisCount > MaxChartAxes)
            throw new InvalidOperationException("The native analyzer returned more chart axes than the ABI allows.");
        if (output.TagCount > MaxChartTags)
            throw new InvalidOperationException("The native analyzer returned more chart tags than the ABI allows.");

        var axes = new ChartSkillAxis[output.AxisCount];
        var tags = new ChartSkillTag[output.TagCount];
        fixed (NativeChartSystemPack* pack = &output)
        {
            var axisValues = (NativeChartSkillAxisValue*)pack->Axes;
            for (int i = 0; i < axes.Length; i++)
            {
                NativeChartSkillAxisValue item = axisValues[i];
                axes[i] = new ChartSkillAxis(ReadSkillId(item.SkillId), item.Value);
            }

            var tagValues = (NativeChartSkillTagValue*)pack->Tags;
            for (int i = 0; i < tags.Length; i++)
            {
                NativeChartSkillTagValue item = tagValues[i];
                tags[i] = new ChartSkillTag(ReadSkillId(item.TagId), item.Value, item.Relative);
            }
        }

        var system = (ChartSystemId)output.System;
        double? sr = (output.Flags & ChartPackHasSr) != 0 ? output.StarRating : null;
        double? pp = (output.Flags & ChartPackHasPp) != 0 ? output.PerformancePoints : null;
        int? keyCount = output.KeyCount >= 0 ? output.KeyCount : null;
        return new ChartSystemPack(system, SystemStorageId(system), output.RulesetId, keyCount, output.Rate, axes, tags, sr, pp);
    }

    private static string SystemStorageId(ChartSystemId system) => system switch
    {
        ChartSystemId.Mina => "mina",
        ChartSystemId.Ssr => "ssr",
        ChartSystemId.KeyPattern => "ezpattern",
        ChartSystemId.Ppp => "ppp",
        _ => system.ToString().ToLowerInvariant(),
    };

    private static string ReadSkillId(byte* bytes)
    {
        int length = 0;
        while (length < ChartSkillIdCapacity && bytes[length] != 0)
            length++;
        return System.Text.Encoding.UTF8.GetString(bytes, length);
    }

    private static void ThrowIfFailed(string operation, int status)
    {
        if (status != 0)
            throw new AnalyzerException(operation, status);
    }

    private static void RequireOffset<T>(string field, int expected) where T : struct
    {
        int actual = Marshal.OffsetOf<T>(field).ToInt32();
        if (actual != expected)
            throw new PlatformNotSupportedException($"Native ABI field offset mismatch for {typeof(T).Name}.{field}: expected {expected}, got {actual}.");
    }
    private static void RequireSize<T>(int expected) where T : struct
    {
        int actual = Marshal.SizeOf<T>();
        if (actual != expected)
            throw new PlatformNotSupportedException($"Native ABI layout mismatch for {typeof(T).Name}: expected {expected} bytes, got {actual}.");
    }

    [StructLayout(LayoutKind.Sequential)]
    private struct NativeSrResult
    {
        public double StarRating;
        public fixed double Components[6];
        public uint ComponentCount;
    }

    [StructLayout(LayoutKind.Sequential)]
    private struct NativeChartDifficulty
    {
        public double StarRating;
        public int MaxCombo;
        public int RulesetId;
    }

    [StructLayout(LayoutKind.Sequential)]
    private struct NativeMinaAxes
    {
        public fixed double Values[8];
    }

    [StructLayout(LayoutKind.Sequential)]
    private struct NativeCsiPatternValue
    {
        public uint PatternId;
        public double Score;
        public double Confidence;
    }

    [StructLayout(LayoutKind.Sequential)]
    private struct NativeCsiAnalysis
    {
        public uint KeyCount;
        public uint NoteCount;
        public double DurationMs;
        public fixed double Metrics[CsiMetricCount];
        public uint SelectedPatternCount;
        public uint AllPatternCount;
        public uint PrimaryPatternId;
        public uint Warnings;
        public fixed byte SelectedPatterns[CsiPatternCapacity * 24];
        public fixed byte AllPatterns[CsiPatternCapacity * 24];
    }

    [StructLayout(LayoutKind.Sequential)]
    private struct NativeScoreInput
    {
        public fixed int Statistics[18];
        public int MaxCombo;
        public long TotalScore;
        public long LegacyTotalScore;
        public double Accuracy;
        public uint ClassicSliderAccuracy;
        public uint DifficultyAdjustmentMask;
        public fixed double DifficultyAdjustmentValues[6];
    }

    [StructLayout(LayoutKind.Sequential)]
    private struct NativeScorePerformance
    {
        public int RulesetId;
        public int MaxCombo;
        public double DifficultyStarRating;
        public double Total;
        public double Difficulty;
        public double Aim;
        public double Speed;
        public double Accuracy;
        public double Flashlight;
        public double Reading;
        public double EffectiveMissCount;
        public double SpeedDeviation;
        public double ComboBasedEstimatedMissCount;
        public double ScoreBasedEstimatedMissCount;
        public double AimEstimatedSliderBreaks;
        public double SpeedEstimatedSliderBreaks;
        public double EstimatedUnstableRate;
    }

    [StructLayout(LayoutKind.Sequential)]
    private struct NativeTargetChartDifficulty
    {
        public double StarRating;
        public int MaxCombo;
        public int SourceRulesetId;
        public int TargetRulesetId;
    }

    [StructLayout(LayoutKind.Sequential)]
    private struct NativeChartSkillAxisValue
    {
        public fixed byte SkillId[ChartSkillIdCapacity];
        public double Value;
    }

    [StructLayout(LayoutKind.Sequential)]
    private struct NativeChartSkillTagValue
    {
        public fixed byte TagId[ChartSkillIdCapacity];
        public double Value;
        public double Relative;
    }

    [StructLayout(LayoutKind.Sequential)]
    private struct NativeChartSystemPack
    {
        public int System;
        public int RulesetId;
        public int KeyCount;
        public uint Flags;
        public double Rate;
        public double StarRating;
        public double PerformancePoints;
        public uint AxisCount;
        public uint TagCount;
        public fixed byte Axes[MaxChartAxes * 56];
        public fixed byte Tags[MaxChartTags * 64];
    }

    private static class NativeMethods
    {
        private const string Library = "rust_sr_calculator";

        [DllImport(Library, EntryPoint = "ez_calculate_chart_difficulty", CallingConvention = CallingConvention.Cdecl, ExactSpelling = true)]
        internal static extern int CalculateChartDifficulty(byte* input, nuint length, double clockRate, NativeChartDifficulty* output);

        [DllImport(Library, EntryPoint = "ez_calculate_chart_difficulty_for_ruleset", CallingConvention = CallingConvention.Cdecl, ExactSpelling = true)]
        internal static extern int CalculateChartDifficultyForRuleset(byte* input, nuint length, int targetRulesetId, double clockRate, NativeTargetChartDifficulty* output);

        [DllImport(Library, EntryPoint = "ez_calculate_mina_chart_axes", CallingConvention = CallingConvention.Cdecl, ExactSpelling = true)]
        internal static extern int CalculateMinaChartAxes(byte* input, nuint length, float rate, NativeMinaAxes* output);

        [DllImport(Library, EntryPoint = "ez_analyze_csi_chart", CallingConvention = CallingConvention.Cdecl, ExactSpelling = true)]
        internal static extern int AnalyzeCsiChart(byte* input, nuint length, double bpm, double rate, NativeCsiAnalysis* output);

        [DllImport(Library, EntryPoint = "ez_calculate_score_performance", CallingConvention = CallingConvention.Cdecl, ExactSpelling = true)]
        internal static extern int CalculateScorePerformance(byte* input, nuint length, double rate, ulong modFlags, NativeScoreInput* score, NativeScorePerformance* output);

        [DllImport(Library, EntryPoint = "ez_analyze_chart_system", CallingConvention = CallingConvention.Cdecl, ExactSpelling = true)]
        internal static extern int AnalyzeChartSystem(byte* input, nuint length, int system, double rate, int rulesetId, NativeChartSystemPack* output);

        [DllImport(Library, EntryPoint = "ez_analyze_mina_rows", CallingConvention = CallingConvention.Cdecl, ExactSpelling = true)]
        internal static extern int AnalyzeMinaRows(MinaRow* rows, nuint count, int keyCount, double rate, NativeChartSystemPack* output);

        [DllImport(Library, EntryPoint = "ez_analyze_ssr_notes", CallingConvention = CallingConvention.Cdecl, ExactSpelling = true)]
        internal static extern int AnalyzeSsrNotes(ManiaNote* notes, nuint count, int keyCount, double od, double rate, NativeChartSystemPack* output);

        [DllImport(Library, EntryPoint = "ez_analyze_keypattern_notes", CallingConvention = CallingConvention.Cdecl, ExactSpelling = true)]
        internal static extern int AnalyzeKeypatternNotes(ManiaNote* notes, nuint count, int keyCount, TimingPoint* timingPoints, nuint timingCount, double rate, NativeChartSystemPack* output);

        [DllImport(Library, EntryPoint = "ez_analyze_ppp_mania_notes", CallingConvention = CallingConvention.Cdecl, ExactSpelling = true)]
        internal static extern int AnalyzePppManiaNotes(ManiaNote* notes, nuint count, int keyCount, double rate, NativeChartSystemPack* output);

        [DllImport(Library, EntryPoint = "ez_analyze_csi_notes", CallingConvention = CallingConvention.Cdecl, ExactSpelling = true)]
        internal static extern int AnalyzeCsiNotes(ManiaNote* notes, nuint count, int keyCount, double bpm, TimingPoint* timingPoints, nuint timingCount, double rate, NativeCsiAnalysis* output);

        [DllImport(Library, EntryPoint = "ez_calculate_sr", CallingConvention = CallingConvention.Cdecl, ExactSpelling = true)]
        internal static extern int CalculateSr(SrNote* notes, nuint count, int keyCount, double od, double* cross, SrConfig config, NativeSrResult* output);

        [DllImport(Library, EntryPoint = "ez_get_sr_cross_matrix", CallingConvention = CallingConvention.Cdecl, ExactSpelling = true)]
        internal static extern double* GetSrCrossMatrix(int keyCount);

        [DllImport(Library, EntryPoint = "ez_get_sr_cross_matrix_length", CallingConvention = CallingConvention.Cdecl, ExactSpelling = true)]
        internal static extern nuint GetSrCrossMatrixLength(int keyCount);
    }
}

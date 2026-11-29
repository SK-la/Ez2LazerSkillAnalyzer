// Copyright (c) ppy Pty Ltd <contact@ppy.sh>. Licensed under the MIT Licence.
// See the LICENSE file in the repository root for full licence text.

using System;
using System.Collections.Generic;
using System.Globalization;
using System.IO;
using System.Linq;
using osu.Game.EzOsuGame.Skills.LeoBlack;
using osu.Game.EzOsuGame.Skills.SkillTag;
using osu.Game.EzOsuGame.Skills.SkillTag.KeyPattern;

using var output = new StreamWriter(args.Single()) { NewLine = "\n" };
foreach (int keys in new[] { 4, 6, 7, 8, 9 })
{
    foreach (bool holds in new[] { false, true })
    {
        var chart = buildChart(keys, holds);
        write("chart", keys, holds ? "LN" : "RC");

        foreach (double rate in new[] { 1.0, 1.5, 0.75 })
        {
            var pattern = EzPatternAnalyzer.Analyze(chart, rate);
            write("csi", rate, pattern.Primary?.Id ?? "", string.Join(',', pattern.Patterns.Select(hit => hit.Id)));
            foreach (var hit in pattern.AllPatterns)
                write("hit", hit.Id, hit.Label, hit.Score, hit.Confidence, hit.Evidence);
        }

        if (EzLeoBlackPatternAnalyzer.TryAnalyze(chart) is { } leo)
        {
            write("leo", leo.Category);
            foreach (var cluster in leo.Clusters)
                write("cluster", cluster.Pattern, cluster.Label, cluster.Bpm, cluster.Amount, cluster.Importance);
        }

        var notes = EzManiaKeyPatternHelper.NotesInTimeOrder(chart);
        int columns = notes.Max(note => note.Column) + 1;
        double beatLengthAt(double time) => EzManiaKeyPatternHelper.BeatLengthAt(chart, time);
        var rows = EzManiaKeyPatternHelper.BuildRows(notes, beatLengthAt, default);
        write("key", "bracket", EzManiaKeyPatternBracket.Compute(rows, columns, default));
        write("key", "chord", EzManiaKeyPatternChord.Compute(rows, default));
        write("key", "jack", EzManiaKeyPatternJack.Compute(notes, beatLengthAt, default));
        write("key", "delay", EzManiaKeyPatternDelay.Compute(rows, columns, default));
        write("key", "dump", EzManiaKeyPatternDump.Compute(rows, columns, default));
    }
}

void write(params object[] fields) => output.WriteLine(string.Join('\t', fields.Select(field => field switch
{
    double number => "=" + number.ToString("R", CultureInfo.InvariantCulture),
    _ => Convert.ToString(field, CultureInfo.InvariantCulture),
})));

static EzManiaChartInput buildChart(int keys, bool holds)
{
    int[] gaps = [63, 125, 125, 94, 47, 62, 125, 250, 78, 109, 500];
    var notes = new List<EzManiaNote>();
    int time = 0;
    for (int row = 0; row < 300; row++)
    {
        int size = 1 + (row * 13 % 7 % Math.Min(keys, 4));
        for (int note = 0; note < size; note++)
        {
            int column = (row * 11 + row / 5 + note) % keys;
            bool isHold = holds && (row + note * 3) % 11 < 6;
            int end = isHold ? time + 125 + (row * 137 + note * 41) % 708 : time;
            notes.Add(new EzManiaNote(time, column, isHold, end));
        }

        time += gaps[row % gaps.Length];
    }

    return new EzManiaChartInput
    {
        KeyCount = keys,
        Bpm = 120,
        TotalLengthMs = notes.Max(note => note.EndTimeMs),
        Notes = notes,
        TimingPoints = [new EzManiaTimingPoint(0, 500), new EzManiaTimingPoint(12000, 375)],
    };
}

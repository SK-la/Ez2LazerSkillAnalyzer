using Ez2LazerSkillAnalyzer;

string fixturePath = Path.Combine(AppContext.BaseDirectory, "Fixtures", "mania-diffcalc-test.osu");
byte[] beatmap = File.ReadAllBytes(fixturePath);
ChartDifficulty difficulty = SkillAnalyzer.ChartDifficulty(beatmap);
if (difficulty.RulesetId != 3 || !double.IsFinite(difficulty.StarRating) || difficulty.MaxCombo <= 0)
    throw new InvalidOperationException($"Unexpected chart result: {difficulty}.");

SrNote[] notes =
[
    new SrNote(0, 0),
    new SrNote(1, 250),
    new SrNote(2, 500, 1000),
    new SrNote(3, 750),
];
SrResult sr = SkillAnalyzer.SR(notes, keyCount: 4, od: 8, config: new SrConfig(8, 5.5));
if (!double.IsFinite(sr.StarRating) || sr.Components.Length != 6)
    throw new InvalidOperationException("Unexpected direct-note SR result.");

Console.WriteLine($"P/Invoke smoke passed: {difficulty.StarRating:F3} stars, {sr.StarRating:F3} SR.");

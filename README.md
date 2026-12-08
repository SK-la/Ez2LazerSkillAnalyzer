# Ez2Lazer Skill Analyzer

A standalone Rust library for osu! beatmap parsing, difficulty, performance, and chart-skill analysis. It accepts `.osu` bytes directly and exposes both a Rust API and a C ABI for native hosts such as Ez2Lazer.

This repository does not depend on the `LAsOsuBeatmapParser` project. Its parser and analyzer are implemented in Rust, and all runtime and test beatmap fixtures are stored here. The optional C# golden-regeneration project under `tests/reference` reads chart-analysis source from a separate `osu-osu_analysis` checkout; it is not required to build or use the library.

The Cargo package is named `ez2lazer_skill_analyzer`. The Rust crate name and native library basename remain `rust_sr_calculator` to preserve the existing ABI and DLL lookup name used by current consumers.

## Capabilities

- Strict UTF-8 `.osu` parsing with source order, timing/control points, break periods, samples, object types, slider tags, and legacy difficulty normalization.
- Typed difficulty and performance calculations for osu!standard, Taiko, Catch, and Mania, including cross-ruleset conversions and score PP.
- PP+ chart axes and perfect-play PP+ formulas for all four modes.
- Mania Mina chart and play axes using the patched MinaCalc 0.74.0 WASM binary through `wasmi`.
- CSI chart metrics and RC/LN pattern classification, LeoBlack pattern analysis, JackDemand classification, CSI movement analysis, Sunny SR4 skills, Mania key-pattern axes, Dan estimates, and chart tags.
- Fixed-layout C ABI calls for difficulty, score performance, chart skill analysis, chart-system packs, and the legacy SR calculation interface.

Chart analysis is split into typed passes and can be composed without serialization. Player history, database, UI, and persistent cache behavior remain in the host application. Some cross-conversion and chart-pattern outputs still need additional C#-generated goldens before claiming the 0.002% parity target.

## Native C ABI

The C/C++ declarations and compile-time layout checks are in [`include/ez2lazer_skill_analyzer.h`](include/ez2lazer_skill_analyzer.h). The byte-input API is intended for game integration:

- `ez_calculate_chart_difficulty` calculates the source ruleset difficulty.
- `ez_calculate_chart_difficulty_for_ruleset` calculates difficulty for a selected target ruleset.
- `ez_calculate_score_performance` calculates score performance from a fixed-layout score input.
- `ez_calculate_mina_chart_axes` and `ez_analyze_csi_chart` expose Mania chart skills (CSI ≠ skill tags).
- `ez_analyze_chart_system` / `ez_analyze_mina` / `ez_analyze_ssr` / `ez_analyze_keypattern` / `ez_analyze_ppp` return a chart-system pack (axes + skill tags + optional SR/PP).
- `ez_calculate_sr` accepts host-provided note data; `ez_get_sr_cross_matrix` exposes the matching coefficient table.

### Chart-system packs

Each of Mina, SSR (Sunny), KeyPattern (`ezpattern`), and PPP returns one `EzChartSystemPack`:

| System | Storage id | Axes | Skill tags | SR / PP slots |
|--------|------------|------|------------|---------------|
| Mina | `mina` | overall…tech | radar axes with relative strength | MinaSR / MinaPP |
| SSR | `ssr` | bracket…anchor | same axes as tags | SunnySR / SunnyPP |
| KeyPattern | `ezpattern` | Bracket…Dump (persisted radar set) | same | always null |
| PPP | `ppp` | per-ruleset PP+ metrics (star separated) | radar metrics | PppSR / PppPP |

Failure statuses for packs:

- `EZ_ANALYSIS_UNRATEABLE` (-6) — unsupported keymode / zero vector; host may settle permanently.
- `EZ_ANALYSIS_PARSE_FAILED` / `CALCULATION_FAILED` / `ENGINE_FAILED` — transient; do not persist.
- Existing `ez_calculate_mina_chart_axes` / `ez_calculate_sr` / `ez_analyze_csi_chart` remain for compatibility.

All byte-input functions take a pointer and length, do not require JSON, and leave output structures untouched on failure. The older `ez_calculate_sr_for_file` export accepts UTF-8 path bytes and remains for compatibility; new callers should prefer the in-memory byte APIs.

Sunny SSR now computes six feature-domain skill ratings before combining them into performance and applying global star scaling. The performance aggregate is `1.203 * (Bracket + norm_1.5(Jack, Burst, Anchor) + 0.25 * norm_1.5(LN Hold, LN Release))`; the note-count and high-rating adjustments are then applied once to the aggregate. In the legacy `ez_calculate_sr` result, the fixed `components[6]` ABI field remains in the same order and size; its values are skill ratings rather than shares clamped to the total star rating. Rust callers can use `SrOutput::skills()` and `SRCalculator::calculate_with_skills`.

Large SSR corner sets use an adaptive weighted histogram for percentile selection; fifth-power weighted moments remain exact. Small inputs use exact sorting.

### Known parity gaps

- KeyPattern's full `EzKeyPatternAxis` enum includes additional meta ids (Chordstream, Burst, Anchor, LN Hold/Release, LN%, Tech, Stream). This library currently produces the five persisted radar axes Ez stores (`Bracket`, `Chord`, `Jack`, `Delay`, `Dump`); LN% remains a display-only derived spoke.
- PPP osu/taiko/catch packs convert through the Rust playable converters; golden parity vs Ez's ruleset-registered PPP calculators is not yet asserted at the 0.002% target.
- SunnyPP / MinaPP use the mania perfect-play official PP formula with the system's star substituted, matching Ez's rating-substituted baseline path for mania.

## Build and tests

```sh
cargo check --locked --tests
cargo test --locked --lib
cargo test --locked --test abi_layout
cargo build --locked --release
```

On Windows, `build-Rust-SR-DLL.ps1` builds `target/release/rust_sr_calculator.dll` without copying files into another repository. The release workflow builds these 64-bit targets and packages the library, C header, license, and MinaCalc notice:

- Windows x86-64 (`x86_64-pc-windows-msvc`)
- Linux x86-64 GNU (`x86_64-unknown-linux-gnu`)
- macOS Intel (`x86_64-apple-darwin`)
- macOS Apple Silicon (`aarch64-apple-darwin`)

The chart-analysis golden comparison currently captures an unresolved KeyPattern Delay difference. CI compiles that test but does not run it as a passing release gate until the discrepancy is resolved.

## License

This project is licensed under GNU GPL version 3 only; see [`LICENSE`](LICENSE). Third-party components retain their own license terms and notices. In particular, `resources/EzSkills/NOTICE.md` records the MinaCalc WASM provenance, patch, and MIT license. Existing ppy MIT source notices are retained with their source files.

## C# NuGet package

The `Ez2LazerSkillAnalyzer` NuGet package provides a thin .NET 11 binding over the native C ABI and carries the Windows x64, Linux x64, macOS Intel, and macOS Apple Silicon libraries. When a `v*` release tag is pushed, the release workflow packs once and publishes the same `.nupkg` to GitHub Packages and, when configured, [nuget.org](https://www.nuget.org/).

Beatmap calls accept a `ReadOnlySpan<byte>` containing UTF-8 `.osu` data. The wrapper pins that memory only for the native call; it does not turn the data into JSON or copy the beatmap buffer. When Ez2Lazer already has Mania note data, `SR` accepts a `ReadOnlySpan<SrNote>` and passes the note array directly to Rust.

```csharp
using Ez2LazerSkillAnalyzer;

ReadOnlySpan<byte> beatmapBytes = beatmapFileBytes;
ChartDifficulty difficulty = SkillAnalyzer.ChartDifficulty(beatmapBytes);

ReadOnlySpan<SrNote> notes = parsedNotes;
SrResult sr = SkillAnalyzer.SR(notes, keyCount: 4, od: 8);

// Chart-system packs (axes + skill tags + optional SR/PP). Prefer these over composing MinaAxes + host hacks.
ChartSystemPack mina = SkillAnalyzer.Mina(beatmapBytes);
ChartSystemPack sunny = SkillAnalyzer.Ssr(beatmapBytes);
ChartSystemPack ekp = SkillAnalyzer.KeyPattern(beatmapBytes); // StarRating/PerformancePoints are null
ChartSystemPack ppp = SkillAnalyzer.Ppp(beatmapBytes, rulesetId: 3);
```

CSI metrics are exposed in `CsiAnalysis.Metrics` using `CsiMetricIndex` for stable field names. Skill tags on `ChartSystemPack` are each system's own tag product, not CSI. The package contains the native runtime assets and loads the matching library through .NET P/Invoke. The C header and native binaries are included for hosts that call the ABI directly. Package metadata identifies this project as GPL-3.0-only; the MinaCalc notice is included alongside the license.


### Installing the package

If the version is on nuget.org:

```sh
dotnet add package Ez2LazerSkillAnalyzer
```

The package is also on the repository owner’s GitHub Packages feed (`dotnet add package Ez2LazerSkillAnalyzer --source github`; authentication required). The NuGet version omits the leading `v` from the release tag.

Automated nuget.org publish uses [Trusted Publishing](https://learn.microsoft.com/en-us/nuget/nuget-org/trusted-publishing): configure a policy on nuget.org for workflow `release.yml` (no long-lived API keys in the repo). To push an existing Release `.nupkg` without rebuilding, run the **Release native libraries and NuGet package** workflow manually with `release_tag` (for example `v0.1.0-preview.5`).

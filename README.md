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
- Fixed-layout C ABI calls for difficulty, score performance, chart skill analysis, and the legacy SR calculation interface.

Chart analysis is split into typed passes and can be composed without serialization. Player history, database, UI, and persistent cache behavior remain in the host application. Some cross-conversion and chart-pattern outputs still need additional C#-generated goldens before claiming the 0.002% parity target.

## Native C ABI

The C/C++ declarations and compile-time layout checks are in [`include/ez2lazer_skill_analyzer.h`](include/ez2lazer_skill_analyzer.h). The byte-input API is intended for game integration:

- `ez_calculate_chart_difficulty` calculates the source ruleset difficulty.
- `ez_calculate_chart_difficulty_for_ruleset` calculates difficulty for a selected target ruleset.
- `ez_calculate_score_performance` calculates score performance from a fixed-layout score input.
- `ez_calculate_mina_chart_axes` and `ez_analyze_csi_chart` expose Mania chart skills.
- `ez_calculate_sr` accepts host-provided note data; `ez_get_sr_cross_matrix` exposes the matching coefficient table.

All byte-input functions take a pointer and length, do not require JSON, and leave output structures untouched on failure. The older `ez_calculate_sr_for_file` export accepts UTF-8 path bytes and remains for compatibility; new callers should prefer the in-memory byte APIs.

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
```

CSI metrics are exposed in `CsiAnalysis.Metrics` using `CsiMetricIndex` for stable field names. The package contains the native runtime assets and loads the matching library through .NET P/Invoke. The C header and native binaries are included for hosts that call the ABI directly. Package metadata identifies this project as GPL-3.0-only; the MinaCalc notice is included alongside the license.


### Installing the package

If the version is on nuget.org, install from the public gallery (no extra feed configuration):

```sh
dotnet add package Ez2LazerSkillAnalyzer
```

The package is also published to the repository owner’s GitHub Packages NuGet feed. Configure that source for your GitHub account, then install with:

```sh
dotnet add package Ez2LazerSkillAnalyzer --source github
```

GitHub Packages authentication is required for that feed. The NuGet version omits the leading `v` from the release tag.

To push an already-built package from a GitHub Release to nuget.org manually:

```sh
dotnet nuget push Ez2LazerSkillAnalyzer.<version>.nupkg \
  --api-key <nuget.org API key> \
  --source https://api.nuget.org/v3/index.json
```

For automated nuget.org publish on tag push via [Trusted Publishing](https://learn.microsoft.com/en-us/nuget/nuget-org/trusted-publishing):

1. On nuget.org, open **Trusted Publishing** and add a policy for this repository with workflow file `release.yml` (filename only, not the `.github/workflows/` path).
2. Add repository secret `NUGET_USER` to your nuget.org **profile name** (not your email).

The release job uses `NuGet/login@v1` to exchange a GitHub OIDC token for a short-lived API key immediately before `dotnet nuget push`. No long-lived nuget.org API key is stored in the repo. If `NUGET_USER` is unset, nuget.org publish is skipped.

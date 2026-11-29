# Ez2Lazer Skill Analyzer

A standalone Rust library for osu! beatmap parsing, difficulty, performance, and chart-skill analysis. It accepts `.osu` bytes directly and exposes both a Rust API and a versioned C ABI for native hosts such as Ez2Lazer.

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

The C/C++ declarations and compile-time layout checks are in [`include/ez2lazer_skill_analyzer.h`](include/ez2lazer_skill_analyzer.h). The versioned byte-input API is intended for game integration:

- `ez_chart_difficulty_from_bytes_v1` calculates the source ruleset difficulty.
- `ez_chart_difficulty_for_ruleset_from_bytes_v1` calculates difficulty for a selected target ruleset.
- `ez_score_performance_from_bytes_v1` calculates score performance from a fixed-layout score input.
- `ez_mina_chart_axes_from_bytes_v1` and `ez_csi_chart_analysis_from_bytes_v1` expose Mania chart skills.
- `ez_sr_calculate` accepts host-provided note data; `ez_sr_cross_matrix` exposes the matching coefficient table.

All byte-input functions take a pointer and length, do not require JSON, and leave output structures untouched on failure. The older `calculate_sr_from_osu_file` export accepts UTF-8 path bytes and remains for compatibility; new callers should prefer the in-memory byte APIs.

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
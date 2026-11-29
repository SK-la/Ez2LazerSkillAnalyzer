# Isolated C# chart-analysis reference

This optional project compiles chart-only CSI, LeoBlack, and Mania key-pattern sources from a sibling `osu-osu_analysis` checkout. It supplies only the framework localization and collection-extension types needed by those files; it does not build osu.Framework. It is used only to regenerate the checked-in Rust comparison golden and is not a build or runtime dependency of this repository.

From this repository root, regenerate the deterministic chart digest with:

```powershell
dotnet run --project tests/reference/ChartReference.csproj `
  '-p:Ez2LazerRoot=E:/path/to/osu-osu_analysis' -- `
  tests/fixtures/chart-analysis.golden.tsv
```

The Rust comparison test is `cargo test --locked --test chart_analysis_golden`. It currently records an unresolved KeyPattern Delay difference on the 4K RC fixture, so the comparison test is not part of the passing release gate until that parity issue is fixed.
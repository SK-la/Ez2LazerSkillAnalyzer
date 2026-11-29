$ErrorActionPreference = 'Stop'

Push-Location $PSScriptRoot
try {
    cargo build --locked --release
    if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

    $libraryPath = Join-Path $PSScriptRoot 'target\release\rust_sr_calculator.dll'
    if (-not (Test-Path -LiteralPath $libraryPath)) {
        throw "Expected native library was not produced: $libraryPath"
    }

    Write-Output "Built $libraryPath"
}
finally {
    Pop-Location
}
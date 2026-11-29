#!/usr/bin/env python3
"""Check the managed and native assets inside a packed NuGet package."""

import argparse
import zipfile
from pathlib import Path

LIBRARIES = {
    "win-x64": "rust_sr_calculator.dll",
    "linux-x64": "librust_sr_calculator.so",
    "osx-x64": "librust_sr_calculator.dylib",
    "osx-arm64": "librust_sr_calculator.dylib",
}


def main() -> None:
    parser = argparse.ArgumentParser()
    parser.add_argument("--package", required=True, type=Path)
    parser.add_argument("--rid", action="append", choices=LIBRARIES)
    parser.add_argument("--all-platforms", action="store_true")
    args = parser.parse_args()
    if args.all_platforms == bool(args.rid):
        parser.error("provide either --all-platforms or one or more --rid values")
    expected_rids = LIBRARIES if args.all_platforms else set(args.rid)

    if not args.package.is_file():
        parser.error(f"NuGet package not found: {args.package}")
    with zipfile.ZipFile(args.package) as package:
        contents = set(package.namelist())
    required = {
        "lib/net11.0/Ez2LazerSkillAnalyzer.dll",
        "README.md",
        "license/LICENSE",
        "NOTICE-MinaCalc.md",
        "include/ez2lazer_skill_analyzer.h",
    }
    required.update(f"runtimes/{rid}/native/{LIBRARIES[rid]}" for rid in expected_rids)
    missing = sorted(required - contents)
    if missing:
        parser.error("NuGet package is missing required entries: " + ", ".join(missing))
    print(f"Verified {args.package}: {', '.join(sorted(expected_rids))}")


if __name__ == "__main__":
    main()

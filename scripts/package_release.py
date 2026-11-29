#!/usr/bin/env python3
"""Package one native library for GitHub releases and NuGet runtime assets."""

import argparse
import hashlib
import re
import shutil
import zipfile
from pathlib import Path

LIBRARIES = {
    "x86_64-pc-windows-msvc": "rust_sr_calculator.dll",
    "x86_64-unknown-linux-gnu": "librust_sr_calculator.so",
    "x86_64-apple-darwin": "librust_sr_calculator.dylib",
    "aarch64-apple-darwin": "librust_sr_calculator.dylib",
}
RIDS = {
    "x86_64-pc-windows-msvc": "win-x64",
    "x86_64-unknown-linux-gnu": "linux-x64",
    "x86_64-apple-darwin": "osx-x64",
    "aarch64-apple-darwin": "osx-arm64",
}


def main() -> None:
    parser = argparse.ArgumentParser()
    parser.add_argument("--target", choices=LIBRARIES, required=True)
    parser.add_argument("--version", required=True)
    args = parser.parse_args()

    if not re.fullmatch(r"v?[0-9A-Za-z][0-9A-Za-z.+-]*", args.version):
        parser.error("version must be a simple release tag such as v1.0.0")

    root = Path(__file__).resolve().parents[1]
    library_name = LIBRARIES[args.target]
    library = root / "target" / args.target / "release" / library_name
    if not library.is_file():
        parser.error(f"native library not found: {library}")

    dist = root / "dist"
    dist.mkdir(exist_ok=True)
    rid_asset = dist / "nuget-assets" / "runtimes" / RIDS[args.target] / "native" / library_name
    rid_asset.parent.mkdir(parents=True, exist_ok=True)
    shutil.copy2(library, rid_asset)

    stem = f"Ez2LazerSkillAnalyzer-{args.version}-{args.target}"
    archive = dist / f"{stem}.zip"
    files = [
        (library, library_name),
        (root / "include" / "ez2lazer_skill_analyzer.h", "include/ez2lazer_skill_analyzer.h"),
        (root / "LICENSE", "LICENSE"),
        (root / "README.md", "README.md"),
        (root / "resources" / "EzSkills" / "NOTICE.md", "NOTICE-MinaCalc.md"),
    ]
    missing = [str(path) for path, _ in files if not path.is_file()]
    if missing:
        parser.error("required package files are missing: " + ", ".join(missing))

    with zipfile.ZipFile(archive, "w", compression=zipfile.ZIP_DEFLATED, compresslevel=9) as package:
        for source, name in files:
            package.write(source, name)

    digest = hashlib.sha256(archive.read_bytes()).hexdigest()
    checksum = dist / f"{stem}.sha256"
    checksum.write_text(f"{digest}  {archive.name}\n", encoding="ascii")
    print(archive)
    print(checksum)
    print(rid_asset)


if __name__ == "__main__":
    main()

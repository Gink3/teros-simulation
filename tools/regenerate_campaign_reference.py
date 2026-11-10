#!/usr/bin/env python3
"""Rebuild the checked Godot day90→day120 campaign parity fixture.

This invokes only the read-only source runner in the sibling Teros project,
then packages its output with the original day90 source export. The source tree
is not edited. Requires the repository's configured headless Godot binary.
"""
import argparse
import gzip
import json
import subprocess
from pathlib import Path


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--source", type=Path, default=Path(__file__).resolve().parents[2] / "teros")
    parser.add_argument(
        "--input", type=Path, default=Path("/home/gink/proj/teros/build/campaign-autonomous-day90.json")
    )
    parser.add_argument("--days", type=int, default=30)
    parser.add_argument(
        "--fixture",
        type=Path,
        default=Path(__file__).resolve().parents[1]
        / "tests/fixtures/campaign-day90-120-reference.json.gz",
    )
    parser.add_argument("--godot", type=Path)
    args = parser.parse_args()

    source = args.source.resolve()
    input_path = args.input.resolve()
    godot = (args.godot or source / ".tools/godot").resolve()
    output_path = source / "build/campaign-autonomous-day120-source-current.json"
    if not source.is_dir() or not input_path.is_file() or not godot.is_file():
        parser.error("source project, day90 input, or headless Godot executable is missing")
    command = [
        str(godot),
        "--headless",
        "--path",
        str(source),
        "--script",
        "res://tools/advance_setting_world.gd",
        "--",
        f"--input={input_path}",
        f"--days={args.days}",
        f"--output={output_path}",
    ]
    subprocess.run(command, check=True)
    before = json.loads(input_path.read_text())
    after = json.loads(output_path.read_text())
    payload = json.dumps(
        {"days": args.days, "before": before, "after": after},
        separators=(",", ":"),
        ensure_ascii=False,
    ).encode("utf-8")
    args.fixture.parent.mkdir(parents=True, exist_ok=True)
    args.fixture.write_bytes(gzip.compress(payload, compresslevel=9, mtime=0))
    print(f"wrote {args.fixture} ({len(payload)} source JSON bytes)")


if __name__ == "__main__":
    main()

#!/usr/bin/env python3
"""Rebuild the checked 16-resident, 365-day economy/world parity fixture.

The source opening export is embedded in the checked fixture, so regeneration
needs no ignored build artifact. This invokes the read-only source runner in the
historical Teros checkout and writes only the requested Rust-repository fixture.
"""
import argparse
import gzip
import json
import subprocess
import tempfile
from pathlib import Path


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--source", type=Path, required=True, help="Historical Teros checkout with the Godot runner")
    parser.add_argument("--days", type=int, default=365)
    parser.add_argument(
        "--fixture",
        type=Path,
        default=Path(__file__).resolve().parents[1]
        / "tests/fixtures/economy-forest-16-365.json.gz",
    )
    parser.add_argument("--godot", type=Path)
    args = parser.parse_args()
    if args.days < 1:
        parser.error("--days must be positive")
    if not args.fixture.is_file():
        parser.error(f"checked fixture is missing: {args.fixture}")

    source = args.source.resolve()
    if not (source / "tools/advance_setting_world.gd").is_file():
        parser.error("--source must point to a historical Teros checkout with the Godot runner (e.g. 8ed50526)")
    godot = (args.godot or source / ".tools/godot").resolve()
    if not source.is_dir() or not godot.is_file():
        parser.error("source project or configured headless Godot executable is missing")

    with gzip.open(args.fixture, "rt", encoding="utf-8") as stream:
        previous = json.load(stream)
    before = previous["before"]
    scratch = Path(__file__).resolve().parents[1] / "build"
    scratch.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(prefix="economy-year-", dir=scratch) as temporary:
        temp = Path(temporary)
        input_path = temp / "opening.json"
        output_path = temp / "source-after.json"
        input_path.write_text(json.dumps(before, separators=(",", ":")), encoding="utf-8")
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
        after = json.loads(output_path.read_text(encoding="utf-8"))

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

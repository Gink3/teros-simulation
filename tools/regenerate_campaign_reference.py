#!/usr/bin/env python3
"""Rebuild the checked Godot day90→day120 campaign parity fixture.

This invokes only the read-only source runner in the historical Teros checkout,
then packages its output with the original day90 source export. The source tree
is not edited. Requires the repository's configured headless Godot binary.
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
    parser.add_argument(
        "--input", type=Path, help="Optional opening export; defaults to the checked fixture’s embedded opening"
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
    if not (source / "tools/advance_setting_world.gd").is_file():
        parser.error("--source must point to a historical Teros checkout with the Godot runner (e.g. 8ed50526)")
    godot = (args.godot or source / ".tools/godot").resolve()
    if not source.is_dir() or not godot.is_file() or args.days < 1:
        parser.error("source project, headless Godot executable and positive duration are required")
    if args.input:
        before = json.loads(args.input.read_text(encoding="utf-8"))
    else:
        with gzip.open(args.fixture, "rt", encoding="utf-8") as fixture:
            before = json.load(fixture)["before"]
    scratch = Path(__file__).resolve().parents[1] / "build"
    scratch.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(prefix="campaign-reference-", dir=scratch) as temporary:
        directory = Path(temporary)
        input_path = directory / "opening.json"
        output_path = directory / "source-after.json"
        input_path.write_text(json.dumps(before), encoding="utf-8")
        command = [str(godot), "--headless", "--path", str(source), "--script",
                   "res://tools/advance_setting_world.gd", "--", f"--input={input_path}",
                   f"--days={args.days}", f"--output={output_path}"]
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

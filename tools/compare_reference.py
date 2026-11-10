#!/usr/bin/env python3
"""Compare source-generated test fixtures with Rust probes, without rerunning rules."""
import argparse
import json
from pathlib import Path


def differences(expected, actual, path=""):
    if isinstance(expected, dict) and isinstance(actual, dict):
        for key in sorted(expected.keys() | actual.keys()):
            if key not in expected or key not in actual:
                yield path + "/" + key, expected.get(key), actual.get(key)
            else:
                yield from differences(expected[key], actual[key], path + "/" + key)
    elif isinstance(expected, list) and isinstance(actual, list):
        if len(expected) != len(actual):
            yield path + "/length", len(expected), len(actual)
        for index, (left, right) in enumerate(zip(expected, actual)):
            yield from differences(left, right, f"{path}/{index}")
    elif isinstance(expected, bool) != isinstance(actual, bool) or expected != actual:
        yield path, expected, actual


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--reference", type=Path, required=True)
    parser.add_argument("--actual", type=Path, required=True)
    args = parser.parse_args()
    reference = json.loads(args.reference.read_text())
    actual = json.loads(args.actual.read_text())
    failed = False
    for group in ("names", "food", "food_days", "worlds", "founders", "reproduction", "environment"):
        rows = list(differences(reference.get(group), actual.get(group), group))
        print(f"{group}: {'FAIL' if rows else 'PASS'} ({len(reference.get(group, []))} source cases)")
        for path, expected, observed in rows[:10]:
            print(f"  {path}: expected {expected!r}; observed {observed!r}")
        failed |= bool(rows)
    return int(failed)


if __name__ == "__main__":
    raise SystemExit(main())

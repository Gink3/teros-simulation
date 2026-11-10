#!/usr/bin/env python3
"""Compare exported state and historical meaning without executing simulation rules."""
import argparse
import base64
import gzip
import hashlib
import itertools
import math
import json
from pathlib import Path
from compare_reference import differences


def normalize(value):
    if isinstance(value, list):
        return [normalize(row) for row in value]
    if not isinstance(value, dict):
        return value
    if {"payload", "payload_sha256", "sha256", "bytes", "count"} <= value.keys():
        payload = value["payload"]
        if hashlib.sha256(payload.encode()).hexdigest() != value["payload_sha256"]:
            raise ValueError("Invalid compressed block checksum")
        size = value["bytes"]
        if isinstance(size, bool) or not isinstance(size, (int, float)) or not math.isfinite(size) or int(size) != size or not 2 <= size <= 16 * 1024 * 1024:
            raise ValueError("Invalid block size")
        packed = base64.b64decode(payload, validate=True)
        # Bound decompression even for a corrupted comparison input.
        import io
        with gzip.GzipFile(fileobj=io.BytesIO(packed)) as stream:
            raw = stream.read(int(size) + 1)
        if len(raw) != value["bytes"] or hashlib.sha256(raw).hexdigest() != value["sha256"]:
            raise ValueError("Invalid uncompressed block checksum")
        rows = json.loads(raw)
        if len(rows) != value["count"]:
            raise ValueError("Invalid block row count")
        metadata = {k: normalize(v) for k, v in value.items()
                    if k not in {"payload", "payload_sha256", "sha256", "bytes"}}
        metadata["decoded_rows"] = normalize(rows)
        return metadata
    return {key: normalize(row) for key, row in value.items()}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--reference", type=Path, required=True)
    parser.add_argument("--actual", type=Path, required=True)
    parser.add_argument("--limit", type=int, default=8)
    args = parser.parse_args()
    if not 1 <= args.limit <= 100:
        parser.error("--limit must be in 1..100")
    expected = json.loads(args.reference.read_text())
    actual = json.loads(args.actual.read_text())
    failed = False
    for key in ("regional_plan", "regional_graph", "society", "regional_wildlife", "setting_history"):
        rows = list(itertools.islice(differences(normalize(expected.get(key)), normalize(actual.get(key)), key), args.limit))
        print(f"{key}: {'FAIL' if rows else 'PASS'}")
        for path, left, right in rows:
            print(f"  {path}: expected {repr(left)[:240]}; observed {repr(right)[:240]}")
        failed |= bool(rows)
    return int(failed)


if __name__ == "__main__":
    raise SystemExit(main())

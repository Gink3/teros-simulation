#!/usr/bin/env python3
"""Regenerate the native closed-border fixture from its retained authored opening.

The small scenario stays below capacity; selector pressure is supplied separately
by the regression test. No people, stocks or proof records are fabricated here.
"""
import argparse
import gzip
import hashlib
import json
from pathlib import Path
import subprocess
import tempfile


def main():
    root = Path(__file__).resolve().parents[1]
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--binary', type=Path, default=root / 'target/release/teros-simulation')
    parser.add_argument('--fixture', type=Path, default=root / 'tests/fixtures/border-retirement-closed-world.json.gz')
    parser.add_argument('--input', type=Path, help='Optional alternate authored opening')
    parser.add_argument('--output', type=Path, help='Defaults to replacing the chosen fixture')
    args = parser.parse_args()
    binary = args.binary.resolve()
    with gzip.open(args.fixture, 'rt') as stream:
        original = json.load(stream)
    before = json.loads(args.input.read_text()) if args.input else original['before']
    capabilities = json.loads(subprocess.check_output([str(binary), 'capabilities']))
    scratch = root / 'build'
    scratch.mkdir(exist_ok=True)
    with tempfile.TemporaryDirectory(prefix='border-retirement-', dir=scratch) as temporary:
        folder = Path(temporary)
        opening = folder / 'opening.json'
        output = folder / 'after.json'
        opening.write_text(json.dumps(before, ensure_ascii=False, separators=(',', ':')))
        command = [str(binary), 'advance', f'--input={opening}', '--days=12', f'--output={output}']
        subprocess.run(command, check=True, timeout=300)
        after = json.loads(output.read_text())
        source_sha = hashlib.sha256(opening.read_bytes()).hexdigest()
    owner = next(key for key, row in after['society']['neighborhoods']['expeditions'].items()
                 if row['stage'] == 'returned' and row['closing'] == 0)
    if len(after['regional_graph']['groups']) >= 512:
        raise RuntimeError('The fixture must isolate an ordinary completed border lifecycle below capacity')
    payload = {'kind': 'teros_native_border_retirement_fixture', 'before': before,
               'world': after, 'owner_id': owner, 'days': 12,
               'reference': {'source_sha256': capabilities['build']['source_sha256'],
                             'engine_sha256': hashlib.sha256(binary.read_bytes()).hexdigest(),
                             'opening_sha256': source_sha,
                             'origin': 'Actual authored32-resident day60-to72 native continuation, below512 graph groups; no capacity cleanup triggered'}}
    destination = args.output or args.fixture
    destination.parent.mkdir(parents=True, exist_ok=True)
    destination.write_bytes(gzip.compress(json.dumps(payload, ensure_ascii=False, separators=(',', ':')).encode(), mtime=0))
    print(f'Wrote {destination}; returned expedition {owner}')


if __name__ == '__main__':
    main()

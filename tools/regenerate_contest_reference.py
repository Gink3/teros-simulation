#!/usr/bin/env python3
"""Generate source-backed contest transactions or closures without editing source rules.

Godot is reference tooling only; the native engine never calls this exporter.
The manifest hashes all source scripts and tests, including any local changes.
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
    parser.add_argument('--suite', choices=['transactions', 'closures'], default='transactions')
    parser.add_argument('--source', type=Path, default=root.parent / 'teros')
    parser.add_argument('--godot', type=Path)
    parser.add_argument('--fixture', type=Path)
    args = parser.parse_args()
    source = args.source.resolve()
    if args.fixture is None:
        args.fixture = root / f'tests/fixtures/contested-{args.suite}-reference.json.gz'
    template = root / f'tools/reference/contest_{args.suite}.gd'
    files = sorted([*source.glob('scripts/**/*.gd'), *source.glob('tests/**/*.gd')])
    hashes = {str(p.relative_to(source)): hashlib.sha256(p.read_bytes()).hexdigest() for p in files}
    scratch = root / 'build'
    scratch.mkdir(exist_ok=True)
    with tempfile.TemporaryDirectory(prefix='contest-reference-', dir=scratch) as temporary:
        directory = Path(temporary)
        exporter = directory / 'export.gd'
        exporter.write_bytes(template.read_bytes())
        output = directory / 'oracle.json'
        command = [str((args.godot or source / '.tools/godot').resolve()), '--headless',
                   '--path', str(source), '--script', str(exporter), '--', f'--output={output}']
        completed = subprocess.run(command, timeout=300, capture_output=True, text=True)
        print(completed.stdout, end='')
        print(completed.stderr, end='')
        completed.check_returncode()
        if 'ERROR:' in completed.stdout or 'ERROR:' in completed.stderr:
            raise RuntimeError('Reference exporter reported an engine/script error')
        payload = json.loads(output.read_text())
    after_hashes = {str(p.relative_to(source)): hashlib.sha256(p.read_bytes()).hexdigest() for p in files}
    if hashes != after_hashes:
        raise RuntimeError('Source changed during reference generation')
    if len(payload['cases']) != 10 or (args.suite == 'transactions' and len(payload['choice_cases']) != 8):
        raise RuntimeError('Incomplete reference output')
    payload['reference'] = {
        'source_commit': subprocess.check_output(['git', '-C', str(source), 'rev-parse', 'HEAD'], text=True).strip(),
        'source_sha256': hashes,
        'exporter_sha256': hashlib.sha256(template.read_bytes()).hexdigest(),
        'runtime': 'Godot reference only; not a native runtime dependency',
    }
    packed = json.dumps(payload, ensure_ascii=False, separators=(',', ':')).encode()
    args.fixture.parent.mkdir(parents=True, exist_ok=True)
    args.fixture.write_bytes(gzip.compress(packed, mtime=0))
    print(f'Wrote {args.fixture}: {len(packed)} JSON bytes')


if __name__ == '__main__':
    main()

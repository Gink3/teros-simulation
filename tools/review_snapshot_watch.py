#!/usr/bin/env python3
"""Review immutable, bounded result snapshots without restarting model runs.

The preparation registry pins a separately audited reviewer, regression tests,
and preserved original failures. This controller never parses world documents.
"""
import argparse
import hashlib
import json
from pathlib import Path
import subprocess
import sys
import time

SECTIONS = ('pairs', 'triples', 'refusals', 'partial', 'large')
LIMIT = 64 * 1024**2


def digest(path):
    h = hashlib.sha256()
    with path.open('rb') as stream:
        for block in iter(lambda: stream.read(1024**2), b''):
            h.update(block)
    return h.hexdigest()


def bounded(path):
    assert path.stat().st_size < LIMIT, path
    data = path.read_bytes()
    assert len(data) < LIMIT, path
    return data, json.loads(data)


def write_new(path, value):
    with path.open('x') as stream:
        json.dump(value, stream, indent=2)
        stream.write('\n')


def signature(states):
    """Ignore in-flight timings; review each new completed case or terminal state."""
    return {name: [state['status'], [c['name'] for c in state['cases']
                                     if c['status'] == 'completed']]
            for name, state in states.items()}


def verify_preparation(directory, expected):
    prep_path = directory / 'preparation.json'
    assert digest(prep_path) == expected, 'Preparation registry changed'
    _, prep = bounded(prep_path)
    for name, key in [('original-reviewer.py', 'original_source_sha256'),
                      ('review_acceptance.py', 'fixed_source_sha256'),
                      ('test_review_graphs.py', 'test_source_sha256')]:
        assert digest(directory / name) == prep[key], name
    for name, expected_hash in prep['preserved'].items():
        assert digest(Path(name)) == expected_hash, name
    return prep


def capture(parent):
    raw, states = {}, {}
    for section in SECTIONS:
        raw[section], states[section] = bounded(parent / f'result-{section}.json')
        assert states[section]['status'] != 'failed', f'{section} producer failed'
    return raw, states


def unit_state(unit):
    data = subprocess.check_output(
        ['systemctl', '--user', 'show', unit, '-p', 'ActiveState', '-p', 'MainPID'],
        text=True)
    return dict(line.split('=', 1) for line in data.splitlines())


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('directory', type=Path)
    parser.add_argument('--preparation-sha256', required=True)
    parser.add_argument('--producer-unit', required=True)
    args = parser.parse_args()
    directory = args.directory.resolve()
    prep = verify_preparation(directory, args.preparation_sha256)
    parent = Path(prep['parent_root'])
    snapshots = directory / 'snapshots'
    snapshots.mkdir(exist_ok=True)
    # Refuse to reuse a controller directory; previous snapshots are immutable.
    assert not any(snapshots.iterdir()), 'Choose a new recovery directory'
    with (directory / 'tests.stdout').open('x') as out, (directory / 'tests.stderr').open('x') as err:
        test = subprocess.run([sys.executable, '-m', 'unittest', 'discover', '-s',
                               str(directory), '-p', 'test_review_graphs.py', '-v'],
                              stdout=out, stderr=err)
    assert test.returncode == 0, 'Review regression tests failed'
    previous = None
    index = 0
    while True:
        verify_preparation(directory, args.preparation_sha256)
        raw, states = capture(parent)
        key = signature(states)
        complete = all(s['status'] == 'completed' for s in states.values())
        producer = unit_state(args.producer_unit)
        if not complete and not (producer['ActiveState'] == 'active' and int(producer['MainPID']) > 0):
            # The producer may have finished between capture and systemctl.
            raw, states = capture(parent)
            key = signature(states)
            complete = all(s['status'] == 'completed' for s in states.values())
            assert complete, f'Incomplete producer is terminal: {producer}'
        if key != previous:
            index += 1
            snapshot = snapshots / f'{index:03}'
            snapshot.mkdir()
            for section, data in raw.items():
                with (snapshot / f'result-{section}.json').open('xb') as stream:
                    stream.write(data)
            command = [sys.executable, str(directory / 'review_acceptance.py'),
                       '--snapshot', str(snapshot)]
            if not complete:
                command.append('--partial')
            started = time.time()
            with (snapshot / 'stdout').open('x') as out, (snapshot / 'stderr').open('x') as err:
                result = subprocess.run(command, cwd=prep['source_worktree'], stdout=out, stderr=err)
            verify_preparation(directory, args.preparation_sha256)
            _, report = bounded(snapshot / 'review.json')
            files = {p.name: digest(p) for p in snapshot.iterdir() if p.is_file()}
            write_new(snapshot / 'review-source.json', {
                'controller_sha256': digest(Path(__file__)),
                'preparation_sha256': args.preparation_sha256,
                'reviewer_sha256': prep['fixed_source_sha256'],
                'test_sha256': prep['test_source_sha256'],
                'parent_root': str(parent), 'producer_unit': args.producer_unit,
                'producer_at_capture': producer, 'signature': key,
                'complete_capture': complete, 'command': command,
                'exit_code': result.returncode, 'seconds': time.time() - started,
                'files': files, 'status': report['status'],
            })
            print(json.dumps({'snapshot': str(snapshot), 'status': report['status'],
                              'cases': len(report.get('cases', [])),
                              'pending': report.get('pending', [])}), flush=True)
            assert result.returncode == 0 and report['status'] != 'failed'
            if complete:
                assert report['status'] == 'passed'
                return
            previous = key
        time.sleep(30)


if __name__ == '__main__':
    main()

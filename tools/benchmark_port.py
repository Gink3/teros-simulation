#!/usr/bin/env python3
"""Matched execution acceptance benchmark; requires a historical Teros checkout.

World generation is preparation outside the measured advance processes. Results
include startup, load, validation, simulation, save and shutdown, but exclude build.
"""
import argparse
import sys, json, gzip, hashlib, subprocess, time, statistics
from pathlib import Path
root = Path(__file__).resolve().parents[1]
parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument('--source', type=Path, required=True, help='Historical Teros checkout with the Godot runner')
parser.add_argument('--godot', type=Path, help='Headless Godot executable')
parser.add_argument('--binary', type=Path, default=root / 'target/release/teros-simulation')
parser.add_argument('--output', type=Path, default=root / 'build/port-acceptance')
parser.add_argument('--build-info', type=Path)
args = parser.parse_args()
source = args.source.resolve()
if not (source / 'tools/advance_setting_world.gd').is_file():
    parser.error('--source must point to a historical Teros checkout with the Godot runner (e.g. 8ed50526)')
native = (args.godot or source / '.tools/godot').resolve()
if not native.is_file():
    parser.error('headless Godot executable is missing; specify it with --godot')
sys.path[:0] = [str(root / 'tools'), str(source / 'tools')]
from profile_setting_pipeline import measure
from compare_worlds import normalize
from compare_reference import differences
out = args.output.resolve()
out.mkdir(exist_ok=True, parents=True)
binary = args.binary.resolve()
fields = ['regional_plan', 'regional_graph', 'society', 'regional_wildlife', 'setting_history']
report = {'kind': 'teros_final_port_acceptance', 'build': json.load(open(args.build_info)) if args.build_info else {'binary_sha256': hashlib.sha256(binary.read_bytes()).hexdigest()}, 'scenarios': [], 'timing_scope': 'Fresh child processes, input validation, advancement, final validation, serialization, atomic write and shutdown; compiler time excluded. Local measurements include system load.'}

def run(backend, opening, days, tag):
    output = out / f'{tag}-{backend}.json'
    profile = out / f'{tag}-{backend}-phases.json'
    cmd = [str(binary), 'advance'] if backend == 'rust' else [str(native), '--headless', '--path', str(source), '--script', 'res://tools/advance_setting_world.gd', '--']
    cmd += [f'--input={opening}', f'--days={days}', f'--output={output}', f'--profile-output={profile}']
    rss = out / f'{tag}-{backend}-rss.txt'
    row = measure(['/usr/bin/time', '-f', '%M', '-o', str(rss)] + cmd, source)
    row['peak_rss_kib'] = int(rss.read_text().strip().splitlines()[-1])
    row['phases'] = json.load(open(profile))
    row['output'] = str(output)
    assert row['success'], row
    return row
for name, fixture in [('month16', 'world-forest-16-30.json.gz'), ('month100', 'residents-scale-100-reference.json.gz'), ('year16', 'economy-forest-16-365.json.gz')]:
    f = json.load(gzip.open(root / 'tests/fixtures' / fixture, 'rt'))
    before = f['before']
    days = int(f.get('days', 30 if name.startswith('month') else 365))
    opening = out / f'{name}-opening.json'
    opening.write_text(json.dumps(before, separators=(',', ':')))
    trials = []
    for trial in range(3 if name == 'month16' else 1):
        pair = {backend: run(backend, opening, days, f'{name}-{trial + 1}') for backend in ['reference', 'rust']}
        a, b = [json.load(open(pair[k]['output'])) for k in ['reference', 'rust']]
        for key in fields:
            diff = next(iter(differences(normalize(a[key]), normalize(b[key]))), None)
            assert diff is None, (name, key, diff)
        pair['all_core_fields_match'] = True
        trials.append(pair)
    row = {'name': name, 'opening_residents': sum((p['alive'] for p in before['society']['people'].values())), 'days': days, 'trials': trials}
    report['scenarios'].append(row)
    print('MATCHED', name, days, 'reference', round(statistics.median((x['reference']['total_seconds'] for x in trials)), 3), 'rust', round(statistics.median((x['rust']['total_seconds'] for x in trials)), 3), flush=True)
    Path(out / 'report.json').write_text(json.dumps(report, indent=2) + '\n')

def scale_opening(families, budget):
    opening = out / f'scale-{families * 4}-opening.json'
    subprocess.run([str(binary), 'generate', '--seed=42', '--scope=region', '--width=128', '--height=64', '--biome=forest', f'--settler-parties={families}', '--founding-households=fixed_four', '--founding-spacing=legacy', '--arrival-layout=clustered', '--food-support=catchment', f'--action-budget={budget}', f'--output={opening}'], check=True, stdout=subprocess.DEVNULL)
    return opening
opening = scale_opening(250, 'legacy')
pair = {b: run(b, opening, 1, 'day1000') for b in ['reference', 'rust']}
a, b = [json.load(open(pair[k]['output'])) for k in ['reference', 'rust']]
for key in fields:
    assert next(iter(differences(normalize(a[key]), normalize(b[key]))), None) is None, key
report['scenarios'].append({'name': 'day1000', 'opening_residents': 1000, 'days': 1, 'trials': [dict(pair, all_core_fields_match=True)]})
print('MATCHED day1000', pair['reference']['total_seconds'], pair['rust']['total_seconds'], flush=True)
opening = scale_opening(2500, 'resident')
row = run('rust', opening, 1, 'day10000')
w = json.load(open(row['output']))
soc = w['society']
parties = soc['frontier']['parties']
world = w['regional_graph']['world']
assert sum((p['alive'] for p in soc['people'].values())) == 10000
for pid in parties:
    aid = f'{world}/frontier/{pid}/day/1'
    assert soc['decisions'][aid]['accepted']
    assert w['regional_graph']['committed_actions'][aid] > 0
assert len(parties) == 2500
from setting_replay import ReplayReader
reader = ReplayReader(w['setting_history'], world, w['regional_plan'])
reader.validate()
assert reader.at_day(1)['population'] == 10000
report['scenarios'].append({'name': 'day10000', 'opening_residents': 10000, 'days': 1, 'trials': [{'rust': row}], 'families_acting': 2500, 'python_replay': 'PASS', 'native_comparison': 'Unavailable: source validator rejects its own historical census bound at 2500 families.'})
print('SCALED day10000', row['total_seconds'], 'simulate', row['phases']['seconds']['simulate'], flush=True)
Path(out / 'report.json').write_text(json.dumps(report, indent=2) + '\n')

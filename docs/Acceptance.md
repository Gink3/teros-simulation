# Standalone Rust adoption

The setting workbench now uses the Rust executable for generation and advancement. The three requested
GPT-6 Luna workers ported geography/ecology, residents/society and economy/mobility
in parallel; shared scheduler, household, history and launcher integration were
completed in the parent task. This repository owns standalone generation and macro
execution. Python owns the workbench, charts, inspection and process supervision.

The [current streaming adoption](RecoveryStreamingAdoption.md) identifies the
placed engine, its own 611-case/82-target gate, full measurements and acceptance.
The [recovery adoption](RecoveryAdoption.md) retains the opt-in model's earlier
gate and mixed survival outcomes.
The [earlier planning/clock adoption](PlanningAdoption.md) retains its provenance.
The timings below describe the historical port
baseline; later source fingerprints and experiments retain their own scope.

Frozen fixtures retain the original GDScript results for verification. Historical
Teros checkouts can regenerate those fixtures. Godot scene attachment, rendering, local
physics and tactical play remain game-side behavior. A Godot GDExtension and
cross-platform binary packaging are separate work, not prerequisites of this CLI.
There is no Godot subprocess or interpreter in the Rust production execution path.

## Correctness gate

`cargo test --all-targets` at execution commit `d885c82` passed **142 cases across
25 nonempty test targets**, with **57.36 seconds** summed test execution time;
compiler time is separate. This includes complete 16-resident month/year,
100-resident month, an active military/political continuation, and source-created
partial-day cursors. Comparisons include all five persisted core fields and decoded
historical rows; compression checksums, sizes and counts are checked independently.

Focused scenarios also cover founder families, single/twin/triplet births, household
admissions and tools, migration, civic decisions, office transitions, nonempty
political-review cursors and expected action refusals. These are bounded verification
scenarios, not proof of every possible world or legacy payload. Domain inventories
list remaining fixture and malformed-input coverage. Invalid invariants still stop
execution; routine refused transactions continue according to source semantics.

The Python gate passed backend selection (5 cases), workbench views (43), and live
execution contracts (3). Real Tk dialogs, Rust generation through UI settings, loading
the generated world and the actual background worker's opening/final samples were
also exercised. Workbench adoption is committed in Teros as `a86d6378`.

## Measured execution

See [acceptance-results.json](acceptance-results.json) for pinned source/build
provenance and local measurements. The table records **end-to-end child-process
wall time**, including startup, load, validation, advancement, serialization, atomic
publication and shutdown. Generation and compiler time are outside those timings.
The 16-resident month uses three trials and reports the median; other cases use one.
Peak RSS is measured independently with `/usr/bin/time`. Results reflect this Linux
machine and its system load, not a general throughput guarantee.

| Opening residents | Days | Reference total | Rust total | Rust simulation |
|---:|---:|---:|---:|---:|
| 16 | 30 | 5.192s | 0.143s | 0.107s |
| 100 | 30 | 11.557s | 3.541s | 1.504s |
| 16 | 365 | 15.684s | 3.504s | 3.303s |
| 1,000 | 1 | 11.345s | 1.977s | 0.079s |
| 10,000 | 1 | Unavailable | 3.995s | 0.882s |

The pinned optimized build took 252.42 seconds once, using Rust 1.75.0. Execution
source remained unchanged throughout compilation; hashes are recorded in the JSON.

The matched reference cases compare the full plan, graph, society, wildlife and
history. The 10,000-resident first day uses an explicit resident-scaled action
journal: all 2,500 founding families must have a named decision and a positive
committed-action receipt, and the Python replay reader must validate and seek day 1.
The old source validator rejects its own historical census at that many families,
so no native speed ratio is claimed for that case. It is a first-day scale check,
not a claim about 10,000 residents over centuries.

New Rust worlds persist the resident-scaled budget; imports without that policy
retain the legacy limit. A legacy comparison can be created with
`generate --action-budget=legacy`. Upgrading an imported copy is explicit with
`advance --enable-scalable-actions`. See [action budgets](action-budgets.md).
Other documented compatibility corrections include household toolwork proof shape
and the expanded historical census bound; old validators are not guaranteed to
accept new scaled worlds.

## Reproduce

From this repository, with a historical Teros checkout containing the Godot runner
(for example, Teros commit `8ed50526`) and a headless Godot executable available:

```sh
cargo build --release
cargo test --all-targets
python3 tools/benchmark_port.py --source ../teros-godot-reference \
  --godot ../teros/.tools/godot --output=build/port-acceptance
```

The benchmark tool extracts checked opening fixtures, generates the two scaling
openings outside the timers, starts independent processes, compares complete core
state and decoded history, and writes detailed phases/RSS/results under `build/`.
Use `--binary` and `--build-info` for alternate Rust binaries and recorded
build provenance. Production runs need only the Rust binary, not the reference
checkout or benchmarking Python utilities.

For a long-horizon stability check from an extracted opening fixture:

```sh
python3 - <<'PY'
import gzip, json
from pathlib import Path
fixture = json.load(gzip.open('tests/fixtures/world-forest-16-30.json.gz', 'rt'))
Path('build/long-opening.json').write_text(json.dumps(fixture['before']))
PY
target/release/teros-simulation advance --input=build/long-opening.json \
  --days=3650 --output=build/long-world.json --profile-output=build/long-profile.json
target/release/teros-simulation validate --input=build/long-world.json
```

The final release completed all 3,650 days in **148.39 seconds** end to end
(145.93 seconds of simulation, 210.85 MiB peak RSS), passed final validation,
and matched the debug run across all five core fields and decoded history. The
Python replay reader validated and sought day 3,650. This extends beyond the
365-day source oracle and establishes Rust stability for that seed only, not
ten-year cross-engine parity.

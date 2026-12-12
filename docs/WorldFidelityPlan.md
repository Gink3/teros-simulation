# World fidelity and execution plan

1. Stabilize generation, regional resource ownership, same-day store responses and Workbench feature detection. Add configurable artifact retention to both the runner and Workbench. Preserve the input, resumable state, consent records and final save under every output policy.
2. Give the atlas a versioned physical model. Measure drainage, usable land and fresh water independently of grid resolution.
3. Connect renewable production, seasonal water, farming, wildlife, mortality and recovery. Reconcile every source with consumption.
4. Give families locally viable livelihoods, migration and communication, then connect settlement specialties, trade and access to transport costs.
5. Preserve named decisions through institutional responses and historical events. Expose causes in playable settlement projections.
6. Profile frontier, routing, history and validation with matched worlds. Require state parity for performance changes. Measure deliberate model changes at 30, 90 and 365 days with fixed seeds, several grids and cold reloads.

## Implementation and measurement

Use `python3 tools/measure_watersheds.py --annual > build/watershed.jsonl` from the repository root after a locked release build and creation of the build directory. This checks each save with a fresh process. Only the JSON Lines report is kept. Omit `--annual` for a shorter run that extends only mixed seed 42 through the first year.

The opening cohort is 16 clustered founding parties at seeds 42, 43 and 44. The three seeds start with 90, 93 and 98 people respectively. All four presets cover a 256 km square with 16 sectors on each axis. Day 90 resumes from day 30 and day 365 resumes from day 90. Each advance time includes process startup, load, simulation, validation and writing. Validation time measures a separate cold process. Gathering counts cumulative founding-party food. Harvest counts recorded settlement plots, excluding household parcels. The two food measures do not describe all intake.

Separate sensitivity checks hold the width at 64 km and vary forest grid size. Seed 42 on the original model gathered 272, 191 and 0 units over 15 days at 8, 16 and 32 sectors per axis. The watershed version gathered 304, 232 and 88. Fractional renewal now works at the finest resolution. Total collection still varies because sector-local stocks, movement, survey distances and initial placement differ. Wildlife cohorts are a sample of eligible sectors, so population comparisons across resolutions are inappropriate.

### Remaining development

* Model a shared reachable catchment across sectors and account for overlapping claims. Vary surface water over the year. Drainage wraps longitude, while terrestrial travel remains bounded.
* Introduce distinct fishing, storage and shelter livelihoods. Calibrate wildlife sampling by physical area, model predation and hunting, and connect grazing to the same finite biomass ledger.
* The displacement check prices journeys to ruins. Broader voluntary migration still needs known destinations, hosts, jobs, acceptance and named household choices. Trade specialization and communication remain limited.
* Trace public relief through actual collection and meals. Expeditions currently expose checkpoint condition, recent changes, fields and shelters. They do not project full civic histories, abandoned interiors or a construction economy.
* Profile history indexing and civic queries on longer-lived worlds before changing replay or persistence. Checkpoint limits leave the full current save intact. Long campaigns still need room for that save and atomic writes.

## Validation results

All four established seed-42 cases at widths 32, 48, 64 and 65 generated and passed cold validation on both landscape models. The paired Workbench integration check generated a shared-farms-and-aid opening and compared four output policies after three days. All decoded saves were identical. A separate 12-day release run with two-day checkpoints, a three-file ceiling and a 5 MiB budget retained days 8, 10 and 12 in 4,321,101 bytes. The last checkpoint matched the validated final save byte for byte.

Godot opened frozen settlement and region exports, traveled on an established road and restored a local save. The day-365 example at settlement/15/12 retained its day-315 change from founded to stable with 19 stored meals.

### Annual campaign

Each row totals the three seeds except for mean save size. Living population includes new births. Inhabited counts settlements with positive population. These are controlled examples, not a balance target.

| Preset | Day | Living | Inhabited | Ruins | Gathered | Harvested | Mean MiB |
|---|---:|---:|---:|---:|---:|---:|---:|
| mixed | 30 | 281 | 7 | 0 | 3,736 | 0 | 3.37 |
| mixed | 90 | 274 | 11 | 4 | 15,327 | 0 | 7.33 |
| mixed | 365 | 274 | 14 | 11 | 65,671 | 8,377 | 12.17 |
| forest | 30 | 280 | 11 | 0 | 3,568 | 0 | 3.37 |
| forest | 90 | 277 | 15 | 1 | 14,245 | 0 | 7.31 |
| forest | 365 | 278 | 17 | 10 | 63,718 | 13,861 | 12.17 |
| desert | 30 | 269 | 8 | 0 | 3,499 | 0 | 3.28 |
| desert | 90 | 195 | 8 | 3 | 12,414 | 0 | 7.04 |
| desert | 365 | 171 | 16 | 10 | 43,334 | 1,094 | 11.75 |
| tundra | 30 | 270 | 9 | 0 | 3,516 | 0 | 3.21 |
| tundra | 90 | 260 | 14 | 3 | 14,361 | 0 | 7.11 |
| tundra | 365 | 257 | 23 | 7 | 54,396 | 0 | 10.99 |

Desert losses continue after the first month. Tundra worlds produced no recorded settlement harvests or tracked animal cohorts in this sample. The current roster and habitat eligibility do not represent a complete cold-climate food web. High living population alongside ruins also warrants checking how long families remain mobile.

### Matched release timing

The old build at 1796efd and the revised build at e227679 used rustc 1.88.0 on x86_64 Linux. The same three original forest saves had matching input digests and resulting state digests in every corresponding trial. Figures are milliseconds for ten days, rounded to integers. The trial total sums setup, metadata, population, simulation, validation, serialization, output digest, workload and teardown timers. It excludes the shared initial file load and validation.

| Opening population and days | Original simulation | Revised simulation | Original trial total | Revised trial total |
|---|---|---|---|---|
| 90, days 1–10 | 44 / 43 | 43 / 38 / 38 | 69 / 64 | 63 / 58 / 58 |
| 327, days 1–10 | 166 / 145 | 179 / 860 / 185 | 230 / 219 | 261 / 944 / 260 |
| 90, days 31–40 | 100 / 64 | 68 / 58 / 59 | 190 / 129 | 140 / 122 / 121 |

The slower 327-person trial coincided with other tests. Seven additional trials after the campaigns finished took 157, 220, 165, 153, 149, 150 and 146 ms for simulation, with trial totals of 227, 509, 250, 231, 221, 221 and 217 ms. The timing spread precludes a general speedup claim. Measure longer runs and peak memory on an isolated host before making throughput projections.

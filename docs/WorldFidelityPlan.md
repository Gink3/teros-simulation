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

### Follow-up work identified after the watershed campaign

* Model a shared reachable catchment across sectors and account for overlapping claims. Vary surface water over the year. Drainage wraps longitude, while terrestrial travel remains bounded.
* Introduce distinct fishing, storage and shelter livelihoods. Calibrate wildlife sampling by physical area, model predation and hunting, and connect grazing to the same finite biomass ledger.
* The displacement check prices journeys to ruins. Broader voluntary migration still needs known destinations, hosts, jobs, acceptance and named household choices. Trade specialization and communication remain limited.
* Trace public relief through actual collection and meals. Expeditions currently expose checkpoint condition, recent changes, fields and shelters. They do not project full civic histories, abandoned interiors or a construction economy.
* Profile history indexing and civic queries on longer-lived worlds before changing replay or persistence. Checkpoint limits leave the full current save intact. Long campaigns still need room for that save and atomic writes.

## Watershed validation results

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

## Living-world implementation

Select `--landscape=living_v1` on a new world. The climate metadata and profile digest distinguish it from earlier saves. [Catchments](LivingCatchments.md) describes the sector ledger, weather, shore food, grazing and settlement storage. [Opportunity reports](ReportedOpportunities.md) describes work knowledge, voluntary household moves, host approval and food markets. Municipal funding, grants and collection are documented in the [runner guide](../README.md#living-worlds).

The original 64 km forest test now gathers **304, 265 and 177** units through day 15 at 8, 16 and 32 sectors per axis. The previous model gathered 304, 232 and 88. All three living runs retain 90 people. Tracked wildlife counts are 42, 35 and 35. Physical sampling reduces sensitivity to sector count, though differing coastlines, movement and observations still change results. All four established grids also generated and reloaded. Godot restored both an expedition to a ruined settlement and a regional save after traveling to a neighboring town.

### Annual living-world results

Run `python3 tools/measure_watersheds.py --landscape=living_v1 --annual` after building the simulator. The table uses the same three seeds per preset as the previous experiment. Wildlife represents the current tracked sample. Grazing, fish and harvest are cumulative food units. Predation and hunting count animals. Public releases count meals withdrawn from municipal pools.

| Preset | Day | Living people | Inhabited sites | Ruins | Wildlife | Grazing | Predation | Hunting | Fish | Harvest | Public releases |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| mixed | 30 | 280 | 11 | 0 | 1,107 | 1,962 | 57 | 0 | 18 | 0 | 0 |
| mixed | 90 | 269 | 16 | 0 | 1,201 | 5,876 | 175 | 0 | 114 | 0 | 0 |
| mixed | 365 | 245 | 20 | 4 | 1,343 | 24,388 | 612 | 1 | 115 | 15,071 | 0 |
| forest | 30 | 279 | 12 | 0 | 1,161 | 2,229 | 59 | 0 | 0 | 0 | 0 |
| forest | 90 | 267 | 19 | 0 | 1,262 | 6,771 | 180 | 0 | 0 | 0 | 0 |
| forest | 365 | 235 | 20 | 5 | 1,380 | 28,633 | 674 | 3 | 0 | 20,377 | 0 |
| desert | 30 | 246 | 11 | 0 | 342 | 668 | 14 | 1 | 177 | 0 | 0 |
| desert | 90 | 171 | 13 | 0 | 295 | 2,016 | 43 | 24 | 1,803 | 0 | 0 |
| desert | 365 | 120 | 10 | 5 | 309 | 7,865 | 47 | 34 | 8,257 | 2,854 | 0 |
| tundra | 30 | 268 | 12 | 0 | 407 | 1,034 | 62 | 1 | 18 | 0 | 0 |
| tundra | 90 | 248 | 19 | 0 | 337 | 2,535 | 183 | 1 | 141 | 0 | 0 |
| tundra | 365 | 240 | 22 | 3 | 142 | 6,352 | 546 | 1 | 404 | 0 | 0 |

These tests reveal a calibration issue. At day 365 fewer people remain alive in every preset than in the earlier watershed sample, even though more food is harvested in several presets. Desert outcomes need particular attention. The comparison changes several rules simultaneously and cannot assign loss to any one rule. Cold habitats now support tracked wildlife, but none of these tundra settlements harvested crops. No municipality released food in the twelve annual campaigns. Paid authorization, an addressed hearing, receipt, and subsequent settlement consumption were exercised separately in a chartered civic fixture. Neither a public pool nor an approved allowance guarantees a meal.

### Performance and restart checks

The new release matched all three archived input and resulting state hashes in the ten-day legacy benchmarks. Simulation times in milliseconds were 45 / 40 / 42 for the 90-person opening, 154 / 819 / 155 for the 327-person opening and 64 / 66 / 63 at day 30. Shared machine load and a large outlier limit performance conclusions. The search cache reuses directed terrain costs during generation. No overall throughput gain is established.

The mixed seed-42 checkpoint on day 365 had 80 living residents. Two function-profiled ten-day trials took 114 and 91 ms in simulation, 114 and 106 ms in validation, and 396 and 436 ms across trial phases. In the first trial, day completion took 25.8 ms, subsistence 20.9 ms and frontier work 18.9 ms. Validation remains significant. A save made 12 jobs into day 31 and resumed through day 40 matched the entire decoded uninterrupted result.

Both executions of the release matrix returned the same counts and serialized sizes at all 43 checkpoints. The second run measured Linux child peak resident memory with each world parsed by a separate reporting process. Maximum advance RSS was 78,756 KiB and maximum cold validation RSS was 120,476 KiB across all cases. Annual saves occupied 10,806,758 to 13,310,400 bytes each. These are measurements of this sample, not storage guarantees. The initial generation, each advance and validation run in separate processes. Their timing and peak memory columns should be read independently.

## Agrarian campaign

The opt-in `living_v2` rules add climate-adapted cultivation, finite soil nutrients, captive breeding and domestication. Run `python3 tools/measure_watersheds.py --landscape=living_v2 --annual` with a locked release build. The table sums the same three seeds per preset (42–44, 16 founding parties, 16 × 16 chunks, 256 km). Each preset starts with 281 residents. Counts include births. Meals are cumulative settlement harvests. Landscape identity changes between versions, so these are comparisons of complete rule sets. Individual decisions can diverge.

| Preset | Living at day 365, v1 | Living at day 365, v2 | Harvest v1 | Harvest v2 | Inhabited sites v2 | Captive and domestic animals v2 |
|---|---:|---:|---:|---:|---:|---:|
| Mixed | 245 | 243 | 15,071 | 13,790 | 21 | 24 |
| Forest | 235 | 249 | 20,377 | 19,385 | 21 | 26 |
| Desert | 120 | 120 | 2,854 | 9,870 | 10 | 12 |
| Tundra | 240 | 233 | 0 | 8,482 | 21 | 34 |

Millet and barley make substantial harvests possible in difficult places. The desert population stayed flat relative to v1 and the tundra population declined. The next experiment should record the day of each shortage relative to the first harvest, the time to reach a trading partner and the quantity of food lost in storage. That distinguishes a late harvest or inaccessible food from a low yield.

The twelve worlds captured 86 animals. Thirteen lines were lost, and two had reached domestic status at year end. Fields used 73 units of manure. Workers collected 13 animal meals and 49 spoiled. Test small dedicated collection tasks and preservation before increasing production rates. Winter fodder and exchanging breeding pairs would give settlements a reason to trade before their herds fail.

Two longer checks used 8 × 8 chunks, 128 km and seed 42. Four founding parties in the desert fell to four living people by day 365 and zero by day 1095. The save still validated at day 3650 with 57 wild animals. A tundra household had seven people, one inhabited site and 1,502 harvested meals at day 1095. The populated decade attempt was stopped after profiling the council slowdown. Neither result establishes healthy long-term population dynamics.

### Long runs and performance

The CLI keeps a replayed municipal store ledger while the scheduler exclusively owns a world. A public food receipt invalidates the ledger. No cache goes into the save. Checkpoint validation, terminal validation and public single jobs still check the independent evidence. Empty pools no longer require a second decay replay. The scheduler reuses each job's closing cursor as the next opening cursor. History sampling also moves snapshot maps and avoids repeated canonical copies.

Run `benchmark` against the same input on both builds. Compare `state_sha256` before interpreting timing. Against local baseline `4e18aa9`, the day-1265 forest fixture (8 × 8, 128 km, seed 42, two founding parties, living_v1) took 6.77 s before and 0.64 s after for the same 14 simulated days. A second pair took 9.74 s and 0.57 s. Both pairs produced the same digest beginning `4130edfb05`. This is a case with a declared public ledger and no stock at the start. It rewards avoiding idle replay.

For 30 days from the mixed day-365 world, the medians across three alternating runs went from 0.72 s to 0.53 s. A separate batch measured 0.45 s and 0.96 s under differing concurrent workloads. The final digest matched across every run. These are simulation times only. Timing variance prevents a general speed claim.

An active council remains expensive. Starting at day 1095 of a seed-42 tundra world with one party, 30 days took 4.33 s. Authority observation, public store replay and grant replay were the largest measured components. Component timings may overlap. The next performance work should index the durable records for each charter, vote and grant, with fresh replay at checkpoint boundaries and parity tests against the full history. Verify a populated decade before treating century runs as practical.

### Developing settlements, first year

Run `python3 tools/measure_watersheds.py --landscape=living_v3 --annual` and compare the day-365 records with the same command for `living_v2`. Each row below combines seeds 42, 43 and 44 on 16 × 16 regions 256 km wide, with 16 opening parties per world. Figures are totals across the three seeds. Harvest counts food from fields. The tool leaves per-crop totals unset in v3 because a plot can change species over its lifetime.

| Biome | Survivors v2 | Survivors v3 | Harvest v2 | Harvest v3 | Inhabited sites v2 | Inhabited sites v3 |
|---|---:|---:|---:|---:|---:|---:|
| Desert | 120 | 109 | 9,870 | 7,070 | 10 | 9 |
| Forest | 249 | 236 | 19,385 | 16,987 | 21 | 20 |
| Mixed | 243 | 235 | 13,790 | 13,758 | 21 | 19 |
| Tundra | 233 | 233 | 8,482 | 7,922 | 21 | 21 |
| Total | 845 | 813 | 51,527 | 45,737 | 73 | 69 |

The developed worlds recorded 1,546 construction workdays, 403 completed facilities still standing and two ruined facilities. Farmers drew 5,567 water units and held 436 emergency seed units. Keepers fed 329 units of hay and recorded 169 sick days. Animal meals collected increased from 13 to 23, while spoiled animal products increased from 49 to 61. Both models ended with two domestic lines across these twelve worlds.

These outcomes show a cost to first-year food security in this sample. The comparison changes construction, field practices and herd care together. To isolate the cause, compare seasonal labor allocation and food stocks in the desert and forest cases and test the same openings over multiple rotations before changing the default landscape.

### Indexed civic replay

The [municipal evidence index](MunicipalFoodAuthority.md) now reuses matching receipts and decoded history within replay. Independent save validation remains enabled. On the documented day-1095 input, three alternating pairs of single-trial default release builds gave the following seconds for 30 simulated days with function profiling enabled.

| Source fingerprint prefix | Simulation times | Median | Median authority observation |
|---|---|---:|---:|
| 5f609c9e53 | 3.677, 3.429, 3.411 | 3.429 | 1.281 |
| eac1a58fe3 | 2.103, 2.030, 2.057 | 2.057 | 0.360 |

All six final state hashes matched the reference. The 40% median reduction applies to simulation only on this seven-person agrarian save. Tests ran concurrently on the same machine. Grant and delivery replay still require work as records accumulate. A separate one-party tundra opening with developing settlements (8 × 8, 128 km, seed 42) passed independent validation at day 1460 with seven inhabitants. Long-run cost remains sensitive to civic activity.

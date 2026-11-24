# Recovery event validation reuse

Runtime `4c036ee` restores sealed event-block proof eligibility when a world
declares the supported recovery model. It is Rust-only and separate from
experimental food sharing. All **20/20 positive acceptance cases, 43 profiled
trials, nine further native reload days and three invalid-history refusals pass**.
Three independent final reviews pass. The exact tested executable is now installed
on main after verified placement for Teros card 508. This does not accept the
separate food-aid feature.

## Change and invariants

The generic replay candidate requires six codec fields, including `days`, when
passed a world context. Ordinary event blocks have five fields. Passing recovery
through the replay argument therefore forced repeated full decoding after the
same event block had passed validation.

The event-specific candidate retains the ordinary codec shape, hashes the actual
block bytes/metadata, and separately binds the supported recovery declaration
under a domain-separated digest. No-recovery keys are unchanged. Extended or
unproved blocks keep full validation fallback. Each proof kind remains bounded
to4096 blocks; no actors, jobs or history are sampled.

Existing time/index/ordering/current-state checks remain fresh, including current
reserves and permissions. Error/reset/unwind/reload/clone and native ownership
rules are preserved. The ordinary representation remains an independent cold
reference; complete native documents retain every older owned census at export.
No resident decision, RNG counter, resource rule or serialized outcome changes.
No food-aid modules, policies or private model-proof API are imported.

## Tests and release provenance

The eligibility regression fails before the fix and passes afterward (1 case,
1.12s). Two focused natural R16 native tests pass in89.39s, checking exact cold/warm
errors and unchanged complete bytes after model/payload/index/current-reserve
corruption, plus actual partial-job continuation and whole save/reload parity.
These cases are included in the full gate, not counted twice.

Two failed fixture attempts are retained: the first mutated a frontier field
accepted by the cold validator; the second required a settlement before natural
founding. The final fixture waits within a bounded limit for residents to found
an actual settlement, without forced choices or synthetic sites, before corrupting
its existing authoritative `food_reserve`. Production validation rules did not change.

`accepted-core-recovery-event-proof-all-targets` passes **619 cases across84
targets (83 nonempty), zero failed/ignored**, in1019.77s including compilation.
Raw test-result rows independently match the gate report. The complete236-file
source/data/build/test/example manifest remains frozen and equal.

Normal locked release verification passes in582.50s; initial prebuild648.54s is
retained separately. Independent release review rechecks actual binary hashes,
capability build identity, tested manifest, gate and frozen protocol/reviewer
scripts. Candidate `c4fcbe14` has core fingerprint `2b96a52f` (115 build inputs);
immutable accepted reference is `899a29b3`. Full identities are below.

## Complete preserved control matrix

All16 preserved controls independently match their immutable accepted reference
and prior expected output hashes: complete outputs and every checkpoint,
initial/final inspection summaries, all actual stage jobs and model counters.
Both sides of each pair pass fresh full validation. Original inputs, flags,
actors, horizons and scheduled checkpoint cadence are retained.

Whole advance includes setup, validation, simulation, saving and teardown.
These concurrent single observations are descriptive, not repeated isolated
benchmarks. Keep slower/default results alongside improved recovery results;
no universal speed, causal regression or survival benefit follows from this table.
RSS is the complete process; retained header-payload bytes exclude allocator,
map and Arc overhead. Nested profile scopes must not be summed.

| Complete control | Days | Starting living | Whole advance ref/candidate s | Peak RSS ref/candidate KiB |
| --- | --- | --- | --- | --- |
| legacy1000 | 30 | 1000 | 65.90/66.96 | 410980/410824 |
| cooperative-v1 | 120 | 64 | 2.83/2.85 | 64916/64824 |
| v4-seed42-off | 365 | 90 | 35.86/38.06 | 71040/70896 |
| v4-seed42-on | 365 | 90 | 39.00/39.37 | 72604/72608 |
| original1401-off | 30 | 1401 | 518.07/521.53 | 446524/446120 |
| seed42-scale16 | 365 | 90 | 106.67/92.30 | 130392/130352 |
| seed42-scale64 | 365 | 90 | 104.80/92.06 | 130416/130264 |
| seed42-scale256 | 365 | 90 | 103.20/92.56 | 130368/130252 |
| seed43-food-work-only | 365 | 93 | 19.33/20.03 | 70148/70176 |
| seed43-scale16 | 365 | 93 | 77.17/67.79 | 122620/122708 |
| seed43-scale64 | 365 | 93 | 78.35/64.75 | 122660/122600 |
| seed43-scale256 | 365 | 93 | 75.74/62.68 | 122912/122648 |
| seed44-food-work-only | 365 | 98 | 33.43/33.04 | 76632/76400 |
| seed44-scale16 | 365 | 98 | 113.93/99.54 | 141028/141176 |
| seed44-scale64 | 365 | 98 | 113.95/106.34 | 140572/140912 |
| seed44-scale256 | 365 | 98 | 122.07/107.60 | 141468/141548 |

The original default control preserves its natural death: both engines go from
1401 living/57 sites at day100 to1400 living/67 sites at day130. The original active R16 month is independently accepted below.

| Full-year recovery case | Final event proofs ref/candidate | Four checkpoint validations ref/candidate s | Final validation ref/candidate s |
| --- | --- | --- | --- |
| 42/R16 | 0/139 | 18.10/8.92 | 5.46/2.37 |
| 42/R64 | 0/139 | 16.78/8.65 | 5.66/2.33 |
| 42/R256 | 0/139 | 17.07/8.73 | 5.62/2.29 |
| 43/R16 | 0/140 | 15.57/8.54 | 5.60/2.84 |
| 43/R64 | 0/140 | 16.77/8.02 | 5.34/2.41 |
| 43/R256 | 0/140 | 15.59/7.95 | 5.55/2.18 |
| 44/R16 | 0/182 | 18.75/10.26 | 6.51/2.99 |
| 44/R64 | 0/182 | 19.67/10.85 | 6.95/2.60 |
| 44/R256 | 0/183 | 20.61/10.42 | 8.23/2.97 |

Current resident checks retain the same examined records in each pair. The proof
counts establish actual eligibility in complete natural recovery runs; they do
not establish a universal performance benefit.

## Evidence

Paths below are relative to the candidate worktree
`build/core-recovery-event-proof-worktree` inside the parent Rust checkout.
Raw tests, failed attempts, manifests and source review are under
`build/core-event-proof-tests/`; release binaries, profiles, protocol, pinned
identity, source review and strict final reviewer are under
`build/core-event-proof-release/`. Only Rust reads simulation documents;
review scripts parse bounded derived reports and stream hashes.

`review_completed.py` refuses incomplete acceptance. The separate partial reviewer
reads frozen runner snapshots while the controller continues. Historical partial
reviews remain preserved, but the current complete-control evidence is
`controls-complete-review.json` and `controls-complete-result.json`. The independent
final reviewer and its frozen registry remain unchanged.

| Evidence | SHA256 |
| --- | --- |
| Candidate executable | `c4fcbe14f5918fb22ad54cb65c26d52e3eb64b22552a096845e1ea204dce11bc` |
| Candidate core | `2b96a52fd2f648ba6a4f7742d64237b4557071ffcc04ef2747da13aa36eea906` |
| Accepted reference executable | `899a29b37c6a33ef5bef61b3507827fcfa909db17043347161ef02956f483a9d` |
| Complete tested manifest | `03b53371a8c526bdd145a1ddf3e37200faccb4fa11c7e733844db5a29af04ed6` |
| Gate result | `05a9e86601f5dd7dc855b06668700fbe41c831c8b94024b0ee067e7d1ee30b80` |
| Full20 protocol | `b8ca86c4d515be0ea907949f862db41f9df02a0c3404e15c0d93d15a12dd3c55` |
| Frozen reviewer registry | `3eb19fdb151c13cefd1e71296e80bcf2f8fb7537a8c18f1bda7485792cfdad38` |
| Release provenance review | `d002cb8047fb9b06e32afa2c2558609964a14cd05c52663b1de8f7af4af9f1c9` |
| Complete16-control review | `04d095452f1726a8a3b41b11cf091d8ea1b42ce3593f225dfa3e994f94d83c9d` |
| Frozen16-control runner snapshot | `0c3001dee7f8ecd0cafbc433bbb5af8fa575b6e1934ead4906e2673c91c210d9` |

## Completed original active R16 month

The accepted original active-month case preserves its full scope. The original1401-resident
input advances all30 days from100→130 with active H1+R16 and10-day checkpoints.
Both engines end1399 living/65 sites, preserving complete output/history,
every checkpoint, all actual jobs/model counters and successful fresh validation.

| Original active-month measure | Reference | Candidate |
| --- | --- | --- |
| Whole advance s | 463.82 | 447.68 |
| Simulation s | 401.68 | 405.96 |
| Three checkpoint validations s | 35.73 | 22.87 |
| Final validation s | 16.02 | 8.54 |
| Checkpoint decoded blocks | 1942 | 967 |
| Final decoded blocks | 939 | 313 |
| Current records examined at checkpoints | 4203 | 4203 |
| Current records examined at final | 1401 | 1401 |
| Final event proofs | 22 | 335 |
| Header payload bytes | 25312 | 246128 |
| Peak process RSS KiB | 602512 | 602212 |

Keep the slightly slower simulation observation despite the lower overall and
boundary-validation costs. This concurrent single comparison does not establish
isolated statistical benefit; header payload excludes allocator/map/Arc overhead.
No model/survival rule changed and no resident/job sampling occurred.

Frozen review: `build/core-event-proof-release/active-month-complete-review.json`
(SHA256`c21ce818d8bcd0a6df28cabb098b673a612cb109d79e0892cd3d155816507c50`),
raw snapshot `active-month-complete-result.json`
(SHA256`72fb7e286af39e85a791084bf703707297edfe5b5e7658d6fd45538e88e25102`).
The three complete saved-world cases and invalid-history matrix also pass.
Independent food-aid annuals remain separate and pending.

## Completed legacy saved-world publication and reload

The accepted legacy saved-world case preserves its full scope. The complete saved legacy
world starts at day200 with1000 residents. Reference, candidate ordinary
publication (`off`) and candidate reused terminal publication (`on`) each execute
the full next day/all actual jobs. All complete output/checkpoint bytes, summaries
and model activity match, and every output independently passes fresh validation.
The reused receipt hash and byte count match the actual file, checkpoint/final
files have separate inodes, terminal full validation remains present, and only
the duplicated final validation is absent on `on`.

Each of the three complete published documents then undergoes a further actual
native reload day with its matched engine, and every resumed output passes fresh
validation. The three resumed complete outputs match exactly. No old census is
lost at either boundary.

| Complete legacy trial | Whole advance s | Final validation s | Final serialize/write s | Peak RSS KiB |
| --- | --- | --- | --- | --- |
| reference | 26.11 | 5.11 | 4.08 | 395140 |
| off | 23.90 | 3.67 | 3.12 | 395060 |
| on | 18.11 | 0.00 | 0.81 | 395204 |

`on` exercises the already accepted publication453 optimization; its result is
compatibility evidence, not an isolated speed claim for event eligibility.
Concurrent timing variation between reference/off is retained.

Shared full published output SHA256:
`fe5e6a48795fa13b92aec4f42b5ad459e3d0525bb46bfd32e6a9dcb9e76a0deb`.
Shared further reload-day output SHA256:
`2ade0afce0347eff421f38193ee675245bbe8872d10db497357437c733eeb737`.
Frozen review: `build/core-event-proof-release/legacy-publication-complete-review.json`
(SHA256`79ac9c97114f0ac1180fb8ab4dcda835cf4f053003f39c5a36d734de3f93e98e`),
raw snapshot `legacy-publication-complete-result.json`
(SHA256`d53eacf7530431d6cc4340af77e0792bbbbe906dd4ebd5a558aabcbdfe82314c`).
Both original saved-year triples and the invalid-history matrix also pass.
The original 20-case protocol and frozen strict final reviewer are unchanged.
Independent food-aid annual acceptance remains separate.

## Supplemental execution-scope review

`build/core-event-proof-release/review_scope_activity.py` independently checks
bounded Rust reports for enabled pipeline/function/caller/stage/validation capture,
nonempty measured stage activity, exact requested H1/recovery scale, actual full
horizon and exact checkpoint filenames/call count from the scheduled cadence.
It also confirms no food-aid mode appears in this accepted-core-only protocol.
This guards against empty-profile or consistently misconfigured paired runs;
it does not alter the protocol, simulations or frozen strict final reviewer.

The default full mode passes all 20 completed cases and 43 profiled trials.
The caller-count reviewer separately verifies matched caller/callee/kind counts,
with no dropped edges, untracked frames, unfinished scopes, saturated counters or
frame-ID exhaustion. The graph records nearest instrumented callers; inclusive
scope times overlap. Historical partial snapshots remain preserved separately.

## Completed original mature saved-year publication and reload

The accepted mature saved-year case preserves its full scope. The complete original mature
world starts at day365 with1403 living/1410 recorded people and148 sites.
Reference, ordinary candidate and terminal-reuse candidate each execute the full
following day/all actual jobs, retain identical complete outputs/checkpoints and
all model activity, and independently pass fresh full validation. Terminal reuse
retains full checkpoint validation and verifies actual receipt bytes/digest with
separate checkpoint/final files; only its duplicated final validation is absent.

All three complete published documents then undergo another actual native day
with their matched engine. Fresh validation passes on each resumed output and
all three complete resumed outputs match. All prior owned census rows survive.

| Mature trial | Whole advance s | Initial validation s | Checkpoint validation s | Final validation s | Simulation s | Peak RSS KiB |
| --- | --- | --- | --- | --- | --- | --- |
| reference | 224.85 | 65.18 | 66.11 | 66.62 | 13.45 | 500620 |
| off | 133.82 | 48.24 | 28.78 | 29.03 | 14.54 | 502268 |
| on | 102.86 | 49.49 | 27.51 | 0.00 | 13.57 | 502452 |

Keep the slightly higher candidate simulation times and RSS alongside lower
boundary-validation costs. Candidate event proofs are1758 versus0 in reference,
replay proofs230 in each; header payload1350800 versus14640 bytes excludes
allocator/map/Arc overhead. The `on` result combines event eligibility with the
already accepted453 publication optimization. These concurrent observations do
not establish isolated effects or a universal speed/memory improvement.

Shared complete published SHA256:
`99c4bade7713b1ee12e471a1d61297aa94d29def11897689dfe5016f3ea12103`.
Shared further reload-day SHA256:
`610ba2ae7ac4081d1ac5850109b93acc6b1902110d7039d7a43c660f0e6b15f0`.
Frozen review: `build/core-event-proof-release/mature-publication-complete-review.json`
(SHA256`fb7eae84644160dab16ade2e098e23d96a6e4990d45c02dfe05d35c000e68bd6`),
raw snapshot `mature-publication-complete-result.json`
(SHA256`c28d4d9207ddc7aaeca3c540d0d400dd6ff5205569859655861d54b0737a54ee`).
The original opening365 triple/reloads and invalid331 refusal matrix also pass.
Food-aid annual acceptance remains separate.

## Completed opening saved-year publication and reload

The original opening world starts at day365 with 1394 living/1409 recorded people
and149 sites. All three engines execute the full following day, ending with1393
living/149 sites. Complete outputs/checkpoints, all jobs and model counters match;
fresh full validation passes. Each output then completes another actual native
reload day, with equal complete outputs and fresh validation on all three sides.
Older owned census rows survive both boundaries.

| Opening trial | Whole advance s | Initial validation s | Checkpoint validation s | Final validation s | Simulation s | Peak RSS KiB |
| --- | --- | --- | --- | --- | --- | --- |
| reference | 344.01 | 96.17 | 106.21 | 105.08 | 21.26 | 586972 |
| off | 194.37 | 72.75 | 42.98 | 40.19 | 22.65 | 589380 |
| on | 149.10 | 71.58 | 40.80 | 0.00 | 22.34 | 589480 |

The candidate retains slightly slower simulation and higher RSS observations.
Final event proofs are2640 versus0, replay238 on each; retained header payload is
2065328 versus14640 bytes, excluding allocator/map/Arc overhead. Terminal `on`
combines this fix with previously accepted publication453. No memory reduction,
isolated causal speedup or improved resident survival is claimed.

Shared published SHA256:
`695611a70761e036d42534b2daa2c965beebf979fc1bf32b4425a28d13ac3d60`.
Shared further reload-day SHA256:
`3f8f19b5eb445504061c78edc05874c9e31a0923daaad6cfed52ce068314fc1e`.

## Final acceptance review

The frozen strict reviewer passes all20 positive cases, independently rechecking
whole outputs/checkpoints, jobs/model counters, full validators, source/build/gate
identity, receipt hash/length and separate checkpoint/final inodes, actual reloads
and all three invalid331 refusals. Each refusal preserves an existing output and
creates no checkpoint directory. Scope/activity and caller-count reviews also pass
all20 cases/43 trials. No source, rules, inputs, actors or horizons were changed to
obtain acceptance. No food-aid modules or private model-proof API are imported.

Final artifacts remain under `build/core-event-proof-release/` in the candidate
worktree. The full 236-file manifest excludes documentation, so documenting final
acceptance does not invalidate the tested source. Placement preserves this manifest and exact pinned executable; entrypoint, reader
and refusal checks also pass at the installed path.

| Final evidence | SHA256 |
| --- | --- |
| `result.json` | `c55cb6711673c88edf8cf70b4109767e6aa1ec90cb69cffb02bf4a8c9490f6d3` |
| `acceptance-review.json` | `2d6ee2deda5660fe2f26661b8eba2c520f4a01da25496183c3133a66cfaaaea8` |
| `scope-activity-review.json` | `0c83a4765874715994a76caeb87ddbfe974ebb4748ebbcc5b6bf84f047f0f5c3` |
| `caller-count-review.json` | `251fa5ec0c6c1cab10381929113e6a8c08bcca52d5f3e8f433086d5630e691e8` |
| `final-acceptance-review.json` | `cd3e2d5d7e9ba52ad04b2c5e009235a53c5617bbb02f54ddc8d314555260e9e8` |

## Adopted on main

Main fast-forwarded to acceptance record `027705e`, including runtime `4c036ee`.
The complete 236-file tested manifest still matches. The pinned executable was
atomically placed at `target/release/teros-simulation`; its SHA256 and reported
core build exactly match the accepted candidate above. The previous executable
is retained at `build/accepted-core-event-proofs/previous-engine`.

Placement checks at the installed path pass: capabilities/help; exact inspection
summaries for legacy1000, original mature365 and opening365 outputs; and actual
invalid331 advance with terminal publication enabled. The latter returns the
expected diagnostic, preserves existing output bytes and creates no checkpoint
directory. No Rust source changes followed the full gate. Documentation and diff
checks pass; the gate was not rerun for documentation-only edits. No pushes,
Python/Godot changes, camp optimization or food-aid promotion are included.

Placement evidence: `build/accepted-core-event-proofs/placement-review.json`
(SHA256 `afd4815861a11a4b1900802ff831bc4bac789ae69cff3f4a4ca7ca97325e5c07`).

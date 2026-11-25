# Native census validation facts

This worktree contains the production-schema correction described below. Earlier
765-case gate/release04133c96 measurements and `build/census-fact-*` paths in this
document belong to the preserved sibling `census-validation-facts-worktree`.
That candidate remains under its original complete protocol, but its real current
rows fall back without reuse because its known-field list omitted `politics`.
Its successful validity/parity checks do not prove the optimization applies.

The corrected Rust-only card509 candidate is accepted on main after full scoped
acceptance and the completed506/507 dependency review. Its installed executable
is `8bc9d25b382fed062791a2625af17beb03b4561a7c05c2fc6ea414d11f0a79b2`.
The earlier04133 prototype remains held. Intermediate observations below retain
their original boundaries; the final adoption evidence appears at the end.

The measured mature365→366 reference performs1095/1098/1098 native census decodes
in initial/checkpoint/final validation: three passes over365/366 prior rows.
The original source-bound evidence is
`build/native-food-aid-release/native-census-validation-followup.json` in the
sibling native-food-aid-integration worktree. Ordinary Value validation remains
an independent reference; the public `history::valid_snapshot` rules are unchanged.

## Implementation boundary

Each immutable cold row can retain fixed-size facts after an actual complete
`PackedSnapshot::unpack`: typed payload, compressed/raw checksums, size and gzip
trailer checks all succeed before private evidence is issued. Reuse hashes actual
compressed bytes and matches every raw integrity field. It never trusts pointer
identity, a supplied checksum, caller Boolean or persisted proof.

The static check calls the existing pure snapshot validator at maximum time.
Its only varying predicates are the two upper time bounds. The cache stores their
original f64 values and the exact integer day index; every call rechecks current
time and outer ordering. Finiteness, integrality, lower bounds, day/at relation
and structural predicates come from that complete static check. Future changes to
snapshot time semantics must update this decomposition and its boundary tests.

Known census fields are an eligibility condition, not a new validity rule.
Unknown outer extensions, invalid/unproved rows and plain fallbacks use full
existing validation. The mutable current census is never cached. No decoded
census is retained; facts contain only an opaque receipt and three scalars.

A mutex preserves the owner's Send+Sync contract. Poisoned optional facts fall
back to a full read. Clone/reload start without facts; ownership errors, reset
and unwind clear facts with existing model proofs. Full owner exports always
perform ordinary verified reads and retain every original field/number/row.
No model decision, permission, resource rule, random counter or action order changes.

Opt-in validation diagnostics count `native_history.census_fact_reuses` and time
actual integrity checks. Storage diagnostics report cached rows, fixed fact-slot
size and complete row-vector inline bytes. These exclude allocator/encoded heap
payload and are not measured RSS savings or caller authority.

## Checks and remaining acceptance

Four new tests cover exact time/number behavior (negative zero, floats, signed
limits and unsigned saturation), changed bytes/raw metadata, pointer-independent
content evidence, unknown/plain fallback, poisoned optional cache, dynamic order,
current-row mutation, clone/reload/foreign owner and unwind. Module profiles pass:

- `native_document::tests`:17 cases,0 failed/ignored,28.91s execution.
- `snapshot_storage::tests`:6 cases,0 failed/ignored,0.56s execution.

Those23 unique cases include the four new cases; do not add the subset twice.
The first harness compile attempt used the wrong history constructor and an Arc
API unsupported by installed Rust1.75. Only fixtures were corrected; logs remain
under `build/census-fact-tests/`. An early local-cell prototype was changed to a
mutex to preserve Sync; its source and passing four-case log are retained too.
One pre-existing unused-mut warning in leadership is unrelated and unchanged.

The own all-target no-fail-fast gate now passes765 cases across92 targets
(90 nonempty),zero failed/ignored,in2160.89s. The normal release is now pinned; full matched acceptance remains required.
Full matched controls, original active actor month, complete saved mature/opening
publication and native reloads, relevant larger worlds, fresh validators, all
actual jobs/model/counter/byte comparisons and phase/RSS measurements remain
mandatory. Only designated historical read/decode diagnostics may decrease.
No actor/frame/day sampling, rule tuning, weakened cold validation or replacement
of existing full506/507 annuals is allowed. All slower/default observations and
errors must remain visible. No install, push or broader goal completion follows
from focused tests.

## Frozen matched release contract

`build/census-fact-release/protocol.json` freezes28 positive cases/61 profiled
trials and15 further actual native reload days before execution. Its SHA256 is
`c05969aa953ab86e33fe7538a657863adddaf1bb1bd71d0bc72ef6a8127650a6`.
The six-file runner/reviewer/build/helper registry is
`8080129c2b9853d7621fc62fdff3a4286f22d31f23a9e81d95b3a63d081c46f0`.

The first22 cases retain all16 original controls and six normal feature years,
with identical original case objects. Each now runs a matched copied-reference
and candidate comparison with common live reporting and all four profiler flags.
An additional original1,401-person active month starts at the unchanged day100
world with explicit original aid parameters and10-day checkpoints. This does not
replace the independent full265/365-day506/507 acceptance runs.

Five triples use complete saved worlds: legacy1,000-person day200, original
mature/opening no-aid day365, and complete corrected mature/opening aid day365.
Each runs reference/candidate-publication-off/candidate-publication-on for one
whole following day, full independent fresh validation, every real terminal
checkpoint, then another complete native reload day and fresh validation on all
three sides. The aid inputs additionally bind their actual completed parent case.
All actual output/checkpoint bytes, jobs, model counters and function/caller
activity must agree. Only explicitly designated cold-read/decode diagnostics may
decrease; current model work is never excluded. Publication-on separately retains
its existing omission of duplicate final validation and must prove the actual
receipt, independent file identity, source, digest, length and day.

The original invalid331 and changed saved-aid-declaration files each run all
three refusal modes with exact errors, unchanged input/existing output and no
checkpoint directory. The actual unchanged10,000-resident day210 world also gets
matched source-bound Rust read-only helpers: full cold and repeated validators,
complete owner serialization digests before/after, all rows, fixed metadata and
measured RSS. These readers wait for the concurrent original annual runs and
publication job to finish, then run sequentially under an8GiB memory guard. They
are not a sampled world, new simulation horizon or evidence of a full10,000-person
year. An unmet guard or incomplete reader remains a failed/incomplete check.

The session interruption stopped the first gate/prebuild attempts. Their original
logs/start receipts remain under `build/interruption-recovery-20261124/` with
hashes. The complete gate restarts, rather than counting its partial output as a
pass. The restarted normal locked release prebuild passes481.52s against the
unchanged255-file manifest. The separate locked verification build passes0.175s after the complete gate;
both actual static readers then compile before pinning. Source hashes,
reference executable and the frozen registry are rechecked at execution/review
boundaries. Persistent systemd user services own these jobs; result files alone
are not liveness evidence. No new release measurements or full acceptance are
claimed by defining or queuing this contract.


## Complete gate evidence and disk headroom

Profile `native-census-validation-facts-all-targets` runs the exact locked
all-target,no-fail-fast command with one test thread. Independent reconciliation
matches all92 raw Cargo result rows,765 cases,zero failed/ignored/measured/filtered
cases and all255 source hashes. The2160.89s elapsed time belongs to the complete
recovery gate alone; the original interrupted attempt is retained separately.
Focused23 cases are included in765, not added again. This is a functional gate,
not a release speed or memory comparison.

- Gate result SHA256:`31cdb0de17830bb63cc47d907acf7d65e56f776eca01169434cfa057ef24fe57`.
- Raw log SHA256:`745fbd747d78e80dc9c192f85a21601ba9d71df4b5a430ccd9bb4457dc877d10`.
- Source manifest SHA256:`ff5f908a863456e9579ba7c2dbcf6c002b99053c3c39caaf5695133b925fa50e`.

Reports live under `build/census-fact-tests/`, including
`gate-independent-review.json`. The normal release prebuild passes481.52s and
its separate locked verification passes0.175s; compilation of the two actual
source-bound cold/repeated readers passes188.74s(reference)/185.98s(candidate). All matched scopes remain mandatory,
with no adoption from the gate/build result alone.

After the gate exited successfully, only this worktree's rebuildable
`target/debug` cache was removed:858 files,net free+3448348672B. Process inspection
confirms the active reader compiler uses explicit `target/release/deps` and writes
outside debug. All255 source hashes, candidate/reference release binaries,
frozen protocol/registry and gate/review hashes match before/after. Raw worlds,
checkpoints, gate log/results and release dependencies remain intact. Receipt:
`build/census-fact-release/debug-cache-maintenance-after-gate.json`,SHA256
`230f5eea95298fee5df061e3d53c0917722ca1d9289daebbe72da25838966e64`.


## Original prototype pinned release and reader identity

The normal candidate release SHA256 is
`04133c966bca092d9f993594b4ba4a5689fc5908dae7bc46cce9e86ca435c0e3`;
126-input core fingerprint is
`0cd4578414a15d58493b6f05edfe593d855074e4d8ef5dc5d6bfff4f7db5d428`.
`build/census-fact-release/pinned.json` SHA256 is
`6c15fbb60e8916c25444498db4dbc62c23a3cfae086eb52dcb87989fc5ef80b6`.
Independent readback matches actual executable/capabilities, complete source
manifest, gate, unchanged frozen protocol and runner/reviewer registry.

Both real static readers additionally run against the unchanged original
1,401-person day0 input. Each performs full cold/repeated checkpoint validation
and complete native serialization digests before/after, reports the expected
reference/candidate core and its actual compiled reader source, and leaves input
bytes unchanged. Both whole-owner digests equal
`adda5a93574befd3640f3538986ca0975be7246adce611a6be5572906b14dc5f`.
The preflight passes6.86s(reference)/9.34s(candidate); retain the slower candidate
observation. This small initial-world identity/no-mutation check has no prior cold
rows and establishes neither large-world coverage nor a speedup. It is additional
evidence, not another counted case in the frozen28-case/61-trial matrix.
`reader-preflight/result.json` SHA256 is
`aab24a993dd43059bfc127710afb61605cdf5766522f1e39411335edf177de9f`.

Matched control/feature pairs, five saved-world triples/reloads and the refusal
matrix now execute from that pin under persistent services. A read-only milestone
monitor snapshots independent partial/full reviews without changing the frozen
reviewer, model inputs, execution scope or source. The two actual10,000-person
readers still wait for the original annual engines/publication job to end.
Complete matched evidence and the507 dependency remain mandatory; nothing is
installed or marked accepted from the pin or preflight alone.


## Production-schema correction

The first complete matched legacy/V1/V4 profiles all report zero cached rows and
zero fact reuse. Source inspection finds `history::sample` delegates additional
fields to `residents::snapshot_fields`, including `politics`, which the original
17-field eligibility list omitted. The full fallback preserves all values and
validity, so the ordinary parity gate passed while the intended reuse was
inactive. The correction adds only this existing emitted field and documents both
emitters. It changes no validator, snapshot payload, political rule or decision.
Unknown future outer fields still take the full fallback.

A new regression generates the actual16-household H1/R16/explicit-aid world,
runs three whole natural days, and uses its real rich census rows. Against the
unfixed allowlist, full checkpoint validation succeeds but the regression fails
at zero cached rows versus three retained prior rows. Its original test-harness
attempt had two mutable-reference compile errors, corrected only in the fixture;
both attempts and source copies remain under `build/census-politics-tests/`.
The corrected source passes the same regression: all three prior rows are cached,
warm full validation reports actual reuse and zero native census decodes, full
serialization remains identical, and the next real ordinary/native day has equal
jobs and complete saved bytes. No stock, actor, choice or history is injected.

Focused corrected profiles pass24 unique cases,zero failed/ignored:
`census-politics-native-document`18/57.07s execution and
`census-politics-snapshot-storage`6/0.59s execution. The new regression is included
in18, not added again. The frozen255-file corrected manifest SHA256 is
`0d6d311c3eb99cc4de4a50202d3c97649e0924637d86744b42043e844d922e86`;
only `src/native_document.rs` differs from the prior candidate. The own complete
no-fail-fast gate and normal release prebuild now run in this worktree, with all
original source/engines/protocols/runs unchanged. Complete matched acceptance
remains required; no release saving, adoption or full-gate pass is claimed here.

The corrected release contract must retain all original28 positive cases/61
profiled trials/15 actual reload days,six refusals and two full10,000-resident
readers. It must additionally require positive actual fact reuse and reduced
native decodes on representative complete saved current-world and active-month
cases, rather than merely permitting those diagnostics to decrease. Ordinary
legacy/unknown fallback remains valid and must never be forced into eligibility.
The original506/507 full annuals and promotion dependency still apply.

Disk headroom comes only from another completed worktree's rebuildable debug
cache: old first-optimizer C lost961 debug files,net free+3303833600B. Its live
annual engine,compiled readers,all source hashes,pin/protocol,release dependencies
and raw worlds/checkpoints/reports remain unchanged. The new compiler uses this
separate worktree. Receipt in that old worktree's release directory is
`debug-cache-maintenance-politics-20261124.json`,SHA256
`b627fefe8002d6b7f6cce127f86aec2d685671ac66c92583fc7c0aae600d6173`.

The corrected full-scope contract is now frozen: protocol SHA256
`72ba4bddf6544b7c8742fc633e4d37205af2f1914212864d374e10e90f2cc909`,
runner/reviewer/build/helper registry SHA256
`9064843d12a2510dd487cdcf1bf69331dea83e1889de9218d51effd3f3b6f9c7`.
Independent comparison confirms every positive case object,refusal input and
larger-reader scope exactly equals the original protocol. The additional
actual-use requirements cover the original active month and all four complete
original mature/opening saved-world triples; they require a nonempty certified
row set,positive actual reuse and strictly fewer decodes on matching validation
phases. Full unknown/legacy fallback and every non-read activity check remain.
New execution waits for its own gate/build/pin. Both full10,000-person readers
run after the old prototype's larger readers,so two8GiB jobs cannot overlap.

Original A and corrected D also release only completed rebuildable debug caches
for the two complete matrices:957/840 files,net3216809984/3333201920B respectively.
Source hashes,engines,pins/protocols,compiled readers and all raw evidence remain;
no compiler uses either cache. Their release-directory receipts are
`debug-cache-maintenance-politics-20261124.json`,SHA256 respectively
`8187e6c146a397608336ec14981b8d1c2bf9ee79136e0634f50dda2fdb029977`
and `ebf402b2639c0072bb5efdfc7cced8fca6b81f450242740b50a92928857baa88`.

The corrected candidate's first read-only monitor hit a startup race: it tried to
read `build-result.json` before the concurrent pin controller's first write.
The failed state/source/log prefix remain intact. Recovery checks whether that
optional file exists while confirming the same pin service is live; a missing
file is not a failed build. The new monitor uses
`review-watcher-recovery-20261124.json` and its own matching log directory,leaving
all original artifacts and frozen reviewers untouched. Only this read-only
monitor restarts; no model,gate,build or benchmark restarts. Actual recovered
startup remains live waiting for the pin. Source SHA256 is
`93bdbd2b3c68cc62b874ff0edf2d667797097ea486d66c8c77a65451aaa85728`;
`review-watcher-startup-reconciliation.json` SHA256 is
`d786c26a29315736fe514d00284f19fdee90ad0140e572c265c48c54ef3ca6fc`.
Syntax,all255 source hashes and all six frozen acceptance-input hashes pass.

## Corrected full gate

`native-census-politics-all-targets` passes766 actual cases across92 targets
(90 nonempty),zero failed/ignored,in2764.35s. Independent reconciliation matches
every raw result row and verifies no measured/filtered cases,source unchanged and
all255 frozen hashes. The24 focused cases are included in766,not added again.
Gate result SHA256 is
`abbb9122854c302805b67162613697288f3130e9edc9901ab309dae406170584`;
raw log is
`c6097c20dd26d8fe5e0487c6d0bfee57cbfc859b0093740aa2eee2bdfb01ffd4`.
Evidence is under `build/census-politics-tests/`,including
`gate-independent-review.json`.

The corrected normal locked release prebuild passes1360.45s and separate locked
verification passes0.192s. Source-bound readers compile before pinning/execution.
These are build/functional results under concurrent load,not a speed claim.
The full frozen28-case scope,mandatory actual-use/strict decode requirements and
original annual dependencies remain required. No installation follows here.


## Corrected release pin

The normal release and both source-bound readers are now complete. Reader builds
passed in172.02s(reference) and157.70s(candidate). Pinned corrected engine SHA256
is `8bc9d25b382fed062791a2625af17beb03b4561a7c05c2fc6ea414d11f0a79b2`,
core126-file SHA256
`89ef695107cbd251d3f705be91df8cd12cca875eb2443bbc39093a13612e875b`.
The source-bound reference remains `c84a91e0`/core`c6afae08`. The unchanged full
matrix is executing with its mandatory actual production-row reuse checks;
these build results do not establish acceptance or performance.

After verifying the completed gate/pin and that no compiler uses this worktree's
debug cache, removed only rebuildable `target/debug`:858 files,
3591258412 logical bytes/3594186752 allocated bytes. All engine,reference,reader,
protocol,gate and source hashes match before/after; no raw world/checkpoint/profile
or release dependency was removed. Receipt
`build/census-politics-release/debug-cache-maintenance-after-gate.json` SHA256 is
`4a19806ad83b94b6b13413cd23016e5aaaa106d8cc4ef85894f234fe5e51455e`.


## First full mature-world actual-use observation

The original no-aid1401-person day365 saved world completes reference and ordinary
candidate publication through day366, with fresh validation and inspection on
both sides. Full final files and scheduled checkpoints match SHA256
`99c4bade7713b1ee12e471a1d61297aa94d29def11897689dfe5016f3ea12103`.
Models,stage job counts and every non-designated gameplay function/caller/counter
match using the unchanged frozen verifier functions. This is a partial observation
of two completed trials: publication-on and all three actual reloads/full matrix
remain required; it is not full case acceptance.

| Validation phase | Reference census decodes | Candidate decodes | Verified fact reuses |
| --- | ---: | ---: | ---: |
| Initial | 730 | 365 | 365 |
| Checkpoint | 732 | 1 | 731 |
| Final | 732 | 0 | 732 |
| Total | 2,194 | 366 | 1,828 |

Each phase's candidate decodes plus fact reuses exactly equals reference decodes.
Actual cached prior rows are366. Gameplay cold reads fall1098->367; all other
function/counter/caller activity remains exact. This demonstrates actual reuse
on complete production history, unlike the held04133 candidate.

End-to-end244.658s(reference) versus244.060s(candidate) is effectively unchanged
under concurrent load. Preserve all mixed/slower observations: initial validation
90.735->97.519s, simulation24.706->32.149s, checkpoint validation53.595->41.604s,
final validation51.464->42.214s, checkpoint write8.024->8.450s, final write
6.349->8.797s, read/parse9.194->12.731s, teardown0.401->0.376s; peak RSS
502268->502932KiB. Inclusive phases overlap. Fewer decodes establish less repeated
work, not an overall causal or universal speed/memory improvement.

`build/census-politics-release/production-mature-reuse-observation.json` SHA256 is
`ea8b4bb2d744ea3d3fcd91040324dae84cfd5e17cc157a8cebb1581197e6854e`.
Its full controller continues running and has advanced since observation; a
separate preserved controller snapshot rechecks the immutable completed two-trial
bindings, profile hashes, output hash, costs and successful validation/inspection
steps. Snapshot reconciliation SHA256 is
`fdd0dfdbc558f9e7a5a4f26d51e469fac86ce7b255dc3e41132b6f6a6facb380`.
No protocol/source/engine/input or live run changed. No installation follows.


## Complete mature publication/reload case

The unchanged frozen reviewer now verifies all three complete publication trials
and all three actual day366->367 native reload/continuations for
`original-mature-saved`. Reference/ordinary/reuse full files and checkpoints match
`99c4bade7713b1ee12e471a1d61297aa94d29def11897689dfe5016f3ea12103`;
actual resumed files match
`610ba2ae7ac4081d1ac5850109b93acc6b1902110d7039d7a43c660f0e6b15f0`.
All models/jobs/non-designated function/counter/caller work remains exact. Both
candidate modes prove actual nonempty production fact reuse and strictly fewer
census decodes on like-for-like validation phases. Reuse mode verifies an actual
independent terminal-checkpoint copy and omits only final validation as designed.

Ordinary mode's1828 fact reuses correspond to2194->366 validation decodes.
Reuse mode's1096 fact reuses correspond to1462->366 decodes after excluding the
reference's final phase. Gameplay cold reads remain1098->367 in both. Observed
end-to-end reference/ordinary/reuse times are244.658/244.060/196.023s and RSS
502268/502932/502640KiB. Reuse mode initial validation103.361s is slower than
reference90.735s; other inclusive costs stay in the raw report. These concurrent
single observations do not establish a causal/universal speed or memory result.

Immutable milestone
`build/census-politics-release/review-watcher-recovery-20261124/partial-04.report.json`
SHA256 is
`99a8ab66b4e39f502bdcae40e22f2e2e71408f858e87008affafafd2248ad63d`.
Its overall status is deliberately incomplete: remaining original28-case scope,
large readers and independent original annual dependencies still apply. This
closes only this one case's checks,not the card or whole acceptance. No source,
protocol,input,engine or running comparison changes; no installation follows.

## Corrected candidate completes every paired comparison

Corrected8bc9d25b/runtime61a35ce now completes all23 preserved pairs:16 controls,
six full365-day feature scenarios and the actual original1401-person active
month. Four saved-world publication triples/all12 actual next-day reloads and
all six refusal modes also pass independent review. These27 positive scenarios
cover58 profiled trials. Complete outputs/checkpoints, models/jobs and all
non-designated functions/callers/counters match. This evidence belongs only to
the corrected candidate; the sibling04133 prototype remains held for zero use.

Immutable milestone
`build/census-politics-release/review-watcher-recovery-20261124/partial-08.report.json`
SHA256 `116e004e4eab34ac18d9544a5bcddebfd1ec1bea0845c02d811159c66ede4ee3`
takes133.772s and remains incomplete for `aid-original-opening-saved` and full
large readers. Independent506/507 original annual dependencies remain required.
No old source/protocol/input/actor/horizon or running job is changed.

The original active month preserves the complete day100 input,1401 people,
30 days,H1/R16/food-aid rules and10-day checkpoint cadence. Both sides end
day130 with1399 living residents,64 sites,zero active aid offers and identical
whole output/checkpoints. Whole output SHA256 is
`fbe57fc326f5fb5e59ae11f59d7f0ad23aabcabbf3c623b3db570d280e06205d`.
Population changes are identical,not evidence of improved survival.

Actual production cache contains130 eligible prior rows. Matched validation
counts retain all original rule checks:

| Phase | Reference decodes | Candidate decodes | Fact reuses | Actual compressed-data integrity checks |
| --- | ---: | ---: | ---: | ---: |
| Initial | 100 | 100 | 0 | 0 |
| Checkpoint | 1080 | 3 | 1077 | 1077 |
| Final | 390 | 0 | 390 | 390 |
| Total | 1570 | 103 | 1467 | 1467 |

Every avoided validation decode is accounted by an actual fact reuse and a
fresh integrity check. Gameplay cold reads reduce4875->390; every other game
function/caller/counter remains exact. A raw-profile/controller/source/engine
bound check records all phase arithmetic and source255-file hashes in
`build/census-politics-release/active-month-actual-reuse-review.json`, SHA256
`21a8bb3698bf87f59dd700f293eae206cf5d4ad99988ed0c701e41bff6a7f0dd`.

Reference/candidate advance1083.472/1052.342s and RSS607592/607004KiB are single
concurrent observations,not isolated causal performance claims. Preserve all
slower costs: setup10.942/19.267s,read3.256/7.520,initial upgrade1.917/2.055,
initial validation5.768/9.692,simulation949.157/954.991,teardown0.697/1.115.
Checkpoint validation74.928/47.824,checkpoint write10.839/8.532,final validation
29.933/17.442 and serialization6.666/2.909 remain in the same raw evidence.
Nested costs overlap and must not be summed. Actual reuse is now demonstrated
on the preserved active month; complete remaining saved/large/annual acceptance
still gates adoption. Main and installed executable remain unchanged.

## Complete corrected positive matrix proves production use

Corrected8bc9d25b/runtime61a35ce now independently verifies all28 original
positive scenarios:23 pairs,five saved-world triples (61 profiled trials),all
15 actual next-day reloads,and all six refusals. Complete files/checkpoints,
models/jobs and non-designated functions/callers/counters match. The immutable
review takes122.662s and is incomplete only for full10000-person readers.
Independent506/507 original annual acceptance remains mandatory separately.

Report `build/census-politics-release/review-watcher-recovery-20261124/partial-09.report.json`:
SHA256 `586afb40e4d08b588656303a0a33c82b738e9bb1e41107888b54863c4230f585`.
Completed triple controller:
`5e7a7b4b4e64a321532cfbaf5c0298e08925ab098cf14d02ccee2fdec5ac676b`.

All five frozen required production cases prove nonempty eligible census rows,
positive actual fact reuse and strictly fewer decodes on matched phases:

| Required case,ordinary publication | Reference validation decodes | Candidate decodes | Actual fact reuses |
| --- | ---: | ---: | ---: |
| Original active month | 1570 | 103 | 1467 |
| Original mature saved | 2194 | 366 | 1828 |
| Original opening saved | 2194 | 366 | 1828 |
| Aid mature saved | 3291 | 366 | 2925 |
| Aid opening saved | 3291 | 366 | 2925 |

For the two original no-aid saved cases,terminal-checkpoint publication verifies
1462->366 decodes/1096 reuses; for the two aid saved cases,2193->366/1827 reuses.
These compare only matching phases,excluding the reference's final validation
that the accepted terminal-copy mode deliberately replaces. Actual complete
checkpoint-copy receipts and independent inodes still pass all publication
checks. Original native/gameplay data reads retain their required full values.

Final aid-opening triple output
`e3c7b3287a6acbdfc9a90c77dd3034f0aa1c556b0213f147bb1aae36437d6e15`
and all actual next-day resumed files
`6ed5f04cab6776570f4af2275cdd9f9fde760d50b7f8957d8f8d8667e40d6aa5`
match across reference/ordinary/terminal-copy modes. End-to-end times515.755/
481.462/378.377s and RSS607300/607384/607552KiB are concurrent observations,
not isolated causal time/RSS claims (candidate peaks are higher). Preserve
slower ordinary simulation134.905s versus117.013 reference,and terminal-copy
initial validation166.827 versus160.415,setup176.726 versus176.366 and
checkpoint writing11.456 versus10.408. All other raw/default/slower phase costs
remain in the report; nested times must not be summed.

This establishes complete positive/refusal compatibility and actual use for
the corrected candidate only. The sibling04133 prototype's successful fallback
parity remains ineffective and held. At this earlier milestone, full large-reader
and dependency acceptance still gated adoption; no installation followed from
that partial result alone.

## Accepted corrected release

All frozen scoped requirements pass:23 preserved/feature pairs, five saved-year
triples,61 profiled trials,15 actual next-day reloads, six refusals and both full
10000-person read-only validation probes. Whole files/checkpoints, models, jobs
and all non-designated function/caller/counter work agree. The required actual
production cases demonstrate nonempty eligible rows and strict decode reductions.
Original506/507 annual dependencies are complete and accepted separately.

Fresh full review at
`build/census-politics-review-recovery-20261125/acceptance-review.json` in the
primary checkout has SHA256
`09fc4918cf76a3119f4b0f5a236b2c3d3ae0e370af2c2f3dfa528067790071ae`.
The original reviewer failed on an assumption that caller graphs must always
be nonempty. The repeated large-world check legitimately performs zero
instrumented function calls after reusing facts. The corrected reviewer accepts
only a completely empty component/edge graph with zero depth/payload/stack
metadata; nonempty graphs retain matching total calls, and dropped/saturated/
unfinished/untracked observations still fail. Two verifier tests pass in.002s,
including eight negative mutations. The original failed report, watcher, stderr
and source remain byte-preserved. Runtime, protocol, inputs and probes are unchanged.

The entire762780952-byte day210 input with10000 recorded people is read. Both
builds export the complete762740067-byte native owner before and after validation,
with SHA256 `443362604c651bd99c54376e2badc262672d4623d05da0980337aee9b81e446a`.
The corrected candidate begins with zero cached facts. Its cold pass decodes all
210 rows; its repeated pass decodes zero and performs210 verified fact reuses.
Both passes still validate all10000 current resident records. Cache slots are
112 bytes each; reported row-vector inline storage is53248 bytes including those
slots, not an additional decoded-history allocation or total process-memory claim.

Reference/candidate cold validation costs are52.496/52.313s, repeated validation
52.664/33.739s, and whole helper commands197.078/175.726s. RSS is1112564/1112704KiB:
the candidate peak is slightly higher. All setup/export/teardown and slower
pipeline observations remain retained; these historical concurrent observations
do not establish causal overall speed or memory gains. This read-only evidence
does not establish a fully simulated10000-person year or survival calibration.

Final source/large/dependency audit passes in3.042s, SHA256
`48dec4f11a28194aadade893f1b218ee65c60fc318037fc30901fd72be348a05`.
All255 source/build/data/test/example inputs match the pinned766-test/92-target
gate (zero failed/ignored,2764.349s) and normal release. Merging accepted main
documentation into the isolated branch changes none of those inputs.

Main fast-forwarded to179d476, then atomically installed the same verified
optimized artifact8bc9d25b, core fingerprint
`89ef695107cbd251d3f705be91df8cd12cca875eb2443bbc39093a13612e875b`.
Actual installed capabilities and all255 current inputs match. Installation
receipt `build/census-facts-adoption-20261125/receipt.json` has SHA256
`2b9f625989d8a65298b51fc71f8fb590bbd805c3f12c3a7563ca057f749a8822`.
The prior food-aid executable remains preserved as `previous-engine` there.
Subsequent documentation commits leave the tested runtime unchanged. No Python UI/
Godot changes, push, amendment or history rewrite occurred. Downstream registry,
proposal and string-array trials and broader435/450 work remain independent.

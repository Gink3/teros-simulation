# Exact typed string-array comparisons

Implemented under Teros card512 and accepted on main after510/511 and their
predecessors. All frozen execution, allocation, reader and dependency acceptance
has passed. The final record below supersedes intermediate experimental and
pending-status notes; all failed attempts and original evidence remain preserved.

Five comparisons in cofounding validation previously constructed a temporary
JSON array from already typed IDs: consent workers, decision members,
construction builders, foundation founders and foundation households.
`cofounding::string_arrays` compares the actual JSON array directly with those
typed slices. Array length, ordered elements and string types must all match.
Duplicates, empty strings and Unicode remain significant. Nonarrays and
nonstring elements fail exactly as with fresh `serde_json::json!` equality.

Expected rosters, builder vectors, founder sets and household vectors are still
constructed by their original callers. The helper retains no expected data,
validation result, world identity or permission. All surrounding predicates and
their short-circuit order remain unchanged. Live labor reservation's independent
worker comparison and proposal JSON comparisons are unchanged.

The only new diagnostics are `cofounding.string_arrays.strings` and
`cofounding.string_arrays.refs`. They use the existing lazy optional counters;
disabled profiling reads no clocks and creates no diagnostic rows. Existing
function, caller and counter activity must remain exact in matched runs.

The unit oracle compares both helpers against freshly serialized typed slices,
including removals, additions, reordering, duplicate IDs, empty strings, Unicode
and malformed element/container types. Oracle iterations are not separate test
cases. The inherited complete Rust gate and normal release build are required,
along with full ordinary/native execution, publication, partial-job, reload,
refusal and large-reader acceptance from card 512.

The prior flat-loop diagnostic establishes only that the temporary arrays can
be avoided. It does not measure nested validator multiplicity or engine speed.
Before considering adoption, measure full static day-0/day-100/day-365 registry
validation on the exact original whole documents, with source/build/input and
owner/book binding, an allocation control and exact existing activity. Preserve
peak-memory increases and slower timings. Hold the experiment if the measured
whole-validator effect does not justify the change. No adoption is authorized
by a focused test or a microbenchmark alone.

Generated validation logs, timing files and exact source manifests live under
`build/string-array-validation/` in this worktree. Acceptance remains pending
until the recorded complete gates and all dependent scenarios finish.

Initial validation: the exact typed-slice oracle test passed (one test, zero
failures; 355 unrelated library tests filtered). `git diff --check` passed.
The broader cofounding library selection subsequently passed all11 tests, with
zero failures/ignored and345 unrelated tests filtered. It includes the natural
active month/whole-native/partial-reload case and the inherited parsed-data and
proposal receipt/context checks. Test execution took217.39s; the whole focused
command, including compilation, took551.650s. This is a focused selection, not
the complete gate. The complete all-target gate is now running; normal release
and full-static measurements remain queued behind it. No performance or
adoption claim follows from these initial results.

The initial runner recorded219 Rust/data/config inputs. A supplemental complete
inventory covers258 files, including example readers and every test fixture.
The39 supplementary files are byte-exact to the verified parent; all219
originally captured files remain unchanged. Relative to the parent's complete
257-file inventory, only the three declared call-site files change and the new
helper is added. The complete manifest SHA256 is
`7409f2903582bb5e3a4d05f86c0f3e4e64ba3da6e235cdd84f30e30dbc64df01`.
This supplement was captured while the all-target gate was active, not at its
start; the original runner and its capture are preserved.

An independent read-only reviewer, `build/string-array-validation/review_complete.py`,
waits for the existing gate and normal release to finish. It requires exact
unchanged complete source inventory, the original complete gate/build commands,
all92 target summaries with777 passes and zero failed/ignored/filtered tests,
successful timing exits, and agreement between normal release capabilities,
binary hash and freshly calculated129-file core build fingerprint. The expected
test total is the verified parent's776 plus the one new oracle test. Its output
is `complete-gate-review.json`; waiting is not a passing result. Full simulation,
allocation and dependent acceptance remain separate requirements.

## Acceptance comparison preparation

`build/string-array-acceptance/protocol.json` preserves all25 paired scopes,
five saved-world triples/15 next-day reloads, six refusal modes, two actual
partial-job cases and full10000-person cold/repeated readers from parent511.
Protocol SHA256:
`e6c191045f4f6bbd10847dfc0eadadd36091c63b082e9d7a801b5ad4a23b6ab5`.
It is prepared, not executed. Launching the expensive matrix requires the own
complete gate/release review, independently reviewed full-static allocation
evidence and an assessment that its benefit justifies continuing.

Completed exact parent candidate trials may provide historical references only
after source/build/protocol/input/scope/output/checkpoint/job/model/activity and
completed-review bindings pass. Candidate off/on execution and reloads retain
their full original scopes. Incomplete or foreign builds cannot be substituted.

The bounded-report comparator checks the complete profile after removing only
declared elapsed times, the separately checked build identity, the publication
source path (which the execution driver must bind to its actual checkpoint),
and the two declared new pure-data counters. Jobs, models, storage metadata,
existing diagnostics, validation phases, feature flags and unknown additional
fields remain exact. It rejects incomplete/duplicate caller observations and
undeclared or malformed added counters.

Comparator selftest `strict-profile-comparison-negatives-v1` passed seven tests,
zero failures/errors in0.371458s, using actual bounded parent profiles plus
deliberate mutations. This tests evidence machinery, not candidate execution or
simulation parity. Comparator source SHA256:
`77ce08b6643c4b855dd984d6b00d99f2d04e5f48a0e31593692223e09347c377`.
The complete gate is still active; no acceptance, installation or performance
claim follows from preparation.

The paired-run/saved-triple executor is prepared as
`build/string-array-acceptance/run_matrix.py` (SHA256
`15c4d181ad6fec2d7d71f64f3741fde0b31f8ee09e9852dd1d8a8d214a30c271`).
Syntax validation passes; execution has not started. Before executing it requires
the complete gate/release review, unchanged complete source inventories and
binaries, allocation results plus an independent allocation review, a recorded
benefit assessment and documented remaining-artifact/reserve disk headroom.

Historical references must come from completed cases in immutable independently
reviewed parent snapshots, with exact scopes, builds, files and profiles. An
unfinished reference may be awaited only while its original producer or reviewer
has a live service PID; failed/missing producers do not trigger a shortened run
or automatic restart. Each candidate scope freshly inspects, executes every
original day with its original flags/checkpoint interval, validates and inspects
the whole output, compares profiles/checkpoint hashes and records every timing
and RSS observation. Saved triples also perform actual next-day reloads and
verify complete resumed files. Successful execution still requires independent
review. Refusal/partial-job/large-reader components remain separately required;
this prepared executor does not claim those components are implemented or pass.

The independent allocation reviewer is queued as
`build/string-array-allocation/review_independent.py` (SHA256
`b21ba8206242f63845da9f9b5f4746b922371ee82079c1f537d03172ceecff6d`).
Its syntax check passes; no measurement result is available yet. It requires
the complete gate/build review and exact full source inventory, checks parent
and candidate helper/library/input/report hashes, full owner/book equality,
100 complete static calls,96-byte allocator calibration and live-layout
accounting. Both nonempty books must show actual new string/ref counter use
and strict allocation-count/gross-byte reduction; the empty book remains an
unchanged control. All original activity must match. Higher peaks/RSS and
slower helper times are retained. Its `independent-review.json` is a prerequisite
for the separate benefit assessment; waiting is not a passing result and no
engine performance or full acceptance claim follows.

## Complete all-target gate passed; release pending

The original complete command finishes successfully:777 tests across92 targets
(90 nonempty), zero failed/ignored/measured/filtered, in2661.196s including
compilation. A separate completed-gate review reparses every target summary,
checks the successful timing exit and rehashes the exact258-file inventory.
`build/string-array-validation/gate-only-independent-review.json` SHA256:
`89a71dab11d5d50b8864274b8e95fc241aacdb710cc647d781d9735f21282480`.
Raw stdout SHA256:
`344fe2a60b2efec9a7c5044598684c4ae786e55af380ae052ad480b1fcb4e177`.
No tests were reduced or added to the count from repeated focused selections.

The original runner has proceeded to the normal release build. The separate
combined gate/build reviewer, full-static allocation measurements and independent
allocation review remain pending. Full execution/publication/partial/refusal/
large-reader acceptance and parent dependencies remain required. A complete
test gate alone does not authorize adoption, installation or performance claims.

## Normal release and complete build review passed

The normal release completes in851.086s. Executable SHA256:
`909f064d77e18d5c9e545b2259fe117083b548872bf737483ca4a27c7f9d8487`.
Its129-file core fingerprint is
`07fe5e4ad8db5f41a178931cd7346e5de7355322aca16b510abad23f674afe1e`.
The independent complete gate/build reviewer passes, including all258 source
inputs and777 tests/92 targets. Review SHA256:
`970669fb446cb5f825c41d140ad14078fab73e47a36d818fe87828481e8ef83e`.
The installed engine remains unchanged.

The initial allocation preflight fails before any probe: the release directory
contains both host-build and runtime `sha2` libraries. A separate recovery
selects dependencies using the actual library Cargo fingerprint and confirms
their bytes equal the pinned parent's runtime dependencies. Runtime SHA2's
fingerprint ID17170804498340034746 selects `sha2-ad28c849255cd71b`;
the other fingerprint7685851202884074421 is not a runtime dependency. This
recovery then fails at helper link time because its command omitted the
parent's thin-LTO settings. Neither failed attempt executes a world probe.
All original sources, results, stderr and failed reviewer reports are retained.

The current separate attempt is
`build/string-array-allocation-link-recovery-20261125/`. It preserves the exact
helper bytes86c7c1bb, the original complete inputs/repeats/activity checks and
the frozen normal runtime. It uses the parent's actual helper flags:
opt-level3, debuginfo0, thin LTO and codegen-units1. Controller SHA256:
`b56b8156131bb1f1093a5c4a04622de9401b71c3a9d2df934f9b8c32d6d541a6`;
independent reviewer SHA256:
`07b89eab30a5394ef054aa5e17e97e7547b45cbfc37cfb9afc662c4c621b0bf3`.
Both syntax checks pass; the helper compilation is active, not a measurement
pass. No release rebuild, source/model/rule/input/horizon change or existing
simulation restart occurs. Allocation review, benefit assessment, full matrix
and every parent dependency remain required. The old prepared matrix executor
still names the failed initial measurement directory and must be separately
updated/bound to reviewed recovery evidence before any launch.

## All full-static allocation probes independently pass

The link-corrected controller completes all three original full-book probes.
Execution result SHA256:
`d91943ed53e28c5830e501169296e14787250743415c343f7db4381031f93725`.
Independent review passes (SHA256
`e414de17c3c0ce8d1b3bd7a610a985aed825ea5049b3dda3f51f367c3a2f8b58`).
Each populated input executes100 complete static checks with diagnostics
disabled, plus a separate instrumented check. Full owner/book/input identity,
build/library/source hashes,96-byte allocator control, zero final live layouts
and every original diagnostic count agree. Both typed helpers have actual
positive use on the populated books. The empty book remains unchanged.

| Full input | Parent allocations | Candidate allocations | Parent requested bytes | Candidate requested bytes | Parent/candidate peak requested layouts |
| --- | ---: | ---: | ---: | ---: | ---: |
| Original day100,117 records | 2615800 | 2390900 | 292167300 | 284425100 | 130648/130648 |
| Original day0,empty book | 0 | 0 | 0 | 0 | 0/0 |
| Completed opening day365,105 records | 2593300 | 2320400 | 281406600 | 271885800 | 162283/162283 |

The populated books reduce allocation calls by8.60%/10.52% and gross requested
bytes by2.65%/3.38%. Their peak requested layouts do not decrease. Whole-helper
parent/candidate seconds are12.311/8.114,2.427/1.207,54.949/29.715 in table
order. RSS is299828/300180,111108/111256,491736/492112KiB: every candidate
observation is higher. These comparisons reuse exact completed parent evidence
and run under different concurrent host load; neither helper timings nor RSS
establish causal engine speed or memory savings. Requested bytes are cumulative
allocation traffic, not retained world memory.

This is a measured modest reduction in temporary allocation work, not full
candidate acceptance. Before launching the preserved full matrix, explicitly
assess benefit and remaining disk/memory requirements and bind a separate
executor to the successful recovery directory. Preserve both failed tool
attempts. All original execution/refusal/partial/publication/reload/large scopes
and every parent dependency still apply. Main and installed engine are unchanged.

## Benefit assessment and full matrix execution started

The measured8.60%/10.52% allocation-count reduction is sufficient to continue
isolated acceptance for this small cache-free change; its2.65%/3.38% requested-
byte reduction remains modest. Unchanged requested peaks and higher helper RSS
are retained. No overall runtime/memory benefit or adoption is inferred.
Benefit assessment SHA256:
`e166dea32a47fb436e914413aa7a40c424d17d87ac26474bce7063afebdb7362`.

Five completed unused debug caches are removed only after exact source/Git,
full-gate, retained normal-release and no-open-handle checks.3846 rebuildable
files total14642531273 logical bytes;3492 retained source/release/raw-artifact
file entries remain byte-exact. Their receipts live in the primary checkout:

- `build/string-array-debug-cache-maintenance/receipt.json`:01ab512c.
- `build/completed-control-cache-maintenance/receipt.json`:bbd7b51d.
- `build/camp-cache-maintenance/receipt.json`:8286c7f8.
- `build/local-facts-cache-maintenance/receipt.json`:e354dbeb.

An attempted older cofounding-cache preflight finds its current release binary
differs from its recorded release hash; that cache remains untouched and its
failure receipt is preserved. No raw input/world/checkpoint/log/report, release
library or failed attempt is removed. Logical-byte totals are not exclusive
filesystem block savings under concurrent writers.

The initial full forecast is insufficient and remains preserved. After verified
cleanup, the complete forecast includes10162331163 bytes for this candidate's
remaining artifacts and11624770071 bytes reserved for pending parent work and
base safety allowance, with25% forecast margins.22974439424 bytes are available.
Forecast SHA256:
`4f50d017a829814a207b06fffe5722385868e9b4fd7932a3354f5d1344b09a13`.
Available memory9065852928 bytes exceeds the two-engine plus base allowance
3785883648 bytes. These are forecasts, not hard resource reservations.

The separate `build/string-array-acceptance/run_matrix_recovery.py` binds the
successful allocation directory and unchanged prepared full protocol. Original
prepared executors and failed attempts remain preserved. Source SHA256:
`1819e16b25b4cc108fda4eeda1e8ccaeff0436b48f25517aac042c9be8238afb`.
It checks full-scope storage at preflight and fresh next-trial capacity, exact
source/binary/protocol/assessment hashes, and completed independently reviewed
parent references. Syntax and source preflight pass. Both
`teros-string-array-pairs-20261125` and `teros-string-array-triples-20261125`
are live, beginning actual legacy1000 scopes. No original day/actor/flag/cadence
or reload is shortened. Full independent matrix review, refusal/partial-job/
large-reader components and every parent dependency still remain required.

## Refusal, partial-job and large-reader components started

`build/string-array-acceptance/run_components.py` syntax/preflight passes;
source SHA256:
`ff3538580bb005cce6e89a912f4d85cc7873c3b3dde03f0cce7893d093807b17`.
The refusal and partial-job services are live. They bind completed independently
reviewed parent component snapshots, exact full source inventories and binaries,
the successful gate/allocation/benefit assessment and unchanged original scopes.
Partial cases execute the original21 jobs, freshly validate their whole partial
documents, actually resume the next day, freshly validate and inspect. They
require identical parent step summaries and complete partial/resumed hashes.
Refusals require identical parent errors, unchanged preexisting output sentinels,
absent checkpoint directories and unchanged inputs in both publication modes.
Four new candidate refusals plus two bound historical reference modes retain
all six original modes; no complete parent trial is redundantly reexecuted.

At this checkpoint, the first four control pairs and legacy saved-world triple
are executor-complete without mismatches, with independent review still pending.
The original day100 partial case is also executor-complete, and three candidate
refusals have completed. The second partial case and final refusal are active.
These component observations are not full candidate acceptance.

The full large-reader component is prepared and compiling from the exact parent
Rust helper source and the candidate's verified release libraries, using the
parent thin-LTO flags. Controller
`build/string-array-large-reader/run.py` SHA256:
`6734bf907135a0cc2c2499e8000d5f04f5fcbdb786e127c6c442d65f5173f646`.
Syntax/preflight passes. Actual reading waits for the original annual, older
large-reader and candidate execution services, independently completed parent
reader evidence, and at least9GiB available memory. It must read the complete
original10000-person day210 world, perform both cold and repeated checkpoint
validation, and preserve complete owner serialization digests. It emits bounded
reports, not replacement world files. Full independent diagnostic/activity
review remains required; this is not a simulated10000-person year.

No runtime, original source, model, actor/day, policy or installed-engine change
occurs. All remaining component and parent acceptance remains mandatory.

## All refusal modes independently pass

The refusal controller exits successfully. A separate read-only review rechecks
the complete258-file source inventory, own gate/build, parent release/source/
protocol and immutable independently reviewed parent component snapshot. Exact
new command arguments, expected exit1, raw errors, unchanged sentinel output,
absent checkpoint directories and unchanged full input hashes all pass.
`build/string-array-acceptance/refusals-independent-review.json` SHA256:
`e73db4dd6ef107ce942a27f94de94f39a0ac2e642cd868fba888254170f6a91b`.

All six required modes are covered: four actual new candidate commands and two
bound completed parent511 reference modes. This count does not imply six new
executions. Candidate off/on seconds are9.558/8.837 for the first invalid input
and96.412/94.960 for the changed-declaration input. RSS is413116/413432 and
497108/496704KiB. Corresponding parent costs and all raw errors/timing files
remain in the receipt; concurrent costs do not establish causal performance.

The first six paired cases are executor-complete without mismatches; independent
matrix review remains pending. The first partial case and legacy saved-world
triple are executor-complete. The large-world helper compiles successfully and
waits for its declared original/parent/candidate dependencies and memory window;
it has not read the10000-person world yet. These observations close only the
refusal component. All remaining full scopes and parent dependencies remain
required, with main and installed engine unchanged.

## Initial matrix milestone independently reviewed

Immutable `build/string-array-acceptance/reviews/001/` captures eight completed
pairs and the legacy saved-world triple. Fresh read-only review passes every
completed case;21 original positive scenarios remain pending in this snapshot.
Report SHA256:
`b1682981ae85cea1c5ce5300121e1ea8c27173e1bb562cf66cc872d46e7792c2`.
This covers10 new profiled trials plus nine bound reference trials, and two
actual new next-day reloads plus one complete bound reference reload. Historical
references are not counted as new executions.

The reviewer freshly verifies exact source/build/assessment/protocol/controller
bindings, independently completed immutable parent snapshots, every original
command/day/actor/flag/cadence, complete files/checkpoints/resumed files, actual
reload commands and all non-designated profile data. Original models/jobs/
function/caller/counters/storage and validation work agree; only declared clock,
build/path and two pure-data diagnostic changes are allowed. Every raw profile
and timing file remains retained. The original1401 control advances427.905/
349.734s for parent/candidate; RSS446188/446400KiB is higher on the candidate.
Those concurrent observations do not isolate a causal runtime/memory benefit.

Reviewer `build/string-array-acceptance/review_matrix.py` source SHA256:
`d51d9e4c5a8cfbc74b07e67a1924bda8106c7b9c3f78371b3cb6b6e5274d7fe0`.
Its syntax and first actual immutable review pass. The separate milestone
watcher source SHA256 is
`46d72bdd82dbbf2a386d1f64ed07aa90331509329ead599d537761b30b7c7a69`.
It is live and verifies the source registry before each review, taking immutable
snapshots after at least four additional completed cases or a producer status
change. It checks actual service PIDs while awaiting incomplete producers.
Reviews never execute/restart simulations or shorten their horizons. Successful
completion of this watcher closes only the full matrix component; partial-job,
large-reader and all parent acceptance still require their own evidence.

## Both actual partial-job cases independently pass

The original partial-job controller exits successfully. Independent review of
both original day100 and aid day365 inputs passes exact source/build/protocol/
parent-snapshot/command binding, all complete partial/resumed files,21 jobs with
zero completed days at the saved boundary, pending next-day/stage summaries,
fresh public validations and actual next-day continuations/inspections.
`build/string-array-acceptance/partial-independent-review.json` SHA256:
`cc1fed1eca4c916bafe0098b2e41401031d1efcdd93e8e82757846a58868c5ed`.
This covers ten actual new commands and ten bound completed parent reference
commands, not20 new executions. Inputs and complete source inventories remain
unchanged. No actor/job/day sampling or replacement world is used.

For aid day365, parent/candidate step seconds are465.010/362.308; partial fresh
validation228.514/168.519; resume281.014/175.935; resumed fresh validation
232.997/158.661; inspection16.955/8.139. Every corresponding candidate RSS
observation is higher:502164/502692,498288/499248,512184/512700,
501808/502176,349848/349924KiB. All costs for both cases are retained, including
the original day100 step RSS446320/447484KiB and resume RSS452728/452916KiB.
Historical reference timing/load differs; these costs do not establish causal
overall speed or memory benefits.

The milestone reviewer has also independently checked15 pairs and two
saved-world triples without mismatches. This closes the two-case partial-job
component only. Remaining full matrix cases, full10000-person reader evidence
and every parent dependency remain mandatory; main and installed engine are
unchanged.

## Independent full-reader review queued and verification machinery tested

`build/string-array-large-reader/review_independent.py` is queued; source SHA256:
`a76f55ec2ca86a763eb35ff0a474a9c87ca917fb2cbbf9b4b811461410136e22`.
It waits only on the confirmed live original reader, then requires independently
completed parent reader evidence, exact source/build/library/input/report
identities, both whole-owner digests and both full cold/repeated validators.
After removing only declared clocks/build identity/two pure-data counters,
every remaining report field must match, including function/caller/counter/
validation/storage work and unknown fields. All elapsed and RSS observations
remain in the reports. The reviewer remains waiting, not passed.

Verifier suite `whole-native-reader-normalizer-controls-v1` passes five tests,
zero failures/errors in9.961s including two complete read-only controls. It uses
the exact compiled parent/candidate helpers on the whole original1401-person
day0 world, with unchanged input SHA256fb17238f, plus deliberate bounded-report
mutations. Existing semantic work, validation counts, populations, storage,
full digests, unknown fields and invalid/undeclared diagnostics cannot silently
disappear. Artifacts are under
`build/string-array-large-reader/normalizer-selftest/`.

These are verification-machinery checks, with zero simulation days, not the
full10000-person target or a substitute benchmark. That complete original
day210 world remains queued behind all required source/producer/memory checks.
The milestone reviewer currently verifies19 pairs and two saved-world triples
without mismatches; remaining full cases/readers/parents remain required.

## All preserved controls and six normal aid years reviewed

Immutable matrix snapshot `reviews/005/review.json` independently verifies all
22 original control/normal-year pairs and three saved-world triples. Its SHA256
is `1574c6efdc3b15aedb700ba1d74a203fdeeba34708ac9f684a3dd5ecc593f182`.
The paired name set equals the prepared protocol's first 22 cases: all 16
preserved controls plus all six complete 365-day aid years. Source/build/input,
full actor/day/flag/cadence, complete files/checkpoints/reloads and every
non-designated diagnostic field agree.

These 25 positive scenarios cover 28 new profiled trials and 25 bound historical
reference trials. Nine actual next-day reloads comprise six new continuations
and three completed bound references; references are not new executions.
Seed44 recovery16 parent/candidate advance costs are 255.188/241.409s and RSS
157152/157056KiB. Original-opening saved-world off/on candidate RSS is higher:
589696/590220 and 589520/590108KiB for parent/candidate. All raw stage costs and
memory observations remain retained; no causal overall speed/memory claim.

The original mature/opening annual pairs, original active month and two aid
saved-world triples remain pending, along with full 10000-person reader evidence
and every parent dependency. The paired executor awaits its original-mature
parent trial; the actual parent Rust child is confirmed live and consuming CPU.
No model is shortened, restarted or adopted on this milestone alone.

## All five saved-world scenarios reviewed

Immutable matrix snapshot `reviews/006/review.json` independently verifies 22
pairs and all five saved-world triples. Report SHA256 is
`3090372f55682e4adfe43ce254d7cefd8654f80ec94c10ac09da223abe1e80ad`.
These 27 positive scenarios include 32 new profiled trials and 27 bound
historical reference trials. All 15 actual next-day reloads are covered: ten
new continuations and five completed historical references. Whole outputs,
checkpoints, jobs, models and non-designated activity agree; the two declared
string-array diagnostics are the only new activity fields.

The aid mature saved-world advance is slower with final validation enabled:
parent/candidate 201.847/213.586s, with RSS 515940/516016KiB. With terminal-mode
validation it takes 179.918/147.807s and RSS 515860/515988KiB. The aid opening
saved-world advances take 306.624/247.420s and 241.961/212.132s; terminal-mode
candidate RSS is higher, 607384/607464KiB. All raw stage timings and memory
observations remain preserved. Historical host-load differences prevent causal
overall speed or memory claims.

The reviewer explicitly reports an incomplete matrix: original mature annual,
original opening annual and original active month remain pending. The actual
mature annual Rust advance is live. Full 10000-person readers and parent
dependencies also remain required. This milestone does not authorize adoption.

## Original mature annual reviewed

The complete original mature annual passes advance, fresh validation and final
inspection:1401 initial living residents at day100,265 actual days through365,
unchanged household/recovery16/food-aid flags and100-day checkpoint cadence.
Independent immutable snapshot `build/string-array-mature-annual-review/`
freshly verifies23 pairs and all five triples in82.463s. Its review SHA256 is
`36a6eb7f2dfb4bf1b45f2814d73f66487d050bfc698775f89ef7e6d96d3f60ad`.
This supplementary snapshot uses the unchanged frozen matrix reviewer and does
not alter the live milestone watcher or rerun any simulation.

The annual complete output agrees at SHA256
`5ba1de4d870b302e5ddd7eb0f56bf6688784569a4712c289508881c8f99fb916`;
days200/300/365 checkpoints also agree. Complete source/build/input/argument/
profile bindings and every non-designated field, including unknown fields,
match. New diagnostic counts are13207325 reference-list comparisons and31136600
owned-string-list comparisons. This proves actual use without changing jobs,
models, validation or original function/caller/counter work.

Parent/candidate advance costs are4049.712/4252.993s and RSS733952/734160KiB:
the candidate is slower and slightly higher in this observation. All measured
stages are slower, including setup3.890/6.229s, initial validation2.083/3.240s,
simulation3847.655/3998.149s, checkpoint validation133.278/157.925s, final
validation38.962/57.288s, serialization8.052/11.432s and teardown.619/.659s.
All raw costs remain retained. Historical concurrent timings do not establish
causal overall performance; the earlier modest allocation-count reduction is
not a speed or retained-memory claim.

The reviewed total is28 positive scenarios:33 new profiled trials and28 bound
historical reference trials, with all15 actual next-day reloads. Original
opening annual and active month remain pending, alongside full10000-person
readers and all parent dependencies. The paired controller has moved to the
opening annual; main and installed executable remain unchanged.

## Source-bound controller recovery

The original paired controller stopped before starting the opening trial:
it encountered a failed parent review while scanning historical snapshots.
The parent review had incorrectly rejected a legitimate zero-call profiling
graph in its full-world repeated reader. Original failures, source files,
snapshots, outputs and logs remain preserved. No simulation command failed
or was restarted as part of this recovery.

The parent proposal's independent recovered snapshot002 now passes its entire
scope:30 scenarios/65 profiled trials/15 reloads, six refusals, two actual
partial-job cases and both10000-person cold/repeated probes. Its review SHA256
is `eb51db0918067c149399a12bb2b817dec47b845aaffac739e0a18a7ca535e759`.
The recovered binding checks its source/controller/test hashes, immutable
result/report hashes, complete capture and successful full review. Failed
original snapshots are never accepted as references.

The suffix recovery registry is
`build/string-array-acceptance/controller-recovery-20261125/registry.json`,
SHA256 `b01f5f183965f7306db7aaf6be650ec3c3d686d34e3c2b0b86a827f705cb45fe`.
It pins original/new runner and reviewer identities, exact source patches,
643 preserved files, the archived failed result, the23 completed pair objects
and the new parent binding. Original assessment, protocol,258-file source
manifest, Rust gate, release, allocation results and completed triples remain
unchanged. The mutable latest paired result carries both runner identities
and the recovery registry hash; the failed original bytes are archived before
that latest result is updated. No old immutable review is overwritten.

Read-only preflight passes in19.394s with the original latest result unchanged.
Two focused tests pass in0.041s, including seven prefix/provenance mutations.
All adapted scripts compile. A fresh immutable recovered matrix review then
verifies the same23 completed pairs and five triples, retaining every exact
command, full output/checkpoint, job/model/activity field and15 actual reloads.
Only the never-started original opening365-day trial and active30-day trial
are scheduled by `teros-string-array-pairs-suffix-recovery-20261125`.
The first real opening advance is live; the matrix watcher records subsequent
completed scopes separately. No horizon, actor, flag, cadence or model changes.

Remaining storage was reassessed from complete exact parent trials:1,679,684,193
bytes for the two own scopes/diagnostics,3,839,093,718 bytes reserved for
unfinished original registry trials and a2GiB base reserve, versus9,120,292,864
bytes free. Estimates include25% margins and256MiB diagnostic allowance;
capacity is checked again before each full scope. No raw evidence was deleted.

The large-reader recovery uses a separate
`build/string-array-large-reader-recovery-20261125/` output directory and the
already successfully compiled original helper. The failed original result and
review remain untouched. Source registry SHA256 is
`30ff2e1503fa01ff367841747d025a5e9b8e86bfb993cd172e92c2a900b2ff3f`.
An initial launch supplied a placeholder source pin and failed before creating
a result or executing the reader; its journal and launch receipt are preserved.
The corrected `teros-string-array-large-bound-recovery-20261125` producer
verifies the actual pin and waits for both current original simulation runs
to finish and at least9GiB available memory. A separate observer checks that
exact producer PID and launches the pinned independent reviewer only after
successful completion. No recompile or duplicate large-world validation ran.
Full remaining scope, registry dependency acceptance and adoption remain open.

## Complete acceptance and first adoption

The full frozen25 pairs and five publication triples pass:30 scenarios and
65 profiled trials, comprising35 new candidate trials and30 bound, completed
parent references. All15 actual next-day reloads remain covered:10 new and
five bound reference reloads. Six refusal modes, both actual21-job partial
saves/fresh validations/next-day resumes and all static allocation cases pass.
Every original actor, input, flag, rule, horizon and cadence remains unchanged.
Fresh complete profile comparisons include unknown fields and every original
job/model/function/caller/counter/validation/storage field, allowing only declared
clocks/build/publication path and two pure-data counters.

All eight fresh final reviews pass in
`build/validation-final-audit-20261125/result.json`, SHA256
`c8a949ed2695388129a217b6f140708d8b87f651c9db3c8b3cd27480857b94bf`.
The fresh full typed-matrix review SHA256 is
`57796989b2db11eaee19b4a6763147feba0ca370f72183204d175ddcd48f8a94`.
The777-test/92-target gate remains source-bound with zero failures, ignored,
measured or filtered tests (2661.196s). All258 gate-manifest files match main.
The earlier supplementary-fixture capture timing remains explicitly disclosed;
adoption does not retroactively claim complete initial capture.

The full original opening annual output matches`2f30fe22…abb3e5` and all
100/200/300/365 checkpoints. Parent/candidate advance is4935.527/4550.283s,
with higher candidate RSS783108/783712KiB. The final original month matches
`fbe57fc3…06205d`; candidate advance is slower250.324/257.150s and RSS higher
607932/608424KiB. The earlier mature annual is also slower/higher. All setup,
validation, simulation, publication, teardown and negative observations remain
preserved. Static allocation-count/gross-request reduction is measured; these
historical timings do not establish causal overall speed or memory gains.

The actual full10000-resident day210 reader completes genuine cold and repeated
native validation, retaining every non-designated field and current-state check.
Complete owner serialization is unchanged before/after,762740067 bytes with
SHA256`443362604c651bd99c54376e2badc262672d4623d05da0980337aee9b81e446a`.
Fresh independent reader review SHA256 is
`943dea38e3521227f91ccbba5fc91d49050cef17a1535be824a37693ba920301`.
Cold/repeated parent/candidate seconds are53.656/39.939 and33.524/26.410;
helper peak RSS1113148/1112964KiB. These reader observations are not a
simulated10000-resident year or a causal engine benchmark. The original failed
parent-review lookup and placeholder-pin preflight remain preserved; the
already compiled helper was reused without repeating a failed model command.

First adoption preserves the previous`e3e949ca` executable and installs exact
normal release`909f064d` (core fingerprint`07fe5e4a`). Installed capabilities,
all258 source files and actual day0/1401-living-resident inspection pass.
Receipt `build/validation-adoption-20261125/string-array/receipt.json` has SHA256
`07d2df1f698acc697c4eb356ab2c86a2585469e7e9de9d7031a06230dfc94649`.
No model/default/schema/RNG change, new model/gate run, push or history rewrite
occurs during this byte-identical adoption. Physical food access and longer-run
scaling remain separate simulation work.

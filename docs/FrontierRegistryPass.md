# Parsed founding data in a frontier operation

Implemented under Teros card510 and accepted on main after complete frozen-scope
and predecessor validation. The operation-local parsed data grants no authority;
all original current-world and semantic checks remain fresh.

The corrected full gate passes772 tests across92 targets in2383.194s, with zero
failed/ignored/measured/filtered. The original771-pass/one-failure profiling
contract epoch is preserved. The final acceptance and adoption record below
supersedes intermediate pending-status notes in the measurement history.

## Motivation and boundary

The original complete1401-person opening year records76251 founding-registry loads
and7867083 examined records. Inclusive load time4858.12s includes3439.94s typed
decode and1417.74s validation. Separate source-bound probes of its actual105-entry
day365 registry record30688600 successful allocation/reallocation requests and
3335003700 gross requested bytes per100 decodes. This is cumulative allocation
work, not retained memory. Hashing the entire JSON registry costs10.478s per100
versus12.261s decode in a separate matched diagnostic. A hash before each lookup
would preserve much of the original traversal cost.

A closed synchronous `frontier_day::advance_owned` now owns one private scope.
Only readonly camp/proposal queries can reuse immutable typed data inside it.
The raw JSON registry remains present. Public `registry::load` and every commit
always decode actual current storage. Every query still runs all original fresh
`matches`, `valid(through_day)`, camp-resource and foundation-world checks and
records-examined counting; cached data never grants permission or skips a rule.
The load profiling scope ends before the readonly callback, preserving caller
attribution and early error/short-circuit ordering.

Identity is private immutable String-buffer identity for state/graph world IDs
and the raw book's world string, used only to select data inside that operation.
It is not a validity certificate. Equal IDs in cloned/foreign worlds do not select
another world's data. No raw pointer is dereferenced and no unsafe code is used.
Root/book identifiers remain immutable except through the audited official book
writers during this closed operation; arbitrary caller callbacks cannot run.

## Writer and lifetime audit

`registry::initialize_drafts` and `registry::publish` are the only production
stored-book writers. Both use `registry::store`, which invalidates immediately
after assignment. Remaining `cofounding_drafts` references are reads or test
fixtures; future writers must use the same invalidating function. Internal
frontier world/state/graph swaps move existing String owners without changing
these buffer identities. Queries never borrow a TLS guard across callbacks.

Scope drop discards parsed data on success, error and unwinding. Nested operations
restore only the previous identity, never its older parsed entry. Outside a pass,
missing/foreign identities and all public loads decode normally. No registry or
validity result spans days, public operations, jobs, clones or reloads. Retention
is bounded to one extra typed registry per active operation, with temporary Rc
borrows during readonly callbacks; it does not retain all previously decoded
books or grow with query count. Transactions may independently hold their normal
owned book; this change does not remove that original memory requirement.

## Verification and acceptance

The first five focused tests pass in0.07s execution (214.28s including fresh
compilation). Their original source/log/result are retained under
`build/registry-pass-tests/`, including `first-five-source/`. They exercise actual
named proposal/camp publication, current worker/claim/ledger mutations against
fresh public-load results, foreign equal-ID worlds, current time, nested scopes
and unwinding. This is focused evidence, not full acceptance.

A further production test runs a natural H1/R16/aid1/2/1 month through ordinary
and whole NativeDocument owners, compares actual daily results and complete
exports, then saves/reloads partway through a day and continues. It requires
positive reuse of nonempty natural records and actual official invalidation.
The ordinary path is independent for census ownership; pinned-parent release
comparisons are still required to establish registry optimization parity.

Required release evidence retains all original24 cases, both full1401-person
annual horizons, an additional active month, complete saved-world publication
and actual reloads, invalid-input refusals and representative full10000-person
cold/repeated readers. No changed actors, rules, horizons, checkpoint cadence or
historical rows. All gameplay load/validation/caller/counter activity remains
exact except registry decode reduction and explicit `cofounding.registry.scoped_`
diagnostics. Measure complete phases and RSS, retaining slower/default results.
Do not infer speed or memory savings from correctness or allocation probes.


## Frozen candidate checks

`frontier-registry-pass-focused-production` passes all six focused cases with no
failures or ignored cases. Execution is162.15s; total invocation is348.36s
including compilation under concurrent load. This includes the natural active
month, nonempty-record reuse, official invalidations and actual partial save/load
continuation. Its result/source hashes are reconciled with the frozen256-file
62dfefbfec8e2a1649ddf7dc68beef4af87346119b7e492eef5dc5e6e543737f. The first five cases are included, not additional cases.

The complete all-target gate and normal release build are now running against
that frozen source. They are required before release pinning. The complete
release protocol retains25 pairs(original24 plus active month), five triples,
15actual next-day reloads, six refusal modes and full10000-person readers, with
two additional public CLI partial-job save/reload comparisons. No candidate
installation or overall performance claim follows from the focused result.


## Frozen full release contract

Protocol SHA256 is
`78192acb948f1a057c8abe07462387063ecdc76a9259d7c85b3102db05780ca9`;
the seven-file acceptance registry SHA256 is
`2c2ca7c4647be7a8b1fddd711bc5a31562b26f2524dd2b9911beff6fb1aff52f`.
The full source manifest is
`62dfefbfec8e2a1649ddf7dc68beef4af87346119b7e492eef5dc5e6e543737f`.
All original24 scope objects are preserved as25 pairs including the additional
active month; five triples make30 paired/publication scenarios and65 profiled
trials. The15actual next-day reloads and six refusal modes remain intact. Two
additional CLI `step --jobs=21` cases use the complete original day100 and aid
day365 worlds, save actual pending job cursors, fresh-validate and resume into a
complete next day on both sides; their full files and summaries must match.
Full10000-person cold/repeated readers keep the original input and wait behind
older large-memory jobs. These counts describe required scope, not completed work.

Reference engine is corrected census candidate`8bc9d25b`/core`89ef6951`, runtime
61a35ce, not the held inactive04133 prototype. This parent itself still requires
full509 acceptance before adoption. All four older506/507 annual engines and
both509 matrices continue unchanged. New durable registry-pass services wait
for their own full gate, normal release build and source-bound reader pin; no
execution/install can bypass those prerequisites. Read-only milestone review
retains separate reports and never installs anything.

The first protocol preflight failed because the newly added partial input hash
helper received a string rather than Path. No protocol, simulation or world
output was created. Its original source/error receipt are retained under the
release directory. The corrected preflight passed all full input hashes and
script syntax checks before freezing; no runtime source or input changed.


## Measured retained parsed-data cost

A separate read-only Rust allocator probe measures five fresh complete
`Rc<Registry>` constructions/drops for each original day0/day100 and completed
opening day365 input. It links the frozen integration core`c6afae08`; the entire
registry type/validation prefix before initialization is byte-identical to this
candidate (`d2e5a9573e7be15d67a47be027fd5c599df6cea1d42d0c38654c6e4329a0ef52`).
It runs all public current registry checks once outside the allocation window,
compares each typed result to that authoritative result and preserves complete
native-owner serialization digests/input bytes. No model day advances.

| World day | Records | Retained requested heap, including Rc | Gross construction requests | Probe peak RSS, KiB |
| --- | ---: | ---: | ---: | ---: |
| 0 | 0 | 158 B | 158 B | 110,548 |
| 100 | 117 | 9,957,134 B (9.50 MiB) | 10,145,806 B | 299,680 |
| 365 | 105 | 32,900,869 B (31.38 MiB) | 33,350,149 B | 491,300 |

All five repetitions per input agree. The counter subtracts deallocated bytes
and old layouts replaced by successful reallocations from gross requests. It
first passes a known96-byte retained allocation/free/reallocation/Rc control;
every actual registry drop then frees exactly the measured retained bytes with
zero new allocation. An independent reviewer reconciles these equations and all
source/build/binary/full-input bindings. A separate cross-check against the prior
100-decode observations finds exactly112 extra gross bytes per construction,
the measured96-byte inline Registry plus16-byte Rc control block.

This is an observed extra parsed-copy cost, not a memory reduction or peak-engine
estimate. It excludes allocator metadata/rounding, constant pass/TLS manager
state, raw JSON and normal transaction copies. The closed frontier operation
retains at most one such current book; its size scales with actual stored
records/evidence, not query count. These three inputs do not establish a fixed
world-size-independent memory ceiling. Constructor/drop timings and helper RSS
include diagnostic/concurrent-load effects and do not demonstrate speedup.

Evidence is in the sibling isolated integration worktree's
`build/registry-retained-profile/`: source, protocol, static helper, logs/times,
three raw observations, independent review and prior-gross cross-check.
Protocol SHA256 is
`7f48a87c385c0d33c449d68e3d40dad22e6bf26a1b04cbe0976f5833eddbd5f3`;
review is `9693e23f57be5d8028dca972dde731c8d5fa6ce31cc0698f86f9350c9550d989`;
cross-check is
`4d819bc38b4b4d8315afb73cb10e18fd065b4d7ae74dfcc2ea45562651c9088c`.
Own complete gate/release and all frozen acceptance remain pending. No runtime,
input, model, actor, rule or installed executable changed for this observation.


## Space reserved for complete acceptance

With roughly9.3GiB free and unchanged annual/matrix writers still active, removed
only six completed older worktrees' rebuildable `target/debug` caches. Every
selected gate was completed with zero failures/ignored cases; all six trees were
clean and no process was running in them or using their debug binaries/compiler
paths. Tracked files, completed gate reports, release artifacts and executable
static tools match before/after hashes. Live registry-pass caches, all raw build
evidence/checkpoints, release dependencies and foreign worktrees remain intact.
Installed engine remains`c4fcbe14`; no comparison restarts or smaller inputs.

The maintenance removes4807 files totaling17752254965 logical bytes; summed file
block counts are17768611840 bytes and are not a unique-block/net-space claim.
Observed free space afterward is roughly25GiB. The root workspace's ignored
`build/older-debug-cache-maintenance-20261124.json` records all six gates,
source/artifact hashes and sizes; SHA256 is
`8a5690f6006ae80559a1072555ee04ce839cf325366b2317680342f89e98d2a6`.
Rebuilding any removed debug cache remains possible from unchanged sources.


## Remaining temporary allocation in static checks

A separate six-component Rust probe keeps the actual parsed registry fixed and
runs100 repeats of each public static checker over all eligible records. It
first executes the full current public loader, uses a known allocator control,
requires zero retained requested bytes after each loop and preserves full input
and native-owner digests. It does not change the runtime or trust cached validity.

For the original day100 world (117 records,23 camps,one foundation),100 whole-book
static validations take2.839s and request712636500B in7042100 allocations. Its empty
day0 counterpart runs100 whole-book checks with zero requested allocation; child
loops have no eligible records. On completed opening day365 (105 records,
20 camps,seven foundations):

| Separate component loop | Actual calls | Seconds | Gross requested bytes |
| --- | ---: | ---: | ---: |
| Whole Registry::valid | 100 | 3.481 | 885,023,200 |
| Agreement::valid | 10,500 | 0.538 | 121,512,100 |
| Camp::valid | 2,000 | 1.456 | 415,926,000 |
| Foundation::valid | 700 | 0.387 | 139,274,000 |
| Construction replay | 2,000 | 1.022 | 292,329,100 |
| Proposal JSON construction | 10,500 | 0.092 | 58,885,400 |

These are independent nested component loops, not a partition: real registry
validation calls some child checks multiple times. Never sum their times/bytes
or mistake static validation for complete current-world resource validation.
For context,the older identical-input100-load gross request difference
(full loader minus decode) is888991676B,close to this static loop's885023200B;
profiling/nesting differ,so this arithmetic is not an exact phase-cost partition.
Gross requests are churn, not live memory. No speed improvement follows here.

Source inspection shows repeated construction of the same proposal JSON while
checking responses, opening/supply/build/foundation receipts and nested consent.
A possible next optimization is one lazily constructed expected JSON value bound
to an immutable typed Proposal during one validation invocation. It must compare
each actual receipt afresh,keep every original semantic/current-state validator,
and never cache any validity result,world permission or mutable snapshot. Public
entrypoints must create fresh contexts and foreign proposals must use their own
fresh expected representation. That is separate from this parsed-registry scope.

Evidence is the sibling integration worktree's
`build/registry-validation-breakdown/` (source,static helper,three full-input raw
observations,protocol and independent reviewer). Protocol SHA256 is
`9265b385bf867e65fc4217653b8e89dec6f32124ef004e77f82b6c3660124c94`;
review is `e927196b8bdb70101a6a39afe49b02b4fa9fc7d880956501486f9045a0320dc7`.
All source/build/binary/input/call/allocation accounting checks pass; each loop's
requested allocations minus frees and replaced realloc layouts is exactly zero.

The registry candidate's normal locked release prebuild passes in1401.406s with
the frozen256-file manifest unchanged. Its full gate is still running; release
pinning/execution continue waiting for that gate. No candidate is installed.


## Corrected telemetry contract after the first full gate

Initial `frontier-registry-pass-all-targets` finishes771 passed,one failed,zero
ignored across92 targets in3414.683s. The sole failure is the shared-camp profiling
assertion that every load must decode. Actual captured profile is29 loads,
29 validations,16 decodes and13 hits,with18 examined records,six reused records,
six stores and five invalidations. Both measured/unmeasured complete files match
`e1f05bbdd3c6654969ac754a3f27e0fff791628b9c41af946ee719d07ee784bc`.

All old gate/build/pin/worker handles were terminal before correction. Every
original256 inventory file is byte-preserved in
`build/registry-pass-profile-tests/original-source/`,with the old Git branch and
original failed gate/log/protocol files retained. The failed temporary CLI input,
profiles and complete outputs are copied as raw files under `original-failure/`.
`failure-reconciliation.json` binds the original source/gate/log/executable and
captured files. This is an explicit new test epoch; the original inventory remains
historical and is verified against its preserved source snapshot.

Only `tests/function_profiling.rs` changes. It now requires validate==load and
decode+hits==load,positive fresh decoding/nonempty reuse/stores,stores<=decode,
complete caller-edge count reconciliation,balanced trace and nonnegative timings.
Existing model/disabled-profile/full-state/input/fresh-validator checks remain.
Runtime `src`,data,Cargo/build inputs and executable bytes remain exact.

Both profiling cases pass in6.28s execution/9.237s including test compilation.
Normal locked release cache verification passes0.596s with exactly the original
executable bytes. New256-file inventory SHA256 is
`e47f95b825f852e8f388cb3975230e28cf372f16e5497d899e5386e59d72ffbb`.
`build/registry-pass-profile-tests/` and `build/registry-pass-profile-release/`
keep the corrected full gate/build/pin/comparison artifacts separately; original
failed artifacts and all other annual/census engines remain untouched. The entire
all-target gate and unchanged full release scope are still required; two targeted
passes do not establish full acceptance or permit installation.


## Complete corrected registry gate

`frontier-registry-profile-contract-all-targets` passes772 actual cases across92
targets (90 nonempty),zero failed/ignored,in2383.194s. Independent reconciliation
matches every raw row,checks no measured/filtered cases,verifies the exact full
command and all256 current source/data/build/test/example hashes. It also verifies
every original inventory file in the preserved failed-source snapshot; only the
current profiling-test contract differs,and runtime executable bytes remain exact.
The six focused cases and two telemetry rechecks are included,not added again.

Evidence under `build/registry-pass-profile-tests/` includes
`gate-independent-review.json`. Gate result SHA256 is
`9747f578ace64ef6e9cea99dc43c197d4f046cfd59daefa6b775bcd1a2762043`;
raw log is
`aa486b493f03f35dcbf3e3b9c29dc16a150311f8abdca73dfa3c0d7ce28a3981`.
Normal locked release verification after the gate passes0.212s with unchanged
cached executable; source-bound readers compile before pinning. Passing the own
complete gate does not establish the original full annual/large comparisons or
permit installation. All frozen30 positive scenarios/65profiled trials/15reloads,
six refusals,two actual CLI partial cases and full10000-person readers remain.

## First pinned CLI partial-job component

The corrected release's first actual public CLI partial case passes independent
review on the complete original1401-person day100 input. Both reference and
candidate execute21 jobs, stop at pending day101/stage2 with zero completed days,
save, freshly validate, resume day101, freshly validate again and inspect. All
ten command exits and raw success markers agree. Complete partial files hash
`25bbd02ee9921edddd9e1a21d70db4ae6a099a256944fb82b40bf6046aa2df9f`;
complete resumed files hash
`b0335f1d69a84fb95a193bfee1007cb2a7354042c33e12b9eb2f1f03b35a3c2b`.
Final summaries agree: day101,1401 living residents,57 sites,seed42.

Reference/candidate seconds respectively: step14.151/10.689, first fresh
validation9.550/9.703, resume42.976/29.204, second fresh validation6.645/7.459,
inspection2.833/4.653. The slower validation/inspection observations are retained;
concurrent runs do not establish isolated causal speed or memory improvements.
Step peak RSS is448728/446712 KiB; resume453248/452048 KiB. Exact per-command
RSS and all raw artifact hashes remain in
`build/registry-pass-profile-release/first-partial-independent-review.json`,
SHA256 `0e91d9cdd04a5c8521256fd83aac2b4858bf0ea038b7eefc69eda85092ea1c7b`.
This is one complete partial-job component. The second partial case and all
original full pair/triple/refusal/large-reader checks remain required before
acceptance or promotion; no installed executable changes.

## Rebuildable test-cache headroom after the complete gate

After the corrected772-case/92-target gate and both release reader builds are
terminal with exit0, only this worktree's `target/debug` is removed to leave
room for full acceptance exports. The cache contains858 files,3594652591 logical
bytes; measured filesystem free space increases from23452176384 to26934923264B.
The concurrent filesystem delta is not a unique-block accounting claim.

Both earlier direct `/proc` audit attempts stop before deletion when protected
desktop processes deny inspection. The final check uses `lsof +D`, which reports
no cache users and no warnings, plus relevant Rust/compiler process inspection.
Protected authentication/accessibility process internals are not claimed read.
No current test/compiler command uses this cache. The proposal candidate's
live debug cache and all other worktrees remain untouched.

Before/after checks retain all256 source hashes, clean tracked status, full raw
gate log/result, manifest, protocol, pin, acceptance registry, normal installed
executable, reference/candidate engines and both static readers, plus every
release dependency. No raw world, checkpoint or report is deleted. The receipt
is `build/registry-pass-profile-release/debug-cache-maintenance-after-gate.json`,
SHA256 `46af789a63243d1c6917c7a491c4014f37f1635a1645eb347ef4f17b864ba79d`.
This is build-cache maintenance, not a simulation performance improvement.

## Complete partial-job component and first actual parsed reuse

Immutable milestone `build/registry-pass-profile-release/review-watcher/014/review.json`
SHA256 `8909cfc7f87b7c6d56aae756997e1bf70dfee70225a59487fc5a2e0a741d12fa`
independently verifies six complete pairs,one complete publication triple/all
three next-day reloads,all six refusals and both actual21-job partial cases.
All complete output/checkpoint/job/model/non-designated function/caller/counter
checks remain exact. The overall status remains incomplete for the rest of the
full annual/saved/large scope and independent parent dependencies.

The second partial case uses the full mature aid day365 world (1403 living,
153 sites). Both engines stop after21 jobs at pending366/stage2/zero completed
days,save,freshly validate,resume366,freshly validate and inspect. Complete
partial files match
`ee3f29cd13844856b34d8d5381ca7c500cde90df02e7ebc63fcc10a37006082a`;
resumed files match
`b36ac52e14d4a2e2af64f558a4cdee83f412f59af329e3fa195e0409154956e9`.
Both report1403 living/153 sites and the same actual food-aid policy/11 households
with transfers. Together with the original day100 case,all20 public commands
across both sides succeed. The partial component is complete,not full acceptance.

Second-case reference/candidate seconds: step466.445/584.022 (candidate slower),
first validation256.132/255.604,resume292.887/276.851,second validation214.611/
260.251 (slower),inspect12.316/20.754 (slower). Step RSS504060/502252KiB; resume
512352/512472KiB. Concurrent observations do not establish overall speed or
memory savings; all raw slower/default observations remain in the milestone.

Four completed controls demonstrate actual nonempty parsed-data reuse:

| Case | Loads and validations, each side | Reference decodes | Candidate decodes | Scoped hits | Reused records | Official invalidations |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| control-v4-seed42-off | 5323 | 5323 | 1108 | 4215 | 37624 | 43 |
| control-v4-seed42-on | 5298 | 5298 | 1099 | 4199 | 37480 | 43 |
| control-original1401-off | 7243 | 7243 | 1528 | 5715 | 668655 | 7 |
| control-seed42-scale16 | 5298 | 5298 | 1099 | 4199 | 37480 | 43 |

Every decode decrease is exactly accounted by scoped hits. Every original load
and validation still executes,all other function/caller/counter activity remains
exact,and complete saved files/checkpoints agree. These are observed mechanism
counts on these four controls,not substitutes for required active natural/full
annual cases. A separate raw-profile/snapshot-bound check is
`build/registry-pass-profile-release/first-completed-parsed-reuse-review.json`,
SHA256 `2c3f147f438254d95c7bc65c0aaac09b0318c604712c7c38481b7f273c00d260`.

Reference/candidate advances in table order:85.623/59.303s,87.025/70.247s,
1022.877/610.559s,175.042/135.025s. RSS71424/71404,73356/72804,446212/445844,
130404/131120KiB respectively (last candidate higher). These concurrent raw
measurements do not establish isolated causal time or RSS improvement. No
source/input/rule/horizon changes,installation or Done claim follows.

## Every preserved control passes the corrected parsed-data candidate

Immutable `build/registry-pass-profile-release/review-watcher/025/review.json`
SHA256 `03363dc150bce1f41f9684f4d1f96543f417d3804b329383f15076c0c73d0193`
independently verifies all16 original preserved control pairs,including legacy
formats,cooperative/v4 modes,original1401-person control and all original
seed/scale variants. Their exact name set equals the frozen protocol's first16
pairs; no actor/input/flag/horizon/cadence is reduced or substituted.

It also verifies two complete saved-world publication triples and all six
actual next-day reloads,all six refusal modes,and both actual21-job partial
cases. These18 positive scenarios cover38 profiled trials; partial commands
remain a separate component,not inflated into the positive matrix count.
Complete outputs/checkpoints/models/jobs and all non-decode functions/counters/
caller work match. Every current load/validation/records-examined check remains
active. Actual nonempty scoped use and invalidations are demonstrated on the
previously recorded controls. No validity/permission result is memoized.

The frozen independent review takes86.765s and remains incomplete for all six
normal aid years,both original1401 aid annual horizons,the active original
month,three remaining saved-world triples and full10000-person readers.
Independent506/507/509 acceptance also remains required. Raw setup/validation/
simulation/publication/teardown/RSS,including slower/default observations,are
preserved in the immutable report. This closes preserved-control compatibility,
not the whole candidate or a causal performance/survival claim. No source,
protocol,world,scope,main or installed executable changes.

## Six normal aid years complete

Immutable review-watcher snapshot033 independently verifies22 complete pairs
and four saved-world triples (12 actual next-day reloads). This includes all six
unchanged365-day normal aid runs: seeds42/43/44, each with food-work and
recovery16. Complete files/checkpoints, models, jobs, current validation work
and all non-designated function/caller/counter activity agree. A separate
source/build/input/raw-profile/full-output check records this component in
`build/registry-pass-profile-release/six-normal-aid-years-review.json`, SHA256
`258cd55ed68ea2c98e35dbbd051599db0dbae79224852eb64c9af01884a53c99`.

| Full year | Reference advance seconds | Candidate advance seconds | Reference RSS KiB | Candidate RSS KiB |
| --- | ---: | ---: | ---: | ---: |
| seed42 food-work | 168.422 | 114.036 | 77700 | 77640 |
| seed42 recovery16 | 322.525 | 285.085 | 138972 | 140400 |
| seed43 food-work | 69.766 | 69.661 | 72340 | 72180 |
| seed43 recovery16 | 215.146 | 173.377 | 127652 | 128908 |
| seed44 food-work | 114.249 | 93.902 | 80944 | 81084 |
| seed44 recovery16 | 393.439 | 403.714 | 155136 | 157252 |

The last candidate is slower and several candidate RSS observations are higher.
Every setup/parse/initial-validation/simulation/checkpoint/final-validation/
serialization/teardown observation remains in the receipt and raw reports.
Concurrent measurements do not isolate causal performance or survival benefits.
This snapshot still lacks both original1401 aid annuals, the active original
month, the final saved-world triple and complete10000-person readers. Parent
acceptance remains required. No runtime, protocol, input, installation or Done
change follows from this component closure.

## All saved-world triples and actual reloads complete

The original triple producer exits successfully. Immutable review-watcher
snapshot034 now verifies all five saved-world triples and15 actual next-day
reloads: legacy1000, original mature/opening and aid mature/opening. Together
with22 complete pairs,27 positive scenarios/59 profiled trials are reviewed.
Snapshot review SHA256:
`eb73788e0c8e848a539354134b560c912ba9ee40f59297dce9592c59c84346eb`.

An additional complete source/build/input/profile/checkpoint/final-file/reload
check passes in
`build/registry-pass-profile-release/all-five-saved-triples-independent-review.json`,
SHA256 `a39033bfff319f23302731a154d6044f2a20c175b39c1c6b9919a5021737a071`.
It freshly streams all actual complete files, verifies all15 successful
advance/fresh-validation/inspection reload command sequences, and rechecks
models/jobs/current validation counts and every non-designated function/caller/
counter. Terminal publication alone omits its declared final validation;
checkpoint validation and independent copied-output identity remain required.

For the final aid-opening saved world, reference/candidate-off/candidate-on
advance seconds are314.317/344.126/505.985; both candidate observations are
slower. RSS is607640/607380/606480KiB. Registry decodes fall167 to7 on both
candidate modes, while every other original function/caller/counter agrees.
Actual next-day resume seconds are295.895/265.452/238.939; fresh validations
257.941/231.412/225.639 and inspections12.927/8.610/8.830. All stage and reload
costs, including slower observations, remain in the receipt and raw reports.
Concurrent costs do not establish causal overall speed or memory improvements.

Both original1401-person aid annual horizons, the active original month,
full10000-person readers and parent acceptance remain outstanding. This closes
the publication/reload component only. No runtime, scope, main or installed
executable change, whole-candidate acceptance or Done claim follows.

## Original mature annual independently reviewed

Immutable snapshot035 includes the complete original mature annual: 1401 living
residents at day100, 265 actual simulated days through day365, unchanged
household/recovery16/food-aid flags and checkpoints at days200,300,365. Its
reference and candidate complete files agree at SHA256
`5ba1de4d870b302e5ddd7eb0f56bf6688784569a4712c289508881c8f99fb916`
(160965069 bytes), ending with1403 living residents and153 sites.

A further raw-evidence review passes in
`build/registry-pass-profile-release/original1401-mature-annual-independent-review.json`,
SHA256 `72aa080b89a1d952f7ce55a99ebbcbee03e7b381c1936b1e0c22f053d6231a5a`.
It freshly binds input/source/build/profile/output/checkpoint identities and
compares every whole-profile field, including unknown fields, after only
declared clocks/build identity/four scoped-data counters and registry decode
function/caller counts. Decode counts fall49399 to9138, exactly40261 scoped
hits, with4710537 reused records and142 invalidations. Each decode caller count
is independently checked for nonincrease; all other activity is unchanged.
World files are streamed for hashing; only bounded derived reports are parsed.

Reference/candidate advance times are7234.385/4326.414s and RSS734060/733476KiB.
Candidate setup is slower,5.853/6.685s, as are initialization,.454/.735s,
initial validation,2.928/3.558s, and serialization,9.839/10.886s. Raw costs remain
retained; concurrent historical measurements do not prove causal speed gains.
The additional read-only review command succeeds in8.396s without rerunning
the world. Snapshot035 now covers23 pairs and five triples; original opening
annual, active month, full10000-person readers and parent dependencies remain
required. Main and the installed executable remain unchanged.

## Complete acceptance and first adoption

The independent recovered full review passes25 paired scenarios and five
publication triples:30 scenarios,65 profiled trials and15 actual next-day
reloads, six refusal modes, two actual21-job partial saves/resumes and both
full10000-resident cold/repeated native-reader probes. All original actors,
inputs, rules, flags, horizons and checkpoint cadence remain unchanged.
Every required active case proves actual parsed-record reuse, official
invalidation and strict decode reduction without reducing other semantic work.
The full reader probes do not establish a simulated10000-resident year.

All eight fresh final reviews pass, including the complete registry/proposal/
typed matrices, typed refusal/partial/allocation/large components and retained
parsed-copy accounting. Their combined receipt is
`build/validation-final-audit-20261125/result.json`, SHA256
`c8a949ed2695388129a217b6f140708d8b87f651c9db3c8b3cd27480857b94bf`.
The fresh registry full review SHA256 is
`60729d04e9b5d7dbc79bb312612ea58b1342372dce169bcd464ad3357afbb3a7`.
Original failed reviews/sources and every raw world/checkpoint/log remain
preserved. Separate strict whole-profile annual reviews also retain unknown
fields, with only declared clocks/build/data counters and decode calls omitted.

The complete opening annual matches world hash`2f30fe22…abb3e5` and all
day100/200/300/365 checkpoints. Decodes76251→12180 correspond to64071 scoped
hits,6633641 reused records and761 invalidations. Reference/candidate advance
is10676.955/4806.542s, with higher candidate RSS780900/783396KiB. The final
original month matches`fbe57fc3…06205d`: decodes7090→1455,5635 hits and17
invalidations; advance366.961/247.639s and RSS606488/607600KiB, also higher.
All setup/validation/publication/teardown and slower observations remain in
the reports. These historical concurrent measurements are not causal speed or
net memory claims; the extra retained book scales with actual stored evidence.

First adoption fast-forwards main to the reviewed branch, preserves the previous
`8bc9d25b` executable, and installs the exact normal release`ca05eb4d`
(core fingerprint`fa037587`). The complete256-file gate manifest matches main
after promotion. Installed capabilities and an actual inspection of the original
day0/1401-living-resident input match the pinned reference. Receipt
`build/validation-adoption-20261125/registry/receipt.json` has SHA256
`b68263037b4666545fd5328cf7cee6214c646911630526fa10ce5ec5338d4122`.
No model/default/schema/RNG change, new simulation run, push or history rewrite
occurs during adoption. Later accepted descendants retain this implementation.

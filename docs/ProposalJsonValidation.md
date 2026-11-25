# Expected proposal JSON during founding validation

Implemented under Teros card511 and accepted on main after510 acceptance.
Only the immutable expected JSON representation is reused; actual receipt
equality and every original semantic/current-world validator still execute.

The corrected complete gate passes776 tests across92 targets in2882.922s,
zero failed/ignored/measured/filtered. The first775-pass/one-failure profiling
contract epoch,257-file archive and failed CLI outputs remain preserved.
The final acceptance and adoption record below supersedes intermediate
pending-status notes. Original source/engines/inputs/protocols remain frozen.

The measured remaining static registry path allocates885023200 gross requested
bytes per100 full checks of the original day365105-record book. Source-bound
component observations and limitations are in docs/FrontierRegistryPass.md and
the sibling integration worktree's build/registry-validation-breakdown/. Child
checks overlap and cannot be added into a timing/allocation partition.

`proposal_json::Expected` borrows one immutable typed Proposal and lazily builds
its full serde_json Value. Each receipt comparison still performs full Value
equality. Only the expected representation is shared through Agreement, Registry
opening/ending proofs, camp/supply, construction replay and foundation checks.
Every original validator,day bound,ballot,arithmetic,stock/labor/ownership check
still executes. Public validation entrypoints create fresh contexts; separate
passes such as derived commitment rebuilding keep their own fresh context.

The context holds a real immutable borrow, not a world-address table or supplied
proof. All Proposal fields currently have ordinary immutable borrowed semantics;
a future interior-mutable/custom-serializer field requires reviewing this rule.
Reference identity only chooses expected data for that same borrowed object. A
foreign/equal-valued proposal always serializes its own expected value freshly.
No receipt,validity,permission,current-world result or previous day is cached.
Unknown fields,numeric types,array order and every actual field remain part of
exact full JSON equality. Contexts end with their stack invocation and cannot
survive public calls,jobs,save/reload or user callbacks.

Profiling adds only lazy `cofounding.proposal_json.*` data diagnostics:
comparisons,constructions,reuses and foreign constructions. Disabled profiling
reads no clocks or allocated counter rows. These counters must not be mistaken
for skipped semantic validators. Tests must verify positive reuse and unchanged
original activity; release acceptance must keep every non-diagnostic function,
caller,counter,job,model,decision,complete file/checkpoint and refusal identical.

The first focused run passes10 unique cases (four new exact-data/receipt cases
plus510's six parsed-pass cases,including the actual natural H1/R16/aid whole
ordinary/native/partial month). Execution is189.11s; invocation including fresh
compilation is474.985506s. Original source/log/results remain under
`build/proposal-json-tests/first-source/` and the original focused filenames.

Two over-wide private Agreement helper visibilities were narrowed and an unused
private deposit wrapper removed. The final source's four new cases pass in0.05s
execution (192.87s including compilation),zero failures/ignored; only the
pre-existing leadership unused-mut warning remains. These four overlap the ten,
not additional unique cases. The six older-source cases are rerun by the final
integrated gate before any acceptance claim. Source hashes match the frozen257
file manifest
`eb8fe11baf02cfe45135a5cb3726135d166877af13a491e8c8a396a082980fa8`.
Own complete all-target gate and normal locked prebuild are live against that
source; full release comparisons remain required and are not yet accepted.

Required next checks include exact original-vs-candidate static allocation on
full original day100/day365 books, bounded expected-data retention, full targeted
and integrated gate, normal release and the complete inherited matched scope.
Both full1401-person annual horizons,active month,saved-world publication/reload,
refusals,partial jobs and full10000-person reader inputs remain required. Retain
all setup/validation/simulation/publication/teardown/RSS/slower/default results.
No installation,universal speed/memory claim,rule/horizon changes or pushes.


## Prepared full matched release tooling

The unlaunched scripts under `build/proposal-json-release/` preserve every parent
scenario:25 pairs including both complete1401 annual horizons and active month,
five publication triples/15actual next-day reloads,six refusals,two actual partial
CLI saves and full10000-person cold/repeated readers. Preparation now waits for
the corrected parent's `registry-pass-profile-release` pin and complete gate.
It verifies source/protocol/tool identities and copies an executable reference.
Own source pin/execution cannot bypass the corrected final gate/build either.
These scripts are prepared,not a frozen/completed acceptance contract yet.

The allocation reader first passes known allocation/realloc/free/Rc accounting,
then executes full public current registry/resource checks once and100 complete
static checks with function profiling disabled. A separate one-call trace counts
actual expected-data comparisons/constructions/reuses without polluting allocation
measurements. Each proposal's full expected JSON is also measured/dropped,including
the maximum retained requested heap across all actual proposals. Full input,typed
book and native-owner digests remain exact. Live requested layouts account old
successful realloc sizes; allocator overhead/transient overlap and engine-wide
memory remain outside this diagnostic.

Both readers compile from one source against their exact source-bound libraries;
compile-time metadata binds the correct side's registry source,not the candidate
file for both. The helper's metadata/type preflight passes0.807s against the
completed parent normal-release library. It does not execute a model or establish
allocation benefit. Runtime reader builds wait for the proper pins. Independent
review requires actual default-mode allocation count/byte reduction on the full
original day100/day365 books,empty opening control,unchanged complete digests and
all original activity. Full acceptance re-executes that deterministic verifier
against raw files rather than trusting its saved status flag.

Normal locked prebuild of the originalc79207e source passes1324.432s against
inventoryeb8fe11b...; current full gate remains active. The original parent failure,
complete256-file source and failed CLI data are preserved; only its profiling
contract changed,with two targeted cases and unchanged executable bytes verified.
All other annual/census engines remain unchanged and running. No code/runtime
installation,source-rule change,smaller input/horizon or performance claim.


## Candidate-only diagnostic preflight

The actual c79207e release library completes a read-only probe on the full original
completed opening day365 world (105 registry entries). This checks the helper and
candidate operation before the pinned-parent comparison; it is not release
acceptance or evidence of a relative allocation/speed/memory improvement.

With function profiling disabled,100 complete static Registry::valid calls request
281406600 gross bytes in2593300 allocations and375000 successful reallocations.
Deallocated263124200B plus replaced old realloc layouts18282400B exactly reconcile
those requests; final live requested layouts are zero. Peak requested temporary
layouts after allocator operations are162283B. Those counts exclude pre-existing
world/book data,allocator overhead and transient realloc overlap.

A separate instrumented single static check records1106 expected-data comparisons,
106 constructions and1000 reuses,zero foreign constructions,with balanced complete
caller accounting. Every one of the105 proposal representations is separately
constructed/measured/dropped; the maximum requested heap for one expected JSON is
7519B plus32B inline Value (manager/allocator overhead excluded). This is a bound
observed across this input's proposals,not a fixed ceiling for other worlds.

Known96-byte retained allocation/realloc/free/Rc calibration passes. Actual full
owner and typed registry digests match both before/after and the prior source-bound
read-only input observations: owner
`1add79218fa71c66ad4532efac78b22324ce926d96a319a3a9e7f443168bbf41`,
book `d055d8ddf8ae61150b8b080e04e6ce2bd573e21e2ed1f41f9ec14d3cf4fea461`.
No simulation day or current-world resource check is substituted: the public
current loader runs outside the static allocation window.

`build/proposal-allocation-preflight/` preserves source runner,static binary,
complete report,time/logs and independent review. Reader compile72.245s,
whole probe36.088s,measured static loop1.934s and whole helper RSS491504KiB include
diagnostic/concurrent-load effects; they are not engine costs or causal results.
Review SHA256 is
`d079a90964d3d33dc9ac7fc18ba4c7cf76fefc429d6b1fc040aa38944d33e2db`;
helper source is
`86c7c1bb2e1ade79b15c7268eec115ed63c6570a5920a60c9a216ddd583bfc8f`,
binary `4412aff2d27043aa834ccd5e05028e23b91a0685b3534e1704acacd500e50c99`.
All library/source/input/build/inventory identities match. The actual library
reports128 source inputs/corea37e21ed. No runtime source or live gate changes.

## Additional checkpoint headroom

To retain full pending matrices after free space fell to roughly17GiB,removed
only two old completed debug caches (food-topology and guest-housing). Both old
gates are completed without failures/ignored cases,trees clean,original recorded
source hashes unchanged,and no process/compiler/debug executable uses them.
Tracked source,gate/release/static artifacts match before/after. Live caches,
raw build evidence/worlds/checkpoints,release dependencies and foreign worktrees
remain intact. Removed8685 files totaling12199666023 logical bytes; logical file
sizes are not a unique-block/net-space claim. Observed free space is roughly27GiB.
Root `build/older-large-debug-cache-maintenance-20261124.json` SHA256 is
`13bcf093f964c63e8330353501312cddcb3643c62eefe6215447afd428de4da3`.
Installedc4fcbe14 remains unchanged; no input/horizon reduction or run restart.


## Corrected proposal telemetry test epoch

The first complete all-target gate finishes775 passed,one failed,zero ignored
across92 targets in3124.623s. The sole failing test is the inherited assumption
that every registry load decodes. Actual load29,decode16,hits13,validate29 and
complete measured/unmeasured files agree; the original first-run source and five
failed CLI files remain under `build/proposal-json-profile-tests/` in
`original-source/` and `original-failure/`. All old gate/build/probe handles were
terminal before any test change. Failure receipt SHA256 is
`ceb4e49ee6ac160e1c04391667cd4a739a4b803331691fe2612300cbbdaad213`.

Only `tests/function_profiling.rs` changes,using the already verified parent
contract: each read validates,decode+hits==load,positive fresh decode/nonempty
reuse/stores and exact complete caller accounting. Existing disabled-profiling,
models,input/full-state/fresh-validation checks remain. Both profiling cases
pass5.65s execution/9.272s including compilation. Normal locked release cache
verification passes0.436s with exactly unchanged executable bytes; runtime
src/data/Cargo/build inputs and all preflight libraries/helper remain identical.
The preflight's original inventory is verified against its preserved source
archive,not silently treated as the current test epoch. Binding receipt is
`test-epoch-preflight-binding.json`,SHA256
2eabaf668740cee42fa91bddd13931fe1785d1e900e6fffbfcf6dda36160c307.

Corrected257-file manifest SHA256 is
`f4300dfe61048fc9c2da50c985a3d7285930eec3f77ffa4cbb697762f456752c`.
Fresh full gate/build artifacts use `build/proposal-json-profile-tests/` and
`build/proposal-json-profile-release/`. The complete all-target gate reruns all
original cases; targeted success is not full acceptance. The complete inherited
release/profiling/allocation scope remains unchanged and parent-gated. No old
failed result/source/protocol overwrite,actor/day/rule change or installation.


Corrected-epoch preparation,pin,all paired/publication/refusal/partial/large
controllers,the separate matched allocation worker and read-only milestone review
are now live. Preparation waits for the corrected parent pin; pinning also waits
for this complete corrected gate/build. Actual execution waits for that own pin.
The prepared contract keeps every inherited scope object and allows only new
expected-JSON DATA counters; all existing functions/callers/counters remain exact.
Default-mode allocation and separate instrumented reuse/retention verification
are included and independently rechecked against raw files at full review.
Source/protocol hashing occurs only after parent preparation succeeds; the
contract is not yet frozen or accepted while that prerequisite remains pending.

## Corrected parent pin and inherited release contract

The corrected510 parent pin is
`9c2c379ede0b46520e04d6b4630343fdbb0b604ce2e05f9bf8bcd77c0fd9825d`.
Its unchanged runtime executable is ca05eb4d, core source fa037587 (127 inputs).
Independent review checks all256 source inventory files, exact engine/reference
and reader bytes, full-gate/protocol bindings, and all seven critical harness
files. Normal locked verification takes0.212s; the two reader builds take
175.055s and177.205s. These are build observations, not engine improvements.

The child preparation completes against that exact pin. Its frozen protocol is
`cfa835ba147df59f1eade42a838e759e933a478e5b6f763e7b739e15275fe90d`;
its ten-file acceptance registry is
`2057503be079b98883e1de5b766d52cd9cc0a32dd086a5de7d1c67c9f54c1c4b`.
All ten critical files are checked. Pairs, triples, positive-case/trial/reload
counts and refusal definitions equal the parent's complete scope, including
both original full annual horizons. The independent provenance/scope receipt
is `build/proposal-json-profile-release/parent-pin-independent-review.json`,
SHA256 `07faf58260e13fed4764a29201a6e1a3159956b5b48c8d92b1c9fd17f5682cc1`.
This proves preparation and provenance only. Own full gate, own release pin,
matched allocations, complete execution and all parent acceptance remain
required before promotion. Main and installed executable remain unchanged.

## Complete corrected proposal gate

Profile `frontier-proposal-profile-contract-all-targets` finishes776 passed,
zero failed/ignored/measured/filtered across92 targets (90 nonempty), with the
complete locked single-thread command and2882.921753s elapsed. Independent
reparsing reconciles every raw target/status/count/time with the gate result,
verifies the exact257-file current inventory, all257 archived original files,
and the sole test-contract difference. Existing focused cases overlap this
gate and are not additional distinct tests. All ten frozen release-harness
files retain their hashes.

Raw log SHA256:
`402cf6ed0c65946ade928e9190f97279d12da679fa5c470281ffee700a912c85`.
Gate result SHA256:
`7e0d7c2b2541e8f96913cfb7af76fb43c9d3e55efecf967d092b627f00d7c01b`.
Independent review `build/proposal-json-profile-tests/gate-independent-review.json`:
`d3c68ae61872fbe9a063da6766917cf384512f71c77971cf5c481c8807879c0c`.
The corrected inventory remains f4300dfe and the normal release executable
remains e3e949ca. The original failed gate/logs/archive remain intact.

Normal locked release verification passes0.403458s; the four source-bound
readers then compile. This gate establishes integrated correctness coverage,
not full acceptance, allocation benefit or causal speed/memory improvement.
Own release pin, matched complete allocation cases, all inherited full annual/
publication/reload/refusal/partial/large scopes and parent dependencies remain
required before adoption. Main and installed executable remain unchanged.

## Source-bound release pin and matched allocation evidence

The completed own release pin is
`40454beb92f8736ec8ecf61cf8eaa8e845e940c0bb52fa3c704f5d3fe8c5cbec`.
Reference/candidate engines remain ca05eb4d/e3e949ca. All257 source files, own
full-gate binding, ten critical harness files, both cold readers and both
allocation readers match their pins. Each allocation reader links its own
side's four release libraries and records its own registry source hash. All
inherited pair/triple/refusal/partial/large scopes equal the parent's complete
scope. Independent pin review is
`build/proposal-json-profile-release/release-pin-independent-review.json`,
SHA256 `3b347b8686e757b3eea52e5c0d8ddeb525f72425ac1775cd7165523ba37d95ab`.

Cold reader compilation takes260.020/248.091s, allocation readers68.984/70.297s,
reference/candidate respectively. These are build observations. Matched
measurements execute only after the completed pin; no candidate-only preflight
is substituted for the actual pinned-parent comparison.

Each static loop performs100 full `Registry::valid` checks with profiling
disabled. The same complete naturally generated books and native owners are
used on both sides, with current public loader/resource checks outside the
allocation window. All input/full-owner/typed-book digests match and remain
unchanged. Known96B allocation/reallocation/free/Rc calibration passes; final
requested live layout bytes are zero in all six trials.

| Full book | Records | Allocation calls reference → candidate | Gross requested bytes reference → candidate | Peak temporary requested bytes reference → candidate |
| --- | ---: | ---: | ---: | ---: |
| Original mature day100 | 117 | 7042100 → 2615800 | 712636500 → 292167300 | 129974 → 130648 |
| Original opening day0 | 0 | 0 → 0 | 0 → 0 | 0 → 0 |
| Completed opening day365 | 105 | 8962200 → 2593300 | 885023200 → 281406600 | 155317 → 162283 |

Non-reallocation call counts reduce62.85%/71.06% and gross requested bytes
reduce59.00%/68.20% for the two nonempty books. Reallocations remain462300 for
day100 and375000 for day365 on both sides. These are repeated requested
allocations, not retained memory or engine RSS. Peak temporary requested bytes
increase slightly and are retained in the evidence.

A separate one-call trace keeps all original functions/callers/counters exact.
Day100 records843 expected-data comparisons=134 constructions+709 reuses;
day365 records1106=106+1000. Both have zero foreign constructions. Empty control
has zero comparisons/constructions/reuses. Complete expected JSON values are
measured/dropped for every actual proposal: maximum retained requested heap
7571B(day100)/7519B(day365),plus32 inlineValue bytes. This is the measured
input-specific bound, not a global ceiling or an allocator-overhead estimate.

Whole diagnostic helper seconds reference/candidate: day10018.238/12.311,
day03.185/2.427,day36550.286/54.949. The day365 candidate is slower overall
despite its lower static-loop allocation requests. Static-loop seconds are
5.464/2.698 and5.589/3.270 for nonempty books, with atomic measurement overhead
and concurrent host load. Helper peak RSS KiB is299648/299828,111120/111108,
491888/491736 respectively. None of these establishes causal engine speed or
overall memory savings; nested timings must not be summed.

The frozen verifier independently checks all raw reports, source/library/engine
identities, full digests, calibration, realloc accounting, actual positive
reuse and exact original activity. Its deterministic replay repeats raw checks
and exactly reproduces the report without advancing model days.
Allocation review SHA256:
`2d4dcae9611a0d2762651459aa06b1e80a9acc782f33687cc372093a88053ad1`.
Completed controller SHA256:
`5b3cd80d8d896ec8571ff283175d82eaa01a5d733328af88e959b4826bf168bc`.
Replay receipt `build/proposal-json-profile-release/allocation-independent-replay.json`:
`ccddfd16e792f09b46954be5b7c253699b616dc7ba6d011ff68344450c47a7b6`.

All original25pairs/five triples/15reloads/six refusals/two partial jobs/full
10000-person readers and all parent dependencies still require complete
acceptance. Matched allocation proof does not replace full annual simulation
or current-world checks. Main and installed executable remain unchanged.

## First complete execution control proves actual expected-data reuse

Immutable `build/proposal-json-profile-release/review-watcher/010/review.json`
SHA256 `c363325cb8ebc4083b9b2c2fedb529a2f66068971a0071de1132ea625b93e729`
independently verifies three complete pairs and the first saved-world
publication triple/all three actual next-day reloads,plus all six refusals.
Both refusal inputs retain byte-identical errors,exit1,preserved output
sentinels and no checkpoint publication in all three modes. Overall acceptance
remains incomplete; allocations are also reverified from their raw evidence.

The completed `control-v4-seed42-off` is the original full365-day seed42
control,with unchanged input,flags,horizon and expected complete output
`8430c6ac4481bd36bc301522fda2db0d180a724e13add42a73e6dbdda801c920`.
It records288898 exact expected-data comparisons=55899 constructions+232999
reuses,zero foreign constructions. All original function counts,caller edges,
counters (including parsed-registry activity),models and stage-job counts
match the parent exactly; only the declared expected-data diagnostics differ.
Actual complete output bytes agree with both the parent and original expected
hash. This proves use during real execution,independently of static allocation
probes. It does not replace required H1/R16/aid/original1401-year acceptance.

A separate raw profile/output/controller/source257-file/engine-bound check is
`build/proposal-json-profile-release/first-execution-proposal-reuse-review.json`,
SHA256 `6ba9a2b6b79072e181bd12008c97d97acc17cce6eb0aaa1692e7a25dd946a00d`.

Reference/candidate advance seconds/RSS KiB: legacy1000control148.160/115.985
and406464/406676 (candidate higher); cooperativecontrol5.416/4.239 and65020/
65088 (higher); full365v4control66.119/55.434 and71524/71496. The saved legacy
reference/off/on triple takes57.335/47.820/36.448s with395736/394988/395164KiB.
Full saved outputfe5e6a48 and actual resumed output2ade0afc match across all
three modes. Complete checkpoint/inode/copy-receipt/validation checks remain
in the immutable report. All raw costs,including slower individual phases and
higher/default RSS,are retained; concurrent observations do not establish
isolated causal engine speed,memory or survival benefits. No installation or
Done claim follows; full remaining scope and all parent dependencies apply.

## Completed debug-cache cleanup for full export headroom

After own776-case/92-target gate and all four pinned reader builds finish with
exit0,only this worktree's rebuildable `target/debug` is removed.858 files total
3596342193 logical bytes; measured free space increases19920113664->23362621440B
while acceptance continues. This concurrent filesystem delta is not a unique
block-accounting claim. `lsof +D` reports no users and no warnings; relevant
Rust/compiler processes show no debug use. Protected desktop process internals
are not claimed inspected.

Before/after hashes retain all257 source files,clean tracked status,raw full-gate
log/result/independent review,manifest,protocol,pin,all ten harness files,actual
allocation review/replay/controller,installed/reference/candidate engines and
all four source-bound readers/sources. Every own release dependency and both
allocation readers' side-specific registry source/library files also remain
exact. No source,raw world,checkpoint,log,report,release dependency or foreign
worktree is deleted.

Receipt `build/proposal-json-profile-release/debug-cache-maintenance-after-gate.json`
has SHA256 `fe1cf764711365acde61afa2bf4024a2292c64b0d4f777a295acbd6f6a9a7f99`.
This provides disk headroom for unchanged full acceptance runs; it is not a
simulation performance result or adoption claim.

## Read-only main promotion preview

A point-in-time merge preview compares main9598164 and candidate083f23a.
The candidate already contains that main commit as an ancestor,so its eventual
promotion can be a fast-forward if current tips and complete acceptance still
qualify. `git merge-tree` reports no conflict and produces only an unreferenced
tree object; no ref,worktree,index or installed executable changes.

All257 source/data/test/example/Cargo/build files in the preview tree exactly
match the frozen f4300dfe manifest and776-case/92-target passing gate. This is
byte-level source provenance,not replacement acceptance or permission to skip
remaining whole-world comparisons/parent dependencies. Candidate/main tips and
source must be checked again before any actual adoption.

Receipt `build/proposal-json-profile-release/main-merge-preview-source-review.json`
has SHA256 `468ad46382725fcee5e2f30259c4b650adb9d37dee6c990d57654d8373b1317a`,
preview treec9d8db7d,exact candidate083f23ab6dbbd643920b7c1b67ff595079660085.
Later documentation commits do not retrospectively change that recorded tip.
Main remains9598164 and installed executablec4fcbe14. No adoption claim follows.

## Original1401-person preserved control

Immutable milestone `build/proposal-json-profile-release/review-watcher/012/review.json`
SHA256 `fe39f3daa3cbefa7e01de7fd219847ffb1c24c166889b761c4a014e88e2f02cd`
verifies five complete pairs,one full saved triple/all three reloads,six refusals
and matched allocations. Overall acceptance remains incomplete.

The completed `control-original1401-off` retains the entire original1401-person
day100 input and30-day horizon,with no added activation flags. Both engines
end day130 and match original expected complete output
`79a27b96e40d7ad2d9f8b92ebc87dc1f32cd000291eddd6384d1ac63f2fb19a5`.
All original function/caller/counter activity (including parsed registry and
native history),models and stage jobs remain exact. Actual expected-data
comparisons6472593=1102937 constructions+5369656 reuses; foreign constructions0.
This demonstrates use at the full original actor count,not a reduced actor
fixture. It does not replace the separate H1/R16/aid active month or original
full annual/large requirements.

The raw profile/input/output/controller/source257-file/engine check is
`build/proposal-json-profile-release/original1401-control-execution-review.json`,
SHA256 `48c0bdad94cec4c57ffb17be5db9fa8c87f005517b582a2441394a5a35d570d4`.

Reference/candidate advance508.573/427.905s and RSS446120/446188KiB are single
concurrent observations,not isolated causal speed/memory claims. Preserve slower
final validation3.190/4.564s,teardown0.442/0.459 and initialization0.000059/
0.000062. Other costs remain in the same raw reports: setup7.152/6.700,read
2.886/2.798,simulation493.930/412.572,serialization3.726/3.385s. There are no
checkpoints in this unchanged control. Nested costs overlap; do not sum them.
All remaining original scopes and parent dependencies still gate promotion.
No runtime/source/input/rule/horizon change,installation or Done claim follows.

## Both actual CLI partial-job continuations complete

Both original public CLI partial cases independently pass: the complete original
1401-person day100 world and completed1403-person aid day365 world. Reference
and candidate each execute21 jobs,stop at stage2 with zero completed days and
pending next day,save,freshly validate,resume one actual day,freshly validate
and inspect. All20 commands exit0 and every raw success marker/time exit agrees.
Complete source257-file inventory,pin,engines and all ten critical harness
files match. Python hashes full world bytes but never parses world JSON.

Day100 partial files match25bbd02ee9921edddd9e1a21d70db4ae6a099a256944fb82b40bf6046aa2df9f;
actual day101 resumed files match
`b0335f1d69a84fb95a193bfee1007cb2a7354042c33e12b9eb2f1f03b35a3c2b`.
Both retain1401 living/57 sites. Day365 partial files match
`ee3f29cd13844856b34d8d5381ca7c500cde90df02e7ebc63fcc10a37006082a`;
actual day366 resumed files match
`b36ac52e14d4a2e2af64f558a4cdee83f412f59af329e3fa195e0409154956e9`.
Both retain1403 living/153 sites,the exact aid policy and11 households with
transfers. All old native-owned history remains in the exact complete files.

| Case/side | Step s | Fresh partial validation s | Resume s | Fresh resumed validation s | Inspect s | Step RSS KiB | Resume RSS KiB |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| day100 reference | 16.203 | 8.399 | 38.087 | 8.108 | 4.790 | 448700 | 452856 |
| day100 candidate | 23.241 | 8.600 | 34.032 | 11.312 | 5.431 | 446320 | 452728 |
| aid365 reference | 464.634 | 220.987 | 253.051 | 255.303 | 17.474 | 502228 | 512308 |
| aid365 candidate | 465.010 | 228.514 | 281.014 | 232.997 | 16.955 | 502164 | 512184 |

Several candidate commands are slower. Full per-command RSS,raw artifact hashes
and all default observations remain in the independent receipt; for example,
aid resumed-validation RSS increases501728->501808KiB and inspection349452->
349848KiB. Lower static requested allocations do not establish an overall
engine speed or memory benefit from these concurrent observations.

Completed controller SHA256:
`93de395270ee392fdb38f92d0582c74212db8f6c3c09402fef47054ab4c23cb9`.
Independent receipt `build/proposal-json-profile-release/complete-partial-jobs-independent-review.json`:
`ef4646fdbb36bf4a3ca7c01d993a83205fdd8272d340f8d5a62d602980502ec7`.
This closes the complete two-case partial component only; all full matched
annual/publication/reload/refusal/large scopes and parent dependencies remain
required for adoption. No source/input/rule/actor/horizon change or installation.

## Read-only remaining string-list construction diagnostic

Card435 follow-up measures actual stored consent worker/member arrays,
construction builder IDs and foundation founder/household IDs on the same full
day0/day100/day365 books,without changing the frozen runtime or any running
comparison. A standalone Rust helper links the pinned C79207e release library,
executes the current full public registry/resource checks and100 unchanged
static checks,and separately measures a flat100-repeat pass over those fields.
Borrowed projection Vecs are built outside both comparison windows. This is
not the nested multiplicity of `Registry::valid` and is not a partition or
subtraction from its remaining allocation.

| Input | Records | Actual stored-field pairs | Comparisons per mode | Fresh JSON allocation calls | Fresh requested bytes | Borrowed comparison allocation calls/bytes |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Original mature day100 | 117 | 520 | 52000 | 156500 | 5388600 | 0/0 |
| Original opening day0 | 0 | 0 | 0 | 0 | 0 | 0/0 |
| Completed opening day365 | 105 | 618 | 61800 | 194300 | 6819600 | 0/0 |

The pure diagnostic comparison requires exact array length and ordered string
equality. Numeric/bool/null/object/nonarray values,missing/extra/reordered
elements,duplicates,empty strings and Unicode fixtures agree with fresh
`json!(expected)` equality. Day100/day365 exercise11015/13073 oracle comparisons;
the empty-book control has95 fixture comparisons. These are not independent
regression test counts. No runtime validator calls this prototype.

Known96B allocation/reallocation/free/Rc calibration passes. All measured
comparison loops finish with zero live requested layouts. Whole owner,typed
book,input,source257-file inventory,library/build/registry identity and exact
original static-loop functions/callers/counters/allocation counts match the
previous candidate baseline. Nonempty full-static100-check costs remain
2615800allocations/292167300B and2593300/281406600B respectively. The flat
projection measurements cannot be summed with or subtracted from those costs.

Diagnostic helper compiles68.557s; whole read-only probes9.033/1.261/31.433s
and RSS300056/111324/491948KiB for day100/day0/day365. Flat fresh/borrowed
comparison seconds0.023579/0.002994 and0.029771/0.004043 are instrumented
micro-observations,not causal engine speed or memory estimates. Original
preflight fails on missing source-binding environment/wrong serde path; its
error record is preserved. Corrected linkage comes directly from the frozen
pin and metadata/type preflight passes0.673s. No model process is restarted.

Artifacts are `build/remaining-string-list-allocation/`. Protocol SHA256
`ec01fbd4803b7d4eab5d371a55ccdddac2eacd255b596faa83e3c38d393ad610`;
helper source92efc447/binary4c639d0b. Independent raw review SHA256
`81388323d9a3baec2fb7facc6af135be9f91e55be70b907b17bd7dcffbba4c04`.
Actual nested-site cost and full acceptance are required before any integration
decision. No runtime/source/model/actor/day/RNG/policy/horizon change,
installation or new acceptance claim follows.

## Six normal aid years complete

Immutable review-watcher snapshot031 independently verifies22 complete pairs
and three saved-world triples (nine actual next-day reloads). All six normal
aid years retain their original365-day horizons, seeds42/43/44 and food-work/
recovery16 flags. Complete files/checkpoints, models, jobs, validation and every
original function/caller/counter agree; only declared proposal-data diagnostics
are added. Separate source/build/input/raw-profile/full-output verification is
`build/proposal-json-profile-release/six-normal-aid-years-review.json`, SHA256
`48afbb95c6391980b9259973a1d99a06d63e1885b5588c3e93fd5fd18fa4f3e3`.

| Full year | Reference advance seconds | Candidate advance seconds | Reference RSS KiB | Candidate RSS KiB |
| --- | ---: | ---: | ---: | ---: |
| seed42 food-work | 91.231 | 109.943 | 77928 | 78012 |
| seed42 recovery16 | 284.179 | 335.402 | 140636 | 140620 |
| seed43 food-work | 90.614 | 83.604 | 72208 | 72328 |
| seed43 recovery16 | 177.107 | 144.637 | 129080 | 129132 |
| seed44 food-work | 86.962 | 79.706 | 81160 | 81440 |
| seed44 recovery16 | 275.764 | 255.188 | 156888 | 157152 |

Both seed42 candidate advances are slower; five candidate RSS observations are
higher. All raw default/setup/parse/validation/simulation/checkpoint/publication/
teardown observations are retained. These concurrent measurements do not
establish causal overall speed, memory or survival improvement. Both original
1401-person annuals, the active original month, two saved-world triples,
complete10000-person readers and parent acceptance remain outstanding in this
snapshot. This closes one evidence component only; no installation or Done
claim follows.

## All five saved-world triples and15 actual reloads complete

Immutable review-watcher snapshot033 independently verifies all five original
saved-world triples and15 actual next-day reloads. Together with22 paired
scenarios,27 positive scenarios/59 profiled trials are reviewed. Snapshot SHA256:
`47a6cda1bc49ed6536093b4572554c81abf6e62443fe362831adaae8ffceffe3`.
An additional fresh full source/build/input/profile/output/checkpoint/reload
review passes in
`build/proposal-json-profile-release/all-five-saved-triples-independent-review.json`,
SHA256 `a62a933d60cdb47ffee152b2915784570b81d647d1c7b8dd9058c518cf74a949`.

Every original semantic/decode/function/caller/counter and current validation
check agrees. Only declared expected-proposal-data diagnostics are added, plus
the original terminal-on final-validation omission. All15 reloads actually
execute advance/fresh-validation/inspection, preserving complete resumed files.
Final aid-opening saved-world activity on each candidate mode records185342
comparisons=17994 constructions+167348 reuses, zero foreign constructions.

Reference/off/on advances are363.503/306.624/241.961s; RSS606980/607448/
607384KiB is higher on both candidates. Actual next-day resumes209.323/194.446/
227.621s and fresh validations195.024/194.164/212.697s retain the slower on
observations. Inspections7.326/8.880/9.222s are slower on both candidates. All
stage/RSS/raw observations remain in the receipt. Concurrent costs do not
establish causal overall speed or memory improvements.

Both original1401-person aid annual horizons, the active original month,
complete10000-person readers and parent acceptance remain outstanding. This
closes the saved-world publication/reload component only; no source/runtime,
scope, main or installed-executable change or Done claim follows.

## Original 1401-resident mature annual independently passes

Immutable snapshot034 reviews the complete original day100-to365 scenario:
all 1401 starting residents, all 265 actual days and the original H1/R16/aid
flags and checkpoint cadence. Snapshot SHA256:
`a7dc8834733d7c71c128e81a92e1598cd29a30630ec7367a1841754fd5655c8a`.
The separate fresh complete source/build/input/profile/output/checkpoint binding
review is `original1401-mature-annual-independent-review.json`, SHA256
`525c1ab0a8a613376a2fd4bcbe700f1a4af264d4ba9f2481d81ec033b7215157`.

Both whole outputs match SHA256
`5ba1de4d870b302e5ddd7eb0f56bf6688784569a4712c289508881c8f99fb916`
(160965069 bytes), with identical day200/300/365 checkpoints. Final summaries
agree at 1403 living residents, 153 sites and 11 households with food transfers;
this is an observed outcome, not a universal relief/survival guarantee. Every
non-designated profile field agrees, including models, jobs, current semantic
validation, old functions/callers/counters and storage metadata. Actual expected
data comparisons49569779=6996091 constructions+42573688 reuses; foreign0.

Reference/candidate advance seconds are5296.533/4049.712, simulation
5060.360/3847.655, checkpoint validation160.643/133.278, checkpoint writes
20.178/17.109 and final validation39.641/38.962. Candidate RSS is higher,
732340/733952KiB, and teardown slower,0.605/0.619s. All remaining setup/parse/
upgrade/serialization costs are retained in the receipt. Historical host load
differs; these observations do not establish causal overall speed or memory
improvement. Actual reuse and complete semantic compatibility are established.

This brings independently reviewed scope to23 pairs plus all five saved-world
triples:28 positive scenarios/61 profiled trials and15 actual reloads. The
original opening annual, active original month, full10000-person readers and
all parent acceptance remain pending. The isolated typed-array follow-up can
now run its own full mature annual against this completed bound reference.
No source/runtime, input/horizon, main or installed executable changes.

## Complete candidate scope after independent review recovery

The immutable recovered review at
`../parent-review-recovery-20261125/proposal/snapshots/002/review.json`
(relative to this worktree's parent `build/` directory) passes all 25 pairs,
five publication triples, 65 profiled trials and 15 actual next-day reloads,
six refusals, two actual partial-job save/resume cases and both full10000-person
cold/repeated reader probes. Review SHA256 is
`eb51db0918067c149399a12bb2b817dec47b845aaffac739e0a18a7ca535e759`.
Its `review-source.json` binds captured result files, audited reviewer/tests,
controller and source registry. The original 776-test/92-target Rust gate
(2882.921753s), release, source manifest and protocol remain unchanged.

The original reviewer incorrectly required a nonempty caller graph during
repeated native validation. The real report has no instrumented function calls
on that path; independent current-state validation activity remains present.
The recovered reviewer permits empty components/edges only with zero graph
metadata, clear loss/saturation/unfinished flags and matching call totals.
Two focused tests pass, including eight malformed graph mutations. Original
failed reviewers/reports/snapshots are preserved; the correction executes no
simulation again and changes no model, input, actor, RNG, horizon or cadence.

The full original opening annual output is
`2f30fe224b32aa69351a06e76b28aa03c2ea2164a21699177b00257a68abb3e5`.
Reference/candidate advance is6363.066/4935.527s, with higher candidate RSS
781200/783108KiB. The active original month output is
`fbe57fc326f5fb5e59ae11f59d7f0ad23aabcabbf3c623b3db570d280e06205d`;
advance282.317/250.324s and RSS608008/607932KiB. All other stage costs,
including slower observations, remain in the raw reports. These concurrent
historical measurements establish no causal overall speed or memory benefit.
Large read-only validation is not a simulated10000-person year.

This completes the candidate's scoped evidence, not dependency acceptance or
adoption. Registry candidate510 still has live original scope. Keep511
In Progress and the installed engine unchanged until all dependencies and
the integration/adoption checks pass.

## Complete acceptance and first adoption

The full frozen25 pairs/five triples pass:30 scenarios,65 profiled trials,
15 actual next-day reloads, six refusal modes, two actual21-job partial saves/
resumes, both10000-resident cold/repeated native readers and matched full-static
allocation cases. All predecessor acceptance is satisfied. No original input,
resident, day, flag, rule or cadence was replaced or shortened.

The fresh final proposal review has SHA256
`0dfed719a5d6e0a7d2772bf2e6d37c9a3fb353442fc3c4968371c200d73e25b5`.
All eight final component/dependency reviews pass in
`build/validation-final-audit-20261125/result.json`, SHA256
`c8a949ed2695388129a217b6f140708d8b87f651c9db3c8b3cd27480857b94bf`.
Original failed graph reviews, sources, raw worlds/checkpoints, command logs
and slower/higher-cost results remain preserved. A supplemental opening
annual whole-profile review also checks unknown fields, allowing only declared
clocks/build and four pure-data counters; SHA256
`6737020d588f4d70ba1ad90357eae5f044fd145b108a98ed68996c12949942e4`.
It proves71949998 actual comparisons=10052541 constructions+61897457 reuses,
with no foreign constructions. Complete output and all checkpoints agree.

The immutable-proposal representation has measured allocation savings in
complete static books and bounded per-call retention. This does not establish
causal overall engine speed or lower peak memory: the opening annual RSS is
higher783108 versus781200KiB, and every stage/teardown observation remains in
the report. Large read-only probes are not a10000-resident simulated year.

First adoption preserves the prior`ca05eb4d` executable and installs the exact
normal release`e3e949ca` (core fingerprint`a37e21ed`). All257 frozen gate files
match main after promotion. Actual installed capabilities and inspection of
the original day0/1401-living-resident world match the pinned reference.
Receipt `build/validation-adoption-20261125/proposal/receipt.json` has SHA256
`f01b25b6ba76b9732a15df75219b45359f4ad6a97e9be5c6009ebd4bae6ba9bf`.
No model/default/schema/RNG change, new gate/model run, push or history rewrite
occurs during this byte-identical adoption. Later accepted descendants retain
this implementation.

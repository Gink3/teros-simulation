# Bounded recovery-history replay

Production Teros card **505** tracks this Rust-only follow-up. The installed
engine and the original recovery annuals are separate immutable sources. This
proposal changes neither resident decisions nor the simulation calendar.

## Measured problem

The complete original mature recovery experiment uses `66eea80`, core digest
`009540bbd084575c69939a52d2680ede563ae02354d6a238d36819124639665b`, with 1,401
initial residents and every day from 100 through 365. The final whole export is
160,284,279 bytes, SHA-256
`ed4cdc95bb0e7882aa968a82a220c044bd7c6b9cce07af9331e563f8bec72bd2`.

| Observation | Measured value |
|---|---:|
| Advance peak RSS | 4,108,008 KiB |
| Final validation | 80.128s |
| Recovery policy validation, inclusive | 48.592s |
| History validation, inclusive | 29.876s |
| Final archive decode calls | 5,281 |
| Final decoded rows | 250,993 |
| Final decoded JSON bytes | 1,399,686,251 |
| Final recovery choice validation calls | 207,901 |
| Unique retained choices in the independent audit | 38,063 |
| Three checkpoint validations, combined | 199.374s |

Inclusive component scopes overlap and must not be added. These are observations
on a concurrent host, not isolated cost attribution or promised savings. RSS is
measured process residency; decoded byte counters are cumulative work, not RSS.

Source inspection identifies a concrete allocation path: journal replay performs
full history validation, then `chronicle::rows` decodes all retained receipts into
a `BTreeMap` and returns an owned `Vec`. Replay checks review evidence, applies
every actual journal transition and compares the reconstructed book with the
persisted book. Scheduler validation also checks ordinary history. Both the
repeated checking and the full decoded collection deserve measurement; neither
may be removed merely because it is expensive.

Evidence is under `build/recovery-original-annuals/mature/` and
`build/recovery-mortality-audit/`. The source and full input hashes, timing files,
profiles and independent owner-aware reviews identify the measured experiment.

## First prototype

Keep `chronicle::rows` as an independent reference. Introduce a private bounded
receipt visitor used by journal replay after its existing strict history check.
Preserve that check, its clock and its place in error ordering. The visitor calls
the existing replay logic in exactly the same numeric event-ID order.

Use the validated archive index to establish block ID ranges with compact
metadata. Where those ranges can be visited without interleaving, decode one
block at a time, sort its at most 64 rows by numeric ID, and merge the bounded
recent ring. Archive rows retain precedence over duplicate ring rows. Include
unarchived diagnostic receipts in their original sorted positions. Keep full
unknown payloads and numeric representations; do not serialize reduced records.
A callback may borrow a row only until the block is released.

Valid interleaved archives must retain their existing meaning through a
conservative reference fallback. Reordered blocks and internal row order are
not grounds to reject an otherwise accepted history. Never infer validity from
a non-null index or silently omit unsupported archive shapes. The existing
validator remains responsible for corruption, duplicate IDs, indices, counts,
markers, chronology, census and proof checks.

This first change targets the owned decoded-history allocation. It leaves every
review check and journal transition intact. Re-profile before attempting to
share validation results across consumers. Any later sharing requires private
proof tied to the same immutable owner, history, clock and model context, issued
only by actual checks. A public 'already valid' flag, persisted trust,
decision-ID-only cache or cross-world cache is unacceptable. Standalone replay
must always perform its required validation. Cleanup must work on errors and
panics as well as success.

## Acceptance protocol

Compare the bounded path with the unchanged ordinary collector/replay on real
generated recovery histories. Cover complete and partial days, whole native-owner
save/reload, current and older census, every named intention transition, parent
and revision links, archive/ring overlap, reordered blocks and interleaving.
Malformed compressed blocks, indices, counts, markers, causes, identities and
parents must retain the same strict rejection and diagnostic ordering. No
authority is inferred from an archival witness.

Run the candidate's full all-target gate before a pinned normal release. Freeze
trial order, full inputs, build/source hashes and horizons before measurement:

- the original 1,401-person active day-100 world for all 30 control days;
- the complete saved original mature day-365 world for cold validation/replay;
- the normal active world for all 365 days, with repeated declared order;
- preserved modes and negative fixtures appropriate to the changed boundary.

Compare complete output bytes, resident/action/job counters and actual named
proofs. Keep every day and resident. Predeclare any diagnostic counter changes;
never relabel fewer checked receipts as equivalent work. Measure setup,
validation, simulation, serialization, teardown, decode counts, caller data and
actual RSS. Report all slower or failed trials and concurrent load limitations.
A smoke test, lower allocation estimate or lower decode count cannot establish
full acceptance or a speedup.

Original annual processes and the camp protocol remain pinned. The candidate
stays separate from main and the installed engine until its own criteria pass.
No Python UI, Godot, generation defaults or recovery weights change here.

## Prepared matched runner and applicability check

The frozen protocol is now executable under `build/recovery-stream-benchmark/`.
Its controller checks the prototype's own gate/release, both original recovery
annuals and the existing fixed-CPU camp protocol before launching any trial. It
verifies the actual service handle while waiting; a missing observation is not
permission to restart a simulation. A failed prerequisite stops the new protocol
with preserved evidence. Existing jobs, sources and CPU affinities are unchanged.

The protocol contains eight pairs, sixteen fresh trials:

- original 1,401-person active days 100–130, AB;
- normal active days 0–365, AB/BA/AB;
- the complete original saved mature day-365 world, AB/BA/AB;
- the preserved invalid day-331 diagnostic, AB, with identical strict refusal.

For the cold pairs, measure ordinary CLI validation and a separate same-source
instrumented Rust reader. Both read the entire native owner in fresh processes.
The reader reports read/parse, strict validation and teardown separately, with
validation and function/caller profiles. It performs no simulation or world
write, and has no reusable validation trust. CLI and instrumented timings must
stay separate. These are fresh-process checks, not a promise of cold OS page
caches; input hashing and prior trials may warm filesystem caches.

Both sides use CPU 3 after the existing fixed-CPU camp trials. No host-wide quiet
period is assumed. GNU time records wall, user/system CPU and peak RSS for every
step. The runner checks complete output hashes, calendar/job counts, all function
counters/component calls, unchanged full inputs and exact builds. Cold comparisons
also check every validation counter and component call count. This prototype
changes traversal allocation, not the number of checked receipts or review proofs.
An independent read-only reviewer rehashes the complete files, inspects raw test
logs and profiles, and keeps descriptive ratios within each workload. Failures,
slower trials and source/concurrency limitations remain visible.

The auxiliary reader compiles and validates the complete 90-resident day-zero
world against the existing immutable debug core. It reports no errors and one
validation invocation. All three Python orchestration/review scripts pass syntax
compilation; the reviewer parses actual GNU-time files for an 87-minute advance,
a failed validation and a completed audit. Those are harness checks, not benchmark
outcomes or tests of the new prototype's release.

A separate Rust metadata reader checks every archive index entry in the actual
160,284,279-byte mature world, with its original complete hash `ed4cdc95…72bd2`.
It finds 83,316 indexed receipts in 1,754 compressed blocks plus a tail, with no
overlapping block ID ranges. Thus this full original input uses the prototype's
bounded traversal, rather than its interleaving fallback. The metadata-only read
takes 41.90s in the debug reader. It neither decodes receipts nor establishes
archive integrity, RSS savings or speed; the whole world already has independent
strict validation. No simulated day or resident was sampled to obtain this result.

Protocol SHA-256:
`d04c3d0374d258742396cf5ee95a3c0f2cd8b4adc12cd741fa6e7d3baca8ef0e`.
Instrumented reader source SHA-256:
`ac175e93496fa247432cc74bfcb831a3e6736ffe72ee8230b98684dc3e98d861`.
The protocol, source/scripts, pins, per-step raw evidence, service state and
independent review are kept under the benchmark directory. The prototype gate
and original opening annual are still running; no paired benchmark result,
performance acceptance or installation is claimed here.

The prototype's own complete all-target test gate now passes: **594 cases across
79 targets, zero failures or ignored cases, 804.63s including compilation**. Raw
suite summaries independently match the driver result. The normal release build
is still running on unchanged `4a13791`; no paired trial has started. This is
source-specific test evidence, not a measured performance result. Logs and the
live gate phase are under the isolated worktree's
`build/streaming-replay-tests/` directory.


## Pinned prototype release and active-plan boundary

The unchanged prototype `4a13791` now completes its normal release build in
575.47s, after its own 594-case/79-target integrated gate. Exact release identity:

- Executable SHA-256: `3502eeec6160420f30d31aac0265cbf3f67f70a767ff701424e631ddb71d97ea`.
- Core source SHA-256: `a184db5dddbb915ed87ffa7dd24dde22df4317424a627ab647faeda0ce223b66`, 115 inputs.

An additional native-boundary integration case is independently compiled against
this prototype's immutable debug library. It finds the real production plan opened
at day 21, resumes 79 ordinary/native jobs with 26 complete reloads, preserves all
23 census rows at day 22, and retains Neri Hollowmere's actual review event 187.
It passes in 15.61s with the identical boundary/transition record observed against
the corrected reference core. This extra single-case check is reported separately;
it does not turn the integrated gate into a claimed 595-case run. Evidence and
build identity are under `build/recovery-stream-benchmark/active-native-check/`.

Matched performance trials remain queued behind the original annual and camp
protocol. The release is not installed and no RSS or runtime gain is claimed.
Only completed, rebuildable integration-test ELF caches were cleared to make
room for those trials: 146 files, 4,634,442,984 bytes. Libraries, raw logs, source,
pinned engines and every world remain. Before/after protected executable hashes
match; the exact deletion manifest is
`build/cache-maintenance/completed-history-controls-test-elfs.json`. Cache cleanup
is not simulation work or a performance measurement.

## First completed streaming pair and accepted-core preparation

The original 1,401-resident day100+30 AB pair now completes on CPU3 with all
original residents, jobs, three checkpoints and full output retained. A separate
read-only check rehashes both complete outputs, pinned engines and input. All
stage jobs, function counters/component calls, model declarations and all
initial/checkpoint/final validation counters/component calls match. No caller
observations are dropped. Complete saved output SHA-256 on both sides is
`e127141b2c0c3b0f43101d9f6caaae37926c43d69bcb3752405c046d8ecbe651`.

A is the owned-history baseline `f984979` / `c164f4ba`; B is streaming prototype
`4a13791` / `3502eeec`. Neither includes camp optimization 504.

| Matched original month observation | A | B |
|---|---:|---:|
| Full advance wall seconds |411.55|356.82|
| Advance user CPU seconds |404.37|355.80|
| Advance system CPU seconds |0.84|0.49|
| Advance peak RSS KiB |962,536|602,256|
| Fresh saved-month validation wall seconds |11.15|10.87|
| Fresh validation peak RSS KiB |956,800|438,520|
| Profile final validation seconds |22.83|11.95|
| Profile checkpoint validation seconds, combined |28.69|22.72|

This one declared pair observes lower full-process memory and time while
preserving the measured work. Its saved-month validation is distinct from
in-process final validation, and neither replaces the required full mature365
cold trials. Do not compare its month peak directly with the older 66eea80
265-day run's 4 GiB peak: both source and horizon differ. CPU pinning does not
isolate shared memory/IO or other host activity. Normal balanced full-year pairs,
three balanced complete mature365 cold pairs, strict malformed331 control and
the independent full review remain required. No universal performance benefit,
full-protocol acceptance or installation follows from this single pair.

Evidence is under `build/recovery-stream-benchmark/`, including both
`advance-original-active-diagnostic-30-0-{A,B}/` directories and
`original-pair-review.json`. All frozen protocol scripts and earlier results
remain unchanged; subsequent pairs continue on their original controller.

A prepared branch `integrate-streaming-replay-main`, commit `a2bc5fd`, imports
only the visitor and storage-order regression onto accepted main `7ce7b77`.
Runtime/data/build inputs are byte-identical to `4a13791`. It retains the current
analysis reader, corrected audits and natural active-plan/native test. The
prepared branch is not main and is not installed. Twenty-five targeted cases
pass against the exact immutable prototype debug core: twelve journal cases
(1.84s test execution) and thirteen analysis-reader cases (0.01s rounded); their
build steps and raw results are separately retained. This is not a combined
all-target gate or a fresh normal-release compilation.

The candidate's own expected 611-case/82-target full gate is queued behind both
the full immutable benchmark and its independent review. Expected counts are
not passing results. Its controller verifies live handles while waiting, then
runs all targets on unchanged source with new process affinity excluding CPU3.
No benchmark worker is changed, paused, restarted or shortened. Exact runtime,
compiler/target and own-gate checks are required before explicitly reusing the
existing normal release. Complete annual and compatibility/placement checks
remain additional promotion steps. Gate, targeted build/library identities and
logs are under that worktree's `build/recovery-stream-main-tests/`; the integration
requirements are in its `docs/RecoveryStreamingIntegration.md`.


## Complete frozen streaming protocol

All eight declared pairs (sixteen trials) and the independent full-file/profile
review now complete. The original month, three normal365 pairs, three actual
complete mature365 cold pairs and preserved invalid331 pair retain their full
inputs, original order, all actors/jobs and every required validation. Both
engines use CPU3. Complete exports, actual stage jobs/function counters/component
calls/models, cold validation counters/components and strict error results match.
No dropped caller observations or reduced proof checks explain the differences.

| Full normal365 pair, declared order | A wall s | B wall s | A peak RSS KiB | B peak RSS KiB |
|---|---:|---:|---:|---:|
|1 A/B|64.86|65.56|415,624|130,300|
|2 B/A|65.76|64.35|415,824|130,220|
|3 A/B|64.10|63.00|415,892|130,068|

The normal advance paired median B/A is 0.98284: two faster and one slower.
The paired median peak-RSS ratio is 0.31316, about 69% less memory on these full
normal-year inputs. Keep the slower first pair and the original-month observation
above; do not combine unlike workloads into one favorable average.

| Complete mature365 cold CLI pair, order | A wall s | B wall s | A peak RSS KiB | B peak RSS KiB |
|---|---:|---:|---:|---:|
|1 A/B|54.52|46.44|4,103,360|495,428|
|2 B/A|48.66|46.51|4,103,744|495,316|
|3 A/B|47.73|47.74|4,103,944|495,372|

These are the same complete 160,284,279-byte `ed4cdc95` saved world in each case,
with 1,403 living / 1,410 recorded residents and its full durable history. CLI
paired median wall B/A is 0.95582, two faster and one slightly slower. Median
peak-RSS B/A is 0.12071: about 88% less memory, approximately 3.91 GiB to 0.47 GiB.
This is a matched same-input/source-control comparison, unlike comparing the
original-month peak with the historical 265-day run.

The separately instrumented whole-world helpers report median paired wall B/A
0.95050, all three faster, and peak-RSS ratio 0.12041. Keep helper time distinct
from actual CLI time: each invocation independently reads, validates and drops
the whole native document. All final validation counters and component-call
counts match, including repeated actual named review checks. Neither validation
is a simulation or a shortened substitute for an original annual run.

The malformed day331 world remains rejected on both sides, exit1 and identical
`Invalid setting diagnostic receipts`; both input hashes remain unchanged.
The complete controller, all sixteen raw trials, source/build/helper identities,
profiles/CPU/wall/RSS and independent review are under
`build/recovery-stream-benchmark/{result,acceptance-review}.json` and sibling
trial directories. Balanced orders and fixed CPU do not imply host-wide isolation,
statistical significance or a universal speed benefit. The clearest repeatable
observation here is lower validation/advance memory with unchanged semantic work.

Prepared integration `a2bc5fd` has now begun its own combined gate after the full
protocol/review, rather than during the benchmark. Its expected611/82 counts
remain expectations until raw results complete. Five fresh final-artifact
preserved-mode controls and independent review are queued under
`build/recovery-stream-main-acceptance/`, followed by fresh validation/inspection
of BOTH complete original recovery annual worlds and malformed331 under
`build/recovery-stream-final-review/`. No installation or Done status is claimed
before these concrete gates and adoption checks. Camp optimization 504 remains
separate and uninstalled; no policy weights or resident decisions change here.

The prepared accepted-core `a2bc5fd` combined gate now completes: **611 cases
across 82 targets**, zero failed or ignored, 706.09s whole command. Raw suite
summaries match the recorded counts. Runtime/data/build inputs remain exactly
`4a13791`; debug source/compiler/target identity matches the prior normal release,
which is explicitly reused as executable `3502eeec` / core `a184db5d`. No new
normal-release compilation or old gate substitution is claimed. Five fresh
preserved-mode controls are now executing on that exact artifact; their queued
independent review and both complete annual validations remain required. This
milestone is source-specific gate acceptance, not installation or card505 Done.

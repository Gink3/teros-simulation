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

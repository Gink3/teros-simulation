# Accepted streaming recovery-history replay

The installed engine now includes the bounded recovery-journal visitor from
`4a13791`, integrated onto accepted main as `a2bc5fd`. Matched full-year validation
peak memory falls from approximately **3.91 GiB to 0.47 GiB** on the complete
original mature recovery save, while validation counters and component calls
remain equal. Runtime gains are modest and mixed; retain the slower cases.

- Executable SHA-256: `3502eeec6160420f30d31aac0265cbf3f67f70a767ff701424e631ddb71d97ea`.
- Core source SHA-256: `a184db5dddbb915ed87ffa7dd24dde22df4317424a627ab647faeda0ce223b66`,
  115 inputs, normal release profile.
- Own combined gate: 611 cases across 82 targets, zero failed or ignored,
  706.09s whole command.

The exact previously compiled normal release is reused only after matching
runtime/data/build inputs, compiler, target and debug source identity. The
integration has its own gate; neither an old gate nor artifact equivalence alone
replaces it. No new normal-release compilation is claimed. Main fast-forwarded
from `7ce7b77` to `a2bc5fd`; documentation follows in a separate local commit.

## Complete matched measurements

All eight frozen pairs (sixteen trials) and independent review complete, on
unchanged inputs and declared AB/BA/AB orders. All original residents, jobs,
checkpoints and proofs remain. No actor sampling, shorter horizon or restarted
original run is substituted. A is `f984979` / `c164f4ba`; B is `4a13791` /
`3502eeec`, both CPU3. Camp optimization 504 is absent from both sides.

| Workload | Advance/CLI wall A / B seconds | Peak RSS A / B KiB |
|---|---:|---:|
| Original 1,401-person day100+30 |411.55 / 356.82|962,536 / 602,256|
| Normal365 pair1 AB |64.86 / 65.56|415,624 / 130,300|
| Normal365 pair2 BA |65.76 / 64.35|415,824 / 130,220|
| Normal365 pair3 AB |64.10 / 63.00|415,892 / 130,068|
| Whole mature365 cold pair1 AB |54.52 / 46.44|4,103,360 / 495,428|
| Whole mature365 cold pair2 BA |48.66 / 46.51|4,103,744 / 495,316|
| Whole mature365 cold pair3 AB |47.73 / 47.74|4,103,944 / 495,372|

Complete advance exports match exactly, as do stage jobs, function counters,
component calls, models and all initial/checkpoint/final validation counts.
Cold CLI and separately instrumented validators read the entire same mature365
file, SHA-256 `ed4cdc95bb0e7882aa968a82a220c044bd7c6b9cce07af9331e563f8bec72bd2`,
160,284,279 bytes, with 1,403 living and 1,410 recorded residents.

Normal paired median wall B/A is 0.98284; peak-RSS ratio 0.31316, about 69% less
memory. Complete-year cold CLI ratios are 0.95582 wall and 0.12071 RSS, about 88%
less memory. Two pairs are faster and one slower in each repeated workload.
Separate instrumented cold validators have median wall ratio 0.95050 (three
faster) and RSS ratio 0.12041. Do not pool helper/CLI time or unlike workloads.
Fixed CPU is not host-wide isolation or statistical significance. The clearest
measured result is less memory with unchanged semantic work, not universal speed.

## Final artifact and placement

Five fresh full preserved-mode runs pass on the exact final artifact: legacy
1,000-person day200+30, cooperative V1 full120, V4 seed42 full365 without planning,
food/work planning full365 without recovery, and original1,401 day100+30 without
recovery. Their complete bytes, stage jobs, function counters/component calls,
models and initial/final validation counts equal accepted-core references. A
separate read-only reviewer verifies hashes, raw profiles and the own gate log.
These are five fresh simulations, not reused old executable results.

Both complete original recovery annual worlds then pass fresh validation and
inspection on this exact artifact, from the main working directory:

| Final full-input check | Exit | Wall seconds |
|---|---:|---:|
| Mature365 validation |0|60.34|
| Opening365 validation |0|78.49|
| Preserved malformed331 refusal |1|4.06|

Their complete original hashes and summaries remain unchanged. These are
validation runs, not simulations relabelled from the original `66eea80` annuals.
The original annuals retain their own source, all actors and full horizons.

Before atomic replacement the prior executable, SHA-256
`c164f4ba41a2970ef554c2f806bfa1606610af444b3ade90d3220500d5c76c19`, was retained at
`build/accepted-streaming-adoption/previous-engine`. Placed capabilities and full
file digest equal the exact fully validated artifact. A new process at the
installed path inspects the entire opening world (3.83s) and freshly
rejects unchanged malformed331 (4.08s) through the same
`Invalid setting diagnostic receipts` guard. All three input hashes remain.
Positive whole-world checks are not redundantly rerun or counted again after
copying identical executable bytes; the placed identity links those checks.

## Semantic limits

Complete history validation still precedes replay. The private visitor keeps one
decoded block, numeric ordering and archive-over-ring precedence while checking
all original named proofs, parent/revision/book invariants and diagnostics.
Compact index-range metadata is retained. Valid interleaved or nonrepresentable
index layouts conservatively use the unchanged collector and may retain its
higher memory cost. No persisted trust flag, cross-world cache, weaker validator,
discarded aliases or new rejection is introduced to force the fast path.

The own gate includes the differential storage-variant case and the real
production active-plan/native-owner boundary test, preserving full older census
and actual saved transitions against independent ordinary execution. Storage
variants are not counted as separate test cases. See
[the implementation and full evidence](RecoveryValidationPerformance.md).

Recovery remains experimental and opt-in. All mixed survival outcomes and
unchanged actor/resource rights in [the recovery adoption](RecoveryAdoption.md)
remain; faster replay does not feed anybody or improve a choice. Camp504, the
isolated food-aid506 implementation and the later meal-reader branch are not
included. No Python UI or Godot source changes, push, or history rewrite occur.
Already running pinned processes keep their original executable/source.

Raw own gate, five controls/review, full benchmark/review, annual validation and
placement evidence are retained respectively under
`build/recovery-stream-main-integration-worktree/build/recovery-stream-main-tests/`,
`build/recovery-stream-main-acceptance/`, `build/recovery-stream-benchmark/`,
`build/recovery-stream-final-review/` and `build/accepted-streaming-adoption/`.
Use the source digest and full executable hash to identify this development
release; package version alone is insufficient.

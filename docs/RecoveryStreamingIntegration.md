# Streaming replay on the accepted core

This candidate branch integrates only card 505's bounded recovery-journal visitor
and its differential storage-order regression onto accepted main `7ce7b77`.
It includes the current food-access analysis example and the actual production
active-plan/native case. The camp-observation prototype (504) is not included.
This is a prepared integration, not an installed or accepted optimization.

All runtime/data/build inputs match immutable streaming source `4a13791`:
core SHA-256 `a184db5dddbb915ed87ffa7dd24dde22df4317424a627ab647faeda0ce223b66`,
115 inputs. Its existing normal release executable is
`3502eeec6160420f30d31aac0265cbf3f67f70a767ff701424e631ddb71d97ea`.
Artifact reuse must be explicit after exact source/compiler/target checks; it
cannot replace this combined source's own gate. The expected combined gate is
611 cases across 82 targets, zero failed or ignored, including the thirteen
analysis-example cases. Expected counts are not passing results.

Replay still validates complete history first. The private visitor derives
noninterleaving numeric block ranges from the already checked compact index,
decodes at most one block at a time, sorts that block and merges diagnostic
ring rows with the original archive precedence. Interleaved or nonrepresentable
index layouts use the unchanged collector. Named proofs, parent/revision/book
checks, malformed input errors and actor decisions remain unchanged. No persisted
trust, caller-supplied validity flag or cross-query cache is introduced.

## Required evidence

The immutable prototype's own 594-case/79-target gate and release are complete.
A separate real production active-plan/native case passes against that exact
prototype; it does not change the old integrated gate's case count. The full
paired protocol remains under `build/recovery-stream-benchmark/` in the main
checkout. All original inputs, actors, jobs, ordering and CPU affinities remain
pinned. No benchmark is restarted or shortened for this integration.

The first original 1,401-resident 100+30 pair completes with identical full output
hashes, all jobs/function counters/component calls/model declarations and all
initial/checkpoint/final validation counts. Advance wall time is 411.55s baseline
versus 356.82s candidate, peak RSS 962,536 versus 602,256 KiB. The fresh saved-month
validator is 11.15s versus 10.87s, peak RSS 956,800 versus 438,520 KiB. That one
pair is not the required full mature-year cold validation or a universal runtime
claim. Normal full-year balanced pairs, three balanced cold pairs over the actual
complete mature365 world, strict invalid331 control and the full independent
review must finish before a promotion decision. Preserve slower cases and all
negative results. Whole-advance memory is not a comparison with the older
66eea80 full265-day run's 4 GiB peak; source and horizon differ.

The combined main gate is queued until the entire frozen benchmark and its
independent review finish. New gate processes exclude CPU3; none of the current
benchmark workers are changed or paused. No host-wide isolation is promised.
After its own gate, compare exact runtime/build identity and pin the normal
release. This branch must then preserve the existing-mode release controls on
the final artifact and freshly validate both complete original recovery annual
worlds plus the retained malformed331 refusal. Keep the previous executable if
installation is justified, and verify the placed source/executable identity.
Update adoption documentation and the board only after the concrete checks.

Recovery remains experimental and opt-in with no selected production scale.
All mixed survival results in [the accepted recovery adoption](RecoveryAdoption.md)
remain. A faster replay does not improve survival or give any resident additional
food, labor, resources or authority. No Python UI or Godot work is part of this
candidate. Before acceptance, the installed engine remains the accepted `c164f4ba`
artifact; this source's status is recorded separately from the pinned prototype.

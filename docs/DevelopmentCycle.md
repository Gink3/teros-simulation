# Simulation development cycle

Work from an immutable saved world. For a model fix, start at a checkpoint just
before the affected job. For a workbench change, open a saved world or use
`inspect-session` to reuse the loaded snapshot while querying work, decisions
and events. Neither inspection path advances the clock. The workbench's **Run
Options → Checkpoint interval** setting controls durable saves independently of
daily live chart samples.

## Focused iteration

Use the existing fixture groups on Cargo's warm development target. Build the
debug CLI incrementally only when a direct checkpoint replay is needed.

```sh
python3 tools/setting_dev.py check food
cargo build --locked
python3 tools/setting_dev.py replay build/before-food.json build/food-fix --jobs 1
python3 tools/setting_dev.py replay build/before-closure.json build/closure-fix --days 1
```

The other fixture groups are `travel`, `succession` and `history`. A job replay
can stop inside a day. Use a day replay for an ordinary completed-day export
and phase timings. All replays take an existing input and make a new result
directory. Record the failing checkpoint and pin an exact job and expected
outcome before changing model behavior.

`status.json` gives the child exit code, the last published checkpoint and wall
time to the first completed-day progress or completed job export. It also gives
wall time from the wrapper request, including any pinning and queue delay. For
a true edit-to-evidence measurement, add the time spent rebuilding or running
the focused checks before launching the replay. `phases.json`, when available,
breaks out native setup, simulation, validation and publication. Compare these
separately and avoid overlapping a timed run with compilation.

## Frozen release acceptance

Run the integrated Rust gate and build an optimized executable for a frozen
candidate. Keep the executable and starting save pinned for any long run.

```sh
cargo test --locked --all-targets --no-fail-fast
cargo build --locked --release
python3 tools/setting_dev.py accept build/day-0000000240.json build/annual-resume \
  --days 125 --checkpoint-interval 30 --address-space-mib 8192 --details
```

Use `--no-fail-fast` for the integrated gate so Cargo reports failures across
all test targets in one run. Fix the reported failures and then rerun the full
gate; a partial or failed run is not acceptance. Keep each attempt's logs and
source identity separately. This avoids repeatedly rebuilding or replaying early
targets only to discover another failure in the next target.

On a Linux host with an active user systemd manager, `accept` copies and hashes
the input and release executable into a new run directory. It records paths,
native capabilities, build identity, input and executable digests, and the
exact command in `request.json`. The service continues independently of the
launching terminal while the user manager is running. Check `status.json`,
`process.log` and the named service's status. Checkpoint and output files use the
ordinary Rust export format. After an interruption, choose the last published
checkpoint, validate it independently, and resume into a new directory. Label
resumed and uninterrupted acceptance results separately. A reboot or killed
service can leave a running status record. The log and published checkpoints
retain the last observed progress.

On a build that advertises `--reuse-final-checkpoint` in its help, add that flag
to a second matched run. It should copy the checkpoint already validated and
serialized at the terminal boundary into a separate final file. Compare the
complete checkpoint/final bytes and independently validate the output. Compare
phase totals, elapsed time and peak RSS with reuse disabled. Keep the same
input, executable, horizon, checkpoint cadence and profiler flags across both.

## Native terminal checkpoint publication

The accepted native CLI supports `--reuse-final-checkpoint` with `advance`
and a new checkpoint directory. Ordinary runs keep their final validation and
serialization. When reusing, the terminal boundary refreshes export metadata,
validates the complete native owner and exports all older census rows. With no
later world changes, that checkpoint supplies an independent final file.

A private SHA-256/length receipt is captured while serializing validated bytes.
The atomic copy checks that receipt before replacing the final path. Changed,
truncated or missing checkpoint files refuse publication and preserve an existing
output. Receipt data stays outside simulation state and caller-supplied flags.

`capabilities.protocols.terminal_checkpoint_publication` advertises version 1.
Reused profiles add `publication` provenance. The terminal check remains under
`checkpoint_validate`; `validate_final` is zero because its duplicate is omitted.
The copy and digest check remain under `serialize_write`, and export digest work
is included in checkpoint writing. Keep those costs in comparisons.

Use the same executable, complete input, horizon, cadence and profiler flags
for matched off/on runs, with fresh directories. Compare complete files, actual
jobs, fresh validation and whole native reload continuation. The accepted source,
616-case gate, complete saved-world comparisons, mixed timings, unchanged memory
and installed artifact are recorded in
[Native checkpoint publication](NativeCheckpointPublication.md). The flag stays
opt-in. The frozen food-aid and camp trials remain independent.


## Recovery event validation reuse

The accepted core also reuses sealed event validation under supported recovery
models. It binds the recovery declaration separately from the five-field event
codec; dynamic time, ordering and current-state checks remain fresh. Extended or
unproved blocks retain full validation. No model decisions or serialized outcomes
change. See [Recovery event validation reuse](RecoveryEventProofEligibility.md)
for the 619-case gate, complete 20-case release matrix, mixed timings, memory
costs and verified installed executable. Food-aid feature acceptance remains
separate.

## Reviewing results while long trials continue

`tools/review_snapshot_watch.py` runs a read-only reviewer against immutable
copies of the five bounded `result-*.json` reports. It does not execute simulation
commands or parse world documents. It reviews newly completed cases and producer
status changes, and checks an actual systemd producer PID while results remain
incomplete. A partial review cannot establish full acceptance.

Prepare a separate directory containing an audited `review_acceptance.py` that
accepts `--snapshot DIRECTORY` and writes `DIRECTORY/review.json`, its original
source, focused `test_review_graphs.py` tests, and a `preparation.json` registry.
The registry binds `parent_root`, `source_worktree`, `original_source_sha256`,
`fixed_source_sha256`, `test_source_sha256`, and a `preserved` path/hash map for
the original failures. Pin its SHA-256 explicitly:

```bash
python3 tools/review_snapshot_watch.py build/REVIEW_RECOVERY \
  --preparation-sha256 PREPARATION_SHA256 --producer-unit ORIGINAL_PRODUCER_UNIT
```

Use a fresh directory; the controller refuses to reuse snapshots or overwrite
receipts. Each snapshot records captured report hashes, reviewer/test/controller
identities, command, producer state, exit code, elapsed time and review hash in
`review-source.json`. Original failed reports remain evidence. Consumers must
explicitly verify this new provenance before using recovered reviews; changing
the producer's original source registry or accepting a failed review is invalid.

A caller graph may be empty when there are zero instrumented function calls.
It must then also have zero components, active-depth high-water mark, edge payload
and stack capacity, with all loss/saturation/unfinished flags clear. Nonempty
graphs must retain matching component and edge call totals. A zero-work profile
does not imply that current-state validators were skipped: check the independent
validation report and source-backed workload expectations as well.

The November 25 registry/proposal recovery keeps the original failed reviewers
and snapshots intact under their original paths. Audited adaptations and patches
live under `build/parent-review-recovery-20261125/{registry,proposal}`. Both graph
suites pass two tests including eight negative graph mutations. The controller's
three focused tests cover pinned source/evidence changes, review triggers and
refusal to overwrite metadata. These Python report-tool checks do not replace
the candidates' Rust gates or their remaining full-scope simulation trials.

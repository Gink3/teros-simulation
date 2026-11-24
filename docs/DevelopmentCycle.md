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

The native publication candidate adds `--reuse-final-checkpoint` to `advance`
when a new checkpoint directory is supplied. It is opt-in; ordinary runs keep
their final validation and serialization. The terminal boundary always refreshes
export metadata, validates the complete native owner and writes the whole world,
including older census rows. When reusing, no world changes follow that boundary;
its checkpoint supplies a separate final file instead of repeating validation
and serialization. Initial and earlier checkpoint validation still run. Validate
the exported file independently before treating a trial as accepted.

A private receipt captures SHA-256 and byte count while serializing the validated
terminal checkpoint. Publication copies bytes into an atomic temporary file and
checks that receipt before replacing the final path. Changed, truncated or missing
checkpoint files refuse publication and preserve an existing final output. The
checkpoint and final output are separate files, so editing one does not edit the
other. Receipt data is never written into simulation state or accepted as a
caller-supplied validity flag.

`capabilities.protocols.terminal_checkpoint_publication` advertises version1.
With profiling enabled, reused runs add a `publication` record containing the
source checkpoint, day, digest and byte count. `seconds.validate_final` is zero
because terminal validation is counted under `checkpoint_validate`; the copy
and digest check are counted under `serialize_write`. Validation phase counts
show actual initial/checkpoint calls and no duplicate final call. The digest
work while writing remains included in terminal checkpoint time. Do not omit
these costs or add overlapping function timers when comparing runs.

Use the same pinned executable/input/days/checkpoint cadence/profiler flags for
reuse-off/on comparisons. Compare complete checkpoint/final bytes, actual jobs
and fresh output validation, then reload both outputs and compare continuation.
Full matched timing and memory acceptance is separate from focused CLI parity;
this candidate does not alter installed defaults or the frozen food-aid trials.

Focused candidate checks pass three atomic-file cases (0.01s execution) and two
CLI cases (1.95s execution), with no failures/ignored cases. CLI coverage includes
both profiled and ordinary use, exact complete output/checkpoint bytes, a real
partial-job start, all retained census rows, independent validation and actual
reload continuation. Missing/changed/truncated checkpoint and partial-write or
rename failures preserve prior files. These checks do not establish full-gate
or large-world timing acceptance; the candidate's no-fail-fast gate and pinned
release comparisons run separately. Sources remain frozen during those checks.

The candidate's `native-terminal-publication-all-targets` gate now passes616
cases across83 targets (82 with cases), zero failed/ignored,895.32s including
compilation. The complete235-file runtime/data/build/test/example manifest and
initial pre-gate source manifest match. Raw logs, results, implementation patch
and source review are retained under `build/native-terminal-tests/`. Focused
cases above are included in this gate rather than additional cases.

Normal optimized compilation passes608.05s. After gate success and complete
source verification, the release is pinned as executable899a29b3/corea61fd967
(115 build inputs). Protocol884cb847 binds it to the accepted3502eeec reference
and exact saved worlds. The independently supervised release comparison is now
running under `build/native-terminal-release/`: reference/reuse-off/reuse-on
triples for a complete1000-resident save and both original full mature/opening
365-day histories. Each runs one actual following day with all residents/jobs,
checks full checkpoint/final bytes and fresh validation, then compares another
actual whole-document reload continuation. The preserved invalid331 input must
still refuse without replacing prior output. These publication-only trials do
not substitute for the separate506/507 original annual horizons. Final timing,
RSS and complete comparison results remain pending; nothing is installed.

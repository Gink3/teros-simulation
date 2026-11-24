# Native terminal checkpoint publication

The native publication change is accepted on Rust main and installed as
executable `899a29b37c6a33ef5bef61b3507827fcfa909db17043347161ef02956f483a9d` (core `a61fd967ea965bf9a20733295e7cde6e113076734d67c1690174d121ef27a2b7`).
Runtime implementation `062afa1` and validation record `5d22d47` were fast-forwarded
onto accepted main `e825cb5`. The complete 235-file runtime/data/build/test/example
manifest matches the tested candidate; its normal optimized artifact is reused.
Food-aid #506/#507 and camp #504 remain independent trial branches.

## Behavior and use

Add `--reuse-final-checkpoint` to `advance` with a new checkpoint directory.
The terminal boundary refreshes export metadata, validates the complete native
owner and exports all older census rows. With no subsequent world changes,
publication copies those validated bytes into an independent final file.
A private SHA-256/length receipt is captured during serialization and checked
while copying before atomic replacement. Changed, missing or truncated files
refuse publication and preserve an existing output. Ordinary flag-off runs keep
their existing final validation and serialization.

```sh
./target/release/teros-simulation advance \
  --input=build/recovery-original-annuals/mature/day365.json \
  --days=1 --output=build/native-publication-example/world.json \
  --checkpoint-directory=build/native-publication-example/checkpoints \
  --checkpoint-interval=100 --reuse-final-checkpoint \
  --profile-output=build/native-publication-example/profile.json \
  --profile-stages --profile-functions --profile-callers --profile-validation --live
```

Use fresh output/checkpoint directories for each comparison. The existing
`tools/setting_dev.py accept` wrapper forwards `--reuse-final-checkpoint`.
Live samples and durable checkpoint cadence remain separate. Capabilities
advertise `terminal_checkpoint_publication:1`; the workbench's existing session
protocol requirements remain available. No Python/Godot code changes are included.

## Validation and complete-world comparisons

Own `native-terminal-publication-all-targets` passed 616 cases across 83 targets
(82 with cases), zero failed or ignored, 895.32 s including compilation. This includes
three atomic-file failure/independence cases and two real partial-job CLI cases.
Normal release compilation succeeded in 608.05 s. Complete runtime/build/test inputs are
frozen and independently checked against the source manifest.

Each complete saved world runs one actual following day with all original
residents/jobs in reference, candidate-off and candidate-on variants. Complete
terminal checkpoint/final bytes match across all three. Every output passes
fresh validation. Both candidate outputs then run another actual day after a
whole native reload; their complete continuations match and validate freshly.
All stage jobs, model function calls/counters, model declarations and retained
native-history storage agree with reference. Independent review recomputes
these checks, verifies exact protocol/order/source/gate/build provenance and
confirms distinct checkpoint/final inodes. The invalid day 331 world refuses on
all three variants with the preserved diagnostic and prior output intact.

| Complete source | Initial living | Reference advance s | Candidate off s | Candidate on s | Off / on peak MiB |
| --- | --- | --- | --- | --- | --- |
| Legacy save, day200 | 1000 | 20.73 | 20.71 | 15.61 | 386.42 / 385.94 |
| Mature original year, day365 | 1403 | 203.68 | 225.50 | 151.20 | 489.32 / 489.62 |
| Opening original year, day365 | 1394 | 336.70 | 321.45 | 234.86 | 573.27 / 573.11 |

| Complete source | Final validation off / on s | Final serialization or copy off / on s |
| --- | --- | --- |
| Legacy save, day200 | 3.03 / 0.00 | 2.52 / 0.80 |
| Mature original year, day365 | 73.56 / 0.00 | 4.23 / 1.78 |
| Opening original year, day365 | 95.98 / 0.00 | 4.48 / 1.82 |

Initial and full terminal checkpoint validation still execute. The zero final
validation time records elimination of the duplicate final check; its earlier
terminal check remains under `checkpoint_validate`. Digest work during export
is included in checkpoint writing; copy/digest work is included in final
`serialize_write`. Peak memory is essentially unchanged in these observations.

These concurrent single observations include the whole advance command and
all native pipeline phases. Reference/off timings vary across worlds; this
matrix does not isolate scheduling, compiler-layout or load effects or establish
a universal speedup. Inclusive function/validation timers overlap and must not
be added to pipeline totals. These publication-only trials preserve full saved
histories and all actors; they do not replace #506/#507's original full annual runs.

| Case | Input SHA prefix | Complete output SHA prefix | Further continuation SHA prefix |
| --- | --- | --- | --- |
| legacy1000 | `7648988fcc4f5cd6` | `fe5e6a48795fa13b` | `2ade0afce0347eff` |
| original-mature-year | `ed4cdc95bb0e7882` | `99c4bade7713b1ee` | `610ba2ae7ac4081d` |
| original-opening-year | `41b4a8d909e7ace8` | `695611a70761e036` | `3f8f19b5eb445504` |

Full hashes, phase/function/caller/validation/RSS reports and exact commands
remain in the frozen protocol and review under
`build/accepted-native-publication/`. Raw trials remain under
`build/native-terminal-publication-worktree/build/native-terminal-release/`.

- Complete source/test manifest: `42e533e8fb23247685a93484c419403495ce45948cefc28d64464ed4833e1cb5`.
- Own gate result: `352a317bd4ea129b41b7daac4df18104628e8d410b1f489d71dc7e111a5c2cfb`.
- Matched protocol: `884cb847cc3aaa1aabf75552c4d90d52599be1fffeffded6249bd2f3d824439d`.
- Final independent review: `88b197dd946e966de5b0cae1c5ee7ad64e34814a15e195064b0b293de401441b`.

## Placement checks

Source and binary placement succeed. The normal executable's hash, build
identity, publication capability and help match the accepted pin. Reading all
three complete positive outputs returns the recorded summaries; the known
invalid day 331 input still refuses. The prior `3502eeec` executable is retained as
`build/accepted-native-publication/previous-engine`. Placement receipts and
logs are in that directory. No push, history rewrite, rule calibration or
adoption of the separate food-aid/camp candidates occurred.

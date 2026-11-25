# Native history storage acceptance

This audit maps Teros card #450's original requirements to source and retained
execution evidence. It concerns lossless storage and its execution boundaries;
it does not complete broader resident scaling, survival, settlement founding or
border-model work. The public world schema and ordinary Value reference remain.

## Requirements and evidence

| Requirement | Implementation and verification |
| --- | --- |
| Survey all snapshot consumers | `history.rs` routes combined length/validation and native append through owner helpers. `conflict/bandit_scouting.rs` uses only the latest census, which remains plain. `main.rs` opening live sample likewise uses the current row. CLI save/checkpoints use `portable`; benchmark hashes/clones and inspection-session use the full `NativeDocument`. Current `src` snapshot references were inspected in this audit. Python plotting consumes complete portable exports and was not changed under the Rust-only scope. |
| Preserve every historical field, unknown extension and runtime numeric representation | `snapshot_storage.rs` encodes typed values, including float bits and negative zero, with immutable shared compressed bytes. Codec and owner tests cover unknown data, source fixtures, runtime floats, ordinary references and source-equivalent retention. The structural witness checks every decoded value of full day-210/day-365 fixtures. Existing file normalization is explicitly separate from runtime preservation. |
| Integrity, malformed data and fallback | Codec tests reject corrupt bytes/digests/lengths/trailers, concatenated streams and malformed declared lengths. Deep/oversized data falls back to ordinary storage; a valid 64 MiB census exercises owner fallback without loss or changed validity. Input JSON cannot create native trust or handles. |
| Owner binding, errors, reset, clone and thread lifecycle | Owner tests cover foreign histories, nested execution, parse failure, error/panic cleanup, reset, poisoned clone and thread isolation. `with_world` binds synchronous execution; serialize/clone the owner, never its borrowed execution Value. |
| Source validation and latest-census authority | Tests compare validation errors/order, complete sequence length, original pruning/same-day replacement and group retirement. Original Value path remains the independent reference. Later accepted private census-fact reuse preserves dynamic time/order/current-row checks and verifies immutable packed content; it is not a persisted validity flag. |
| Independent plain/compact execution equality | Pinned original owner integration compares complete worlds/checkpoints, original query calls, stage jobs/activity and decision counters on mature 1,000, full 10,000 and actual partial 10,000 inputs. A fresh mature 10,000 day240→241 pair matches full bytes and counters, with fresh ordinary reload validation. |
| Actual CLI full/partial/reload/checkpoint/live/benchmark/inspection | `tests/native_document_cli.rs` compares actual CLI full/partial/live/checkpoints and benchmark output hashes to ordinary public jobs. Pinned extended release evidence covers two mature benchmark trials, matched 1,000-resident benchmarks, inspection workload equality and atomic inspection-session reload revision 2. |
| Full integrated gate and pinned release provenance | Original integrated owner: 352 tests / 57 targets, 0 failed/ignored, 1160.97 seconds; release 662.63 seconds. Current accepted core: 777 tests / 92 targets, 0 failed/ignored/filtered, 2661.196 seconds. Current complete 258-file manifest and actual release hash are verified. These are retained completed gates, not newly run tests for this documentation audit. |
| Setup/validation/simulation/save/teardown, metadata and actual RSS | Original release profiles include those phases, checkpoint validation/write costs and compressed storage counts separately from process RSS. Actual mature pair peaks 7909400→1160188 KiB while process time increases 233.701→305.473 seconds. Two-trial native mature benchmark peaks 2053940 KiB. This establishes measured residency savings with a total-time cost, not overall throughput improvement. |
| Original full-calendar 10,000 verification and honest interruptions | The pinned original native-owner engine completes fresh uninterrupted day0→365 under the original 8 GiB guard, all enabled models, 37 checkpoints, 18483.03 seconds, peak 1576760 KiB. Separate same-pinned-native reload validates the full final export. Older interrupted continuations remain preserved as interruptions, not successful years or diagnosed resource/model failures. All 37 final-run checkpoint files are rehashed by this audit. |
| Portable output and honest reference scope | Original ordinary-reference checkpoint bytes match through day210; no ordinary full365 execution reference exists. The final reload is a fresh process using the same pinned **native** engine. Its original manifest's incorrect “ordinary” label is corrected by a separate retained provenance report. Current native release read/export matches the independently streamed file-canonical structure of day365 and passes separate full semantic validation. This does not relabel the old year as current-source execution. |
| Rust-only work and no reduced model | Storage/CLI source stays in this repository. No Python UI or Godot edits accompany this audit. Retained commands keep original actors, days and enabled models; no reduced-world or sampled-rows result is substituted for complete-world acceptance. |

## Evidence and scope

Original owner implementation commit: `de3859c`, source fingerprint
`4a0d5f1ce45331ae64c6399f615d8d2cf0ad5b9339be88dfb245dfb1ea95aaf8`,
release SHA256
`a80ab5a89325b0e5f79dc31b2c33b88822869f52c4629e451d266ca8dfc95449`.
Current installed core release SHA256:
`909f064d77e18d5c9e545b2259fe117083b548872bf737483ca4a27c7f9d8487`.
Later model and optimization changes have their own acceptance matrices; this
audit does not substitute the original year's result for those requirements.

Retained local evidence under ignored `build/`:

- `cold-owner/{gate-result.json,checks/}`: original integrated gate/release.
- `cold-owner/acceptance/{release-acceptance.json,extended-result.json}`:
  pinned small/large/mature execution, full profiles, CLI boundary comparisons.
- `cold-owner/fresh10000-year/{result.json,profile.json,checkpoints/,audit/}`:
  original fresh year, native reload and corrected provenance.
- `string-array-comparison-worktree/build/string-array-validation/`:
  accepted current complete source manifest, raw all-target logs and gate review.
- `world-structure-boundary-20261125/`: [complete-world witness](WorldStructureWitness.md),
  all modes, explicit allocation failures, separate current semantic validation
  and independent review.
- `storage-acceptance-audit-20261125/{review.py,result.json}`: this evidence review,
  streamed byte hashes of referenced world files, named required tests, all
  37 checkpoint hashes and source/release bindings. Python reads only bounded
  derived reports and streams world bytes for hashing; Rust parses worlds.

Three ordinary-allocation witness modes fail under the 8 GiB guard on day365;
those are recorded resource failures and establish no ordinary annual equality.
The original requirement asks for the original full-calendar verification and
independent plain/compact paths; those are separately evidenced rather than
claiming an unavailable ordinary full-year control.

The 2026-11-25 review passes in 104.138 seconds, binding 326 files; result SHA256
`d7b05b1119dd4f7b87f43ca39c2b495e2a963332fe600fcebf925917922d6e2d`.
A separate boundary review verifies the original 352-test raw gate, successful
release, nine actual ordinary/native checkpoint files and default output;
`boundary-review.json` SHA256
`fbc03c7cf62a1686d5b4f9f8d89b991fd3061566afda653b71d84461041def4a`.
The initial review script assumed a phase key named `simulation`; actual reports
use `simulate` and separate initial/final validation keys. The failed reviewer
and correction are retained; no simulation command ran during that correction.

Together these satisfy card #450's original storage acceptance scope. The
remaining broader scaling/model tasks require their own evidence and stay open.

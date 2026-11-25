# Typed string-array validation experiment

Tracked on Teros card 512, dependent on proposal JSON reuse (511) and its
acceptance chain. This experiment is isolated from the installed engine.

Five comparisons in cofounding validation previously constructed a temporary
JSON array from already typed IDs: consent workers, decision members,
construction builders, foundation founders and foundation households.
`cofounding::string_arrays` compares the actual JSON array directly with those
typed slices. Array length, ordered elements and string types must all match.
Duplicates, empty strings and Unicode remain significant. Nonarrays and
nonstring elements fail exactly as with fresh `serde_json::json!` equality.

Expected rosters, builder vectors, founder sets and household vectors are still
constructed by their original callers. The helper retains no expected data,
validation result, world identity or permission. All surrounding predicates and
their short-circuit order remain unchanged. Live labor reservation's independent
worker comparison and proposal JSON comparisons are unchanged.

The only new diagnostics are `cofounding.string_arrays.strings` and
`cofounding.string_arrays.refs`. They use the existing lazy optional counters;
disabled profiling reads no clocks and creates no diagnostic rows. Existing
function, caller and counter activity must remain exact in matched runs.

The unit oracle compares both helpers against freshly serialized typed slices,
including removals, additions, reordering, duplicate IDs, empty strings, Unicode
and malformed element/container types. Oracle iterations are not separate test
cases. The inherited complete Rust gate and normal release build are required,
along with full ordinary/native execution, publication, partial-job, reload,
refusal and large-reader acceptance from card 512.

The prior flat-loop diagnostic establishes only that the temporary arrays can
be avoided. It does not measure nested validator multiplicity or engine speed.
Before considering adoption, measure full static day-0/day-100/day-365 registry
validation on the exact original whole documents, with source/build/input and
owner/book binding, an allocation control and exact existing activity. Preserve
peak-memory increases and slower timings. Hold the experiment if the measured
whole-validator effect does not justify the change. No adoption is authorized
by a focused test or a microbenchmark alone.

Generated validation logs, timing files and exact source manifests live under
`build/string-array-validation/` in this worktree. Acceptance remains pending
until the recorded complete gates and all dependent scenarios finish.

Initial validation: the exact typed-slice oracle test passed (one test, zero
failures; 355 unrelated library tests filtered). `git diff --check` passed.
The broader cofounding library selection subsequently passed all11 tests, with
zero failures/ignored and345 unrelated tests filtered. It includes the natural
active month/whole-native/partial-reload case and the inherited parsed-data and
proposal receipt/context checks. Test execution took217.39s; the whole focused
command, including compilation, took551.650s. This is a focused selection, not
the complete gate. The complete all-target gate is now running; normal release
and full-static measurements remain queued behind it. No performance or
adoption claim follows from these initial results.

The initial runner recorded219 Rust/data/config inputs. A supplemental complete
inventory covers258 files, including example readers and every test fixture.
The39 supplementary files are byte-exact to the verified parent; all219
originally captured files remain unchanged. Relative to the parent's complete
257-file inventory, only the three declared call-site files change and the new
helper is added. The complete manifest SHA256 is
`7409f2903582bb5e3a4d05f86c0f3e4e64ba3da6e235cdd84f30e30dbc64df01`.
This supplement was captured while the all-target gate was active, not at its
start; the original runner and its capture are preserved.

An independent read-only reviewer, `build/string-array-validation/review_complete.py`,
waits for the existing gate and normal release to finish. It requires exact
unchanged complete source inventory, the original complete gate/build commands,
all92 target summaries with777 passes and zero failed/ignored/filtered tests,
successful timing exits, and agreement between normal release capabilities,
binary hash and freshly calculated129-file core build fingerprint. The expected
test total is the verified parent's776 plus the one new oracle test. Its output
is `complete-gate-review.json`; waiting is not a passing result. Full simulation,
allocation and dependent acceptance remain separate requirements.

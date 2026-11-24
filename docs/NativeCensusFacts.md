# Native census validation facts

Experimental Rust-only card509 prototype, isolated from the unchanged506/507
acceptance worktrees and binaries. Promotion remains dependent on their complete
acceptance. No release performance or adoption claim is established yet.

The measured mature365→366 reference performs1095/1098/1098 native census decodes
in initial/checkpoint/final validation: three passes over365/366 prior rows.
The original source-bound evidence is
`build/native-food-aid-release/native-census-validation-followup.json` in the
sibling native-food-aid-integration worktree. Ordinary Value validation remains
an independent reference; the public `history::valid_snapshot` rules are unchanged.

## Implementation boundary

Each immutable cold row can retain fixed-size facts after an actual complete
`PackedSnapshot::unpack`: typed payload, compressed/raw checksums, size and gzip
trailer checks all succeed before private evidence is issued. Reuse hashes actual
compressed bytes and matches every raw integrity field. It never trusts pointer
identity, a supplied checksum, caller Boolean or persisted proof.

The static check calls the existing pure snapshot validator at maximum time.
Its only varying predicates are the two upper time bounds. The cache stores their
original f64 values and the exact integer day index; every call rechecks current
time and outer ordering. Finiteness, integrality, lower bounds, day/at relation
and structural predicates come from that complete static check. Future changes to
snapshot time semantics must update this decomposition and its boundary tests.

Known census fields are an eligibility condition, not a new validity rule.
Unknown outer extensions, invalid/unproved rows and plain fallbacks use full
existing validation. The mutable current census is never cached. No decoded
census is retained; facts contain only an opaque receipt and three scalars.

A mutex preserves the owner's Send+Sync contract. Poisoned optional facts fall
back to a full read. Clone/reload start without facts; ownership errors, reset
and unwind clear facts with existing model proofs. Full owner exports always
perform ordinary verified reads and retain every original field/number/row.
No model decision, permission, resource rule, random counter or action order changes.

Opt-in validation diagnostics count `native_history.census_fact_reuses` and time
actual integrity checks. Storage diagnostics report cached rows, fixed fact-slot
size and complete row-vector inline bytes. These exclude allocator/encoded heap
payload and are not measured RSS savings or caller authority.

## Checks and remaining acceptance

Four new tests cover exact time/number behavior (negative zero, floats, signed
limits and unsigned saturation), changed bytes/raw metadata, pointer-independent
content evidence, unknown/plain fallback, poisoned optional cache, dynamic order,
current-row mutation, clone/reload/foreign owner and unwind. Module profiles pass:

- `native_document::tests`:17 cases,0 failed/ignored,28.91s execution.
- `snapshot_storage::tests`:6 cases,0 failed/ignored,0.56s execution.

Those23 unique cases include the four new cases; do not add the subset twice.
The first harness compile attempt used the wrong history constructor and an Arc
API unsupported by installed Rust1.75. Only fixtures were corrected; logs remain
under `build/census-fact-tests/`. An early local-cell prototype was changed to a
mutex to preserve Sync; its source and passing four-case log are retained too.
One pre-existing unused-mut warning in leadership is unrelated and unchanged.

The own all-target no-fail-fast gate and normal pinned release are required.
Full matched controls, original active actor month, complete saved mature/opening
publication and native reloads, relevant larger worlds, fresh validators, all
actual jobs/model/counter/byte comparisons and phase/RSS measurements remain
mandatory. Only designated historical read/decode diagnostics may decrease.
No actor/frame/day sampling, rule tuning, weakened cold validation or replacement
of existing full506/507 annuals is allowed. All slower/default observations and
errors must remain visible. No install, push or broader goal completion follows
from focused tests.

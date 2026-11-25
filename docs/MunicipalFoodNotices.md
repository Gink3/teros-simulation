# Addressed municipal allowance notices

`government::food_notices` supplies actual communication between an allowance's
closing voter and its named beneficiary. It is an explicit Rust transaction,
not an automatic civic dispatcher or a stock withdrawal. The
[grant ledger](MunicipalFoodGrants.md) still records political consent separately.

An allowance's existence is not beneficiary knowledge. `prepare(world, grant)`
finds the actual named voter whose affirmative ballot closed the allowance.
Only that witness can originate this first notice; there is no synthetic clerk,
omniscient bystander, inherited household knowledge or relay chain. If the
beneficiary themselves cast the closing ballot, they already know that outcome
and no notice work is invented. Other voters do not automatically know a later
quorum result.

The speaker must be a living adult with available work and an actual local
encounter with the living adult beneficiary. The current municipal terms,
beneficiary identity/household/location and original macro chunk must still
match. Locality uses the existing same-macro-chunk encounter resolution;
it does not claim tile-level sight or travel. The recipient's time is not
charged for involuntary hearing, and hearing does not signify acceptance.

The speaker's own saved seed/counter and explicit nonnegative integer weights
`food_grant_notice_tell` and `food_grant_notice_withhold` select `tell` or
`withhold`. Missing weights are zero; no positive preference means no action.
The preview is read-only. `deliver` reconstructs it against current state before
mutation, so a caller cannot replace a drawn answer or use a stale counter.
Either outcome spends a real person-day/action slot and increments the speaker's
actual decision counter. `withhold` creates a paid named refusal to communicate,
not knowledge; the speaker can reconsider on a later available day.

A told notice is addressed to precisely the original beneficiary. It retains
both the actual original named decision and a parent-linked hearing receipt.
The same allowance cannot be told twice to create duplicate work. A different
allowance, even with similar terms, requires its own hearing.
`awareness(world, grant, person)` returns only the public grant terms and actual
approval/knowledge receipt IDs for that beneficiary, or no knowledge. It rechecks
current rights; expired, revoked or stale grants are not current access. A
historical hearing remains recorded after access ends.

## Persistence and safety

The first executed tell/withhold action writes a passive, versioned
`municipal_food_notices_model` history declaration anchored to its actual first
effect receipt/day. It requires the existing grant declaration. No generation
flag, person preference, scheduler action or default behavior is added to older
worlds. The derived `Book` cannot be deserialized from an asserted active map.
Cold replay binds the actual approved issue/closing voter, the decision source,
weighted draw, recipient, timing, named work and exact zero-transfer effects.
Revocation is checked at the historical source cursor, so a legitimate later
revocation preserves the earlier hearing but cannot license a later notice.

History and archive validators check marked rows and declarations. Native proof
context includes this declaration together with the previous aid/request/grant
context, preserving the existing context when absent. Whole-owner read, clone
and reload must use `NativeDocument::with_world`; never serialize the borrowed
latest-only execution value. Changed declarations, actual original sources and
hearing effects cannot be accepted through warmed proof reuse.

Expected availability, no-preference, stale, duplicate and capacity refusals
precede writes. Corrupt frame/history/proof/arithmetic remains fatal, rather than
being swallowed as an ordinary refusal. Unexpected failure after a work claim
marks execution failed.

## Remaining integration

This is communication of actual municipal approval, not communication of an
unheard resident request. It changes no household food, town stock, reservations,
meal credit, recipient consent, offers or remaining allowance quantity. The
next delivery transaction must independently choose acceptance, spend actual
receiving work, retain the town's meal buffer and reserved stock, debit finite
public food, credit the household once, and consume the allowance cap. Automatic
request/civic dispatch, full ordinary/native partial-day and annual acceptance,
full integration/release gates and matched release profiling remain on #513.

## Verification and current limits

The complete locked Rust gate passes 912 cases across 93 targets (91 nonempty),
with zero failures, ignored, measured or filtered cases. Execution totals
2887.54 seconds; the complete command, including compilation, takes 3218.43
seconds. The 486 library cases include thirteen notice cases; they are already
included in the 912, not additional tests. The isolated normal release build
passes in 546.81 seconds. These overlapping checks and builds are not production
simulation performance measurements.

The gate uses Rust 1.75.0, one Cargo job, one test thread, dev/test debug info off,
and incremental compilation off:

```sh
CARGO_PROFILE_TEST_DEBUG=0 CARGO_PROFILE_DEV_DEBUG=0 CARGO_INCREMENTAL=0 \
  cargo test --locked --all-targets --no-fail-fast -j1 -- --test-threads=1
```

Cases cover actual issue votes and work, independent tell/withhold draws,
addressed knowledge, own closing-vote awareness, stale work/counters/weights,
dead or remote participants, action contention/capacity, expiry and revocation,
distinct allowances, later office vacancy, corruption as fatal errors, archived
original sources, whole native-owner read/clone/reload and actual warmed block
proofs. The source-backed civic setup and controlled transaction boundaries do
not demonstrate automatic civic scheduling or natural municipal aid.

The existing three-seed request battery completes all 90 days with ordinary/native
state equality and actual partial reloads: seed 42 has 2 requests / 0 responses,
seed 43 has 0 / 0, and seed 44 has 2 / 0. These are preserved negative response outcomes,
not evidence that notice communication supplies food or improves survival.

Evidence lives under `build/municipal-food-withdrawals-20261125/`. The 267-file Rust/test manifest captured before the gate and both
binaries' 145-input runtime build identity
are checked independently. The runtime identity includes data catalogs and
`build_support.rs`; the Rust/test manifest alone is not the entire build-input
inventory. The installed engine remains unchanged. Physical delivery,
automatic civic participation, original full-year controls and matched release
profiling remain required for the broader feature.

The same five `food_requests_cli` cases also pass in the pinned release build
(446.40 seconds execution, 715.48 seconds including compilation), compared with
1874.55 seconds execution in the unoptimized gate. They are repeated cases under
another profile, not five additional independent cases. The complete native
saved worlds are byte-for-byte identical across profiles for all three 90-day
seeds and the configured 18-day withdrawal scenario; their deterministic counts
also match. This is release verification and an observed test-profile comparison,
not a matched production benchmark or new municipal-delivery acceptance.

```sh
CARGO_INCREMENTAL=0 cargo test --locked --release \
  --target-dir build/municipal-food-withdrawals-20261125/notice-release-target \
  --test food_requests_cli -j1 -- --test-threads=1
```

Candidate binary SHA256:
`f67f37333f04070385ebc158ae567fe5cb3a80691fcb00650bdd7cab19c8e8c3`.
Runtime build identity (145 inputs, including data catalogs):
`c896c984f520d9afdf01383f885bcc18bf4ba75150d2650b2ec6965dbdb80f6d`.
The candidate is preserved separately from the installed executable.

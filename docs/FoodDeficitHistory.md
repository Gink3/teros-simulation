# Retained food-deficit history

`tools/food_deficit_history.rs` examines every `frontier_starvation` and
`famine_death` event available in the durable chronicle plus the current event
ring. It reads a complete `NativeDocument`, including archived census ownership,
and verifies that complete-owner serialization digests before and after inspection
match. It never advances, initializes, activates policy, draws RNG or changes food.

For each incident the report keeps the retained victim name/ID, household,
day, cause and attribution. Settlement famine victims come from retained
`people_changed` receipts only when action, day, subject, process and the
`history/incident-ID` parent all match. Paired historical ID/name arrays must
agree; current registry names never fill gaps. A historical decision is bound only when its retained
archive proof has the exact action ID, day, household, accepted state, named actor
and `decision/ID` cause. Missing or inconsistent proof remains explicit. Current
resident names, weights and stock are never used to reconstruct old facts.
The existing `chronicle::decision_proof` predicate is a structural check, not a
replacement for the full CLI semantic validator.

A retained meal must have nonnegative integer quantities, positive demand,
`consumed = min(opening_food, needed)` and
`closing_food = opening_food - consumed`. Only then is the shortfall reported.
Absent meals stay `not_recorded`; invalid arithmetic stays
`invalid_retained_meal`. Neither becomes a zero-food observation.

Same-action retained receipts are joined by exact action ID, event day and
household, excluding the incident itself. They expose reported effects without
claiming that a work receipt happened before the meal. A short meal after a
forage choice is evidence of the recorded balance; it does not prove that more
labor, a different choice, inaccessible private food or an unmade gift could
have prevented death. Settlement famine process attribution stays distinct from
a named character order.

## Run and verify

This is a standalone tool linked against a verified release library, outside
Cargo targets and the execution kernel. The retained compiler/dependency commands
are in `build/food-deficit-history-v2-20261125/{protocol.json,result.json}`. Select
matching Cargo dependency fingerprints, not arbitrary rlibs. Like the
[structural witness](WorldStructureWitness.md), this build uses Rust 1.75,
edition 2021, ThinLTO, one codegen unit and explicit release dependencies.

```bash
prlimit --as=8589934592 --core=0 -- \
  build/food-deficit-history-v2-20261125/food-deficit-history \
  /absolute/path/to/world.json > build/food-deficit-history-report.json
```

Require exit zero, recorded complete input hash/size, correct analysis build and
matching `whole_owner_before` / `whole_owner_after`. Run the pinned CLI `validate`
separately when semantic acceptance is needed. No claim of simulation performance
follows from this reader's load/archive/digest timings.

Seven focused tests cover retained named causes and meal arithmetic; absent facts;
foreign-day/household/cause/refused decisions; malformed meal quantities;
exact sibling binding and duplicate IDs; process-only attribution; and exact-parent named famine victims. These are
synthetic retained-evidence tests, not seven complete simulation scenarios.

The report covers retained incidents, not every historical meal or a complete
archive of ordinary choices. It is a diagnostic for card #317's resident request
and independent response work. It neither creates requests nor establishes donor
surplus, withdrawal rights, offered workers, a viable transfer or improved survival.

## Complete retained annual observations, 2026-11-25

The verified current release library (`909f064d…` executable provenance) reads
both existing complete annual saves without changing their whole-owner digests:

| Save | Frontier starvation events | Settlement famine events | Retained named victims | Read/archive/two-digest seconds |
| --- | ---: | ---: | ---: | ---: |
| Mature | 5 | 2 | 7 | 19.890 |
| Opening | 9 | 3 | 12 | 25.556 |

All fourteen frontier events have exact retained named decision bindings and
valid short-meal arithmetic. Twelve chose forage; their same-action work receipts
report four food and one worker, with actual meal demand seven, six, then five
in each three-event sequence. The two earlier mature events chose
`cofounding_withdraw` and `rest`, with zero-food meals for seven and six.
This separates observed cases without claiming that a different feasible choice
or donor existed. All five famine roots have named victims in exact-parent
population receipts, but no bound character decision or retained meal balance;
the original affected-community/process attribution remains.

Seven focused tests pass (zero failed, ignored, measured or filtered; 0.004
seconds controller time). CLI missing/extra argument refusals pass. This is a
standalone tool: no kernel changes or newly run all-target gate are claimed.
The complete input hashes, source/dependency/build identities, successful process
exits, unchanged complete-owner hashes, incident arithmetic and original-pass
comparison are checked in `independent-review.json`, SHA256
`b9ff714c16412b52c898aa54f22ec48bb6f0b72db2fd906afc33e96011d8b94a`.
The initial completed pass under `build/food-deficit-history-20261125/` omitted
famine victim names; it and its correction note remain intact. Version 2 adds
only the exact-parent historical name join and a correct subject label, leaving
all original incident balances, decisions and counts unchanged.

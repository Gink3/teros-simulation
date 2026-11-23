# History clock boundaries

Rust `history::record` receives a simulation **day** and converts it to clock
seconds once. The reference Godot history writer receives seconds. Copying a
Godot caller's `day * DAY` expression into the Rust call produces a future event
at `day * DAY * DAY`; loading must continue to reject that event.

Card501 reproduced this in an original-scale campaign ending on day331. The
campaign correction is described in [the founding evidence](CooperativeFounding.md#first-invalid-campaign-ending-clock-card501).
Card502 covers five additional callers in `conflict/bandit_plans.rs` and
`conflict/bandit_scouting.rs`: raid observation, returned/lost plan closure,
scout departure, pending camp return and completed report admission. Their
correction changes the day argument alone. It changes no permission, action
selection, claim, packing, meal, transfer, knowledge rule, outcome or validator.
Previously malformed histories are not repaired during load.

A balanced lexical audit of126 direct `history::record` calls finds no remaining
`DAY` conversion in the day argument. This is a direct-call inventory, not proof
of arbitrary wrappers' units. Its report is retained in
`build/bandit-clock-tests/history-boundary-audit.json`.

## Transaction evidence

The new clock regressions use declared named-adult and finite-food domain inputs,
not generated-world population or survival acceptance:

- Actual scout dispatch claims its named work and packs16 food from24. Its normal
  departure meal consumes1; the home group retains8 and the scout15. Population
  splits from2 into1 at home and1 travelling. Both named decision cause and
  worker claim remain. Major archive padding tests sealed history retention;
  that declared padding represents no additional simulated actions.
- An underfunded camp with19 food cannot meet the20-food dispatch threshold.
  The complete transaction world remains unchanged.
- Raid observation consumes a declared already published raid result and records
  the real observer and post-raid facts. Observation moves no additional food
  and advances no decision counter. This is not execution of the preceding raid.
  An uncommitted result remains an exact no-op.
- Returned and lost plans close from declared already published group outcomes,
  retaining the actual history cause without moving stock or reclosing a plan.
  These fixtures do not simulate the preceding journey or mortality.
- The existing successful camp-return scenario now checks both receipt clocks,
  named scout Cai, old travel cause, exact food batches, cold history validation
  and complete native-owner reload. It still transfers6 food to the home's4,
  reunites the scout with2 residents, delivers the report, and dissolves the
  empty travelling group. The existing unavailable-home source fixture is kept.

Cold checks use the complete native document, never a borrowed execution value.
Tests of day-bounded receipts still reject the old double-converted future time.
The declared minimal domain worlds have no census rows; their owner roundtrips
are not a claim of whole generated-world checkpoint validity. Existing broader
native/census/source tests remain independent acceptance evidence.

## Validation boundary

The unchanged parent library reproduces three failing new clock cases and one
passing underfunded refusal. All failures show261273600000 instead of3024000
on day35. Baseline output is retained as `baseline.*`, not included as passing
cases. The five corrected calls pass25cases across7 targeted targets, zero
failed or ignored,120.88s including a fresh build. This includes four new clock
cases, the strengthened existing return scenario, source campaign/conflict
fixtures, campaign clock/authority and group-ownership regressions. Multiple
observations inside a case are not counted as separate tests.

Artifacts are under `build/bandit-clock-tests/` in the isolated
`repair-bandit-history-clock` worktree. Own all-target gate, pinned release and
matched legacy/source controls remain required. The other branches' gates and
original full-world runs do not establish acceptance of this source. Main and
the installed executable remain unchanged.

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


## Completed isolated clock acceptance

Runtime572e29e completes523cases across73targets, zero failed or ignored,
813.27s, then a normal release build586.30s. Its108-input core source is
`19f28d4abaec1cf7b3d6a5897060dbcc1168e573941f407a7a268beced7feae7`.
Pinned release SHA-256:
`ddbe2d671054c0817953e5a4175ade3a796ca952f998c7c9753d38a992e6daf7`.
The terminal controller is inactive. All three complete-input controls pass
fresh validation with exact reference output bytes, matching all stage jobs
and all profiled function counters, and unchanged inputs:

| Control | Actual residents, days | Advance | Peak RSS | Output SHA-256 |
|---|---|---:|---:|---|
| Legacy |1000, day200 through230|55.41s|406104KiB|`39677c954a66144e3abfb2f820c2417cea502e251171b596b0bf826cc48bb0cc`|
| Cooperative V1 |64, day0 through120|2.51s|65052KiB|`e0d4956a45bf8777549fb6a5970a04b33b09411fe766872c79d8cf812fc8ea14`|
| V4, food/work disabled |90 initially,91 at365; all365days|33.51s|70368KiB|`8430c6ac4481bd36bc301522fda2db0d180a724e13add42a73e6dbdda801c920`|

These are compatibility controls with concurrent background work, not a speedup
claim. Reports, complete worlds, profiles, stdout/stderr and GNU time are under
`build/bandit-clock-tests/` in the clock worktree. Output and input hashes and
pinned executable were independently rechecked after completion. Source fixtures
and the actual transaction tests above cover the corrected event paths; preserved
controls alone would not prove those formerly malformed timestamps.

This finishes card502's isolated correction and acceptance. Its code is already
included in the separate66eea80 recovery integration candidate, whose own release
controls and original full-year requirements remain independent. The accepted
planning/clock artifact is now [placed for the workbench](PlanningAdoption.md).
Card501's separate original1,401-person full265day rerun now completes and
fresh-validates, including the actual day331 campaign-ending receipt; see
[the completed original annual evidence](CooperativeFounding.md#completed-corrected-original-mature-annual).

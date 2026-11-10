# Conflict subsystem port status

Source modules assigned: `resident_militia.gd`, `resident_militia_day.gd`,
`resident_campaigns.gd`, `resident_campaign_day.gd`, `resident_clashes.gd`,
`resident_clash_day.gd`, `bandit_plans.gd`, and `bandit_scouting.gd`.

## Implemented so far

- JSON persistence initialization for militia, campaigns, clashes, bandit plans,
  and scouting state, without inventing earlier records.
- Registry, identity, date, cursor and first-order reference validation;
  a real resolved day-53 Godot clash export is checked by
  \`tests/conflict_reference.rs\`.
- Source fallback-choice rules for campaign, militia, and clash decisions;
  militia held-lease permits, held-record lookup, total axe accounting, and the
  seven-day lease constant.
- Pure bandit-plan predicates for enabled state, active plans, stock totals,
  eligible ruins, and current-plan checks against membership, knowledge, and
  roads.
- Bandit plan proposal selection, first-intent creation, departure/cancel state
  transitions, and finite camp food/forage transfers using provenance batches.
- Camp scouting target selection for stale resident reports and direct roads.
- Conflict microstages run in source scheduler order. Campaign reconciliation,
  member decisions, campaign starts and local joining are executable.
- Campaign, clash and militia day work uses persisted `campaign_work`,
  `clash_work` and `militia_work` cursors in `regional_graph.day_work`.
  `conflict::process_job(world, step, day)` advances one source-sized job;
  `run_stage` drains the same cursor to completion for ordinary full-day runs.
  Cursor shape, stage ownership, and legal phase positions are validated.
- Militia and clash action proposals and commits, militia daily transitions,
  seeded clash casualties, gear durability, named mortality and history events.
- Weekly camp scout departure, explicit ration consumption and return admission
  when the travel layer records a camp return. Camp reports are learned by the
  returning group.
- Raid observations are delivered to named participants and retained with the
  active bandit plan. Arrival/starvation receipt binding closes the plan.

## Still incomplete

The Rust conflict module is still partial. Campaign action receipts and militia
command, volunteer, household lending and duty proofs are checked, while the
complete source ledgers for militia property, clashes, combat evidence and
cross-domain workday/casualty history still need more coverage. Scout travel,
observation, failure/refuge handling, and
return when a home camp is unavailable depend on the regional scouting and
mobile-group pipeline and are not yet ported here. Bandit food preparation uses
finite transfers but does not reproduce every shared-work reservation proof;
scout dispatch can now retire only history-confirmed empty dissolved groups
while retaining the source's 64-group headroom.

The current tests cover model initialization, selected proposals, seeded clash
outcomes, a resolved source clash import, camp scouting and return behavior, and
JSON round trips for every campaign, clash and militia work cursor. They do not
yet establish full campaign, militia and clash action-stage parity or all saved
mid-job outcomes. Do not treat this subsystem as accepted until those source
action and persistence fixtures cover the remaining behavior.

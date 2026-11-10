# Conflict subsystem port status

Source modules assigned: `resident_militia.gd`, `resident_militia_day.gd`,
`resident_campaigns.gd`, `resident_campaign_day.gd`, `resident_clashes.gd`,
`resident_clash_day.gd`, `bandit_plans.gd`, and `bandit_scouting.gd`.

## Implemented execution

- JSON persistence initialization for militia, campaigns, clashes, bandit plans,
  and scouting state, without inventing earlier records.
- Registry, identity, date, cursor and first-order reference validation;
  a real resolved day-53 Godot clash export is checked by
  `tests/conflict_reference.rs`.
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

## Remaining gaps

The assigned standalone conflict actions and daily jobs are executable in Rust,
including scout route arrival, report delivery, and the late home-unavailable
fallback. The fallback uses the economy mobile-group route planner for refuge
selection. Source fixtures now cover a resolved clash import and a scout whose
camp becomes ruined after route arrival but before group admission.

Remaining work is parity breadth and import validation: full ledgers and
cross-domain evidence for militia property, clashes, combat casualties and
workday history; more action and saved mid-job fixtures; and source proofs for
bandit shared-work reservations. These are validation gaps, not omitted
execution paths. Scout dispatch retains the source's rule of retiring only
history-confirmed empty dissolved groups while preserving 64-group headroom.

The tests cover model initialization, selected proposals, seeded clash
outcomes, a resolved source clash import, camp scouting including late-home
failure, and JSON round trips for campaign, clash and militia work cursors.
The full source-backed campaign day90→120 continuation compares world state and
history, including militia duty, campaign actions and report delivery. These
fixtures still do not establish exhaustive campaign, militia or clash
action-stage parity or every saved mid-job outcome. These remain limits of the
verification matrix after standalone adoption.

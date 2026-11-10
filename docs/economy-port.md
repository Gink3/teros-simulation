# Economy and mobility port inventory

Reference source: `/home/gink/proj/teros` base `409f9b3f013dbd744aa221779f1a6a3431d8b981` plus the working tree at port time (notably modified `regional_lifecycle.gd`, `regional_scouting.gd`, `bandit_plans.gd`, `resident_*_day.gd`, and untracked `bandit_scouting.gd`). Source changes are intentionally preserved.

This remains a partial port; no assigned simulation module is claimed complete. The implementation executes finite-food, farming, commerce, connections, knowledge, scouting, resident journeys, and mobile-group lifecycle behavior. `process_job` handles source resumable cursors for resident departures, caravans, and per-settlement subsistence, loss, and monthly ledgers. Root owns resource renewal, road lifecycle and ruin weathering.

Every economy-owned scheduler stage and job cursor has an execution handler; the remaining partial-port items below are function-level parity cases and broader scenario coverage, not intentionally disabled economy stages. Regenerate the annual source oracle from the opening world embedded in the checked fixture with `python3 tools/regenerate_economy_year_reference.py`, then run `cargo test --test economy_year_parity`.

| Source module | Status |
| --- | --- |
| `food_support.gd` | Partial: initialization/activation, keyed ledgers, dated flows, willingness, quarterly sustained evidence, capacity, policy preparation/completion, snapshots, validation, explicit ecology, fractional cargo spoilage, source-matched food-day proposals, climate harvest, resident-work validation, meal/storage loss, settlement condition/phase changes, displaced-group migration, and monthly food/forage receipts are implemented. Remaining work is full proposal/commit/state parity over more source-generated scenarios and remaining condition/refuge edge fixtures. |
| `settlement_farming.gd` | Partial: initial kit, climate/season profile, named work proposals, preparation/sow/tend/harvest commits, deterministic yield, spoilage/maturation history, snapshots, and conservation checks are implemented. Broader source action and long-run crop fixtures remain. |
| `regional_commerce.gd` | Partial: household wallets, local order posting/refunds, freshness-based merchant selection, profitability and named seller proposal, purchase and food transfer, finite ration/cargo batches, perishable loss, timed road travel, escrow settlement, return food/population transfer, market notice observation/sharing, action/history receipts, and conservation validation are implemented. Some refusal, stranded/return, and full source proposal/state fixtures remain. |
| `commerce_routes.gd` | Partial: stable shortest-edge legacy path, road observations, round-trip route/ration/delivery indices, bounded routes, blocked-road alternatives, named route revisions, and preservation of purchased delivery/timing tail are implemented. Full persisted revision validation and more source fixtures remain. |
| `commerce_travel.gd` | Partial: metric/fixed policy, cosine-corrected road metres, condition-adjusted duration, stable shortest-day path, and leg observations are implemented. Reverse/timing helpers, path/edge validation, and persisted commerce binding parity need more fixtures. |
| `settlement_connections.gd` | Partial: bounded weekly survey dispatch (including the source `food_reserve >= population * 2` threshold), keyed resident observations ordered into candidate roads, terrain-routed proposals, household timber gathering, tool/labor-backed construction, escrow/road completion, maintenance/upkeep timber, and project cancellation/refund are implemented. Full proposal/snapshot validation and Godot fixtures remain. |
| `regional_knowledge.gd` | Partial: food/housing/condition facts, newest-observation learning, freshness-based lookup, market notice delivery/sharing, and basic validation are implemented. Full source validation remains. |
| `regional_scouting.gd` | Partial: weekly departure, finite allocation, named observation, knowledge/notice transfer, road movement, return, unavailable-home refuge conversion, group reconnaissance, and camp-return handoff are implemented. More contact-policy and food/stress decision fixtures are required. |
| `resident_journeys.gd` | Partial: ten-day food-pressure selection using fresh named knowledge, adult/care constraints, named departure, ration transfer, timed travel, destination admission or return-home routing, and finite food deposit are implemented. Exact refusal/dead-traveler reconciliation and source route/traffic fixtures remain. |
| `mobile_group_supply.gd` | Partial: finite ruin salvage and habitat forage into named group batches, provision consumption/starvation, and source stock renewal are implemented. More exact actor-permit, sequencing, growth/refounding, and source fixtures remain. |
| `mobile_survival_day.gd` | Partial: opening roster and observations, resumable per-group `day_work` cursor, food-first finite supply, habitat renewal, action receipts, and journey dispatch are implemented. More source cursor-resume and state fixtures remain. |
| `bandit_plans.gd`, `bandit_scouting.gd`, `resident_militia*.gd`, `resident_campaign*.gd`, `resident_clash*.gd` | Reassigned to `src/conflict/` by the orchestration owner; no economy implementation claimed. |
| `regional_actions.gd` (assigned stock/condition/road/group formulas) | Partial: finite stock-to-group, group provision consumption/starvation, bandit food raids, settlement food/calendar and condition formulas, and separate named group arrival with ruin history implemented; route-blocked/refuge/refounding and complete proposal snapshot parity remain. |
| `regional_lifecycle.gd` (assigned economy portions) | Partial: daily settlement food/calendar/condition, phase transitions and ruin control transfer/dissolution, severe-stress displaced-cohort departures to the best reachable ruin, famine death, mobile group supply/consumption/starvation, bandit-aware route planning, reachable-ruin selection, blocked-route handling, separate group arrival, growth/birth/refounding, commerce, resident travel, and monthly food/forage history are implemented. Full day-job resume/state parity and edge-case fixtures remain. |

## Remaining execution differences

The following are observed live-run differences, not just missing validators or tests:

- The 16-founder, seed-42, 365-day source replay now matches all five core fields after correcting named merchant knowledge and labor availability, scout batch provenance and return history, local report provenance, and source ordering of mobile groups and roads. This is one validated annual scenario, not proof of parity across every setting or legacy export.
- Economy scouting now delivers reports to current home residents and records `delivered_day` before testing whether the scout can re-enter a full or unavailable home, matching the source return ordering. Returning home, refuge, and camp-return edge behavior still needs source fixtures.

The 90-to-120-day campaign replay is state-exact for `regional_graph`, `regional_plan`, `regional_wildlife`, and `society`; its 1,247 history events also match after normalizing integral floats. The connection-survey receipt, scout travel location, and scout return payload shapes were corrected against this comparison. The annual replay also passes decoded history/chronicle comparisons; compressed bytes are compared by their validated meaning because encoders may serialize equivalent numbers differently.

## Validation gaps

The following are source-function comparison gaps even where the corresponding stage currently executes:

- Broader proposal/commit fixtures are still needed for seasonal farming work, commerce refusal and blocked-route replanning, connection maintenance/cancellation, knowledge expiry, scout refusal/contact policy, and migrant admission/refuge/retirement.
- Resumable imports need fixtures at each job cursor boundary, including legacy payloads without the newer mobile survival and caravan cursors. Food subsistence has a source-generated multi-day fixture, but that does not validate all settlement condition or famine transitions.
- Mobile-group growth, starvation, return, and refounding need source fixtures for named member/permit ordering and finite stock conservation across interrupted days.

These gaps mean the GDScript systems are not yet fully replaced by Rust. Keep execution differences separate from fixture and validator coverage in future updates.

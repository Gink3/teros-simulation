# Residents port inventory

Reference is the Teros working tree based on 409f9b3f013dbd744aa221779f1a6a3431d8b981. Exact source paths, SHA-256 hashes, and function inventories are in [source_inventory.json](source_inventory.json). That inventory records working-tree differences from the commit.

## Status

The resident domain is **partial**. Founder initialization has source fixture parity, reproduction carries named consent and birth state, and some shared choice/welfare/relationship rules are ported. Daily frontier behavior, admissions, household mobility, civic decisions, and institutional evolution are not complete. run_stage returns an explicit error for assigned resident stages that are not implemented; the Rust engine must not treat those as simulated days.

| Source system | Status | Rust location / remaining work |
|---|---|---|
| regional_society.gd | Partial | residents::initialize, decision preparation and action hooks. Action-specific resident policy weights/contexts and complete action consequences are still missing. |
| resident_labor.gd | Partial | members, available_workers, action labor claims. Exact labor authorization and reservation validation are incomplete. |
| resident_reproduction.gd | Ported behavior, parity review ongoing | reproduction.rs: initialization, eligibility, support observations, consent, genetics, gestation, birth ledger, validation. |
| frontier_settlement.gd | Partial | frontier.rs creates declared founder households with exact opening names, weights, family state, contacts, and assets. frontier_day.rs advances named daily choices and core travel/survey/forage/timber/claim/ruin/explore/build actions with finite stocks, town founding, asset transfer, bounded memory, and action/history receipts. Admission and frontier-day parity fixtures remain. |
| frontier_survival.gd | Partial | survival.rs includes initialization, need-first option filtering, access and observation validation. frontier_day.rs applies need-first choice timing, early foraging, daily household meals, underfed-death history, and welfare response; exact starvation-record and full observation parity fixtures remain. |
| frontier_ruins.gd | Partial | ruins.rs includes site eligibility, repair/rebuild quote, claim, finite food/timber access, abandonment, reassessment, and completion rules. Full daily integration and parity fixtures remain. |
| household_migration.gd | Partial | migration.rs handles weekly pressure review, named adult unanimity, known adjacent destination, packing labor, household-owned asset withdrawal, provisions, and departure receipt. Pending-proof validation and source replay cases remain. The distinct mobile-group survival/journey execution at `resident_departures` is delegated to economy. |
| household_admissions.gd, household_admission_day.gd | Partial | Public admission predicates exist; invitation, votes, entry, capacity/food checks, reconciliation, and day jobs remain. |
| household_toolwork.gd, household_toolwork_day.gd | Not ported | Real household-owned tools, skills, meal evidence, labor, and maintenance receipts remain. |
| settlement_development.gd | Partial | `development.rs` proposes and commits household timber gathering and shelter projects with real household assets, skill-eligible labor, tool wear, and action receipts. Admission demand reconciliation, full asset conservation validation, invitation proofs, and parity fixtures remain. |
| resident_politics.gd | Partial | Profiles, preferences, experience, choice modifiers, welfare assessment, bounded food response, and snapshot are in politics.rs; full observation, belief, grievance, and assessment paths remain. |
| resident_organizations.gd, association_day.gd | Partial | Opening contacts, membership lookup/fit, and model initialization are in organizations.rs; association proposals, consent, membership lifecycle and receipts remain. |
| association_leadership.gd, association_leadership_day.gd | Not ported | Election proposals, ballots, terms, reconciliation, and proofs remain. |
| regional_institutions.gd, regional_authority.gd | Partial | Opening model shape only. Municipal proposals, contracts, cash, authority, mandates, and reconciliation remain. |
| contested_authority.gd, contested_authority_day.gd | Not ported | Challenges, declarations, contest pressure, response, withdrawal, and proofs remain. |
| office_handover.gd, office_handover_day.gd | Not ported | Post-clash personal agreement, eligibility, and receipt rules remain. |
| office_seizure.gd, office_seizure_day.gd | Not ported | Local backing, refusal, resistance, succession, and receipt rules remain. |
| resident_embodiment.gd | Partial | Resident identity and export records exist; the source's full person embedding, location reconciliation, and validation remain. |

## Determinism and validation

Founder initialization and reproduction continuation now have persisted Godot reference cases in `tests/fixtures/residents_reference.json`; `tests/residents_parity.rs` compares full resident, frontier, political, contact, commerce, graph, and birth-history state. These fixtures do not establish parity for the unported modules listed above.

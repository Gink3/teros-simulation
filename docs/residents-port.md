# Residents port inventory

Reference is the Teros working tree based on 409f9b3f013dbd744aa221779f1a6a3431d8b981. Exact source paths, SHA-256 hashes, and function inventories are in [source_inventory.json](source_inventory.json). That inventory records working-tree differences from the commit.

## Status

The resident execution paths are implemented; verification covers the specific scenarios below. Founder initialization, reproduction, frontier actions/admissions, associations, and coordinator leadership have persisted Godot reference fixtures. Household departure and the named frontier action set are operational. Association, leadership, and civilian contest review preserve resumable daily cursors. Household admission/toolwork, municipal institutions, office transitions, and portable embodiment are owned by separate Rust domains. Remaining limitations are listed per source system below.

| Source system | Status | Rust location / remaining work |
|---|---|---|
| regional_society.gd | Operational paths, fixture matrix incomplete | residents::initialize, named choice/actor selection, decision preparation, source decision contexts and knowledge proofs, action history, begin/complete hooks, and action-dependent labor reservation are implemented. Tests do not yet cover every source action kind or every imported legacy proof/receipt shape. |
| resident_labor.gd | Operational paths, malformed legacy coverage incomplete | Named member/worker selection, same-day claims, action authorization, held-service checks, and reservation serialization are implemented. Remaining work is exhaustive malformed legacy claim/proof validation coverage, not an identified ordinary labor branch. |
| resident_reproduction.gd | Operational paths, broader coverage pending | reproduction.rs: initialization, eligibility, support observations, consent, genetics, gestation, birth ledger, validation. |
| frontier_settlement.gd | Operational paths, broader coverage pending | frontier.rs creates declared founder households with exact opening names, weights, family state, contacts, and assets. frontier_day.rs advances named choices across rest, travel/survey/forage/timber/claim/ruin/explore/build, admissions, and finite-stock consequences, with action/history receipts. Routine labor refusal is recorded as the source-defined action outcome rather than aborting the day. Nine general frontier fixtures cover days 1, 2, 8, 10, 11, 12, 15, 23, and 29; three full-state admission fixtures cover request, wait, and entry. A 100-resident month and a 10,000-resident first day also exercise multi-household execution; imported legacy-state coverage remains. |
| frontier_survival.gd | Operational paths, broader coverage pending | survival.rs and frontier_day.rs port need-first filtering, observation snapshots, finite access, meals, underfed-death history, and welfare response. Complete frontier fixtures cover the listed day states; longer starvation and recovery scenarios need broader source replay coverage. |
| frontier_ruins.gd | Operational paths, broader coverage pending | ruins.rs includes site eligibility, repair/rebuild quote, claim, finite food/timber access, abandonment, reassessment, and completion rules. The general frontier day fixtures include integration states; exhaustive legacy inputs and unusual failure receipts remain unverified. |
| household_migration.gd | Operational paths, broader coverage pending | migration.rs handles weekly pressure review, named adult unanimity, known adjacent destination, packing labor, household-owned asset withdrawal, provisions, departure receipt, and pending-proof validation. A full source before/prepared/after fixture checks pending-departure JSON round-trip and execution. The distinct mobile-group survival/journey execution at `resident_departures` is delegated to economy. |
| household_admissions.gd, household_admission_day.gd | Delegated | Implemented under `src/households/**`; full request/response/entry fixture passes. Frontier settlement decisions invoke the delegated quote, request, wait, and entry rules; the residents frontier fixture compares all three frontier actions. |
| household_toolwork.gd, household_toolwork_day.gd | Delegated | Implemented under `src/households/**`; household-owned tools, skill checks, meal evidence, labor, and repair receipts have a passing source fixture. |
| settlement_development.gd | Operational paths, fixture breadth incomplete | `development.rs` commits household timber gathering and shelter projects with real household assets, skill-eligible labor, tool wear, admission demand, and action receipts. Wider asset conservation and dedicated development parity fixtures remain. |
| resident_politics.gd | Operational paths, fixture breadth incomplete | politics.rs covers food/shelter observations, grievance and satisfaction changes, bounded food-response belief updates, decision modifiers, preferences/affinity, and snapshots. Independent assessment values are preserved as source-owned observations; the source does not compute them. A combined belief/fear-preservation Godot fixture passes; broader fixture coverage remains. |
| resident_organizations.gd, association_day.gd | Operational paths, broader coverage pending | organizations.rs includes named base/proposal/commit paths for meeting, invitation, endorsement, ratification, and leaving; daily mortality/expiry and source-exact group-based site review run. The resumable association_work cursor, full-day/partial-cursor fixtures, and imported-cursor refusal-advance regression are present. Malformed imported-cursor validation coverage remains incomplete. |
| association_leadership.gd, association_leadership_day.gd | Operational paths, broader coverage pending | leadership.rs includes named nomination, ballot, acceptance, office term, closure history, and resumable leadership_work daily cursor; full-day and partial-cursor Godot fixtures pass. Additional closure-proof and stale-input fixture coverage remains. |
| regional_institutions.gd, regional_authority.gd | Delegated | Implemented in `src/government/**`; resident decision contexts and shared organization/citizen helpers are exposed. |
| contested_authority.gd, contested_authority_day.gd | Operational paths, fixture coverage incomplete | contested.rs includes refused-reform challenge, named declarations, executive response, withdrawal, per-case reconciliation, and resumable contest_work cursor with cursor validation. Dedicated cursor tests exercise empty and nonempty source rosters and resumable continuation; broader full contest transaction fixtures remain to be added. |
| office_handover.gd, office_handover_day.gd | Delegated | Implemented in `src/households/office*.rs`; decision contexts are copied from source proposals. |
| office_seizure.gd, office_seizure_day.gd | Delegated | Implemented in `src/households/seizure.rs`; resident decision preparation calls its source context builder. |
| resident_embodiment.gd | Partial | Portable identity/body validation and distant body-health/death synchronization are in src/embodiment.rs. Live Godot enable/propose/attach/release/local-death operations require TerosGame and scene nodes, so they remain frontend adapter behavior outside the engine-independent simulation core. |

## Determinism and validation

Founder initialization and reproduction continuation have persisted Godot reference cases in `tests/fixtures/residents_reference.json`; `tests/residents_parity.rs` compares full resident, frontier, political, contact, commerce, graph, and birth-history state. `tests/fixtures/residents-frontier-reference.json.gz` and `tests/fixtures/residents-frontier-admission.json.gz`, exercised by `tests/residents_frontier_parity.rs`, compare nine general frontier states plus full request, wait, and entry action states. `tests/fixtures/residents-migration-reference.json.gz` and `tests/residents_migration_parity.rs` check migration preparation, persisted pending state, and execution. `tests/fixtures/residents-scale-100-reference.json.gz` and `tests/residents_scale_parity.rs` run the 100-resident source opening through day30 and compare the complete world and semantic history blocks. Coverage gaps listed above are fixture/legacy-input gaps; they should not be read as known missing ordinary execution branches.

## Births after household migration

A due pregnancy follows its mother's actual residence. A searching or camped
founding household is a valid residence when its ID matches her location and
household membership and its authoritative roster contains her. Delivery appends
the newborn to that existing roster and retains both parents, inherited traits,
name, sex and conception decisions. Mobile households have no regional graph
group population to increment. Settlement/group births retain their existing
census behavior. A missing or inconsistent residence still fails explicitly.

This closes a release replay failure at day 356: Quinn Hazelridge conceived in a
settlement and subsequently traveled with `founders/4`. It does not enable new
conceptions on the trail or remove pregnancy resource/care requirements.

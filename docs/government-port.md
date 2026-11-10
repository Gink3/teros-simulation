# Government port

`src/government` ports resident ratification, finite public treasury accounting,
municipal charters and elections, association sponsored constitutional reform,
and public road repair mandates. The JSON state remains source shaped so saved
worlds retain their civic records and decisions.

The domain exposes `base`, `propose`, `commit`, `reconcile`, `run_stage`,
`validate`, `snapshot`, `contract_for`, and `pay_contract`. Government stage
execution covers daily bill ballots and enactment, contribution transfers,
weekly institutional proposals, due reform voting and incumbent response,
office vacancy, contest and militia reconciliation, and mandate refund/expiry.
Public repair funds stay in escrow until the associated road maintenance
receipt and authorized resident decision are present.

`municipal_reform` retains the constitutional revision basis, active association
sponsorship, coordinator proof, program policy, incumbent mandate, and actual
resident response. An accepted amendment changes the polity and faction template
without changing the office term or creating funds.

The current validator checks civic collection bounds, financial conservation,
retained ballot provenance and deterministic action IDs, constitutional basis,
association origin and signature evidence, incumbent response consistency,
mandate funding, and live polity control. Snapshot support emits municipal
policy and current contest, militia, and campaign counts.

Validation includes six government reference cases and the integrated all-target
gate. Direct Godot fixtures cover charter enactment, public contribution, accepted
and refused reform, and delegated office handover/seizure. Refused transactions
continue without spending resources; ballots retain the recorded civic place
when a voter belongs to a mobile group. Broader road repair mandate, autonomous
expiry and malformed historical proof fixtures remain coverage gaps.

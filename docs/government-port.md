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

Validation so far: `cargo check --lib` passed before the conflict cursor adapter
change. Direct Godot fixtures pass for charter enactment, public contribution,
accepted reform, refused reform, and office handover/seizure. The complete civic
test suite is still needed for road repair mandates, autonomous reform expiry,
and malformed historical proof coverage.

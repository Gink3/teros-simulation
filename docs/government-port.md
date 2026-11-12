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

## Authority-contest transaction repair

The native civilian contest path now uses the incumbent's current constitutional
platform when calculating loyalist support. An explicit declaration/response
weight replaces the default (including zero), rather than imposing a minimum.
A resisting executive moves the case to `resisting`; concession vacates the office
and retains the complete case in the polity's resignation history. Withdrawal
records the challenger's fixed `withdraw` choice. Weighted signatures include the
original weights and deterministic draw; unweighted signatures omit those fields.

Receipts use the common civic recorder so the actual action ID and site chunk
remain available to decision/history inspection. Outcomes retain the full case,
named challenger/incumbent and process description; declarations retain their own
signature rather than copying an ever-growing case. This repairs future native
transactions; it does not reconstruct missing evidence in older saved receipts.

`tests/contested_transactions_reference.rs` compares ten controlled source
transactions, directly and after a JSON round trip: opening, default/zero/override
allegiance, default/resisting/conceding response, withdrawal, a stale response after
another resident's declaration, and a voluntary refusal. It compares fresh
proposals, results and every captured plan/graph/society/history field, independently
checking compressed blocks before comparing all decoded rows. Eight additional
source vectors check absent/zero/negative/positive challenge/withdrawal overrides.
Stale/zero-weight proposals spend no labor; a voluntary refusal can retain the
actual resident decision. These are bounded political cases, not annual political
or high-population acceptance.

Regenerate the fixture with:

```sh
python3 tools/regenerate_contest_reference.py
cargo test --test contested_transactions_reference
```

The checked exporter in `tools/reference/` is reference tooling only. It is copied
into ignored `build/` and runs against the sibling source project without editing
its rules. Production execution remains Rust only. The fixture records the source
commit, hashes of all source scripts/tests (including existing local changes), and
exporter hash. Its unchanged `contested_authority.gd` reference hash is
`5203dde6e7bd0522d43ab9a870d4a8b6d479d032f3a316e2f3e621df409289e7`.
Source generation aborts on engine/script errors, missing cases, changed source or
timeout instead of accepting a partial oracle.

The repair's integrated gate passed 306 tests across 51 targets (0 failures/ignored)
in 314.463s; the release build completed in 379.981s. The optimized diagnostic runner
matched all ten reference transactions, including every captured state field and
independently checked historical blocks (1.440s including startup/teardown;
233080KiB peak RSS). An actual 1000-resident day200-to201 continuation produced
byte-identical full exports before/after, with identical stage jobs and selected
function call counts. Inputs remained unchanged. End-to-end observations were
11.907s/10.904s with 874904/875432KiB RSS; these single observations under concurrent
load establish compatibility, not a performance improvement. The corrected run's
setup/simulation/final validation/publication/teardown were 4.565/.865/4.229/.697/.453s;
setup includes 1.287s read/parse and 3.278s initial validation.

Execution source fingerprint:
`e3b7aff32b73ffa2ee46952b700fc4c8d7f10bf69520aeffbbacbbda864c4db0`;
release executable SHA256:
`fd0eea9eec345eb4892491578a630438ca7b21766bf53b4a6c9ec3eb81b53666`.
Detailed commands, source/reference provenance, failure reproduction, profiles and
release comparisons are retained under ignored `build/contest-transactions/`.
The separate 10000-resident annual run uses the earlier pinned engine; its success
would not establish acceptance of this correction. Broad political/scaling work
remains open on cards 375/435.

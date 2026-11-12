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

## Contest closure observations

Reconciliation preserves the reference's reason precedence: an expired deadline,
ended association sponsorship, a changed citizen roster, changed municipal control,
a replaced or expired incumbent, then another constitutional/office-mandate change.
The closure still records the current leader/coordinator names, constitutional
revision, citizen roster and individually unavailable sponsors. It retains the
original opening decision as its cause and does not invent another actor decision
or a new election/war. Repeating reconciliation does not duplicate the outcome.

Regenerate the separate closure reference with:

```sh
python3 tools/regenerate_contest_reference.py --suite closures
cargo test --test contested_closures_reference
```

Ten source cases exercise live/exact-deadline/expired contests, an actual recorded
`association_leave`, controlled changes to citizenship/control/office/term/policy,
and simultaneous sponsor loss/deadline expiry. The controlled observations isolate
invalidation guards; they are not end-to-end valid-world death, conquest or election
scenarios. Direct/reloaded reconciliation and a persisted phase-zero job compare
all captured state and independently checked historical blocks. These bounded
checks do not replace longer political scenarios on cards 374/375.

Closure repair validation: the integrated gate passed 308 tests across
52 targets in 319.759s, with no failures/ignored tests;
release compilation completed in 381.660s. The optimized diagnostic
runner matched all ten eight-person controlled cases, directly, on repeated
reconciliation and at the phase-zero boundary, checking the complete captured
state/history (2.955s end-to-end,
411740KiB RSS). The earlier transaction fixture also regenerates
byte for byte with the extended exporter.

Matched day200-to201 exports of the world founded by 1000 residents remain byte-identical,
with identical stage jobs and profiled function call counts; inputs are unchanged.
One before/after observation took 11.853s/
11.858s, peak RSS 875700/
875552KiB. These are compatibility observations under concurrent load,
not a claimed speed improvement. Corrected run phases: setup 5.466s,
simulation 0.941s, final validation 4.409s,
publication 0.544s, teardown 0.401s. Setup includes
1.490s read/parse and 3.976s initial validation.
Source fingerprint `0194a0efbd83bde988cc7f2a219db81e785e7f2c82c8465e94f596022c8836f5`;
executable SHA256 `665becbea709524d7798bad2a433d1b3a53fcce2e5e7355b04a83eb048d0e1e1`.
Commands, profiles and source/build identity are in ignored
`build/contest-closures/`. The separate pinned annual run predates these fixes and
remains distinct from their acceptance.

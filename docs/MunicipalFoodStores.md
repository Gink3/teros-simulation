# Voluntary municipal food funding

`government::food_stores` implements private-owner contributions to a separate,
perishable municipal food account. Automatic civic participation, shared-store
consent and public withdrawals remain on Teros card #513. See
[municipal allowances](MunicipalFoodGrants.md) and
[addressed notices](MunicipalFoodNotices.md) for the separate approval and
communication contracts.

## Ownership and the contribution transaction

`prepare(world, settlement, actor, quantity, retained_meals)` observes current
municipal authority and the private household's actual founding receipt. The
constitution must preserve private household ownership. A legacy site without
`owner_household` can establish title through its unique original named building
receipt; a present conflicting owner field cannot. Shared foundations and mixed
household settlements require their own consent contract.

A present adult owner chooses `give` or `keep` from saved `public_food_give` and
`public_food_keep` weights. Missing preferences do not imply consent. Preparation
changes nothing. `contribute` reconstructs current facts, rejects stale input and
spends real person-day labor, action capacity and a decision counter. It requires
a genuine pending scheduler day before the monthly close, the settlement's
actual daily meal, and sufficient food after retaining the specified buffer for
every resident. The entire current period food balance must reconcile.

Giving debits private `food_reserve` and credits period `ledger_transferred`.
Lifetime `public_food_given` is an audited subset of that flow. Exactly the same
quantity enters `society.institutions.food_stores`. Keeping records the paid choice
without funding a pool. Neither choice changes the coin treasury, beneficiary
inventory, consumption, hunger or reproductive food support. Unexpected errors
after mutation mark execution failed.

A charter, office or food allowance does not authorize taking private stores.
Existing private-delivery terms also reject municipal authority; these contracts
cannot be substituted for one another.

## Storage, time and replay

Pools record donated, released and spoiled food, enforcing
`donated - released - spoiled = food`. Actual subsequent day-open jobs apply the
ordinary food-support decay rate, retaining fractional spoilage. Empty pools
produce no daily zero-effect events. Decay spends no resident work and cites the
actual prior pool transition as its physical cause.

The first paid contribution declares `municipal_food_stores_v1` under the strict
municipal grant history header. It creates no ballot or allowance. Funding and
grant ballots can begin in either order and keep their own first-event anchors.
Absent declarations preserve the existing serialized behavior; unsupported old
readers must refuse the added contract.

`load` derives accounts from actual history. Named decisions commit to complete
before/after payloads. Replay joins original founding, civic authority and meal
evidence; binds source time, cause, municipality, region and attribution; rejects
duplicate decisions; and reconciles stored pools and lifetime markers. Decay
locations bind to the preceding physical transition. Tests that rewrite history
must edit durable blocks/tails as well as the recent display ring, because durable
records take precedence over that ring.

Native export, clone and reload must retain complete `NativeDocument` ownership.
A borrowed execution Value omits older census rows and cannot be exported as a
complete world.

## Remaining physical integration

Existing private-store receivers support searching/camped frontier households.
Settled residents instead need an explicit receiving settlement store. Future
public delivery must bind effective original approval and actual addressed
knowledge, independently choose acceptance, spend receiving work, recheck current
rights/location/roster/stock, debit finite public food and consume its allowance
cap once. Settled incoming food credits `food_reserve` and `ledger_received`;
ordinary later subsistence supplies nutrition effects.

Admission entry preserves actual adult votes, before/after stocks and carried
food deposited into the settlement in durable `frontier.household_admitted`
receipts. Household depot accounts separately track axe, tool uses and timber,
not current private food shares. Shared funding must join founding and admission
evidence to current living households and obtain new named consent. Old entry
votes, founder labels and municipal control alone grant no new gift permission.

Aggregate storage also needs integration before automatic accumulation. Existing
`economy::food_support::food_day` computes capacity against `food_reserve`, excluding
the separate public pool. A contribution conserves total food at transfer, while
subsequent production and public holdings must share supported site capacity.

The retained day-90 request control has four single-household towns, two adult
citizens each and no municipality. The existing charter threshold is three adults;
preserve that control unchanged. The separate cooperative day-120 export has
three actual municipalities with 4/4/6 adults and 2/2/3 resident households. Their
shared stores provide a natural integration case after collective consent is
implemented. Input hashes and Rust-derived observations are recorded in
`build/public-food-stores-20261125/natural-municipal-integration-input.json`.

## Verification and limits

Run the bounded component profile during edits:

```sh
CARGO_PROFILE_TEST_DEBUG=0 CARGO_PROFILE_DEV_DEBUG=0 CARGO_INCREMENTAL=0 \
  cargo test --locked --lib government::food_stores::tests -j1 -- --test-threads=1
```

The required integrated command uses the same environment and
`cargo test --locked --all-targets --no-fail-fast -j1 -- --test-threads=1`.

The focused `government::food_stores::tests` profile passes nine cases in 29.54s
(0 failed/ignored/measured, 487 unrelated library cases filtered). These exercise
real charter enactment, later post-meal spare work, conservation, consent,
refusals, tampering, ballots in either order, spoilage and complete ordinary/native
partial-reload continuation. The civic fixture is a source snapshot wrapper,
without a standalone CLI world envelope. Only the new contribution/ballot
preferences are configured; original food, work claims, ages and dates are intact.

The isolated normal release builds in 573.87s. Its 153-input runtime identity is
`48290819b13ebf1d29f847abed4f5928348c9a13f83e55358f6ff7628cf02ce4`;
binary SHA-256 is
`80176965986246d29410cbea011cba0a5df79e7148aae3890b61125b128128c0`.
It validates the unchanged day-90 CLI control. The installed engine remains
unchanged.

The repeated explicit funding scenario gives byte-identical complete owned
snapshots across debug and release, including 35 real daily calls from pending
day 66 through completed day 100. Three units enter public storage; one spoils
and two remain. Ordinary, native and partial-reload paths agree. The actual prior
optimized grant reader accepts the original control and refuses the new funding
component. These are component/profile checks, not additional independent cases,
automatic dispatch, standalone component CLI validation or production benchmarks.
Details and hashes are in
`build/public-food-stores-20261125/cross-profile-funding-review.json`.

With municipal funding undeclared, all three existing natural request controls
(seed 42/43/44) retain byte-identical complete 90-day exports. Their request and
response counts remain 2/0, 0/0 and 2/0. These preserve the original negative
outcomes; they demonstrate no new municipal behavior or survival improvement.
Hashes and actual partial-reload workloads are retained in
`build/public-food-stores-20261125/completed-seed-preservation.json`.

The corrected locked all-target gate passes 945 cases across 95 Cargo targets
(93 nonempty), with zero failed/ignored/measured/filtered cases. Test execution
totals 3455.01 seconds; the complete command takes 1:01:54 including compilation.
These overlapping checks and builds are not production benchmarks. The verified
281-input manifest and all expected targets are bound by
`build/public-food-stores-20261125/independent-review.json`, SHA-256
`cf8e4373af0df15e1b67c4ab8080bcbee5dd0ab78517b45730d817e6da2d3a7a`.
This accepts the explicit funding component; card #513 remains In Progress.

The earlier interrupted gate, invalid display-only probes, actual durable-source
counterexample and initial old-reader link failure are retained in that artifact
directory. The corrected old-reader probe uses the saved library's required
ThinLTO flags.

Original annual controls remain fixed at 1,401 initial residents: mature day 100
plus 265 days and opening day 0 plus 365 days, with original H1/R16/aid rules,
profiling flags and 100-day checkpoint cadence. The pinned release reads and
validates both unchanged inputs at the correct starting populations/dates.
`original-annual-control-protocol.json` and `original-annual-input-checks.json`
record this preparation. No annual days were run by those input checks. Complete
original-horizon outcomes and matched phase/RSS acceptance remain outstanding.

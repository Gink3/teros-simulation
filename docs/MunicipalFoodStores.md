# Voluntary municipal food funding

`government::food_stores` implements private-owner contributions to a separate,
perishable municipal food account. The explicit
[collective contribution API](MunicipalCollectiveFood.md) adds paid individual
consent for shared private reserves. Automatic civic participation and complete
public-delivery acceptance remain on Teros card #513. The
explicit [collection API](MunicipalFoodDelivery.md) has separate validation. See
[municipal allowances](MunicipalFoodGrants.md) and
[addressed notices](MunicipalFoodNotices.md) for the separate approval and
communication contracts.

## Ownership and the contribution transaction

`prepare(world, settlement, actor, quantity, retained_meals)` observes current
municipal authority and the private household's actual founding receipt. The
constitution must preserve private household ownership. A legacy site without
`owner_household` can establish title through its unique original named building
receipt; a present conflicting owner field cannot. Shared foundations and mixed
household settlements use the separate collective consent contract.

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

## Shared physical storage

New funding declares `municipal_shared_storage_v1` as a nested storage contract.
Public holdings and private reserves occupy the same physical capacity. With food
support enabled, the existing housing rule supplies 90 food places per housing
place. Public food retains its allocated space; ordinary settlement subsistence
uses the remaining capacity. This never makes public holdings available for a
private meal. Without food support, the legacy capacity floor preserves the
combined opening stock rather than granting a second storage allowance.

Day-open public decay also removes any public overflow beyond supported capacity.
When multiple public accounts occupy one site, stable polity order allocates that
capacity once. Receipts distinguish `storage_overflow` from ordinary fractional
spoilage while retaining total `food_spoiled`; neither loss consumes labor.
Private food-day receipts include `public_food_held` and `shared_food_capacity`.
An exclusive subsistence pass builds a verified public-stock index once; the index
is never serialized or reused across public calls or reload boundaries.

Previously funded saves without this nested contract keep their exact original
behavior. `government::food_stores::storage::enable(world)` explicitly upgrades
one at a completed-day boundary, preserving residents, supplies, historical rows
and random counters. This is a Rust API, not a workbench or CLI control. Activation
date and history cursor bind subsequent contributions and capacity transitions;
old receipts remain valid. Unknown, future-dated and foreign declarations fail
before scheduler work mutates. Readers lacking the contract must reject it.

## Remaining physical integration

Existing private-store aid remains separate from the explicit public collection
API. Public collection binds original approval/knowledge, independent receiving
choice and work, finite public stock, cumulative allowance usage and actual
receiving accounts. Settled incoming food credits `food_reserve` and
`ledger_received`; ordinary later subsistence supplies nutrition. Complete frontier
collection and automatic orchestration still require the
acceptance described in [public food collection](MunicipalFoodDelivery.md).

Admission entry preserves actual adult votes, before/after stocks and carried
food deposited into the settlement in durable `frontier.household_admitted`
receipts. Household depot accounts separately track axe, tool uses and timber,
not current private food shares. Shared funding must join founding and admission
evidence to current living households and obtain new named consent. Old entry
votes, founder labels and municipal control alone grant no new gift permission.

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
  cargo test --locked --lib government::food_stores -j1 -- --test-threads=1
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

## Shared-storage validation in progress

The expanded food-store profile, including explicit overflow reporting, passes
15 cases (0 failed/ignored/measured, 487 unrelated library cases filtered), with
58.64 seconds of test execution and 2:23.08 for compilation plus execution. This includes six shared-storage cases:
finite capacity without private meal credit, deterministic multi-pool overflow,
complete ordinary/native/partial-reload continuation, malformed-declaration
preflight, activation binding, and the unchanged 35-day legacy funded continuation.
The latter retains complete snapshot SHA-256
`ff07e47e88edfcf1580c3fae5707dbdaeba87b8e164d34d545c234f08cf8ca53`.
The current normal debug library also completes the explicit funding scenario
through completed day 100, after 35 actual daily calls. Complete ordinary,
native-owned and partial-reload snapshots agree. The actual previous optimized
funding reader accepts the unchanged legacy funded snapshot and refuses this
new storage contract. The earlier helper link error is retained alongside its
corrected closure-based build. These are component checks on a source snapshot,
not a standalone CLI world or long-run acceptance. Evidence is retained in
`build/shared-food-storage-20261125/component-debug-review.json`.

The isolated normal release compiles in 582.64s while the integrated tests run.
Its 155-input runtime identity is
`78e3e3f3bca3592590d311cd0a1953281b5a1d942e1c6dfc50d8951980fba2fd`;
binary SHA-256 is
`d05603e82d31301e35bebcc7ec6d15bdac2feda0a1c605ab1bed472f6902e121`.
These overlapping operations are not matched performance measurements. The
controller's later release step is a cached confirmation, recorded separately
from this actual cold build.

The new locked integrated all-target gate passes 951 cases across 95 Cargo targets
(93 nonempty), with zero failed/ignored/measured/filtered cases. Test execution
totals 3542.59s; the complete command takes 3809.39s including compilation. The
289-input frozen manifest and the normal release are verified by
`build/shared-food-storage-20261125/independent-review.json`, SHA-256
`a803e1c7dde205670d4498800b31a5006dbf03067355df93a96f2e76183d3eac`.

Debug and release produce byte-identical complete funded snapshots and the
35-real-day continuation through completed day100. The actual previous funding
reader accepts its original legacy funded control and refuses the shared-storage
contract. All three retained seed42/43/44 90-day CLI worlds preserve their exact
original exports and negative response outcomes. Cross-profile evidence is in
`build/shared-food-storage-20261125/cross-profile-review.json`, SHA-256
`efcab90fffe876564eda9881941bb2371a20cf809041e173e1cdce6780006bdb`. The civic wrapper still lacks a standalone
CLI envelope. These checks accept shared physical storage, not public delivery,
automatic civic participation, original annual outcomes or matched performance.
Installed and prior pinned releases remain unchanged. Card513 stays In Progress.

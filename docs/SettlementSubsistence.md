# Resident-led settlement subsistence

This is the proposed next Rust extension under Teros card 317. It is not an
implemented policy, a new default or acceptance of the broader economy. The
accepted recovery model and all original outcomes remain unchanged references.

## Evidence and current boundaries

[Recovery calibration](RecoveryCalibration.md) records complete original years,
including the negative opening result. Nine late opening frontier deaths follow
actual named forage decisions yielding four food for five to seven dependents.
Four settlement famine roots have affected-community/process attribution without
a character order. Increasing the optional-rest penalty cannot supply missing
food, make an absent adult available or grant access to another household's kit.

The current [food pass](../src/economy/food_support.rs) consumes finite reserves,
records actual gathering/harvest/spoilage and updates settlement condition.
`advance_settlement_loss_selected` checks ten-day stress boundaries, attempts
`dispatch_displaced_group`, and otherwise records a famine death when reserves
are empty. Displacement currently chooses a qualifying ruined destination from
aggregate conditions. These are existing rules, not evidence of a new weighted
household migration decision. The named population projection preserves actual
victims; it must not be rewritten to fabricate consent or an order.

[Commerce](../src/economy/commerce.rs) already supports bounded funded food
orders, dated notices, real travelers, escrow, physical cargo and provisions.
`propose_order` requires a connected viable settlement, its actual household
wallet, an available eligible worker and no existing open order. A proposal is
not a delivery. Reuse these authorities and receipts rather than introduce a
second treasury, free food, guaranteed demand fulfillment or synthetic merchant.

## One model of access, several independent decisions

Introduce a separately versioned opt-in `settlement_subsistence_v1`, requiring
the existing finite-food and resident systems. Leave absent declarations on the
original rules; loading never upgrades a world. Activation must be explicit at a
completed boundary, with invalid dependencies and partial cursors rejected before
mutation. Save the version and calibration parameters; no production values are
selected by the original seed's survival count.

A current observation distinguishes the following quantities for a named group:

| Quantity | Meaning | Authority |
|---|---|---|
| Owned accessible food | Physical stock usable here now | Actual owner/location/withdrawal rights |
| Public accessible reserve | Shared food allowed by current membership/policy | Current settlement stock and access rules |
| Reserved stock | Committed stock unavailable for a new promise | Existing escrow, cargo and provision claims |
| Potential local food | Finite accessible habitat and eligible labor capacity | Fresh habitat, tools, fatigue and claims |
| Incoming cargo | A real funded shipment, with route and arrival uncertainty | Existing contract and traveling group |
| Planned production | Conditional future output | Intention and actual crop state; never inventory |

Do not add these columns indiscriminately. A unit can appear in one physical
account only; public-access capacity is a right to an existing reserve, not
additional stock. Claims on the same crew or food cannot support two alternatives.
A person who is traveling, dead, dependent or already allocated is not an
available gatherer. Separate one-meal feasibility from a longer reserve forecast;
unknown route completion cannot certify tonight's meal.

A household's actual speaker considers obtaining permitted food, gathering,
buying, requesting help, joining another household or relocating when those
ordinary actions are available. A settlement's authorized speaker can consider
procurement, shared reserves and group priorities through its existing mandate.
The merchant independently chooses whether to accept and supply a contract.
A receiving household independently agrees to admission or aid. A leader cannot
spend private money/tools or appoint another household's labor without authority.
These decisions use personal weights and current facts; refusal, differing
preferences, required rest and failed attempts remain possible.

Keep the existing person-day labor budget. Preparing an offer is not doing work.
Any new help/admission transaction must bind both parties' actual authority,
finite transfers, location and dependent roster; children must not gain a
synthetic adult worker or be moved by a nonexistent consent record. Revalidate
at commit, after real movement, births/deaths, contracts or prior allocations.
Persist refused/stale requests with reasons without turning them into executed
orders or silently consuming another party's action slot.

## Consequences and historical cause

Starvation and spoilage are consequences, not choices to harm a resident.
Record the actual meal allocation, shortage, affected named people/group and
physical causal chain. Where an earlier real decision contributed, link that
retained decision/work/transfer receipt; where the cause is resource exhaustion,
weather or missing information, state that explicitly. Do not require a fabricated
character decision merely to attach a name to a famine record.

Replace automatic displacement only within the new policy: an actual authorized
resident/group must choose a destination, fund provisions and execute departure.
If nobody chooses or can afford a viable action, preserve the possibility of
hunger, failure and death. Arrival, household admission and allocation of shared
stores remain separate transactions. A ruined site is an option with observed
resources and access conditions, not a universally safe escape destination.

Persist observation, actual speaker, options/weights, uncertainties, chosen
request, consent/mandate, work/transfer results and meal allocations. Historic
views use retained facts rather than the current roster. Review an ongoing
intention through real named decisions; do not schedule a hidden guaranteed
foraging or delivery sequence. Reuse existing archive integrity and replay
binding so records survive bounded rings and remain valid after cold reload.

## Delivery and verification

First add a Rust read-only access report over complete native-owned checkpoints.
It should expose named residents/groups, reachable physical accounts, actual
meal deficits, crew constraints and contract uncertainty. Cross-check it against
the retained opening/mature death receipts and all living households, not just
victims. Label unavailable or unrecorded rights as unknown; never infer food
access from world production totals. This report supplies the integration facts
for the decision model and a reproducible baseline, not a completed survival fix.

Then implement one shared observation/feasibility binding, followed by the
versioned decision/transaction integration and durable outcome replay. Bound
observations to current indexed site/household/contract records; do not add a
whole-world planner, daily global graph search or unbounded future simulation.
Profile the observer, decisions, commits, validation and full save/load lifecycle
separately. Require measured bounded work before expanding lookahead.

Acceptance requires meaningful public-boundary cases for inaccessible private
food, reserved cargo, insufficient labor, tired/traveling adults, dependent
admission, uncertain deliveries, stale rights, refusal and competing claims.
Exercise an actual named procurement/delivery/meal sequence and an actual
consenting relocation/admission sequence, plus failure with no safe alternative.
Check conservation and single labor use, all people and archived receipts.
Complete native-owner partial save/reload must equal independent ordinary
execution with all older census rows. No borrowed execution Value may be exported.

Freeze normal seeds and both original population/horizon controls before tuning.
Preserve all original recovery outcomes and disabled outputs. Run the full
all-target gate, pin a normal release and validate complete output worlds.
Compare population, individual deaths, food access, actual work/commerce and
cause attribution; more food or fewer selected victims alone is not acceptance.
Document mixed outcomes and costs. Runtime integration and installation require
separate evidence; this design does not complete card 317 or promise survival.

## Initial current-stock reader

`examples/settlement_food_access.rs` provides the first read-only baseline:

```sh
cargo run --locked --release --example settlement_food_access -- \
  /path/to/world.json > build/food-access.json
```

It reads the whole file into `NativeDocument` and observes current state through
`with_world`. It never serializes the borrowed execution world, advances a job,
activates a policy, changes stock or grants access. The report records the input
hash/size, reader-source hash and analysis-kernel build identity separately.

Every living named resident appears once, grouped by recorded household and
physical location; residents without a recorded household remain visible.
Adult age, recorded labor claim/day, party fatigue, underfeeding and travel are
facts, not a work-eligibility certificate. Current party food is compared with
one food unit per living household member before any future acquisition, but
that arithmetic is explicitly not a guaranteed executable meal or forecast.
A split household does not become a single work crew by appearing in a group.

Site reserves and mobile provisions remain separate account observations.
Provision batches partition a group's balance and are not additional stock.
Open food orders show issuer, remaining demand and escrow without crediting
food or guaranteeing arrival. No cross-account food total is produced, and no
household is credited another owner's reserve. Withdrawal rights, actual offered
crews, contract fulfillment, current meal allocation and historical causes remain
unresolved by this initial reader. The rights/feasibility binding and the
subsequent decision integration above are still required.

Use the pinned CLI validator separately. This analysis reader rejects invalid
recorded quantities, impossible birth dates and missing required top-level
registries, but is not a replacement for whole-checkpoint semantic validation.
Its focused tests cover outside reserves/orders/cargo, split households and
claims, missing household/account information and malformed input quantities.
It does not introduce or accept `settlement_subsistence_v1`.


The initial reader passes four focused example cases (zero failed or ignored),
plus explicit no-argument/extra-argument refusal checks. It is compiled separately
against the unchanged own-gated `94ce2317` debug core; these checks do not claim a
new whole-runtime all-target gate. Actual whole native-document reads cover the
complete mature and opening annual saves: 1,403 and 1,394 living residents,
respectively, each appearing exactly once across 250 households. Physical-location
partitions contain every living member once; neither world has an unassigned
living resident. Both complete input hashes remain unchanged.

Debug full-file reader wall times are 37.95s (mature) and 49.77s (opening), not
release performance measurements. The generated reports are separate artifacts;
no large world is parsed by the Python control/check script. Provenance, library
hashes, compiler/test/usage logs, full reports and comparisons are retained under
`build/settlement-food-access-tests/`. The mature report includes 148 separate
site-reserve accounts, 212 group-provision accounts and 57 open orders, without
adding them to household stock. Established households can retain a frontier
party record: its low carried-food number alone does not establish hunger or
access to settlement stores. The report is an initial observation baseline;
rights, actual meal feasibility, historical causal joins and policy execution
remain unfinished under card 317.

## Recorded wild-food permission

The reader now adds `current_wild_food_rule` for each household, reusing the
existing public `residents::ruins::food_available` function rather than a second
copy of its access rules. This is the first resolved resource-permission boundary;
it does not resolve stored-food withdrawal, work eligibility or meal safety.

For a valid active searching/camped party, the rule uses the first settlement at
its recorded chunk, exactly as execution does. An eligible ruined site or a site
with common wild-food access exposes that site's finite `forage_stock`. A private
occupied site can expose zero, even if the underlying habitat or a later
co-located site has food. In the absence of a settlement it observes recorded
patch food. Settlement `food_reserve` never enters this amount. Ruin eligibility
retains actual owners, frontier claims, occupants and incoming-group constraints.

The report distinguishes a successfully observed rule returning zero from an
unconfirmed missing/invalid source and a nonapplicable established/dissolved
party. It retains the source stock and its recorded date. It does not refresh
habitat, forecast regrowth, appoint a crew, resolve travel or issue a withdrawal.
A dated snapshot is not a reusable execution certificate. Every action must
recheck its current stock, permissions and actual worker/meal boundary.

Five additional tests exercise real public resource boundaries: common forage
matches an actual withdrawal on a separate state copy while leaving the granary
and underlying patch untouched; the first private site blocks patch/later-site
fallback and a changed rule is freshly observed; ruin access changes when an
owner or foreign claim returns; habitat observation matches actual depletion;
and invalid/inactive sources cannot become zero-food permission certificates.
Together with the four initial cases, these are nine distinct example tests,
not a new full-runtime acceptance gate or a simulated survival improvement.
Original baseline reports and the new reader's evidence remain separate.


The nine-case check and both complete annual reports pass against the same
unchanged debug kernel. Mature and opening current-state reads take 38.58s and
43.89s; these are not release speed comparisons. All 1,403/1,394 living residents
remain represented once, each world's complete input hash is unchanged, and an
independent comparison verifies that removing only the new rule field leaves
every initial observation exactly equal to the preserved first reader's output.
All observed resource quantities are bounded by their selected source stock.
The mature result has 121 observed active-party resource rules and 129 established
households explicitly outside that rule's scope. The new compiler/test/usage
logs, source/library/executable hashes, both full reports and read-only comparison
are under `build/settlement-wild-access-tests/`, separate from the initial
reader's evidence. No runtime policy, installed executable or actor decision
changes; stored-food access and executable meal/crew feasibility remain pending.

## Recorded forage labor

`current_forage_labor` now observes the full source-selected adult, skilled crew
from the authoritative household roster and current physical membership. It
reuses `members_in_state` and `worker_available_in_state` for actual roster,
location, labor-claim and held-service rules. Skill and age select the same forage
candidates as current frontier execution. Duplicate/foreign roster entries and
invalid ages/skills leave the observation unconfirmed.

The reader retains the complete selected crew plus the unavailable subset. One
claimed or held worker blocks that complete crew; it is never silently replaced
with a smaller crew whose quoted work inherits the original crew's resources.
Travel, fatigue requiring rest, empty skilled crews and future/invalid labor
clocks remain separate blockers. Nothing reserves labor or appoints a speaker.

This is explicitly a recorded-day observation. A completed-day save often has
workers who already used that day's work slot. The reader does not advance a day,
reset claims, anticipate a birthday, finish travel, reduce fatigue or claim that
tomorrow's crew is available. Even when its recorded crew conditions are met,
resource rights, real offered actions and an actual meal still require fresh
checks at the execution boundary. No food yield or survival outcome is promised.

Four additional tests cover physical absence/children/dead members, one claimed
worker blocking the unchanged full crew and dated claims, actual militia held
service versus travel/required rest, and invalid rosters/skills. Together with
the earlier cases this is thirteen example tests, separate from the accepted
runtime gate. The existing settlement food pass already calls named weighted
`prepare_decision_with_physical_roster` through `food_work_with_roster`, caps
production by actual accepted labor, records the decision and checks labor before
food publication. The later aggregate displacement/loss process is the remaining
agency boundary; this extension should reuse existing food-work decisions rather
than replace them with a parallel collection mechanism.


All thirteen focused tests pass with zero failed or ignored; invalid CLI arity
still refuses explicitly. Both full native-owned annual reports complete, with
all 1,403/1,394 living residents represented once and input hashes unchanged.
An independent read-only comparison removes only the added labor field and
checks every preceding observation against the retained resource-rule reports.
Every selected crew is unique and sorted, unavailable workers remain a subset,
and blockers agree with the recorded-condition result. Full-file debug reader
wall times are 42.11s mature and 42.63s opening; these are not
release performance comparisons. Build/library/source/executable identities,
focused tests, CLI refusals, complete reports and comparison remain under
`build/settlement-labor-access-tests/`. No new whole-runtime gate, policy
activation, installed binary change or resolved meal safety is claimed.

## Dated support coverage by household status

The standalone Rust diagnostic [food_access_coverage.rs](../tools/food_access_coverage.rs)
groups every living named resident by recorded household and the existing
frontier-only aid policy's status boundary. It distinguishes current full,
partial and zero accumulated support from stale, missing and uninterpretable
observations. A rounded score100 with a fraction below1 remains partial.
Recorded observer location/cause stays separate from current physical location.
It never substitutes a stale or missing observation for current zero support.

The tool reads through `NativeDocument::with_world` and streams complete-owner
serialization digests before/after observation. It does not export the borrowed
execution Value, write a world, advance time, reset labor, preview a choice,
draw randomness or grant access. Household status alone is not aid eligibility:
the actual speaker, roster, travel, fatigue, labor, locality, consent, stock,
book and execution-boundary checks still apply. The report is not a semantic
checkpoint validator or a historical explanation of earlier meals/deaths.

The verified standalone executable can inspect a complete checkpoint:

```sh
build/food-access-coverage-bound-20261125/food-access-coverage \
  /path/to/world.json > build/food-access-coverage.json
```

`build/food-access-coverage-bound-20261125/protocol.json` records the exact
source/library/build bindings and both full input files. Its `run.py` records
reproducible rustc arguments and outputs. Runtime dependency fingerprints select
the exact linked libraries; modification times and arbitrary duplicate rlibs
are not used. The first preflight refused duplicate sha2 artifacts before
compilation; its original script and observation are preserved separately.
No Cargo target, frozen candidate inventory or simulation implementation changes.

Four focused tests pass (zero failed/ignored/measured/filtered,0.007s command
wall time), including actual public `reproduction::meal` accumulation, movement
without rewriting observer location, absent household/dead resident coverage,
future/malformed/stale support, and foreign identity rejection. Both invalid
CLI arities refuse explicitly. Complete accepted aid annual worlds give:

| Day365 observation | Living | Full | Partial | Zero | Stale/missing/uninterpretable |
|---|---:|---:|---:|---:|---:|
| Original mature annual |1403|1238|85|80|0|
| Original opening annual |1395|1272|67|56|0|

All250 household groups are represented in each world. In the mature world,
154 residents with partial/zero support are in searching/camped households,
and11 are in established households outside frontier aid. In the opening
world, all123 partial/zero observations are in searching/camped households;
none are in established households. This is a current support observation,
not proof of permissions, private knowledge, a feasible donation, physical
food quantities or an earlier death's cause. Expanding aid to established
households alone does not address most of these observed gaps.

Independent bounded-report review reproduces every aggregate, household and
scope partition, checks unique complete living coverage, and matches both
previous independently produced Rust recovery-audit totals exactly. All input,
source/library/executable/report hashes and complete-owner immutability pass.
Review receipt `build/food-access-coverage-bound-20261125/independent-review.json`
has SHA256 `00da696c51397137aaea80de2a233c35b36feebe91e968168d3e5d26a0c877ae`.
Read/observe/two-digest wall times are14.383s mature and16.092s opening, not
performance comparisons. This diagnostic adds no simulation days or new kernel
gate; the linked accepted census release and its gate remain unchanged.
Card317 still owns rights/feasibility, resident requests, independently chosen
responses, finite transfers and actual meals. No survival improvement is claimed.


## Retained incident joins

The [food-deficit history diagnostic](FoodDeficitHistory.md) now examines all
retained frontier starvation and settlement famine events in both complete aid
annuals. It joins named decisions and actual meal arithmetic, and obtains famine
victim names from exact-parent population receipts. Twelve actual four-food
forage receipts accompany dependent meal deficits; two earlier mature losses
follow different choices. Process-only settlement famine remains explicit.
This gives the request/response work historical cases to preserve and explain;
it does not implement requests, grant another household's food or complete317.


The Rust request/response integration now has a separately versioned, explicit
`household_food_requests_v1` policy. It retains own-need evidence, named weighted
choices, paid publication, addressed individual knowledge and independently chosen
finite aid offers. The saved request book participates in actual scheduler jobs,
partial continuation, native-owner export and inspection. Existing worlds acquire
no defaults. [The request contract](ResidentFoodRequests.md) describes activation,
privacy and cold-caller obligations.

Card #513 remains In Progress. Weighted request withdrawal is implemented;
established-settlement mandates remain open. The read-only
[municipal authority observer](MunicipalFoodAuthority.md) binds actual current
political approval evidence without granting food access.
[Explicit allowance voting](MunicipalFoodGrants.md) now records issue/revoke
decisions and quantity/expiry terms; finite withdrawal/transfer integration is
still separate. Complete feature
gate/release and original
annual/profile acceptance remain required. Generated seed42/43/44 day30 runs
preserved ordinary/native state and census parity but chose zero requests. Those
negative worlds are retained; neither working component transactions nor CLI
persistence proves improved survival.

Actual municipal allowance communication is documented in
[MunicipalFoodNotices.md](MunicipalFoodNotices.md). Approval and hearing alone
do not supply physical food or recipient acceptance.

### Private founding is distinct from municipal government

The unchanged seed42/16-varied-household source battery at day 90 has four
settlements, each with two civic adults and no formal polity. The existing
charter rule requires at least three civic adults. Settlement 6/7 nevertheless
has 19 food for 3 residents and a nearby searching seven-person household with
zero food. Its actual day 59 founding receipt 2050 names Bram Brookborne and the
Brookborne household; it agrees with the site's recorded founding household.

This is a real stock/locality window, not permission to take the stock. The
private founding/owner consent path must be supported alongside municipal public
mandates. Do not lower the charter rule, invent a government or treat a nearby
resident or mutable owner field as authorization. Source ownership, current
household authority, dependent needs, existing claims and actual independent
consent still need to be bound to the finite offer/acceptance/withdrawal. Shared
foundations and unknown historical deeds retain their distinct charter/mandate
requirements. No natural Town-to-frontier aid is implemented by these diagnostic
findings. Rust native-owner reports and the unchanged whole-world source/hash
are preserved in `build/municipal-food-withdrawals-20261125/`.

The subsequent [private-store delivery layer](OwnedStoreFood.md) implements
finite owner-authorized transfers, and [automatic store responses](StoreFoodResponses.md)
connect them to actual heard requests under a separate opt-in policy. The original
charter rule and private/public ownership distinction remain intact. Full feature,
public/shared-store, annual and release-performance acceptance remain open.

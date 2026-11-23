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

# Owner-authorized settlement food deliveries

This document describes the physical transaction layer under Teros card #513.
[Automatic private-store responses](StoreFoodResponses.md) add a separately
enabled policy on that layer. Public municipal allowances and shared stores
still need their own physical delivery integration.
[Voluntary municipal funding](MunicipalFoodStores.md) now defines a separate
public account funded by actual private-owner contributions; it grants no
withdrawal rights or recipient food credit.
See [resident food requests](ResidentFoodRequests.md) for the complete policy.

## Property and consent

`residents::food_aid::stores` accepts a private settlement only when its actual
retained founding receipt and named building decision prove the founding
household's title. The current owner, physical resident roster, household
membership, settlement population and location must agree. A controller, charter,
shared founding or visiting household cannot inherit this private-store authority.
Old records bind the title and actors as they were recorded, rather than requiring
historical people to remain alive today. Later control or charter events invalidate
an earlier title for subsequent transactions.

An available adult owner independently chooses `offer` or `keep`. An offer conveys
a conditional quantity cap to one named nearby adult and their actual household.
Only that recipient can independently choose `accept` or `decline`. The original
owner can later choose `revoke` or `keep`. Each executed decision consumes real
person-day work, action capacity and a decision counter; recipient replies also
consume household labor and fatigue. Preparation spends nothing. Missing or zero
preferences do not invent a willing donor. The explicit keys are
`store_food_offer_{offer,keep}`, `store_food_reply_{accept,decline}` and
`store_food_revoke_{revoke,keep}` in each character's saved weights.

Queries expose only addressed communicated terms, not private food balances,
rosters, founding evidence, birth dates or random counters. Independent recipient
choices do not inspect the store's private current balance. That balance is
rechecked by physical commit validation.

## Food and time

All mutations require a genuine pending scheduler day. Offers and replies must
precede the monthly-ledger phase. Completed days and closed periods cannot be
reopened by a transaction. The store's actual meal for its current residents must
already have occurred that day; a stock number alone does not establish this.
The retained daily receipt remains readable after archival into monthly reports.

Existing saved aid rules determine the offered meals, retained resident buffer and
permission lifetime. No new tuning values are installed. An offer moves no food,
reserves no escrow and promises no incoming shipment. Acceptance rechecks actual
current stock and retains the owner's resident meal buffer. A depleted store
produces a paid, named unmet attempt with zero transfer; that permission may be
retried on another day before expiry. Decline and revocation close only their
specific permission. A successful permission cannot be spent twice.

A successful reply debits the store's `food_reserve` and credits its period
`ledger_transferred`. The recipient's carried food and existing generic
`received_food` increase by the same quantity. Lifetime `store_aid_given_food` and
`store_aid_received_food` are audited subsets of those flows, never additional
counted food. Receipt of food does not credit hunger, consumption or reproductive
food support. Only a later ordinary source meal can do that.

## Persistence and replay

The first paid transaction records an explicit `settlement_food_delivery_v1`
declaration in both aid book and history header. Old strict readers reject that
additional field instead of executing a reduced model that ignores the transfer.
Absent declarations preserve existing serialized behavior. The physical
declaration alone activates no dispatcher; the automatic response policy records
a separate completed-boundary activation and its own explicit CLI flag.

Named decision receipts bind a hash of the entire transfer commitment. Their
parent-linked effect receipts retain the original source, title, meal, before and
after accounts, terms, choice and physical outcome. Replay joins actual original
rows, preserves unknown source fields, validates chronological permission state
and reconciles lifetime markers. A typed/deserialized intent grants no authority:
execution rebuilds current facts and refuses stale state before spending work.
Unexpected failures after mutation poison execution rather than report refusal.

Native worlds use complete `NativeDocument` ownership for export, cloning and
reload; borrowed execution Values omit older census rows. Content-bound archive
proofs can be reused only for the exact current document context. Checkpoint
validation reads transaction ledgers on the actual completed/pending calendar,
after restoring the scheduler's temporary state-validation projection.

## Source-backed verification

`tests/fixtures/store-food-natural-90.json.gz` is a verbatim compressed native
export from the existing seed-42 request control, at completed day 90. Its raw
SHA-256 is `e0d161f57de1ae2065939b9c6beff57217f4ce744ee455d5e886f3ecc159f345`.
The test checks that hash before using it. Real scheduler jobs reach day 94 after
settlement subsistence; earlier days have no unspent owner available after their
own meal. At that point Rowanglade has 26 food and the nearby seven-person
household has none. Only the new explicit transaction preferences are configured.
Existing choices, stocks, ages, rosters, work claims and rules remain unchanged.
These controlled component transactions do not establish a naturally dispatched
aid response or improved annual survival.

An early prototype incorrectly allowed a transfer after completed day 90's
monthly close. Its logs and failed save/resume checks remain under
`build/owned-store-food-20261125/`. The pending-day restriction prevents altering
an already published closing balance; it does not repair or rewrite old reports.
Full integrated, pinned-release, profiling and original annual acceptance remain
requirements for the complete enabled policy.

## Physical-layer validation at commit 069c980

The locked debug component gates pass with zero failed, ignored, measured or
filtered cases:

| Gate | Cases / targets | Execution | Command elapsed |
|---|---:|---:|---:|
| `store_food_delivery` | 16 / 1 | 173.36s | 176.70s |
| library | 487 / 1 | 165.57s | 248.57s |
| selected compatibility | 34 / 6 | 85.12s | 98.72s |

The compatibility targets are `food_aid_owner_proofs`, `food_aid_policy`,
`government_reference`, `history_owned_payload`, `history_port` and
`native_document_cli`. These are 537 cases across eight selected targets, not an
all-target run. Library coverage includes the saved-calendar ledger validation
regression. Transfer coverage includes a real later meal, actual month-end close,
independent choices, no-stock attempts, refusals, source/recipient changes,
revocation, capacity/duplicate claims, complete-owner partial continuation and
warm-proof source/declaration tampering.

The prior release with SHA-256
`f67f37333f04070385ebc158ae567fe5cb3a80691fcb00650bdd7cab19c8e8c3`
accepts the original control world and rejects the new declaration; both input
hashes remain unchanged. Current debug CLI validates, steps, reloads, advances
and validates the new ledger world. Full-world comparisons normalize integral
JSON floats using the existing native-read boundary contract and compare every
field; they do not omit wildlife, census or other non-food data.

Evidence is retained in `build/owned-store-food-20261125/`, including predecessor
failures. The verified manifest covers 274 source/test inputs; the compiler's
runtime fingerprint covers 148 inputs, SHA-256
`3a7eefd241e367ed6a2ade095b677f2d0b1d6cba443be08897aa9900699e07c4`.
No normal release build, all-target gate, release profiling or annual acceptance
has been rerun for this component. The installed engine is unchanged. Those
checks and shared/public-store delivery remain required for complete #513
acceptance. The subsequent automatic private-store policy and its validation are
documented in [Resident requests and private-store responses](StoreFoodResponses.md).

# Municipal food allowances

`government::food_grants` implements explicit, independent resident ballots to
issue or revoke a conditional allowance from a town's public food reserve. An
allowance records approval of a quantity cap for a named local adult. It creates
no food, reservation, physical transfer, recipient acceptance or meal credit.

This is an explicit Rust library transaction, not automatic civic scheduling or
a new generation mode. Existing worlds receive no preferences or default grants.
The request/response integration and complete feature acceptance remain on #513.

## Terms and decisions

`draft_issue(world, town, recipient, quantity, expires_day)` captures the actual
[municipal authority](MunicipalFoodAuthority.md), named beneficiary, current
household/location, macro chunk, positive integer quantity cap and expiry. The
recipient must be alive, adult and locally reachable in the same macro chunk.
The draft reads no private recipient food, hunger, money, inventory or preferences.
It is discretionary local aid; it does not claim knowledge of an unheard request.
Automatic request responses still need an actual communication path.

The proposal's identity binds all terms and its observed history cursor. The
first cast verifies authority at that recorded cursor before claiming work.
Unrelated intervening actions do not invalidate still-current terms; a forged
future cursor or a cursor predating its authority sources is refused. Its
expiry cannot outlast the observed office term. Current assembly approval needs a
strict majority of eligible adult citizens; personal rule needs the current
ruler's explicit ballot. Citizenship alone does not prove physical presence or
available work. The actual voter must be physically present at the town and free
to spend one person-day.

`prepare_vote` is read-only. Each voter independently chooses among `approve`,
`refuse` and `abstain`, using their actual saved seed/counter and explicit integer
personal weights:

| Purpose | Personal weight keys |
| --- | --- |
| Issue | `food_grant_approve`, `food_grant_refuse`, `food_grant_abstain` |
| Revoke | `food_grant_revoke_approve`, `food_grant_revoke_refuse`, `food_grant_revoke_abstain` |

Missing weights are zero. No positive weight means no participation; malformed or
overflowing weights fail. A prepared intent consumes no randomness or work and is
not an executed choice. `cast` reconstructs the current preview and refuses stale
inputs before mutation. Clients cannot substitute their preferred answer after
the draw.

Casting any ballot, including refusal or abstention, spends one real workday and
action slot and increments that person's actual decision counter. It retains the
named source choice and a parent-linked `municipal_food_grant_ballot` receipt.
The first ballot also publishes the agenda. Later ballots reference its actual
opening receipt instead of copying the full authority evidence into every vote.
A person can vote once per proposal, subject to the shared daily work budget.

Approval occurs only when actual affirmative ballots reach the recorded quorum.
If approval is no longer possible, the proposal is refused. Neither refusal nor
abstention is affirmative consent. Quorum closure belongs to the actual closing
ballot; no fictional process voter is added. An approved issue records an
allowance; stocks, purses, escrow and household food remain unchanged.

## Revocation and current effectiveness

`draft_revoke(world, grant_id, expires_day)` starts a separate current municipal
vote referring to the exact issued allowance and its approval receipt. It uses
current authority and separate personal revoke weights. Approval revokes that
specific allowance; a refused or incomplete revocation does not revoke it. It
cannot cancel road mandates, unrelated allowances or physical financial offers.

`load` derives the book from real history; there is no deserializable active map
or validity flag. `Book::outcome` reports the historical vote outcome.
`Book::allowances(world)` reconstructs the current effective allowance notices.
It excludes expired, revoked or stale allowances. Office/control/constitution or
eligible-citizen changes require fresh authority. A recipient's identity,
household, location or local availability can also invalidate the current terms.
A historical approval is preserved even when it is no longer effective.

Stock availability is deliberately separate from political authority. A quantity
cap is not funded escrow and does not promise that food will still be present.
Political approval applies to lawful public reserves; it is not a private
household's signature or proof that every store at the site is public. A future
withdrawal must bind the ownership and mandate applicable to its actual source.
The future withdrawal must recheck unreserved actual stock, the town's own meal
buffer, current rights, available adult work, receiving ownership and independent
acceptance. Recipient knowledge is supplied separately by an actual
[addressed notice](MunicipalFoodNotices.md).
None of those physical/knowledge effects is supplied by reading this ledger.

## Persistence and validation

The first real ballot writes `municipal_food_grants_model` to setting history.
It records version/model/world, the actual first ballot day and receipt. It is a
passive ledger declaration, not a request to run automatic votes. Ordinary
municipal validation checks a declared ledger; history/archive validators reject
undeclared or malformed marked receipts. Old worlds keep the existing path.

Each opening records its actual authority observation cursor. Historical replay
binds authority sources and decisions before that cursor, verifies the recorded
constitution and office, and refuses using a later vacancy as old issuing
authority. Historical reconstruction does not require the old ruler to remain in
office. Current effectiveness is checked separately against today's world.

Every ballot binds its actual original decision receipt, weighted draw, proposal,
opening reference, named crew, work location and zero-transfer effects. Static
row consistency is not permission: cold replay independently derives the quorum
and revocations. Original unknown source fields remain bound; the archive's
later annotation does not change the underlying source choice.

Native event-proof context includes the declaration together with existing
aid/request context. Changed declarations or repacked actual sources cannot be
hidden by warmed proofs. Read and clone through the complete
`NativeDocument::with_world` owner; serialize the owner, never its borrowed
latest-only execution value.

These are cold explicit transactions. Casting validates one derived grant book
and reuses it throughout the exclusive transaction. Automatic civic dispatch
will need an entered municipal pass rather than per-resident cold replay. The
writer copies no whole regional graph merely to save a resident decision.

Expected availability, contention, no-preference, expiry and stale-intent refusals
precede writes. Corrupt proof/history/frame/arithmetic remains an error. Unexpected
failure after claiming work marks execution failed. Do not continue such a world
as if the ballot succeeded.


## Component verification

All 473 library cases pass (zero failed/ignored/measured/filtered;142.94s execution,
232.32s command), including fourteen new grant cases. Seven selected compatibility
targets pass 34 cases (zero failed/ignored/measured/filtered;232.22s/310.78s):
`food_aid_owner_proofs`, `food_aid_terminal_publication`, `government_reference`,
`history_owned_payload`, `history_port`, `native_document_cli`, `office_reference`.
These are 507 cases/eight selected targets, not the all-target gate.

The new cases exercise actual independent weighted responses, work/action/counter
claims, recorded-majority and single-ruler approval, refusal/abstention, revocation,
expiry, stale rights, immutable source joins, malformed inputs and nonmutating
refusals. The single-ruler case uses the genuine source fixture before its later
reform, not an edited government template. A historical vacancy cannot become new
issuing authority. Forged creation cursors fail before work while unrelated real
actions can precede first publication without invalidating unchanged terms.

Archive-only and complete native-owner read/clone/reload preserve the ledger and
fixture census. Real warmed block proofs cannot hide changed declarations,
repacked original decisions or a false quorum result. Stocks and public money
remain unchanged by ballots. These are explicit source-backed component
transactions, not automatic town-policy scheduler days, natural charity,
conserved physical transfers or improved survival.

Evidence `build/municipal-food-grants-20261125/validation-review.json` SHA256:
`6ea509eb5269714834aa1ab07cf08bff4bcf5830b0dc0038e75f7c43fbfcfe98`. The verified manifest binds 266 runtime/test inputs.
Earlier compile/fixture failures, preliminary gates and the superseded strict
cursor check remain in that directory. Current evidence uses `library-verified`
and `compatibility-verified`; counts from earlier revisions are not additional
current tests. Checks overlap and are not production performance comparisons.

No new normal release was built or installed; installed `909f064d` remains.
Physical withdrawal/transfer/meal integration, actual grant communication,
automatic civic participation and complete co-enabled all-target/release,
original annual controls and matched phase/RSS acceptance remain on #513.

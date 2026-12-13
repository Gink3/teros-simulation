# Municipal authority for food grants

`government::food_authority` observes who could approve a purpose-specific grant
from a settlement's public food reserve. It does not grant permission to take
food. [Explicit allowance voting](MunicipalFoodGrants.md) records actual grant
approval and revocation with quantity/expiry terms. Physical withdrawal, delivery,
acceptance and automatic request-response integration remain on #513/#317.

The existing municipal mandates pay for road work. They carry no food rights.
Likewise a charter, office title, public request, draft or authority witness is
not consent to transfer food or appoint somebody else's labor.

## Current observation

`observe(world, settlement)` reconstructs a versioned `Authority` from the actual
world. The site must be inhabited and controlled by its one active municipality.
The current leader must be alive, adult, hold an unexpired term and retain town
citizenship. The existing municipal validators check the charter, constitutional
amendments, office selection and their signed individual choices.

The observer also joins those records to the actual retained enactments,
proposal postings and individual ballot receipts. Elections, voluntary handovers
and coercive office successions retain their distinct source formats; an unrelated
accepted action cannot substitute for a civic enactment. Current constituent and
source identities are bound, including unknown decision fields.

The current government's template determines who could vote on a future ordinary
food grant:

| Current template | Eligible approvers | Required approval |
| --- | --- | --- |
| Assembly | Current adult citizens | Strict majority |
| Personal rule | Current officeholder | That person's explicit approval |

This is an approval basis, not an automatic vote. It does not change the separate
two-thirds rule used to adopt a constitution. Future grant execution must obtain
actual weighted individual choices, allowing refusal and disagreement.

Citizenship follows the existing municipal home rules. An established household
member can travel while retaining citizenship. Migration to another household or
settlement can change the electorate. Physical presence and available person-day
work must be checked separately when actually voting or withdrawing food; they
are not inferred from citizenship.

The observer uses the real completed-day or opened-day cursor. A private clock
parameter reuses the existing municipal validation rules during an opened day;
the public `government::validate` keeps its original completed-day behavior.
Failed execution, foreign world IDs, malformed clocks, unsupported authority,
missing sources and impossible arithmetic refuse explicitly.

## Retained evidence

Civic archives can retain signed decisions inside the actual proposal, ballot,
charter, reform or succession receipt. The existing archiver intentionally avoids
copying an original decision row when the receipt already contains that proof.
The observer understands those specific source formats and the existing
`archive_evidence.decisions` representation. It does not search arbitrary nested
objects for a convenient decision.

Any surviving original decision must agree with the retained signed copies.
Actual recorded proposal/ballot receipts must match the current charter's votes;
a copied current municipality or caller-supplied validity flag is insufficient.
Missing evidence remains an error. Reconstruction works after diagnostic events
are pruned, using the real archive, without manufacturing replacement receipts.

`Authority::recheck` reconstructs fresh evidence after deserialization, native
reload or cloning. Control, office, constitutional revision, electorate, term or
source changes invalidate the witness. An observation cannot predate the receipts
it contains. Unchanged authority can remain current on a later day within its term.
Changes to food stock do not change political authority; they must change actual
withdrawal feasibility in the later transfer operation.

The serialized witness contains internal historical decision inputs. Use
`public_view` for a minimal political notice; it omits those inputs and resident
birth dates. Neither representation certifies food availability or access.

These are cold queries, not a per-resident hot-loop cache. Call them through the
complete `NativeDocument::with_world` owner. No serialized valid flag or a cache
from another owner can establish authority.

## Remaining grant transaction

The intended flow is a named request reaching actual local contacts, fresh
municipal authority, independent grant votes, a purpose-specific dated permission,
and independently chosen acceptance/withdrawal with finite physical food and work.
A grant must bind the settlement/controller, constitutional and office basis,
request/recipient, quantity cap and expiry. It must not authorize private household
stores, road-repair funds or incoming cargo. A quantity cap is not a reservation
or a promise that stock will still exist.

The withdrawal must recheck current rights, location, living dependents, work,
stock, other reservations and the town's own meal buffer. Changes or contention
can refuse without inventing food or retroactively crediting a meal. Permission
revocation and expiry preserve historical choices. None of those effects is
implemented by the authority observer itself.

No new world defaults, CLI selectors, scheduler branches, grant books or food
balances are installed by this component. Existing worlds keep their behavior.
The complete grant workflow and feature acceptance remain on the production board.


## Component verification

All459 library cases pass (zero failed/ignored/measured/filtered;118.14s execution,
195.22s command), including ten new authority cases. Selected `government_reference`,
`history_owned_payload`, `history_port` and `native_document_cli` pass23 cases
across4 targets (zero failed/ignored/measured/filtered;4.11s/101.90s). The source
civic target includes six cases, preserving existing completed-clock behavior.
These are482 cases/five selected targets, not all targets or a normal release.

The authority cases commit actual source-backed charter/reform fixtures, then
check current control/office/electorate, strict-majority versus single-ruler
basis, invalid clocks/forged witnesses/arithmetic, actual source corruption,
unrelated accepted actions, archive-only reconstruction and complete native-owner
read/clone/reload without state mutation. These are component observations, not
new-policy scheduler jobs or annual grant worlds. Succession source formats are
recognized, but complete grant-enabled election/handover/seizure acceptance still
needs coverage with the grant writer.

The unchanged265-file runtime/test manifest, raw checks, initial failures and
source-format diagnostic remain under `build/settlement-food-permissions-20261125/`.
Review `validation-review.json` SHA256: `00a37bb32d27fc887c5d1483759cdaf51226ce15b51776f0dd1cab9593550ba1`.
The commands overlap; their debug times are not production benchmarks. Existing
unrelated warnings remain. No fixture or original control was changed and no new
normal release was built or installed. The complete permission/transfer workflow,
all-target/release gate and original annual/profile acceptance remain open on #513.

## Reading long municipal histories

One immutable civic read merges durable evidence and the diagnostic ring by
event ID. Durable copies win because they carry the archived proofs. The index
borrows the tail and ring, owns decoded blocks, and expires with the read.
Chronicle validation passes each checked block to the reader. When validation
uses cached headers, the reader still decodes and checks the actual payload.
No evidence or authority witness survives a mutation through this index.

The authority reader groups government enactments and indexes original and
embedded decisions by action. A row citing one decision several times is
visited once for that action. Every proof within the row is still checked,
and distinct original receipts remain distinct. Historical grant and notice
checks limit the index to the recorded proposal cursor. Public food replay
shares the grant reader's event index and materializes a contiguous owned
history only for validators requiring a slice. This last step can still be
expensive for histories with deposits and deliveries.

For a matched measurement, use the same saved input, build profile, flags
and trial count on both revisions. Compare the final state digest before
interpreting timing. The day 1095 agrarian input with SHA-256
`e378f186961ff2b76a02c71c72a5e0cfe5d53c891ad2ec18fe027fc7f4e41eb5`
has seven living residents and a full 2048-event ring. The 30-day reference
ends with state digest
`31a4f81e79460030ced56c3027a03a2f7a501067a55766256aa77262a52a404d`.
It exercises a large event history with a small electorate. Test active public
stores and larger populations separately. Component scopes are nested, so
their individual times overlap.

```sh
target/release/teros-simulation benchmark --input=build/agrarian/year3.json \
    --days=30 --trials=3 --profile-functions --output=build/gov/civic.json
```

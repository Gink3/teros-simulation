# Resident requests and private-store responses

`settlement_food_responses_v1` is an explicitly enabled Rust policy under Teros
card #513. It connects the existing named request chooser to
[owner-authorized settlement deliveries](OwnedStoreFood.md). Public/shared-store
withdrawals remain a separate authority path.

## Enable and resume

Existing worlds require enabled `household_food_aid_v1` and
`household_food_requests_v1`. At a completed-day boundary:

```sh
teros-simulation advance --input=build/world.json --days=20 \
  --enable-store-food-responses --output=build/responding-world.json
```

Fresh generation accepts `--store-food-responses=settlement_food_responses_v1`
alongside the explicit aid/request flags and their existing required parameters.
The policy introduces no new food quantities, lifetimes or tuning defaults.
`advance` and `step` resume saved behavior without repeating the flag. Activation
is idempotent, creates no work/choice/food, and is rejected during a pending day
or with missing/broken dependencies. An explicit delivery ledger can be upgraded
without replacing its original first-payment anchor or historical receipts.

The automatic activation records its model, original completed day and history
sequence inside both strict aid declarations; generation settings agree on the
model. A ledger with no paid transactions uses first-sequence zero until its
first actual paid decision. An older engine rejects the extension rather than
silently skipping automatic behavior. Absent activation keeps the existing
contacts, action sets, draws and serialized fields.

## Contact and knowledge

An unfed mobile household can consider asking other nearby mobile adults and
present adults from local privately owned settlements. A same-cell identity
index supplies settlement candidates. It does not search inventories or select
the richest donor. Actual household membership, adulthood, living status,
settlement location and physical presence are checked separately. A settled
person's location is the settlement ID; it must not be mistaken for their
household ID. Children cannot become adult contacts or workers.

The requester selects an actual contact and independently chooses whether to
ask through the existing weighted frontier chooser. Publication, its ordinary
source meal and the paid encounter retain the existing ordering. The addressed
listener hears that publication; neighbors and co-residents do not inherit it.
Contact selection never reads the listener's food, fatigue, work claims or
preferences. New contact receipts retain their explicit settlement-contact rule
and are legal only after the saved activation boundary.

## Daily decisions and delivery

Two exclusive passes surround the ordinary frontier day. Both occur after town
subsistence and before monthly-ledger close. Existing addressed offers can be
accepted before the household's next meal. Newly published requests can receive
an owner's response after the frontier pass. A request author's work claim
usually prevents accepting their own same-day response; permission may remain
usable until its actual expiry. No same-day free second workday is invented.

Only actual hearers are considered as responders. Private title, current resident
meal, stock/buffer, adult work and current request are checked. An owner chooses
`offer` or `keep`; the named requester independently chooses `accept` or `decline`.
Explicit `store_food_*` personal overrides win, including zero. Under this opt-in
policy only, missing offer weights use the character's existing `contribute`
and `family` dispositions; reply weights use `work` and `wait`. Actors, old
weights, counters and resources are not rewritten by activation.

Offer quantity is bounded by actual surplus, saved aid rules and the communicated
need; expiry cannot outlast that request's expiry. Permission creates no escrow.
A successful reply conserves store and household food; only a later real meal
updates hunger and food support. Own-town shortage, spent labor, death, travel,
changed title/rosters, refusal and expiry remain possible. A depleted source can
produce a paid unmet reply when the transaction rules permit an attempt.

A response binds the exact original request, named choice and hearing. Replay
checks the request was actually current and unanswered before the owner's
recorded choice, rather than consulting today's active-message map. Later
expiry/retraction cannot erase historical knowledge. A permission already
actually issued follows its own saved terms and owner revocation; a later
retraction does not fabricate a prior refusal.

Each pass validates its books at entry and independently reconstructs the result
at exit. It reuses its private derived books between actors during the exclusive
borrow, rather than cold-replaying the whole world for every candidate. Profiling
includes `store_food.response_pass`, begins, and actual committed actions. Pipeline
profiles record the enabled model. Complete native-document ownership is required
for export, clone and partial-job continuation.

This policy does not guarantee requests, charity or survival. Original natural
controls must retain their outcomes, including unmet need, and remain distinct
from controlled tests with explicit per-action preference overrides. Full feature
acceptance also requires the integrated gate, pinned normal release, phase/RSS
profiling and original annual controls; component tests do not establish those.

## Validation

The validation chain `store-food-responses-20261125` covers 544 distinct cases
across nine selected targets:

| Target group | Cases | Execution |
|---|---:|---:|
| library | 487 | 143.45s |
| six compatibility targets | 34 | 72.43s |
| `store_food_delivery` | 16 | 153.15s |
| `store_food_responses` | 7 | 203.00s |

The broad command passed the first 537 cases, then returned 101 because the new
contact privacy test called the encounter API before the actual frontier phase.
The setup was corrected to reach phase 20 through real scheduler jobs. The entire
affected seven-case target then passed (206.01s command elapsed), with zero
failed/ignored/measured/filtered cases. The initial six automatic passes are not
counted twice. The broad command's 735.85s includes that failed setup and its
first automatic run; it is not a passing nine-target command. All runtime inputs
were identical between those runs. Only the privacy-test setup changed, and the
other six test bodies were verified byte-identical.

The compatibility targets are `food_aid_owner_proofs`, `food_aid_policy`,
`government_reference`, `history_owned_payload`, `history_port`, and
`native_document_cli`. These component checks are not the full all-target gate.

The unchanged day-90 source continued naturally to day 110 with one actual
settled hearing and one paid owner `keep` decision, transferring zero food. A
separate controlled scenario adds explicit request/store-action preferences,
retaining original stocks, existing work/forage weights, dates, people, claims
and rules. It delivered 14 food through two offers by day 100. Complete ordinary,
native, cold-owner, CLI partial and next-day exports agree under the existing
numeric wire contract. Original request/hearing references cannot be forged into
a new permission; a second permission for the same request/listener is rejected
both by current transaction preparation and by historical replay.

Generation, activation, saved resume, dependency/metadata failures, coherent
pending-day activation forgery, earlier explicit-ledger upgrade, public contact
privacy and child/dead/away exclusions are checked. CLI generation/activation and
validation also pass independently; the prior release accepts the unchanged
control and rejects the new worlds. Profiles record the model and both actual
response passes. These debug measurements are not release-speed or annual
survival evidence.

Evidence and predecessor failures are retained under
`build/store-food-responses-20261125/`. The corrected manifest covers 277 inputs;
the compiled runtime covers 150 inputs, SHA-256
`14b0f9ad39f5c3ab21ca3d37d14738b267c3f411e9b6e8101a249f5ff4fde722`.
The installed release remains unchanged. Public/shared-store physical delivery,
the full integrated gate, pinned normal release/phase/RSS profiling and original
annual controls remain open on #513.

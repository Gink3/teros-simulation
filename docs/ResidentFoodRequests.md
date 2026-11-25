# Resident food-request component

`residents::food_aid::requests` implements read-only requester-owned observations,
saved-choice/post-meal receipt bindings, and minimal public-need preparation. It is the first component of the request/response work on
card #513 (related to #317), **not an enabled simulation policy**. No scheduler,
weighted chooser, CLI option, defaults, active request book, publication, donor
response or transfer is added by this component. Existing food aid is unchanged.

`draft` observes the actual entered frontier pre-meal boundary using the existing
frame, household, roster and speaker rules and `BeforeMeal::observe`. The named
author must be a physically present adult with available work, no travel and no
mandatory rest. The requesting household must be active searching/camped;
established-site reserves and their withdrawal mandates remain outside this
frontier component's scope.

The requested quantity is exactly one current food unit per living local member
minus the household's owned carried food. A nonpositive deficit produces no draft.
No neighboring food, public granary, incoming cargo, intended foraging or future
harvest funds that quantity. The draft retains its own complete named roster,
current food/support observation, location and adult author. Children contribute
to actual meal demand but never become synthetic workers.

`Draft::check_shape` checks retained arithmetic and identities. It grants no trust
or permission. `recheck_for_publication` derives a fresh observation at the same
pre-meal boundary; changed food, hunger, roster, support, location, clock, author
or availability prevents publication using old facts. It does not publish. The existing frontier loop consumes a meal after choice
and before most non-forage effects. A later dispatcher therefore needs explicit
post-meal and roster-change evidence before publication; it cannot reuse this
pre-meal recheck as a post-meal permission token.
An expiry field describes intended future message validity; it does not permit
publishing yesterday's stale draft or grant work on a later day.

`bind` requires the actual saved decision at the exact world/household/day action
ID, the named author, a matching household name, accepted/chosen
`food_help_request`, a positive selected action weight, valid alternative weights,
an exact one-person speaker crew and the matching saved request context. It
preserves unknown decision fields. `Intent::check_retained` checks that captured
structure; it is not proof of archived existence, a naturally generated weighted
choice, publication, work, recipient knowledge, consent, transfer or a fed meal.
The component never inserts a decision, draws RNG, claims labor, changes stock,
adds history or changes a world. Its controlled choice fixtures are explicitly
hand-authored structural fixtures, not complete simulation scenarios.

## Remaining integration

The future versioned opt-in policy must add request opportunities to the real
personal weighted chooser without reading private neighbor inventories. The
actual selected author must spend the appropriate existing action/labor claim,
publish a durable named request receipt and communicate it to real eligible local
contacts. The published book must expire/revoke/replay requests and survive native
partial save/reload with no cross-world or error trust.

Other residents then independently choose whether to respond. A message is neither
an escrow nor consent to receive food; current finite ownership, rights, retained
meal buffers, labor, location, roster, acceptance and physical transfer still need
their actual transactions and receipts. Existing offer/acceptance accounting should
be reused rather than create a second food balance. Established settlements require
a separate explicit reserve-authority binding before participating. Survival and
performance acceptance require complete ordinary/native runs with the original
controls and honest refusal/negative outcomes, as described in
[settlement subsistence](SettlementSubsistence.md).

## Publication boundary constraints

The source order in `frontier_day::advance` is decision selection, saved named
choice/decision receipt, source meal, then most non-forage effects. Preserve that
order in the opt-in integration; do not move the meal to manufacture a successful
request. This means the current pre-meal `bind` is an intent capture point, not
the final publication transaction.

| Boundary | Required evidence/check | Permitted effect |
| --- | --- | --- |
| Real chooser | Fresh own deficit, eligible actual speaker, actual personal action weights; no private donor query | Select and remember a named intention; no request or food exists yet. |
| Decision publication | Exact saved choice/context and recorded source decision receipt | Retain which resident actually chose to ask. |
| Ordinary meal | Original consumption, support, hunger/death and roster effects | Debit only actual owned food; retain any real consequence. |
| Request commit | Same decision/receipt, verified before-to-after meal arithmetic, current living speaker/roster/location, fatigue and unspent labor/action lease | Claim actual request work, then publish a named request receipt and book entry with zero food transfer. |
| Communication | Actual reachable contact and dated communicated request | Make the message available as information, not donor consent or knowledge of private reserves. |
| Response choice | An independently selected named donor decision, current owned available stock and actual retained meal buffer | Conditionally offer finite food using existing offer accounting. |
| Acceptance/meal | Current unrevoked offer, actual independent recipient choice/work and conserved physical transfer; later source meal | Move only real food; never revise an earlier meal or victim. |

A speaker's survival alone is insufficient: another household member can die
in the intervening source meal. A request whose named roster has changed must
be refused or renewed through a new real choice, rather than silently rewriting
the original observation. A refusal retains the attempt and reason; it is not
an executed request, a labor claim or a promise that an alternative ran.

The request book should own messages and replay positions only. It must not own
a second food balance or turn a requested quantity into reserved supply. Its
transition evidence needs an opening version/world/policy binding, the exact
named decision and real labor/publication receipts, expiry/revocation outcomes,
and links to communicated observations and any independently executed response.
Native-owner derived indices may contain local identities and active message IDs;
they must be refreshed after actual location/roster/book changes and must not
cache private donor inventories or cross-owner validity.

The original starvation cases are acceptance inputs, not targets to erase.
A request may be refused, arrive too late or attract no response; a dependent-heavy
household with one forager must not receive a synthetic second worker. Preserve
complete ordinary controls and disabled-policy outputs before choosing new policy
parameters, and report surviving and negative outcomes under the same settings.

A next-component prototype at
`build/food-request-postmeal-20261125/post_meal.rs` now exercises this meal boundary
outside the frozen runtime source. Five focused tests pass against the current
candidate library: pre-meal intent rejection; saved receipt/post-meal arithmetic;
death/movement/new-work changes; stale receipt/decision/stock/support counters;
and the third-underfed-meal boundary. It uses controlled choices and a source-equation
food debit with the public source meal observer, not a naturally chosen request or
complete frontier-day execution. Its minimal native-owner no-mutation case does
not establish cold-history or partial-job acceptance. No policy, work claim,
publication, response or transfer is enabled. Evidence review SHA256:
`c56efc91121a717da5212ba683c2eb59d0394d730f5b3d4cc8c30d59bb7c4083`.
The base gate/release subsequently passed. The following section covers the
source-integrated preparation layer separately from that earlier base gate.

Retained validation evidence and communicated knowledge must have different
views. `Draft::before_meal` contains the requester's own private food, ledger and
member-support facts so a transaction can validate its observation. A donor's
opportunity query must receive only a communicated message view (message ID,
author/household, dated requested quantity, expiry and encounter/contact facts),
not this complete validation payload or a live read of the recipient's private
inventory. A later commit can recheck both parties' actual rights without
retroactively making those private facts part of the donor's earlier knowledge.


## Draft/binding base verification (`924bd38`), 2026-11-25

The locked all-target gate passes784 tests across92 targets (90 nonempty), with
zero failed, ignored, measured or filtered, in1129.893 seconds. The seven new
request tests run as part of that full gate; their separate focused run passed
in0.02 seconds with356 other library cases filtered. An isolated normal release
build passes in441.727 seconds. The complete259-file source manifest is verified
before/after the checks. Neither the component nor the post-meal prototype is
advertised as an enabled feature: actual candidate CLI generation/activation
request flags both fail explicitly before input/output use.

Independent review:
`build/food-request-component-20261125/independent-review.json`, SHA256
`37b0dbe40c787e126f31e1807cb5a1ea6a3119836fba1e7847d0ab5318a91acf`.
Candidate release SHA256:
`3604e63f878032ac3acf4b320385dbbbae40501eff081eb747c73d1f970f82fa`.
The installed engine remains the previously accepted909f064d release. This
verifies the requester component, not the complete #513 policy, publication,
independent responses, food transfer or survival outcomes. Those remain open.


## Post-meal evidence and public-need preparation

`requests::meal::capture` now binds the saved intent and exact recorded decision
receipt to the current observed meal transition. It reuses the source `PostMeal`
checks for food debit, consumption ledger, hunger and per-resident support. Current
living roster, names, location, fatigue, speaker availability, frame and saved
choice must still match. An unchanged pre-meal state is not meal evidence; changed
household membership or a third-short-meal boundary cannot inherit a live-roster
certificate. Capture is read-only. It neither performs the meal nor publishes or
claims work, and cannot replace a later exclusive transaction's fresh checks.

`requests::public_need::PublicNeed` prepares only11 explicit public fields from
checked retained evidence. It excludes carried food, account/support history,
complete decision/proof payload and validation flags. The private meal evidence
remains separate. A payload is not a published/delivered message and creates no
donor knowledge or transfer permission. The future request book must bind it to
actual publication and communication before exposing it as a donor opportunity.

Focused requests suite:15 cases pass, zero failures/ignored/measured,356 other
library cases filtered,0.04 seconds test execution. Normal `cargo check --locked
--lib -j1` passes. Tests include two valid private account histories producing
identical public needs, exact source receipt/meal checks, stale state/refusals,
unknown-field rejection and a minimal native-owner no-mutation fixture. They use
controlled saved choices and source-equation debits plus the public source meal
observer, not naturally chosen request execution or cold/partial-year acceptance.

Evidence: `build/food-request-meal-20261125/`, with the initial test-helper visibility
compile failure,14-case predecessor and final15-case/check logs preserved.
`independent-review.json` binds the complete261-file source manifest and confirms
no callers outside the request module; installed909f064d remains unchanged.
No all-target gate or normal release was rerun for this inactive read-only layer.
The full integrated gate, pinned release and natural ordinary/native acceptance
remain requirements of the unfinished opt-in execution policy on card #513.

Targeted review SHA256:
`f52c341a878100d2f553e624ba2f459f2d41f81a048e6f632de3ac968578822c`.

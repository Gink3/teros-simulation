# Resident food requests

`residents::food_aid::requests` now contains observation, choice/meal evidence,
a minimal public payload, explicit request publication/expiry primitives, and
addressed local communication with a receipt-replayed book. This is a low-level
library component under
[card #513](https://dashboard.taylorkhomelab.com/tools/kanban?board=8).
Explicit library previews and a request-enabled frontier pass now use the real
weighted chooser, source meal and communication operations. There is no enabled
world request policy, CLI flag, world-level request-book persistence or independent
donor-response integration yet. Existing worlds acquire no new defaults or
declarations. The installed engine is unchanged.

## Requester observation and choice

`draft` uses the existing entered frontier frame, household, roster, speaker and
`BeforeMeal::observe` rules. The named author must be a present adult with
available work, no travel and no mandatory rest. Searching/camped households are
in scope; established settlement-reserve rights remain outside this component.
Children contribute to real meal demand without becoming synthetic workers.

Quantity is exactly one current food unit per living physical household member
minus its own carried food. Nonpositive deficits produce no draft. Neighboring
food, granaries, incoming cargo and intended harvest/foraging do not fund it.
The draft retains its named roster, location, current food/support observation,
author and expiry. Static shape checks grant no validity trust or authority.

`recheck_for_publication` is the pre-meal preparation check at the same actual
choice boundary. `bind` requires the saved exact world/household/day decision,
named author, household name, positive selected `food_help_request` weight,
nonnegative alternative weights, one-person speaker crew and matching context.
Unknown decision fields survive. No chooser, RNG, work or history is run here.
An expiry field never permits publishing yesterday's stale observation.

## The post-choice meal

The source frontier order is choice, remembered decision/receipt, ordinary meal,
then most non-forage effects. `requests::meal::capture` binds that saved intent and
recorded decision receipt to the actual post-meal state. It reuses source
`PostMeal` arithmetic for consumption, ledger, hunger and resident food support.
Current living identities, names, location, fatigue and speaker availability must
still match. No living members is a changed-roster refusal, not permission to
invent a new speaker or use an old roster.

A pre-meal state is not meal evidence. Changed work/travel or household membership
cannot inherit a pending publication. Malformed travel/frame/receipt/meal facts
remain errors. Capture neither performs a meal nor changes the world. Its static
retained checks do not replace fresh transaction checks or full world validation.

## Published needs and private evidence

`PublicNeed::prepare` projects eleven explicit message fields from retained meal
evidence: version, world, decision ID, household/name, author/name, observed day,
expiry, chunk and requested quantity. It excludes private carried food, account
and support history, the full decision and validation payload. Different valid
private account histories produce the same public payload when their communicated
facts match. A prepared payload proves no publication or delivery.

The book retains private evidence for validation and exposes `PublishedNeed`
views containing only the actual publication receipt ID and public payload.
`Book::public_needs` binds the query to the current observed world/day and
reconstructs actual receipt state; deserializing an active map or reusing a book
against another history with the same world ID cannot invent published knowledge.
Expired messages are omitted from current views.

Publication still is not communication. `Book::known_needs` exposes only dated
messages actually delivered to the named listener through a retained encounter.
It does not expose private validation evidence or inspect another household's
inventory. A later transfer can recheck current rights without making them part
of an earlier donor's knowledge.

## Explicit publication transaction

`Baseline::observe` reads a completed boundary without installation or mutation.
`Book::empty` creates a typed starting book. `publish_in` is an explicit entered
component operation, not a scheduler or activation API. It checks the current
book against real retained history, captures the actual post-meal state, checks
one active request/one request per household/day, and preflights the same source
action-lease capacity and duplicate rules used by food aid.

All expected refusals precede writes. Successful publication claims the real
person-day and action lease, records `food_requested`, increments the household
work ledger and fatigue, completes the action receipt and updates the owned book.
It leaves food and resident meal/support facts unchanged. It creates no food
balance, reservation, donor consent, promised response or retroactive meal credit.

`book::is_refusal` distinguishes already-open/repeated requests, changed living
households/unavailable speakers and finite duplicate/capacity lease refusals from
corrupt proof, history, frame or arithmetic. Unexpected publication failures mark
execution as failed; callers must propagate them rather than continue a partial
transaction or publish it as a successful world.

The caller owns the updated book and must persist it with the complete native
world. Execute through `NativeDocument::with_world`, then serialize/clone the
whole owner; its borrowed execution Value contains only the latest census.
World-level policy declarations/persistence and scheduler activation are still
unimplemented. These component APIs do not activate them or advertise CLI support.

## Addressed local communication

`communication::observe` records a named adult contact's public presence under
`same_macro_chunk_v1`, the existing coarse encounter abstraction. This is not
tile line of sight or a promise of a courier route. Both households must be
present, searching/camped and not traveling in the same chunk. The observer
reads identity, names, age, physical roster and location; it does not read the
listener's food, hunger, fatigue, work claims or personal weights. Hearing an
ask requires no free worker and establishes neither willingness nor consent.

`communicate_in` is the immediate continuation of the same already-paid ask.
The requester must have selected this exact contact in the original saved
`food_request_context.contact` before publication. Editing the current decision
later cannot retrofit an address. Current contact facts, the original paid
work/action receipt and saved choice must still match. A different listener,
changed presence or stale day cannot inherit it. A later broadcast or courier
would need its own chosen action and costs; this primitive does not provide one.

Successful communication records `food_request_heard`, causally linked to the
actual publication and attributed to the requesting character. It creates no
new listener choice, work claim, action slot, transfer or meal credit. The private
contact evidence retains birth date for adult validation; `HeardNeed` exposes
only the public request, publication/hearing receipt, listener identity/name and
date. Only that individual learns it; nearby people and their household do not
inherit knowledge. Expiry removes the request from current knowledge without
rewriting the historical encounter; expiry also removes its entry from the current
knowledge map so completed requests do not accumulate there. A new publication
needs its own hearing.

Current message queries reject failed or malformed execution state. The pure
historical replay reader remains available for audit. The book validates knowledge
against real source receipts on replay, including archive-only history; a forged
serialized knowledge map grants no trust. These
are low-level library operations. The explicit daily pass below integrates their
selection and dispatch; world-policy/scheduler activation remains separate.

## Weighted choices and explicit daily execution

`requests::choices::Rules` requires an explicit positive `request_days`, with
checked expiry arithmetic. `requests::choices::preview` uses the existing frontier
speaker selection and sorted personal weighted action draw. It is read-only and
advances no counter. The corresponding daily pass uses that same chooser and
performs the ordinary decision counter increment and source history recording.
No request choice is authored or substituted after the draw.

A request opportunity requires an actual own current meal deficit, an available
adult speaker, no active request or attempt already made that day, and a local
named adult contact. The shared local index is refreshed after household changes.
Contacts are sorted and drawn using the existing seed and speaker counter with a
separate `food-request/contact` domain. Recipient wealth, hunger, fatigue, work
claims and personal weights do not rank or hide contacts. A contact can hear an
ask while already working. The saved context retains the selected individual,
actual request draft, explicit rules and contact-draw evidence.

The opportunity weight is4 for a first observed deficit or12 after prior short
meals, multiplied by the character's nonnegative integer `food_help_request`
weight. When absent, its personal multiplier uses the existing work weight.
Zero allows declining to ask; malformed explicit weights fail. The action remains
available alongside ordinary urgent choices without pretending it supplies food
for the current meal. Existing aid actions and their independent weights remain
separate.

`food_aid::offers::advance_frontier_with_requests` is an explicit library entry
point taking the world, day, aid rules, caller-owned request book and request
rules. It runs the complete existing frontier pass. Before the source meal it
captures the actual saved request decision and original receipt; after the meal
it rechecks the living roster and availability, claims real work, publishes and
immediately addresses the chosen contact. Generic frontier effect recording does
not duplicate its completed action receipt. Entry and finish cold-replay the
request book; individual entered publication/hearing operations do not rescan
whole history. Profiling exposes replay, choice/contact and entered-pass counts.

A changed/dead household, newly unavailable speaker or finite duplicate/capacity
lease refusal retains `food_request_unavailable`, linked to the original real
choice receipt with named attribution, the original pre-meal dependents, an
explicit reason and zero work/transfer effects. It creates no request or hearing.
Attempts also count toward the one-attempt-per-household/day rule. Refusal and
success are both replayed from actual history. Malformed proof, history or
arithmetic remains fatal; execution is marked failed and detached world fields
are restored before returning the error.

The caller must retain the updated request book with the complete native owner.
This is explicit component execution, not a persisted world-policy activation or
a new CLI/scheduler mode. Hearing still creates no response, offer, acceptance,
physical transfer or improved survival claim. Those integrations and their full
world acceptance remain open on #513.

## Expiry and replay

`expire_due_in` publishes deterministic expiry consequences linked to the original
request receipt. It creates no new character choice, work, food, refund or action
slot. Expiry and response are separate; absence of an answer remains possible.
Revocation and response transitions are not implemented yet.

`book::replay` verifies chronicle integrity, decodes actual retained request events
and binds openings to their real parent decision receipts. World, baseline,
sequence/day ordering, active state, work/meal arithmetic and expiry must agree.
Original unknown parent fields remain bound; only the archive's later
`archive_evidence` annotation is excluded from source-copy equality.

New request receipts are durable major events; event validation checks their
versioned envelope, causal parent, named attribution and exact effects. The book
uses the history recorder's existing canonical journal representation so zero
food/support values reload consistently. It does not change snapshot numeric
storage or the ordinary file-loader rule.

This is a cold reconstruction path, not a per-resident hot-loop query. The explicit
request-enabled daily pass validates the book at entry and finish and reuses the
existing refreshed local index within its exclusive operation. It has no serialized
validity flag and cannot be entered against another world address. Complete policy,
ordinary/native scheduler continuation and long-run acceptance remain required
before enabling the full workflow.

## Verification scope

The earlier observation/book fixtures use controlled saved choices and
source-equation food debits with the public source meal observer. They exercise
actual work reservation, action claims, history recording, archive-only replay
and expiry, but are not naturally selected request days. Their minimal native-owner
no-mutation cases do not establish cold-census/year acceptance.

The newer selection/pass fixtures configure personal weights and run the actual
shared chooser, counter increments, source meals and complete frontier loop.
Whole native-owner read/clone/export is compared with ordinary execution across
real component census samples and consecutive entered frontier days. These are
controlled phase20 component worlds, not naturally generated annual worlds,
completed scheduler days or persisted request-policy partial jobs. Existing native
CLI compatibility tests exercise older enabled models, not a new request-enabled
CLI workflow.

Earlier base evidence is scoped to its actual source:

| Component | Verification |
| --- | --- |
| Draft/binding base, `924bd38` | 784 tests / 92 targets, zero failed/ignored/filtered, 1129.893s; isolated release 441.727s. |
| Meal/public preparation, `dcfd08b` | 15 focused cases, zero failures, 356 filtered, 0.04s; normal library check. |

The base 784-test gate does not cover the later additions. Raw evidence remains
under `build/food-request-component-20261125/`,
`build/food-request-meal-20261125/` and `build/food-request-book-20261125/`.
Initial visibility failures, intermediate passes and superseded prototypes remain
preserved. The full all-target gate, normal release, natural request/response,
complete-world conservation and long-run acceptance of the full opt-in workflow
remain open on #513. No improved survival is claimed by these component checks.

Publication-component verification at `cb27d45`: all378 library tests pass (zero failures,
ignored, measured or filtered;98.86s execution,168.74s including compilation).
The three selected compatibility targets `history_owned_payload`, `history_port`
and `native_document_cli` pass17 tests (zero failures/ignored/filtered;2.39s
execution,64.97s including compilation). Seven book cases and22 request cases are
included within the378, not additional tests. Current debug CLI probes reject
both unfinished request generation and activation flags before file use.

`build/food-request-book-20261125/independent-review.json` SHA256:
`a009e865eacb1c84a38dd42f13696af3a5bb4bc3204b7a937d2130f7ad2c3be2`.
It binds the262-file source manifest, raw logs, actual debug build fingerprint and
unchanged installed909f064d executable. That review covers395 cases across4 selected targets,
not the all-target gate or a normal release for the complete future policy.

Addressed-communication verification: all387 library tests pass (zero failed,
ignored, measured or filtered;99.38s execution,169.97s including compilation).
The same three compatibility targets pass17 cases (zero failures/ignored/filtered;
2.37s execution,66.39s including compilation). Nine communication cases are
included within387. They cover individual knowledge, public-only contact reads,
changed/dead/underage/traveling contacts, already-working listeners, paid-action
binding, failed execution, expiry/renewal, archive-only replay, forged knowledge
and a complete minimal native-owner no-mutation read. These are controlled
component fixtures, not natural daily request/response or long-run acceptance.

Raw logs, the263-file frozen manifest and provenance review are retained in
`build/food-request-communication-20261125/`. Review SHA256:
`8bd0bb46afc029970e667f455f56bb5d5a2d8a79b87a9922f9acd501137f9632`.
The current debug CLI fingerprint covers134 core inputs; unfinished request
flags still fail before file use, and the installed909f064d release is unchanged.
This is404 cases across4 selected targets, not the all-target gate. No normal
release was built or installed for this component. Full policy integration and
its integrated, complete-world and annual acceptance remain open on #513.
The initial29-case and intermediate386-case runs are preserved separately;
they are not additional final cases.

Weighted-selection/frontier verification: all398 library tests pass (zero failed,
ignored, measured or filtered;99.83s execution,99.89s whole process). The three
selected history/native CLI targets pass17 cases (zero failures/ignored/filtered;
2.41s execution,66.30s including compilation). Five new selection cases and six
entered-pass cases are included within398; all42 request cases are included,
not additional tests. The separate focused42-case run passes0.64s with356 other
library cases filtered.

The entered cases cover real selected choices/counters, source meals and work,
individual hearing, starvation-caused named refusal with original dependents,
duplicate lease preservation, expiry/renewal, fatal error restoration and complete
ordinary/native component census, reload and clone continuation. A measured pass
performs exactly two request-book replays (entry/finish). This does not establish
a full-world throughput or RSS improvement.

Raw evidence and the unchanged265-file runtime manifest are retained under
`build/food-request-selection-20261125/`. Review SHA256:
`bb4bc13053921724305112b0865178cf848efb854de3b1851c6a993e3acbebe6`.
The matching debug CLI fingerprint covers136 core inputs; unfinished request
flags still refuse before file use. The installed909f064d release is unchanged.
This is415 cases across4 selected targets, not an all-target gate or a normal
release. World-policy persistence/activation, independent donor responses,
conserved request-linked transfers and full scheduler/partial/year acceptance
remain open on #513. Initial module-path/test-loader compilation failures and
the40/41-case assertion-path failure are preserved with the successful runs.

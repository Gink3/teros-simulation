# Resident food requests

`residents::food_aid::requests` now contains observation, choice/meal evidence,
a minimal public payload, explicit request publication/expiry primitives, and
addressed local communication with a receipt-replayed book. This is a low-level
library component under
[card #513](https://dashboard.taylorkhomelab.com/tools/kanban?board=8).
There is no enabled daily request policy, weighted request opportunity, CLI flag,
automatic communication dispatch or independent donor-response integration yet.
Existing
worlds acquire no new defaults or declarations. The installed engine is unchanged.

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
World-level declarations/persistence and the actual daily dispatcher are still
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
are low-level library operations, not active policy/selector/scheduler integration.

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

This is a cold reconstruction path, not a per-resident hot-loop query. Daily
integration still needs an exclusive entered session and refreshed local indices,
without input-declared validity flags or cross-world/error trust. Profiling,
bounded-work proof, complete ordinary/native and partial continuation acceptance
remain required before enabling the full policy.

## Verification scope

The fixtures use controlled saved choices and source-equation food debits with
the public source meal observer; they are not naturally selected request days.
They exercise actual source work reservation, action claims, history recording,
archive-only replay and expiry. Minimal native-owner no-mutation cases do not
establish cold-census/year acceptance. Existing native CLI compatibility tests
exercise older enabled models, not a new request-enabled CLI workflow.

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

# Resident food requests

`residents::food_aid::requests` now contains observation, choice/meal evidence,
a minimal public payload, and explicit request publication/expiry primitives with
a receipt-replayed book. This is a low-level library component under
[card #513](https://dashboard.taylorkhomelab.com/tools/kanban?board=8).
There is no enabled daily request policy, weighted request opportunity, CLI flag,
automatic communication or independent donor-response integration yet. Existing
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

Publication still is not communication. The future donor query must receive
only a dated message actually communicated through an eligible encounter, not
the full private evidence or a live read of recipient inventory. A later transfer
can recheck current rights without making them part of an earlier donor's knowledge.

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

## Expiry and replay

`expire_due_in` publishes deterministic expiry consequences linked to the original
request receipt. It creates no new character choice, work, food, refund or action
slot. Expiry and response are separate; absence of an answer remains possible.
Revocation/communication/response transitions are not implemented yet.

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

Current book-component verification: all378 library tests pass (zero failures,
ignored, measured or filtered;98.86s execution,168.74s including compilation).
The three selected compatibility targets `history_owned_payload`, `history_port`
and `native_document_cli` pass17 tests (zero failures/ignored/filtered;2.39s
execution,64.97s including compilation). Seven book cases and22 request cases are
included within the378, not additional tests. Current debug CLI probes reject
both unfinished request generation and activation flags before file use.

`build/food-request-book-20261125/independent-review.json` SHA256:
`a009e865eacb1c84a38dd42f13696af3a5bb4bc3204b7a937d2130f7ad2c3be2`.
It binds the262-file source manifest, raw logs, actual debug build fingerprint and
unchanged installed909f064d executable. This is395 cases across4 selected targets,
not the all-target gate or a normal release for the complete future policy.

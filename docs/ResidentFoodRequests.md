# Resident food requests

`residents::food_aid::requests` implements separately versioned, opt-in
`household_food_requests_v1` under [card #513](https://dashboard.taylorkhomelab.com/tools/kanban?board=8).
Named residents choose requests and independent responses through the actual
weighted frontier chooser. Asking and hearing create no food or consent;
responses reuse finite offers, acceptance, transfer and subsequent source meals.
The Rust scheduler and CLI persist the request book with the complete world.
Absent declarations retain existing behavior. The installed engine is unchanged;
full feature acceptance, including annual controls, remains open.

## Explicit world policy

Generation requires an explicit enabled aid policy and a positive integer request
lifetime; no parameters are selected automatically:

```sh
teros-simulation generate --seed=42 --scope=region --width=8 --height=8 \
  --initialization=settlers --settler-parties=16 \
  --founding-communities=cofounding_v4 --frontier-farming=household_v1 \
  --household-planning=food_work_v1 \
  --food-aid=household_food_aid_v1 --food-aid-offered-meals=1 \
  --food-aid-retained-meals=2 --food-aid-offer-days=1 \
  --food-requests=household_food_requests_v1 --food-request-days=1 \
  --output=build/request-world.json
```

To activate on an existing aid-enabled world at a completed day boundary, use
`advance --input=FILE --days=N --output=FILE --enable-food-requests
--food-request-days=1`. The aid policy may also be explicitly enabled in that
command with its own required parameters. Activation installs only generation
policy, a typed request book and a historical declaration/baseline. It creates no
actors, choices, food, work or historical request receipts. Partial-day activation
and changes to saved rules are rejected. A repeated identical activation is
idempotent. Subsequent `advance` and `step` calls resume saved rules without flags.

The three declarations must agree on world, version, baseline and rules. Unknown,
missing, null, extra or inconsistent metadata fails execution rather than falling
back to the old model. Activation baseline cannot lie in an unfinished day.
Historical request quotes bind the actual lifetime rule, so consistently rewriting
headers cannot change already recorded choices. Chronicle and aid-block proof
contexts include the exact request declaration, including during native cache reuse.
Full checkpoint validation reconstructs the book from actual retained receipts;
serialized maps grant no validity trust.

`capabilities` advertises request protocol1 and explicit dependencies/defaults.
`inspect` includes current active request, hearing and response-offer counts only
when the policy is declared. An offered response is not fulfilled need or current
escrow. Function profiles include request pass/replay/contact scopes and saved
policy metadata. Ordinary execution and the complete `NativeDocument` owner use
the same scheduler; save/clone/export the owner to retain all prior census rows.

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
The policy-owned daily pass persists this book automatically. Standalone component
APIs retain their explicit caller-owned contract; they do not activate a policy.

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

The explicit library caller must retain the updated request book with the complete
native owner; the saved world policy does this in the scheduler. Hearing creates
only knowledge. Response offers,
acceptance and transfer are separate real choices and operations described below.
No full-world survival improvement is claimed by component checks; complete
policy and annual acceptance remain open on #513.

## Independently chosen responses

`food_aid_respond` is a separate personal choice from unsolicited
`food_aid_offer`. It appears only for the actual named person who heard an
unexpired request, while that request has no earlier response offer recorded.
The donor must have available work and a real surplus after its own imminent
meal and retained buffer. The original requesting adult must still be present in that locally visible
household. The local index and public roster are re-read; private
requester food, hunger, fatigue, inventory and preferences do not rank or fund
responses. A household does not inherit another member's knowledge.

An explicit nonnegative integer `food_aid_respond` personal weight controls
willingness. Without an override it falls back to the existing aid-offer personal
weight/redistribution preference. Zero declines responding; malformed overrides
fail. Response and unsolicited giving remain separate options alongside ordinary
activities. The sorted response target draw uses its own existing-seed/counter
domain. No post-selection override manufactures a response.

The saved `food_aid_context.food_request_response` contains a typed
`ResponseLink` under `household_food_request_response_v1`: only the dated public
need, publication/hearing receipts and named listener. It excludes the requester's
private pre-meal validation evidence. Static checks do not certify delivery.
Execution and cold offer-source readers bind it to the actual durable hearing,
publication and original request decision. Source validation remains independent
of a copied context or warmed native history proof. Rejected response attempts
receive the same actual-hearing check; sealed blocks containing them cannot use
an aid-free traversal shortcut.

The response reuses the existing physical offer operation: one real donor work
claim, finite post-meal surplus and retained buffer, a conditional offer, and
independently chosen acceptance. Quantity follows the explicit aid rules for
meals offered against the currently visible family, not a guaranteed promise to
fill the earlier dated deficit. `food_aid_respond` does not add a food ledger,
reservation or granary right. Current people, rosters, movement, work, stock and
buffers are rechecked by the existing offer/acceptance transactions. Established
settlement reserves still require their own explicit mandate integration. The
[municipal authority observer](MunicipalFoodAuthority.md) supplies current
political approval evidence; it grants no food rights by itself. The
[explicit allowance ledger](MunicipalFoodGrants.md) adds independent municipal
votes and revocation; it does not fund a household response offer or deliver food.

The request book derives `OfferedResponse` entries directly from actual linked
aid-opening receipts; it creates no synthetic response event or extra work.
`Book::offered_responses` reports offers made, not currently available escrow,
accepted food or fulfilled needs. One offer is recorded per dated request, and
expiry releases this current entry while preserving historical receipts. Failed
offers do not set it. A refusal remains a named `food_aid_unavailable` attempt;
voluntarily choosing another action does not fabricate an explicit refusal vote.
Unaccepted offers may expire or be withdrawn, and starvation remains possible.

The entered pass keeps both books current. A caller using a separate cold aid
writer must refresh the caller-owned request book through actual history replay
before its next current-world query. A cold caller must persist both updated books
when a world policy is active; it cannot leave the policy-owned map stale. The
normal scheduler maintains both books through the entered pass. A configured
component example runs request, response,
acceptance and a later source meal on consecutive frontier days, with physical
food conserved and no retroactive meal credit.

## Withdrawal preparation

`requests::retraction` provides read-only preparation for the explicit
`food_request_revoke` action. `observe` requires an active publication owned by
the original named requester, the actual individual who heard it, a fresh
reachable encounter, the current household roster/meal observation and available
adult work. A different household member or an uninformed bystander cannot inherit
that authority. The requester can prepare withdrawal after actual food has arrived;
preparation preserves the separate offer, accepted transfer and historical ask.
Listener stock, hunger, fatigue and personal preferences are not consulted.
Preflight errors retain their original contact/meal causes so callers can
distinguish ordinary unavailability from corrupt frames or unsupported models.

`bind` retains the exact currently saved positive named choice, one-person crew
and fresh draft. Unknown decision fields survive; serialized validity flags do not
grant trust. `retraction::meal::capture` checks the actual source decision receipt,
post-choice meal/support arithmetic, unchanged living roster/name/location/fatigue,
unspent work and continued contact. A changed/dead household or unavailable actor
cannot inherit the pending choice; corrupt frame/roster/proof remains an error.
The private draft/evidence includes own meal facts for validation; it is not a
public notice to send to listeners.

These preparation operations neither select withdrawal nor claim work, retract
knowledge, record withdrawal, mutate the book or cancel an offer. They are cold
preparation/query APIs. The daily executor reuses the exclusive validated pass
rather than cold-replaying the book per resident.

## Explicit paid withdrawal

`book::revoke_in` accepts the bound intent and actual source choice receipt after
the real source meal. It cold-validates the current book once, recaptures the
physical meal/roster/contact evidence, then reserves the original requester for
one person-day, claims the real action slot and increments labor and fatigue.
The directly addressed original hearer receives the minimal withdrawal notice;
no listener work, private account details, food or retroactive meal credit are
added. The named `food_request_revoked` receipt links to the actual choice.

Replay clears that dated active request, its current response metadata and the
original hearer's current knowledge. The historical ask, hearing, source choice,
physical transfers and independent financial offers remain intact. An existing
unaccepted response offer can still be independently accepted after withdrawal.
A response selected earlier but not yet paid/published must refuse as
`RequestUnavailable` before claiming work. The cold writer checks actual history;
the entered financial pass borrows its exclusive current request book, preserving
two request-book replays per complete frontier pass. Historical financial readers
continue checking original source joins without requiring an active request.

Expected changes in household/contact/work availability and finite action leases
refuse before writes. Malformed history, proof, arithmetic and unsupported frames
remain errors; unexpected failures after mutation mark execution failed. The
caller must persist the updated typed request book together with the complete
native owner. A policy-owned serialized book left stale is rejected by validation.

This explicit cold transaction is also reused by the entered daily transaction
without additional per-resident cold replay. Its original component fixtures use
controlled withdrawal choices and real source meals. Weighted daily execution is
described below; annual controls and full feature acceptance remain open on #513.

## Weighted daily withdrawal

In a request-enabled world, a character's explicit nonnegative integer
`weights.food_request_revoke` opts into considering withdrawal. Missing or zero
values offer no new action, preserving prior action sets and random counters.
Malformed values fail rather than silently selecting a fallback. No default
preferences, new food, work or access rights are assigned by loading a world.

Only the original requester can choose to retract their own unexpired published
request. The actual original individual hearer must still be alive and reachable.
The prepared opportunity uses public contact facts and the requester's own
current meal/roster facts; it does not consult the listener's private stock,
fatigue, preferences or work claims. It can coexist with accepting an already
published aid offer. A positive weight offers an alternative, not a guaranteed
outcome: the shared chooser draws among the character's actual weighted options.

The normal complete frontier loop saves that named choice and its draft, retains
the actual source decision receipt before the meal, then eats and rechecks the
living roster, contact, finite work and action lease. Success spends work and
communicates the withdrawal. Ordinary post-choice starvation, changed contact or
finite action refusal records a named, source-linked
`food_request_retraction_unavailable` receipt with zero withdrawal labor/transfer,
preserving the active request and historical ask. Corrupt source/frame/proof
remains fatal; unexpected execution errors poison the entered pass.

The validated request pass owns both preparation and execution without per-person
historical replay. Entry and finish retain the two-replay-per-pass bound. The
saved policy persists both books through the normal scheduler and partial job
boundaries; no separate CLI withdrawal activation is required. Cold previews
still require the existing prepared habitat and started household-turn boundary.
Configured end-to-end tests declare preferences before the first turn; they do
not alter the original natural seed battery or annual controls.

## Expiry and replay

`expire_due_in` publishes deterministic expiry consequences linked to the original
request receipt. It creates no new character choice, work, food, refund or action
slot. Expiry and response are separate; absence of an answer remains possible.
Explicit paid request revocation is described above. Conditional response offers can be
revoked or expire through the existing aid model; those are separate from
revocation of the request itself.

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

Historical evidence is scoped to the source at each commit; counts across
revisions are not additional current tests. The original all-target gate does not
cover subsequent additions.

| Component | Verification at that revision |
| --- | --- |
| Draft/binding, `924bd38` | 784 tests /92 targets, zero failed/ignored/filtered,1129.893s; isolated release441.727s. |
| Meal/public preparation, `dcfd08b` | 15 focused cases, zero failures,356 filtered,0.04s; normal library check. |
| Publication, `cb27d45` | 378 library tests,98.86s execution/168.74s process;17 compatibility tests/3targets,2.39s/64.97s. Seven book and22 request cases included. |
| Communication, `7831835` | 387 library tests,99.38s/169.97s;17 compatibility tests/3targets,2.37s/66.39s. Nine communication cases included. |
| Weighted frontier execution, `b93d119` | 398 library tests,99.83s/99.89s;17 compatibility tests/3targets,2.41s/66.30s. Five selector/six pass cases and42 request cases included. |

The selected compatibility targets for those revisions are
`history_owned_payload`, `history_port` and `native_document_cli`. Their full
library/compatibility runs have zero failed, ignored, measured or filtered cases.
The publication, communication and frontier revisions used4 selected targets
each, not all targets; no new normal release was built or installed for them.
A separate focused42-case frontier run passed0.64s with356 others filtered.
Minimal owner queries are distinct from the later complete component census,
reload and clone comparisons. Two profiled request-book replays per frontier pass
establish bounded replay count per pass, not full-world throughput/RSS improvement.

Raw logs, frozen manifests, initial failures, intermediate passes and superseded
prototypes remain in the following directories. Each review is
`independent-review.json`; SHA256s bind its evidence rather than granting validity
trust to future readers:

| Artifact directory under `build/` | Review SHA256 |
| --- | --- |
| `food-request-component-20261125/` | `37b0dbe40c787e126f31e1807cb5a1ea6a3119836fba1e7847d0ab5318a91acf` |
| `food-request-meal-20261125/` | `f52c341a878100d2f553e624ba2f459f2d41f81a048e6f632de3ac968578822c` |
| `food-request-book-20261125/` | `a009e865eacb1c84a38dd42f13696af3a5bb4bc3204b7a937d2130f7ad2c3be2` |
| `food-request-communication-20261125/` | `8bd0bb46afc029970e667f455f56bb5d5a2d8a79b87a9922f9acd501137f9632` |
| `food-request-selection-20261125/` | `bb4bc13053921724305112b0865178cf848efb854de3b1851c6a993e3acbebe6` |

Full enabled-policy all-target/release, naturally generated complete-world
conservation, actual scheduler/partial continuation and original annual controls
remain required on #513. Existing installed909f064d stays unchanged until that
acceptance. Malformed/incomplete generation or activation flags refuse before file use;
existing worlds acquire no defaults. Component checks do not establish
an overall survival, speed or memory improvement.

Independent-response component verification: all408 library tests pass (zero
failed, ignored, measured or filtered;100.34s execution,173.24s whole process).
Ten response cases and all52 request cases are included within408. The expanded
five compatibility targets add `food_aid_owner_proofs` and
`food_aid_terminal_publication` to the three above:27 tests pass (zero failures,
ignored, measured or filtered;223.11s execution,292.03s including compilation).
These are435 cases across6 selected targets, not an all-target gate.

Configured consecutive frontier days verify independent asking/responding/
acceptance, finite physical transfer and a later actual meal. Negative coverage
includes no hearing, zero/mixed willingness, unavailable work, insufficient own
surplus, movement, duplicate leases, unaccepted offer revocation/expiry and
ordinary/native source tampering. The sealed-source test warms actual native
proofs, repacks the hearing with a changed name, confirms generic history remains
valid, and checks that both successful and refused responses still fail the
independent actual-source join. Complete component census, whole-owner
read/clone/reload and consecutive frontier continuation match ordinary execution.
These are not new-policy scheduler partial checkpoints or annual worlds.

Raw evidence, the266-file frozen manifest, initial49-case failure, corrected51-case
run, pre-guard408/27 runs and targeted source guard are retained under
`build/food-request-response-20261125/`. Review SHA256:
`3fcd5f4c75d59b0420edbbc9e7a9b718a062797a5517e17036c3ea9b1aca64da`.
The matching debug build covers137 core inputs. Unfinished request CLI flags still
refuse before file use; no normal release was built or installed. Versioned world
policy/persistence, request revocation, settlement mandate integration and full
scheduler/partial/year/release acceptance remain open on #513.


Policy integration validation is recorded under
`build/food-request-policy-20261125/`. Its generated seed42/43/44 worlds at day30
retained complete ordinary/native parity and31 census samples, including repeated
partial-job reloads, but produced zero requests and zero responses. There were32,
zero and46 retained decisions respectively with asking among the options. The
fixed-battery positive-request assertion failed; all resulting worlds and logs
are retained. Eligible requests have lower relative weight than urgent forage,
and a positive opportunity does not guarantee it will be chosen. No rules,
personal weights, supply or original controls were changed to force charity.
These negative outcomes do not establish natural response or survival acceptance.


Versioned policy integration, commit `266d20e`, passed the locked all-target gate:
841 cases / 93 targets, zero failed/ignored/measured/filtered, 2561.679s. Its isolated
normal release built in 494.621s; executable SHA256
`4625adf06044db48fd96ae608fbef9d170869892fb6748082e0c6cedaf403dff`.
Review `build/food-request-policy-20261125/independent-review.json`, SHA256
`bb88f4a1efb25f5163e18219e6002a9f04e09b17d71bfd0118ab3947006f60df`,
binds source/build and complete ninety-day ordinary/native continuations, each
with 91 census rows:

| Seed | Jobs | Partial reloads | Requests | Response offers |
| --- | ---: | ---: | ---: | ---: |
| 42 | 7,748 | 209 | 2 | 0 |
| 43 | 7,517 | 203 | 0 | 0 |
| 44 | 7,118 | 192 | 2 | 0 |

Unmet needs are retained. Complete-world outputs and counters also match an
independent optimized-test compiler run. This is not original full-world annual
or survival acceptance. Installed engine `909f064d` remains unchanged.

Preparation-only validation at `ee3a879`: all 431 library cases passed in the main worktree
(zero failed, ignored, measured or filtered; 102.51s), including 15 withdrawal
preflight/meal cases. Selected `history_owned_payload`, `history_port` and
`native_document_cli` compatibility cases pass 17 cases /3 targets in 2.37s,
zero failed/ignored/filtered. The 15 new cases are included within 431, not
additional cases. A preceding isolated copy passed 430 library/14 focused cases
and 17 compatibility cases before typed preflight errors were strengthened.
Those intermediate checks and the earlier prototype failures remain under
`build/food-request-retraction-20261125/`.

The CLI compatibility cases exercise existing execution, not withdrawal dispatch.
New withdrawal choices/meals are controlled fixtures, with minimal owner
read/clone/reload checks; no natural selected withdrawal or cold-census/year
claim. The original publication/response fixtures run actual source frontier
loops; the later withdrawal meals use declared source equations.

The withdrawal component has no new all-target gate or normal release. The
parent policy gate/release does not cover these additions. Current review
`build/food-request-retraction-20261125/main-review.json`, SHA256
`1ccf866365129ddd09aa772523cfed69a2e627474ed88bba7ff2e6fd9b57ba54`,
binds 265 runtime/test input files and 140 runtime build inputs, core fingerprint
`850d965ec524e93fa88d31877ecb299095190337c619cf1789fe811ffbf2b29e`.
Capabilities except build identity remain unchanged; the installed engine is
unchanged. Automatic withdrawal execution, established reserve mandates, full feature
gate/release, original annual controls and matched release profiling/RSS remain
open on #513.


Cold paid-transaction validation at `603d65c`: all 441 library cases passed (zero failed,
ignored, measured or filtered;104.56s execution,180.24s whole command). The ten
paid withdrawal cases and all 85 request cases are included within 441. The five
selected compatibility targets listed above pass 27 cases (zero failed, ignored,
measured or filtered;224.10s execution,294.86s whole command). These are 468 cases
across six selected targets, not the all-target gate or a normal release build.
The existing unrelated unused-mut warning in leadership.rs is unchanged.

Coverage includes real source meals, finite work/action refusal, starvation after
choice, independent offer acceptance after withdrawal, both public writers
rejecting an unpaid response after withdrawal, archive-only replay, complete
component native census read/clone/reload and changed actual source under warmed
owner proofs. The explicit transaction performs one cold request-book replay;
complete entered frontier passes retain two replays. No new choice defaults,
CLI flags or withdrawal dispatch are installed.

Raw checks, earlier failures and the unchanged 263-file runtime/test-input
manifest remain under `build/food-request-revocation-20261125/`.
`validation-review.json` SHA256: `5c06042c3ae262b05fa343b5e45710850946529ca1fe216163cc43a706137701`.
Installed release `909f064d` is unchanged. Automatic weighted withdrawal,
established reserve mandates, complete feature all-target/release acceptance,
original annual controls and matched release profiling/RSS remain on #513.


Weighted withdrawal integration validation: 449 library cases pass (zero failed,
ignored, measured or filtered;105.00s execution/180.96s command), including eight
new withdrawal-choice cases. The five selected compatibility targets pass 27
cases (zero failed/ignored/measured/filtered;263.68s/273.49s). The new generated
scheduler/CLI case passes578.74s/581.37s, with four other CLI cases filtered.
These are 477 cases across seven selected targets, not the full all-target gate.

The configured eighteen-day world retains nineteen census frames. Ordinary and
complete native execution match across 1,422 real scheduler jobs and 83 actual
checkpoint reloads, producing sixteen requests and seven paid withdrawals.
Actual CLI step/advance/validate matches the complete decoded ordinary world;
initial and partial inputs are preserved. Personal preferences are declared before
the first turn, with other generation inputs and initial food unchanged. This is
configured end-to-end execution, not naturally selected withdrawal from the
original seed battery or evidence of improved survival.

The earlier eight-day scenario had no withdrawals because households begin with
fourteen days of food. Its input and failure log remain; the extended unchanged
scenario also saves its complete day-eight checkpoint and terminal world before
positive assertions. Initial fixture failures exposed missing prepared-turn
boundaries and native numeric normalization; those logs are retained. Whole
native-owner comparisons include every census row and normalize only the existing
whole-number JSON representation.

Evidence: `build/food-request-withdrawal-choice-20261125/validation-review.json`,
SHA256 `e3e39fb23b4c0f62ac92e17c613853b31e675a9f08773729a383b495ad2c3551`. Its final manifest binds264 runtime/test inputs; only
this integration test's horizon/evidence handling changed after the passing
library source snapshot. Compatibility and scheduler checks ran concurrently;
these debug times are not production benchmarks. Live perf sampling and debugger
attachment were unavailable; errors remain in the artifact directory.

No new normal release was built or installed. Established reserve mandates,
complete feature all-target/release, original annual controls and matched release
phase profiling/RSS remain open on #513. Missing/zero personal withdrawal weights
preserve old action sets; loading a world adds no new defaults.

Actual municipal allowance communication is documented in
[MunicipalFoodNotices.md](MunicipalFoodNotices.md). Approval and hearing alone
do not supply physical food or recipient acceptance.

The explicit private-store delivery component is described in
[Owner-authorized settlement food deliveries](OwnedStoreFood.md). The opt-in
[automatic private-store response policy](StoreFoodResponses.md) adds actual
settled contacts and owner/recipient dispatch. Municipal/shared-store physical
delivery remains separate.

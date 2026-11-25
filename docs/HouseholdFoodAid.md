# Conditional food aid between named households

Teros card **506**, related to 317 and dependent on accepted recovery 500, tracks
this explicitly opt-in Rust-only `household_food_aid_v1` extension. The
[verified native integration](NativeFoodAidIntegration.md#accepted-rust-release)
is accepted on Rust main. Loading a world does not activate the policy.
The streaming replay and
camp benchmarks retain their original sources, worlds, ordering and processes.

## Problem and existing authorities

More aggregate crop food has not established better household survival. The
complete recovery annuals preserve mixed outcomes; the current meal reader
observes partial/zero proportional support in both snapshots. Those support
records are not physical item-transfer receipts or a full explanation of past
deaths. Never tune this feature just until the named seeded victims survive.

Existing settlement `food_work_with_roster` already uses actual named weighted
decisions and finite accepted labor. Reuse it. Existing founding/entry operations
can transfer food into settlements; they do not constitute a general voluntary
household aid offer. Existing cofounding agreements retain their separate signed
terms, private tools and escrow. This proposal spends only a donor party's owned
carried food; it cannot spend granaries, shared camp escrow, crop seeds, tools,
another household's food, an expected harvest or incoming merchant cargo.

## Conditional offer, independent acceptance, physical transfer

A real named household speaker may choose `food_aid_offer` for another locally
observed active household. Its terms name the world, donor and recipient,
author, current eligible recipient contacts, physical member rosters, coarse
location, quantity, retained-meal buffer and short explicit deadline. Personal
weights and actually known need/risk affect willingness; a positive option is
not compulsory charity or a promise that anyone will accept.

The offer is conditional communication, not a food reservation. It creates no
incoming inventory, escrow container, debt or guaranteed meal. Other legitimate
uses can consume the donor's stock. An independent actual named recipient speaker
must choose `food_aid_accept`. At its real action boundary, atomically recheck:

- Exact current policy/world, offer identity/terms, status and deadline.
- Living original author and actual recipient speaker, current household
  authority and the recorded eligible contact; no inherited consent from a dead
  or unrelated actor.
- Current physical member rosters and common high-level chunk, with no ongoing
  travel. Chunk co-location is a macro-simulation meeting condition, not a claim
  about Godot tactical distance or collision.
- Current donor ownership and carried stock, positive exact offered quantity,
  and enough remaining food for the declared number of current donor meals.
  Changed local dependents or another household's reserves cannot silently
  validate an old quote.
- Actual available speaker labor and the existing one-action/person-day budget;
  prior spending, held service, fatigue and meal timing remain binding.

Only successful acceptance debits donor food and credits recipient food by the
same exact amount. Partial fulfillment is not silently substituted for agreed
terms. Competing acceptances recheck the now-current stock; one cannot duplicate
an already completed transfer. Do not take food on behalf of a recipient who
never chose to accept. The donor may choose `food_aid_revoke`; expiry and failed
acceptance preserve explicit reasons. Reopening requires a new actual decision.

A conditional consent may cover ordinary intervening stock changes only while
its exact stated retained-buffer/roster/authority conditions still hold. It is not
a blank authorization over future private inventory. Neither side receives
another person's work assignment or equipment consent. Child-only households
receive no synthetic adult or coerced guardian; dependent care/admission requires
its own future rules. This first scope is active frontier households, not a
settlement treasury, caravan interception or general container-gifting system.

## Calendar, knowledge and failure

Keep the current frontier order. Nonforage actions execute after the acting
household's meal. Prepare conditional options before the decision, then rederive
actual effects after the real meal: a birth/death, food change, revoked authority
or unavailable speaker can invalidate the quote. A transfer to a household that
already ate does not retroactively change its support score or prevent an earlier
death. The food stays in actual carried stock for a later ordinary meal.

An unaccepted offer is never included in a safe-meal forecast. A valid transfer
still cannot guarantee future foraging, travel or another speaker's choice.
Preserve refusals, failed relief and deaths. Recipients and offers come from
current local encounters/communications, not a global search of private hunger
scores. The later actual meal has its own conserved allocation and cause;
proportional reproductive support is a separate observation.

One active offer per donor bounds the durable active book by the number of
households, rather than an unrelated fixed world-size cap. Build local identity
indexes once for an immutable frontier pass, refresh them after actual movement,
expiry, revocation or transfer, and re-read mutable stock/rights at every commit.
Do not use a cross-day permission cache, global repeated household-pair scan,
future RNG inspection or actor/job sampling. Persist explicit expiry/buffer
parameters before calibration; none is selected as a survival-guaranteeing default.

## Persistence and compatibility

Declare the new policy separately, with explicit dependencies on the existing
finite-food/frontier/household model. Support pristine generation and explicit
completed-boundary activation; reject partial-day activation or changed saved
parameters before mutation. Loading does not upgrade or repair a world.

Opening policy balances anchor the actual existing party food, granting no food
or retroactive aid. Add incoming/outgoing transfer ledgers only under the new
version. Preserve the old ledger equation and saved bytes when disabled. Future
party creation must initialize from its actual funded inputs, not a free policy
endowment. No new physical food account exists before a successful transfer.

Persist actual offer/accept/revoke choices, terms, author/recipient names,
refusals and conserved transfer effects. Expiry is a consequence of the original
named offer and deadline, not a fabricated fresh character decision. Bind durable
receipt IDs, parent offers, both balances and real labor/action records. Cold
replay after ring rollover must reconstruct the active/retired book and verify
all transfer counters/quantities without inventing consent from today's roster.
Cross-world snapshots and caller-supplied validity flags cannot mint authority.

## Implementation and acceptance

First implement typed conditional terms and fresh read-only bindings, then the
ordinary transfer transaction and replay, followed by actual weighted options,
explicit activation and CLI capability declarations. Intermediate calculations
or hand-authored fixtures are not an integrated policy or completed feature.

Public-boundary cases must cover successful independently chosen transfer and a
later ordinary meal, refused aid, expiry/revocation, changed/dead/foreign actors,
private/insufficient stock, new dependents, travel, labor collisions and competing
acceptance. Check source/recipient conservation, no retroactive meal, no invented
crew and no double transfer. Show a natural local production opportunity as well
as controlled failures. Full native-owner partial save/reload must match an
independent ordinary execution, including older census and retained decisions.

Require own all-target gate, pinned normal release and exact disabled legacy,
V1 and recovery outputs. Freeze normal seeds and both original 1,401-person
horizons before policy calibration; do not drop actors, shorten years or restart
old runs. Report actual offers/refusals/transfers/meals, population/deaths, labor,
unknowns and phase/caller/RSS costs. Retain negative/mixed outcomes and compare
access rather than crop totals alone. Broader settlement procurement, migration
and full resident-led world acceptance remain separate; card317 is not completed
by an aid transaction. No installation before the whole scoped acceptance.


## First conditional binding component

`residents::food_aid` now provides strict serialized `Terms`/named member rows
and read-only prospective `Balances`. `draft` binds actual current physical
households, a named adult author, sorted recipient contacts, local chunk, finite
carried stock and explicit quantity/deadline/retained-meal parameters. It does
not select a willing recipient or inspect hidden hunger. Current frontier
phase20/day/world and labor clocks must agree. The two parties must be active,
local and not traveling; duplicated/foreign members, invalid resources and
out-of-grid coordinates refuse.

`recheck` preserves exact names, dates and physical rosters, requires an original
recipient contact with current available labor and no mandatory rest, and
recomputes source/recipient balances with checked arithmetic. Ordinary stock
changes can satisfy conditional terms only while the current donor still retains
the stated meal buffer. Outside reserves/cargo are never funding. Overflow,
expired terms, changed people, travel and inadequate stock remain refusals.
The original author's offer-day work is not charged again during recipient
acceptance; the actual offer/accept action records remain to be implemented.

These APIs are deliberately not authority tokens. Caller-created terms or
prospective balances do not establish actual donor consent, an active published
offer, current revocation/book status, knowledge, the real recipient choice or
a previous meal. The module makes no policy dependency/activation decision,
spends no labor, mutates no world and draws no RNG. In particular, its phase20
check alone does not prove the acting household has already eaten; the future
transaction adapter must bind the actual nonforage meal/action boundary and
recheck again after the real meal. No CLI feature or capability is advertised.

Ten focused cases pass with zero failed or ignored: immutable finite named
balances, conditional stock changes, private outside reserves/cargo, movement/
travel/foreign world, deaths/new dependents/names, child/claimed/resting speakers,
held service/future clocks, actual-day expiry, strict shape/unknown fields, and
overflow/duplicate roster refusal. They compile this exact new module through a
bridge to the accepted immutable kernel's public member/labor helpers; this is
not a new combined kernel gate or proof of a successful production gift.
Library/module hashes and build/test timings/logs are under this worktree's
`build/food-aid-tests/`. Own full-source gate, executed transactions, durable
consent/replay, real weighted choices, activation and full-scale acceptance
remain required. The policy remains unimplemented and uninstalled as a whole.

## Immediate published-offer evidence

`food_aid::evidence` now captures an already recorded donor choice, its actual
spent labor entry/claim and the completed current action receipt. It requires the
same named author/group, exact serialized terms, selected author-only crew,
positive offered choice weight, declared choice/action, actual day/phase/world
and current rosters/finite balances. The donor's already spent offer work is not
mistaken for an available new work slot or charged a second time.

The receipt must be a valid current published `frontier/food_aid_offered` event,
indexed by a positive completed action lease, within the actual history sequence.
Its cause/action ID and captured actor/group attribution must match the recorded
choice. Exact effects say one labor unit and zero transferred food; hidden food
movement, changed terms, missing decisions, wrong claims and uncompleted receipts
refuse. Current capture is read-only and never publishes or modifies an offer.

A strict serialized `OfferEvidence` retains these specific records. Its
`check_retained` checks static shape/attribution/term bindings only. It retains
no historical physical-stock certificate: an offer moves no food, and actual
transfer balances belong to the later transaction. It does not prove archive
existence, a current active/nonrevoked book entry, the actual
random draw, communication/knowledge, the preceding meal, independent recipient
consent or permission to transfer anything. Historical evidence is not recomputed
from today's roster. A future transfer adapter still needs the real post-meal
boundary and both actual decisions plus a fresh current authoritative book.

Eight added contract cases and the prior ten binding cases pass: successful
read-only capture/serialization, absent/declined/other choice, unspent/wrong work,
missing/uncompleted/unpublished/out-of-sequence receipts, substituted terms or
hidden transfer, changed living author, actor/cause/attribution tampering and
unknown serialized authority flags/old clocks. The positive fixture declares a
new aid choice; it does NOT claim a naturally produced scheduler or weighted aid
run. Real public APIs remember it, spend labor, claim an action lease, publish
and complete its receipt. The feature has no scheduler options or activation yet.

Final eighteen-case results are under
`build/food-aid-evidence-tests/final4/`, with both source/module and linked public
kernel-library hashes. Build takes 1.64s; test execution 0.013s; zero failed or
ignored. Earlier standalone module-path and fixture-borrow compiler failures are
retained under the parent test directory; their fixes do not change production
behavior. Intermediate passing checks are retained separately, not counted as
additional independent cases. The earlier immutable462 all-target gate remains
its own source's check; it does not cover this new evidence module. A current
combined gate and all actual publication/transfer/replay/choice/activation/full
population requirements remain pending. No installed binary or policy changes.

## Explicit nonforage meal boundary

`food_aid::meal` adds strict `BeforeMeal` and `PostMeal` records. The first
observes the current physical named roster, carried food, consumed-food ledger,
hunger, fatigue and each prior support record before the acting household eats.
It requires the actual pending frontier phase/day and supported survival2
`chosen_foraging_before_meal` plus reproduction1 rules. This observes facts only;
it does not advance a meal or create an action.

Post-meal capture must find the acting household's actual recorded aid decision,
canonical household/day action ID, named adult and unchanged one-person crew,
with the identical before-meal record in its context. Captured survival-priority
facts must agree with that record and describe nonforage timing. Current physical
food must equal opening food minus the actual population-bounded meal; the
consumed-food ledger, hunger and unchanged fatigue must agree too. Every support
record must match the existing public observer's proportional accumulation,
rounding, cause and meal location. A fractional earlier meal can make daily
support full without making this meal's physical consumption full.

An unchanged premeal roster cannot certify the third-short-meal boundary, where
the ordinary source kills a member. New dependents, departed/dead people, changed
actors, unsupported models, wrong clocks, forged support or an unspent meal debit
refuse. Later incoming food cannot retroactively rewrite this witness: a new
capture after the stock change fails, while the retained earlier arithmetic
still describes its original boundary. The transfer adapter must capture before
its own physical effect and preserve actual meal order.

Seven additional contract cases plus the preceding eighteen pass, zero failed
or ignored. Final build takes 2.55s and execution 0.026s against the unchanged
accepted kernel's public helpers. Tests cover full food/ledger/support agreement,
missing physical debit, zero consumption before later stock, accumulated support
versus real quantity, changed roster/actor/model/phase, forged support/fatigue or
authority flags, and the death boundary. These fixtures declare the new aid
choice and model the private `consume_meal` debit equations; the public
reproduction observer writes the support rows. They are not a natural scheduler
aid run, an actual gift or whole-runtime acceptance.

Source/library/module hashes and final twenty-five-case results are under
`build/food-aid-meal-tests/final2/`; earlier checks are retained separately and
not added to the independent case count. These witnesses do not prove current
consent, an active offer book, archive existence or transfer authority. The
actual offer book, independent recipient transaction, durable replay and
scheduler/CLI integration still have to join all of those facts. The earlier
immutable462 gate covers that earlier source only, not this new module. No
policy, inventory, installed binary or Python/Godot behavior changes here.

The current integrated library at `f790b3a` also passes
`cargo check --locked --lib -j1` with dev debug info/incremental disabled:
49.01s whole command. This compiles the new terms, evidence and meal modules
inside the real crate, beyond the focused bridge tests. One existing
`unused_mut` warning remains in unchanged `residents/leadership.rs:250`; no
unrelated code is changed for it. Raw compiler and GNU-time logs are under
`build/food-aid-current-check/`. This is a compile check, not a current-source
all-target test gate, a complete aid policy or an installed feature.

## Receipt-backed offer lifecycle (development branch)

The food-aid branch is now based on the accepted streaming core through merge
`6bc7b6d`. The new `food_aid::offers` component publishes an opening only after
capturing the actual current named choice, spent labor, completed ordinary work
receipt and post-meal witness. One active offer per donor and its last opening
day prevent duplicate publication or resurrecting an expired offer. Publication
moves no food and reserves no inventory. Expiry derives from the original named
author, opening receipt and deadline; it spends no new character action and
creates no refund.

The saved book is rebuilt from marked durable receipts and compared with the
stored book. Every opening is also checked against the independently archived
ordinary work receipt and its retained decision. An internally consistent copy
inside a forged book and opening cannot substitute for that source. The loader
requires a valid complete history before using the bounded replay visitor. A
compressed archive remains readable after the recent ring is cleared, including
legacy floating-point archive indices. Support records compare canonical numeric
meaning so codec conversion of whole-valued floats preserves their meaning.

New marked events require an explicit matching history declaration and occur
after its starting day. Existing unmarked event names keep their old meaning.
Sealed-event validation proofs include the exact optional aid declaration;
removing or changing it cannot reuse a proof established under another header.
Checks cover that case with archived events and an empty recent ring.

Expected refusals occur before publication. A history-writer execution failure
returns an error without publishing a successful book entry; this does not
promise rollback of an internal history-writer failure. A world carrying a
recorded execution error cannot be used for further offer operations. The
scheduler explicitly refuses staged aid state before changing jobs or resources:
execution, activation and recipient transfers are not integrated yet.

These standalone operations replay complete history on each call and read the
indexed parent block for each opening. This bounds decoded memory on eligible
archives but is not an acceptable repeated hot-path cost. A private pass-scoped
session and local opportunity index must precede scheduler integration. No
caller-supplied permission cache or cross-day proof will replace fresh balances,
rosters, work and consent checks. Recipient acceptance/physical transfers,
revocation, transfer ledgers, real weighted choices, activation and whole-feature
acceptance remain outstanding. Main and the installed binary are unchanged.

Current-source validation is recorded in
`build/food-aid-offer-tests/current/result.json`, with source hashes, exact logs,
GNU-time reports and the source patch. The complete library profile passes
254 cases, zero failed/ignored, 31.61s execution and 93.48s including compilation.
This includes 34 food-aid cases and the additional archived-declaration reuse
case. The selected integration profile passes `household_planning` (9 cases,
0.80s), `recovery_active_native` (1 case, 9.71s) and `recovery_journal` (12 cases,
1.39s), zero failed/ignored, 71.26s including compilation. Source hashes match
the checked files. The unchanged `leadership.rs:250` unused-mut warning remains.
An earlier library run (253 cases, before the independent-source check) and
focused intermediate runs are preserved separately and not added to these counts.

These checks are the current development checkpoint, not the required all-target
gate, natural aid execution, full native aid acceptance or release comparison.
The earlier immutable binding gate covers its older source only. No feature
installation, survival improvement or completed card506 is claimed.

## Independent acceptance and conserved transfer (development branch)

`offers::accept` now implements a controlled recipient transaction. The named
recipient's actual current choice must be present both in the decision roster
and in its separately published same-day `decision/food_aid_accept` event, after
the offer opened. It must independently choose acceptance with positive weight
and bind the exact opening ID, terms, original recipient contact and before-meal
record. These APIs do not choose the action or draw randomness. Full natural
weighted-option generation is still outstanding.

The transaction reloads the authoritative receipt-backed book and rechecks the
current original rosters, living actors, location, travel, deadline, carried
food, retained buffer and speaker availability. It captures the recipient's
actual post-meal state before any incoming food. Declined/changed choices,
changed actors or dependents, insufficient stock, expired terms and conflicting
labor/action leases refuse before any claim, publication or physical mutation.
Ordinary intervening donor spending is allowed only while the exact offer can
still be fulfilled with its retained-food buffer.

Successful acceptance spends one current recipient action and shared labor
claim, adds one party labor unit and the ordinary bounded frontier fatigue
increment. It spends no second donor action. After successful durable receipt
publication, donor debit, recipient credit and incoming/outgoing counters commit
under the same exclusive world borrow with no subsequent fallible operation.
Internal history-writer errors can leave an execution error and spent claims;
no rollback or resumed execution is promised for those faults, and they never
publish a successful book or move physical food.

A transfer receipt retains the opening and independent recipient-decision IDs,
both named choices through their source receipts, exact current balances,
post-meal witness, spent work and before/after transfer totals. Cold replay
matches the independent archived recipient decision, consumes each offer only
once and verifies both households' current aid counters against reconstructed
totals. Counters are separate `aid_received_food` and `aid_given_food` fields;
legacy transferred-food meanings are preserved. A duplicate cannot credit food
again. An expired or otherwise failed offer never refunds or creates food.

The recipient's earlier consumption ledger, hunger and proportional support are
not repaired by incoming stock. A controlled test also invokes the real private
frontier `consume_meal` on the next day: the received stock funds that later
meal while its earlier zero-support receipt remains unchanged. Earlier fixture
meals still model the source debit equations and use the public support observer;
this test does not claim a naturally selected scheduler aid run.

This extends an unreleased development schema, not a load-time upgrade of a
released aid model. Scheduler/CLI activation remains explicitly disabled. The
future activation baseline and complete food-account equation, donor revocation,
private pass-scoped replay/opportunity indexes, real weighted choices and full
feature acceptance remain required. Replayed aid totals alone are not proof
against arbitrary unrelated inventory edits or all other food flows. No new food
endowment, production calibration, survival improvement or installed feature is
claimed.

Validation for this current source is recorded at
`build/food-aid-transfer-tests/final/result.json`. The focused `food_aid` profile
passes 45 cases, zero failed/ignored, 0.37s execution and 63.22s with compilation.
The complete library profile passes 265 cases, zero failed/ignored, 31.79s
execution / 31.85s whole command. Selected integrations pass
`household_planning` (9 cases, 0.81s), `recovery_active_native` (1 case, 9.48s)
and `recovery_journal` (12 cases, 1.40s), zero failed/ignored; whole command
71.85s with compilation. The focused cases are included in the library total,
not additional independent cases. Source hashes, exact patch/module and logs
are retained under `source-parent/`; hashes still match the checked files.
The existing `leadership.rs:250` unused-mut warning is unchanged.

Two earlier failed runs remain under `first/` and `current/`. The first reader
incorrectly demanded a second decision-proof copy from archive evidence. The
next version bound the independent recipient event but still used the offer as
the acceptance's causal parent, so that decision event was not retained. The
successful version points the causal parent at the independently published
recipient decision; its separate opening ID remains strictly bound to the active
offer during replay. Earlier failed/intermediate runs are not added to passing
counts. No actual new weighted choice, activation, full native aid run, current
all-target/release or original-population annual acceptance is claimed by these
controlled tests and selected regressions. Card506 remains In Progress.

## Original-author withdrawal (development branch)

`offers::revoke` now withdraws a still-open offer through the original living
signer's real later-day choice. The current roster and separately published
same-day `decision/food_aid_revoke` event must agree with the named choice,
positive option weight, original opening/terms and actual post-meal witness.
Stable identity uses the original ID and birth date. A renamed signer retains
that identity and records their current name without rewriting the old offer.
Another adult cannot inherit the original actor's consent.

Withdrawal checks the donor's current active household and available work, not
whether the old offer is still fulfillable. An empty food stock, changed donor
dependents or a moved/dead recipient do not prevent withdrawal. A donor who moved
to another valid chunk can revoke from their current location. Current donor
travel or an unsupported/death-changing meal boundary still refuses under the
shared current-household/meal rules; no synthetic signer or retroactive rescue is
created. The recipient spends no action and receives no food or refund.

The original signer has already spent their action on the offer day, so
revocation requires a later day and must still be within the declared deadline. Expired
consent is retired through its existing original-author expiry consequence,
without manufacturing a new choice. A valid revocation spends one donor action,
shared labor unit, party labor unit and normal bounded fatigue increment. It
leaves physical food, consumption/support records, incoming/outgoing counters
and recipient state unchanged. Acceptance and revocation share the real
lease/labor commit helper. Expected refusals precede all claims/publication;
internal writer failures remain execution errors without rollback promises.

The durable receipt's causal parent is the actual revocation decision event so
that event survives archive rollover. Replay separately matches the original
opening ID and exact terms, validates the original signer's retained work/meal
facts and removes that active offer once. Repeated withdrawal, later acceptance
or expiry cannot spend or transfer again. Replacing the saved book with its old
active version cannot resurrect consent. A new offer after withdrawal requires
new actually spent/published named offer work; a bare new quote is insufficient.

Tests use controlled choices and helper meal equations, plus actual history,
action and shared-labor APIs. They cover changed/dead/foreign-signature/claimed
or resting actors, depleted stock, moved recipients/donors, new dependents,
renamed signers, stale or unpublished choices, wrong terms, lease collisions,
work arithmetic overflow, compressed cold replay with empty recent history and
both integer/floating archive indices, and a later newly authored offer. These
are lifecycle tests, not natural scheduler decision generation or a new native
full-world aid run. Scheduler/CLI activation remains explicitly disabled, and
main/the installed binary remain unchanged.

The remaining scoped feature work still includes the activation baseline and
complete food-account equation, private pass-scoped replay/local opportunity
indexes and profiling, natural weighted options, explicit activation and
scheduler integration with typed refusal receipts, independent ordinary/native
partial save/reload including all older census, current all-target/legacy/release
checks and frozen full original-population annuals. Revocation does not complete
card506 or the wider settlement subsistence work.

Current-source results are recorded at
`build/food-aid-revocation-tests/final/result.json`: complete library profile
276 passed, zero failed/ignored, 31.87s test execution / 94.68s with compilation.
This includes eleven new revocation lifecycle cases. Selected integration
profiles pass `household_planning` (9 cases, 0.81s), `recovery_active_native`
(1 case, 9.64s) and `recovery_journal` (12 cases, 1.41s), zero failed/ignored;
whole integration command 72.97s with compilation. Raw logs, source hashes,
patch and exact new module are retained alongside the result. The earlier
55-case focused run predates the extra reopening case and is retained separately,
not added to current independent counts. Hashes/diff checks pass. The existing
`leadership.rs:250` unused-mut warning remains unchanged. These are development
checks, not the outstanding all-target/native aid/release/full-annual acceptance.

## Physical opening accounts and existing food flows

`food_aid::accounts` reads each recorded household's actual carried food and
existing cumulative ledger. The lifetime equation is:

```text
food = initial_food + gathered_food + frontier_harvested_food + received_food
       + aid_received_food - consumed_food - transferred_food - aid_given_food
```

`received_food` already includes settlement welcome food and later departure
provisions; `transferred_food` includes settlement entry and private/shared
founding deposits. Crop harvests use the party's `frontier_harvested_food`, not a
second credit from the farmer's contribution record. Habitat regrowth, granaries,
future cargo, seeds and camp materials are not carried food. Arithmetic uses
i128 for intermediate sums, while physical accounts retain nonnegative i64
quantities. Missing optional counters mean zero; malformed/null/negative counters
and missing initial endowment refuse.

A `Baseline` observes all recorded households at an unopened boundary. Delta
checks bind world and household IDs, unchanged initial endowment, monotonic
cumulative counters and exact stock changes. Renames do not change the account.
New/deleted household accounts require an actual funded opening protocol; the
reader cannot silently extend its baseline. Capture preserves any historical
residual for inspection and does not repair it. A caller-owned observation and
an equation match are not provenance or permission certificates.

`Book::at_boundary` now stages a read-only opening only when all lifetime accounts
balance and no prior/staged aid declaration exists. It validates existing history
before staging the opening, so deleting declarations cannot silently rebase old
marked events. It neither installs policy
nor grants food. An anchored book stores that opening; publication binds its
streamed SHA-256 digest in the small history declaration. Subsequent loads check
the original digest, world/epoch, opening equations and every current household's
stock-flow delta before replaying aid. Changed or removed openings cannot fall
back to unanchored storage. The header is written once rather than copying all
opening accounts into every event/block context. Controlled tests join the
baseline to real accepted transfers, compressed cold replay and the existing
later real-meal test. Extra unrecorded inventory is rejected.

The earlier unanchored `Book::new` remains a draft-component constructor for the
existing controlled lifecycle fixtures. A future production capability must
require an anchored opening; this change does not activate either mode. The
scheduler's explicit unsupported-aid guard remains, including a generation-only
`food_aid` request with missing installed state. Pristine generation and
completed-save activation, natural choices, pass-scoped performance work and
full feature acceptance are still outstanding.

A standalone Rust diagnostic uses native ownership without exporting/cloning the
borrowed complete world or writing the source file:

```bash
cargo run --locked --example household_food_accounts -- WORLD.json > build/opening-accounts.json
cargo run --locked --example household_food_accounts -- LATER_WORLD.json build/opening-accounts.json > build/later-accounts.json
```

Reports include source input byte count/SHA-256, analysis build, all recorded
household observations, lifetime residuals and an optional opening-to-current
comparison. This is a read-only diagnostic, not execution, checkpoint validation,
activation or proof that anybody could eat. Existing shortages/deaths and all
old checkpoints remain untouched. Malformed or foreign accounts fail explicitly.

Current-source profile `food-aid-account-current2` is recorded at
`build/food-aid-account-tests/current2/result.json`: library 291 passed (32.11s),
`household_planning` 9 passed (0.79s), `recovery_active_native` 1 passed (9.81s)
and `recovery_journal` 12 passed (1.42s), zero failed/ignored. The combined command
including compilation takes 168.42s. The example target compiles with zero test
cases; that is not counted as functional coverage. The ordinary diagnostic
binary then builds in 1.18s. Source hashes and diff checks pass; the unchanged
`leadership.rs:250` unused-mut warning remains. Earlier intermediate source
checks are retained separately and not added to current counts.

The final diagnostic binary audits the four pinned original saves: opening day0,
mature day100, opening-lineage day365 and mature-lineage day365. All250 recorded
households balance in each snapshot; both day0-to365 and day100-to365 comparisons
match. The final reports, executable hash, input hashes and raw command logs are
under `build/food-aid-account-tests/worlds-current/`; an independent exact-integer
review is `current2/world-review.json`. It confirms all household IDs/worlds and
numeric observations, matches the original immutable input hashes and matches
the final reader artifact. Only derived reports below64MiB are parsed in Python;
Rust alone reads the original worlds (up to184MB) through native ownership. These
are read-only observations of already completed runs, not newly simulated aid
years, survival gains, release-performance measurements or full checkpoint
acceptance. Main and the installed executable remain unchanged; card506 remains
In Progress pending its full integration and acceptance scope.

## Local opportunities in the shared weighted chooser

`food_aid::choices` now prepares explicit offered/retained-meal and deadline
rules, local opportunities and a read-only `preview` bridge to the actual
frontier weighted chooser. This is a component of the upcoming dispatcher,
not policy activation or a simulated world day. Preview requires a valid anchored
book, entered frontier choice boundary and prepared current habitat observation.
It loads history independently; do not call this cold reference once per actor
inside the production loop. The exclusive session below loads once per entered pass; the ordinary frontier
loop still needs to integrate it.

The derived index stores same-cell active household IDs and incoming-offer IDs,
not private stocks, need scores, permissions, work assignments or forecasts.
Queries re-read current public presence, named physical rosters and the deciding
household's own food, labor and fatigue. Targets are selected from sorted visible
contacts with a recorded current-actor/day/counter draw. No global needy-household
scan, actor/day sampling or future RNG inspection occurs. Incoming selection uses
communicated terms and current public presence; donor stock is not inspected
while deciding whether to accept. Actual transactions still recheck it. The
index rejects foreign/expired references; an identity refresh is exercised by
the test-only hook ahead of production session integration. Mechanical expiry
and index updates must be dispatched before/after their actual lifecycle changes.

A donor may offer only its own post-meal surplus above its declared buffer,
capped by the offered number of meals for the observed recipient population.
An offer records no recipient private hunger/food. Acceptance considers only
its own need and a named communicated conditional offer; original-author
withdrawal considers the donor's own risk. A specific per-character
`food_aid_offer`, `food_aid_accept` or `food_aid_revoke` weight can override the
fallback, including zero. Offer fallback uses the existing current redistribution
preference; accept/revoke use ordinary work/wait weights. These are proposed
versioned decision semantics, not a production survival calibration. All three
retain ordinary weighted alternatives and select only the actual speaker's crew.

The existing shared chooser supplies the same speaker/action draws and sorted
weighted selection. A selected aid choice retains its before-meal/context and
nonforage priority; no incoming food is credited to this meal. Existing recovery
rules still treat the new action effects as unknown, so their versioned timing
integration remains part of full runtime work. Legacy `choose` calls supply no
aid query and keep their prior output. Scheduler and direct frontier execution
both explicitly refuse staged aid state rather than silently execute a reduced
model. The ordinary job path still supplies no aid query until that integration
is complete.

Controlled tests drive actual shared weighted choices through published decisions,
real private frontier meals and the real offer/accept/revoke transactions. They
cover successful future-meal support, and a recipient who still considers an
offer after an actual next-day donor meal made it unaffordable. Failure changes
no work or physical stock. Successful composition uses authored personal weights
with zero alternatives; separate counter-varied queries keep ordinary actions
positive and demonstrate multiple choices, personal refusal and value fallback.
These are controlled component tests, not a naturally generated-world scheduler
run, survival improvement, or the required full native aid acceptance. Earlier
post-meal helper fixture equations are not substituted for real meals in these
new composition tests.

Current profile `food-aid-choices-current` at
`build/food-aid-choice-tests/current/result.json` passes library301 (32.03s),
`household_planning`9 (0.79s), `recovery_active_native`1 (9.37s), and
`recovery_journal`12 (1.39s), zero failed/ignored; 170.27s including compilation.
The ten new opportunity cases are included in the library total. Raw source
hashes/patch/module and logs are retained. Initial new-unused warnings and a
fixture borrow-check error are fixed; their logs and the earlier eight-case
intermediate pass remain separate and are not added to final counts. Only the
unchanged `leadership.rs:250` unused-mut warning remains. Source hashes/diff pass.
No new production defaults, installation, full all-target/release/native aid
run or original annual feature acceptance is claimed; card506 remains open.

### Execution core and persistence boundary

Opening, acceptance, revocation and expiry now separate their private execution
core from the public cold entry point. Public operations still independently load
and replay the complete book, execute the operation, and persist the resulting
book. The private cores accept only an internal mutable book; they do not publish
a caller-supplied validation capability or bypass the public boundary.

Acceptance and revocation check the proposed book transition without mutation,
then check the real action lease and publish the durable receipt. Only successful
publication commits the book transition alongside the physical stock/work writes.
An expected lease refusal leaves both the world and the reusable book unchanged.
Internal publication faults remain execution failures, without rollback promises.
Cold replay continues to validate each transition before applying it.

Three component regressions compare the private cores with the public cold
operations, including independently replaying the committed results. Acceptance
and revocation each exercise a duplicate lease refusal and retry with the same
book; opening and expiry exercise a premature expiry refusal. These are controlled
fixtures sharing transaction math, not an independent implementation of inventory
arithmetic, a native whole-world execution, or a performance measurement.

The private cores support the exclusive session described below. Ordinary daily
dispatch remains unavailable; these component checks do not establish a
world-scale cost reduction or full-model acceptance. Explicit Rust policy activation is described below; full CLI/release acceptance
remains outstanding.

Profile `food-aid-execution-core-current` passes library304 (32.41s),
`household_planning`9 (0.81s), `recovery_active_native`1 (9.37s), and
`recovery_journal`12 (1.39s), zero failed/ignored; 170.34s including compilation.
The three new regressions are included in the library total. Raw logs, result,
source hashes and patch are under `build/food-aid-execution-core/`. The first
focused run's revocation fixture incorrectly put a duplicate lease under the
previous day; it correctly did not block the next day's action. The corrected
fixture uses the current lease day. That intermediate failure is retained and is
not added to final counts. Only the pre-existing leadership unused-mut warning
remains. Full all-target/release/native aid acceptance and original annual feature
runs are still pending; installed runtime and main repositories are unchanged.

### Exclusive transaction session and paid offer dispatcher

`offers::execute_selected(world, action, day)` is a cold component entry point for
an already recorded aid choice immediately after its actual meal. It requires an
anchored book; it neither chooses a policy nor enables the unfinished scheduler.
For offers it now performs the real available-speaker, current-term, post-meal,
positive-weight, stock/buffer, action and labor checks before claiming work.
It publishes the ordinary named work receipt, completes that lease, then captures
and publishes the communicated offer before applying the normal work fatigue and
party labor cost. Acceptance and revocation reuse the existing independent
transaction checks. No caller supplies a household owner or a trusted book.

The private session owns an exclusive mutable world borrow for its entire life.
It exposes no mutable world accessor, callback or serializable validation flag.
Its constructor fully validates/replays the actual history/book/account baseline;
no validation evidence can be reused on another world or day. Standalone operations expose only their transaction writers. The entered daily
adapter described below also lends execution to the actual resident kernel under
that uninterrupted world borrow; its short book loans cannot escape the pass.
Previously validated logical history and consent remain internal to those writers,
rather than being a caller-owned cache keyed by an ID or saved hash. Every transaction still checks the current
phase and affected physical accounts; actual speakers, stock, terms, meal and
work availability are rechecked by the transaction cores. Expiry remains the
original signer's consequence, without a new decision or resource grant.

After a success, only affected active/last-offer/transfer entries are serialized
into the existing persisted book. The immutable baseline and unrelated entries
are not serialized again for each transaction. One final complete book/account
comparison checks the session's incremental persistence, without replacing
independent full-history checkpoint or native-owner validation. Expected refusals
leave the reusable book intact; internal publication failure poisons the session
and records an execution error. It cannot be made reusable by clearing that error
field, and there is no rollback promise for already claimed work on an internal
writer fault.

`offers::expire_due(world, day)` uses this session to expire all due offers in
sorted donor order, with one initial validation and one incremental update per
expired offer. Both new public functions remain cold, entered-boundary component
APIs. The ordinary scheduler still explicitly refuses staged aid; calling the
one-action entry point per resident would retain the old repeated-validation
cost. The explicit entered daily adapter below now holds one scope across real
choices/meals and refreshes its local identity index. Production activation and
CLI capability support, versioned recovery timing, complete ordinary/native
scheduler save/reload and full release/annual acceptance remain outstanding.

The offer dispatcher additionally compares the complete current choice with its
actual separately published decision row before claiming work. Changing a still
positive weight or deleting that published row cannot turn an edited choice into
paid consent. Acceptance/revocation retain their existing independent decision
receipt checks. The public draft publication API remains a separate cold
reference; tests manually spend real offer work and compare its complete result
with the new dispatcher.

Session component tests use the actual weighted chooser and source meal routine,
with controlled personal weights, and compare whole fixture worlds with cold
public transactions. White-box injections exercise expected-refusal retries,
current frame/account drift and an internal writer fault; production exposes no
mutable accessor permitting those injections. Archived expiry repacks only rows
already in the durable index, preserving count/evidence, and checks integer and
floating index forms. A two-pair fixture creates its residents before the opening
baseline, authors both offers, and observes one session/load and two incremental
writes for bulk expiry. These counters establish the tested execution structure;
they are not a world-scale timing or memory benchmark. Native-owner/older-census
and naturally generated annual feature acceptance remain outstanding.

Final profile `food-aid-exclusive-session-current` passes library316 (32.58s),
`household_planning`9 (0.79s), `recovery_active_native`1 (9.39s), and
`recovery_journal`12 (1.38s), zero failed/ignored; 105.94s including compilation
and reuse of the already compiled final library-test executable. The twelve new
session cases are included in the library total. Source hashes match the tested
files; raw logs/result/source/patch are under `build/food-aid-session-tests/`.
The first eight-case intermediate pass, an archive-fixture count failure, a
prior successful gate before the extra published-choice check, and its later
writer-fault injection failure are retained separately. The archive fixture now
preserves the durable index instead of promoting ring diagnostics without
updating count; the writer injection now corrupts the tail while keeping the
published decision intact, so it reaches the intended writer failure. These
intermediate results are not added to the final counts. Only the pre-existing
leadership unused-mut warning remains. Diff/source checks pass. Current full
all-target/release/native aid and both original annual feature acceptance are
still pending; no installation, simulation defaults or survival benefit claimed.

### Entered daily resident kernel adapter

`offers::advance_frontier(world, day, rules)` explicitly runs the existing complete
resident frontier kernel from an already entered phase20/day boundary. It does
not advance scheduler clocks, install a policy, or enable any CLI capability.
Ordinary direct advance and scheduler entry points reject incomplete draft
staging. An explicitly activated complete policy selects its saved rules as
described below. Unconfigured worlds supply no aid pass and retain their existing
behavior.

One outer exclusive session validates/replays the actual book and accounts.
Common model/camp preflight runs before expiry, then the kernel detaches its
usual society/plan/graph fields. One local aid index attaches to those stable
execution fields. The existing shared weighted chooser receives the query;
source decisions, counters, actual nonforage meals, ordinary actions, pending
foundations and recovery hooks still run in the same kernel. Each reattached aid
transaction borrows the same book through a private noncloning slot. The loan is
minted only inside this scope and checks its original root address/day; that
identity check is not a substitute for initial validation or current transaction
checks. No public constructor, validation flag, clone or cross-world loan exists.
Ordinary actions refresh one local household entry. Broad cofounding changes
rebuild the local index as the existing occupation/H1 indices do. No resident/day
is omitted or sampled. All detached fields are restored on returned errors.

Successful aid transactions already publish durable work/consent/transfer rows.
The kernel does not publish another generic effect or overwrite their real
completed leases. An unavailable conditional action retains its actual named
choice with a new versioned `food_aid_attempt` marker, a finite known refusal
reason and exactly zero claimed work/transferred food. It never creates consent
or a resource credit and never completes or replaces a pre-existing lease.
These newly marked attempts are durable major rows, bound to the aid declaration;
old unmarked labels keep their prior retention/validation behavior. History
validation checks the exact choice/terms/attribution/cause and zero effects.
This records a failed attempt, not a proof that every historical inventory or
private permission is reconstructible from its reason string. Refusals do not
change the replayed consent book. Internal execution/publication faults still
stop the pass instead of becoming routine refusals.

Controlled daily tests use authored personal weights but let the actual kernel
choose speakers/actions, record choices, consume meals and spend work. They cover
an offer/independent acceptance and later real meal with one replay/session/index,
an actual next-day donor meal invalidating an earlier large offer, durable
zero-work failed relief, archive-only reload with compressed receipts, strict
refusal tampering/legacy behavior, existing lease preservation, foreign owner
rejection, preflight-before-expiry and restoration after a fatal error. A native
component comparison uses actual samples before/after entered daily execution,
whole-document reload and clone, and complete older-census comparisons without
exporting or cloning a borrowed execution Value. These are partial phase20
component states, not completed scheduler days, natural generated-world annuals
or complete feature acceptance. Existing recovery forecasts still conservatively
treat new aid effects as unknown; no optimistic current-meal credit is introduced.

Final profile `food-aid-entered-daily-all-targets` passes `cargo test --locked
--all-targets -j1 -- --test-threads=1`: 718 cases across83 test targets (80 with
cases), zero failed/ignored; 698.45s including compilation. The library326 cases
(32.93s) include the ten new daily cases and the prior twelve transaction-session
cases, not additional totals. Source hashes over src/tests/examples and Cargo
inputs remain unchanged across the gate. Raw target summaries, source/patch,
logs and result are at `build/food-aid-daily-tests/`. Three zero-case targets are
compilation checks, not functional cases. Existing leadership/fixture warnings
remain; no new runtime warning is introduced.

Earlier focused21 and22-case runs and their failures are retained separately:
the native census fixture initially lacked required replay-plan dimensions;
after adding them its comparison showed only current support numbers1.0/0.0
versus1/0, because the ordinary test normalized after execution while the native
path had not reloaded. Normalization now occurs on the ordinary side at the same
actual native input/reload boundaries. Comparisons remain exact complete-document
equality, and history validation is asserted before execution. Initial visibility
and Value/string comparison compile errors are fixed. Validators, old fixtures,
reference rules and previous annual runs are not weakened or replaced.

This gate establishes current component/kernel regression coverage, not the full
feature's acceptance. Explicit production activation and immutable saved rules,
scheduler/CLI capabilities, versioned recovery timing, independent complete
ordinary/native scheduler acceptance, a pinned release and both frozen full
original annual feature executions remain outstanding. Main/installed runtime
and the Python/Godot repository are unchanged; no performance or survival benefit
is claimed. Card506 remains In Progress.

### Explicit Rust policy activation and saved rules

`food_aid::policy::enable(world, rules)` activates only at a completed boundary.
The caller supplies all three `Rules` fields: `offered_meals`, `retained_meals`,
and `offer_days`. No production default, calibration or actor preference is
selected. The world must already have the supported current survival2 nonforage
meal order and reproduction1. Activation does not upgrade older meal models,
create resources, consume randomness, claim work or emit a synthetic character
decision. It captures and validates the balanced physical opening and history
before installing any metadata. Existing partial/corrupt/draft declarations are
refused rather than repaired. A valid completed-boundary repeat is read-only;
changing any saved rule is refused.

The exact typed `{model, rules}` request is stored in generation settings, the
offer book's optional `policy` field, and the small history declaration. The
baseline digest remains bound as before. Optional absence preserves old
component-book serialization and replay; a draft book with no complete policy
still cannot enter ordinary scheduler execution. A full policy requires all
three matching records and anchored accounts. Historical openings are replayed
against the saved rules, including retained buffer, exact capped quantity from
the original post-meal stock/recipient roster, and expiry. It is insufficient to
retain an internally consistent transfer while changing the declared algorithm.
Direct entered component execution also refuses a different rule set before
mutating anything.

A pristine generation envelope may explicitly contain
`generation_settings.food_aid = policy::Request::new(rules)`. This Rust API path
requires an otherwise unopened settlers envelope with an explicit valid
`food_work_v1` dependency. All generation preflights run before initialization;
policy installation follows actual resident/farming/founding/meal setup and
observes the resulting balanced opening. Existing or partial worlds never take
this path. The ordinary loader does not infer or repair a missing policy from a
request alone. Geography/CLI option parsing and capability advertising are now
available as described below; manually editing a running save is not the
activation API.

Configured ordinary frontier execution now selects the saved rule set and uses
the same entered daily adapter. Completed/pending scheduler checkpoint validation
checks the full food-aid history/book/accounts under the actual saved clock.
The per-job capability check inspects small policy/dependency metadata; it does
not serialize/replay the full book for every scheduler job. Complete validation
and the daily session still perform the real physical/replay checks. No public
"already validated" or persisted authority flag is introduced.

New policy cases cover resource/actor/history-preserving activation, immutable
rules and partial rejection, missing/null/foreign/unknown/extra metadata before
jobs mutate, old-meal/draft staging refusal, direct saved-rule dispatch, actual
opening-equation/digest checks and original quote/rule binding. Actual generated
world cases compare pristine activation with the unchanged initialized world and
continue scheduler jobs through repeated full native reload/checkpoints with all
older census. The first generated run exposed a real opportunity bug: ordinary
travel correctly removes local contact eligibility, but was being treated as a
fatal invalid own household. The query now returns no aid options for valid
travel/retirement while leaving unrelated daily choices intact; malformed data
still errors. A direct shared-chooser regression covers that boundary. Full
original annual runs, a pinned release and final feature acceptance remain
outstanding; no installed/default behavior or survival benefit is claimed.

Final profile `food-aid-policy-all-targets` passes729 cases across84 test targets
(81 with cases), zero failed/ignored, 702.98s including compilation. Library334
(32.60s) includes the seven policy cases and own-travel regression; the three new
actual generated policy integrations pass2.92s. These subsets are included in729,
not additional totals. Source hashes over src/tests/examples/Cargo inputs remain
unchanged through the gate; raw log/result/patch/source are under
`build/food-aid-policy-tests/`. Existing leadership/common-fixture warnings remain.
Earlier focused113, library333/failed travel integration, and corrected334/3
runs are retained separately, not added to final counts. Original inputs,
reference rules and existing tests are preserved.

An additional observation reruns the same pinned native integration binary with
output visible:201 actual scheduler jobs,40 reloads,4 complete census snapshots,
0 offers,0 acceptances and0 refusals over the declared three days. Its executable
hash is unchanged; log/hash are `native-observation.log` and
`native-observation-engine.sha256`. This verifies configured natural continuation
and exact whole-document parity, not naturally executed aid. Controlled daily
cases still establish paid aid execution and later actual meals. Positive natural
production opportunities, complete native aid acceptance, versioned recovery
forecast/timing support, geography/CLI options/capability advertising, a pinned
release and both frozen full original annual feature runs remain outstanding.
No installed/main/default change, performance benefit or survival improvement is
claimed; card506 remains In Progress.

### Command-line activation, discovery and natural pilot

The development executable accepts `generate --food-aid=household_food_aid_v1`
with all three explicit integer flags: `--food-aid-offered-meals=N`,
`--food-aid-retained-meals=N`, and `--food-aid-offer-days=N`. Generation requires
the existing explicit `food_work_v1` dependency chain. Missing/orphan/invalid
parameters refuse output; absent selector or explicit `legacy` adds no policy.
Numeric Rust option values and CLI strings share the same parser.

For example, this is a reproducible experimental tuple, not a recommended
production calibration (all output belongs under build):

```bash
target/debug/teros-simulation generate --seed=42 --scope=region --width=8 --height=8 --width-km=512 --biome=forest --settler-parties=16 --food-support=catchment --founding-communities=cofounding_v4 --frontier-farming=household_v1 --household-planning=food_work_v1 --food-aid=household_food_aid_v1 --food-aid-offered-meals=1 --food-aid-retained-meals=2 --food-aid-offer-days=1 --output=build/aid-initial.json
target/debug/teros-simulation advance --input=build/aid-initial.json --days=30 --output=build/aid-day30.json --profile-output=build/aid-profile.json --profile-functions
```

Existing compatible completed worlds use `advance --enable-food-aid` with the
same three required rule flags. Activation refuses a pending day or changed
saved rules; it never overwrites the input. Resume a configured world without
enable/rule flags, including partial-day saves. Rule flags without the enable
flag are refused rather than silently changing an existing policy.

`capabilities` advertises the versioned optional feature, protocol and required
parameters with no selected defaults. Pipeline profiles include the exact saved
request under `models.food_aid`. Ordinary and persistent inspection summaries
conditionally report that recorded request, active-offer count and number of
households with transfer totals. Inspection metadata is not a transfer authority
or replacement for complete `validate`.

Four CLI cases cover shared typed/string parsing and unchanged legacy generation,
actual generated/partial resume/profile/inspect/capability discovery, activation
through the real native CLI on an existing day2 world with every older census,
and invalid selectors/parameters/rule drift without input changes or refused
output creation. Final profile `food-aid-cli-all-targets` passes733 cases across85
targets (82 with cases), zero failed/ignored, 653.88s including compilation. The
four new cases pass1.04s and are included in733, not an additional total. Source
manifest matches through the gate; raw log/result/source/patch are under
`build/food-aid-cli-tests/`. Existing warnings are unchanged.

A separately predeclared debug CLI observation uses seed42,16 generated households,
90 residents, an8x8 forest world and all30 days. The H1 control and H1+aid inputs
are identical after removing the three policy metadata fields. No actor, choice,
stock, location or horizon is injected, dropped or tuned. Both final saves pass
fresh native CLI validation. Aid produces2 real offers,1 acceptance,1 expiry,
0 revocations and0 refusals; given/received totals both7. Receipt176 on day5
records Quinn Hazelridge (founders/4) giving7 food to Idris Cedarworth's household
(founders/7), with opening170 and independent recipient decision175. Physical
balances are63→56 and71→78, retaining donor buffer14. Both worlds have90 living
residents at day30; the recipient already had food. This is a natural conserved
gift, not evidence of starvation relief or improved survival. Sites differ2vs1;
no causal benefit is inferred from that difference. Debug durations/control8.84s
and aid10.01s are retained observations with concurrent test compilation, not a
release or paired performance acceptance claim.

The actual aid save then continues through167 further ordinary/native scheduler
jobs,23 reloads and2 full days. Whole documents match exactly at day32 with all33
census rows;32 prior rows remain owned/compressed while the borrowed view exposes
only the latest. The native reader revalidates the actual consent/account history,
checks physical transfer arithmetic and nonempty names, and binds build/input
hashes. All three executables/profiles use source52112e5c… (126 inputs); the debug
CLI hash is7584a5a0…, and actual day30 input6c05ec94…/3,230,333 bytes. Exact hashes,
protocol, commands, profiles, input equality review and typed native proof are in
`pilot-protocol.json`, `pilot/`, `pilot-review.json`, and `pilot-native-proof.json`.
An earlier diagnostic reader used the wrong nested facts path and emitted null
name/balance fields; it is retained as `pilot-native-proof-before-facts-path-fix.json`,
not accepted evidence. The corrected reader asserts all those fields/arithmetic
and does not modify the input or model. Rust alone executes every simulation and
reads the proof world; Python only orchestrates commands and compares bounded
initial metadata/derived reports. No borrowed whole-world clone/export occurs.

These observations do not replace complete feature acceptance: versioned recovery
forecast/timing work, a pinned release with preserved legacy controls and both
full frozen original annual feature executions remain outstanding. Main/installed
engine and the Python/Godot repository are unchanged. Card506 stays In Progress.

## Recovery observations for active aid

New observations in explicitly activated aid worlds record optional strict
`food_aid_timing` version1, the aid model and its original enabled day. Offer,
acceptance and revocation are after-meal actions: their current-meal projection
uses only the household's already carried food and acquires zero pre-meal food.
A possible future gift cannot avert starvation in a meal already eaten. Later
fatigue and delivery remain unknown; this timing field grants no transfer rights
and cannot replace fresh independent acceptance and physical-account validation.
The existing recovery danger scale may reduce offer/acceptance weights when an
actually offered alternative can feed the current household. A positive voluntary
revocation choice retains the existing withdrawal-right protection.

Older saved reviews omit the field and retain their original unknown-aid
classification, reasons and weights, even after completed-boundary activation.
New reviews bind their timing to the current world's original policy epoch;
foreign, future, missing or changed active metadata cannot validate them. The
actual pre-work recheck recreates current observations and refuses a downgrade
to a legacy snapshot. Complete checkpoint/history validation checks retained
reviews, including older rows accessed through the native document owner.

Four new unit cases exercise zero pre-meal aid credit, protected revocation,
unchanged older snapshots, malformed/foreign timing and the actual pre-work
recheck. Two generated integration cases use seed42/16 households with actual
weighted actions: combined recovery/aid execution through day10 with repeated
partial-job whole native-owner reloads and exact ordinary/native equality, and
completed-day activation preserving both old untimed and new timed history.
Removing the active declarations makes complete validation refuse the new
retained reviews. No actor weights, choices, food or locations are injected.

Final profile `food-aid-recovery-all-targets` passes739 cases across86 targets
(83 with cases), zero failed/ignored, 844.63s including compilation. Library338
and new integration2 (130.97s execution) are included in739. The independently
focused run passed338 library cases (33.70s) and2 integration cases (140.86s);
these are earlier runs, not additional final cases. The complete src/tests/examples
and Cargo manifest matches before/after the full gate. Diff checks pass. Existing
warnings remain unchanged. Raw logs, result, manifest, review and patch are under
`build/food-aid-recovery-tests/`.

A read-only current-candidate Rust audit of the retained original30-day aid pilot
also validates all16 physical household accounts, no unexplained balances and
the actual named7-unit transfer. Its current living support bands are77 full and
13 partial; those are proportional person-day records, not seven units divided
among recipients or proof of starvation relief. This is compatibility analysis
of the original pilot, not a new simulation outcome. Audit input6c05ec94… matches
the retained save; the analysis source isb5dec332… and includes full hashes.

A separate release protocol was frozen before its trials at
`build/food-aid-release-acceptance/protocol.json`:16 exact preserved controls,
six full365-day normal feature cases (seeds42/43/44 with H1 and H1+recovery16),
and both original1401-person inputs through day365 (mature100+265 days and
opening0+365 days). Explicit aid parameters remain1/2/1 from the first natural
pilot; recovery16 remains the original annual choice. Neither is a production
default or a new calibration. Hashes, full populations/horizons, Rust-only world
readers, fresh validation, physical transfers, support, unknowns and phase/RSS
costs are required. Failed controls stop the runner; failures and mixed outcomes
are retained. Release build and these trials are pending at this component
commit; the full gate is not annual or release acceptance. No engine installation,
main-repository update or Python/Godot change is included. Card506 remains open.

## Pinned release compatibility observations

The normal release build of runtime component34bfb07 succeeds in449.41s.
Executable `ff165b2f…` binds core `5d30e762…` (126 files), source manifest
`28db1c57…`, final739-case gate `a28de789…` and unchanged24-case protocol
`4ba5174d…`. Exact hashes are retained in the acceptance directory's `pinned.json`
and `component-commit.json`. Installation and the main branch remain unchanged.

All sixteen preserved controls match their entire historical output bytes and
pass fresh native validation: legacy1000 day200→230, cooperative_v1 day0→120,
seed42 H1 disabled day0→365, H1 enabled for seeds42/43/44 day0→365, all three
recovery danger scales for those seeds day0→365, and the original1401-person
world day100→130. That last case preserves1400 living/67 sites, including the
original death, rather than changing the population or shortening the run.
Separate bounded-profile comparison also matches every stage job count,
function call/counter and caller-edge call count, with unsaturated counters.
Validation/cache decode work and elapsed time are not treated as simulation
activity. `preserved-activity-review.json` binds all16 reference profiles;
`controls-complete-review.json` freezes these completed cases independently of
the still-running feature trials. Aid remains disabled in every control.

Read-only profile `food-aid-cold-compatibility` separately checks the actual older
annual histories against this current release, without running or repairing
simulation days. Mature365 input `ed4cdc95…` /160,284,279 bytes passes fresh native
validation (68.57s,495460KiB peak RSS) and inspection (4.80s), preserving1403 living
residents/148 sites. Opening365 input `41b4a8d9…` /184,429,956 bytes passes validation
(95.03s,554368KiB) and inspection (5.07s), preserving1394 living/149 sites. This
covers real retained reviews lacking the new timing field. Known-invalid331
input `faa9efae…` /112,187,815 bytes still returns exit1 with `Invalid setting
diagnostic receipts` (5.27s,413576KiB). All three original input hashes and sizes
remain unchanged. Raw commands/logs/times, frozen protocol and review are under
`build/food-aid-cold-compatibility/`. These costs were observed concurrently with
the main acceptance runner; no isolated performance comparison is inferred.

The acceptance audit helper initially failed to link the release bitcode library
because its private rustc command omitted LTO. No world trial had started. That
terminal failure and source are retained in `failed-audit-link-1`; the corrected
command matches normal thin LTO/codegen-units1. All three Rust readers then build.
`audit-link-correction.json` preserves this harness correction; engine, inputs,
model rules and protocol are unchanged. The derived acceptance review requires
complete cases and bindings and explicitly reports incomplete results. Sixteen
controls plus three read-only compatibility cases do not replace six normal aid
feature years or the two original annual aid executions.
Card506 remains In Progress; no survival/default calibration claim is made.

The first completed full-year aid feature case (seed42,H1,explicit1/2/1,all365
original days and90 initial residents) passes fresh validation and all three
Rust audit readers. Its actual year records10 offers,9 expiries,1 acceptance,
0 revocations/refusals, and7 given=7 received. It ends with91 living/6 sites;
the H1-enabled control has91 living/7 sites. There is no demonstrated survival
benefit or causal site benefit. This extends the earlier30-day observation;
its two offers must not be reported as the full-year total.

The profile also exposes a replay cost that remains an acceptance concern:
whole advance92.45s, simulate91.51s, `food_aid.session.begin`70.12s/365 calls and
nested `food_aid.load`70.12s/365. Overall `history.cold_read`66,430 calls/20.82s
aggregates callers; nested times are not additive. H1-enabled control advance
is25.81s. These are descriptive runs with different behavior, not an isolated
speed comparison. Source inspection confirms each daily session calls
`load`→`read_book_at`, performing full history validation, durable book replay
and original decision/receipt joins. One exclusive book per day avoids
per-household replay but still repeats immutable history work across days.

Linked Kanban507 tracks the investigation and bounded optimization separately:
measure validation/replay/source-lookup contributions, evaluate owner-scoped
reuse of immutable verified evidence, and keep current frame/policy/book,
accounts/counters, stock/rosters/locality/labor fresh. No public trust flag,
pointer-keyed validity cache, persisted authority, cold validation shortcut or
empty-offer bypass is authorized. The current pinned baseline trials remain
unchanged; optimization belongs in an isolated worktree with exact full output,
negative/reload/native-owner, all-target and matched release acceptance. This
first feature year does not establish the remaining normal or original annual
outcomes, acceptable scaling, installation readiness or a production default.

## Optional aid-load profiling

Branch `food-aid-replay-reuse` first adds diagnostics under the existing
`--profile-functions` and `--profile-callers` flags. `food_aid.book.read` includes
strict parsing, current headers, full history validation, accounts, replay and
counter checks. Child scopes `food_aid.book.parse`, `.history_validate`,
`.accounts_validate`, `.replay` and `.counters_validate` separate those phases.
`food_aid.source.open`, `.accept` and `.revoke` time the original source joins;
`food_aid.source.receipt` times the underlying durable indexed receipt reads.
Source scopes are nested in replay and all timings are inclusive. Do not add
nested times to get end-to-end elapsed time. Static counter keys
`food_aid.book.rows_seen` and `.marked_rows` count the visitor's actual work,
without actor-dependent key growth. Disabled profiling keeps the existing lazy
no-clock/no-counter path. Every validation and replay operation still executes;
these scopes implement no proof reuse, permission cache or speed optimization.

One new generated30-day diagnostic case compares independent profiling-off/on
whole native documents, crosses the same day15 save/reload boundary in both,
and checks exact final equality with all31 census rows and an actual accepted
gift. It checks that source and validation phases are observed and validates
both final checkpoints. The focused case passes20.11s execution, zero
failed/ignored; pinned release measurements remain pending.
No forced actions/resources, partial borrowed-world export or production timing
threshold is used. The frozen506 baseline remains untouched. Its first combined
R16/aid year separately completes563.03s, with91 living/6 sites,10 offers,
9 expiries,1 acceptance,7 given=received,4213 timed reviews and463 offered aid
entries. All3 audit readers and fresh validation pass, with84 full/7 partial
current person-day support records. Those records are not physical aid quantities
or evidence of starvation relief. These baseline observations motivate507;
the new scopes do not yet identify which load phase dominates that long run.

Final diagnostic component profile `food-aid-replay-profile-all-targets` passes740
cases across87 targets (84 with cases), zero failed/ignored,983.89s including
compilation. Library338 passes38.69s; the new profiling case passes20.32s and is
included in740. The earlier focused pass is not added to that count. The complete
src/tests/examples/Cargo manifest matches before and after the gate; raw logs,
result, source review and patch are under `build/food-aid-replay-tests/`.
Existing warnings remain unchanged. This is diagnostic instrumentation, not
historical proof reuse or a measured performance improvement.

A separate pinned release and diagnostic pairs are queued under
`build/food-aid-replay-profile-release/`. The protocol uses the actual completed
seed42 H1+aid and H1+R16+aid year saves, unchanged, and runs one real following
day with both the original A engine and instrumentation-only B. Whole outputs,
existing shared work counts and fresh validation must match before interpreting
B's phase timings. All actual residents/jobs execute and saved rules resume
without activation flags. Original inputs remain immutable and hashes/builds
are bound. Different pair orders and observed concurrent processes are recorded;
these two diagnostic days are not a speedup benchmark or a shortened replacement
for annual feature acceptance. The original506 runner continues independently.
507 remains In Progress and no default, cache or installed engine changes here.

The diagnostic release of f77c73d succeeds543.68s: executable `092e7e43…`, core
`8fc57d0c…`, source manifest `fc293d29…`,740-case gate `f9803f4d…`, protocol
`b1b9ca18…`. Both complete A/B diagnostic days pass fresh validation, exact whole
output hashes and matching existing shared component/counter/stage activity.
New scopes change diagnostic caller edges; those are not compared across sources.

| Entered daily session | Book load | History validation | Replay | Visited / aid rows |
| --- | ---: | ---: | ---: | ---: |
| H1 + aid | 0.416s | 0.289s | 0.127s | 2708 / 20 |
| H1 + R16 + aid | 3.145s | 1.940s | 1.204s | 9792 / 20 |

Accounts, counters and parsing each take below0.2ms here. These are concurrent
observations with inclusive nested times, not speed comparisons. Independent
Rust entered-book probes finish all153 real jobs per case and match their CLI
outputs byte for byte. The R16 probe records362 block decode operations,
94,280,935 decoded JSON bytes and9913 review validations; native census decoding
is365 reads/0.159s. The validation API checkpoint label scopes that individual
book check, not total model time or whole-checkpoint acceptance. Initial/final
complete validation runs separately. `acceptance-review.json` binds all sources,
builds, inputs, outputs and reports under the diagnostic release directory.

The first probe omitted the CLI's derived export refresh, leaving only
`simulated_through_day`365 instead of366. Rust comparison found no other semantic
or number-representation differences. `failed-load-probe-export-1` preserves the
failure/source/binary/output. The corrected helper mirrors
`src/main.rs::refresh_export_metadata`, without masking fields or changing
simulation inputs; both probes were rerun and matched. The correction record is
`load-probe-export-correction.json`.

507 should next evaluate private native-owner scoped sealed-block proofs keyed
by actual encoded contents/metadata and relevant declarations, plus validated
negative aid-marker summaries to skip unrelated blocks. Keep current envelopes,
accounts/counters and action rights fresh; preserve archive/recent precedence,
unusual-block fallbacks, cold validation and mutation/owner/error/reload refusals.
This measured proposal is not an implemented optimization. Original506 annual
trials continue unchanged; no cache, speedup, default or installation is claimed.

## Native entered-read proof reuse

Entered public aid loads now use a private bounded context owned by the complete
native document. It reuses sealed event/replay header proofs keyed by actual
encoded payload/metadata and relevant declarations. Current time, sequence,
indexes and mutable tails stay checked, as do book parsing/comparison, baseline
accounts, current counters, original receipt joins and every action permission.
No book or permission certificate is cached. Plain worlds use their independent
full reader; cold `read_book` does not activate this owner context. Existing
explicit validator contexts keep their own independent lifecycle.

A negative household-aid marker summary is admitted only after full validation
of every decoded row in a sealed block. Aid replay can skip a proved unrelated
block, walking sorted exact header IDs to preserve gaps and archive precedence
over recent duplicates. Marked blocks, mutable tails/recent rows, unproved or
unusual blocks retain the reference traversal; interleaved ranges retain the
reference collector fallback. Absence of active offers never bypasses old
transfers or counter checks. Header proof limits remain4096 blocks per kind.

The context is never serialized or supplied by callers. Clone/reload/reset,
book-read errors, native binding faults and unwind discard it. Native storage
diagnostics report its header counts/payload bounds separately from compressed
census storage; metadata/allocator overhead is explicitly excluded. Reuse does
not cache current food, rosters, locality, living author, labor or consent rights.

Focused validation passes one current-rights case (0.10s) and eight integration
cases (103.37s), zero failed/ignored. The rights case warms a sealed real-receipt
fixture before changing the living author, recipient travel or competing labor;
refusals match the cold reference and change no world state. Generated30-day
native tests cover actual gifts, warm/cold meaning, exact partial continuation
with all older census, repacked changed donor/recipient sources, balanced counter
and physical-stock tampering, declaration/payload changes, accepted extensions,
foreign owners, cloning/reloading and panic faults. A reversed physical block
and a valid recent aid duplicate verify archived precedence. Complete cold
validation does not consume the model owner's proofs.

Two initial fixture failures are retained under `build/food-aid-owner-proof-tests/`:
the natural month had one sealed block containing all four aid markers, so it
could not assert aid-free coverage; current tests repartition existing durable
rows into accepted smaller blocks without changing any decisions or events.
A separate unit fixture incorrectly promoted a recent-only pending decision to
durable storage; it now repacks only actual durable receipts. These are fixture
representation corrections, not relaxed production checks. Own full gate,
pinned release and matched full-horizon cost/behavior acceptance remain pending.
No speedup, default change or installation is established by focused tests.

The final `food-aid-owner-proof-all-targets` gate passes749 cases across88 targets
(85 with cases), zero failed/ignored,1065.31s including compilation. The complete
src/tests/examples/Cargo manifest is checked against the frozen pre-gate manifest;
raw logs, result, source review and full patch are retained under
`build/food-aid-owner-proof-tests/`. Focused results above are included in this
gate rather than additional cases. The normal release prebuild passed531.46s;
the gated builder verifies unchanged source before pinning. Matched full24-case
acceptance remains separate and pending, including both original1401-person
annual horizons. No end-to-end speed improvement or installation is claimed yet.
The gated release is pinned as executable866e46e5/core165d2982; its final build
reused the completed normal prebuild after the source/gate checks passed.

## Completed normal-year baseline outcomes

All six original506 feature years now complete, with full365-day execution and
fresh validation. The following table describes the frozen34bfb07 release, not
an optimized-candidate performance result. Each case retains all16 original
households; initial living populations are90,93 and98 for seeds42,43 and44.
Controls use the corresponding H1 or H1+R16 mode with aid disabled.

| Seed | Mode with aid | Living / control living | Sites / control sites | Offers / accepts | Food given = received | Full / partial support | Advance seconds |
| --- | --- | --- | --- | --- | --- | --- | --- |
| 42 | H1 | 91 / 91 | 6 / 7 | 10 / 1 | 7 | 84 / 7 | 92.45 |
| 42 | H1 + R16 | 91 / 91 | 6 / 7 | 10 / 1 | 7 | 84 / 7 | 563.03 |
| 43 | H1 | 93 / 93 | 9 / 8 | 0 / 0 | 0 | 80 / 13 | 83.64 |
| 43 | H1 + R16 | 93 / 93 | 9 / 8 | 0 / 0 | 0 | 80 / 13 | 565.12 |
| 44 | H1 | 97 / 98 | 6 / 5 | 10 / 1 | 6 | 92 / 5 | 102.63 |
| 44 | H1 + R16 | 98 / 98 | 6 / 5 | 10 / 1 | 6 | 93 / 5 | 809.22 |

Each10-offer case has nine expiries; all six cases have no unexplained physical
household accounts. Support bands are proportional person-day observations,
not physical transfer quantities or demonstrated starvation relief. Timings
include the entire advance command; concurrent work makes them descriptive
observations rather than isolated repeated benchmarks. Daily aid loading alone
accounts for70.12/494.88s in seed42,61.02/505.38s in seed43 and71.51/707.47s in
seed44, ordered H1/H1+R16. Even seed43's zero-transfer histories incur this cost.

The mixed seed44 outcome is retained. Hana Valemere dies on day165 in the H1+aid
world. Durable event5619 attributes the household's `rest` decision to Kael
Valemere; it records zero carried food, eight people needing meals, two prior
underfed days and options `forage:27360` / `rest:320`. The actual meal consumes
zero; the death reason is three underfed days. This is an actual weighted choice
with named attribution, not an unexplained population decrement. The same case
has a later six-unit gift on day246 from Edric Hollowwell to Sela Ashwood,
whose household already holds733 units before receiving it. These receipts do
not establish that the gift prevented hunger or caused the earlier death.
H1+R16+aid has no recorded deaths in this seed; this whole-run difference alone
does not establish a causal survival effect or justify calibrating to this victim.

The bounded Rust-derived audit review binds all six full outputs, matching
controls, profiles, named transfers/deaths and pipeline costs in
`build/food-aid-owner-proof-release/normal-years-review.json` (SHA256f5125167).
The underlying original506 `acceptance-review.json` independently verifies all22
completed cases against inputs, build/protocol, fresh validation and Rust reader
source/output hashes. Its two original1401-person annual cases remain pending.
The optimized507 candidate must preserve these mixed outcomes exactly; neither
this review nor a smaller population replaces those full original horizons.

## Optimized candidate preserved controls

The pinned507 native-proof release (executable866e46e5/core165d2982, runtime
b217d4f) now completes all16 preserved controls with exact whole-file equality
against the frozen506 baseline. Independent review also verifies identical
scheduler job counts, every original model counter and every common function
call count, including historical reads. Each complete output passes a fresh
CLI validation. Input/build/profile/protocol bindings are checked, and the
candidate's runtime/data/build inputs remain unchanged.

Coverage includes legacy1000 residents, cooperative V1, current V4 aid-disabled
and H1 worlds, the original1401-person disabled100-to130 control, and full
seed42/43/44 H1/R16/R64/R256 controls as specified by the frozen protocol.
`build/food-aid-owner-proof-release/controls-complete-review.json` preserves
all16 comparisons and pipeline/function/caller/validation/process RSS costs.
The six optimized feature years and both full original1401-person feature
horizons remain separate and pending. Preserved-mode equality does not establish
feature performance, causal benefit, annual acceptance or readiness to install.

## Recovery declaration eligibility follow-up

A read-only probe of the complete original seed42 H1+R16+aid year exposes a
missed eligibility case. Input431af439 (20,283,319 bytes) has170 valid sealed
event blocks, all with the ordinary five codec fields. Cold and warm full native
validation both retain zero event proofs, although eleven replay blocks are
proved. The probe uses debug core165d2982 and executes zero simulation jobs;
its timings are not performance evidence. Source/binary/report hashes and raw
output are retained in `build/recovery-event-proof-tests/diagnosis.json`.

`event_candidate` passed the optional recovery model into the generic
candidate's replay-world argument. That selected six-field eligibility with
replay-only `days` metadata, excluding ordinary event blocks whenever recovery
was declared. The fallback continued full validation, preserving meaning while
missing the intended proof reuse. A regression using an accepted durable history
and a supported recovery declaration fails on the original code at the missing
event-proof assertion (1.02s execution); the original log and patch are retained.

The follow-up checks event blocks with their five-field codec shape and binds
recovery context separately in a domain-separated key, before the existing
exact optional aid-declaration binding. Actual encoded payload/metadata remain
hashed. Legacy histories without recovery retain their prior key. Extended or
unproved blocks still use the existing full path. Clock/index/order checks,
source receipt joins, live book/accounts/counters and action rights remain fresh;
no permission, reconstructed book or caller validity flag is cached.

This work is isolated from the frozen original506 and first507 candidate trials.
Their full inputs, actors, horizons, executables and sources are unchanged.
Fixed-source focused/integrated checks and new pinned full matched acceptance
remain pending; the earlier749-case gate cannot certify this follow-up.

The frozen first507 candidate's completed seed42 R16+aid year also reports zero
event proofs in its actual native owner, matching the read-only diagnosis.
Its whole advance takes796.74s versus563.03s for the original506 baseline;
H1 seed42 takes85.92s versus92.45s and H1 seed43 takes72.94s versus83.64s.
Completed outputs match exactly, with original model counters/stage jobs intact.
The R16 book accounts for713.87s, including410.74s history validation and302.93s
replay; these nested scopes must not be added to the whole advance. Measurements
are concurrent descriptive observations. The eligibility finding explains the
missing event proofs, not the entire timing difference. Retain the regression,
continue the frozen full horizons and do not install this candidate as a speed
improvement. The corrected follow-up needs its own complete matched evidence.

Corrected-source focused checks pass the eligibility/binding regression (1.13s)
and two natural R16+aid native cases (45.88s), zero failed/ignored. They retain
real generated choices/gifts, warm/cold book equality, unchanged whole-file
bytes, changed/missing declarations and payload refusals with proof discard,
and actual partial-job continuation through whole native reload with all13
census rows. The earlier failing regression is retained, not counted as a pass.
The corrected candidate's own no-fail-fast integrated gate is now running on a
frozen complete runtime/data/build/test/example manifest. A normal release
prebuild is running; the gated builder then pins the artifact for the same full24
matched cases and preserved invalid331 refusal (protocol6d617df0). Those checks
remain pending, with no installation, rule calibration or speedup claim.

The corrected candidate's own `recovery-event-proof-all-targets` gate now passes
752 cases across89 targets (86 with cases), zero failed/ignored,1368.50s
including compilation. The complete252-file runtime/data/build/test/example
manifest matches its frozen inputs. Focused cases above are included in this
gate, not additional cases. Full logs, source review, original failing regression
and implementation patch remain under `build/recovery-event-proof-tests/`.

Normal optimized compilation succeeds750.65s. After gate success and complete
source verification, the artifact is pinned as executable127ab861/core9b914b42
(126 build inputs), gate digestd360725f and manifestfc38bc01. The corrected
full24 release protocol6d617df0 is now running its Rust audit-helper compilation,
then preserved invalid331 validation, all16 controls, six complete feature years
and both full original1401-person horizons. Independent comparison still requires
complete baseline outputs; missing reference originals cannot be inferred from
the other successes. The original506 and first507 trials remain unchanged. Full
matched behavior/cost acceptance, default calibration and installation are not
established by this gate or pin.

The corrected release127ab861/core9b914b42 now completes the same16 preserved
controls with exact whole-output equality, identical all-stage jobs, every
original model counter and every common function call count, plus fresh full
validation. The preserved invalid331 input refuses with the expected diagnostic
before any positive trial. Its frozen control review is
`build/recovery-event-proof-release/controls-complete-review.json`; inputs,
protocol and complete runtime/build/test source remain unchanged. Six complete
feature years and both original1401-person full horizons remain pending.
The separate CLI publication453 change is accepted on main asac92b12; these
corrected food-aid trials retain their own unchanged source and executable.

## Full normal-year cost comparison

All six first-candidate normal years now match the original506 whole outputs,
all actual stage jobs and original model counters. The first two corrected
candidate years independently match as well. Each case retains its full365-day
horizon, original16 households, seeded residents and exact rules. The following
whole-advance observations retain the failed first-candidate R16 performance
and mixed corrected H1 timing.

| Complete case | Original506 s | First507 candidate s | Corrected507 candidate s |
| --- | --- | --- | --- |
| aid-seed42-food-work | 92.45 | 85.92 | 96.75 |
| aid-seed42-recovery16 | 563.03 | 796.74 | 199.88 |
| aid-seed43-food-work | 83.64 | 72.94 | pending |
| aid-seed43-recovery16 | 565.12 | 861.09 | pending |
| aid-seed44-food-work | 102.63 | 91.82 | pending |
| aid-seed44-recovery16 | 809.22 | 1061.95 | pending |

The corrected seed42 R16 owner retains170 event proofs and155 proved aid-free
blocks, versus zero event proofs in the first candidate. Its book read takes
118.56s (65.83s history validation and52.52s replay) inside the199.88s whole
advance. Original506 takes563.03s and the first507 candidate796.74s. Parsing,
current account validation and current counter validation remain below0.1s each
across all365 reads; their live checks were retained. Header payload storage is
154,624 bytes, explicitly excluding map/Arc/allocator metadata. Current output
hash, named transfers, physical ledgers,91 living/6 sites and84 full/7 partial
support observations match the original, without a causal relief claim.

Corrected H1 seed42 takes96.75s versus92.45s originally; that negative observation
is retained. These concurrent observations and nested scopes do not establish a
universal speedup. Complete remaining corrected feature years and both original
1401-person full horizons are still required before food-aid adoption. The
frozen first-two review is
`build/recovery-event-proof-release/normal-cost-comparison-first-two.json`
(SHA256`8f26854c3494b6dace7e1420dbebd2e0b420a0267304cad619554593549f5b6c`). It binds all three
artifacts, complete output hashes, current profiles/readers, proof counts,
physical ledger audits and whole-pipeline/process costs. The independent
publication453 main adoption stays separate from these trial sources.

The complete six-case corrected normal-year matrix now passes independent
whole-output equality, original model counters and every stage job count, plus
fresh full output validation and all Rust audit readers. This replaces the
pending cells in the preceding time-stamped two-case review; its frozen original
record is retained. All cases keep full365-day horizons, original residents,
inputs and rules. Current physical ledgers have no unexplained accounts and
actual given/received quantities balance. Named decisions and mixed survival
outcomes remain identical to the original506 baseline.

| Complete case | Original506 advance s | First507 candidate s | Corrected507 candidate s |
| --- | --- | --- | --- |
| aid-seed42-food-work | 92.45 | 85.92 | 96.75 |
| aid-seed42-recovery16 | 563.03 | 796.74 | 199.88 |
| aid-seed43-food-work | 83.64 | 72.94 | 71.51 |
| aid-seed43-recovery16 | 565.12 | 861.09 | 136.44 |
| aid-seed44-food-work | 102.63 | 91.82 | 87.95 |
| aid-seed44-recovery16 | 809.22 | 1061.95 | 210.24 |

| Corrected recovery case | Event proofs | Aid-free blocks | Header payload bytes | History / replay s |
| --- | --- | --- | --- | --- |
| aid-seed42-recovery16 | 170 | 155 | 154624 | 65.83 / 52.52 |
| aid-seed43-recovery16 | 147 | 147 | 145808 | 63.88 / 5.57 |
| aid-seed44-recovery16 | 210 | 193 | 185808 | 64.44 / 34.96 |

The corrected R16 observations improve across all three frozen normal seeds;
H1 seed42 remains slower than the original and is retained in the table. These
are concurrent whole-command observations with mixed default-mode timings,
not a universal or isolated causal speed guarantee. Proof byte counts exclude
map/Arc/allocator overhead; nested history/replay timings remain part of book
and whole-advance time. The completed-six review is
`build/recovery-event-proof-release/normal-cost-comparison-complete-six.json`
(SHA256`4af3eb70fc97d0329488519b30acc05aadc158cc1c2f02c2784ffcc5d1c9b354`). Both full original1401-person
horizons and their baseline comparisons remain pending; no food-aid adoption
or calibration is implied. The original506 and first507 full trials continue
unchanged, preserving all prior negative performance observations.


The original506 mature full-horizon **advance** has now completed its unchanged
1,401-resident input from day100 through365 (all265 requested days); fresh full
validation also passed. Its remaining audit readers are still required before
this scenario is complete, and the opening original year is still pending.
The baseline command took 12937.31s including process
lifetime; native total was 12937.20s, with simulation
12447.12s. The optional function profile attributes
8420.35s across265 calls to `food_aid.load` (67.65% of simulation time).
`food_aid.session.begin` contains that load scope; these inclusive times overlap
and must not be added. Checkpoint validation took321.53s and final validation
143.85s, separately accounted outside simulation. Maximum process RSS was
733504KiB, as recorded by `/usr/bin/time -v`.

This is a measured baseline bottleneck, not a completed candidate speedup,
food-aid acceptance or evidence of survival relief. Both candidate original
mature/opening comparisons remain mandatory; retain the earlier slower candidate
observations and all original actors, rules, inputs and horizons. The bounded
cost report binds the exact engine/build, input, output, profile and successful
fresh-validation step at
`build/recovery-event-proof-release/baseline-original-mature-cost.json`
(SHA256`f35761fcf9a9187d53ef00a83ae663da4221fdaca9164c85616a65108a522dc8`).
The full baseline world output SHA256 is
`5ba1de4d870b302e5ddd7eb0f56bf6688784569a4712c289508881c8f99fb916`. Only Rust reads simulation documents;
this cost extraction parsed the bounded profile and streamed hashes.


Subsequent baseline audit completion supersedes the pending-reader status above:
all three independent Rust readers now pass for the original mature full horizon,
and the baseline review independently verifies **23/24** complete scenarios. The
original opening year has begun; both candidate full original comparisons still
remain pending. The mature output has1403 living residents,1410 recorded people
and153 sites. Current support is1238 full,85 partial and80 zero. The audit records
60 offers,53 expiries and7 actual accepted transfers, totaling50 given=received
food units with no unexplained physical accounts. Preserve these mixed outcomes.

Named transfer example: on day231 Edda Flintwood gives6 units to Iona Greymere,
whose household reserve moves0→6; the donor moves49→43 while retaining the
required14-unit buffer (event124318, recipient decision receipt124317). This
verifies a finite receipt-backed transfer. It does not prove starvation relief or
long-term survival. Total living residents equal the earlier no-aid original
mature outcome1403, but four previously dead people are now alive and four
different people die; those whole-run changes do not isolate aid causality.

Frozen completed23 review:
`build/recovery-event-proof-release/baseline-completed23-review.json`
(SHA256`1306d7f09d0e4393a2a5dd55cb67eb8c0e3f6e13c4df5baa47549fb9a3f7e626`). It rechecks original
input/output/profile hashes, exact preserved controls, all Rust audit source and
build bindings, current physical accounts, named transfers, job evidence and
phase/process costs. It explicitly reports incomplete overall acceptance and
retains the original full24 protocol and all opening/candidate horizons.


The corrected507 original mature full horizon now completes all audit readers and
independent comparison against506. **23/24** complete scenarios match exactly,
including the original1,401-resident day100+265 case; only the full original
opening-year comparison remains pending. Complete mature output SHA256 is
`5ba1de4d870b302e5ddd7eb0f56bf6688784569a4712c289508881c8f99fb916` for both engines, with every stage job,
all original model counters and all original function call counts unchanged.
Both final outputs independently pass full validation and all three Rust readers.
The mature outcome remains1403 living/1410 recorded/153 sites,7 accepted transfers
of50 conserved units, and1238 full/85 partial/80 zero current support. No new
survival or starvation-relief claim follows from performance parity.

| Original mature full-horizon measure | Original506 | Corrected507 |
| --- | --- | --- |
| Whole advance s | 12937.31 | 6000.26 |
| Simulation s | 12447.12 | 5783.03 |
| Three checkpoint validations s | 321.53 | 142.99 |
| Final validation s | 143.85 | 46.53 |
| Peak process RSS KiB | 733504 | 734324 |
| Retained event validation proofs | 22 | 1821 |
| Header payload bytes | 34792 | 1374776 |

In this concurrent single whole-command observation, the corrected candidate
uses46.38% of the baseline elapsed time (a53.62% reduction). Header payload bytes exclude
map/Arc/allocator overhead; measured RSS is the whole process. Inclusive nested
function scopes remain nonadditive. Retain the earlier first-candidate slowdowns
and mixed default-mode observations. Inputs, all original actors, full horizons,
rules and scheduled checkpoint cadence remain unchanged; no calibration or
sampling explains this result.

Frozen full-reference review:
`build/recovery-event-proof-release/reference-review-completed23.json`
(SHA256`1b85d8c5443ff32e06b5cada620edb5ba99fcab30b69545613a46756d551fffd`).
Independent actual reader source/binary/build/input/output and account/receipt
bindings are rechecked by `review_audit_bindings.py`; frozen output
`audit-binding-review-completed23.json`
(SHA256`e5d667abd8c58872933f3e39b5db44ef7cd7900d2178e269d8c464d1d71c8284`).
Both reports explicitly retain incomplete overall acceptance. The corrected
opening annual is now running all365 days; original506 and first507 trials remain
live and unchanged. No food-aid installation is authorized by this partial result.
The accepted-core508 validation-only trial remains independent.

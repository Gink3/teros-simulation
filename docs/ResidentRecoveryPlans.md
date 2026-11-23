# Resident food-recovery plans

This is the Rust design for card500 on the [Teros board](https://dashboard.taylorkhomelab.com/tools/kanban?board=8).
The production board owns scope and status. The isolated experimental implementation now connects the
contract below to actual frontier choices. It is not installed on main and does not establish survival improvement.

## Experimental execution integration

[recovery_planning](../src/residents/recovery_planning.rs) now connects fresh
observations and adjusted existing weights to the ordinary frontier weighted
draw. It consumes no additional RNG draw or action. Ordinary work, permissions,
resource withdrawals, meals and refusals remain authoritative. Every retained
choice includes its named review, policy version, activation day and saved scale.
Nested founding proposals retain that same review in durable history.

Generation requires both explicit options:
`--recovery-planning=recovery_planning_v1 --recovery-danger-scale=16|64|256`,
alongside valid catchments, V4 founding, household farming and `food_work_v1`.
For an existing compatible world, use `advance --enable-recovery-planning=N`
at a completed day boundary. Choose one of those three experimental factors;
there is no implicit factor or default activation. An already active world's
factor cannot change. Null, lost, foreign or malformed policy markers refuse;
loading never repairs them. Explicit `legacy` generation preserves default output.
CLI capabilities and optional profile reports identify this experimental model.

One owned current journal is loaded per frontier pass. Successful actual budgeted
investment can open an intention; the next actual speaker publishes a fresh
review before execution. Subsequent investment retains the existing recovery
goal, original author and conditional window, with its new review and ordinary
work receipts. It does not silently supersede the original work or extend a
promise. This is the initial policy's deliberate alternative to the earlier
proposed supersession mechanism. Named relocation, town entry and founding
choices abandon the choosing household's local intention. Recovery completion
still requires the actual successful result and complete ordinary meal witnesses.
Expected refusals and short meals remain outcomes rather than scheduler errors.

A household established through another cohort's deferred founding, or a dead
household with no subsequent speaker, can retain an unfulfilled intention. The
engine does not invent a deciding actor or successful recovery to close it.
Such a record grants no permissions and guarantees no future action. Broader
lifecycle resolution remains to be evaluated during full-world acceptance.

Checkpoint validation cold-reconstructs the journal and checks retained current
choices against the named resident registry and saved policy. History declares
the model separately; removing that declaration invalidates cached event proofs
as well as a fresh read. Major choice events preserve their nested evidence.
Complete native owners, including older census rows, are serialized and reloaded;
the borrowed execution value is never exported as a complete world.

Initial integration validation passes six cases in 8.32s execution: explicit
activation and calibration persistence, invalid dependencies and missing markers,
pristine generation guards, legacy options, a natural four-household month, and
an actual partial-frontier-job native/ordinary continuation. The month reaches
day30 with20 living residents and one household with an opened intention; that
intention is still active. This proves execution and cold consistency for that
small run, not natural completion, long-run survival or original-scale cost.
The subsequent targeted gate passes58 cases across eight targets, zero failed
or ignored, in91.68s including rebuild. It adds whole-declaration and current-journal
erasure, actor/policy corruption, warm proof invalidation, complete-world profiling
equality and actual CLI activation/partial-save/reload/model reporting. Existing
farming, lifecycle, journal, food/work and trace suites also pass. Logs and GNU time
reports are under `build/recovery-policy-tests/targeted.*`. The development gate
`extended.*` retains two CLI failures: the checkpoint validator temporarily
promoted the calendar before strict journal replay, and the test requested an
unsupported zero-day advance. Recovery validation now runs after the real saved
calendar is restored; strict public replay clock checks remain unchanged. The
corrected test activates at day zero and advances one actual day.

The integration's own full gate, pinned release, fixed-seed calibration and
original full-horizon acceptance remain necessary. Earlier component gates do not cover these new execution hooks.
Main, its installed executable and the existing pinned annuals remain unchanged.

The isolated integration candidate also combines the outcome-audit example with
the campaign and five bandit/scouting history-clock corrections. Those changes
retain day-based Rust history calls and strict validation; they do not alter
recovery weights or enable the model by default. Parent gates and pinned runs
retain their original source identities. The combined targeted check passes69
cases across13targets, zero failed or ignored,182.02s including a fresh build.
The explicit Cargo example target runs its two audit cases successfully in7.90s
execution (including build recorded separately). Logs/time are under
`build/recovery-integrated-tests/`. These are integration checks, not the
combined all-target/release/full original-population acceptance still required
before installation.

## Reproducible outcome audit

The read-only Rust example [recovery_audit](../examples/recovery_audit.rs) loads
and validates a complete native world before reporting its retained decisions:

```sh
cargo run --locked --release --example recovery_audit -- build/world-year1.json \
  > build/world-year1-recovery-audit.json
```

It reports selected action/reason counts, every retained choice with selected
projected starvation, a positive offered fatal projection or changed weights,
named journal transitions, actual
opening work, completion meal witnesses, current pending intentions, dead residents
and retained death events, and finite farming use/production totals. Forecasts
remain distinct from executed work. Original world hashes, bytes, core build
identity and a separate audit-source hash identify the evidence. The example
source is outside the core build fingerprint; its separate hash matters.

Deduplication compares the immutable named choice proof by actual decision ID.
Ordinary execution can enrich transaction context after the choice; that later
context does not imply another decision. Inconsistent retained choice proofs
refuse. Unmarked legacy actions that aged out are explicitly unavailable, not
reconstructed. Disabled worlds return no invented recovery records. Invalid input
refuses without an audit result; the utility never writes or upgrades its input.

Two targeted example cases pass in6.93s execution using the exact current debug
library: a naturally executed30day world verifies deduplicated choices, named
journal/work reporting and unchanged complete input, then rejects erased history
metadata; a disabled world verifies zero invented recovery records and no upgrade.
These are audit checks, not new survival acceptance. Artifacts are under
`build/recovery-audit-tests/`. The example compiles in the next all-target gate;
run its audit cases explicitly with `cargo test --locked --example recovery_audit
-- --test-threads=1`. The separate893e42f active-policy gate does not include
this later example.

The normal calibration matrix is declared before results: existing immutable
sixteen-varied-household seed42/43/44 opening worlds, each advanced365actualdays
with food/work alone and each explicit recovery factor16/64/256. Controls must
match their previously accepted food/work exports exactly. Each case retains
fresh validation, phase/caller/RSS profiles, complete output and this named audit.
The controller waits for the pinned893e42f full gate/release/control before any
case starts; failures stop it with unfinished cases retained. No scale is chosen
in advance as a production default. Matrix artifacts are under
`build/recovery-policy-calibration/`. These twelve normal-world cases cannot
replace the required original1401-person mature265day and opening365day runs.

## Evidence and policy boundary

The [mature-world evidence](CooperativeFounding.md#interim-original-scale-recovery-limitation)
shows six additional deaths after budgeted investment. Each quote allowed time
for real foraging; the later named actor instead chose rest on the third short
meal. A feasible future action is different from an action that someone has
decided to perform. Existing `food_work_v1` correctly describes its recovery as
conditional, but supplies no persistent intention or consequence appraisal to
the next actor.

Introduce a separate opt-in `recovery_planning_v1` layer requiring valid existing
`food_work_v1`, V4 founding, household farming and catchment survival capabilities.
Keep the investment policy and its old trace contract intact. Loading, missing
markers and older partial jobs cannot activate or repair either policy.
Activation occurs only at a completed boundary; repeating an already active,
valid request is idempotent. Generation must validate its pristine envelope
before creating residents. Profile/model and capability reports identify both
layers separately. Calibration parameters belong to the saved versioned policy,
so an executable update cannot silently change an active world's appraisal.

## Plans communicate an intention

A successful, actually performed investment may open a short recovery intention
authored by its named resident. It references the investment decision and work
receipt, the household, current location, observed roster and food/fatigue,
earliest feasible recovery window, mandatory rest if any, and conditional food
forecast. It creates no reservation, permission, food or extra action.

The next selected actor sees a locally shared household intention as information.
That actor can continue, revise or abandon it using current facts and personal
decision weights. The author has no authority to promise another resident's
future action or private kit. Neither planning nor appraisal reads future RNG
draws, future decision counters, or the deterministically selected future speaker.

```mermaid
flowchart LR
    A[Named investment choice] --> B[Ordinary work and cost receipt]
    B --> C[Attributed recovery intention]
    C --> D[Next named actor observes current needs and options]
    D --> E[Weighted consequence appraisal]
    E --> F[Ordinary selected action and real meal]
    F --> G[Retained review, revision, completion or abandonment]
    G --> D
```

Create an intention only after an accepted execution actually spends the stated
work. A quote whose investment was not selected, or whose execution refused,
cannot manufacture a completed investment. Deferred founding needs its real
end-of-pass result before any transition depending on that result.

Keep one active intention per frontier household. Current state holds only that
bounded working record; completed/revised/abandoned records live in attributed
durable history. Stable IDs derive from the original action, without extra RNG.
Reviews reference the prior plan revision and actual current actor. Completion
requires the ordinary meal/result receipt proving recovery, rather than arrival
of a predicted date. Movement, changed roster, tool/claim changes and an expired
window trigger a fresh review. A refusal or changed destination remains visible.

## Appraise the current real choice

Appraisal consumes the existing offered options and the selected actor's existing
weighted preferences. It cannot introduce an unavailable action or make an
explicit zero preference positive. Work/wait and other existing preferences
continue to distinguish characters; this slice need not invent a genetic or
ideological risk-tolerance trait.

For each supported option, project only the current meal and immediate fatigue
effect using current observed facts. Foraging uses the real eligible skilled
crew, work limit, active yield model, accessible finite stock and current claims.
A harvest uses the actual owned ripe plot and seed retention. Cached nominal
worker capacity and another household's provisions cannot finance this meal.
Observe current births/deaths and meal demand in the actual scheduler order.

The existing frontier order is essential: chosen foraging and harvest execute
before the meal; other choices consume the meal first. In particular, future
entry into a supplied town cannot retroactively feed today's earlier meal.
An option's unknown later effects must stay unknown. The proposal must not credit
future crop yield, future invitations, unsigned stores, or hoped-for gifts.

Classify a projected full meal, a projected short meal, an imminent third short
meal, and an unsupported/uncertain outcome distinctly. Required fatigue rest
with no executable safer food action is an infeasible recovery situation, not
proof that the actor should forage illegally. The current-risk observation can
exist without an active investment intention: food urgency is a current fact.

The first bounded experiment should penalize a known immediate fatal-meal choice
only when a positive-weight, physically offered alternative demonstrably avoids
that meal. A transparent candidate is division of the already weighted action
preference by a policy-recorded integer danger scale, retaining weight one for
an originally positive affected option. Zero stays zero. Preserve offered
agreement-exit rights and their existing weights explicitly, with their meal
risks still explained in the trace. This keeps a weighted choice rather than a
forced forage command, and avoids penalizing mandatory rest when recovery is
physically unavailable. Broader shortfall/longer-horizon appraisal can follow
measured evidence; it should not be smuggled into this first policy.

The danger scale remains a calibration question, not an approved production
constant. Predeclare factors 16, 64 and 256 for the first sensitivity comparison
on complete fixed-seed populations; save the chosen factor in each experimental
world's policy marker. Factors are scenario parameters, not repeated attempts to
obtain a preferred seeded outcome. For the observed rest weights 100–360, they
produce ranges 6–22, 1–5 and 1 respectively, while zero preferences remain zero.
Report the complete populations and horizons for every trial,
report preference sensitivity and retained failures, and choose a documented
policy before adoption. Do not tune until the six observed victims happen to
survive. Higher food output, lower conditional risk and better observed survival
are separate measurements. Any later risk trait needs its own explicit model
and inheritance/learning rules; an ideological value is not automatically a
survival preference.

Apply appraisal before the ordinary single weighted draw. Retain sorted options,
the original effective weights, each supported outcome/uncertainty, factors,
final weights and unchanged seed/counter inputs. Existing action execution and
labor/resource checks remain authoritative. Fresh post-meal validation refuses
an obsolete work quote; a forecast never supplies missing food or permission.

## Persistence, inspection and cost

New attributed plan/review/result events receive explicit retention markers.
Cold validators replay arithmetic, factors, draw inputs and valid revision links;
they do not reinterpret old `food_work_v1` records or require nonexistent old
recovery plans. Current-plan validation verifies its world/household/action
references and bounded dates. Missing or malformed active policy/plan state
fails explicitly before scheduler mutation. Plan presence cannot excuse a
broken old quote or signed agreement.

Reuse the existing public decision/event inspection surfaces. A report should
show author and reviewing actor, observed meal risk, alternatives and weights,
the condition attached to future recovery, actual choice and actual result.
It must distinguish an optional rest despite known risk from required rest,
inaccessible food, a changed crew, a refusal or an unfulfilled promise.

Cost is bounded by the current offered actions and household/local observation,
with one bounded plan record. Ordered review maps take O(A log A) for A actions;
the meal projections are linear in A. Avoid global
population scans, speculative world clones and a branch search over future
actors. Profile observation, appraisal, transitions and cold validation separately.
Use checked integer arithmetic and stable ordering; overflow refuses explicitly.

Card500 carries the acceptance scope: exact unchanged old-policy release
controls, actual named reviews and conserved recovery, corrupted/stale/unsafe
cases, complete native-owner partial resume versus ordinary execution, full
original-population/horizon outcome reports, and measured normal-release costs.
The [existing annual runs](CooperativeFounding.md#final-source-release-preservation-and-changed-mode-controls)
remain unchanged references. A design or small fixture cannot replace them.

## Historical component evidence

The following sections record each isolated component at its original validation
boundary. Statements about missing hooks describe those component commits, not
the later experimental integration described above. Their test counts are not
added together as independent acceptance runs.

## Initial calculation boundary

The first Rust component is [recovery_appraisal](../src/residents/recovery_appraisal.rs).
It projects a current meal under the chosen-foraging-before-meal contract and
reviews caller-supplied offered weights. Forage is bounded by supplied current
accessible stock, eligible crew count and the existing three/four-unit yield;
the crew cannot exceed the current population. Harvest retains the actual seed
constant. Required rest, a one-unit meal deficit, stale observations, arithmetic
overflow, unknown outcomes and protected agreement rights are distinct cases.
Only a positive-weight projected safer option enables a danger adjustment.

This is a mathematical component, not a world adapter or active policy. Supplied
effects do not establish real access, worker availability, ownership, permission
or a selected actor. The current frontier does not call it, generation/advance
advertise no new feature, and no plan or quote is added to a save. The remaining
integration belongs to card500: current authority/facts, named decision wiring,
plan transitions, policy guards, cold retained-trace checks and full acceptance.
The existing pinned annual worlds and executables remain unchanged.

Effect input uses an adjacent `kind`/`facts` representation with strict fields.
An initial unit run exposed Serde accepting extra fields on an internally tagged
unit variant despite the container's strict-field annotation. The representation
was corrected, rather than allowing unsupported food fields in future quotes.

The final calculation slice passes twelve targeted library cases in 81.31s
including compilation (test execution rounds to 0.00s). They cover finite stocks,
seed retention, meal timing, required rest, partial meals, experiment factors,
zero preferences, rights, unknown effects, stale/bad/overflow inputs, ordering
and strict serialization. The earlier development run's eleven passes/one
strict-serialization failure remain in `build/recovery-appraisal-tests/unit-initial.*`;
they are not added to the twelve distinct passing cases. Final-source logs are
`unit.{log,time}` in that directory. Runtime fingerprint is 109 inputs,
`844a59c7f107aa70fae57de83c30ef78eaeedbe959fa2b53a85188c42db0c7ca`.
This targeted mathematical check does not establish world integration, full-gate
acceptance, performance, or improved survival. No new CLI feature is advertised.

The unchanged calculation parent `71b5f54` subsequently passes its complete
integrated gate: 526 cases across 70 targets, zero failed/ignored, 974.94s.
That result belongs to the 109-input calculation slice, not the later observer
or a complete recovery policy. Its retained report/log/time are under
`build/resident-recovery-appraisal-worktree/build/recovery-appraisal-tests/full-gate.*`.

## Current observation binding

[recovery_context](../src/residents/recovery_context.rs) is the next read-only
component. It binds a named, physically present adult and the current living
household roster to the authoritative carried food, hunger and fatigue. It reads
the actual party record rather than frontier choice's separate post-meal
planning copy. Shared strict epoch/roster/age/skill readers keep the existing
investment observer's semantics unchanged.

The scope is the refreshed frontier before-choice prefix: matching world/plan
identity, seed and grid, current day-work phase, the party's current day clock,
and no already recorded/leased daily frontier action. The chosen-foraging-before-
meal and catchment model must be present. Stale patches, a foreign plan, future
claims, malformed rosters and child/absent speakers refuse. The reader renews
nothing and cannot grant another action after a recorded choice or meal.

Resource access delegates to the existing first-matching-site rules. Public
forage stock is distinct from a town granary and from the patch underneath a
settlement. Inaccessible private stock contributes zero. A harvest quote comes
from the selected actor's current ordinary owned-field proposal, including its
tool/claim/phase checks; another adult's kit is never substituted.

Foraging preserves the complete skilled crew that current execution would try
to reserve. If any member is claimed or held in service, the reader records an
unconfirmed effect and those unavailable IDs. It cannot silently drop that
worker and claim that a smaller substitute crew will execute. No skilled crew
or maximum fatigue likewise cannot certify food. Unknown action effects remain
explicit. Existing offered weights are preserved in this observation; it
neither selects an action nor revises permissions.

The unit inputs are declared local observation fixtures, not full scheduler
worlds or evidence of natural harvested production. Actual crop conservation
remains independently covered by frontier-farming tests. This reference reader
uses existing site/ruin eligibility checks, which may inspect claimants. Their
cost needs measurement and equivalent scoped reuse before activation; there is
no new global population copy or cached cross-world observation. World integration,
policy/plan persistence and full original-horizon acceptance remain on card500.

The observer slice passes all 87 resident-library cases, including eleven new
observer cases and existing meal-budget, local-facts, planning and resident
contracts (77.17s including build, 0.20s execution). The first 84-pass/one-failure
development run exposed a harvest fixture missing its explicit non-travelling
state. Correcting that fixture preserves the ordinary offer guard; an additional
journey check prevents certifying an unoffered gathering action while travelling.
Wrong meal-order and food-model checks also refuse unsupported timing. First
and final logs remain under `build/recovery-context-tests/` in the isolated
worktree, with final `targeted.{log,time}` and initial `targeted-initial.*`.
The observer's 110-input source fingerprint is
`38c12f2724f4c997721211b2f7c5bb0e4d5fadc98d66329500cad6d49e781bec`.
Its own combined full gate and active-policy acceptance remain pending.

## Named current-choice review and replay

[recovery_review](../src/residents/recovery_review.rs) composes the current
observer and consequence arithmetic into a strict versioned record. `prepare`
accepts the actual existing effective weights and an explicitly supplied
experimental scale. It binds the current seed, pre-choice counter, named actor
and living household roster, including stable names and birth dates. The actor
must match the current frontier speaker selection from the sorted adult roster;
another available adult cannot be substituted. It never advances a counter,
draws a future choice, invents an offer, or changes a world.

`check` replays the arithmetic and verifies internal roster, finite-food, crew,
harvest-owner and uncertainty consistency. `check_decision` then binds that
record to the eventual named decision and its complete adjusted weight table,
replaying the existing sorted weighted selection with its retained counter.
A selected quoted forage must use the complete observed crew; a selected harvest
must use the actual owner. A smaller, duplicated or foreign crew cannot inherit
the quoted food result. Explicit zero preferences, agreement withdrawal rights,
unknown effects and the source zero-total rest fallback remain intact.

`check_in_world` additionally binds the record to the same world's stable named
person registry. It checks identity, name and birth date rather than replacing
past life, location or food with today's values. A later move, death or changed
stock does not rewrite a historical observation. Foreign worlds and substituted
residents refuse. Strict deserialization also covers the nested observation.

These are consistency and attribution checks, **not historical access or
execution certificates**. Coherently rewritten historical facts cannot be
authenticated from the review alone. An intention must still cite its actual
investment decision and receipt, and every selected action must independently
recheck current rights, work claims, tools and food, retaining actual results and
refusals. The local test decisions are declared replay fixtures, not claims of
executed work, consumed meals or improved survival.

No frontier execution path calls this component. No generation setting, CLI
feature, activation marker, persisted intention or new archive rule is installed.
The existing policy and pinned acceptance worlds are unchanged. The remaining
card500 integration must provide intention transitions, guarded explicit policy
activation, actual receipt binding, durable history and full original-population
acceptance. The later combined gate must include these review/observer additions;
the earlier calculation-only gate does not cover them.

Final review-slice validation: all 99 resident-library cases passed, zero failed
or ignored, including twelve new review cases; 57.86s including rebuild and
0.15s test execution. `build/recovery-review-tests/targeted.{log,time}` records
that final source. The earlier development source's 97 passing cases are retained
as `targeted-development.*`, not counted as additional final cases. Runtime
fingerprint: 111 inputs,
`7b5939226d2e2d4f2e85f19653586798b4bfac16f2e9475c4bd6df7b84a8c2c0`.
This is targeted component validation, not full-policy or survival acceptance.

## Receipt-backed intention lifecycle

[recovery_intention](../src/residents/recovery_intention.rs) adds the record
lifecycle that the future execution adapter will use. `open` reads a current
published investment transaction: the actual named budgeted decision, its
worker allocation and claims, and the matching positive effect receipt in the
daily action index. A quote, refusal, unrelated action or unpublished lease
cannot create an intention. Stable IDs derive from that actual action.

The current book stores one active record per household and one monotonic
opening day per household. It rejects silent replacement of an active plan and
reopening of already retired work. Completed and abandoned records leave the
active map; callers must retain their transitions in durable history. There is
no embedded growing chain or complete-world clone in a current record.

A later actual named daily choice can review the intention after its decision
was remembered and before its ordinary action lease or meal. The public observer
still rejects an already decided day. A separate internal recheck accepts only
that exact remembered decision, re-observes current facts and still refuses any
already leased action. Changed food, roster, claims, habitat access or harvest
proposal invalidates the earlier review. The reviewer must also have the actual
counter increment for that daily choice; the intention consumes no additional
action or worker day.

Revisions retain the actual actor, decision and review. The original author and
work receipt cannot be replaced by a later speaker. Named exit choices can
abandon an intention without granting an exit action's execution permissions.
A missed conditional recovery window becomes unknown instead of moving its
date or marking success. Adjacent-link checks reject skipped/reused revisions,
changed origins and completion attached to a different review or decision.

Completion requires a published successful forage, harvest or rest result and
the ordinary full meal allocations for every observed household member. It
checks the current action receipt index, food-producing worker claims, carried
food arithmetic, hunger reset and per-person meal day, source, location and
quantity. The resulting transition retains the effect receipt and each actual
meal allocation for cold consistency checks. A forecast, partial meal, another
food source or invented closing stock cannot complete it.

These functions return records and transitions without changing the world.
There is still no scheduler hook, generation/CLI activation, automatic storage,
or new archive rule. Atomic publication, explicit supersession by a new actual
investment, cold whole-history link verification, calibrated appraisal and
complete native-owner/full-world acceptance remain integration work on card500.
Until then the tests are declared transaction/calendar fixtures, not accepted
whole checkpoints or natural survival results. They use ordinary public farm
execution, claims, finite withdrawal and meal-allocation operations; their
daily choice fixtures and calendar setup are explicit.

Cost still needs measurement before activation: the immediate receipt lookup
reads a bounded diagnostic ring, and full book checks visit active intentions.
These costs must not be presented as a measured large-world improvement.

Final intention-slice checks, zero failures/ignored cases:

- `recovery_intention`: seven cases, 4.22s including the final test rebuild
  (0.04s execution). The handoff uses the source-selected `Named a` on day101
  and `Named c` on day102. A finite withdrawal supplies12, the ordinary meal
  allocates3, and the recorded closing stock is9; a quotation alone refuses
  completion. These are declared domain transactions, not a full scheduler run.
- Resident-library filter `residents::`:99 cases,72.20s including rebuild,
  0.19s execution. This includes existing appraisal, observation and review cases.
- Existing `frontier_farming`, `household_planning` and
  `household_planning_traces`:10,9 and7 cases respectively,9.72s combined.
  This preserves their finite-work, actual natural evidence, archive and native
  reload checks; it does not establish a full original-scale acceptance.

Final logs/time and parsed results are under
`build/resident-recovery-intentions-worktree/build/recovery-intention-tests/`.
The initial seven failing intention cases all exposed a wrong generic farming
work-kind assumption: ordinary farming claims the specific selected action.
The correction checks that actual action name; it changes no ordinary execution
or receipt. `intention-initial.*` retains the failure. The earlier development
resident-filter command also filtered out the integration target entirely;
`development-filtered.*` is not evidence that intention cases ran. Intermediate
passing output is retained separately, not added to the final case counts.
Runtime identity:112 inputs,
`e9dd9620c7ed710e0db31f4601e36358bc40d0f52807f42418b38cf58f7936bd`.
Own combined full gate, normal release and actual policy/full-world acceptance
remain pending; the separate card501 release/run does not include this component.

## Durable journal publication and cold replay

[journal](../src/residents/recovery_intention/journal.rs) publishes explicit
opening, review, revision, abandonment and completion annotations through the
ordinary history writer. The events retain a versioned `recovery_planning`
marker, named decision and complete bounded intention record. Later events name
the preceding durable event as well as their predecessor revision. The current
journal holds the active book and one latest receipt per household; historical
chains remain in the archive.

Publication requires the ordinary live transaction checks from the lifecycle
component. It does not claim another action or worker day, consume resources,
advance a decision counter, or replace the action index's actual work receipt
with an annotation receipt. A repeat opening, changed current decision or bad
published parent refuses before publication. A warm parent lookup reads its
indexed archive block or bounded tail, rather than decoding the entire archive.
The journal advances only after the existing history writer succeeds. History
write failures retain the engine's failed-world error channel; this API makes
no rollback or accepted-checkpoint claim for such a failure.

Global event validation checks the new marked/reserved event shapes and their
named bindings. Existing unrelated unmarked event kinds retain their meaning.
`replay` is an explicit cold reader: it validates the history and every codec
block, reconstructs ordered chains, checks adjacent revisions and stable person
identities, and returns a journal without changing a world. Missing openings,
broken parents and substituted actors refuse. `check_against_history` compares
a persisted current journal with that reconstruction, detecting deletion of an
entire chain while allowing an older world with no recovery events to remain
empty. Individual event validation alone is not full chain validation; the
future active-policy checkpoint validator must call the latter operation.

Current records use the same exact whole-number normalization as archived
events and native inputs, so a climate observation of `15.0` does not become a
different plan when its archived value is `15`. Canonicalization applies only to
the owned bounded record. It does not rewrite current world observations or
credit food. Native tests preserve the complete owner and older census rows;
they never serialize the borrowed execution value.

Opt-in function/caller scopes identify opening, review, completion, indexed
parent reading and cold replay. Validation profiling separately identifies
marked event checks. Disabled unrelated events do not allocate those profiling
rows. Profile-on/off tests compare the entire fixture world and journal, not
just a population summary.

The new tests share the prior declared transaction fixtures, rather than
registering duplicate lifecycle test cases. They exercise real public farm
work, claims, finite withdrawal and meal allocation with explicitly supplied
daily choices and census fixtures. Archive padding is declared fixture data;
it does not represent natural characters taking additional actions. No scheduler
hook, production current-state field, CLI/generation activation, supersession
policy or calibration is added here. Those integration and original-population
acceptance requirements remain on card500.

Journal targeted validation on the component parent passes25 cases across three
targets:11 journal,7 lifecycle and7 existing planning-trace cases, zero failed or
ignored;75.15s including rebuild. The native fixture proves exact complete-owner
versus ordinary continuation, retains all three declared census rows, and checks
that reload changes only the engine's established whole-number representation.
The initial16passes/5journal failures identify raw-versus-canonical climate
records; the following22passes/1failure identify the test's comparison across a
normalizing input boundary. Those outputs remain in `targeted-initial.*` and
`targeted-normalization.*`, not counted as extra final cases. The ten-case
pre-profiling journal run is retained separately as `targeted-before-profiling.*`.
Final source identity:113 inputs,
`1c413593949fe240056c8c88bc014b5499a4243787738ebf75dc69e650d00d01`.
Logs/time/results: `build/resident-recovery-journal-worktree/build/recovery-journal-tests/`.
The global history extension requires its own combined all-target and release
checks; the separate pinned militia annual remains unchanged and does not cover
this source. No full recovery-policy or survival acceptance is claimed.


The isolated integration merge `62fc040` also incorporates the already gated
militia correction and accepted borrowed registry decoder. Their original
pinned annual run stays unchanged; no experimental recovery execution is added
to it. The combined branch now needs its own all-target/release gate. Neither
the component-targeted results above nor the other branch's517-case gate proves
that combined acceptance. Main and its installed executable remain unchanged.


## Completed policy-parent compatibility gate

Pinned893e42f completes its own580-case/75-target all-target gate, zero
failed/ignored,711.99s, normal release451.62s. Its115-input core source is
`e51676e63238c53eb2a4fdd25641574009a7a119db9429ec2d5b74b38d4c97ce`;
release executable SHA-256:
`b8c1a20439f7404f792bf33dbe14eb168c58f584957e44c2ac05f5ee559043c3`.

With recovery disabled, the unchanged original1401-person day100 world advances
all30actual days to130 in429.59s, peak446064KiB RSS. Fresh validation passes in
3.06s. Its44649020-byte export is byte-identical to the accepted legacy reference,
SHA-256 `79a27b96e40d7ad2d9f8b92ebc87dc1f32cd000291eddd6384d1ac63f2fb19a5`;
input unchanged. This is preserved-mode compatibility for that source, not an
active-policy survival or performance claim. The combined clock/audit candidate
still needs its own gate and controls.

The normal calibration's final wrapper stopped before any case when it found
both host and target SHA-2 libraries. Its terminal failed result is preserved.
The corrected wrapper selects the runtime library by Cargo profile metadata,
records exact library hashes, and reuses the same pinned893e42f engine and all
twelve declared inputs/factors/full horizons. No simulated case was restarted.
Current evidence is `build/recovery-policy-calibration/result-resolved.json`;
older wrapper results remain separate. Calibration outcomes and full original
annuals must be assessed on their exact source, not inferred from this gate.


## Distinguishing healthy choices from current risk

The initial audit treated any available safe alternative as a risk row. On the
first completed normal seed42 scale16 year, that included3772 of3776 retained
choices even though the world has no deaths. An available nonfatal action is
ordinary; it does not alone indicate urgency. The read-only audit now includes
risk rows only for a selected projected starvation, an originally positive
option projecting starvation, or an adjusted weight. Each row exposes which of
those conditions applies. Zero-preference unselected options do not create risk;
the existing zero-total rest fallback remains reportable if its selected meal
would starve. All selected-action and original appraisal-reason counts remain
complete. A mathematical nonfatal reason is not proof of a successful rescue;
completion still needs actual work and meal witnesses.

The audit now declares `kind=teros_recovery_audit`, `format_version=1` and an
explicit risk definition. Earlier unversioned reports remain preserved with
their original source hash. No simulation choice, weight, stored world or pinned
calibration executable changes. Three new classifier cases plus the two original
audit cases pass, zero failures/ignored,11.00s execution against the exact combined
debug core. Healthy full meals with safe alternatives, imminent fatal offers,
zero preferences and selected fallback risk are distinct tested situations.
Artifacts: `build/recovery-risk-audit-tests/`. This is report validation, not
an additional simulation or survival acceptance.


Re-reading the same complete validated seed42-scale16 day365 world with the new
report reduces the risk list from3772 to36 decisions. All36 have a positive fatal
offer;32 also have adjusted weights. None selects a projected fatal meal. All3776 named
choices,118 journal events, current intentions, deaths and farming totals remain
identical to the original audit. The input hash remains
`73fd919f0358cb6c25cfbb327979d3399cc83c3b7af4dcec0b21dcd73dd613a7`.
This is an audit correction, not a rerun or evidence of improved survival versus
the already death-free control. The comparison and complete new report are in
`build/recovery-risk-audit-tests/probe-result.json` and
`seed42-scale16-audit.json`. The still-running original matrix retains its original
pinned audit; its output is not silently overwritten with this new definition.


The completed twelve-case normal matrix, corrected risk counts, measured phase
costs and frozen original-scale next experiment are recorded in
[Resident food-recovery calibration](RecoveryCalibration.md). No production
factor or survival improvement is established by the death-free normal controls.

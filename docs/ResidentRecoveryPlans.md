# Resident food-recovery plans

This is the Rust design for card500 on the [Teros board](https://dashboard.taylorkhomelab.com/tools/kanban?board=8).
The production board owns scope and status. This document defines a proposed execution contract; it does not enable
a model, change saved worlds, or establish survival improvement.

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

The first implementation is linear in the current offered actions and the
current household/local observation, with one bounded plan record. Avoid global
population scans, speculative world clones and a branch search over future
actors. Profile observation, appraisal, transitions and cold validation separately.
Use checked integer arithmetic and stable ordering; overflow refuses explicitly.

Card500 carries the acceptance scope: exact unchanged old-policy release
controls, actual named reviews and conserved recovery, corrupted/stale/unsafe
cases, complete native-owner partial resume versus ordinary execution, full
original-population/horizon outcome reports, and measured normal-release costs.
The [existing annual runs](CooperativeFounding.md#final-source-release-preservation-and-changed-mode-controls)
remain unchanged references. A design or small fixture cannot replace them.

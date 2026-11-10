# Voluntary social learning

Rust card **420** extends [resident-chosen political learning](PoliticalLearning.md)
with actual conversations between caregivers and known acquaintances. It supplies
local cultural exposure, not a completed ancestry/culture generator, school system,
research model or magic implementation. The Python/Godot repositories are unchanged.

## Opt in

Both the learned-values model and social learning are explicit settings:

```sh
cargo run -- generate --seed=42 --scope=region --biome=forest \
  --width=8 --height=8 --settler-parties=4 --values-model=learned_v2 \
  --enable-social-learning --output=build/social-opening.json
cargo run -- advance --input=build/social-opening.json --days=30 \
  --output=build/social-month.json
```

For a legacy world, upgrade a completed-day copy with both flags:

```sh
cargo run -- advance --input=build/old-world.json --days=30 \
  --enable-learned-values --enable-social-learning --output=build/social-copy.json
cargo run -- validate --input=build/social-copy.json
```

An already learned-values world only needs `--enable-social-learning` on its first
upgraded continuation. Both settings persist. Repeated complete-day activation is
idempotent; activation in the middle of a saved day is rejected. `=false` is an error,
not a surprising enable operation. Missing learned-values policy is rejected.
No past lessons, contacts or beliefs are created by activation.

## Who can converse?

Learners are living residents aged five or older. Teachers are living residents
aged sixteen or older with at least one known, positively important ideological
subject. These use the current prototype's ages; species-specific maturation is
separate future work.

A teacher must be an actual recorded caregiver or an existing acquaintance of the
learner. They must be co-present in a known household, site or stationary group.
A traveling group retaining its home address does not count as present at home.
Dead, remote, moving, unlocated and self-to-self opportunities are unavailable.
People do not acquire the opinions of every inhabitant of a settlement merely
because they share its aggregate population.

The proposal captures the actual relationship, addresses and stationary venue
records at that time. Historical validation checks these frozen records, rather
than demanding that the people still live there today. Moving, changing caregivers
or a teacher's later death does not rewrite a past conversation. An alleged lesson
after a known participant's death, or with a moving venue, is invalid.

## Choices and bounded learning

The teacher selects one subject using their known subjects' positive importance
weights. A candidate's private opinion does not influence which teacher is selected
or how the teacher chooses the subject. No ancestry/faction preference is hardcoded.

Both participants independently decide whether to take part:

| Choice | Personal setting | Default |
|---|---|---:|
| Offer a value discussion | `weights.teach_values` | 25 |
| Listen to a value discussion | `weights.learn_values` | 50 |
| Decline participation | Existing `weights.wait` | Current individual value |

Zero prevents acceptance. Decisions use stable identity/day/seed streams and are
recorded separately with actual actor IDs/names. **Both must accept** for a value
to change. A speaker's willingness to disclose and a listener's actual receipt are
separate facts. A refused attempt does not introduce an unknown axis or silently
transfer a private belief. Its recorded source snapshot is developer evidence,
not knowledge automatically granted to a character.

For a known subject, the learner moves toward the teacher's disclosed position,
using their own importance, conviction and saved fractional remainder. The response
is the gap clipped to the existing learned-values per-review cap. The update uses
the same fixed-point equation as personal reconsideration. It cannot overshoot the
teacher; reaching that position clears the remainder.

An unknown subject remains absent until joint acceptance. At that actual encounter,
the prototype introduces it from a provisional midpoint of 5,000 with importance
and conviction 5,000, then applies the bounded update. The transition is marked
`introduced: true`, and the source's `learner_axis` is null. That computational
starting point must **not** be plotted or described as a previous neutral belief.
This is a dated first encounter, not inferred past education or immediate adoption
of the teacher's whole worldview.

Values can continue changing throughout life without a racial/profile tether.
Conversations do not themselves change importance or conviction, grant practical
skills, establish a faction, appoint a ruler or install a policy. Existing six-axis
governance readers use learned positions; new axes can be learned and inspected,
but their additional economic/military decision hooks remain future work.

## Scheduling and accounting

After actual daily welfare and personal reconsideration, the Rust welfare stage
considers local social opportunities. Children get first opportunity, followed by
adults in stable ID order. Candidate IDs come from sparse caregiver/acquaintance
links, not an all-resident pair scan. A separate stable draw selects one feasible
teacher. Full transaction snapshots are built only for the selected pair.

Personal and social learning share the existing review interval (normally seven
days). An actual accepted or refused conversation resets the learner's review date;
being unavailable or losing an action-capacity race does not. At most one social
attempt involves a person in a day, whether as teacher or learner. This prevents
same-day chains where an idea is repeatedly relayed through the same participants.

A brief conversation is **not another economic or research workday**. It does not
consume or create food, materials, coins or productivity, and does not bypass the
existing labor scheduler. Formal teaching, apprenticeships and research will need
their own budgeted jobs. The current prototype assumes a common language; actual
language barriers and literacy are separate prerequisites for future extensions.

The per-day address index is shared across the pass; conversations never move
people, so it remains valid while they run. The activity index stores reciprocal
participant/partner/role/receipt entries. Each pair's latest proof is decoded once
for this index's validation, and durable archive binding still groups lookups by
compressed block. No global trust matrix or community-wide opinion broadcast is
introduced.

## Transactions and saved evidence

`residents::social_learning::propose` returns a snapshot of an actual opportunity.
`commit` rebuilds it from current state. Changed opinions, weights, relationships,
locations, cadence or participation make it stale and leave the world untouched.
A claimed action lease prevents retry/reroll; expected capacity refusals produce
an uncommitted outcome rather than a scheduler failure.

The learner retains the latest review with an optional social source extension.
Its durable `welfare/political_conversation` event includes both decisions, topic
selection weights, disclosed value, prior known/unknown state, stationary venues,
relationship, applied cadence/rate, exact transition and receipt. Refusals are
retained too. The source extension is omitted from old personal-review records, so
existing learned-values exports do not need rewriting merely to load them.

The validator checks role eligibility, deterministic topic/participation choices,
known versus introduced subjects, per-review math, prior/current values and
remainders, reciprocal daily activity, action leases, and the durable source event.
Unsupported orphan policies, forged consent, contradicted venues and altered
history bindings fail validation. Normal full-day execution and saved atomic-job
continuation use the same path.

## Verification and remaining work

`tests/social_learning.rs` covers child/caregiver and adult/acquaintance encounters,
independent refusal, unknown introduction, stale snapshots and retry, absent/dead/
traveling/unlocated people, fractional learning/target convergence, interleaving
with hunger reviews, historical moves/deaths, malformed consent/venues/activity,
and actual automatic full/resumed worlds. CLI boundary tests cover explicit
activation, combined upgrades, false flags, invalid dependencies and source-file
preservation. The full gate also retains legacy source parity and the existing
learned-values cases. Results and commit IDs are recorded on card 420.

A normal seed-42 forest world with 250 founding families (1,000 residents)
ran eight days with both learning options enabled: 740 conversation attempts,
429 jointly accepted conversations and 312 events changing a position. All 1,000
residents remained alive; both final execution validation and a fresh validation
of the persisted export passed. This single unoptimized debug observation took
32.61 seconds end to end and peaked at 362.85 MiB RSS. It is not a release
benchmark or a speedup comparison. Generated evidence stays under
`build/social-learning/`.

The optional [upbringing policy](Upbringing.md) now replaces new children's
declared political positions with unknowns and retains actual first-exposure
receipts. Without that option, this extension preserves the earlier opening
profiles and adds subsequent caregiver/neighbor exposure. Neither is a complete
childhood education model.
Ancestry priors, settlement cultures, targeted attitudes, introductions involving
children, schools, language, paid teaching, report persuasion, salience/conviction
learning, magical research and UI consumer updates remain on the broader roadmap.
No release-speed or full fantasy-completion claim follows from these cases.

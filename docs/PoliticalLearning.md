# Resident-chosen political learning

Rust card **419**, extending the unfinished political-preference work on **371**.
This is the first execution component of the optional learned-values design in
Teros's `docs/FantasySimulation.md`. Full culture lifecycles, ancestry, structured childhood education, persuasion,
magical ability and research remain unfinished. Optional
[declared adult backgrounds](CulturalBackgrounds.md) supply initial cultural values. The optional
[social-learning extension](SocialLearning.md) now supplies actual local
caregiver/acquaintance exposure on top of it.

## Enable it explicitly

New worlds retain `legacy_v1` behavior unless requested otherwise:

```sh
cargo run -- generate --seed=42 --scope=region --biome=forest \
  --width=8 --height=8 --settler-parties=4 --values-model=learned_v2 \
  --output=build/learned-opening.json
cargo run -- advance --input=build/learned-opening.json --days=30 \
  --output=build/learned-month.json
```

Upgrade a separate copy of an existing world at a **completed-day boundary**:

```sh
cargo run -- advance --input=build/old-world.json --days=30 \
  --enable-learned-values --output=build/learned-copy.json
cargo run -- validate --input=build/learned-copy.json
```

The upgrade preserves the current effective six-axis preferences and existing
welfare records. It neither adds historical learning events nor assigns unknown
ancestry/cultural beliefs. Repeated upgrades are idempotent. Partial-day upgrades
are rejected before publication; input files remain unchanged. The option takes
no value, or `=true`; `=false` is rejected rather than silently enabling the feature.
Use `cargo build --release` before selecting a newly built release executable.
The Python UI is unchanged: its legacy preference derivation is not an authoritative
view of opted-in learned values. Inspect the Rust export/API until that consumer
is explicitly adapted.

## State and units

The shared `society.politics.learning` policy has version 2, its actual activation
day, review interval (default 7 days), a per-review movement limit (default 200
hundredths of a point), and the 19-axis registry from the fantasy design.

Each person receives `politics.learned`, version 2, with their conversion/birth day,
last review day, axes and the latest retained review. Every known axis records:

| Field | Unit and role |
|---|---|
| `position` | Integer 0–10,000, displaying a preference from 0–100 |
| `importance` | 0–10,000; zero represents indifference to this subject |
| `conviction` | 0–10,000; higher values reduce receptivity |
| `remainder` | Signed fractional-learning numerator, retained across saves |

Conversion uses the six existing effective political positions, importance 5,000
and conviction 5,000 as declared current settings. The other 13 axes are **unknown**,
not neutral zeroes. Optional [new-world cultural backgrounds](CulturalBackgrounds.md)
now supply explicitly declared adult values across all nineteen subjects; this
conversion itself continues to preserve unknown backgrounds. `residents::learned_values::values` exposes all 19 IDs with null
for unknown positions. Their future initialization requires explicit upbringing or
other evidenced learning, rather than inference from a profile name.

Newborns receive the enabled record through ordinary resident initialization.
Without the optional [upbringing policy](Upbringing.md), their starting six-axis
profile remains the declared profile assignment; parental learned positions are
not copied as genes. Upbringing starts future newborns and new-world opening
minors with unknown values, then retains actual caregiver/acquaintance exposure.
An imported child's existing beliefs are preserved. Formal education remains
separate work.

## Actual decisions and effects

After the existing welfare assessment, a living adult with a due review can
consider a personally observed **current-day incomplete meal**. The observation
must retain its actual received fraction, score, residence and cause. A missing
sample is not starvation evidence. A person who moved after the meal can still
consider it; the meal's location is not overwritten with their new residence.

Only the shared profile's existing `food_response` mappings propose changes.
No ownership/government preference is invented from hunger when a profile has no
such mapping. The person's `weights.reconsider` (default 100) competes with their
ordinary `weights.wait`. Zero prevents acceptance. Both weights are bounded integer
inputs; the stable draw uses the world seed, resident/action identity and review
day in a separate random stream. Retry cannot obtain a different choice.

A reconsideration reserves a graph action receipt, enters the bounded named
resident-decision roster, and records the actor, affected community, accepted/refused
choice, full observation and changes. It is a brief private reflection, **not** a
research workday or an additional economic labor allocation. It cannot feed people,
create resources, erase grievances, assign blame, install rulers or spawn rebellion.
Capacity refusal leaves the review due for a later attempt. An accepted or declined
actual review begins the next review interval.

For an accepted response, the numerical update is:

```text
receptivity = 10,000 - floor(conviction * 95 / 100)
numerator = response_in_hundredths * importance * receptivity + prior_remainder
change = clamp(truncate_toward_zero(numerator / 100,000,000), -cap, cap)
next_position = clamp(position + change, 0, 10,000)
next_remainder = numerator modulo 100,000,000
```

At a position endpoint the remainder is cleared, so pressure against a bound cannot
accumulate a hidden debt that prevents a later reversal. Maximum conviction still
allows 5% receptivity. Small updates accumulate instead of disappearing through
rounding. Zero importance remains genuine indifference; this component does not
secretly change importance or conviction.

There is **no cumulative ±20 tether** to the starting profile. Once enabled,
legacy `experience`, overrides and belief-review dates stay as conversion-era data;
`politics::preferences` derives the current six governance positions from learned
positions. Organization program fit, ideology affinities and government callers
therefore use the actual updated positions. Optional
[value salience](ValueSalience.md) also weights program fit and affinities by
importance, retaining the previous scoring when its policy is absent. Six-axis
political programs retain
existing shape/compatibility; unknown new axes do not become extra voting criteria.

## Persistence and validation

Every review is a durable `welfare/political_reconsideration` event, including
refused reviews. Its full decision proof survives the rolling 2,048-event log.
The person retains the latest proof, observed input, previous review date,
rate/interval policy used, exact before/after axes and receipt ID.

Validation checks dates, adult eligibility, field types/ranges, axis IDs, policy
version, deterministic choice outcome, evidence scores, per-review update math,
latest positions/remainders, action lease and durable archive binding. The archive
index groups requests by block so a needed 64-event block is decoded once, rather
than once per resident. Editing the future rate or conviction does not rewrite the
captured policy or inputs to a past review.

Ordinary full-day and resumed atomic-job execution share the same welfare stage.
Partially completed older days retain their saved policy; features are never
injected into their middle. Feature-off exports and seeded source comparisons
retain their original state/history and random draws.

## Verification and remaining scope

Focused cases are in `tests/learned_values.rs`; CLI publication/upgrade checks are
in `tests/cli_boundary.rs`. They exercise both preference endpoints, movement
beyond the old lifetime cap, fractional accumulation through JSON, refusal,
missing evidence, minors/dead residents, resource/labor preservation, organization
fit, forged receipts/axes, durable proof after diagnostic-log eviction, actual
births, and a short-supply full/resumed world with accepted actor-led reviews.
The integrated gate also retains the source-backed legacy month/year/campaign
and checkpoint cases. Test results and commit IDs are recorded on card 419.

Still required by the broader simulation design: known-report persuasion,
importance/conviction learning, broader childhood/cultural exposure beyond local
conversations, ancestry
priors and targeted attitudes, broader welfare/legitimacy evidence, shared study
and research jobs, new-axis policy use, UI consumers and measured large-population
learning workloads. No full fantasy implementation or new throughput claim is
made by this component.

# Childhood beliefs from actual encounters

Rust card **422**, extending the unfinished political-preference work on **371**.
The optional upbringing model separates a child's acquired ideological positions
from inherited biology and declared opening adult backgrounds. It supplies unknown
starting beliefs and evidenced informal exposure, not a complete school system.

## Start a world or upgrade a copy

```sh
cargo run -- generate --seed=42 --scope=region --biome=forest \
  --width=32 --height=16 --settler-parties=16 --values-model=learned_v2 \
  --enable-upbringing --output=build/childhood-opening.json
cargo run -- advance --input=build/childhood-opening.json --days=30 \
  --output=build/childhood-month.json
cargo run -- validate --input=build/childhood-month.json
```

`--enable-upbringing` requires learned values and enables the existing
[social-learning](SocialLearning.md) and [value-salience](ValueSalience.md) policies.
These dependencies preserve actual local encounters and correct unknown-value
scoring. Passing `=true` is equivalent; passing `=false` is rejected. No feature is
silently disabled or converted back to legacy behavior.

For an existing completed-day world, preserve the original input:

```sh
cargo run -- advance --input=build/old-world.json --days=30 \
  --enable-learned-values --enable-upbringing --output=build/upbringing-copy.json
```

Imported residents, including existing children, keep their current beliefs. The
upgrade does not invent or erase their childhood. Future newborns enter the model.
Repeated activation is idempotent, and partial-day activation fails before output
publication. Without the option, the earlier declared-profile birth behavior and
source-backed continuation remain unchanged.

New generation additionally declares starting minors (under 16 years) to have no
known ideological positions. Starting adults retain their explicit six-axis
backgrounds, or optional [declared cultures](CulturalBackgrounds.md) supply varied
nineteen-axis adult backgrounds. This is a new-world initial condition, not a fabricated lesson history.
The opening declaration is permitted only at day zero without historical events;
it cannot erase an earlier review. New-world execution still creates two adults
and two children per ordinary four-person founding family.

## What a child knows

An enrolled child starts with an empty `politics.learned.axes` map. Every missing
subject is unknown, including all six governance subjects. The 19-axis values API
returns null for unknown positions; `politics::preferences` also returns null for
missing governance positions. Unknown is neither zero-valued opposition nor a
previously held neutral belief.

Parents still provide biological sex/allele inheritance and recorded parentage
through the existing reproduction system. Their ideological positions are not
copied as genes. Existing profile fields remain available as compatibility and
need/interpretation settings; they are not an authoritative fallback for an
enrolled child's missing positions. Python's older profile-based display has not
been adapted; inspect Rust values until that consumer is updated separately.

Actual living, stationary caregivers or known co-present acquaintances can transmit
a topic through the existing social model: learners age 5+, teachers age 16+, an
importance-weighted known topic and independent participation choices. Both must
accept. A refusal introduces nothing. The first accepted encounter marks the topic
as introduced and applies the bounded fixed-point update from its declared
provisional computational midpoint. That midpoint is not a historical prior belief.

Known subjects can subsequently change throughout life. Becoming 16 does not
magically fill unknown subjects. A person without teachers can remain uncertain;
actual contacts, migration and later encounters determine future opportunities.
The first receipt remains unchanged when the subject is discussed again.

## Decisions with incomplete beliefs

Program fit compares only known, important subjects. No comparable priority gives
neutral fit 50. Captured scoring inputs retain explicit nulls for unknown axes;
later learning does not rewrite earlier decisions.

A new self-authored movement program or institutional proposal must contain all
six explicit governance positions required by the existing program format. An
incomplete vector cannot become a platform through null-to-zero conversion.
This does not exclude the resident from ordinary work, household life, evaluating
an existing program or eligible civic participation. Richer issue-specific program
authoring and abstention options remain future institutional work.

A hungry adult's private reconsideration changes only already-known mapped subjects.
When none of its authored response subjects is known, no empty review is recorded
and the shared learning interval remains due. Hunger cannot invent a new ideological
position or indefinitely prevent a first social exposure through empty reviews.

## Permanent first-exposure evidence

The saved shared `society.politics.upbringing` policy records version 1 and its actual
activation day. Each enrolled person has `politics.upbringing` with version,
enrollment/birth days, declared origin (`birth` or `declared_opening_child`) and a
sparse `introductions` map. Each known axis has exactly one first day/receipt entry.
The record remains after childhood and after later reviews replace `latest_review`.

Validation rejects orphan/malformed policies, missing dependencies, invalid birth
or opening dates, missing childhood records for later births, known axes without
first receipts, unknown axes with alleged receipts and unsupported origins.
The durable archive must contain the matching actual jointly accepted conversation:
correct learner/topic/day, previously unknown subject, named source and choices,
valid relationship/venues and exact first-transition math. First encounters are
resolved through the archive index, decoding each needed block once across the
first-exposure requests. Diagnostic-log eviction and later reviews do not discard
the causal record.

## Validation and remaining scope

`tests/upbringing.rs` covers imported-child preservation, dependency activation,
new opening minors, actual births with parentage, independent refusal, stable first
receipts, all six actual first encounters before a complete program, old receipts
through compression/JSON/diagnostic eviction, malformed enrollment/bindings,
unknown-program guards, empty hunger-review prevention and automatic full/resumed
atomic-job equivalence. CLI boundary checks cover explicit activation, invalid
flags/dependencies, rejected partial upgrades and input preservation. Results and
commit evidence are recorded on card 422.

A normal seed-42 forest world (128×64, 250 founding families) opened with exactly
1,000 residents and 500 enrolled children, all with empty ideological positions.
After eight days, 289 children had an actual first-exposure receipt and all 1,000
residents were living. Final execution and fresh persisted-file validation passed.
No participation weights were forced for this observation. Generated evidence is
under `build/upbringing/` and `build/upbringing-results.json`; it is not a release
performance benchmark or long-run demographic acceptance.

Informal conversations retain their existing brief-social-action accounting; they
are not a second economic/research workday. Paid schooling, apprenticeships and
formal teaching still need actual teacher-time budgets and institutional jobs.
This policy assigns no race/culture prior, literacy/language system, magical study,
new school building or fully modeled childhood here. Broader culture generation,
practical education, additional political evidence and magic remain unfinished.

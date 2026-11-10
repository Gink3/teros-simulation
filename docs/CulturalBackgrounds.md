# Declared cultural backgrounds and open-ended values

Rust card **423**, extending the unfinished political/cultural work on **371**.
Optional opening cultures give founding adults varied positions, importance and
conviction across all nineteen learned-value subjects. This lets actual caregivers
transmit knowledge, peace, stewardship and the other newer subjects to children.
The declaration supplies initial conditions, not invented past decisions or lessons.

## Generate a world

```sh
cargo run -- generate --seed=42 --scope=region --biome=forest \
  --width=32 --height=16 --settler-parties=16 --values-model=learned_v2 \
  --cultures=frontier_v1 --output=build/cultural-opening.json
cargo run -- advance --input=build/cultural-opening.json --days=30 \
  --output=build/cultural-month.json
cargo run -- validate --input=build/cultural-month.json
```

Culture generation requires `learned_v2` and activates [upbringing](Upbringing.md),
including local social learning and importance-weighted political evaluation.
Founding adults receive declared backgrounds; opening minors and future newborns
remain unknown until actual encounters. An adult's culture is not copied into a
newborn's genes or mature opinions.

Culture options belong to **new generation only**. `advance` rejects them; imported
worlds do not receive fabricated cultural histories. The core declaration API
requires a completed day-zero world without historical events or prior learning.
Reapplying the identical declaration is idempotent and does not reset edited current
values. Replacing its definitions silently is rejected. Worlds without the option
retain their earlier opening values and seeded source behavior.

## Author the definitions

The builtin catalog is [data/cultures/frontier_v1.json](../data/cultures/frontier_v1.json).
It is embedded in the executable. Supply an edited copy without recompiling:

```sh
cargo run -- generate --seed=42 --scope=region --biome=forest \
  --width=32 --height=16 --settler-parties=16 --values-model=learned_v2 \
  --culture-definitions=build/my-cultures.json --output=build/authored-opening.json
```

Choose either `--cultures=frontier_v1` or `--culture-definitions=FILE`. Unknown catalogs,
invalid definitions, missing files and incompatible options fail before publication.
The input catalog is read as data. Its file path is not required to load the world.

Definition version 1 contains:

| Field | Meaning |
|---|---|
| `id` | Stable ASCII catalog ID, up to 128 bytes |
| `axes` | The exact ordered nineteen-axis learned-value registry |
| `blend` | Household/origin/individual weights; nonnegative integers summing to 10,000 |
| `defaults` | Separate position, importance and conviction distributions |
| `profiles` | Named weighted culture profiles with sparse per-field axis-center overrides |

Centers and spreads use fixed-point 0–10,000 units, representing displayed 0–100.
Each default distribution has `center`, `spread` and `uniform_bps`. An unlisted
profile center uses the corresponding distribution default. Profile weights are
0–10,000; zero disables selection, and at least one profile must have positive
weight. Current format bounds allow up to 64 profiles. Unsupported fields, versions,
axis IDs, fractional numbers, invalid ranges and invalid blends fail validation.

The builtin examples are **River leagues**, **Woodland commons**, **Hearth clans**
and **Archive circles**. Their centers emphasize different subjects without choosing
an exclusive ideology, faction or government. These are human-compatible origin
cultures. They do not assign a biological ancestry, magic, professions, prejudice
against a specific group, resource ownership or a building plan.

## Sampling and shared background

The builtin distributions use 80% broad triangular draws and 20% full-range uniform
draws. A triangular draw averages two independent inclusive uniform samples, offsets
around the specified center/spread and clamps to 0–10,000. The uniform branch can
sample the full range even when a center is at an endpoint. All definitions must
retain a nonzero full-range share.

For each adult, subject and field, the initializer samples three components:

1. A shared household background, keyed by the actual declared household ID.
2. A shared origin background, keyed by the household's recorded arrival cohort.
3. Individual variation, keyed by the resident ID and using the field's defaults.

Where there is no household, the resident's ID is used for the individual household
background. Where there is no arrival cohort, the declared origin ID is used, with
the resident ID as the final fallback. These are labeled opening assumptions, not
claims about an unrecorded birthplace or earlier settlement.

Each household/cohort selects a profile using its authored selection weights. The
builtin blend is **45% household, 40% origin and 15% individual**. The same blend is
applied separately to position, importance and conviction, with independent stable
random streams for every field, subject and layer. Household/cohort correlation is
intentional; members still have individual variation. Fixed-point arithmetic is
retained until the initial field value is formed; learning starts with zero residual.
No random decision counters or resource stocks are consumed by this declaration.

Ancestry is deliberately absent from this blend. The design's future ancestry-prior
component needs explicit peoples/biology support; it is not inferred from a culture
name. These weights describe opening adults only, not recurring adjustments or the
formula for a child's later education.

## Persistence and later life

`society.politics.cultures` retains its version, declaration day, full definitions,
SHA-256 of normalized typed definitions and the declared adult roster. Each adult's
`politics.cultural_background` retains its household/origin keys and selected profiles.
Validation checks the catalog, hash, roster, age, profile selection and references.
Declared adults retain all nineteen known subjects. Unknown childhood subjects still
need the first-exposure receipts required by upbringing.

Current values live in the ordinary learned-value record. The cultural initializer
never runs during daily advancement. Moving, teaching, reconsidering or changing
importance/conviction does not reapply the origin culture or add a cultural tether.
`cultures::declared_values` reconstructs the historical initial declaration for
inspection without writing today's values. Saved definitions remain authoritative
even if the repository catalog changes later.

The six existing governance axes continue to drive their existing political readers.
All nineteen subjects can be transmitted by actual accepted conversations; new
subjects are not automatically new voting criteria. No faction, ruler, rebellion,
magician, spell, academy or resource appears merely because a center favors it.

## Verification and remaining scope

`tests/cultures.rs` covers deterministic declarations, all nineteen fields, independent
variation and weighted layers, full-range support, disabled profile weights, resource/
counter/child preservation, malformed data, frozen hashes, idempotence without reset,
later migration, actual births and automatic new-subject exposure with exact saved-job
continuation. CLI checks cover builtin/file catalogs, transactional rejection,
standalone validation after deleting the source catalog and generation-only options.
Integrated testing retains the earlier source-backed continuation fixtures. Results
and commit evidence are recorded on card 423.

A normal seed-42 forest world (128×64, 250 founding families) opened with 500
nineteen-subject adults and 500 unknown-valued children, using all four household
profiles. At day eight all 1,000 residents were living. Children had 289 actual
first-exposure receipts; 204 concerned the thirteen newer subjects, with all
thirteen represented. No participation weights were forced. Final execution and
fresh persisted-file validation passed. Evidence is under `build/cultures/` and
`build/cultures-results.json`; this is not a release performance benchmark or a
long-run demographic acceptance claim.

This is not a complete culture lifecycle. Dynamic affiliations, language, practical
education, formal teacher-time jobs, institutional culture, targeted attitudes,
ancestry priors/biology and magic remain unfinished. Python/Godot consumers are
unchanged; their older profile display is not authoritative for these opted-in values.

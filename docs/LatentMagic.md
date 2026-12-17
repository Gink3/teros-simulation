# Ambient magic, rare practitioners and inherited potential

New CLI and Observatory `living_v3` regions use `low_magic` by default.
`--magic=off` disables resident gifts, leaving ambient material properties intact.
Other models default to no gifts. Advancing a save preserves its existing policy.

## Regional work and discovery

Weekly industry surveys use the seed, site and biome to locate sources from
`data/industries.json`. Raw goods worth seven coins or more carry a small
ambient multiplier (1.03–1.11) and occur in smaller deposits. One in five
ordinary sources also carries this effect. Crafting passes affinity down the
production chain and adjusts quality alongside maker skill, tools and workshop level.

Mining, digging and quarrying deplete reserves permanently. A third of uncommon
mineral sources require discovery through ordinary surveying or prospecting.
Logging recovers annually, farming and beekeeping quarterly, and foraging every
eight weeks. Milk needs fed goats that gave birth within 60 days. Wool needs fed
sheep. Game enters stock only through successful wildlife hunts. Perishable
stock spoils after 28 days, using the oldest date for blended batches.

At most one artisan per operating settlement may pursue magic every third week,
using the normal labor claim and food gate. Candidates must be adults with
potential at least 71 (0.5% of founders under built-in rules). Three lessons
awaken prospecting and cultivation. Further study adds preservation, reinforcement
and inscription. A manuscript accelerates initial study. Casts reveal a deposit,
restore up to two units of plant supply, protect a batch for 42 days, repair
a worn household item or turn paper and ink into a manuscript. Affinity favors
matching schools and reduces cost from seven to five. Reserve recovers one unit
per three days between practice actions. Only this industrial subset runs autonomously.

## Save and projection contract

`society.people[id].practice` holds lessons, known spells, last practice day,
reserve, throughput and casts. `industry[site].lore` projects as `industry.lore`
with density, known_spells, up to 24 recent traces, up to 12 opportunity leads,
and sites keyed by unprefixed material ID. Each node holds method, hidden,
remaining, capacity, affinity and cumulative player quantity taken. An old
checkpoint can preview sources before its next weekly survey.

For one campaign on a branch, `advance --player-save=FILE` accepts
`floor.rendering.prospect_history[material] = day` and
`floor.rendering.resource_harvest[material] = {day, quantity}` on the active
or suspended construction map. Use the exported checkpoint day. New claims must
match world, seed and inhabited site, and fit available reserves. The quantity is
cumulative. Acknowledged withdrawals can be replayed safely. Receipts are
validated together with pack kills and textile deliveries before mutating the world.
A commission lead names the buyer household. Leads do not reserve resources.

## Generate a world

```sh
cargo run -- generate --seed=42 --landscape=living_v3 --scope=region --biome=forest \
  --width=32 --height=16 --settler-parties=16 --magic=low_magic \
  --output=build/magical-opening.json
cargo run -- advance --input=build/magical-opening.json --days=30 \
  --output=build/magical-month.json
cargo run -- validate --input=build/magical-month.json
```

Magic is independent of learned values and culture. To combine them, add
`--values-model=learned_v2 --cultures=frontier_v1` to generation. With resident magic disabled, no trait records or new random streams are created, and existing native
source outcomes remain unchanged. Existing physical genes are not extended or
reinterpreted as magical potential.

The builtin rules are [data/magic/low_magic_v1.json](../data/magic/low_magic_v1.json).
Supply an edited definition file with `--magic-rules=FILE` instead of `--magic`.
The version, rules and SHA-256 of normalized typed rules are saved in the world;
the external source file is not needed afterward. Invalid definitions, unknown
profiles, conflicting options and failed generation preserve existing output files.

Magic options belong to new generation only. `advance` rejects them. The declaration
API requires a completed day-zero world with parent-backed reproduction and no
historical events. Identical initialization is idempotent; changing the frozen
rules or rerolling an existing magical birth is rejected. Imported worlds are not
retroactively assigned gifts or fabricated magical histories.

## Founder distribution and latent status

The builtin independent founder distribution is:

| Nominal share | Potential | Meaning |
|---|---:|---|
| 88% | 0 | No innate gift |
| 8% | 1–35 | Minor gift |
| 3.5% | 36–70 | Substantial gift |
| 0.5% | 71–100 | Exceptional gift |

These are probabilities, not a quota or a trained-caster census. Small worlds may
contain no gifted people. Independently initialized opening adults use the table;
opening children use their actual available biological parent records. A parent
must be at least eighteen years older. Missing parent identities remain explicit
unknown inputs; caregivers are not silently treated as biological parents.

All records start unawakened. `latent` means potential is greater than zero, not
that a person knows about it. `magic::capacity` is a developer-facing query returning
`can_cast: false`, zero reserve/throughput and no known spells until training completes. Zero potential does
not forbid future theory scholarship or externally powered equipment; those action
systems are not implemented by this component.

Potential and affinities are hidden world truth. No resident knowledge, rumor,
relationship, occupational role or public discovery is created by initialization.
This is distinct from a future witnessed test or named awakening attempt.

## Parent-backed inheritance

Actual offspring retain their original biological parentage, alleles and inherited
physical traits. A separate version-1 magic trait records the parent potential
snapshots, configured probability, selection draw and outcome.

| Known gifted parents | Builtin gift probability |
|---:|---:|
| 0 | 12% |
| 1 | 22% |
| 2 | 37% |

Unknown potential contributes no known gifted parent; its uncertainty is retained.
Prevalence can change over generations rather than being reset to twelve percent.
A failed gift draw creates potential zero and performs no gifted-only mutation.

For a gifted child:

1. Draw fresh potential from the gifted portion of the configured bands, conditional
   on a gift; this cannot produce zero.
2. If known gifted parents exist, blend 70% of their mean potential with 30% fresh
   potential. Preserve half-point parent means until the final integer division.
   Otherwise use fresh potential directly.
3. Add independent variation from −10 through +10 and clamp to 1–100.
4. With the configured 1% mutation probability, replace that result with another
   independently drawn gifted potential. Store both the pre-mutation and replacement
   values. This is separate from the existing kinship-sensitive physical mutation rules.

Founding children's results are labeled declared opening conditions, without invented
old birth events. Actual newborn records are included in their named parent-consented
birth event, then bound to its durable receipt. Later diagnostic eviction, compression
and JSON reload do not discard this provenance. Their potential is not rerolled when
parents move, die or a simulation resumes. Ordinary parent potential is immutable;
exceptional transformations require a future explicit versioned action model.

## School affinities and authored rules

Every person has independent affinities for **Ember, Tide, Gale, Stone, Verdance,
Vital, Veil and Aether**, using stable lowercase IDs. Builtin values range from
5,000 to 15,000 (50–150% future learning efficiency). Affinity is not school knowledge,
a specialization, a rank cap, ideology or a separate mana pool. No school is excluded
because of ancestry, potential or culture.

Rule version 1 validates bands, weights, probability/variation/blend ranges, positive
affinity bounds and the exact eight-school registry. Band weights total 10,000; bands
are either entirely ungifted or entirely gifted. The baseline inheritance probability
must equal the founder table's gifted share, and a gifted conditional distribution
must exist. Unknown fields, fractional rules and unsupported versions fail explicitly.
Future awakened/energy fields cannot be inserted into these latent-only records and
silently accepted as working magic.

Sampling uses separate identity-based magic streams. It consumes no resident decision
counter, workday, food, energy or material. A natural inherited possibility does not
create a deliberate action; conception and delivery remain driven by the existing
actual parent choices and finite survival/housing gates.

## Validation and remaining work

Validation recomputes potential, parent inputs, probability, variation, mutation and
all affinities from frozen rules. It rejects missing/orphan traits, altered outcomes,
unsupported awakened states and invalid birth bindings. Actual birth receipts must
contain the same child trait and accepted named parental family decisions. Required
archive blocks are decoded once per group of birth-proof requests.

`tests/magic.rs` covers optionality, material/counter/gene/belief preservation,
nonquota founder gifts, independent affinities, known and unknown parents, forced
probability/mutation edges, deterministic proofs, actual parent-consented births,
archive eviction/tampering, aggregate-birth rejection and full/saved-job execution.
The full scheduler case retains modern catchment scarcity refusal and exercises
actual births through the legacy-food compatibility mode; it does not override
needs checks to force a pregnancy. CLI tests cover builtin/file rules, independence
from political features, source-file removal and rejected retroactive options.

Those established-world tests also exposed separate fixes: card **425** clears a
completed no-commerce caravan cursor; card **427** retains full structured decision
references in history while preserving free-text bounds. Card **426** adds [physical established catchments](EstablishedCatchments.md)
with explicit migration, while the low-level legacy test case retains its original
scarcity behavior.

A normal seed-42 forest world (128×64, 250 families) combined declared cultures
with low magic: 67 of 500 adults and 76 of 500 children had innate potential (143
total). All eight affinities were present for every resident. At day eight all
1,000 residents were living, potential/affinities were unchanged, and final plus
fresh persisted-file validation passed. Removing only the optional magic records
made geography, graph, society, wildlife and history exactly equal to the earlier
magic-off run on the same world. This is a single scenario's independence check,
not a release benchmark or long-run demographic acceptance. Evidence is under
`build/magic/` and `build/magic-results.json`.

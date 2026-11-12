# Resident-led neighborhood friction

`neighbors_v1` adds optional cross-settlement decisions to the Rust executor.
New CLI worlds enable it; library generation and imported JSON retain their old
behavior until explicitly enabled. The workbench enables it on an imported
working copy before the next run. It never rewrites past history or initial people.

```sh
target/release/teros-simulation generate --seed=42 --scope=region \
  --width=8 --height=8 --biome=forest --social-friction=neighbors_v1 \
  --output=build/opening.json
target/release/teros-simulation advance --input=build/old-world.json \
  --days=100 --enable-social-friction --output=build/continued.json
```

Use `--social-friction=legacy` for explicit generation compatibility. Enabling an
import requires a completed-day boundary; false-valued flags are rejected. The
capabilities protocol is `social_friction: 1`.

## Decisions and coexistence

Every 30 days, neighboring settlements within two Manhattan atlas sectors can be
reviewed by an available named adult. Spatial adjacency finds possible neighbors;
a personal report at most 30 days old must establish actual occupation before
any decision is offered. A remote stock change does not become instant knowledge.
Reports retain their observer, holder and date. Selection uses stable seeded
weighted draws and the person's persisted decision counter.

Known co-arriving households, shared reported faction control, and acquainted
close kin normally coexist. Kin checks require a recorded contact or caregiver
relationship with the report's observer; there is no search of hidden remote
relatives. Different reported faction control is a source of rivalry. Characters
can override the default disposition, so relatedness is not an unconditional peace
or violence rule.

Options are coexistence, confrontation, and proposing a household relocation into
an adjacent, reported adequate host. Local food/housing pressure increases the
confrontation weight; optional learned force/peace values also affect it. Explicit
per-person weights are `neighbor_coexist`, `neighbor_confront`, `neighbor_migrate`,
`neighbor_attack`, `neighbor_defend`, `neighbor_withdraw`, `neighbor_travel`, and
`neighbor_wait` (0–1,000,000). Zero means unwilling; no weighted option means no
choice. Default fallbacks use the existing wait, raid, migration and travel weights.

Confrontation increases a pair's tension by 20; coexistence or a relocation offer
reduces it by 10. Only actual decisions change tension. Its maximum is 100 and the
initial escalation threshold is 60. Defaults are saved in `society.neighborhoods.rules`.
Changing a rule affects later choices, not recorded encounters.

## Voluntary consolidation

A migration choice creates a dated 60-day opportunity, not an eviction. The
household's ordinary seven-day residence review must still obtain all adults'
agreement, reserve packing labor, retain dependents' care, and withdraw only its
own tools plus a finite food allowance. The family travels to the known host.
Hosts must independently admit it; actual housing, food, and sustained carrying
capacity still apply. A report of spare beds alone does not promise admission.
Stable target ordering prevents equivalent healthy settlements swapping homes.
Other households, ownership, buildings and food are not teleported or deleted.

## Finite confrontation

At the tension threshold a named adult can volunteer for a small, unarmed border
expedition. It requires a public open road route (at most 32 nodes), a supply for
the quoted round trip plus four days, and at least four days of food left for the
remaining residents. The volunteer cannot take more than a personal per-capita
food share. Another adult must remain, including an actual guardian when the
volunteer's household has children; pregnant volunteers remain home.

A `border_party` contains the actual person, not a newly invented population.
Daily travel choices reserve that person's labor and consume quoted metric travel
time. Meals and spoilage debit the party's finite cargo. Closed roads prevent the
next leg; an outbound party attempts a real return route.

At the target, the visitor chooses attack or withdrawal. An available adult can
independently defend or withdraw. An armed, supplied militia guard causes the
unarmed attacker to retreat. Actual fighting reuses the existing named clash
resolver, with 5% casualty draws per participating side by default. A victory or
an evaded opponent can transfer at most three real food units; no food is minted.
Survivors physically return and deliver only their remaining cargo. Insufficient
supplies and delays can cause starvation. Groups cannot receive a second meal,
grow, claim ruins or displace settlements through the generic group-life rules.

Named choice, departure, encounter, daily state and return receipts are durable.
Validation binds the current ledger and deployment/encounter evidence to those
receipts and replays seeded encounter results. JSON saves at scheduler boundaries
retain the same counters, routes, meals, choices and outcomes. Recent detail keeps
64 closed empty parties; durable history, people and food are retained.

## Current limits

This is a first neighborhood model, not territorial war or a full diplomatic
system. It does not automatically conquer or delete towns, order whole families
into combat, grant authority over other residents, or guarantee consolidation.
Public road knowledge is an explicit abstraction. Stranded parties can wait and
starve; adaptive foraging/refuge search is not implemented for them. There is no
computed shared catchment-overlap dispute or negotiated peace treaty yet. Local
scarcity, reported political ties, kin and actual neighborhood contact drive the
present model. Sparse or distant settlements may have no current contact at all.

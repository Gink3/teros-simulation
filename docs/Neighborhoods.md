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

## Retirement ownership and long-run regression

Generic capacity cleanup must not remove a `border_party` row independently of
its retained expedition record. Scouts, migrants, caravans and bandit scouts share
a generic selector that creates 64-group headroom from empty, dissolved groups
confirmed in the latest census. Border expeditions own their graph rows: after
closing their resident duties and finite cargo, their bounded detail-window
cleanup removes both the expedition record and graph row together.

The corrected selector excludes border-party rows, while retaining the ordinary
ordering, prior-census requirement, stock checks and complete headroom requirement.
Insufficient ordinary candidates leave cleanup unavailable. Missing active or
retained terminal border rows, orphan graph rows and mismatched provisions still
fail validation. This is a Rust lifecycle correction, not a relaxation of census
or receipt validation, and does not reconstruct rows in invalid older snapshots.

The fresh10000-resident annual attempt on source `dd922d...` reached day180 but
failed before publishing its checkpoint with `Border party lost its live graph row`.
Its day150 checkpoint remained valid. A subsequent current-engine reproduction
(source `f7cd75e...`) from that checkpoint first observed the loss at the day161
boundary: Sela Larkdale (`person/founder/1670/1`), `border-party/1`, had already
returned on day138 with zero supplies. The subsequent trace locates atomic job5081 on day161, stage11
`scout_dispatch`:494 opening groups plus89 accepted scout departures trigger
two64-row cleanups, ending with455 groups. The128 removed original IDs exactly
match the eligible ordering from the validated day160 prefix; the border row
is ranked13th. This identifies the first cleanup at the19th accepted departure
(Iona Hazelborne 2) by inference from the saved ordering and recorded counts,
not an explicit retirement list in the old receipt. Corrected annual acceptance
remains tracked on card 445.

`tests/group_retirement_ownership.rs` covers selector ownership/order, insufficient
ordinary candidates and prior-census confirmation. A checked native32-resident
fixture retains actual completed trips, people, cargo and named receipts. Its
terminal row is projected into explicitly controlled selector-capacity pressure;
applying the selected IDs preserves the complete real world and its proof.
Those filler identities are unit-test inputs, not simulated residents or a claimed
full512-group generated world. Corruption cases still reject missing active/closed
rows, altered supplies and an orphaned row.

```sh
python3 tools/regenerate_border_retirement_fixture.py
cargo test --test group_retirement_ownership
```

The fixture retains its authored day60 opening and the actual native day72 result,
plus executable/source/input provenance. Regeneration advances that opening with
the native executor; it does not alter source rules or create proof records by
hand. The small fixture stays below capacity and does not establish the full
10000-resident year. Diagnostic states remain explicitly labelled under ignored
`build/border-party-year/` and are not successful world publications.

The integrated gate passes 317 tests across 54 targets (0 failures/ignored)
in 307.943s; release compilation completes in 276.094s. The four ownership
regressions pass in1.48s; the two isolated guard cases failed before the fix.
The returned-trip fixture regenerates to the same complete native world.

Matched release continuation from the actual validated day160 file: the old
executable fails with the same invariant after 87.009s, without publishing
an invalid export; the corrected executable completes day161 in 90.676s,
including setup, full validation, publication and teardown. Peak RSS is
4721168/4721036KiB. This is a failed/successful correctness comparison,
not a speed ratio. The corrected export retains 10000 identities with
9999 living residents; input bytes remain unchanged.

Independent comparison of the original invalid daily-boundary diagnostic with
the corrected day161 export finds all core fields semantically equal except
history, separately audited group rows, and the explicitly refreshed export date.
Every retained group row is unchanged. The only added row is the original closed
`border-party/1`; the only removed row is an empty dissolved
`scout/settlement/107/30/126`. Both have population0 and supplies0. This establishes
preserved residents and finite ledgers, not full-history/export parity: the census
and replay must reflect the corrected group membership. Unaffected1000-resident
and authored32-resident release controls retain identical complete saved bytes.

Corrected execution source fingerprint:
`48f6c8e6ca12582d45109ef87d5a968ef24210b64a4b1c2626d16ee83693a973`; executable SHA256:
`e9979f682484b834f3ad2a26cb62fc0bf3273b5d9c11b45342aaa2ce07ab5d0c`. Exact job/prefix evidence, commands, phase profiles,
source/input/build hashes and explicitly invalid diagnostics are retained under
ignored `build/border-party-year/`. The corrected day161 case does not establish
a completed day180 continuation or a fresh365-day run; card 445 remains In Progress
until its longer acceptance is verified. Broad 375/435 also remain open.


The [border-party lifecycle acceptance audit](BorderPartyAcceptance.md) reconciles
the original long-run failure with the ownership fix, qualified release comparison
and subsequently completed fresh10,000-resident year. It preserves the explicit
inference and native/ordinary reference limits.

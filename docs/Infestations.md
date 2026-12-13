# Fairy-tale infestations

New `living_v3` worlds create packs during generation. At a completed day
in an older `living_v3` world, add `--enable-infestations` to an advance
command. The opening populations start on the saved date. Repeating this
option keeps the existing packs, including extinct ones.

The [species table](../data/infestations.json) controls habitat, initial
pack sizes, hunger, birth intervals, splitting thresholds and item drops.

| Species | Habitat | Opening size | Well-fed days per birth | Drop chance |
| --- | --- | ---: | ---: | --- |
| Giant spider | Forests and wetlands | 3–22 | 240 | 15% spider silk |
| Troll | Hills, mountains and tundra | 2–10 | 480 | 10% troll amber |
| Wisp | Wetlands, rainforest and dense woods | 2–16 | 365 | 8% wisp heart |

Each species begins in up to twelve distinct suitable sectors. All packs
debit the same finite wild food that wildlife and gathering crews use.
The food budget abstracts diet. An unmet ration restarts breeding progress.
Repeated shortfalls kill individuals. A pair or larger group can add
one individual per uninterrupted breeding interval. On 90-day boundaries,
a sufficiently large fed pack can send a third of its members into a suitable
adjacent sector. The source loses those members. The new pack first eats
on the next day. Dead packs keep their IDs and original sectors reserved.
The registry holds at most 96 packs including those that died out.

## Hunting

Inspect `infestations.packs` in a checkpoint for IDs. A physical export
shows the packs assigned to the nearest inhabited settlement within one
cardinal step, breaking ties by settlement ID. Every 30 days each such
settlement can send one eligible resident on a hunt. Use a pack ID to
request a specific hunt instead of that day's patrols.

```sh
target/release/teros-simulation advance --input=build/world.json \
  --days=1 --hunt-pack=pack/giant_spider/0 --output=build/after.json
```

A requested hunt requires a completed day and a nearby settlement.
If the resident declines or no worker is available the command fails
without writing an output. A successful hunt uses one worker-day and
removes one member. The history records the hunter and the target.
The last 256 rare drops are retained with stable IDs. A pack cannot
produce the same drop twice. If the last member of a species dies,
`infestations.extinct` retains its species ID and it cannot regenerate.
An exported expedition is a frozen snapshot. Use the simulator to change
the regional population.

Arid and highland settlements also have a deterministic 7% chance per
eligible item of exporting ember opal and storm quartz respectively.
The stable IDs in `rare_finds` survive repeated exports.

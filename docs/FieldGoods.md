# Field goods and expedition supplies

`data/field_goods.json` is mirrored from Teros. Its 581 records join the original 227 guild goods and seven expedition supplies in the production planner. Use unprefixed IDs in the simulator. The tactical registry adds `guild:` at the boundary. Compare the JSON files after adding new designs.

| Source | Simulator behavior |
|---|---|
| 89 field resources | Survey matching biomes. Rare field goods occur at a deterministic subset of suitable sites. Quarry and mining reserves deplete, while forage and wood regrow on their own schedules. |
| 22 monster parts | The three simulated pack species can supply mechanical parts and trophies from named resident hunts. Other species remain tactical sources. No monster parts are passive gathering nodes. |
| 470 recipes | The industry planner resolves exact or tagged inputs and follows processing chains. Household demand includes weapons, armor, furnishings, building components, ammunition, food and medicine. |

## Source coverage

A settlement with access to all biomes and all three native infestation species can supply **553 of 581** field goods across a region. That includes 89 field resources, nine parts and 455 recipes. A specific settlement's stock, access, hunting success and resident demand still constrain production.

The remaining 28 require tactical encounters. The simulator has no native rat, goblin, skeleton, skeleton guard, warden, acolyte or lich infestations. Their 13 parts are rat tooth, sinew and skull, goblin fang, sinew and mask, bone plate, shard and skull, plus guard, warden, acolyte and lich skulls. The 15 dependent recipes are the rat, goblin and undead variants of the bone totem, hunting standard, necklace stand, plaque and reliquary. Keeping these parts out of passive deposits prevents wilderness harvests from bypassing the hunt. A player who harvests these parts in Teros can give them to an inhabited town. That supplies all remaining recipes without introducing new autonomous monster populations.

In town, give the specimen to the local workshops, save and synchronize. The game consumes the selected specimen and records a `consign` event. The server verifies the species, harvest mask and item against the harvest record, then credits one unit to stock at quality 50 with its inherent magical properties. Donations pay no coins. A head cannot also be on display, held as a trophy or donated as a fang. The checkpoint retains the cumulative receipts independently of the rolling industry log. As with other local campaign actions, this protocol trusts the client to report the original encounter.

## Custody

A resident's hunt changes one finite pack. The hunter retains one body component and either a mountable head or the corresponding fang or shard. The industry ledger records the actual hunter, date, pack and quantities. This processing is independent of the existing chance of a rare magical drop. Player kills reduce pack numbers through the ordinary player receipt. They never create duplicate inventory in a town.

The regional economy trades weighted lots. Each lot keeps material multipliers and optional magical effects. Ordinary material properties use 1 as their baseline. Magical bonuses use 0. Two-part recipes inherit 70 percent from the core and 30 percent from the other component. Selling or merging a lot preserves quantity-weighted averages. Named individual trophies and exact furniture placement remain in the player's private expedition.

## Verification

Run the following from the simulation checkout. A fresh output directory is required for the scenario.

```sh
cmp data/field_goods.json ../Teros/data/field_goods.json
cargo test --lib -- industry:: campaign::tests:: infestations::tests::hunts_use_labor_and_reenable_never_respawns
cargo build
SIMULATOR=target/debug/teros-simulation tools/open_world.sh build/greypeak
GODOT=godot tools/check_adventure.sh --road-only
```

The production tests cover recipe resolution with a finite starting stock, body-part exclusivity, local sources, a crafted spider plaque and dilution of its magical resistance. The [adventure guide](Adventure.md) describes the journey and checkpoint synchronization.

# Settlement agriculture in living_v3

Choose `--landscape=living_v3` at generation. The [living_v2 growing seasons, climate and fertility limits](LivingCatchments.md) continue to apply. Mobile households still sow their local grain. Once established, farmers can maintain seed stores on their own fields, rotate crops and draw irrigation water. A mobile plot brought into a settlement keeps its standing crop and begins these practices at the next sowing.

## Rotation and recovery

Settled farmers alternate each grain with a legume adapted to the same season. Nitrogen fixation reduces depletion. A legume yields fewer meals even when well tended. The household seed kit represents mixed planting material, so crop varieties have no separate seed markets.

| Rotation | Days | Grain nutrient cost | Legume nutrient cost | Maximum legume biomass |
|---|---:|---:|---:|---:|
| Barley and field pea | 70 | 125 | 45 | 350 |
| Millet and cowpea | 75 | 110 | 40 | 340 |
| Wheat and bean | 90 | 180 | 60 | 480 |

The plot records `previous_crop` and `rotation_bonus` (depletion avoided). Normal fallow, manure, drought, frost and labor limits still apply. At harvest the farmer returns four seed units to the kit and puts another four aside in `seed_reserve` if the field lacks an emergency reserve and at least one meal would remain. When the kit runs short the farmer can sow that field using its reserve. The next adequate harvest replenishes it. Cumulative grown biomass must equal food, kit seed, emergency seed still held or used, spoilage and standing biomass combined.

## Water and preservation

The site account in `society.food_support.sites[id].irrigation` records inflow, overflow, stored and withdrawn water. A well at a site with water supplies one unit a day. Canals and reservoirs add up to four and two units respectively, scaled by seasonal catchment moisture. Well, canal and reservoir capacities are 12, 24 and 120 units. Unstored water runs off. A named farmer can draw up to 12 units at sowing and each tending visit, or 24 with a canal. The field's `irrigation_total` reconciles with the settlement withdrawals. At maturity the simulation spreads the current crop's allocation evenly across the growing season and applies the same saturation, temperature and evaporation limits as natural precipitation. The seasonal supply approximates access to local water. It does not model downstream hydrological diversion.

A granary shelters 360 meals, a cellar 240, a barn 120 and a smokehouse 120. Completed structures shelter food within the existing shared storage limit. Protected meals accrue roughly a quarter of the ambient daily decay. Excess stock still spoils at the normal rate. The site's `preservation` record shows the last day's slots and decay rates in basis points. This is an aggregate model with no separate processed food inventory or fuel cost.

Run `cargo test --locked --lib economy::farming::developed` for stock, rotation, spoilage, water balance and emergency sowing checks.

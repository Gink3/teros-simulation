# Catchments in living worlds

Create a world with `--landscape=living_v1` and catchment food support. Older landscapes keep their existing calculations. The new model uses the ordinary named food-work decision and its labor ceiling. No separate worker gets a free turn.

## Where a meal comes from

1. Households draw from local wild food using the usual access rules. A transferred patch stays closed after its stock moves into a settlement. Grazers also withdraw from this shared stock. They cannot consume private or municipal reserves.
2. A founding party on unsettled land or a settlement crew with labor left over can use alternative sources. Shore fishing comes first at coastal, lake and river sites. Fish have their own finite local balance. Cold water halves the catch per excursion. The model assumes shore access and does not simulate boats.
3. Hunting requires an actual animal in the same sector. The animal account records deaths, usable meat and losses.
4. The crew searches for open dry sectors within ten kilometers along cardinal land connections, including across planetary longitude. It skips other settlements and their claims. At 24 km per travel day a six-kilometer trip each way takes half the work budget. The search stops once the need is met, workers run out of time or roughly 128 candidate sectors have been considered. Distances are approximate sector-center distances. Travel cost uses the farthest required distance and does not reconstruct a multi-stop walking itinerary.

The first worker to reach a source debits it immediately. The next sees the remaining balance, including after a reload. Local observations and short-term household forecasts do not assume a guaranteed catch outside the home patch. A failed search pauses repeat attempts for two days so households can consider moving.

Settlement withdrawals produce `ecology/catchment_food` events. Household receipts carry `effects.supplement`. Both report the worker, date, local sector, fish, meat and any outlying sources with distances. The validator checks land food, timber and fish balances independently.

## Seasons and storage

The soil model uses monthly climate normals based on local moisture, latitude, temperature, precipitation, evaporative demand and meltwater. A one-year spin-up precedes the repeating 365-day curve. The water index in `food_ecology.water_cycle` runs from 0 to 1,000. A cumulative integral preserves fractional production across a skipped interval. Planted fields also use daily weather over the growing period. Banks receive groundwater recharge when above freezing. This is a seasonal soil and productivity model. Individual river paths and flood boundaries remain static.

Covered sleeping capacity reduces storage losses in proportion to shelter coverage. Cold weather slows decay and raises the desired winter reserve for sheltered residents. Neither effect creates food, extra storage capacity or entitlement to public stores.

## Verification

Run `cargo test --locked --test living_catchments` to exercise real cross-sector withdrawals, animal competition, split saves, source accounting and rejection of an altered fish inventory.

## Grain and soil in living_v2

Choose `--landscape=living_v2` when generating a new world. A household's initial kit represents seed suited to local conditions. It retains the existing four seed units per sowing and seed recovery rules. The model follows three representative grains:

| Grain | Site | Days to maturity | Fertility cost |
|---|---|---:|---:|
| Barley | Mean temperature below 8 °C with a viable summer | 70 | 125 |
| Millet | Mean temperature of at least 23 °C or relatively dry soil | 75 | 110 |
| Wheat | Other temperate sites | 90 | 180 |

Cold fields wait until late spring. Millet can use an early or late planting window to avoid peak heat. Winter shifts by half a year across the equator. In every case the farmer needs water, workable land, tools, available labor, sufficient seed and time to tend the field. At maturity, the engine reconstructs each day of the growing window using local weather. Heat stress, cold, drought and neglect can each cause the field to fail.

Each planting withdraws nutrients from a finite 1,000-point soil account. A field rests for at least 30 days after harvest or spoilage. It recovers one point for each full two days of rest, credited at the next sowing. At a settlement only, a named farmer can also use up to two units of actual manure, each worth 60 points, limited by available nutrient capacity. The field ledger reconciles initial fertility, nutrient use, rest and manure credits. Milk and eggs enter settlement stores through accepted food work and consume the same gathering allowance as other sources.

Plots report the selected `crop`, remaining `fertility`, last `fallow_days`, `manure_applied`, `manure_total` and the latest weather multiplier `season_factor` in thousandths. A growing crop has no weather multiplier until maturity. Seed varieties are not traded separately. Weather thresholds and nutrient costs are simulation parameters rather than measured agricultural yields.

## From wild animals to livestock

A settlement needs residents, at least one day of food, two units of forage, an available keeper and an eligible wild cohort of at least four animals in the settlement's chunk. Capture removes two actual animals. The keeper selects the fastest breeding eligible species. This first model allows one line per site and keeps a lost line on record.

| Wild founders | First birth after at least | Additional wait to second birth | Domestic product |
|---|---:|---:|---|
| Waterfowl | 30 days | 180 days | Eggs |
| Boar | 115 days | 325 days | Pork |
| Deer or caribou | 220 days | 760 days | Milk |

The first captive birth marks a managed line. The second marks domestication. The dates are lower bounds because births require a fed pair and a named keeper with available labor. Repeated care can occur at most weekly. Manure is recoverable during captivity. Edible products require domestication. A pork harvest reduces herd size and milk requires a recent birth. Each line tracks births, deaths, slaughter, production, collection and spoilage. Generations here represent two successful breeding milestones. There is no genetic simulation or individual pedigree.

Each animal consumes one fifth of a forage ration per day, carried forward until a whole ration is due. The settlement pays this from local forage after subsistence. Hunger and missed care can kill animals. A later food action can collect animal products within the worker's gathering allowance. A well-stocked household can leave the entire harvest to spoil. The model has no winter fodder store, herd exchange or cross-settlement breeding yet.

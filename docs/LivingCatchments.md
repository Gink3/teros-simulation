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

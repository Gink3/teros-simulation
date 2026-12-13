# Developing settlements

Choose **Developing settlements** in the Workbench advanced world model selector or generate a new `living_v3` world. It inherits the living catchment ecology and agrarian rules. Existing saves keep their landscape model.

## Reproduce Frostreach

From the simulation repository after a release build, run

```sh
mkdir -p build/developed
exe=target/release/teros-simulation
$exe generate --landscape=living_v3 --seed=42 --width=8 --height=8 --width-km=128 \
  --scope=region --biome=tundra --settler-parties=4 --output=build/developed/ice-start.json
$exe advance --input=build/developed/ice-start.json --days=585 --output=build/developed/ice-end.json
$exe validate --input=build/developed/ice-end.json
$exe construction-export --input=build/developed/ice-end.json --site=settlement/7/3 \
  --output=build/developed/fields.json
cd ../Teros
./run.sh --headless --script res://tests/check_developed_settlement.gd -- \
  ../teros-simulation/build/developed/fields.json
```

Use the full day-585 world for further simulation. The export describes the playable settlement. At this date the site has four caribou, a pasture and barn, a well, canal and reservoir, a granary, cellar and smokehouse.

## Costs and consequences

Every third day after household shelter work, a site with at least one meal per resident can propose a construction job to its most skilled available builder. Each accepted workday consumes one unit of excavated material. Hills and mountains offer 96 units per settlement and other sites offer 72. These are finite local deposits. The builder, status, labor and material accounts are under `society.works.sites`. A foundation takes priority over new projects. Only completed facilities confer benefits.

| Facility | Workdays | Requirement beyond food, labor and material |
|---|---:|---|
| Well | 3 | None |
| Granary | 4 | None |
| Pasture, barn | 2, 5 | Live herd |
| Canal, reservoir | 4, 6 | Plots and well |
| Cellar | 3 | Plots, herd or more than seven days of food |
| Smokehouse | 3 | Herd or more than ten days of food |
| Workshop | 5 | 8 residents |
| Market | 6 | 12 residents and workshop |
| Hall | 8 | 20 residents and market |
| Warehouse | 8 | 32 residents and hall |
| Administration | 12 | 100 residents and warehouse |

See [farm accounts](DevelopedFields.md) for water, seed and storage and [herd management](LivestockManagement.md) for grazing, hay and animal health. Preservation models reduced spoilage in protected storage. Urban facilities contribute physical buildings and settlement rank. They have no dedicated manufacturing or market clearing system yet.

The first well or granary advances an encampment to a homestead. A hamlet needs both and six residents. Further ranks also require completed buildings, with workshops and markets for villages (12), halls and warehouses for towns (32), and administration for cities (100). Rank can fall as people leave. From day 90 of vacancy, a site loses a facility every 30 days while eligible structures remain. Restoring a ruined facility takes one worker-day and one more unit of material.

Plots have stable slots so the playable town can retain paths and interiors across updates. Layouts are schematic. Terrain and foundations make construction visible, while a ruined plot loses its utility.

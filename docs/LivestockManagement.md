# Herd management in developed worlds

Generate a new world with `--landscape=living_v3`. The earlier [agrarian rules](LivingCatchments.md) still govern capture, named weekly care and the first two breeding milestones. Earlier saves retain their original balances.

## Inheritance and exchange

The captured pair receives seed-dependent hardiness, resistance and yield scores. Each birth adds two animals whose scores vary by up to twelve points from the parental mean. A keeper selects one juvenile and the best remaining candidate. The herd prioritizes resistance after illness, hardiness after winter feeding or poor health, and yield otherwise. A yield score of 60 or more allows an additional unit of eggs or milk within the feed budget. The `management` record keeps the selected breeders and the latest parents, keeper, date and breeding goal. Its generations count tracks every birth pair. The original generation field still indicates captivity, management or domestication.

At a monthly opportunity two healthy domestic herds of the same species and distinct wild origins can exchange one adult breeder each. Each requires at least four animals, a mature brood and an available keeper. The keepers spend their workday meeting midway on an open road traversable in one day. The exchange is reciprocal, with equal animal counts and paired records. A line can exchange once. This represents inherited traits at herd level and does not maintain individual pedigrees.

## Winter and illness

Cutting hay reserves a separate adult workday at most weekly during warm weather. Each job withdraws up to four units from the same forage available to residents. A completed pasture allows eight units. Storage holds 36 units or 144 with a completed barn. Every 30 days one sixth of exposed hay spoils, compared with one twenty-fourth in a barn, rounded down. When temperatures dip below 2°C, stored fodder is used first. Without pasture the herd can cover only half of demand through winter browsing. Unused hay also covers shortages in warmer months.

Monthly illness risk depends on resistance, crowding and pasture. The health score responds to illness, shortage, cold, shelter and actual care. Illness or poor health suspends breeding and production. A severe decline can kill an animal. These are illustrative game parameters.

Regular settlement food crews still collect livestock products first. When supplies are below thirty days, an available adult can spend a separate day carrying up to four remaining meals into the town reserve before spoilage. The same quantity leaves herd inventory and enters the settlement harvest ledger. Stored products then follow the town's storage policy.

The latest records live in `society.husbandry.sites[site_id].management`. Use `cargo test --locked --test living_husbandry` to check conservation, inheritance, paid collection and exchange.

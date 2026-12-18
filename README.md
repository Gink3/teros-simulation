# Teros simulation

Rust execution core for Teros setting generation and resident-driven macro history.
The Python atlas, detail pages, charts and background execution controls remain in the
sibling `teros` repository. The core runs without Godot or a scripting interpreter.

For settlement growth, generate with `--landscape=living_v3`. See [Settlement works](docs/SettlementWorks.md) for a playable example, [crop rotation and storage](docs/DevelopedFields.md) and [livestock management](docs/LivestockManagement.md). Existing worlds keep their original rules.

[Host the web dashboard](tools/observatory/README.md) to manage simulations, replay maps, trace families, compare economies and monitor server resources.

## Build and run

Rust 1.75 or newer is required. Dependencies are pinned in Cargo.lock.

```sh
cargo build --release
cargo test --all-targets

# A development region with 250 families / 1,000 named residents.
target/release/teros-simulation generate --seed=42 --scope=region \
  --width=64 --height=32 --biome=forest --settler-parties=250 \
  --output=build/world.json

target/release/teros-simulation advance --input=build/world.json \
  --days=365 --output=build/world-year1.json --live

# From the sibling Teros directory:
# python3 tools/setting_workbench.py
```

The workbench selects `../teros-simulation/target/release/teros-simulation` through
its backend launcher. `TEROS_SIMULATION_BIN` selects another Rust executable.
See [reference reproduction](docs/Acceptance.md#reproduce) for historical Godot
comparisons.

New worlds use a [resident-scaled action budget](docs/action-budgets.md). Imported
worlds retain their saved policy; imports without one keep the legacy limit.
`generate --action-budget=legacy` creates a reference-compatible journal, while
`advance --enable-scalable-actions` deliberately upgrades a completed-day copy.
All execution preserves its input and publishes a separate output atomically.
New established/catchment CLI worlds use [physical opening catchments](docs/EstablishedCatchments.md);
old exports retain their saved baseline unless explicitly upgraded.

New clustered settler worlds use [cooperative family founding](docs/CooperativeFounding.md);
existing worlds can explicitly enable it at a completed-day boundary. Experimental
shared camps and [household-owned frontier fields](docs/FrontierFarming.md) are
separate opt-in policies. To exercise the complete resident proposal, adult consent,
finite construction, farming and town-founding path:

```sh
target/release/teros-simulation generate --seed=42 --scope=region \
  --width=8 --height=8 --width-km=512 --biome=forest --settler-parties=16 \
  --founding-communities=cofounding_v4 --frontier-farming=household_v1 \
  --output=build/shared-camps.json
target/release/teros-simulation advance --input=build/shared-camps.json \
  --days=365 --output=build/shared-camps-year1.json
target/release/teros-simulation validate --input=build/shared-camps-year1.json
```

Check `capabilities` for `cofounding_v4` and `frontier_farming_v1` before using
these flags with an installed executable. A pending build does not update the
workbench's selected binary. Default generation and explicit `cooperative_v1`
requests retain their previous behavior. Residents may refuse cooperation or
remain camped; no population target forces a town.

For experimental food-budgeted camp investments, add
`--household-planning=food_work_v1` to the explicit V4/farming generation command.
Compatible existing worlds can activate it with `advance --enable-household-planning`
at a completed-day boundary, including day zero. Discover `household_planning_v1`
in `capabilities` before requesting it. The [food/work policy](docs/CooperativeFounding.md#generation-and-cli-controls)
retains actual owned food, tools, seeds and worker-day limits; loading does not
activate it or repair missing saved declarations.

A separate experimental [food-recovery policy](docs/ResidentRecoveryPlans.md#experimental-execution-integration)
adds named current-risk reviews and receipt-backed household intentions. It requires
explicit generation options `--recovery-planning=recovery_planning_v1` and
`--recovery-danger-scale=16|64|256`, or completed-boundary activation with
`advance --enable-recovery-planning=N` in a compatible food/work world. It has
no default calibration or automatic upgrade; check capabilities on the selected
binary. [The acceptance evidence](docs/RecoveryCalibration.md) records outcomes,
remaining losses and both complete original annual reviews. The installed engine
supports this opt-in model; [the adoption record](docs/RecoveryAdoption.md) gives
its exact identity, checks and mixed survival results.
The current [streaming replay release](docs/RecoveryStreamingAdoption.md) records
its measured memory reduction, compatibility checks and installed artifact.

[Conditional household food aid](docs/HouseholdFoodAid.md) is available as an
explicit opt-in Rust policy. Named households offer and accept actual carried
food; each transfer rechecks consent, stock, household membership and available
labor. Loading a world does not enable it. The
[integration adoption record](docs/NativeFoodAidIntegration.md#accepted-rust-release)
records the installed build, validation evidence and remaining food-access limits.

Development builds advertising `household_food_requests_v1` can also enable
[resident food requests](docs/ResidentFoodRequests.md): named requests, individual
hearings and independently chosen responses. Check the selected executable's
capabilities before using its flags. Explicit library callers can prepare and pay
for a directly communicated request withdrawal. A positive personal
`food_request_revoke` weight also enables withdrawal in the normal request-enabled
scheduler. Missing or zero weights preserve prior behavior. Complete feature
acceptance remains open.

New CLI worlds use [atlas-scaled settlement capacity](docs/AtlasCapacity.md).
Existing worlds keep their saved bounds unless explicitly upgraded with
`advance --enable-atlas-capacity` at a completed-day boundary.

The [planning and clock adoption](docs/PlanningAdoption.md) retains earlier
release provenance and survival limitations.

## Utilities

| Command | Purpose |
|---|---|
| `generate` | Create planet or biome-region geography and opening families. |
| `advance` | Run complete days; optionally stream progress and committed samples. |
| `step` | Execute a number of atomic jobs and save a resumable partial-day checkpoint. |
| `benchmark` | Run isolated trials with state hashes, phase costs and daily-stage timings. |
| `validate` | Check a persisted world, its proofs and historical binding. |
| `inspect` | Print the saved day, population, seed and site count. |
| `probe` | Exercise reference fixture functions for port verification. |
| `capabilities` | Report build/source identity, optional features and client compatibility boundaries as JSON. |

```sh
target/release/teros-simulation step --input=build/world.json \
  --jobs=100 --output=build/checkpoint.json
target/release/teros-simulation advance --input=build/checkpoint.json \
  --days=30 --output=build/resumed.json
target/release/teros-simulation benchmark --input=build/world.json \
  --days=30 --trials=3 --output=build/benchmark.json
```

A read-only household-food audit is available with
`cargo run --locked --example household_food_accounts -- build/world.json`.
Pass an earlier report as the second argument to compare physical stock flows.
The [food-account guide](docs/HouseholdFoodAid.md#physical-opening-accounts-and-existing-food-flows)
explains the equations and limits; this utility does not activate food aid.

Measured acceptance, compatibility limits and repeatable comparison commands are in
[the adoption report](docs/Acceptance.md).
[Periodic checkpoints and opt-in cycle/stage/component profiling](docs/SimulationRuns.md) support
integrated background sessions without restarting the executor every100 days.
Measured [resident scaling](docs/ResidentScaling.md) records default-model comparisons
and the current limits of larger-population evidence.
The [native storage acceptance audit](docs/NativeStorageAcceptance.md) maps lossless
history requirements to source, complete-world comparisons and measured memory costs.
Use the [capabilities handshake](docs/Capabilities.md) to identify the selected
executable before experiments; package version alone does not identify a development build.

An opt-in [resident-chosen political learning model](docs/PoliticalLearning.md)
adds fixed-point values and evidence-backed reconsideration without a lifetime
profile tether. Enable new worlds with `generate --values-model=learned_v2`, or
upgrade a completed-day copy with `advance --enable-learned-values`. Legacy behavior
remains the default. Optional [local social learning](docs/SocialLearning.md) adds
voluntary caregiver/acquaintance conversations with `--enable-social-learning`.
Optional [importance-weighted political evaluation](docs/ValueSalience.md) uses
`--enable-value-salience` on learned worlds. Optional
[upbringing](docs/Upbringing.md) starts new children without mature political
positions and retains actual first-exposure receipts (`--enable-upbringing`). [Declared cultural backgrounds](docs/CulturalBackgrounds.md) add nineteen-axis
adult variation with `--cultures=frontier_v1` or an authored definition file.
New CLI and Observatory `living_v3` worlds use [low magic](docs/LatentMagic.md)
by default. Use `--magic=off` to disable resident gifts. Ambient material effects
remain independent of resident training. Observatory’s Magic layer shows surveyed
settlements, trained residents and casts at Latest. Inspect Industry for resource
methods, discoveries, losses, local opportunities and recent spell effects.

## Ownership and verification

Native execution keeps older census rows in lossless compressed storage owned
beside the mutable world. It preserves their fields and numeric representations;
saved worlds remain complete portable JSON. The latest census stays plain for
current retirement decisions and live samples. Core calls run through
`NativeDocument::with_world`; serialize or clone the document rather than its
borrowed execution Value, which contains only the latest census. The ordinary
Value-based library path remains available for independent comparisons.

Repeated native census validation reuses bounded owner-private facts certified
from verified packed rows. See the [corrected release and large-world evidence](docs/NativeCensusFacts.md#accepted-corrected-release)
for integrity checks, cache bounds and measured costs.

Geography covers climate, hydrology, names and wildlife. Residents cover household
founding, weighted decisions, migration, reproduction and political organization.
Economy covers food, farming, resource connections, trade, knowledge and travel.
Government, conflict, household tools/admissions and office succession share the
same resident labor and decision contracts. The scheduler, environment, historical
receipts and map replay integrate these domains through persisted job boundaries.

## Development checks

The integrated Rust gate is `cargo test --locked --all-targets`. For long-running
simulation integration cases, an optional optimized test build can shorten
execution while retaining test-profile assertions and overflow checks. Keep a
separate cached target directory to avoid replacing normal unit-test artifacts:

```sh
CARGO_PROFILE_TEST_OPT_LEVEL=1 CARGO_PROFILE_DEV_OPT_LEVEL=1 \
CARGO_PROFILE_TEST_DEBUG=0 CARGO_PROFILE_DEV_DEBUG=0 CARGO_INCREMENTAL=0 \
cargo test --locked --test food_requests_cli \
  natural_generated_requests_keep_complete_ninety_day_native_continuation \
  --target-dir=build/optimized-tests/target -j1 -- --test-threads=1 --nocapture
```

This selects one case containing three fixed ninety-day worlds and filters three
other CLI cases. It does not replace the integrated gate. Use the normal profile
for short unit iterations: optimized compilation has an upfront cost, and source
edits may rebuild the core. Keep these settings on the command line rather than
changing repository-wide test defaults.

At `266d20e`, optimized and normal test builds produced byte-identical complete
worlds and identical counters for all three seeds, including every partial reload.
The optimized selected case took 382.76s; cold compilation displayed 5m02s, and the
whole command took 11m25.45s. The normal four-case CLI target took 1414.50s and also
included three additional CLI cases. These were concurrent development runs;
their whole-target timings have different scopes and do not measure production
release throughput. Preserve source/build identity, selected/filtered case counts,
and compilation versus execution times when recording results. Local evidence is
under `build/food-request-policy-optimized-tests-20261125/`; complete-world/counter
comparison SHA256 is
`8026ce13ae8a08fcb98ae45d0d5623661da35bd6c2355ecc6bc8a59e42607aa0`.

Source-backed tests compare full state, named choices and decoded history for a
complete month, a complete year, a 100-resident month, active military/political
continuation and partial-day resumes. Separate fixtures cover genetics, admissions,
consent, government, office transfers and late scout returns. These are specific
verified scenarios; inventories in `docs/` describe remaining edge/legacy coverage.

The original GDScript is retained as a reference. `tools/regenerate_*_reference.py`
regenerates checked fixtures using that source runner. Those tools are verification
utilities; production Rust execution does not invoke them. Reference source hashes
and function inventories are in [docs/source_inventory.json](docs/source_inventory.json).

The persistent boundary retains the existing JSON world fields. Godot scene-bound
actor attachment, rendering, local physics and tactical gameplay remain frontend
work. Standalone execution requires released/distant body ownership. See
[the port contract](docs/PORT_CONTRACT.md), [history compatibility](docs/history-port.md)
and [household rules](docs/households-port.md). New scaled exports support larger
censuses and budgets than old Godot validators accept.

Work is tracked on production Teros board 8, cards 377 and 412–414. Three GPT-6 Luna
workers ported geography/ecology, residents/society and economy/mobility in parallel;
shared scheduler, history, CLI and workbench integration are in this repository and
the sibling Python launcher.

Resident-driven neighboring settlement decisions: [Neighborhoods](docs/Neighborhoods.md).

## Bound long-run disk use

Without a checkpoint directory, advance writes only the final save unless profiling is requested. To keep up to three checkpoints and at most 512 MiB of retained checkpoint data, run

```sh
target/release/teros-simulation advance --input=build/world.json --days=365 \
  --checkpoint-directory=build/year-one --checkpoint-interval=30 \
  --checkpoint-keep=3 --checkpoint-max-bytes=536870912 \
  --reuse-final-checkpoint --output=build/day365.json
```

Both limits are optional positive integers. Each run requires a new directory. Rotation removes the oldest files from this run only after a successful replacement. Allow temporary space for one additional checkpoint. A checkpoint larger than the byte budget stops the run, preserving the previous checkpoint and any existing final output. Input, final save, optional profiles and external logs are outside the budget. Complete simulation history stays in the save. A consumer that needs every checkpoint should manage rotation itself after consuming each notification.

## Watershed landscapes

Use `generate --landscape=watershed_v1 --food-support=catchment` for the experimental version-three atlas. Omit the landscape flag to keep previous generation rules. Always generate a new world when switching models.

* Regional relief is sampled in kilometers. Planet drainage wraps at the longitude seam. Lake and ocean samples do not count toward dry land. Sector routes can cross a mixed coastal sector if it includes dry ground.
* Local food renewal integrates thousandths over a seasonal cycle. Sector area is capped at the area of a ten-kilometer radius. A growing field reconstructs its last 90 days of weather at maturity. Wildlife births and losses are recorded every 30 days.
* Established settlements favor viable productive land. Resource access follows terrain cost from the nearest reachable settlement. A displaced group considering ruins checks its food against the metric travel quote.

The model is experimental. A dry sample does not guarantee a continuous path through a coastal sector. Production is sector-local, with no shared claims across sector boundaries. Seasonal crop water is independent of the static drainage map. Wildlife does not yet debit food stocks.

## Play a frozen checkpoint

Choose a settlement ID from the saved regional graph. For example, if settlement/15/12 exists and is inhabited, run

```sh
target/release/teros-simulation construction-export --input=build/day365.json \
  --region=settlement/15/12 --physical=terrain_v1 --output=build/region.json
```

Use `--site=ID` instead for a single settlement. A region contains at most 32 connected settlements. The exporter validates a completed checkpoint, maps sampled ground and recorded shelters to a local window, and includes the census and latest transition still present in recent history. Open the export from Teros with **Play settlement**.

Use `--physical=terrain_v1` for new expeditions. Omit the option to keep
the classic building grid when updating an existing classic expedition.
The physical map starts at 128 × 128 tiles and uses neighboring atlas
samples, world-space noise and saved river paths. Local channels use a
quarter of the atlas stroke width, bounded to 3–16 tiles. Plot reservations
depend on terrain and site identity. Recorded shelters, works, fields and
livestock occupy those slots. Lanes connect entrances and approach open
road exits, with a high cost for water crossings. Too little dry space
after expansion causes a layout error.

The optional `physical.rows` strings encode grass (0), sparse grass (1),
lush grass (2), soil (3), water (4), rock (5), lanes (6), bridges (7) and rubble (8).
The `plots` list contains outdoor bounds and `gateways` links local edge
coordinates to regional roads. Interiors remain schematic.

### Play a private campaign

Use [Adventure branches](docs/Adventure.md) to start from the selected checkpoint, walk a projected road, save locally, apply player actions, refresh the region or recover an earlier generation. Observatory exposes a campaign download on each retained local plan.

### Persistent settlements

New CLI worlds with `--landscape=living_v3` save physical plans at each
completed day. To upgrade an older completed checkpoint, enable the feature
once when advancing it. Keep the original file for earlier history.

```sh
target/release/teros-simulation advance --input=build/day365.json \
  --days=1 --enable-settlement-layouts --output=build/day366.json
```

Each `settlement_layouts.sites` entry stores compressed terrain, buildings,
plots, road exits, ruins and a named heirloom. Unchanged plans reuse the saved
map. The side grows to 256 tiles at 100 residents or 32 occupied plots and
384 tiles at 320 residents or 96 plots. Scarce dry land can force earlier
expansion. Growth adds local districts east and south and preserves the
arrival point and existing lots. The extent never shrinks. These districts
do not claim additional regional territory or change the population rules.

Abandonment or collapse leaves walkable ruins on the last occupied lots.
Each footprint retains its most recent loss date. The timber’s durability scales the
30-day interval between condition losses. Reuse marks the footprint reclaimed.
A ruined public work stays closed until repaired.

A founding heirloom keeps its name and ID through collapse and resettlement.
Its appraisal adds each documented milestone bonus once, including population
thresholds, public works, ruin and refounding. The object stays with the site
and has no trade or inventory effects. Upgrades use known dates and current
evidence. They cannot recover unrecorded population peaks. Classic exports
keep their original grid. Physical exports from unconverted saves still
derive the map on demand.

### Timber, construction and trade

Sites with persistent layouts get a `craftsmanship` ledger. Older layouts
acquire it on the next completed day. The first matching biome family in
[`data/woodlands.json`](data/woodlands.json) sets the architecture and wood
color. A reproducible roll from the atlas seed and site ID sets the timber
variety, density, weather resistance and rarity. Keep the version-one family
rules stable when extending the catalogue because validation replays the roll.

Each paid construction step records the builder’s experience with that
settlement’s craft. Experience breaks ties among equally skilled eligible
builders. Durable frames last longer after abandonment. A repair can recover
one sound beam from a ruined work, saving one extraction while still charging
labor. The public works ledger balances extraction, imported frames and
reclaimed units against labor. The founding heirloom carries local wood,
origin and the first recorded founder as its attributed maker. The maker is
blank where the founders are unknown.

Rare timber sites reserve one lot of offcuts per six local work units.
Existing food caravans can carry one lot. A valid receiving household pays
from its available coins after the food order settles. Unsold shipments
remain spent at the source. Repeat buyers improve the route score when
the source has stock. A delivered lot can frame one new work and sets
its durability. The remaining labor and local construction costs still
apply. `customers` and `suppliers` record quantities and actual payments.

Physical exports include material IDs by building in
`craftsmanship.structures`, profiles in `craftsmanship.material` and
`craftsmanship.suppliers`, and any recoverable timber in `ruins[].salvage`.
Expedition salvage leaves the macro checkpoint untouched.

## Living worlds

Create a new physical atlas with `--landscape=living_v1` and catchment food support. This opts into shared wild food, seasonal water balance, shore fishing, animal competition, hunting, public relief rounds, household moves and production-based trade. Existing saves retain their model. The atlas still uses generator version three. The model name is part of its profile digest.

```sh
mkdir -p build
target/release/teros-simulation generate --scope=region --width=16 --height=16 \
  --width-km=256 --seed=42 --landscape=living_v1 --output=build/start.json
target/release/teros-simulation advance --input=build/start.json --days=365 \
  --output=build/year.json
python3 tools/measure_watersheds.py --landscape=living_v1 --annual > build/living.jsonl
```

To inspect a settlement use `construction-export --input=build/year.json --history=ID --output=build/history.json`. Replace ID with a recorded settlement ID. This exports dated public outcomes linked to the site from the durable archive and recent event window. It omits private decision weights. Site and region packages include the latest 24 local entries, surviving structures, founders, closed roads and separate municipal balances. Vacant sites can be selected.

### How public relief works

A chartered municipality can ask owners to fund up to four meals in two-meal increments after the weekly meal. The ordinary source and labor checks apply. Owners must retain three meals per resident. Shared holdings require actual unanimous votes followed by a separate paid deposit. Two days after the weekly review, eligible voters can approve a temporary two-meal allowance for a visitor or a local recipient in a low-stock settlement. At day opening the actual closing voter can give notice. An informed beneficiary can collect one unit per opportunity or decline. Expiry, office changes, travel, lack of labor or insufficient stock can prevent action. Generated founders receive seeded choice weights. No approval, public inventory, charter or entitlement is created by initialization.

The journal links grants to notice, delivery, and where available, a separate settlement meal receipt on that day. It does not infer who ate a fungible unit. See [catchments](docs/LivingCatchments.md), [work reports and trade](docs/ReportedOpportunities.md) and [campaign results](docs/WorldFidelityPlan.md).

## Agrarian worlds

Choose `living_v2` for climate-dependent grains, soil nutrients and animal husbandry. Existing `living_v1` worlds keep their rules. See [Living catchments](docs/LivingCatchments.md) for crop requirements and breeding times.

```sh
mkdir -p build
cargo build --release --locked
target/release/teros-simulation generate --scope=region --width=16 --height=16 \
  --width-km=256 --biome=desert --seed=42 --landscape=living_v2 --output=build/seed.json
target/release/teros-simulation advance --input=build/seed.json --days=230 --output=build/year.json
target/release/teros-simulation construction-export --input=build/year.json \
  --site=settlement/3/4 --output=build/millet.teros.json
python3 tools/measure_watersheds.py --landscape=living_v2 --years=10 \
  --grid=8 --width-km=128 --parties=1 --biome=tundra > build/decade.jsonl
```

The measurement command retains a compact JSON line for each observation. It cold-validates intermediate saves and removes the temporary scenario files at exit. Use `--annual` instead of `--years` for the matched twelve-world campaign. A century run uses `--years=100` and can be expensive. Checkpoint budgets constrain retained checkpoints only. The final world still contains its required history.

## Infestations and resident races

New `living_v3` worlds seed finite packs in suitable habitat. For an older
completed living_v3 checkpoint, use `advance --input=old.json --days=1
--enable-infestations --output=next.json`. The model persists with the world.

Inspect the Infestations layer in Observatory or read `infestations.packs`
in the checkpoint. To request a hunt, replace the example ID with a living
pack near a settlement and run

```sh
teros-simulation advance --input=next.json --days=1 --hunt-pack=pack/giant_spider/4 --output=hunted.json
```

A hunt needs an available resident and costs work time. Automatic patrols run
every 30 days. Once a week, packs without stored meat can hunt in their own sector or one
orthogonal neighbor. Giant spiders and trolls hunt across species. Wisps
forage. To add a monster, define its biomes, threat, yield, population rules
and prey categories in `data/infestations.json`. Choose any combination of
`wildlife`, `monster` and `resident`, or an empty list for a forager. The
monster category excludes the hunter's own species. Adding a weaker species
makes it eligible prey without changing existing predators.

Wildlife habitat scores, threat, travel speed and meal yields are in
`data/wildlife.json`. Scores of three or more permit initial spawning on
suitable cells. Lower positive scores allow passage. Keep the array order
stable for seeded worlds. Race threat and homeland preferences live in
`data/food_web.json`. Matching a homeland doubles a founder's relative
weight among enabled races. Migration and parentage can bring residents
outside those biomes. Rebuild after changing the catalogs.

If there is no eligible animal or monster nearby, predators that hunt
residents can attack the nearest occupied settlement. Distance, population,
a completed hall, the resident's combat skill and race contribute to defense.
Only residents aged 16 or older can be targeted. A town can lose at most one
resident to predation per 30 days. Each death records a named victim, a
pack and a history event. Custom races default to five threat points.

Each four members add one threat point, up to four. A pack needs a positive
threat advantage after paying one point to reach a neighbor. It favors
numerous, nearby, less dangerous prey. Hunger increases its chance of
success. Each kill immediately removes one animal or monster and supplies
a finite number of meals. Wolves and human hunters compete for the same
wildlife. Packs draw on shared forage for unmet demand. Shortages cause
starvation. With at least two members,
a pack can gain one spider every 240 fed days, one wisp every 365 or one troll
every 480. Every 90 days a sufficiently large, fed pack can send a third of
its population into a compatible neighboring sector. Extinct species stay
extinct. The default limit is 96 pack records, including extinct packs.
Set `--pack-limit=256` on generate or advance to allow more splits.
The range is 96–512. The limit persists and cannot be lowered below the
number of existing records. Adjusting it leaves opening populations and
the separate retention of 256 magical drops unchanged. See `data/infestations.json` for species rules.

Physical settlement exports include nearby packs, hunt drops and rare finds.
To apply actual player kills from one Teros expedition to its regional
checkpoint, save after playing an updated physical export and run

```sh
teros-simulation advance --input=next.json --days=1 --player-save=slot_1.json --output=played.json
```

This reads the active map and suspended maps, checks world and pack identity,
and applies only the increase in cumulative kills. Reusing a slot is safe.
Refresh the settlement from a new export to see the acknowledged population.
Use one campaign per branch. Separate playthroughs have independent counters
and cannot be merged. A future save, wrong world or excess loss is rejected.
For older plans, refresh from a new export and save before syncing.

Residents default to human. Add `--resident-races=human:8,elf:1,dwarf:1` to
`generate` to choose relative weights for founders. Children inherit from a
known parent when possible. Ancestry is independent of faction. Physical
settlement exports report counts in `census.races`.

## Town improvements and hospitality

In living_v3, the public works queue prioritizes basic services. With enough
food, materials and labor, named residents can then build an inn (five work
units), pave the streets (four), fit windows (two), make a plaque (one) and
raise a statue (three). Local extraction capacity includes 15 additional
units to cover these projects. Work still consumes the builder's time and
materials. Paving, windows and monuments are visual improvements.

An inn needs a granary, four residents and at least three meals per resident
when work begins. The founding builder gets the first opportunity to keep
the inn. If absent, the export selects an adult resident by cooking skill.
Physical plans identify the keeper, the entrance and the makers of monuments.
The Observatory settlement view draws these details. In Teros, speak to
the keeper outside the inn to purchase food or pay for overnight rest.
The local save owns these purchases. They do not change the regional treasury.

### Regional industries

Advance a living_v3 save across day 2 of any seven-day cycle. Each inhabited settlement with at least two days of food can offer one resident a workday. Older saves start with empty ledgers. The native model consumes real labor and wallet balances, so enabling it by advancing a developed world can change subsequent history. The older workbench has no equivalent scheduler stage.

The simulator embeds the [base catalog](data/industries.json), [expedition supplies](data/expedition_crafts.json) and [field goods](docs/FieldGoods.md) at compile time. Keep the copies in both repositories synchronized. A key denotes one product. Raw entries declare biomes, derived entries have one or two ordered inputs, and a co-product names its parent. A leading hash selects an available tag. For example, making boards can supply bark for charcoal and sawdust for paper. The first of two inputs supplies 70% of the material profile. The recipe planner reserves stock per branch and can schedule a parent specifically for its co-product.

* Deposits track bulk units by settlement. Biological supplies recover seasonally. Mineral deposits deplete. These industry sources are independent of the wildlife, farmland and subsistence ledgers.
* Stock pools like goods in a quality-weighted batch with shared provenance. Households retain serialised possessions keyed by purpose. Consumables support the next production week. Worn goods can use a matching component for repair or yield a degraded part on retirement.
* A household requests one feasible item at a time per town. A proprietor builds up a workshop with supplies and labor. Experience is specific to the trade, workshop ratings reflect completed production, and inactivity closes shops after 180 days. A departing owner passes the shop to an adult with preference for household members and experience.
* Quotes reflect local availability, demand, season and stock quality. Self-deliveries move goods without payment. Road exchanges transfer surplus and actual household coins directly between connected sites, with a distance and condition surcharge. They have no travel stage.
* Seals can be delivered before or after a tool. An enchanted tool gives an additional production bonus. Teros applies the individual effects when equipping gear.

In Observatory select a settlement at Latest and expand **Industry**. Search products and expand a row for stock, remaining supply, price, trade and material history. The ledger retains 24 recent operations per site alongside cumulative counters. Reimport an older indexed file after advancing it. Workshops represent commercial activity and can share existing buildings. They do not reserve individual lots.

See the [resident decision review](docs/ResidentDecisionReview.md) for observed choices in a developed world and a proposed personality model.

### Martial traditions

In living_v3 settlements, a resident finishing a weekly artisan job may learn through practice (24%) or study (18%). Every fourth workweek, a local adult can join after work. The more experienced participant teaches a technique they know if the learner has its prerequisites and lacks the technique. A paired lesson has an 80% chance of success. These are initial balance choices. Each attempt records the learner, method, technique, outcome and any teacher under `martial` on the industry event.

Knowledge follows the resident in `society.people`. Settlement exports list up to three living local teachers with the most techniques. A departing or deceased teacher stops offering lessons on the next export. Teros can teach the player from that list. Player lessons stay in the expedition save. These records govern teaching and learning. Combat AI still uses its existing attack selection.

The ordered prerequisite map in `src/industry/techniques.json` comes from the weapon and Fieldcraft trees in Teros. Regenerate it with `python3 ../Teros/tools/export_techniques.py > src/industry/techniques.json` from this checkout. Run `cargo test --lib industry::martial` to verify lesson eligibility and trainer exports.

### The dyer's commission

A physical settlement export with a staffed inn can offer one linen tunic order per site and proprietor. The resident needs a local household wallet with enough coins. Both repositories ship the same [textile catalog](data/textiles.json). Rebuild the simulator after editing it.

Save the Teros expedition after delivery and use the checkpoint from which the map was exported. For example, with the matching Sungate checkpoint from seed 73, day 784, run the following commands.

```sh
teros-simulation advance --input=day784.json --player-save=slot_1.json --days=1 --output=paid.json
teros-simulation construction-export --input=paid.json --physical=terrain_v1 --site=settlement/2/8 --output=refreshed.json
```

The first import verifies the world, day, buyer, garment worn, fiber, dye channels, reward and funds. It records the transferred item state in `society.commerce.textile_receipts`, debits the household and accounts for coins now in the expedition. This is the same payment the player received at delivery. An unfilled offer reserves no coins. Reimporting an identical receipt never pays again. A changed receipt conflicts. The refreshed innkeeper can display the original garment, including its quality and enchantments.

Use one campaign per checkpoint branch. New deliveries require the exact source day. Import before independently advancing that branch. Receipts are also read from suspended maps. This exchange covers the commissioned garment and existing pack kills. It does not synchronize other local purchases, crops or dye stocks.

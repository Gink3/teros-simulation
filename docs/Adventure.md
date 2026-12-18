# Running a private adventure branch

Use a completed checkpoint from the simulator. A world generated with `--landscape=living_v3` has persistent settlement plans and named artifacts. For a new interactive test, seeds 41 and 73 in [the reproducible check](../tools/check_adventure.sh) cover connected established settlements and founder households respectively. The simulator never launches Godot.

## Greypeak open-world scenario

Run these commands from this checkout. Use a new directory for each branch. The generator refuses to replace an existing directory.

```sh
cargo build --release
tools/open_world.sh build/greypeak
python3 tools/campaign.py init build/campaigns/greypeak --input build/greypeak/base.json --site settlement/5/2
```

### Automatic sync

Run the private server on the machine with your initialized branch. Leave it running while you play.

```sh
python3 tools/campaign_server.py build/campaigns/greypeak
```

Read the generated token privately with `cat build/campaigns/greypeak/sync.token`. The service listens on loopback only. If Teros runs on another machine, start an SSH tunnel on that machine. Replace `user@server` with your SSH destination.

```sh
ssh -N -L 8791:127.0.0.1:8791 user@server
```

- **First visit** — Choose **Server expedition** on the title screen. Enter local port 8791 and the token. The game downloads the initial campaign, creates a character and saves locally. Each server branch is for one expedition.
- **Later visits** — Load the matching character under **Saved expeditions**. Use **F → Link private campaign** to reconnect for this session. A matching bundled expedition can also link this way. **Disconnect sync** returns to local saves. Loading another save drops the connection. Keep the original local save.
- **While playing** — The server keeps a [Rust worker](CampaignDaemon.md) in memory. Every 15 game minutes by default, the game requests sector activity with a small read-only request. It reconciles automatically after a full accumulated day or at an interval with pending campaign events. F5 flushes changes sooner. Partial days carry across submissions. Only complete days trigger daily regional work. Live mode pauses while disconnected.
- **Safe updates** — Finish crossings, indoor visits, sorties and cargo journeys before submitting. In the field, escape nearby enemies first. The game permits ordinary walking during automatic advances. The client sends a complete recovery slot on durable updates and applies ordered response patches against its submitted region. Large changes can use a full response. The older manual sync command retains its one-day minimum.
- **Interrupted transfer** — Reconnect before saving again. If the server accepted that exact slot, the game replays its acknowledgement. A different branch or conflicting checkpoint stays separate. Preserve both copies for recovery. Live updates retain the current and previous generations for recovery. The original world and separate manual generations remain on disk. Back up the private branch directory and client saves.

Use a separate directory and `--port` for each concurrent campaign. Keep the token confidential. The token grants read and write access to this campaign. The client accepts only a local port, does not follow redirects and keeps credentials out of save files. The service is intended for a trusted player over loopback or SSH.

### Manual file transfer

Open the printed region in Teros. The fixture uses seed 125, 22 settler parties, a 16 × 12 atlas and day 36. Its field is near a giant spider infestation in the woods immediately south. The nearby route to another settlement follows an overland footpath. Footpaths have no freight contracts and do not create roads, road income or upkeep in the simulator. The atlas covers every sector with biome, seed, connected river banks and gathering profiles. Inactive settlements ship as compressed bundles. Exports allow up to 32 MiB and 131,072 sectors with at most 512 sectors per axis. Polar boundaries stop exploration. Longitude wraps.

Hunt the finite pack, furnish a dwelling and travel before sending the saved slot back. Save on safe surface ground in town or in an atlas sector. Copy your branch's slot to the server and run the following command.

```sh
python3 tools/campaign.py sync build/campaigns/greypeak --slot build/incoming/slot_1.json
```

Use the printed region to refresh the original expedition. Its matching world checkpoint must stay with the save. Recreating a seed on a different simulator revision can produce a different world.

### Upper floors and crossings

The settlement export adds paired stairs and a furnished upper room to completed operational inns, granaries, barns, warehouses, halls and administration buildings. A deck is still terrain code 7. The optional `bridges` array gives each deck tile a `point` and an `axis` for rendering. An x axis follows the east–west route and a y axis follows the north–south route. Characters can turn at bends and junctions.

Player improvements are private campaign state. Each home can have three upper storeys under `campaign.ow.homes`. The structure validator checks the chain of landings, kits and unique trophy custody. `campaign.ow.bridges` groups spans of up to eight tiles by settlement or absolute atlas sector. Teros handles kit consumption and actor collisions. The simulator checks new spans against checkpoint terrain for open water and dry banks. Accepted spans cannot be removed or rewritten by a later submission. Return to street level before submitting a slot. The service rejects an active upstairs session.

An aligned player deck can improve an existing open road. At a settlement, the deck must run within eight tiles of the gateway centreline and reach within 24 tiles of the gateway edge. In an intermediate wilderness sector, the deck must intersect the central square from 56 through 72 on both axes and follow a road segment. The benefit works in both directions and never stacks on a single road.

The refreshed export includes `road.bridge.base_days` and `road.bridge.saved_days`. Journeys save one day with a one-day minimum. Merchants using distance-based travel consider the reduced time when choosing routes and packing supplies. They keep the quoted duration for the return leg. Legacy fixed-step merchants keep their old timing. Workshop shipments favour these roads and can save one coin on positive freight charges. Campaign freight can also serve a destination with one unit left when the supplier can spare one and retain two. The simulator checks deliveries against committed crossings. New bridges cannot grant a benefit on a delivery submitted in the same slot.

For a focused check run `cargo test --lib campaign::expedition::` and `cargo test --lib projection::architecture::`. With a matching Greypeak checkpoint, the game repository also provides `tools/check_storeys.sh` to exercise save, simulation advance, refresh and a second visit upstairs.

### State ownership

- The campaign stores the expedition branch, generation, difficulty, household projects, claims, trophy provenance, graves and tactical exploration state under `campaign.ow`. A legacy campaign can adopt these fields at its first submission. A bound checkpoint rejects unrelated branches, missing identities and attempts to reverse permanent death mode. The receipt covers the entire submitted expedition, including changes without a commerce event.
- Each of up to three recruited companions retains their household identity but cannot work at home or be targeted in a local monster raid while reserved. An expedition death reduces the home population once and records a dated casualty. A living resident still participates in household census and aggregate subsistence. Resolve divergent home records using the previous checkpoint.
- Simulator authority covers pack losses, resident labor, assignment of existing field plots and estate payments. The game owns the physical building, individual objects, furnishings, community leases, wilderness depletion and local coin payments. The entire tactical layout stays in the private branch. An unconnected fresh simulator world does not inherit those changes.
- The [581 field goods](FieldGoods.md) connect gathering, hunting, equipment, construction and workshop donations. The seven recipes in `data/expedition_crafts.json` are shared with the game. Bone broth, trail stew, pemmican, cloth wraps, herbal dressings, splints and field kits participate in industry production and pricing using the existing byproduct and material rules.

## Start

Build the current CLI with `cargo build --release`. From the simulation checkout on your server, run the following with your own checkpoint path and a new directory for each playthrough.

```sh
python3 tools/campaign.py init build/campaigns/first --input build/day365.json --site auto
```

The command copies the checkpoint, validates and projects the region, and prints the path of `region.json`. To play a specific settlement, replace `auto` with the settlement ID. To export just a region, use the following command.

```sh
target/release/teros-simulation construction-export --input=build/day365.json \
  --campaign=auto --output=build/campaign.json
```

Observatory also offers **Download playable campaign** under a settlement's local plan on the latest indexed day. Select a retained checkpoint. An automatically rotated file might no longer match the downloaded campaign. The download contains the physical region and manifest. Keep the source world on the server. Initialize the branch from that same checkpoint before synchronization.

Open the JSON from **Ironbound → Esc → Open simulation export**. Use **F** for work, property, status and history. **M** offers timed travel or a walk. Use the keypad to walk right toward the destination and **F** to harvest at a roadside herb. Resolve reserved cargo at the destination or release it before synchronizing. **F5** saves and **F9** restores the current trip. Return outside before sending the slot back to the server.

## Synchronize

Copy the Ironbound slot from the gaming machine to the server. Each expedition uses `user://ironbound/<branch>/slot_1.json`. Older single-slot saves live in `user://ironbound/slot_1.json`. Keep existing campaign slots separate. Use the following command for each new save.

```sh
python3 tools/campaign.py sync build/campaigns/first --slot build/incoming/slot_1.json
python3 tools/campaign.py status build/campaigns/first
```

The tool stages the submitted save, advances the private world by elapsed whole game days with a minimum of one, and exports the next page around the current site. Copy the printed region file back. In the **same saved expedition**, select **F → Refresh campaign** and save again. Refresh replaces acknowledged events with a compact ledger. Reopening the region as a new character discards the current character's progress.

Each generation holds its world, projected page and the submitted pre-refresh slot when present. Files are checked by SHA-256 and `current.json` is published last under an exclusive branch lock. Repeating the same slot returns the existing generation. An older save from another branch is rejected. For an interrupted transfer, retry the same command. To switch back to the previous verified generation, run `python3 tools/campaign.py recover build/campaigns/first`. Retain the associated local slot. The helper does not delete generations. Monitor disk space and archive old generations outside the branch when needed. Never remove either generation named in the current pointer.

## Contract and limits

- The opt-in extension is `teros_adventure_v1` inside a version 1 playable region. It records world, seed, profile, day, history sequence, a digest of gameplay ledgers, a textile and infestation catalog digest, and up to 256 ordered actions per submission. Manifests are consistency checks for a trusted single-player save. They do not authenticate a remote client.
- Household money moves through the existing wallets. The regional currency check includes the player's net transfers. Workshop deliveries preserve batch origin, quality and materials. A settlement without a funded household can accept a voluntary shipment. The player sees the quoted payment before accepting.
- An established household with a recorded field can lease or sell its first field allocation. The storehouse consumes timber. A hired adult only works when available under the shared labor rules. On eligible even days a surplus food unit enters the holding, with every fifth unit retained by the settlement. A collapsed settlement or lost plot ends production. Property represents use rights on one field. It does not transfer control of the founding household or all of its livestock.
- Publication uses a private single-writer branch. Cargo reservation is local until the server validates the checkpoint. Simultaneous independent players cannot merge. Use the helper for retry-safe publication. A raw `advance` command always advances the requested number of days.
- The graphical road is a compressed corridor based on exported chunks, biomes and crossing records. It charges the quoted trip duration across forward progress. Detours cost extra time. Settlement combat, real pack kills, local harvest and the dyer's order keep their original mechanisms. Physical regions are limited to 32 sites per export. Synchronize near the edge to recenter. The client stores off-page exteriors compressed within the expedition save. Save size and active instance limits still apply.

## Checks

Run `cargo build`, `cargo test --lib campaign::tests`, then `PYTHONPATH=tools:tools/observatory python3 -m unittest test_campaign test_site_plan test_server` after the release build. Import Godot resources once in the sibling Teros checkout. Run `tools/check_adventure.sh` for the two-repository test. Set `GODOT`, `TEROS` and `SIMULATOR` to override its defaults. It creates its own fixtures, user directory and temporary slots below `build/`.

### Reference campaign

The road fixture uses seed 41, day 3, starting at Quiet holt (`settlement/0/10`). It has 12 connected settlements and 11 roads. Quiet Holt can receive alder wood from `settlement/10/13`. The freight check starts at `settlement/11/4` and delivers one alder log to `settlement/19/1` in three days. The recipient has no funds for a reward. Campaign exports now include the neighboring terrain in each settlement, so byte hashes differ from earlier pages. Regenerate with the exact flags in the check before comparing. The fixture is generated under the ignored build directory to keep large native histories out of source control.

### Wilderness landmarks

Campaign export derives `atlas.landmarks` from the full settlement index and terrain seeds. Each town has first claim on one unoccupied neighbouring sector in seeded order, wrapping longitude. Crowded towns can have no available site. The absolute sector key identifies the site across campaign pages. Each record carries a sponsoring town, name, kind, occupant and local rumour. Water edges distinguish mills from towers.

The seed sets floor count. In infestation-enabled worlds, the simulator registers occupied landmarks in `infestations.packs`. The `landmark` field identifies the sector. The host's `pack` points back to that record. The tactical member list spans all floors and excludes duplicate settlement encounters. Older worlds enroll existing groups when simulation resumes. Worlds without infestations use the weekly food-surplus model with the same physical limits and multiple migrations. They have no regional militia hunts.

Bandits and skeletons use `data/landmark_species.json`. They start in structures, with the same threat-based hunting, prey debits, meal storage, foraging, starvation and reproduction as other packs. Strength tracks threat and hunger. Surviving groups need at least two members and sustained feeding to grow. Each seeded site has a radius of 6–9 tiles and 1–4 floors. Capacity equals (radius − 1) × floors, from 5 to 32 inhabitants. Pre-existing excess occupants can remain but cannot breed above that limit. A player clears a landmark in person, then submits `ow.poi_defeats` keyed by member ID. Sync charges each loss to its pack once.

Each week every well-fed group of at least four can send half its members, up to four, to one vacant site within twelve sectors. Resolve shortest distances first, then larger groups and stable pack and site order. A destination can accept only one group. New arrivals cannot leave in the same pass. An occupied structure can shelter species outside their ordinary wilderness spawning biomes. The parent pays departures, and the arriving group receives a new pack ID. A vacant site stays empty without a source population. These packs and their extinction records count toward the configured regional pack limit. At that limit, new settlement of vacant sites pauses.

Run `cargo test --offline --lib -- infestations:: campaign::occupation` and the game's `tools/check_occupation.sh` with matching binaries to check predation, food consumption, casualty reconciliation and migration.


### Military and civilian expansion

Once per week a town with at least eight residents, one day's food and no distress can commit two named workers to a landmark hunt within two sectors. The action shares the resident labor budget with other work. An accepted patrol kills one occupant and records the workers, day and town. The last militia kill permanently seals the site against immigration. Ordinary player kills and natural extinction leave vacant sites available. The seal does not block a player from investigating clues.

Frontier households review settlement opportunities weekly. A stable, independent settlement with at least twelve inhabitants and seven days of food can offer a known viable adjacent sector to a household of at most one third of its population. Existing relocation needs take priority. One consenting household per home per review day can leave with its actual assets, subject to route and ration checks. Travel, camp construction and abandonment still use the frontier scheduler.

Stable or growing settlements with housing for everyone qualify as villages at twelve residents and towns at thirty. Every thirty days an independent settlement of at least sixteen with a week's provisions can allocate three workers for a single expedition. A distressed target within two sectors must be at least three to one outnumbered. Municipal controllers, active claims and occupying groups exclude a target. Military control prevents independent expansion. It ends if the parent falls, the site enters ruins or civilian polity control takes precedence. A later expedition can raze an abandoned holding. The existing ruin transition records the date and cause and preserves the layout for weathering and refounding.

Campaign exports add optional atlas.camps by sector and atlas.towns by settlement ID. Children are living residents under sixteen. Arrivals count adults who predate the settlement and are outside its founding roster where known. Established starts without founder records report zero arrivals. These are current census counts. They do not accumulate historical moves.

### Frontier simulation and expedition receipts

The Greypeak and Quiet Holt examples require matching game and simulator versions. A newly exported atlas can include the following records.

| Record | Source and behavior |
| --- | --- |
| `charters` | One offer per active adjacent travel leg. The household must have a living adult and a funded wallet. The fee of 4–12 coins moves into escrow. A completed escort pays out and reduces fatigue. A departure, expiry or lost leader refunds an open offer. |
| `camps[sector].survey` | The same terrain survey reserves paths, entrances, shelter plots, a well and storage for the future settlement. Construction stages use recorded deposits and labor. The deed check protects player parcels during changes. |
| `families` | Stable person IDs connect travelers and later town residents. Kinship, age, fatigue, available supplies and player assistance drive contact options. |
| `districts` | Each eight residents support another specialty, up to eight distinct products. Expansion waits for existing construction to finish. Workers gather or consume actual resources. Two construction stages precede production. Road merchants consider district inputs and exports. |
| `armies` and `war_reports` | Forces muster, march along traversable sectors, besiege, occupy or withdraw. Every day requires eligible named workers and food. Available axes contribute equipment strength. A garrison keeps one worker deployed. |
| `recovery` | Former names, household claims, displacement, control changes and monument records remain in the world. The page includes all recorded events and flights in descending date order, plus memorial makers. |

Military dispatch uses the monthly eligibility rules above. A siege first gathers defenders. A superior defense can repel the attackers. A hungry or heavily outmatched town can surrender. Otherwise the assault resolves after four siege days. A garrison holding an abandoned settlement for at least seven days since capture can raze it. A displaced household weighs known safe hosts and a return to a remembered, watered ruin. Reclamation still requires ownership clearance, an actual claim, supplies and labor.

Expedition orders use the existing revision, acknowledgment, branch and replay checks. The client journals escorts, settler assistance, military decisions and resistance separately. A rejected submission rolls back changes to the households, commerce, industry, military and recovery ledgers. A player can issue one distinct intervention per column per watch and organize once per occupation. Military orders resolve on the next campaign advance. A populated settlement with an adult organizer gains one point of support per week of occupation. Player organizing adds two. Four points release military control and the garrison withdraws on its next check.

A field save keeps its home settlement compressed. Sync reads harvest and textile receipts from that archived town, ignores its stale pack counts and applies the active sector’s kill ledger. Reloading the response updates the suspended settlement while retaining the live position and party. An expedition on a newly founded site can enter it through Wilds.

Escorts require a recorded crossing to a rally point eight tiles from entry. The game handles tactical movement. The simulator checks the crossing span, charter and fee. Personal barter tracks two slots per person by stable identity. Each slot can exchange food for building supplies or vice versa once per census day. District trades use sequenced campaign events and check local funding, demand and stock before committing.

Sorties bind opponents to the named workers in the besieging column. A retreat preserves partial losses. Defeated volunteers need three days of recovery. A siege evacuation prompts household votes first. Without established households a displaced cohort may take a provisioned route. A blocked evacuation buys a watch for a different response.

For scoped verification use the campaign unit filters for charters, plots, settlers, districts, armies, frontier, recovery and expedition receipts. Also check the matching migration, physical layout, industry and displacement tests when those files change. The game repository includes the corresponding headless checks and a save-to-simulator round trip in `tools/check_occupation.sh`.

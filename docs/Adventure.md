# Running a private adventure branch

Use a completed checkpoint from the simulator. A world generated with `--landscape=living_v3` has persistent settlement plans and named artifacts. For a new interactive test, seeds 41 and 73 in [the reproducible check](../tools/check_adventure.sh) cover connected established settlements and founder households respectively. The simulator never launches Godot.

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

Copy the Ironbound slot from the gaming machine to the server. Its Godot path is `user://ironbound/slot_1.json`. Keep existing campaign slots separate. Use the following command for each new save.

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

The road fixture uses seed 41, day 3, starting at Quiet holt (`settlement/0/10`). It has 12 connected settlements and 11 roads. The four-day route to `settlement/2/2` carries clay. The expected page SHA-256 for this revision is `d4817d57d18a4ff9023d087a4150c17a65efc1b288b51041e41670555fc653a9`. Regenerate with the exact flags in the check before comparing. The fixture is generated under the ignored build directory to keep large native histories out of source control.

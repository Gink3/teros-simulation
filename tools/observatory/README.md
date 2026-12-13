# Teros Observatory

Run the dashboard on the machine doing the simulations. Only the
`teros-simulation` checkout is needed. Python 3.10+ uses its standard library.
Build the Rust engine once for generation and validation. No browser dependencies,
Godot, or external database are required on the server.

## Start on Linux

These examples assume a clone at `~/teros-simulation`. Keep the database and
runs outside the checkout so updating the repository leaves them in place.

```sh
cd ~/teros-simulation
cargo build --locked --release
mkdir -p ~/teros-data/runs
python3 tools/observatory/server.py --db ~/teros-data/results.sqlite serve --watch ~/teros-data/runs
```

Alternatively install this user service **instead of** running the foreground command.
Adjust the checkout and Python paths in the unit if necessary.

```sh
cd ~/teros-simulation
mkdir -p ~/teros-data/runs ~/.config/systemd/user
cp tools/observatory/teros-results.service ~/.config/systemd/user/
systemctl --user daemon-reload
systemctl --user enable --now teros-results.service
journalctl --user -u teros-results.service -f
```

For unattended service after logout, a Linux administrator can enable user
lingering with `loginctl enable-linger "$USER"`. The base unit runs the viewer and indexer. Use the optional override below to run simulations from the browser.
After code updates rebuild the engine and restart the user service.

## Connect privately

On your laptop, replace the SSH destination with your account and server.

```sh
ssh -N -L 3000:127.0.0.1:3000 user@your-server
```

Visit [http://127.0.0.1:3000](http://127.0.0.1:3000) while the tunnel is open.
Use a different first port if 3000 is busy locally. The server listens only
on loopback. It has no account system. Other users with local access to that
machine can also read results. Keep it behind SSH or an authenticated reverse
proxy with TLS. Never forward the unauthenticated listener to the public internet.

## Enable simulation controls on Linux

By default the Server tab shows host metrics and all writes are disabled.
To let the dashboard launch the Rust simulator, set up a private bearer token
on the server. Use a dedicated unprivileged account. The commands below keep
the token outside the repository and refuse to overwrite an existing token.

```sh
mkdir -p ~/teros-data/runs
(umask 077; set -C; python3 -c 'import secrets; print(secrets.token_hex(32))' > ~/teros-data/control.token)
```

For the systemd user service installed above, add the optional override.

```sh
cd ~/teros-simulation
mkdir -p ~/.config/systemd/user/teros-results.service.d
cp tools/observatory/controls.conf ~/.config/systemd/user/teros-results.service.d/
systemctl --user daemon-reload
systemctl --user restart teros-results.service
```

For a foreground session use this command instead of the read-only command.

```sh
cd ~/teros-simulation
python3 tools/observatory/server.py --db ~/teros-data/results.sqlite serve \
  --watch ~/teros-data/runs --token-file ~/teros-data/control.token
```

Connect via the SSH tunnel above. Read the token from your private server
session and enter it in **Server → Control token**. It remains in that page
until cleared or reloaded. Keep the token private. Anyone holding it can
launch potentially expensive jobs. Restart the service after rotating it.
Read access to data and server metrics still relies on the private network.

Select **New simulation**, choose a unique run name and settings, then
**Generate and start**. Closing the browser leaves the server job running.
Only one managed simulation can run per database. Existing CLI simulations
remain independent. Use **View results** once a checkpoint is indexed.

* **Pause** interrupts the current interval. **Resume** continues from the
  last completed save, regenerating the opening if needed. A service restart
  leaves interrupted jobs paused. Lower checkpoint intervals reduce lost work
  and increase serialization, validation and indexing costs.
* The save count includes the latest world. The MiB budget bounds retained
  simulator saves per job. Allow temporary space for another save up to that
  limit plus SQLite, its journal and any independent runs. If a single save
  outgrows the budget, resume with a larger budget. The budget does not limit
  RAM or CPU. Large settings can exhaust host resources.
* Managed folders contain recovery metadata. Leave their files, location and
  database together. The worker uses Linux process controls, advisory locks
  and hard links. Choose a local filesystem. Keep the managed job database
  and data directory private. Back up both while the server is stopped.
* **Server** samples host RAM, free disk, one-minute load, worker resident
  memory and peak memory. Throughput uses elapsed active time. Estimated time
  remaining assumes that pace continues. Later days may cost more. Host
  figures come from Linux and can differ from container quotas. Per-job
  measurements apply only to managed simulations.

## Explore the results

The overview timeline rewinds the atlas, settlement inspector and table.
Use the slider for individual retained days or play through samples. Weekly
and monthly steps advance to the next available sample at least 7 or 30 days
later, ending at the latest day. The **Checkpoints** option selects imported
full saves. Terrain is the world's static atlas. Historical roads use saved
road membership and known paths. The **Forage** layer shows local settlement
stocks. Purple circles on **Wildlife** scale with animals per chunk at full
checkpoints. Intermediate history samples have no animal coordinates.
The top totals, charts and other tabs describe the latest indexed world.

See [Population](population.md) for the family tree, migration and mortality
records and [Economy](economy.md) for settlement food accounts and trade.
Existing databases upgrade in place. Reimport older saves manually to add
details or leave them in the watched directory for automatic reindexing.
Historical days already lost to retention cannot be inferred.

## Run an example from the CLI

Use a fresh run directory per independent simulation, including diverging
branches with identical seeds. Names allow letters, digits, underscores and
hyphens, starting with a letter or digit, at most 80 characters.

```sh
cd ~/teros-simulation
exe=target/release/teros-simulation
run=~/teros-data/runs/amber-vale
mkdir "$run"
"$exe" generate --landscape=living_v3 --seed=73 --scope=region \
  --width=24 --height=14 --width-km=384 --biome=mixed \
  --settler-parties=24 --output="$run/start.json"
"$exe" advance --input="$run/start.json" --days=365 \
  --checkpoint-directory="$run/checkpoints" --checkpoint-interval=30 \
  --checkpoint-keep=2 --output="$run/world.json"
```

The simulator creates the checkpoints directory itself. For a continuation use
a fresh checkpoint directory and output, then import those files under the
same run name. For example, to index an existing save or a batch of checkpoints
on the server, even while the viewer is running, use

```sh
python3 tools/observatory/server.py --db ~/teros-data/results.sqlite import amber-vale "$run"/checkpoints/day-*.json "$run/world.json"
```

## What is retained

* The watcher checks `runs/<name>/checkpoints/day-*.json`,
  `runs/<name>/day-*.json` and `runs/<name>/world.json` every 30 seconds.
  Set `--interval 5` for more frequent scans. Only point it at trusted local
  simulation output. A visible browser refreshes its index every 15 seconds.
  Updates follow saved checkpoints, with no connection to the running engine.
* Each changed export goes through the Rust validator. A failed import leaves
  the previous dashboard available. The server reads a full JSON world in
  memory during import. Allow RAM for the simulator, validator and indexer.
  Keep enough checkpoints for validation to finish before rotation. Snapshots
  already discarded before indexing cannot be recovered.
* SQLite stores a time series and compressed layers for recorded days plus the latest map,
  settlement detail and retained event window. Backfills update overlapping
  samples. Missing intervals on charts are joined by straight lines. CSV exports
  contain the actual sampled days. The food series sums settlement reserves,
  excluding carried provisions. Population includes people outside settlements.
  Harvest is cumulative food on recorded plots. Compare runs uses each latest
  day, which can differ. Terrain shading interpolates cell values for display.
* Raw saves remain separate. The database alone cannot resume a simulation.
  Checkpoint rotation does not delete indexed history. Disk use for samples
  grows with recorded days. Use SQLite's backup API or `.backup` when live.
* Read-only JSON endpoints are `GET /api/runs` and `GET /api/runs/<name>`.
  The latter's series columns are day, population, meals stored, inhabited sites.

Fetch an indexed map with `GET /api/runs/<name>/frames/<day>`. Server health
and managed jobs are at `GET /api/status`. Only `POST /api/jobs` changes jobs.
It requires a bearer token and JSON with an action of `start`, `pause` or
`resume` and a run name in `name`. See `jobs.py` for allowed start parameters.

Run the integration checks from the repository root after building release.

```sh
python3 -m unittest discover -s tools/observatory
```

For an optional end-to-end test with Playwright for Python and Chromium installed,
run `python3 tools/observatory/check_browser.py`. It uses an isolated database,
an ephemeral local port and a temporary token. It exercises both desktop and
phone layouts without touching the installed service.

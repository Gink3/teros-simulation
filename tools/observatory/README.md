# Teros Observatory

Run the read-only dashboard on the machine doing the simulations. Only the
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
lingering with `loginctl enable-linger "$USER"`. This unit runs only the
viewer and indexer. Start each simulation independently, for example in tmux.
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

## Run an example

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
* SQLite stores one row per run and sampled day plus the latest compressed map,
  settlement detail and retained event window. Backfills update overlapping
  samples. Missing intervals on charts are joined by straight lines. CSV exports
  contain the actual sampled days. The food series sums settlement reserves,
  excluding carried provisions. Population includes people outside settlements.
  Harvest is cumulative food on recorded plots. Compare runs uses each latest
  day, which can differ. Terrain shading interpolates cell values for display.
* Raw saves remain separate. The dashboard database cannot resume a simulation.
  Checkpoint rotation does not delete indexed history. Disk use for samples
  grows with recorded days. Use SQLite's backup API or `.backup` when live.
* Read-only JSON endpoints are `GET /api/runs` and `GET /api/runs/<name>`.
  The latter's series columns are day, population, meals stored, inhabited sites.

Run the integration checks from the repository root after building release.

```sh
python3 -m unittest discover -s tools/observatory
```

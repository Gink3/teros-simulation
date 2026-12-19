# Teros Observatory

Run the dashboard on the machine doing the simulations. Only the
`teros-simulation` checkout is needed. Python 3.10+ uses its standard library.
Build the Rust engine once for generation and validation. No browser dependencies,
Godot, or external database are required on the server.

* [Daily telemetry](telemetry.md) covers live activity, alerts and performance.
* [World explorer](explorer.md) describes map layers and settlement inspection.
* [Comparison lab](lab.md) explains synchronized maps, overlays and paired statistics.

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

## Follow a player campaign

On the campaign host, select the private branch directory that contains
`current.json`. For example, to follow a branch at `~/teros-data/branch`, run

```sh
python3 tools/observatory/server.py --db ~/teros-data/results.sqlite serve --campaign ~/teros-data/branch
```

Open **Live** in Observatory. This also works with an empty results database.
Only enable it for trusted viewers. Everyone who can read this Observatory can
see the player's sector, named residents and local activity via `/api/live`.
The browser cannot choose a branch or advance the world.

While visible, the tab checks every five seconds. A pulse refreshes the clock,
sector and up to 128 residents per zone. Select a resident to filter choices.
Nearby groups show up to 64 traveling parties with their destinations and
provisions, plus up to 72 animal and monster groups with regional headcounts.
These totals can exceed the number of creatures visible on screen.

An amber timestamp marks two minutes without a fresh observation. Pausing or
playing slowly can also cause this. If the campaign becomes unavailable, the
last known data stays visible with a warning. Failed polls back off to once
per minute. A damaged activity sample leaves the committed report accessible.
Worker memory and cumulative CPU time are available on Linux with readable procfs.
The disk figure measures the current generation alone.

Each durable live update emits a checksummed `report.json`. It includes the
population and food totals, up to 64 settlements including the current town,
48 recent events and 256 recent named decisions with recorded option weights.
Legacy saves gain reports on their next live update. Observatory reads these
summaries and the latest matching `activity.json`. The retained saves table
follows the current save's parent chain through up to eight generations, so
a rollback excludes abandoned timelines. It stops at the first unavailable
report. Separate report and sample tags avoid retransmitting unchanged data.
This view never opens the world or player save.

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
Use **View results** once a checkpoint is indexed.

### Run several simulations

In **Server → Run queue**, set **Max parallel runs** and click **Apply** with
the control token entered. The default is 1. The setting accepts 1–32 and
persists across restarts for this database and run directory. This limit
applies to Observatory jobs only. Independent CLI processes are outside it.

* When all slots are occupied, **Add to queue** reserves the run name and
  settings. The oldest waiting job starts when a worker finishes, fails or
  finishes pausing. Increasing the limit fills available slots immediately.
  Lowering it leaves active jobs running until enough slots are free.
* **Remove from queue** moves a waiting job to Paused without deleting saves.
  **Resume** or **Requeue** sends it to the back of the queue. Each job has its
  own progress, estimated time, save budget and pause control.
* On restart, previously waiting jobs start automatically in queue order.
  Interrupted active jobs stay paused until explicitly resumed.
* Start with a small limit. Concurrent simulations share CPU, RAM and disk.
  Budget space for each run's retained and temporary saves and allow memory
  for overlapping validation and indexing. Combined speed sums the active
  jobs' average days per second.

### Compare a batch

With controls enabled, open **Server → New batch** and name the experiment.
Give each configuration a unique name and enter comma-separated seeds
(0–2147483647, unique within that configuration). Choose **Duplicate last
configuration** to keep the same seeds while changing a setting, such as
biome. For a fair comparison, keep the target day and seed list consistent.

* Queue 2–100 runs per batch. Names start with a letter or digit and allow
  letters, digits, hyphens and underscores. Batch names allow 76 characters
  and configuration names allow 80. The queue assigns names such as
  `climate-001` in configuration and seed order. Invalid settings or a name
  collision reject the entire submission.
* Check the combined save budget before submitting. Reserve extra space for
  temporary files and the results database. Runs share the normal parallel
  limit. You can pause or resume individual members. A failed run leaves the
  others in the queue.
* Open **Compare runs** and choose the batch to see each run's latest
  checkpoint. Select a metric to compare the mean and range for each
  configuration. Only completed runs at their target day count. The view
  flags different target days or seed sets. Click an indexed run to inspect
  it or use **Export batch CSV** for all settings, states and metrics.
  Members without a checkpoint have blank result fields.

The authenticated `POST /api/jobs` accepts a batch as JSON (up to 64 KiB).
For example, this request queues four runs using defaults for omitted settings.

```json
{
  "action": "batch",
  "name": "climate",
  "variants": [
    {"label": "forest", "seeds": [42, 43], "config": {"biome": "forest", "days": 365}},
    {"label": "desert", "seeds": [42, 43], "config": {"biome": "desert", "days": 365}}
  ]
}
```

`GET /api/batches` returns saved batches and their latest results, including
when the same database is reopened with controls disabled.

### Checkpoint and resource behavior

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

## Appearance

Use the moon or sun button in the header to switch between light and dark mode.
Observatory initially follows the device color scheme and remembers your
selection in this browser. No control token is needed.

## Explore the results

**Follow live** tracks the most recent indexed checkpoint. Turn it off to
hold a view while the simulation continues. Scrubbing or playing history
automatically disables following. **Latest** jumps to the most recent loaded
checkpoint. Re-enable **Follow live** to fetch updates.

The overview timeline rewinds the atlas, settlement inspector and table.
Use the slider for individual retained days or play through samples. Weekly
and monthly steps advance to the next available sample at least 7 or 30 days
later, ending at the latest day. The **Checkpoints** option selects imported
full saves. Terrain is the world's static atlas. Historical roads use saved
road membership and known paths. The **Forage** layer shows local settlement
stocks. Purple circles on **Wildlife** scale with animals per chunk at full
checkpoints. Intermediate history samples have no animal coordinates.
The counters under the slider show the selected day. Births and deaths
count dated person records since day zero. The top totals, charts and other
tabs describe the latest loaded checkpoint.

Select a settlement and expand **Settlement history** to see observed changes
to population, status, structures and fields. Select a row to rewind the map.
The history selector pages through 2,000 frames at a time. The first and
last observations in a window are included even if nothing changed. Gaps
between observations can hide intermediate changes.

### World checks

**World checks** evaluates the selected checkpoint against editable ranges
and lists all indexed runs in descending order of flagged checks. Pick a
run to investigate. **Only flagged** filters the list. **Export checks**
downloads all runs, raw measurements, limits and statuses as CSV. Limits
apply across runs in this browser and can be restored to their defaults.

* The default thresholds are exploratory. Choose bounds suited to the age,
  region and scenario before judging an experiment. A run in progress may
  appear beside a finished one. Compare their days.
* A blank minimum or maximum leaves that side unbounded. With both blank,
  a value is reported without a flag. Unknown measurements never trigger a
  flag. A world with no occupied sites has unknown settlement stress.
* Water describes catchment access. Road access requires a positive-condition
  direct road between inhabited sites. Food capacity compares the recorded
  estimate with current residents. Empty stores alone do not prove starvation.
* Region density includes water area. Wildlife persistence uses the species
  present in the cohort records as the denominator. Origin diversity counts
  declared backgrounds of surviving founders, without inferring their
  current beliefs or extending these traits to their children.

See [Population](population.md) for the family tree, migration and mortality
records and [Economy](economy.md) for settlement food accounts and trade.
Existing databases upgrade in place when the new server starts. The watcher
reindexes available unmanaged files. To refresh completed managed runs,
import the retained saves under the same name using the command below, with
the actual paths to the managed `day-*.json` or `world.json` files.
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
  The watcher reads files. Managed jobs also provide live daily telemetry.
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
  The additional `trends` array holds dated observations for the lab and replay.
  `info.quality` holds the latest raw checks. The settlement history endpoint
  `GET /api/runs/<name>/development/<encoded-site-id>/<end-day>` returns
  observations from up to 2,000 frames ending on or before that day.

Fetch an indexed map with `GET /api/runs/<name>/frames/<day>`. Server health
and managed jobs are at `GET /api/status`. Only `POST /api/jobs` changes jobs.
It requires a bearer token. Send `{"action":"configure","concurrency":2}` to set
the parallel limit. Job actions `start`, `pause`, `dequeue` and `resume` require
a run name in `name`. See `jobs.py` for allowed start parameters. Status returns
`running` and `queue` as ordered name lists, `concurrency` as the configured
limit and `queue_position` on waiting jobs (one-based). The legacy `active`
field contains the first running name or null.

Run the integration checks from the repository root after building release.

```sh
python3 -m unittest discover -s tools/observatory
```

For an optional end-to-end test with Playwright for Python and Chromium installed,
run `python3 tools/observatory/check_browser.py`. It uses an isolated database,
an ephemeral local port and a temporary token. It exercises both desktop and
phone layouts without touching the installed service. Run
`python3 tools/observatory/check_lab.py` for the matched-seed and map tests.

### Sync one player campaign

On a managed living_v3 run, put the matching Teros save in
`runs/<name>/player/slot_1.json`. Use a private server-side directory and
replace the slot atomically, or mount the game's saves directory there.
Symlinks are refused. The server checks this location at each checkpoint
before starting the next advance. The slot stays outside the results index
and checkpoint rotation. No save is sent over the network by the game.

Use one campaign per run. The simulator applies each cumulative increase
once, even if the same file stays in place. An invalid or conflicting save
stops the advance and preserves the previous checkpoint. Correct or remove
the slot before resuming. For an older campaign, refresh the settlement
from a newly exported plan and save again before enabling sync.

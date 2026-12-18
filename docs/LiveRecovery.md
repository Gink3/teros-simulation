# Recovering a live campaign

Each successful live sync captures the complete world, playable region, Observatory report and original submitted player slot with its ordered event batch. The campaign stores their SHA-256 digests in `current.json` and mirrors that pointer in `committed.json`. The server checks these files on startup. If the newest live world, region or report is damaged, it reruns the saved batch once from the parent world using a fresh worker. It accepts only byte-identical results, keeping the original revision and event acknowledgement. This runs during recovery, with no extra simulation ticks during normal play.

Stop the server before manual recovery. Back up the campaign directory and matching Godot save. Run the following from the simulator repository, substituting your actual campaign directory and simulator binary.

```sh
branch=/path/to/campaign
python3 tools/campaign.py status "$branch"
python3 tools/campaign.py replay "$branch" --exe target/release/teros-simulation
```

`replay` verifies a healthy generation or repairs damaged outputs. A lost slot requires the original submitted bytes via `--slot /path/to/submitted.json`. A newer player save will fail the digest check. `resume` performs the startup checks and repairs without rerunning a healthy generation. If the parent world is unavailable or the engine build has changed, restore from backup or choose an earlier snapshot explicitly. The server does not silently discard confirmed actions.

```sh
python3 tools/campaign.py recover "$branch"
# Alternatively, select a previous or history generation listed in current.json
python3 tools/campaign.py recover "$branch" --generation "$generation"
```

The former current generation becomes the previous one. Reopen the matching player save before continuing. A recovered snapshot may lack a retained parent for replay.

## Resource settings

Set these environment variables before launching the campaign server.

| Variable | Default | Range | Effect |
| --- | --- | --- | --- |
| TEROS_LIVE_NICE | 5 | 0–19 | Larger values reduce CPU priority for the Rust worker under contention on Linux. Zero leaves inherited priority unchanged. |
| TEROS_LIVE_SNAPSHOTS | 3 | 2–8 | Maximum retained generations including the current and previous saves. |
| TEROS_LIVE_MIB | 256 | 16–8192 | Combined snapshot target in MiB. Current and previous always survive even if together they exceed this target. |

Allow extra disk space for staging a complete new generation. Retention removes expired live artifacts after publication. Offline CLI generations, unrelated files and interrupted writes outside the retained chain can occupy additional space. Keep independent backups for long campaigns.

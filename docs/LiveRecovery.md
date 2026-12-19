# Recovering a live campaign

Each successful live sync captures the complete world, playable region, Observatory report and original submitted player slot with its ordered event batch. The campaign stores their SHA-256 digests in `current.json` and mirrors that pointer in `committed.json`. The server checks these files on startup. If the newest live world, region or report is damaged, it reruns the saved batch once from the parent world using a fresh worker. It accepts only byte-identical results, keeping the original revision and event acknowledgement. This runs during recovery, with no extra simulation ticks during normal play.

New pointers include a checksum of the generation records. A damaged or incomplete primary pointer can be restored from its mirror even when it still parses as JSON. Older unchecksummed manifests remain readable. Each new generation also contains a checksummed `.campaign-index.json` describing its original snapshot chain. Keep this small file when copying the folder.

Each publication syncs the staged files and renames the entire directory into place before switching the primary pointer. An interrupted publication leaves a small transaction record. On restart the server uses the committed pointer to discard unpublished data or finish retiring expired generations. It leaves unrelated files in expired directories alone. Reserve `.campaign-stage`, `.campaign-pointer.tmp` and `.campaign-pending.json` for the server. The read-only `status` command validates the current generation without running cleanup.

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

## Losing both pointers

If both root pointers are unusable, stop the service, copy the branch for safekeeping and choose a generation explicitly. The launcher refuses to initialize over existing regional saves. Find the available indexes with `ls -lt "$branch"/*/.campaign-index.json`. Read each index’s `current.day`, `current.sequence` and `current.branch` to identify the desired save. Use its 32-character directory name as the generation.

```sh
python3 tools/campaign.py recover "$branch" --generation "$generation"
```

The command checks the index, directory identity and snapshot files before restoring both pointers. It includes only healthy ancestors still on disk. More recent generations outside the restored chain remain untouched. A pending publication, a missing index on an older save or damage to the selected files requires resolving the interruption or restoring a separate backup. Never delete an existing Godot character to force a match.

## Resource settings

Set these environment variables before launching the campaign server.

| Variable | Default | Range | Effect |
| --- | --- | --- | --- |
| TEROS_LIVE_NICE | 5 | 0–19 | Larger values reduce CPU priority for the Rust worker under contention on Linux. Zero leaves inherited priority unchanged. |
| TEROS_LIVE_SNAPSHOTS | 3 | 2–8 | Maximum retained generations including the current and previous saves. |
| TEROS_LIVE_MIB | 256 | 16–8192 | Combined snapshot target in MiB. Current and previous always survive even if together they exceed this target. |

Allow extra disk space for staging a complete new generation. Retention removes expired live artifacts after publication. Offline CLI generations, unrelated files and debris from older server versions can occupy additional space. Keep independent backups for long campaigns.

# Private campaign worker

The campaign server runs one `teros-simulation daemon` child. The child has no listener and blocks on standard input between requests. No timer, rendering loop or GPU is involved. Closing the pipe exits the worker. Its commands accept local file paths, so only the trusted server should write to this pipe.

The server owns the clock, branch lock and current generation pointer. The worker holds one validated `NativeDocument`, including the compressed historical census. A generation identifies one immutable world. The server must assign fresh IDs and verify the branch files before use.

## Protocol version 1

Send a single JSON object per line, including a newline within 65,536 bytes. Read exactly one JSON response line before sending the next request. The `capabilities` command advertises `protocols.campaign_daemon`.

Warm the cache without moving the clock.

```json
{"input":"branch/a/world.json","generation":"a"}
```

Observe a sector between regional advances. Use the absolute sector coordinates and current player clock. The response includes `zones` with the same activity format as `atlas.live_zones`. This request reads the cached world and writes no files.

```json
{"input":"branch/a/world.json","generation":"a","clock":3600,"center":[5,2]}
```

Apply the matching expedition save, advance completed days and export a new campaign page to a private staging directory.

```json
{"input":"branch/a/world.json","generation":"a","next":"b","slot":"stage/slot.json","output":"stage/world.json","page":"stage/region.json","site":"settlement/5/2","days":0,"clock":3600,"seconds":3600}
```

- `days` counts whole regional days. Zero permits subday actions without a daily production, food or population step.
- `clock` is the absolute player clock in seconds. If provided, it must match the slot. The server carries the fractional day remainder `seconds` (0 to 86,399) between requests. Nearby activities use the hour in the player's clock.
- `site` must match the suspended or active settlement in the save. Both output paths must be fresh. The published input generation stays unchanged.
- Success returns `{"ok":true,"day":36,"reused":true}`. The worker now caches generation `b`. Before publishing, the server verifies the campaign acknowledgement and persists both files together under its branch pointer.
- Failure returns `{"ok":false,"error":"..."}`. Discard the staging directory. A failed mutation drops its draft. A generation mismatch, including a rolled-back publication, reloads the committed input. An invalid frame length, truncated request or broken pipe ends the session. Restart from the last committed generation.

To verify this worker locally, run `cargo build --bin teros-simulation` and `python3 tools/test_campaign_daemon.py`. This exercises warm reuse, rollback after a late write error, zero-day updates, active zone projection and cold CLI equivalence.

## Live encounters and monitoring

Clients requiring local encounters check `protocols.live_encounters` version 1. Each zone projection includes nearby traveling parties and wildlife. A live commit also exports the request ledger in `campaign.requests`. The server can supply a fresh `report` output path for an Observatory summary in the same staging directory. A failure writing that report aborts publication.

The worker retains one observation for the current sector and generation. Repeated pulses there update the displayed hour and shift without scanning the world again. A sector change replaces the observation, and a campaign advance or reload discards it. Nearby reports follow the town schedule with work at 06:00, social time at 17:00 and rest at 21:00. Regional shifts run from 06:00 to 18:00. Household counts include living members still present, and current labor claims take precedence over generic travel descriptions.

The Python service replaces one `activity.json` on each successful new observation or commit. This optional file holds the clock, generation, zone projection, processing latency and, on Linux where available, cumulative worker CPU seconds and resident KiB. Observatory ignores observations from another generation. No sampling thread wakes the worker. Keep the branch directory private.

See [live recovery](LiveRecovery.md) for replay, retention limits and worker priority.

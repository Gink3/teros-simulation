# Daily telemetry

Open **Server** and expand the daily summary for a managed simulation. The
server samples the simulator's output after each completed day. The visible
Server tab polls about every 2.5 seconds. Maps and detailed records use the
indexed checkpoints, so they can trail the live summary.

* **Live** marks observations beyond the last save. If a run pauses or fails
  before its next save, Observatory rolls those observations back with the
  simulation. **Recorded** means the observation is at or before a save.
* The graphs cover the last 60 observed days. Speed measures the time between
  daily messages, excluding checkpoint work between engine invocations.
  It can fluctuate with scheduling and buffering. Use the main job rate for
  average throughput including checkpoint work. Worker RAM is the resident
  memory of the simulator process at sampling time.
* Food is the sum of settlement reserves. The site count includes only
  populated settlements. Neither measure includes traveling groups' stores
  or camps outside the settlement census.
* Recent events show up to eight major receipts, including births, migration,
  settlement founding and starvation when recorded. This selection uses the
  engine's bounded recent receipts and can omit events on busy days.
* Observatory highlights the latest alert and retains five per run. It flags
  population reaching zero, changes of at least 25% over one day or a full
  30-day period ending on a multiple of 30, and starvation or famine reports.
  These are signals for investigation. A small founding population can trigger
  a large percentage change with a single birth or death.

Telemetry requires a rebuilt Rust binary and a service restart. Older binaries
continue to report progress. The server checks the `telemetry` protocol in
`capabilities` at startup. Unmanaged runs can emit the same JSON lines using
`advance --telemetry`, but only managed workers send them to Observatory.

Each `SETTING_TELEMETRY` line contains day, population, stored food, occupied
settlement count, famine report count and a short list of major events. No
additional simulator saves are written. The rolling window is persisted in
job metadata at each checkpoint. In `GET /api/status`, the job's
`telemetry.series` rows contain day, population, meals, inhabited sites,
days per second and resident bytes. Speed is null on the opening observation.

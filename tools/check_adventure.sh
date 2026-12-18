#!/usr/bin/env bash
# Reproduce the physical road, property and dated ruin checks from real Rust saves.
set -euo pipefail
cd "$(dirname "$0")/.."
engine="$(realpath "${SIMULATOR:-target/debug/teros-simulation}")"
game="$(realpath "${TEROS:-../Teros}")"
godot="${GODOT:-godot}"
mkdir -p build
directory="$(mktemp -d "$PWD/build/adventure.XXXXXXXX")"
echo "Fixtures and logs in $directory"
cd "$directory"
export HOME="$directory" XDG_CONFIG_HOME="$directory/config" XDG_DATA_HOME="$directory/data" XDG_CACHE_HOME="$directory/cache"
function project_site() {
    "$engine" construction-export --input="$1.json" --campaign="$2" --output="$3.json"
}
function advance_world() {
    local extra=()
    if [[ $# == 4 ]]; then extra+=(--player-save="$4.json"); fi
    "$engine" advance --input="$1.json" --days="$2" --output="$3.json" "${extra[@]}" >"$3.log" 2>&1
    "$engine" validate --input="$3.json"
}
function play_page() {
    local page="$1" slot="$2"
    shift 2
    "$godot" --headless --path "$game" --script res://tests/check_adventure.gd --quit-after 400 \
        -- "$directory/$page.json" "$directory/$slot.json" "$@" 2>&1 | tee "$slot-test.log"
    grep -q 'passed true' "$slot-test.log"
    if grep -q 'ERROR:' "$slot-test.log"; then return 1; fi
}
common=(--scope=region --width=32 --height=16 --biome=forest --landscape=living_v3)
"$engine" generate --seed=41 "${common[@]}" --initialization=established --output=roads.json
advance_world roads 3 base
project_site base settlement/11/4 page
play_page page slot
advance_world base 4 played slot
project_site played settlement/19/1 next
play_page page refresh "$directory/next.json"
play_page page gather forage
advance_world base 4 gathered gather
python3 - <<'PY'
import json
from pathlib import Path
def world(name):
    return json.loads(Path(name + ".json").read_bytes())
for name in ("played", "gathered"):
    w = world(name)
    assert w["adventure"]["ack"] == 1
    assert w["industry"]["settlement/19/1"]["imports"]["alder_log"] == 1
PY
if [[ ${1:-} == --road-only ]]; then exit 0; fi
"$engine" generate --seed=73 "${common[@]}" --settler-parties=10 --output=start.json
advance_world start 30 day
project_site day auto estate
play_page estate property estate
advance_world day 1 managed property
advance_world day 100 year
project_site year settlement/4/10 ruin
play_page ruin relic ruin
advance_world year 1 recovered relic
python3 - <<'PY'
import json
from pathlib import Path
def world(name):
    return json.loads(Path(name + ".json").read_bytes())
assert next(iter(world("managed")["adventure"]["estates"].values()))["built"]
assert next(iter(world("recovered")["adventure"]["relics"].values()))["memorial"] == 130
PY

#!/usr/bin/env bash
# Reproducible campaign with a founded household, field, neighbor and pack.
# Run from the simulator checkout. Supply a fresh directory for each branch.
set -euo pipefail
directory="${1:?Usage: tools/open_world.sh NEW_DIRECTORY}"
engine="${SIMULATOR:-target/release/teros-simulation}"
if [[ ! -x "$engine" ]]; then
    echo "Build the simulator with cargo build --release or set SIMULATOR." >&2
    exit 1
fi
mkdir -p "$(dirname "$directory")"
mkdir "$directory"
"$engine" generate --seed=125 --scope=region --width=16 --height=12 --biome=forest \
    --landscape=living_v3 --settler-parties=22 --output="$directory/start.json"
"$engine" advance --input="$directory/start.json" --days=36 --output="$directory/base.json"
"$engine" validate --input="$directory/base.json"
"$engine" construction-export --input="$directory/base.json" --campaign=settlement/5/2 \
    --output="$directory/page.json"
python3 - "$directory/page.json" <<'PY'
from pathlib import Path
import json
import sys
page = json.loads(Path(sys.argv[1]).read_bytes())
site = page["settlements"][page["start"]]
a = site["adventure"]
assert a["landlord"] and a["plot"]["kind"] == "field" and a["residents"]
assert a["trees"] > 0 and a["funds"] >= 5
assert any(r["trail"]["path"] for r in page["roads"])
assert all(not r["offers"] for r in page["roads"] if r["trail"].get("mode") == "foot")
sectors = {tuple(t["chunk"]): t for t in a["wild"]}
assert len(sectors) == 8
assert any(p["population"] > 0 and p["species"]=="giant_spider"
           and "guild:oak_log" in sectors[tuple(p["chunk"])]["sources"]
           for p in site["infestations"]["packs"])
print("Open", Path(sys.argv[1]).resolve(), "in Teros to play", site["window"]["name"])
PY

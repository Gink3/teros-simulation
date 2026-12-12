#!/usr/bin/env python3
"""Compare matched watershed openings, retaining only one scenario at a time."""
import argparse
import json
from pathlib import Path
import subprocess
import tempfile
import time


def run(exe, operation, *args):
    start = time.monotonic()
    subprocess.run([exe, operation, *args], check=True, stdout=subprocess.DEVNULL)
    return round(time.monotonic() - start, 4)


def scenario(exe, build, biome, seed, grid, width, boundaries, established=False):
    with tempfile.TemporaryDirectory(dir="build") as folder:
        path = Path(folder) / "opening.json"
        opening = "established" if established else "settlers"
        generate = run(exe, "generate", f"--seed={seed}", "--scope=region", f"--width={grid}",
                       f"--height={grid}", f"--width-km={width}", f"--biome={biome}",
                       "--landscape=watershed_v1", "--settler-parties=16",
                       f"--initialization={opening}", f"--output={path}")
        day = 0
        for target in boundaries:
            elapsed = 0
            if target > day:
                output = path.with_name(f"day-{target}.json")
                elapsed = run(exe, "advance", f"--input={path}", f"--days={target-day}", f"--output={output}")
                path.unlink()
                path = output
                day = target
            validate = run(exe, "validate", f"--input={path}")
            world = json.loads(path.read_bytes())
            graph, state = world["regional_graph"], world["society"]
            assert graph["simulation_day"] == day
            sites = [r for r in graph["sites"] if r["kind"] == "settlement"]
            parties = state.get("frontier", {}).get("parties", {}).values()
            cohorts = world["regional_wildlife"]["cohorts"]
            print(json.dumps(dict(source=build["source_sha256"], profile=build["profile"], biome=biome,
                                  seed=seed, grid=grid, width_km=width, opening=opening, day=day,
                                  alive=sum(p["alive"] for p in state["people"].values()),
                                  inhabited=sum(r["population"] > 0 for r in sites),
                                  ruined=sum(r["status"] == "ruined" for r in sites),
                                  gathered=sum(p["ledger"]["gathered_food"] for p in parties),
                                  harvested=sum(p["harvested_food"] for site in state["sites"].values()
                                                for p in site.get("farming", {}).get("plots", [])),
                                  wildlife=sum(c["population"] for c in cohorts),
                                  bytes=path.stat().st_size, generate_s=generate,
                                  advance_s=elapsed, validate_s=validate)), flush=True)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--exe", default="target/release/teros-simulation")
    parser.add_argument("--annual", action="store_true", help="Extend all twelve openings through day 365")
    args = parser.parse_args()
    Path("build").mkdir(exist_ok=True)
    build = json.loads(subprocess.check_output([args.exe, "capabilities"]))["build"]
    for grid in (8, 16, 32):
        scenario(args.exe, build, "forest", 42, grid, 64, [15])
    for grid in (32, 48, 64, 65):
        scenario(args.exe, build, "mixed", 42, grid, 256, [0], established=True)
    for biome in ("mixed", "forest", "desert", "tundra"):
        for seed in (42, 43, 44):
            extend = args.annual or (biome, seed) == ("mixed", 42)
            scenario(args.exe, build, biome, seed, 16, 256, [30, 90, 365] if extend else [30])

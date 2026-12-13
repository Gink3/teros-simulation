#!/usr/bin/env python3
"""Compare matched watershed openings, retaining only one scenario at a time."""
import argparse
import json
import os
import sys
from pathlib import Path
import subprocess
import tempfile
import time


def run(exe, operation, *args):
    start = time.monotonic()
    command = [exe, operation, *args]
    peak_kib = None
    if sys.platform.startswith("linux"):
        with subprocess.Popen(command, stdout=subprocess.DEVNULL) as process:
            _, status, usage = os.wait4(process.pid, 0)
            process.returncode = os.waitstatus_to_exitcode(status)
            if process.returncode:
                raise subprocess.CalledProcessError(process.returncode, command)
            peak_kib = usage.ru_maxrss
    else:
        subprocess.run(command, check=True, stdout=subprocess.DEVNULL)
    return round(time.monotonic() - start, 4), peak_kib


def scenario(exe, build, biome, seed, grid, width, boundaries, established=False, *, landscape, parties=16):
    with tempfile.TemporaryDirectory(dir="build") as folder:
        path = Path(folder) / "opening.json"
        opening = "established" if established else "settlers"
        generate, generate_peak = run(exe, "generate", f"--seed={seed}", "--scope=region", f"--width={grid}",
                       f"--height={grid}", f"--width-km={width}", f"--biome={biome}",
                       f"--landscape={landscape}", f"--settler-parties={parties}",
                       f"--initialization={opening}", f"--output={path}")
        day = 0
        for target in boundaries:
            elapsed, advance_peak = 0, None
            if target > day:
                output = path.with_name(f"day-{target}.json")
                elapsed, advance_peak = run(exe, "advance", f"--input={path}", f"--days={target-day}", f"--output={output}")
                path.unlink()
                path = output
                day = target
            validate, validate_peak = run(exe, "validate", f"--input={path}")
            # Parse large worlds in a separate process. Otherwise Linux children
            # inherit the reporting process's high resident memory at fork.
            metrics = json.loads(subprocess.check_output(
                [sys.executable, __file__, "--observe", str(path), str(day)]))
            print(json.dumps(dict(source=build["source_sha256"], profile=build["profile"], landscape=landscape, biome=biome,
                                  seed=seed, parties=parties, grid=grid, width_km=width, opening=opening, day=day,
                                  **metrics,
                                  generate_peak_kib=generate_peak, advance_peak_kib=advance_peak,
                                  validate_peak_kib=validate_peak,
                                  bytes=path.stat().st_size, generate_s=generate,
                                  advance_s=elapsed, validate_s=validate)), flush=True)


def observations(path, day):
    world = json.loads(path.read_bytes())
    graph, state = world["regional_graph"], world["society"]
    assert graph["simulation_day"] == day
    sites = [r for r in graph["sites"] if r["kind"] == "settlement"]
    parties = state.get("frontier", {}).get("parties", {}).values()
    cohorts = world["regional_wildlife"]["cohorts"]
    plots = [plot for site in state["sites"].values() for plot in site.get("farming", {}).get("plots", [])]
    herds = list(state.get("husbandry", {}).get("sites", {}).values())
    facilities = [b for row in state.get("works", {}).get("sites", {}).values()
                  for b in row["buildings"].values()]
    support = list(state.get("food_support", {}).get("sites", {}).values())
    # Harvest totals are cumulative per plot. After rotation a plot's current
    # crop cannot identify the source of meals harvested in earlier seasons.
    rotation = world["regional_plan"].get("climate", {}).get("landscape") == "living_v3"
    return dict(
        crop_meals=None if rotation else {
            crop: sum(p["harvested_food"] for p in plots if p.get("crop") == crop)
            for crop in ("barley", "millet", "wheat")},
        rotated_fields=sum(bool(p.get("previous_crop")) for p in plots),
        saved_seed=sum(p.get("seed_reserve", 0) for p in plots),
        irrigation_used=sum(r.get("irrigation", {}).get("withdrawn", 0) for r in support),
        protected_slots=sum(r.get("preservation", {}).get("slots", 0) for r in support),
        works_complete=sum(b["status"] == "complete" for b in facilities),
        works_ruined=sum(b["status"] == "ruined" for b in facilities),
        construction_labor=sum(b["labor"] for b in facilities),
        fodder_fed=sum(h.get("management", {}).get("fodder_fed", 0) for h in herds),
        sick_days=sum(h.get("management", {}).get("sick_days", 0) for h in herds),
        manure_applied=sum(p.get("manure_total", 0) for p in plots),
        captures=sum(h["wild_captures"] for h in herds),
        livestock=sum(h["population"] for h in herds),
        domestic_lines=sum(h["status"] == "domestic" for h in herds),
        lost_lines=sum(h["status"] == "lost" for h in herds),
        animal_meals=sum(h["collected"] for h in herds),
        animal_spoilage=sum(h["spoiled"] for h in herds),
        alive=sum(p["alive"] for p in state["people"].values()),
        inhabited=sum(r["population"] > 0 for r in sites),
        ruined=sum(r["status"] == "ruined" for r in sites),
        gathered=sum(p["ledger"]["gathered_food"] for p in parties),
        harvested=sum(p["harvested_food"] for p in plots),
        wildlife=sum(c["population"] for c in cohorts),
        births=sum(c["births"] for c in cohorts),
        losses=sum(c["deaths"] for c in cohorts),
        hunted=sum(c.get("hunted", 0) for c in cohorts),
        predation=sum(c.get("predated", 0) for c in cohorts),
        grazing=sum(c.get("grazed", 0) for c in cohorts),
        fish=sum(p["caught"] for p in state.get("food_support", {}).get("fisheries", {}).values()),
        public_releases=sum(p["released"] for p in state["institutions"].get("food_stores", {}).values()),
    )


if __name__ == "__main__":
    if len(sys.argv) == 4 and sys.argv[1] == "--observe":
        print(json.dumps(observations(Path(sys.argv[2]), int(sys.argv[3]))))
        sys.exit(0)
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--exe", default="target/release/teros-simulation")
    parser.add_argument("--annual", action="store_true", help="Extend all twelve openings through day 365")
    parser.add_argument("--landscape", choices=["living_v3", "living_v2", "living_v1", "watershed_v1"], default="watershed_v1")
    parser.add_argument("--years", type=int, help="Run one scenario with cold validation at years 1, 3, 10, 30, 100 and the final year")
    parser.add_argument("--seed", type=int, default=42)
    parser.add_argument("--grid", type=int, default=16)
    parser.add_argument("--width-km", type=int, default=256)
    parser.add_argument("--parties", type=int, default=16)
    parser.add_argument("--biome", default="mixed")
    parser.add_argument("--established", action="store_true")
    args = parser.parse_args()
    Path("build").mkdir(exist_ok=True)
    build = json.loads(subprocess.check_output([args.exe, "capabilities"]))["build"]
    if args.years is not None:
        if args.years < 1 or args.annual:
            parser.error("Choose a positive --years value separately from --annual")
        targets = [365*y for y in (1, 3, 10, 30, 100) if y < args.years] + [365*args.years]
        scenario(args.exe, build, args.biome, args.seed, args.grid, args.width_km, targets,
                 args.established, landscape=args.landscape, parties=args.parties)
        sys.exit(0)
    for grid in (8, 16, 32):
        scenario(args.exe, build, "forest", 42, grid, 64, [15], landscape=args.landscape)
    for grid in (32, 48, 64, 65):
        scenario(args.exe, build, "mixed", 42, grid, 256, [0], established=True, landscape=args.landscape)
    for biome in ("mixed", "forest", "desert", "tundra"):
        for seed in (42, 43, 44):
            extend = args.annual or (biome, seed) == ("mixed", 42)
            scenario(args.exe, build, biome, seed, 16, 256, [30, 90, 365] if extend else [30], landscape=args.landscape)

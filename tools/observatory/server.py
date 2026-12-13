"""Private, read-only Teros results service. Run from the simulator checkout."""
import argparse
import contextlib
import hashlib
import json
import logging
import re
import sqlite3
import subprocess
import threading
import time
import zlib
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path

ROOT = Path(__file__).resolve().parent
SLUG = re.compile(r"[a-zA-Z0-9][a-zA-Z0-9_-]{0,79}")


def project(world, name):
    if world["kind"] != "teros_setting_export" or not SLUG.fullmatch(name):
        raise ValueError("Expected a setting export and a simple run name")
    graph, plan = world["regional_graph"], world["regional_plan"]
    state, settings = world["society"], world["generation_settings"]
    history = world["setting_history"]
    sites = []
    for site in graph["sites"]:
        if site["kind"] != "settlement":
            continue
        key = site["id"]
        herd = state.get("husbandry", {}).get("sites", {}).get(key, {})
        works = state.get("works", {}).get("sites", {}).get(key, {}).get("buildings", {})
        fields = state["sites"].get(key, {}).get("farming", {}).get("plots", [])
        sites.append(dict(id=key, name=site["name"], chunk=site["chunk"], status=site["status"],
                          population=site["population"], food=site.get("food_reserve", 0),
                          livestock=herd.get("population", 0), species=herd.get("species", ""),
                          fields=len(fields), harvest=sum(p["harvested_food"] for p in fields),
                          buildings=[k for k, b in works.items() if b["status"] == "complete"]))
    series = []
    for snapshot in history["snapshots"]:
        rows = list(snapshot.get("regional_sites", {}).values())
        series.append([snapshot["day"], snapshot["population"],
                       sum(s.get("food_reserve", 0) for s in rows),
                       sum(s["population"] > 0 for s in rows)])
    day = graph["simulation_day"]
    population = sum(p["alive"] for p in state["people"].values())
    food = sum(s["food"] for s in sites)
    inhabited = sum(s["population"] > 0 for s in sites)
    series.append([day, population, food, inhabited])
    info = dict(id=name, world=graph["world"], seed=world["seed"], day=day,
                model=settings.get("landscape", "legacy"), biome=settings["region_biome"],
                width=settings.get("width_km"), population=population, food=food,
                settlements=inhabited, livestock=sum(s["livestock"] for s in sites),
                harvest=sum(s["harvest"] for s in sites),
                buildings=sum(len(s["buildings"]) for s in sites))
    terrain = dict(grid=graph["chunk_grid"], dimensions=plan["dimensions"], size=plan["cell_size"],
                   cells=[[c["biome"], c["elevation"], bool(c["lake"])] for c in plan["cells"]],
                   rivers=[r["points"] for r in plan["rivers"]],
                   roads=[r["path"] for r in graph["roads"] if r.get("path")])
    events = [dict(day=e["at"] // 86400, domain=e["domain"], kind=e["kind"],
                   subject=e["data"].get("subject_name") or e["subject"],
                   actor=e["data"].get("attribution", {}).get("actor_name", ""))
              for e in reversed(history["events"])]
    return info, series, dict(sites=sites, terrain=terrain, events=events)


@contextlib.contextmanager
def connect(path):
    with contextlib.closing(sqlite3.connect(path, timeout=30)) as db, db:
        yield db


def initialize(path):
    path.parent.mkdir(parents=True, exist_ok=True)
    with connect(path) as db:
        db.execute("PRAGMA journal_mode=WAL")
        db.executescript("""
        CREATE TABLE IF NOT EXISTS runs(
            id TEXT PRIMARY KEY, identity TEXT, day INTEGER, info TEXT, detail BLOB);
        CREATE TABLE IF NOT EXISTS indexed(path TEXT PRIMARY KEY, stamp TEXT, run TEXT);
        CREATE TABLE IF NOT EXISTS samples(
            run TEXT, day INTEGER, population INTEGER, food INTEGER, settlements INTEGER,
            PRIMARY KEY(run,day));
        """)


def ingest(db_path, exe, name, path, *, watched=False):
    # Reject replacements during validation, including atomic checkpoint rotation.
    before = path.stat()
    signature = f"{before.st_dev}/{before.st_ino}/{before.st_mtime_ns}/{before.st_size}"
    source = str(path.resolve())
    if watched:
        with connect(db_path) as db:
            if db.execute("SELECT 1 FROM indexed WHERE path=? AND stamp=? AND run=?",
                          (source, signature, name)).fetchone():
                return
    with path.open('rb') as stream:
        subprocess.run([str(exe.resolve()), "validate", "--input=" + str(path.resolve())],
                       check=True, stdout=subprocess.DEVNULL)
        world = json.load(stream)
    after = path.stat()
    if before.st_ino != after.st_ino or before.st_mtime_ns != after.st_mtime_ns:
        raise ValueError("Checkpoint changed during validation")
    info, series, detail = project(world, name)
    # Initial exports can encode the same width as 128.0 and later saves as 128.
    config = dict(world["generation_settings"])
    width = config.get("width_km")
    if isinstance(width, float) and width.is_integer():
        config["width_km"] = int(width)
    identity = hashlib.sha256(json.dumps([info['world'], config],
                                         sort_keys=True).encode()).hexdigest()
    packed = zlib.compress(json.dumps(detail, allow_nan=False).encode(), 3)
    with connect(db_path) as db:
        db.execute("BEGIN IMMEDIATE")
        old = db.execute("SELECT identity,day,info FROM runs WHERE id=?", (name,)).fetchone()
        if old and old[0] != identity:
            raise ValueError("Use a separate run directory for each world and configuration")
        db.executemany("INSERT OR REPLACE INTO samples VALUES(?,?,?,?,?)",
                       ((name, *row) for row in series))
        if watched:
            db.execute("INSERT OR REPLACE INTO indexed VALUES(?,?,?)", (source, signature, name))
        revision = str(time.time_ns())
        if not old or info["day"] >= old[1]:
            info["revision"] = revision
            db.execute("INSERT OR REPLACE INTO runs VALUES(?,?,?,?,?)",
                       (name, identity, info["day"], json.dumps(info), packed))
        else:
            latest = json.loads(old[2])
            latest["revision"] = revision
            db.execute("UPDATE runs SET info=? WHERE id=?", (json.dumps(latest), name))
    logging.info("Indexed %s day %d", name, info["day"])


def scan(args, seen):
    current = {}
    paths = list(args.watch.glob("*/*.json")) + list(args.watch.glob("*/checkpoints/day-*.json"))
    for path in sorted(paths):
        folder = args.watch / path.relative_to(args.watch).parts[0]
        if not SLUG.fullmatch(folder.name) or any(p.is_symlink() for p in (path, path.parent, folder)):
            continue
        if path.name != "world.json" and not re.fullmatch(r"day-\d+\.json", path.name):
            continue
        try:
            stat = path.stat()
            stamp = stat.st_ino, stat.st_mtime_ns, stat.st_size
            if seen.get(path) != stamp:
                ingest(args.db, args.exe, folder.name, path, watched=True)
            current[path] = stamp
        except (OSError, ValueError, KeyError, TypeError, subprocess.CalledProcessError):
            logging.exception("Could not index %s", path)
    return current


def watch(args):
    seen = {}
    while True:
        try:
            seen = scan(args, seen)
        except (OSError, sqlite3.Error):
            logging.exception("Checkpoint scan failed, retrying")
        time.sleep(args.interval)


def read(path, name):
    with connect(path) as db:
        db.execute("BEGIN")
        if not name:
            return [json.loads(row[0]) for row in db.execute("SELECT info FROM runs ORDER BY id")]
        row = db.execute("SELECT info,detail FROM runs WHERE id=?", (name,)).fetchone()
        if row:
            series = db.execute("SELECT day,population,food,settlements FROM samples "
                                "WHERE run=? ORDER BY day", (name,)).fetchall()
            return dict(info=json.loads(row[0]), series=series, **json.loads(zlib.decompress(row[1])))


class Handler(BaseHTTPRequestHandler):
    def do_GET(self):
        path = self.path.partition("?")[0]
        assets = {"/": ("index.html", "text/html"), "/app.js": ("app.js", "text/javascript"),
                  "/style.css": ("style.css", "text/css")}
        if path in assets:
            file, mime = assets[path]
            body = (ROOT / file).read_bytes()
        elif match := re.fullmatch(r"/api/runs(?:/([a-zA-Z0-9_-]+))?", path):
            result = read(self.server.database, match[1])
            if result is None:
                return self.send_error(404)
            mime = "application/json"
            body = json.dumps(result, allow_nan=False, separators=(",", ":")).encode()
        else:
            return self.send_error(404)
        self.send_response(200)
        self.send_header("Content-Type", mime + "; charset=utf-8")
        self.send_header("Content-Length", str(len(body)))
        self.send_header("Cache-Control", "no-store")
        self.send_header("X-Content-Type-Options", "nosniff")
        self.send_header("Content-Security-Policy", "default-src 'self'; frame-ancestors 'none'; base-uri 'none'")
        self.end_headers()
        self.wfile.write(body)


def main():
    logging.basicConfig(level=logging.INFO)
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--db", type=Path, default=Path("build/observatory/results.sqlite"))
    parser.add_argument("--exe", type=Path, default=Path("target/release/teros-simulation"))
    sub = parser.add_subparsers(dest="command", required=True)
    load = sub.add_parser("import")
    load.add_argument("name")
    load.add_argument("files", type=Path, nargs="+")
    serve = sub.add_parser("serve")
    serve.add_argument("--port", type=int, default=3000)
    serve.add_argument("--watch", type=Path)
    serve.add_argument("--interval", type=int, default=30)
    args = parser.parse_args()
    initialize(args.db)
    if args.command == "import":
        for path in args.files:
            ingest(args.db, args.exe, args.name, path)
        return
    with ThreadingHTTPServer(("127.0.0.1", args.port), Handler) as server:
        server.database = args.db
        if args.watch:
            if args.interval < 1 or not args.watch.is_dir() or not args.exe.is_file():
                parser.error("Watching requires a directory, simulator and positive interval")
            threading.Thread(target=watch, args=(args,), daemon=True).start()
        logging.info("Listening on http://127.0.0.1:%d", args.port)
        server.serve_forever()


if __name__ == "__main__":
    main()

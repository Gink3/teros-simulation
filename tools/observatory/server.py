"""Private Teros results service with optional job controls. Run from the simulator checkout."""
import argparse
import gzip
import hmac
import signal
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
from urllib.parse import unquote

import assessments
import live
import explorer
import playback
import site_plan
from population import project as population_stats
import economy

ROOT = Path(__file__).resolve().parent
SLUG = re.compile(r"[a-zA-Z0-9][a-zA-Z0-9_-]{0,79}")


def project(world, name):
    if world["kind"] != "teros_setting_export" or not SLUG.fullmatch(name):
        raise ValueError("Expected a setting export and a simple run name")
    graph, plan = world["regional_graph"], world["regional_plan"]
    state, settings = world["society"], world["generation_settings"]
    history = world["setting_history"]
    sample = playback.current_sample(world)
    sites = []
    for site in graph["sites"]:
        if site["kind"] != "settlement":
            continue
        key = site["id"]
        herd = state.get("husbandry", {}).get("sites", {}).get(key, {})
        works = state.get("works", {}).get("sites", {}).get(key, {}).get("buildings", {})
        fields = state["sites"].get(key, {}).get("farming", {}).get("plots", [])
        local = sample.get("regional_sites", {}).get(key, {})
        sites.append(dict(controller=site.get("controller"), support=local.get("food_support", {}).get("capacity"),
                          id=key, name=site["name"], chunk=site["chunk"], status=site["status"],
                          population=site["population"], food=site.get("food_reserve", 0), forage=site.get("forage_stock"),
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
    info["quality"] = assessments.measure(world, info, sites)
    terrain = dict(grid=graph["chunk_grid"], dimensions=plan["dimensions"], size=plan["cell_size"],
                   cells=[[c["biome"], c["elevation"], bool(c["lake"])] for c in plan["cells"]],
                   rivers=[r["points"] for r in plan["rivers"]],
                   roads=[r["path"] for r in graph["roads"] if r.get("path")])
    events = [dict(day=e["at"] // 86400, domain=e["domain"], kind=e["kind"],
                   subject=e["data"].get("subject_name") or e["subject"],
                   actor=e["data"].get("attribution", {}).get("actor_name", ""))
              for e in reversed(history["events"])]
    return info, series, dict(sites=sites, terrain=terrain, events=events, explorer=explorer.extract(world),
                              population=population_stats(world), economy=economy.project(world),
                              wildlife=playback.cohorts(world), groups=playback.map_records(world, sample)["groups"])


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
        CREATE TABLE IF NOT EXISTS plan_sources(
            run TEXT PRIMARY KEY, source TEXT, stamp TEXT, sites TEXT);
        CREATE TABLE IF NOT EXISTS indexed(path TEXT PRIMARY KEY, stamp TEXT, run TEXT);
        CREATE TABLE IF NOT EXISTS frames(
            run TEXT, day INTEGER, exact INTEGER, detail BLOB, PRIMARY KEY(run, day));
        CREATE TABLE IF NOT EXISTS trends(
            run TEXT, day INTEGER, exact INTEGER, detail TEXT, PRIMARY KEY(run,day));
        CREATE TABLE IF NOT EXISTS samples(
            run TEXT, day INTEGER, population INTEGER, food INTEGER, settlements INTEGER,
            PRIMARY KEY(run,day));
        """)


def ingest(db_path, exe, name, path, *, watched=False):
    # Reject replacements during validation, including atomic checkpoint rotation.
    before = path.stat()
    signature = "v8/" + site_plan.stamp(before)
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
    if site_plan.stamp(before) != site_plan.stamp(after):
        raise ValueError("Checkpoint changed during validation")
    info, series, detail = project(world, name)
    # Initial exports can encode the same width as 128.0 and later saves as 128.
    config = dict(world["generation_settings"])
    width = config.get("width_km")
    if isinstance(width, float) and width.is_integer():
        config["width_km"] = int(width)
    identity = hashlib.sha256(json.dumps([info['world'], config],
                                         sort_keys=True).encode()).hexdigest()
    # Checkpoints usually repeat hundreds of retained samples. Only encode new
    # historical days. A full checkpoint always upgrades a matching sample.
    with connect(db_path) as db:
        earliest = min(row[0] for row in series)
        known = {r[0] for r in db.execute(
            "SELECT day FROM frames WHERE run=? AND day BETWEEN ? AND ?",
            (name, earliest, info["day"]))}
        measured = {r[0] for r in db.execute(
            "SELECT day FROM trends WHERE run=? AND day BETWEEN ? AND ?",
            (name, earliest, info["day"]))}
    trends = list(playback.trends(world, info, measured))
    frames = list(playback.frames(world, known & measured))
    packed = zlib.compress(json.dumps(detail, allow_nan=False).encode(), 3)
    with connect(db_path) as db:
        db.execute("BEGIN IMMEDIATE")
        old = db.execute("SELECT identity,day,info FROM runs WHERE id=?", (name,)).fetchone()
        if old and old[0] != identity:
            raise ValueError("Use a separate run directory for each world and configuration")
        db.executemany("INSERT OR REPLACE INTO samples VALUES(?,?,?,?,?)",
                       ((name, *row) for row in series))
        db.executemany("""INSERT INTO trends VALUES(?,?,?,?)
                          ON CONFLICT(run,day) DO UPDATE SET exact=excluded.exact, detail=excluded.detail
                          WHERE excluded.exact >= trends.exact""",
                       ((name, *row) for row in trends))
        db.executemany("""INSERT INTO frames VALUES(?,?,?,?)
                          ON CONFLICT(run,day) DO UPDATE SET exact=excluded.exact, detail=excluded.detail
                          WHERE excluded.exact >= frames.exact""",
                       ((name, *row) for row in frames))
        if watched:
            db.execute("INSERT OR REPLACE INTO indexed VALUES(?,?,?)", (source, signature, name))
        revision = str(time.time_ns())
        if not old or info["day"] >= old[1]:
            db.execute("INSERT OR REPLACE INTO plan_sources VALUES(?,?,?,?)",
                       (name, source, site_plan.stamp(before), json.dumps([s["id"] for s in detail["sites"]])))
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
        if (folder / ".observatory-managed").exists():
            continue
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
            frames = db.execute("SELECT day,exact FROM frames WHERE run=? ORDER BY day",
                                (name,)).fetchall()
            trends = [json.loads(t[0]) for t in db.execute(
                "SELECT detail FROM trends WHERE run=? ORDER BY day", (name,))]
            return dict(info=json.loads(row[0]), trends=trends, frames=frames, series=series, **json.loads(zlib.decompress(row[1])))


def frame_at(path, name, day):
    with connect(path) as db:
        row = db.execute("SELECT detail FROM frames WHERE run=? AND day=?", (name, day)).fetchone()
        return json.loads(zlib.decompress(row[0])) if row else None


def batch_results(path):
    """Join job state and the latest indexed checkpoint, including read-only sessions."""
    with connect(path) as db:
        if not db.execute("SELECT 1 FROM sqlite_master WHERE type='table' AND name='observatory_jobs'").fetchone():
            return []
        groups = {}
        for name, raw, info in db.execute("""
                SELECT j.name, j.data, r.info FROM observatory_jobs j
                LEFT JOIN runs r ON r.id=j.name ORDER BY j.rowid"""):
            job = json.loads(raw)
            if job.get("batch"):
                groups.setdefault(job["batch"], []).append(dict(
                    name=name, variant=job["variant"], config=job["config"],
                    state=job["state"], result=json.loads(info) if info else None))
        return [dict(name=name, runs=groups[name]) for name in reversed(groups)]


class Handler(BaseHTTPRequestHandler):
    def do_GET(self):
        path = self.path.partition("?")[0]
        assets = {"/theme.js": ("theme.js", "text/javascript"),
                  "/": ("index.html", "text/html"), "/app.js": ("app.js", "text/javascript"),
                  "/style.css": ("style.css", "text/css")}
        for module in ("population", "economy", "controls", "playback", "batches", "lab", "explorer", "review", "plan", "live"):
            assets[f"/{module}.js"] = (f"{module}.js", "text/javascript")
            if module != "playback":
                assets[f"/{module}.css"] = (f"{module}.css", "text/css")
        if path == "/api/live":
            monitor = getattr(self.server, "campaign", None)
            if monitor is None:
                return self.send_json({"enabled": False})
            try:
                return self.send_json(monitor.read(self.headers.get("X-Report-Tag"),
                                                   self.headers.get("X-Sample-Tag")))
            except (OSError, ValueError, KeyError, AttributeError, TypeError, RecursionError):
                return self.send_json({"error": "Campaign observation unavailable"}, 503)
        if path == "/api/batches":
            return self.send_json(batch_results(self.server.database))
        if path == "/api/status":
            return self.send_json(self.server.manager.status())
        if plan := re.fullmatch(r"/api/runs/([a-zA-Z0-9_-]{1,80})/(plan|campaign)/([^/]{1,300})/([0-9]{1,12})", path):
            try:
                with connect(self.server.database) as db:
                    bundle = site_plan.generate(db, self.server.manager.exe, plan[1],
                                                unquote(plan[3]), int(plan[4]), campaign=plan[2]=="campaign")
                return self.send_json(bundle)
            except ValueError as exc:
                return self.send_json({"error": str(exc)}, 409)
            except (KeyError, OSError, subprocess.SubprocessError):
                return self.send_json({"error": "Plan unavailable. Check the retained save and simulator version."}, 422)
        if site := re.fullmatch(r"/api/runs/([a-zA-Z0-9_-]{1,80})/development/([^/]{1,300})/([0-9]{1,12})", path):
            with connect(self.server.database) as db:
                history = playback.development(db, site[1], unquote(site[2]), int(site[3]))
            return self.send_json(history)
        if frame := re.fullmatch(r"/api/runs/([a-zA-Z0-9_-]+)/frames/([0-9]{1,12})", path):
            result = frame_at(self.server.database, frame[1], int(frame[2]))
            if result is None:
                return self.send_error(404)
            return self.send_json(result)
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
        self.respond(body, mime, 200)

    def send_json(self, value, code=200):
        self.respond(json.dumps(value, allow_nan=False).encode(), "application/json", code)

    def respond(self, body, mime, code):
        self.send_response(code)
        if len(body) > 8192 and "gzip" in self.headers.get("Accept-Encoding", "").split(", "):
            body = gzip.compress(body, compresslevel=1)
            self.send_header("Content-Encoding", "gzip")
        self.send_header("Content-Type", mime + "; charset=utf-8")
        self.send_header("Content-Length", str(len(body)))
        self.send_header("Cache-Control", "no-store")
        self.send_header("X-Content-Type-Options", "nosniff")
        self.send_header("Content-Security-Policy", "default-src 'self'; frame-ancestors 'none'; base-uri 'none'")
        self.end_headers()
        self.wfile.write(body)


    def do_POST(self):
        if self.path != "/api/jobs":
            return self.send_error(405)
        token = getattr(self.server, "token", None)
        if not token:
            return self.send_json({"error": "Controls are disabled"}, 403)
        if not hmac.compare_digest(self.headers.get("Authorization", "").encode(), b"Bearer " + token):
            return self.send_json({"error": "Invalid control token"}, 403)
        try:
            length = int(self.headers.get("Content-Length", 0))
            if not 0 < length <= 65536 or self.headers.get_content_type() != "application/json":
                raise ValueError("Send a JSON object up to 65536 bytes")
            self.connection.settimeout(10)
            request = json.loads(self.rfile.read(length).decode("utf-8"))
            if not isinstance(request, dict):
                raise ValueError("Expected a JSON object")
            result = self.server.manager.command(request)
        except (ValueError, RecursionError) as exc:
            return self.send_json({"error": str(exc)}, 400)
        except (OSError, sqlite3.Error):
            logging.exception("Simulation command failed")
            return self.send_json({"error": "Operation failed. Check server logs."}, 500)
        self.send_json(result)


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
    serve.add_argument("--campaign", type=Path, help="Observe a private live campaign branch read-only")
    serve.add_argument("--token-file", type=Path, help="Enable controls with a private bearer token")
    serve.add_argument("--interval", type=int, default=30)
    args = parser.parse_args()
    initialize(args.db)
    if args.command == "import":
        for path in args.files:
            ingest(args.db, args.exe, args.name, path)
        return
    with ThreadingHTTPServer(("127.0.0.1", args.port), Handler) as server:
        server.database = args.db
        server.campaign = live.Campaign(args.campaign) if args.campaign else None
        server.token = None
        if args.token_file:
            if not args.watch or args.token_file.stat().st_mode & 0o077:
                parser.error("Controls require --watch and a private token file (mode 600)")
            server.token = args.token_file.read_bytes().strip()
            if not re.fullmatch(rb"[!-~]{32,256}", server.token):
                parser.error("Use 32 to 256 printable ASCII characters without spaces")
        if args.watch:
            if args.interval < 1 or not args.watch.is_dir() or not args.exe.is_file():
                parser.error("Watching requires a directory, simulator and positive interval")
            threading.Thread(target=watch, args=(args,), daemon=True).start()
        from jobs import Manager
        server.manager = Manager(args.db, args.exe, args.watch if server.token else None, ingest)
        logging.info("Listening on http://127.0.0.1:%d", args.port)
        signal.signal(signal.SIGTERM, signal.default_int_handler)
        try:
            server.serve_forever()
        except KeyboardInterrupt:
            pass
        finally:
            server.manager.close()


if __name__ == "__main__":
    main()

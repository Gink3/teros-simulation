"""Single-writer, checkpointed Rust simulations for the Linux Observatory."""
from contextlib import ExitStack, closing
import fcntl
from collections import deque
import json
import logging
import os
from pathlib import Path
import re
import secrets
import shutil
import sqlite3
import subprocess
import sys
import threading
import time

import telemetry

# key: (default, minimum, maximum). No free-form CLI options or paths.
NUMBERS = {
    "pack_limit": (96, 96, 512),
    "seed": (73, 0, 2147483647), "days": (365, 1, 1000000),
    "width": (24, 2, 512), "height": (14, 2, 512),
    "width_km": (384, 1, 25000000), "settler_parties": (24, 1, 3584),
    "interval": (30, 1, 10000), "keep": (2, 1, 100), "max_mb": (1024, 1, 65536),
}
CHOICES = {"scope": ("region", "planet"),
           "biome": ("mixed", "forest", "desert", "tundra"),
           "landscape": ("living_v3", "living_v2", "living_v1", "watershed_v1")}
GENERATION = ("seed", "width", "height", "width_km", "settler_parties", *CHOICES)
NAME = re.compile(r"[a-zA-Z0-9][a-zA-Z0-9_-]{0,79}")
ACTIVE = ("generating", "running", "pausing")
MAX_PARALLEL = 32
MIB = 1024 * 1024

# Set the file ceiling before exec without preexec_fn in the threaded server.
# Linux also stops a stranded child on abrupt server death.
_LAUNCH = """
import ctypes, os, resource, signal, sys
limit, parent = map(int, sys.argv[1:3])
resource.setrlimit(resource.RLIMIT_FSIZE, (limit, limit))
if ctypes.CDLL(None).prctl(1, signal.SIGKILL, 0, 0, 0) or os.getppid() != parent:
    sys.exit(1)
os.execv(sys.argv[3], sys.argv[3:])
"""


RACES = {"human": None, "mixed": "human:8,elf:1,dwarf:1", "equal": "human:1,elf:1,dwarf:1",
         "elf": "elf:1", "dwarf": "dwarf:1"}


def configuration(values):
    if values.keys() - NUMBERS.keys() - CHOICES.keys() - {"resident_races", "magic"}:
        raise ValueError("Unknown job setting")
    choice = values.get("resident_races", "human")
    if not isinstance(choice, str) or choice not in RACES:
        raise ValueError("Invalid resident races")
    magic = values.get("magic", "auto")
    if magic not in ("auto", "low_magic", "off"):
        raise ValueError("Invalid magic policy")
    config = {"resident_races": choice, "magic": magic}
    planetary = values.get("scope") == "planet"
    defaults = {"width": 32, "height": 16, "width_km": 40000} if planetary else {}
    for key, (default, lo, hi) in NUMBERS.items():
        number = values.get(key, defaults.get(key, default))
        if type(number) is not int or not lo <= number <= hi:
            raise ValueError(f"{key} must be an integer from {lo} to {hi}")
        config[key] = number
    for key, options in CHOICES.items():
        choice = values.get(key, options[0])
        if choice not in options:
            raise ValueError(f"Invalid {key}")
        config[key] = choice
    if config["landscape"] != "living_v3" and config["pack_limit"] != 96:
        raise ValueError("Pack limits require living_v3")
    if config["width"] * config["height"] > 131072:
        raise ValueError("Atlas exceeds 131072 sectors")
    if planetary and (config["width"] != 2 * config["height"] or config["biome"] != "mixed"):
        raise ValueError("Planet needs a 2:1 grid and mixed biome")
    return config


def memory(path):
    try:
        return {key: int(kb) * 1024 for key, kb in re.findall(
            r"^(\w+):\s+(\d+) kB", Path(path).read_text(), re.M)}
    except OSError:
        return {}


MAX_BATCH = 100


def expand_batch(name, options):
    variants = options.get("variants")
    if (len(name) > 76 or options.keys() != {"variants"} or
            not isinstance(variants, list) or not variants):
        raise ValueError("Supply a batch name up to 76 characters and named variants")
    labels = set()
    entries = []
    for i, variant in enumerate(variants, 1):
        if not isinstance(variant, dict) or variant.keys() != {"label", "config", "seeds"}:
            raise ValueError(f"Variant {i} requires label, config and seeds")
        label, config, seeds = variant["label"], variant["config"], variant["seeds"]
        if not isinstance(label, str) or not NAME.fullmatch(label) or label in labels:
            raise ValueError(f"Variant {i} needs a unique slug")
        labels.add(label)
        if not isinstance(config, dict) or "seed" in config:
            raise ValueError(f"{label} needs settings with seeds listed separately")
        if not isinstance(seeds, list) or not seeds or any(type(n) is not int for n in seeds):
            raise ValueError(f"{label} requires a list of integer seeds")
        if len(set(seeds)) != len(seeds):
            raise ValueError(f"{label} has repeated seeds")
        if len(entries) + len(seeds) > MAX_BATCH:
            raise ValueError(f"Limit each batch to {MAX_BATCH} runs")
        for seed in seeds:
            try:
                settings = configuration(config | {"seed": seed})
            except ValueError as exc:
                raise ValueError(f"{label}: {exc}") from exc
            entries.append((f"{name}-{len(entries)+1:03d}", settings, label))
    if len(entries) < 2:
        raise ValueError("A batch requires at least two runs")
    return entries


class Manager:
    def __init__(self, db, exe, watch, ingest):
        self.db, self.exe, self.ingest = Path(db), Path(exe).resolve(), ingest
        self.root = Path(watch).resolve() if watch else None
        self.lock = threading.RLock()
        self.jobs = {}
        self.writer = None
        self.limit = 1
        self.workers = {}
        self.queue = deque()
        self.sequence = 0
        self.idle = threading.Event()
        self.idle.set()
        self.closed = False
        self.telemetry = bool(self.root) and telemetry.supported(self.exe)
        if not self.root:
            return
        self.writer = self.db.with_name(self.db.name + ".jobs.lock").open("a")
        try:
            fcntl.flock(self.writer, fcntl.LOCK_EX | fcntl.LOCK_NB)
            with closing(sqlite3.connect(self.db)) as sql, sql:
                sql.execute("""CREATE TABLE IF NOT EXISTS observatory_jobs(
                    name TEXT PRIMARY KEY, root TEXT NOT NULL, data TEXT NOT NULL)""")
                sql.execute("""CREATE TABLE IF NOT EXISTS observatory_settings(
                    root TEXT PRIMARY KEY, concurrency INTEGER NOT NULL)""")
                saved = sql.execute("SELECT concurrency FROM observatory_settings WHERE root=?",
                                    (str(self.root),)).fetchone()
                if saved:
                    self.limit = saved[0]
                    if not 1 <= self.limit <= MAX_PARALLEL:
                        raise ValueError("Invalid stored concurrency")
                for name, data in sql.execute(
                        "SELECT name,data FROM observatory_jobs WHERE root=? ORDER BY rowid",
                        (str(self.root),)).fetchall():
                    if not NAME.fullmatch(name):
                        raise ValueError("Invalid job name in database")
                    job = self.jobs[name] = json.loads(data)
                    if job["state"] in ACTIVE:
                        job["state"] = "paused"
                        self._persist(name)
            waiting = sorted((job["ticket"], name) for name, job in self.jobs.items()
                             if job["state"] == "queued")
            self.queue.extend(name for _, name in waiting)
            if waiting:
                self.sequence = waiting[-1][0]
                with self.lock:
                    self._dispatch()
        except Exception:
            self.close()
            raise

    def _persist(self, name):
        data = json.dumps(self.jobs[name], allow_nan=False)
        with closing(sqlite3.connect(self.db, timeout=10)) as sql, sql:
            sql.execute("UPDATE observatory_jobs SET data=? WHERE name=? AND root=?",
                        (data, name, str(self.root)))

    def _folder(self, name):
        folder = self.root / name
        marker = folder / ".observatory-managed"
        if (folder.is_symlink() or marker.is_symlink() or not marker.is_file()
                or marker.read_text() != self.jobs[name]["token"]):
            raise ValueError("Managed run folder is missing or replaced")
        return folder

    def _enqueue(self, entries, batch=None):
        # Reserve every folder and commit all jobs before making any runnable.
        pending = {}
        with ExitStack() as rollback:
            with closing(sqlite3.connect(self.db, timeout=10)) as sql, sql:
                sql.execute("BEGIN IMMEDIATE")
                has_runs = sql.execute("SELECT 1 FROM sqlite_master WHERE type='table' AND name='runs'").fetchone()
                for name, config, variant in entries:
                    if name in self.jobs or sql.execute(
                            "SELECT 1 FROM observatory_jobs WHERE name=?", (name,)).fetchone():
                        raise ValueError(f"Run name already in use: {name}")
                    if has_runs and sql.execute("SELECT 1 FROM runs WHERE id=?", (name,)).fetchone():
                        raise ValueError(f"Run name already indexed: {name}")
                    folder = self.root / name
                    try:
                        folder.mkdir(mode=0o700)
                    except FileExistsError:
                        raise ValueError(f"Run folder already exists: {name}") from None
                    rollback.callback(folder.rmdir)
                    marker = folder / ".observatory-managed"
                    token = secrets.token_hex(16)
                    rollback.callback(marker.unlink, missing_ok=True)
                    marker.write_text(token)
                    staging = folder / ".staging"
                    staging.mkdir(mode=0o700)
                    rollback.callback(staging.rmdir)
                    job = dict(config=config, state="queued", ticket=self.sequence+len(pending)+1,
                               saved_day=-1, elapsed_seconds=0, peak_rss_bytes=0, error=None,
                               token=token, files=[], needs_index=False, batch=batch, variant=variant)
                    pending[name] = job
                    sql.execute("INSERT INTO observatory_jobs VALUES(?,?,?)",
                                (name, str(self.root), json.dumps(job, allow_nan=False)))
            rollback.pop_all()
        self.sequence += len(pending)
        self.jobs.update(pending)
        self.queue.extend(pending)

    def _dispatch(self):
        # Caller holds the manager lock. Pausing jobs occupy slots until fully stopped.
        while not self.closed and self.queue and len(self.workers) < self.limit:
            name = self.queue[0]
            job = self.jobs[name]
            job["state"] = "running" if job["files"] else "generating"
            try:
                self._persist(name)
            except Exception:
                job["state"] = "queued"
                raise
            self.queue.popleft()
            worker = self.workers[name] = Worker(self, name)
            self.idle.clear()
            try:
                worker.start()
            except RuntimeError as exc:
                del self.workers[name]
                job.update(state="failed", error=str(exc))
                self._persist(name)
        if not self.workers:
            self.idle.set()

    def _pause(self, name):
        if name in self.queue:
            self._change(name, state="paused")
            self.queue.remove(name)
        elif name in self.workers:
            self.jobs[name]["state"] = "pausing"
            proc = self.workers[name].process
            if proc:
                proc.terminate()
        else:
            raise ValueError("This job is not running or queued")

    def _change(self, name, **changes):
        original = self.jobs[name]
        self.jobs[name] = original | changes
        try:
            self._persist(name)
        except Exception:
            self.jobs[name] = original
            raise

    def _configure(self, request):
        limit = request.get("concurrency")
        if (request.keys() != {"action", "concurrency"} or type(limit) is not int
                or not 1 <= limit <= MAX_PARALLEL):
            raise ValueError(f"Concurrency must be an integer from 1 to {MAX_PARALLEL}")
        with self.lock:
            if not self.root or self.closed:
                raise ValueError("Job controls are unavailable")
            with closing(sqlite3.connect(self.db, timeout=10)) as sql, sql:
                sql.execute("INSERT OR REPLACE INTO observatory_settings VALUES (?,?)",
                            (str(self.root), limit))
            self.limit = limit
            self._dispatch()
            return self.status()

    def command(self, request):
        if not isinstance(request, dict):
            raise ValueError("Expected a job command")
        if request.get("action") == "configure":
            return self._configure(request)
        name, action = request.get("name"), request.get("action")
        if not isinstance(name, str) or not NAME.fullmatch(name):
            raise ValueError("Invalid run name")
        options = {k: v for k, v in request.items() if k not in ("name", "action")}
        if (action not in ("start", "batch", "pause", "resume", "dequeue")
                or (options and action in ("pause", "dequeue"))
                or (action == "resume" and options.keys() - {"max_mb"})):
            raise ValueError("Invalid job command")
        with self.lock:
            if self.closed or not self.root:
                raise ValueError("Job controls are unavailable")
            if action in ("pause", "dequeue"):
                if action == "dequeue" and name not in self.queue:
                    raise ValueError("The simulation has already left the queue")
                self._pause(name)
                return self.status()
            if action == "batch":
                self._enqueue(expand_batch(name, options), batch=name)
            elif action == "start":
                self._enqueue([(name, configuration(options), None)])
            else:
                if name not in self.jobs or self.jobs[name]["state"] not in ("paused", "failed"):
                    raise ValueError("Only paused or failed jobs can resume")
                self._folder(name)
                job = self.jobs[name]
                config = configuration(job["config"] | options)
                if config["max_mb"] < job["config"]["max_mb"]:
                    raise ValueError("Resume cannot decrease max_mb")
                self.sequence += 1
                self._change(name, config=config, state="queued", ticket=self.sequence, error=None)
                self.queue.append(name)
            self._dispatch()
            return self.status()

    def status(self):
        with self.lock:
            usage = shutil.disk_usage(self.root or self.db.parent)
            mem = memory("/proc/meminfo")
            rows = []
            positions = {n: i for i, n in enumerate(self.queue, 1)}
            for name, job in reversed(self.jobs.items()):
                config = job["config"]
                worker = self.workers.get(name)
                day = worker.day if worker else max(0, job["saved_day"])
                elapsed = job["elapsed_seconds"] + (time.monotonic() - worker.started if worker else 0)
                rate = day / elapsed if elapsed else 0
                rss = worker._rss(job) if worker else 0
                stream = worker.monitor.snapshot() if worker else job.get("telemetry")
                rows.append(dict(name=name, telemetry=stream, config=config.copy(), state=job["state"],
                                 batch=job.get("batch"), variant=job.get("variant"),
                                 queue_position=positions.get(name), error=job["error"], day=day, days=config["days"],
                                 saved_day=max(0, job["saved_day"]), elapsed_seconds=elapsed,
                                 days_per_second=rate, rss_bytes=rss,
                                 peak_rss_bytes=job["peak_rss_bytes"],
                                 disk_bytes=sum(row["size"] for row in job["files"]),
                                 eta_seconds=(config["days"] - day) / rate if rate else None))
            return dict(telemetry=self.telemetry, available=bool(self.root and not self.closed), active=next(iter(self.workers), None),
                        running=list(self.workers), queue=list(self.queue), concurrency=self.limit,
                        max_concurrency=MAX_PARALLEL, jobs=rows,
                        free_bytes=usage.free, total_bytes=usage.total,
                        memory_total_bytes=mem.get("MemTotal"), memory_available_bytes=mem.get("MemAvailable"),
                        cpu_count=os.cpu_count(), load_average=os.getloadavg()[0])

    def close(self):
        with self.lock:
            self.closed = True
            workers = list(self.workers.values())
            for name in self.workers:
                self._pause(name)
        for worker in workers:
            worker.join()
        if self.writer:
            self.writer.close()


class Worker(threading.Thread):
    """One simulation owns its process, timing, progress and checkpoint workspace."""

    def __init__(self, manager, name):
        super().__init__(name=name, daemon=True)
        self.manager = manager
        self.lock = manager.lock
        self.exe = manager.exe
        self.process = None
        self.started = time.monotonic()
        self.day = max(0, manager.jobs[name]["saved_day"])
        self.monitor = telemetry.Monitor(manager.jobs[name].get("telemetry", {}))

    def _rss(self, job):
        if not self.process:
            return 0
        info = memory(f"/proc/{self.process.pid}/status")
        job["peak_rss_bytes"] = max(job["peak_rss_bytes"], info.get("VmHWM", 0))
        return info.get("VmRSS", 0)

    @staticmethod
    def _checked(folder, row):
        path = folder / row["file"]
        if (not re.fullmatch(r"world\.json|day-\d+\.json", row["file"])
                or path.is_symlink() or not path.is_file()):
            raise ValueError("Missing or unsafe job save")
        stat = path.stat()
        if (stat.st_ino, stat.st_size, stat.st_mtime_ns) != (row["inode"], row["size"], row["mtime"]):
            raise ValueError("Managed save was replaced externally")
        return path

    @staticmethod
    def _player_args(folder):
        # Server-local opt-in. Never accept a path from the browser or put a
        # save slot among the published world JSON files.
        directory = folder / "player"
        slot = directory / "slot_1.json"
        if directory.is_symlink() or slot.is_symlink():
            raise ValueError("Unsafe player save path")
        if not slot.exists():
            return []
        if not slot.is_file() or not 0 < slot.stat().st_size <= 512 * MIB:
            raise ValueError("Invalid or oversized player save")
        return [f"--player-save={slot}"]

    def _trim(self, folder, job):
        files, config = job["files"], job["config"]
        size = sum(row["size"] for row in files)
        while len(files) > config["keep"] or size > config["max_mb"] * MIB:
            if len(files) <= 1:
                raise ValueError("Save exceeds max_mb")
            row = files[0]
            try:
                (folder / row["file"]).lstat()
            except FileNotFoundError:
                pass  # Interrupted between removing an expired file and persisting its removal.
            else:
                self._checked(folder, row).unlink()
            size -= files.pop(0)["size"]

    def _execute(self, job, args, output):
        limit = job["config"]["max_mb"] * MIB
        command = [sys.executable, "-I", "-c", _LAUNCH, str(limit), str(os.getpid()),
                   str(self.exe), *args, f"--output={output}"]
        with self.lock:
            if job["state"] == "pausing":
                return False
            proc = self.process = subprocess.Popen(command, stdin=subprocess.DEVNULL,
                                                   stdout=subprocess.PIPE, stderr=subprocess.STDOUT,
                                                   text=True, errors="replace")
        last = ""
        try:
            with proc.stdout:
                for line in proc.stdout:
                    if line.startswith("SETTING_TELEMETRY "):
                        sample = json.loads(line.split(" ", 1)[1])
                        with self.lock:
                            self.day = sample["day"]
                            self.monitor.record(sample, self._rss(job))
                    elif line.startswith("SETTING_ADVANCE_PROGRESS "):
                        with self.lock:
                            self.day = json.loads(line.split(" ", 1)[1])["day"]
                            self._rss(job)
                    else:
                        last = line.strip()[-512:]
            code = proc.wait()
        finally:
            if proc.poll() is None:
                proc.kill()
                proc.wait()
            with self.lock:
                self.process = None
            (output.parent / f".teros-simulation-{proc.pid}.tmp").unlink(missing_ok=True)
        if job["state"] == "pausing":
            return False
        if code:
            if "File too large" in last or code == -25:
                raise ValueError("Save exceeds max_mb. The last checkpoint is retained.")
            raise ValueError(last or f"Simulation exited with code {code}")
        if not output.is_file() or output.is_symlink() or not 0 < output.stat().st_size <= limit:
            raise ValueError("Missing or oversized simulation output")
        return True

    def run(self):
        name = self.name
        job = self.manager.jobs[name]
        config = job["config"]
        outcome, error = "paused", None
        try:
            folder = self.manager._folder(name)
            staging = folder / ".staging"
            if staging.is_symlink() or not staging.is_dir():
                raise ValueError("Managed staging area is missing or replaced")
            # A killed server can leave an unfinished atomic write here.
            for path in staging.glob(".teros-simulation-*.tmp"):
                if re.fullmatch(r"\.teros-simulation-\d+\.tmp", path.name):
                    path.unlink()
            candidate = staging / "next"
            while True:
                with self.lock:
                    self._trim(folder, job)
                    if job["state"] == "pausing":
                        break
                    saved = job["saved_day"]
                    previous = self._checked(folder, job["files"][-1]) if job["files"] else None
                if previous and candidate.exists() and candidate.samefile(previous):
                    candidate.unlink()
                if job["needs_index"]:
                    self.manager.ingest(self.manager.db, self.exe, name, previous)
                    with self.lock:
                        job["needs_index"] = False
                        self.manager._persist(name)
                if saved == config["days"]:
                    outcome = "complete"
                    break
                if previous:
                    days = min(config["interval"], config["days"] - saved)
                    target = saved + days
                    args = ["advance", f"--input={previous}", f"--days={days}"]
                    args.extend(self._player_args(folder))
                    if self.manager.telemetry:
                        args.append("--telemetry")
                else:
                    target = 0
                    args = ["generate", *(f"--{k.replace('_', '-')}={config[k]}" for k in GENERATION)]
                    # Queued configurations predating this option keep the old default.
                    if config.get("magic", "off") != "auto":
                        args.append(f"--magic={config.get('magic', 'off')}")
                    if config.get("pack_limit", 96) != 96:
                        args.append(f"--pack-limit={config['pack_limit']}")
                    race_weights = RACES[config.get("resident_races", "human")]
                    if race_weights:
                        args.append(f"--resident-races={race_weights}")
                final = target == config["days"]
                destination = folder / ("world.json" if final else f"day-{target}.json")
                # Never replace an existing run file. The second link allows
                # recovery from a crash between publication and the DB commit.
                if destination.is_symlink() or candidate.is_symlink():
                    raise ValueError("Unsafe output file")
                if destination.exists():
                    if not candidate.exists() or not candidate.samefile(destination):
                        raise ValueError("Output path already in use")
                else:
                    candidate.unlink(missing_ok=True)
                    if not self._execute(job, args, candidate):
                        candidate.unlink(missing_ok=True)
                        break
                    os.link(candidate, destination)
                stat = destination.stat()
                with self.lock:
                    job["files"].append(dict(file=destination.name, inode=stat.st_ino,
                                             size=stat.st_size, mtime=stat.st_mtime_ns))
                    job.update(saved_day=target, needs_index=True)
                    if self.manager.telemetry:
                        job["telemetry"] = self.monitor.snapshot()
                    if job["state"] != "pausing":
                        job["state"] = "running"
                    self.day = target
                    now = time.monotonic()
                    job["elapsed_seconds"] += now - self.started
                    self.started = now
                    self.manager._persist(name)  # Durable new recovery point before pruning the old one.
                    candidate.unlink()
        except Exception as exc:
            logging.exception("Job %s failed", name)
            outcome, error = "failed", str(exc)[:512]
        finally:
            with self.lock:
                job["elapsed_seconds"] += time.monotonic() - self.started
                job.update(state=outcome, error=error)
                del self.manager.workers[name]
                self.manager._persist(name)
                self.manager._dispatch()

"""On-demand local maps from the same Rust export that Godot imports."""
import functools
import json
from pathlib import Path
import subprocess
import tempfile
import threading


_limit = threading.BoundedSemaphore(1)


def stamp(stat):
    return f"{stat.st_dev}/{stat.st_ino}/{stat.st_mtime_ns}/{stat.st_size}"


def generate(db, exe, run, site, day, *, campaign=False):
    row = db.execute("""SELECT p.source,p.stamp,p.sites,r.info
                        FROM plan_sources p JOIN runs r ON p.run=r.id
                        WHERE p.run=? AND r.day=?""", (run, day)).fetchone()
    if row is None or site not in json.loads(row[2]):
        raise ValueError("Reindex the latest save to inspect this site.")
    source, expected = Path(row[0]), row[1]
    info = json.loads(row[3])
    if not _limit.acquire(blocking=False):
        raise ValueError("Another plan is being prepared. Try again shortly.")
    try:
        if source.is_symlink() or stamp(source.stat()) != expected:
            raise ValueError("The checkpoint has changed. Refresh the run.")
        if campaign:
            page = _project(exe.resolve(), source, expected, site, True)
            result = page["settlements"][site]
            if page["start"] != site or page["campaign"]["version"] != 1:
                raise ValueError("Unexpected campaign page")
        else:
            result = _export(exe.resolve(), source, expected, site)
        if (result["day"] != day or result["world_id"] != info["world"]
                or result["window"]["site"] != site or result["physical"]["version"] != 1):
            raise ValueError("The plan does not match the selected checkpoint.")
        return page if campaign else result
    finally:
        _limit.release()


@functools.lru_cache(maxsize=32)
def _export(exe, source, expected, site):
    return _project(exe, source, expected, site)


def _project(exe, source, expected, site, campaign=False):
    # No browser-provided path or executable. The CLI revalidates the full save.
    with tempfile.TemporaryDirectory() as directory:
        path = Path(directory) / "site.json"
        subprocess.run([str(exe), "construction-export", "--physical=terrain_v1",
                        f"--input={source}", f"--campaign={site}" if campaign else f"--site={site}", f"--output={path}"],
                       check=True, timeout=120, stdin=subprocess.DEVNULL,
                       stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        if stamp(source.stat()) != expected:
            raise ValueError("The save rotated while preparing the plan. Refresh the run.")
        return json.loads(path.read_bytes())

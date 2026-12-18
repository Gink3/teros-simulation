"""Publish a private campaign as immutable generations, with one commit pointer."""
import argparse
import fcntl
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import tempfile
import time
import uuid

import live_delta

DAY = 86400


def checksum(path):
    h = hashlib.sha256()
    with path.open("rb") as f:
        for block in iter(lambda: f.read(1024 * 1024), b""):
            h.update(block)
    return h.hexdigest()


def sync_dir(directory):
    fd = os.open(directory, os.O_RDONLY | os.O_DIRECTORY)
    try:
        os.fsync(fd)
    finally:
        os.close(fd)


def publish(root, manifest):
    with tempfile.NamedTemporaryFile(dir=root, mode="w", delete=False) as f:
        json.dump(manifest, f, indent=2)
        f.flush()
        os.fsync(f.fileno())
    os.replace(f.name, root / "current.json")
    sync_dir(root)


def check(root, record):
    name = record["generation"]
    if uuid.UUID(hex=name).hex != name:
        raise ValueError("Invalid generation")
    folder = root / name
    for filename in ["world.json", "region.json"] + (["slot.json"] if record.get("slot") else []):
        if checksum(folder / filename) != record["files"][filename]:
            raise ValueError("Damaged generation " + name)
    return folder


def advance_clock(old, elapsed, start):
    # Fresh characters enter at the configured morning hour. Only time after
    # that instant belongs to the expedition. Retain fractions across saves.
    origin = old["clock"] if old.get("slot") else start
    if elapsed < origin:
        raise ValueError("Local clock predates branch")
    return divmod(old.get("remainder", 0) + elapsed - origin, DAY)


def run(args):
    root = args.directory.resolve()
    root.mkdir(parents=True, exist_ok=True)
    with (root / "campaign.lock").open("a") as lock:
        fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
        current = root / "current.json"
        manifest = json.loads(current.read_bytes()) if current.exists() else {}
        if args.action == "recover":
            prior = manifest.get("previous")
            if not prior:
                raise ValueError("No prior generation")
            check(root, prior)
            publish(root, {"current": prior, "previous": manifest["current"]})
            return prior
        old = manifest.get("current")
        if (args.action == "init") == bool(old):
            raise ValueError("Choose an unused directory for init, an existing branch otherwise")
        folder = check(root, old) if old else None
        if args.action == "status":
            return old
        if not old and not args.input:
            raise ValueError("init requires --input")
        if old and not args.slot:
            raise ValueError("sync requires --slot")
        start = time.monotonic()
        exe = str(args.exe.resolve())
        with tempfile.TemporaryDirectory(dir=root) as tmp:
            stage = Path(tmp)
            region, world = stage / "region.json", stage / "world.json"
            slot_hash, elapsed, site = None, 0, args.site
            generation = uuid.uuid4().hex
            live = getattr(args, "live", False)
            remainder = 0
            if not old:
                shutil.copyfile(args.input, world)
            else:
                slot = stage / "slot.json"
                shutil.copyfile(args.slot, slot)
                slot_hash = checksum(slot)
                if old["slot"] == slot_hash:
                    if live:
                        args.delta = live_delta.encode(json.loads(slot.read_bytes())["playable_region"],
                                                       json.loads((folder / "region.json").read_bytes()),
                                                       old.get("sequence", 0))
                    return old
                save = json.loads(slot.read_bytes())
                request = save["playable_region"]["campaign"]
                if request["revision"] != old["revision"]:
                    raise ValueError("Different checkpoint. Refresh the saved expedition or recover its branch.")
                if "stairs" in request.get("ow", {}):
                    raise ValueError("Return downstairs before synchronizing")
                if {"poi_level", "army_battle"}.intersection(request.get("ow", {})):
                    raise ValueError("Finish the encounter and return to the surface before synchronizing")
                if old.get("branch") and old["branch"] != request.get("ow", {}).get("branch"):
                    raise ValueError("Unrelated expedition. Use its private branch.")
                if save["interior_state"]["return"] or request["trail"] or "room" in request or "cargo" in request:
                    raise ValueError("Return outside and resolve cargo before synchronizing")
                site = save["fixture"]["floor"]["rendering"]["construction_window"]["window"]["site"]
                elapsed = int(save["clock_state"]["seconds"])
                if elapsed < old["clock"]:
                    raise ValueError("Local clock predates branch")
                if live:
                    days, remainder = advance_clock(old, elapsed, args.start_clock)
                    args.worker.request(input=folder / "world.json", output=world, slot=slot,
                                        page=region, site=site, generation=old["generation"],
                                        next=generation, days=days, seconds=remainder, clock=elapsed)
                else:
                    days = max(1, (elapsed - old["clock"]) // DAY)
                    subprocess.run([exe, "advance", f"--input={folder / 'world.json'}",
                                    f"--output={world}", f"--days={days}", f"--player-save={slot}"],
                                   stdout=subprocess.DEVNULL, check=True)
            if not live:
                subprocess.run([exe, "construction-export", f"--campaign={site}",
                                f"--input={world}", f"--output={region}"], check=True)
            page = json.loads(region.read_bytes())
            book = page["campaign"]
            if old and (book["parent"] != old["revision"] or book["confirmed"] != request.get("batch")
                        or book["ack"] != request["ack"] + len(request["events"])
                        or book.get("ow") != request.get("ow")):
                raise ValueError("Mismatched campaign acknowledgement")
            record = dict(generation=generation, revision=book["revision"], day=book["day"],
                          branch=book.get("ow", {}).get("branch"),
                          world=book["world"], site=page["start"], clock=elapsed, slot=slot_hash,
                          sites=len(page["settlements"]), ack=book["ack"], schema=book["version"],
                          files={p.name: checksum(p) for p in stage.iterdir()},
                          bytes=sum(p.stat().st_size for p in stage.iterdir()),
                          seconds=round(time.monotonic()-start, 3))
            record.update(sequence=(old or {}).get("sequence", 0)+1, remainder=remainder, live=live)
            if live:
                # Do not commit if the exact submitted page cannot be patched.
                args.delta = live_delta.encode(save["playable_region"], page, record["sequence"])
            destination = root / record["generation"]
            destination.mkdir()
            for p in stage.iterdir():
                with p.open("rb") as f:
                    os.fsync(f.fileno())
                p.rename(destination / p.name)
            sync_dir(destination)
            check(root, record)
            publish(root, {"current": record, "previous": old})
            # Only retire a superseded automatic generation owned by this server.
            # Keep the initial world, manual generations and one-step recovery.
            prior = manifest.get("previous") or {}
            if live and prior.get("live") and prior.get("generation") not in (generation, old["generation"]):
                name = prior["generation"]
                if len(name) == 32 and all(c in "0123456789abcdef" for c in name):
                    retired = root / name
                    if not retired.is_symlink():
                        try:
                            for filename in ("world.json", "region.json", "slot.json"):
                                (retired / filename).unlink(missing_ok=True)
                            retired.rmdir()
                        except OSError:
                            # Cleanup can never invalidate an acknowledged generation.
                            pass
            return record


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("action", choices=["init", "sync", "status", "recover"])
    parser.add_argument("directory", type=Path)
    parser.add_argument("--exe", type=Path, default=Path("target/release/teros-simulation"))
    parser.add_argument("--input", type=Path)
    parser.add_argument("--site", default="auto")
    parser.add_argument("--slot", type=Path)
    opts = parser.parse_args()
    try:
        result = run(opts)
        print(json.dumps(result, indent=2))
        print(opts.directory.resolve() / result["generation"] / "region.json")
    except (KeyError, ValueError, OSError, subprocess.CalledProcessError) as exc:
        parser.error(str(exc))

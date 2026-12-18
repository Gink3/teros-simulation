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
from live_worker import Worker, setting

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


def write_pointer(root, name, manifest):
    with tempfile.NamedTemporaryFile(dir=root, mode="w", delete=False) as f:
        json.dump(manifest, f, indent=2)
        f.flush()
        os.fsync(f.fileno())
    os.replace(f.name, root / name)
    sync_dir(root)


def publish(root, manifest):
    write_pointer(root, "current.json", manifest)
    write_pointer(root, "committed.json", manifest)


def generation_folder(root, record):
    name = record["generation"]
    if uuid.UUID(hex=name).hex != name:
        raise ValueError("Invalid generation")
    if (root / name).is_symlink():
        raise ValueError("Unexpected campaign symlink")
    return root / name


def check(root, record):
    folder = generation_folder(root, record)
    required = ["world.json", "region.json"]
    if record.get("slot"):
        required.append("slot.json")
    if "report.json" in record["files"]:
        required.append("report.json")
    for filename in required:
        if checksum(folder / filename) != record["files"][filename]:
            raise ValueError("Damaged generation " + record["generation"])
    return folder


def advance_clock(old, elapsed, start):
    # Fresh characters enter at the configured morning hour. Only time after
    # that instant belongs to the expedition. Retain fractions across saves.
    origin = old["clock"] if old.get("slot") else start
    if elapsed < origin:
        raise ValueError("Local clock predates branch")
    return divmod(old.get("remainder", 0) + elapsed - origin, DAY)


def load_manifest(root, allow_backup):
    current = root / "current.json"
    backup = root / "committed.json"
    if not current.exists() and not backup.exists():
        return {}
    try:
        manifest = json.loads(current.read_bytes())
        if not isinstance(manifest, dict) or not isinstance(manifest.get("current"), dict):
            raise ValueError("Invalid campaign manifest")
        return manifest
    except (FileNotFoundError, ValueError):
        if not allow_backup or not backup.exists():
            raise
        manifest = json.loads(backup.read_bytes())
        if not isinstance(manifest, dict) or not isinstance(manifest.get("current"), dict):
            raise ValueError("Invalid recovery pointer")
        return manifest


def records(manifest):
    return [r for r in (manifest.get("current"), manifest.get("previous"),
                        *manifest.get("history", [])) if r]


def snapshots(manifest, current):
    """Retain a bounded chain plus the direct parent, even for large saves."""
    limit = setting("TEROS_LIVE_SNAPSHOTS", 3, 2, 8)
    budget = setting("TEROS_LIVE_MIB", 256, 16, 8192) * 1024 ** 2
    candidates = records(manifest)
    prior = candidates[0] if candidates else None
    kept = [current] + candidates[:1]
    retired = []
    size = sum(r["bytes"] for r in kept)
    for row in candidates[1:]:
        if not row.get("live"):
            # The offline CLI's immutable generations are never garbage collected.
            continue
        if len(kept) >= limit or size + row["bytes"] > budget:
            retired.append(row)
        else:
            kept.append(row)
            size += row["bytes"]
    return dict(current=current, previous=prior, history=kept[2:]), retired


def retire(root, row):
    # Never remove extra files a user placed in a snapshot folder.
    try:
        folder = generation_folder(root, row)
        for filename in ("world.json", "region.json", "slot.json", "report.json"):
            if filename in row["files"]:
                (folder / filename).unlink(missing_ok=True)
        folder.rmdir()
    except (OSError, ValueError):
        pass


def replay(root, manifest, exe, verify=False, replacement=None):
    """Regenerate the exact event batch using the original, hash-bound player slot."""
    current = manifest["current"]
    if not current.get("live"):
        raise ValueError("Replay requires a live generation")
    snapshots_by_id = {r["generation"]: r for r in records(manifest)}
    parent = snapshots_by_id.get(current.get("source")) if "source" in current else manifest.get("previous")
    if not parent or parent["generation"] == current["generation"]:
        raise ValueError("Replay needs the retained parent generation")
    folder = generation_folder(root, current)
    prior = generation_folder(root, parent)
    if checksum(prior / "world.json") != parent["files"]["world.json"]:
        raise ValueError("Replay source world is damaged")
    slot = replacement or folder / "slot.json"
    if checksum(slot) != current["slot"]:
        raise ValueError("Supply the original submitted slot with --slot for replay")
    with tempfile.TemporaryDirectory(dir=root) as tmp:
        stage = Path(tmp)
        worker = Worker(exe)
        try:
            worker.request(input=prior / "world.json", output=stage / "world.json",
                           slot=slot, page=stage / "region.json", site=current["site"],
                           generation=parent["generation"], next=current["generation"],
                           days=current["day"]-parent["day"], seconds=current["remainder"],
                           clock=current["clock"],
                           report=stage / "report.json" if "report.json" in current["files"] else None)
        finally:
            worker.close()
        if replacement:
            shutil.copyfile(replacement, stage / "slot.json")
        # Check both artifacts first. A different engine or mismatched event
        # stream must never replace the current world or publish a new revision.
        expected = set(current["files"])
        if not replacement:
            expected.discard("slot.json")
        if {path.name for path in stage.iterdir()} != expected:
            raise ValueError("Replay produced different files. Use the original simulator build.")
        for path in stage.iterdir():
            if checksum(path) != current["files"][path.name]:
                raise ValueError("Replay mismatch. Use the original simulator build.")
        if not verify:
            folder.mkdir(exist_ok=True)
            for path in stage.iterdir():
                with path.open("rb") as file:
                    os.fsync(file.fileno())
                os.replace(path, folder / path.name)
            sync_dir(folder)
            check(root, current)
    return current


def run(args):
    root = args.directory.resolve()
    root.mkdir(parents=True, exist_ok=True)
    with (root / "campaign.lock").open("a") as lock:
        fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
        manifest = load_manifest(root, args.action in ("resume", "recover", "replay"))
        if args.action in ("resume", "replay"):
            if not manifest:
                raise ValueError("Initialize a campaign first")
            try:
                check(root, manifest["current"])
            except (ValueError, FileNotFoundError):
                replay(root, manifest, args.exe, replacement=getattr(args, "slot", None))
            else:
                if args.action == "replay":
                    replay(root, manifest, args.exe, verify=True)
            # Republish a damaged pointer only after validating every artifact.
            for name in ("current.json", "committed.json"):
                try:
                    if json.loads((root / name).read_bytes()) == manifest:
                        continue
                except (FileNotFoundError, ValueError):
                    pass
                write_pointer(root, name, manifest)
            return manifest["current"]
        if args.action == "recover":
            prior = manifest.get("previous")
            if getattr(args, "generation", None):
                prior = next((r for r in records(manifest)[1:] if r["generation"] == args.generation), None)
            if not prior:
                raise ValueError("No prior generation")
            check(root, prior)
            publish(root, dict(current=prior, previous=manifest["current"],
                               history=[r for r in records(manifest)[1:] if r != prior]))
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
                                        report=stage / "report.json",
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
                record["source"] = old["generation"]
                args.zones = page.get("atlas", {}).get("live_zones")
                args.delta = live_delta.encode(save["playable_region"], page, record["sequence"])
            new_manifest, retired = snapshots(manifest, record)
            destination = root / record["generation"]
            destination.mkdir()
            for p in stage.iterdir():
                with p.open("rb") as f:
                    os.fsync(f.fileno())
                p.rename(destination / p.name)
            sync_dir(destination)
            check(root, record)
            publish(root, new_manifest)
            for row in retired:
                retire(root, row)
            return record


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("action", choices=["init", "sync", "status", "recover", "resume", "replay"])
    parser.add_argument("directory", type=Path)
    parser.add_argument("--exe", type=Path, default=Path("target/release/teros-simulation"))
    parser.add_argument("--input", type=Path)
    parser.add_argument("--generation", help="specific retained generation for recover")
    parser.add_argument("--site", default="auto")
    parser.add_argument("--slot", type=Path)
    opts = parser.parse_args()
    try:
        result = run(opts)
        print(json.dumps(result, indent=2))
        print(opts.directory.resolve() / result["generation"] / "region.json")
    except (KeyError, ValueError, OSError, subprocess.CalledProcessError) as exc:
        parser.error(str(exc))

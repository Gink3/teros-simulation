"""Publish a private campaign as immutable generations, with one commit pointer."""
import argparse
from contextlib import contextmanager
import fcntl
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import time
import uuid

import live_delta
from live_worker import Worker, setting

DAY = 86400
ARTIFACTS = ("world.json", "region.json", "slot.json", "report.json")
PENDING = ".campaign-pending.json"
INDEX = ".campaign-index.json"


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


def digest(data):
    return hashlib.sha256(json.dumps(data, sort_keys=True, separators=(",", ":")).encode()).hexdigest()


def write_pointer(root, name, manifest):
    # All writers hold campaign.lock. A fixed private scratch file also
    # bounds debris after process termination during a pointer write.
    scratch = root / ".campaign-pointer.tmp"
    scratch.unlink(missing_ok=True)
    with open(scratch, "x", opener=lambda p, flags: os.open(p, flags, 0o600)) as f:
        json.dump(dict(manifest, checksum=digest(manifest)), f, indent=2)
        f.flush()
        os.fsync(f.fileno())
    os.replace(scratch, root / name)
    sync_dir(root)


def publish(root, manifest):
    write_pointer(root, "current.json", manifest)
    write_pointer(root, "committed.json", manifest)


def generation_folder(root, record):
    name = record["generation"]
    if not isinstance(name, str) or uuid.UUID(hex=name).hex != name:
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
        path = folder / filename
        if path.is_symlink() or checksum(path) != record["files"][filename]:
            raise ValueError("Damaged generation " + record["generation"])
    return folder


def advance_clock(old, elapsed, start):
    # Fresh characters enter at the configured morning hour. Only time after
    # that instant belongs to the expedition. Retain fractions across saves.
    origin = old["clock"] if old.get("slot") else start
    if elapsed < origin:
        raise ValueError("Local clock predates branch")
    return divmod(old.get("remainder", 0) + elapsed - origin, DAY)


def read_pointer(path):
    data = json.loads(path.read_bytes())
    if not isinstance(data, dict):
        raise ValueError("Invalid campaign pointer")
    if path.name in (PENDING, INDEX) and "checksum" not in data:
        raise ValueError("Missing transaction checksum")
    if "checksum" in data and data.pop("checksum") != digest(data):
        raise ValueError("Damaged campaign pointer")
    return data


def read_manifest(path):
    data = read_pointer(path)
    # Older campaigns have no checksum. Require a usable record before
    # accepting a syntactically valid but incomplete primary pointer.
    if not data.get("current") or not isinstance(data.get("history", []), list):
        raise ValueError("Invalid campaign manifest")
    seen = set()
    for row in records(data):
        if not isinstance(row, dict) or not isinstance(row.get("files"), dict):
            raise ValueError("Invalid snapshot record")
        if not {"generation", "day", "clock", "bytes", "slot", "revision", "branch"} <= row.keys():
            raise ValueError("Incomplete snapshot record")
        generation_folder(path.parent, row)
        if row["generation"] in seen or not {"world.json", "region.json"} <= row["files"].keys():
            raise ValueError("Invalid retained generation")
        if row["slot"] != row["files"].get("slot.json"):
            raise ValueError("Mismatched slot receipt")
        seen.add(row["generation"])
    return data


def load_manifest(root, allow_backup):
    current = root / "current.json"
    backup = root / "committed.json"
    if not current.exists() and not backup.exists():
        return {}
    try:
        return read_manifest(current)
    except (FileNotFoundError, ValueError):
        if not allow_backup or not backup.exists():
            raise
        return read_manifest(backup)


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
        for filename in ARTIFACTS:
            if filename in row["files"]:
                (folder / filename).unlink(missing_ok=True)
        if row.get("indexed"):
            (folder / INDEX).unlink(missing_ok=True)
        folder.rmdir()
    except (OSError, ValueError):
        pass


@contextmanager
def staging(root):
    # Use only our reserved names. Preserve unrelated files on interruption.
    path = root / ".campaign-stage"
    clean_stage(root)
    path.mkdir(mode=0o700)
    try:
        yield path
    finally:
        clean_stage(root)


def clean_stage(root):
    path = root / ".campaign-stage"
    if path.is_symlink():
        raise ValueError("Unexpected campaign staging symlink")
    if path.exists():
        for filename in (*ARTIFACTS, INDEX):
            (path / filename).unlink(missing_ok=True)
        path.rmdir()


def finish_pending(root, manifest):
    # Crash before publication leaves an uncommitted folder. A crash
    # afterwards can leave old snapshots that still count against the budget.
    path = root / PENDING
    if not path.exists():
        return
    pending = read_pointer(path)
    active = {r["generation"] for r in records(manifest)}
    new = pending["new"]
    if new["generation"] in active:
        for row in pending["retire"]:
            if row["generation"] not in active and row.get("live"):
                retire(root, row)
    elif pending["base"] == manifest.get("current", {}).get("generation"):
        retire(root, new)
    else:
        raise ValueError("Interrupted publication does not match this campaign")
    path.unlink()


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
    with staging(root) as stage:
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


def restore_index(root, generation):
    # Never guess which generation the player wants or automatically replay
    # one that may have been rolled back. Rebuild only from a named snapshot.
    folder = generation_folder(root, {"generation": generation})
    if (folder / INDEX).is_symlink() or (root / PENDING).exists():
        raise ValueError("Resolve the pending publication or restore from backup first")
    manifest = read_manifest(folder / INDEX)
    selected = manifest["current"]
    if selected["generation"] != generation:
        raise ValueError("Snapshot index belongs to a different generation")
    check(root, selected)
    retained = []
    for row in records(manifest)[1:]:
        try:
            check(root, row)
        except (ValueError, FileNotFoundError):
            continue
        retained.append(row)
    publish(root, dict(current=selected, previous=retained[0] if retained else None,
                       history=retained[1:]))
    return selected


def run(args):
    root = args.directory.resolve()
    root.mkdir(parents=True, exist_ok=True)
    with (root / "campaign.lock").open("a") as lock:
        fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
        rebuild = args.action == "recover" and getattr(args, "generation", None)
        try:
            manifest = load_manifest(root, args.action in ("resume", "recover", "replay"))
        except ValueError:
            if not rebuild:
                raise
            return restore_index(root, args.generation)
        if not manifest and rebuild:
            return restore_index(root, args.generation)
        if not manifest and args.action == "init" and any(root.glob("*/region.json")):
            raise ValueError("Existing generations found. Recover the branch before continuing.")
        if args.action == "status":
            if not manifest:
                raise ValueError("Initialize a campaign first")
            check(root, manifest["current"])
            return manifest["current"]
        clean_stage(root)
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
                    if read_manifest(root / name) == manifest:
                        continue
                except (FileNotFoundError, ValueError):
                    pass
                write_pointer(root, name, manifest)
            finish_pending(root, manifest)
            return manifest["current"]
        finish_pending(root, manifest)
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
        if not old and not args.input:
            raise ValueError("init requires --input")
        if old and not args.slot:
            raise ValueError("sync requires --slot")
        start = time.monotonic()
        exe = str(args.exe.resolve())
        with staging(root) as stage:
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
                        if getattr(args, "http", False):
                            args.body = live_delta.wire(args.delta, old.get("remainder", 0))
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
                          files={p.name: slot_hash if p.name == "slot.json" else checksum(p)
                                 for p in stage.iterdir()},
                          bytes=sum(p.stat().st_size for p in stage.iterdir()),
                          seconds=round(time.monotonic()-start, 3))
            record.update(sequence=(old or {}).get("sequence", 0)+1, remainder=remainder, live=live)
            if live:
                # Do not commit if the exact submitted page cannot be patched.
                record["source"] = old["generation"]
                args.zones = page.get("atlas", {}).get("live_zones")
                args.delta = live_delta.encode(save["playable_region"], page, record["sequence"])
                if getattr(args, "http", False):
                    args.body = live_delta.wire(args.delta, remainder)
            record["indexed"] = True
            new_manifest, retired = snapshots(manifest, record)
            # Keep a self-contained receipt with the snapshot. The index
            # describes the payload, so it is excluded from its own digest.
            with (stage / INDEX).open("x") as index:
                json.dump(dict(new_manifest, checksum=digest(new_manifest)), index)
            destination = root / record["generation"]
            # Hash each new artifact once. Renaming the same fsynced directory
            # does not change the files, so a second full checksum pass is redundant.
            for p in stage.iterdir():
                with p.open("rb") as f:
                    os.fsync(f.fileno())
            sync_dir(stage)
            write_pointer(root, PENDING, dict(new=record, retire=retired,
                                             base=old["generation"] if old else None))
            stage.rename(destination)
            sync_dir(root)
            publish(root, new_manifest)
            finish_pending(root, new_manifest)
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

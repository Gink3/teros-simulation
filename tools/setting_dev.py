#!/usr/bin/env python3
"""Focused simulation checks, checkpoint replays, and detached release acceptance."""
import argparse
import hashlib
import json
from pathlib import Path
import re
import resource
import shutil
import signal
import subprocess
import sys
import time

ROOT = Path(__file__).resolve().parents[1]
CHECKS = {
    "food": ("food_pass_index", "economy_food_support"),
    "travel": ("group_retirement_ownership", "residents_migration_parity"),
    "succession": ("office_reference", "contested_closures_reference"),
    "history": ("history_port", "checkpoint_reference"),
}


def record(directory, name, data):
    target = directory / name
    pending = target.with_suffix(".tmp")
    pending.write_text(json.dumps(data, indent=2) + "\n", encoding="utf-8")
    pending.replace(target)


def copy_with_hash(source, destination):
    digest = hashlib.sha256()
    with source.open("rb") as reader, destination.open("xb") as writer:
        for block in iter(lambda: reader.read(1024 * 1024), b""):
            digest.update(block)
            writer.write(block)
    return digest.hexdigest()


def launch_args(options, directory, binary, source):
    step = options.jobs is not None
    command = [str(binary), "step" if step else "advance",
               f"--input={source}", f"--output={directory / 'world.json'}"]
    if step:
        command.append(f"--jobs={options.jobs}")
    else:
        command += [f"--days={options.days}", f"--profile-output={directory / 'phases.json'}"]
        if options.checkpoint_interval:
            command += [f"--checkpoint-directory={directory / 'checkpoints'}",
                        f"--checkpoint-interval={options.checkpoint_interval}"]
        if options.details:
            command += ["--profile-stages", "--profile-functions", "--profile-validation"]
        if options.reuse_final_checkpoint:
            command.append("--reuse-final-checkpoint")
    if options.address_space_mib is not None:
        command[:0] = ["prlimit", f"--as={options.address_space_mib * 1024 ** 2}", "--"]
    return command


def worker(directory):
    manifest = json.loads((directory / "request.json").read_text(encoding="utf-8"))
    # A submitted directory belongs to one worker. A continuation needs a new one.
    (directory / "worker.started").touch(exist_ok=False)
    started = time.monotonic()
    first_result = None
    request_to_first_result = None
    checkpoint = None
    process = None
    interrupted = None
    state = {"state": "running", "exit_code": None}
    record(directory, "status.json", state)

    def stop(signum, _frame):
        nonlocal interrupted
        interrupted = signum
        if process is not None and process.poll() is None:
            process.terminate()

    handlers = {sig: signal.signal(sig, stop) for sig in (signal.SIGINT, signal.SIGTERM)}
    try:
        with (directory / "process.log").open("w", encoding="utf-8", buffering=1) as log:
            with subprocess.Popen(manifest["command"], cwd=ROOT, stdout=subprocess.PIPE,
                                  stderr=subprocess.STDOUT, text=True, errors="replace") as process:
                if interrupted is not None:
                    process.terminate()
                for line in process.stdout:
                    log.write(line)
                    prefix, _, payload = line.partition(" ")
                    if prefix == "SETTING_ADVANCE_CHECKPOINT":
                        observed = Path(json.loads(payload)["path"]).resolve()
                        if observed.parent == directory / "checkpoints" and observed.is_file():
                            checkpoint = str(observed)
                            state["latest_checkpoint"] = checkpoint
                            record(directory, "status.json", state)
                    if first_result is None and prefix in {
                        "SETTING_ADVANCE_PROGRESS", "SETTING_STEP_OK", "SETTING_ADVANCE_OK"
                    }:
                        if prefix != "SETTING_ADVANCE_PROGRESS" or json.loads(payload)["completed"] > 0:
                            first_result = time.monotonic() - started
                            request_to_first_result = time.time() - manifest["created_unix"]
                            state.update(worker_to_first_result_seconds=first_result,
                                         request_to_first_result_seconds=request_to_first_result)
                            record(directory, "status.json", state)
                code = process.wait()
        state["exit_code"] = code
        if interrupted is not None:
            state.update(state="interrupted", signal=interrupted)
        elif code == 0 and (directory / "world.json").is_file():
            state["state"] = "complete"
        else:
            state["state"] = "failed"
    except (OSError, ValueError, KeyError) as error:
        state.update(state="failed", error=str(error))
    finally:
        for sig, handler in handlers.items():
            signal.signal(sig, handler)
        state.update(latest_checkpoint=checkpoint, worker_to_first_result_seconds=first_result,
                     request_to_first_result_seconds=request_to_first_result,
                     worker_seconds=time.monotonic() - started,
                     request_elapsed_seconds=time.time() - manifest["created_unix"])
        if sys.platform.startswith("linux"):
            state["peak_child_rss_kib"] = resource.getrusage(resource.RUSAGE_CHILDREN).ru_maxrss
        record(directory, "status.json", state)
    if state["state"] == "complete":
        return 0
    code = state["exit_code"]
    if code is not None and code < 0:
        return 128 - code
    return code or 1


def parse_args(argv=None):
    parser = argparse.ArgumentParser(description=__doc__)
    commands = parser.add_subparsers(dest="mode", required=True)
    commands.add_parser("check", help="Run targeted tests against existing fixtures").add_argument(
        "area", choices=CHECKS)
    for mode in ("replay", "accept"):
        task = commands.add_parser(mode, help=(
            "Run from a saved world locally" if mode == "replay" else "Submit a pinned release run to systemd"))
        task.add_argument("input", type=Path)
        task.add_argument("directory", type=Path, help="New directory for logs and results")
        task.add_argument("--binary", type=Path, default=ROOT / "target" / (
            "debug" if mode == "replay" else "release") / "teros-simulation")
        duration = task.add_mutually_exclusive_group(required=True)
        duration.add_argument("--days", type=int)
        if mode == "replay":
            duration.add_argument("--jobs", type=int)
        else:
            task.set_defaults(jobs=None)
        task.add_argument("--checkpoint-interval", type=int, default=30 if mode == "accept" else None)
        task.add_argument("--address-space-mib", type=int, help="Optional Linux virtual memory limit")
        task.add_argument("--details", action="store_true", help="Include stage, function and validation profiles")
        task.add_argument("--reuse-final-checkpoint", action="store_true")
    worker_parser = commands.add_parser("worker")
    worker_parser.add_argument("directory", type=Path)
    options = parser.parse_args(argv)
    if options.mode in ("replay", "accept"):
        if (options.jobs if options.jobs is not None else options.days) < 1:
            parser.error("Duration must be positive")
        if options.jobs is not None and (options.checkpoint_interval is not None or options.details):
            parser.error("Checkpoint and profile options require --days")
        if options.address_space_mib is not None and options.address_space_mib < 1:
            parser.error("Address-space limit must be positive")
        if options.checkpoint_interval is not None and options.checkpoint_interval < 1:
            parser.error("Checkpoint interval must be positive")
        if options.reuse_final_checkpoint and options.checkpoint_interval is None:
            parser.error("--reuse-final-checkpoint requires --checkpoint-interval")
    return options


def main(argv=None):
    options = parse_args(argv)
    if options.mode == "check":
        command = ["cargo", "test", "--locked"]
        for target in CHECKS[options.area]:
            command += ["--test", target]
        started = time.monotonic()
        result = subprocess.run(command, cwd=ROOT, check=False)
        print(f"Focused check elapsed {time.monotonic() - started:.2f}s", flush=True)
        return result.returncode
    if options.mode == "worker":
        return worker(options.directory.resolve())

    created = time.time()
    directory = options.directory.resolve()
    source = options.input.resolve(strict=True)
    binary = options.binary.resolve(strict=True)
    if not source.is_file() or not binary.is_file():
        raise ValueError("Input and executable must be files")
    directory.mkdir(parents=True, exist_ok=False)
    request = {"mode": options.mode, "created_unix": created,
               "source": str(source), "binary": str(binary)}
    if options.mode == "accept":
        unit = "teros-accept-" + re.sub("[^a-zA-Z0-9-]", "-", directory.name)[:40]
        unit += "-" + hashlib.sha256(str(directory).encode()).hexdigest()[:10]
        request["unit"] = unit
    record(directory, "status.json", {"state": "preparing", "exit_code": None})
    try:
        if options.mode == "accept":
            pinned_binary, pinned_source = directory / "engine", directory / "input.json"
            request["binary_sha256"] = copy_with_hash(binary, pinned_binary)
            request["input_sha256"] = copy_with_hash(source, pinned_source)
            shutil.copymode(binary, pinned_binary)
            pinned_source.chmod(0o444)
            pinned_binary.chmod(pinned_binary.stat().st_mode & ~0o222)
            binary, source = pinned_binary, pinned_source
            capabilities = subprocess.run([str(binary), "capabilities"], cwd=ROOT, check=True,
                                          capture_output=True, text=True)
            request["capabilities"] = json.loads(capabilities.stdout)
            if request["capabilities"].get("build", {}).get("profile") != "release":
                raise ValueError("Acceptance requires an optimized release executable")
        request["command"] = launch_args(options, directory, binary, source)
        record(directory, "request.json", request)
        if options.mode == "accept":
            record(directory, "status.json", {"state": "submitted", "exit_code": None})
            subprocess.run(["systemd-run", "--user", f"--unit={unit}",
                            f"--working-directory={ROOT}", sys.executable, str(Path(__file__).resolve()),
                            "worker", str(directory)], check=True)
            print(f"{unit}: {directory / 'status.json'}", flush=True)
            return 0
    except (OSError, ValueError, subprocess.CalledProcessError) as error:
        record(directory, "status.json", {"state": "submission_failed", "exit_code": None,
                                          "error": str(error)})
        raise
    return worker(directory)


if __name__ == "__main__":
    try:
        raise SystemExit(main())
    except (OSError, ValueError, subprocess.CalledProcessError) as exc:
        sys.exit(str(exc))

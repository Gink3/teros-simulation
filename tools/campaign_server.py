"""Serve one initialized private campaign on loopback, optionally over an SSH tunnel."""
import argparse
import hmac
from http.server import BaseHTTPRequestHandler, HTTPServer
import json
import os
from pathlib import Path
import secrets
import subprocess
import tempfile
import time

import campaign
from live_worker import Worker


def token_for(root):
    path = root / "sync.token"
    if not path.exists():
        with open(path, "x", opener=lambda p, f: os.open(p, f, 0o600)) as f:
            f.write(secrets.token_hex(32) + "\n")
    token = path.read_text().strip()
    if len(token) != 64 or not token.isascii() or not token.isalnum():
        raise ValueError("Invalid private sync token")
    return token


def activity(root, worker, current, clock, zones, started, kind):
    """A single replaceable observation. Never copy the player's slot or token."""
    if not zones:
        return
    sample = dict(generation=current["generation"], clock=clock, zones=zones,
                  kind=kind, observed_at=time.time(),
                  latency_ms=round((time.monotonic() - started)*1000, 2))
    try:
        proc = Path("/proc") / str(worker.child.pid)
        stats = (proc / "stat").read_text().rsplit(")", 1)[1].split()
        sample["worker_cpu_seconds"] = (int(stats[11])+int(stats[12])) / os.sysconf("SC_CLK_TCK")
        sample["worker_rss_kib"] = int(stats[21])*os.sysconf("SC_PAGE_SIZE") // 1024
    except (AttributeError, IndexError, OSError, ValueError):
        pass
    # Best effort. A busy disk or a missing metrics source must not break play.
    tmp = None
    try:
        with tempfile.NamedTemporaryFile("w", dir=root, delete=False, encoding="utf-8") as dest:
            tmp = Path(dest.name)
            json.dump(sample, dest, separators=(",", ":"))
        os.replace(tmp, root / "activity.json")
    except OSError:
        if tmp is not None:
            try:
                tmp.unlink(missing_ok=True)
            except OSError:
                pass


class Endpoint(BaseHTTPRequestHandler):
    def setup(self):
        super().setup()
        self.connection.settimeout(30)

    def reply(self, status, body=b"{}"):
        self.send_response(status)
        self.send_header("Content-Type", "application/json")
        self.send_header("Content-Length", str(len(body)))
        self.send_header("Cache-Control", "no-store")
        self.end_headers()
        self.wfile.write(body)

    def pulse(self):
        # Read only the atomic pointer, not the world or its checksums, between
        # durable updates. The worker can reconstruct activity from its cache.
        length = int(self.headers.get("Content-Length", "0"))
        if not 0 < length <= 2048 or "Transfer-Encoding" in self.headers:
            return self.reply(413)
        query = json.loads(self.rfile.read(length))
        current = json.loads((self.server.root / "current.json").read_bytes())["current"]
        clock, center = query["clock"], query["center"]
        if (query["revision"] != current["revision"]
                or (current["branch"] and query.get("branch") != current["branch"])
                or type(clock) is not int
                or clock < current["clock"] or not isinstance(center, list) or len(center) != 2
                or any(type(v) is not int or not 0 <= v < 512 for v in center)):
            return self.reply(409)
        generation = current["generation"]
        started = time.monotonic()
        result = self.server.worker.request(input=self.server.root / generation / "world.json",
                                            generation=generation, center=center, clock=clock)
        activity(self.server.root, self.server.worker, current, clock, result["zones"], started, "pulse")
        return self.reply(200, json.dumps(dict(revision=current["revision"], clock=clock,
                                               zones=result["zones"]), separators=(",", ":")).encode())

    def dispatch(self):
        if self.headers.get("Origin") or not hmac.compare_digest(
                self.headers.get("Authorization", "").encode(), self.server.auth):
            return self.reply(403)
        route = (self.command, self.path)
        if route not in (("GET", "/v1/status"), ("GET", "/v1/page"), ("POST", "/v1/sync"), ("POST", "/v1/live"), ("POST", "/v1/pulse")):
            return self.reply(404)
        args = argparse.Namespace(directory=self.server.root, exe=self.server.exe,
                                  action="status", site="auto", slot=None)
        try:
            if self.path == "/v1/pulse":
                return self.pulse()
            if self.command == "POST":
                size = int(self.headers.get("Content-Length", "0"))
                if not 0 < size <= 512 * 1024**2 or "Transfer-Encoding" in self.headers:
                    return self.reply(413)
                with tempfile.NamedTemporaryFile(dir=args.directory) as f:
                    while size:
                        chunk = self.rfile.read(min(1 << 20, size))
                        if not chunk:
                            return self.reply(400)
                        f.write(chunk)
                        size -= len(chunk)
                    f.flush()
                    args.action, args.slot = "sync", Path(f.name)
                    if self.path == "/v1/live":
                        args.live = True
                        args.worker = self.server.worker
                        args.start_clock = int(self.headers.get("X-Start-Clock","28800"))
                        if not 0 <= args.start_clock < campaign.DAY:
                            return self.reply(400)
                    started = time.monotonic()
                    record = campaign.run(args)
            else:
                record = campaign.run(args)
            if self.path == "/v1/status":
                return self.reply(200, json.dumps({k: record.get(k) for k in
                                  ("branch", "revision", "clock", "slot", "day", "sequence", "remainder", "live")}).encode())
            if self.command == "GET" and record["slot"]:
                # An existing character must resume their own local save.
                return self.reply(409)
            page = args.directory / record["generation"] / "region.json"
            if self.path == "/v1/live":
                activity(self.server.root, self.server.worker, record, record["clock"],
                         getattr(args, "zones", None), started, "live")
                delta = args.delta
                delta["remainder"] = record.get("remainder", 0)
                return self.reply(200, json.dumps(delta, separators=(",", ":")).encode())
            return self.reply(200, page.read_bytes())
        except BlockingIOError:
            return self.reply(503)
        except (KeyError, IndexError, TypeError, ValueError, AttributeError, OverflowError,
                RecursionError, subprocess.CalledProcessError):
            return self.reply(409)
        except OSError:
            return self.reply(500)

    do_GET = do_POST = dispatch


def serve(root, exe, port):
    current = campaign.run(argparse.Namespace(directory=root, action="resume", exe=exe))
    auth = ("Bearer " + token_for(root)).encode()
    # Serialize expensive world advances. The CLI's file lock also protects against other writers.
    with HTTPServer(("127.0.0.1", port), Endpoint) as server:
        server.root, server.exe, server.auth = root, exe, auth
        server.worker = Worker(exe)
        try:
            server.worker.request(input=root / current["generation"] / "world.json", generation=current["generation"])
            print(f"Listening on 127.0.0.1:{server.server_port} · token file {root / 'sync.token'}", flush=True)
            server.serve_forever()
        finally:
            server.worker.close()


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("directory", type=Path)
    parser.add_argument("--exe", type=Path, default=Path("target/release/teros-simulation"))
    parser.add_argument("--port", type=int, default=8791)
    opts = parser.parse_args()
    serve(opts.directory.resolve(), opts.exe, opts.port)

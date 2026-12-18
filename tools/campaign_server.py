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

import campaign


def token_for(root):
    path = root / "sync.token"
    if not path.exists():
        with open(path, "x", opener=lambda p, f: os.open(p, f, 0o600)) as f:
            f.write(secrets.token_hex(32) + "\n")
    token = path.read_text().strip()
    if len(token) != 64 or not token.isascii() or not token.isalnum():
        raise ValueError("Invalid private sync token")
    return token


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

    def dispatch(self):
        if self.headers.get("Origin") or not hmac.compare_digest(
                self.headers.get("Authorization", "").encode(), self.server.auth):
            return self.reply(403)
        route = (self.command, self.path)
        if route not in (("GET", "/v1/status"), ("GET", "/v1/page"), ("POST", "/v1/sync")):
            return self.reply(404)
        args = argparse.Namespace(directory=self.server.root, exe=self.server.exe,
                                  action="status", site="auto", slot=None)
        try:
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
                    record = campaign.run(args)
            else:
                record = campaign.run(args)
            if self.path == "/v1/status":
                return self.reply(200, json.dumps({k: record[k] for k in
                                  ("branch", "revision", "clock", "slot", "day")}).encode())
            if self.command == "GET" and record["slot"]:
                # An existing character must resume their own local save.
                return self.reply(409)
            page = args.directory / record["generation"] / "region.json"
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
    campaign.run(argparse.Namespace(directory=root, action="status"))
    auth = ("Bearer " + token_for(root)).encode()
    # Serialize expensive world advances. The CLI's file lock also protects against other writers.
    with HTTPServer(("127.0.0.1", port), Endpoint) as server:
        server.root, server.exe, server.auth = root, exe, auth
        print(f"Listening on 127.0.0.1:{server.server_port} · token file {root / 'sync.token'}", flush=True)
        server.serve_forever()


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("directory", type=Path)
    parser.add_argument("--exe", type=Path, default=Path("target/release/teros-simulation"))
    parser.add_argument("--port", type=int, default=8791)
    opts = parser.parse_args()
    serve(opts.directory.resolve(), opts.exe, opts.port)

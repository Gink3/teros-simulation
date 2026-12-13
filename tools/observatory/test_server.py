"""Run with python3 -m unittest discover -s tools/observatory after cargo build --release."""
import json
import shutil
import subprocess
import tempfile
import threading
import unittest
import urllib.error
import urllib.request
from pathlib import Path
from types import SimpleNamespace

import server


class ResultsTest(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        root = Path(tmp.name)
        self.folder = root / "runs" / "north"
        self.folder.mkdir(parents=True)
        self.db = root / "results.sqlite"
        self.exe = Path("target/release/teros-simulation").resolve()
        self.args = SimpleNamespace(db=self.db, watch=self.folder.parent, exe=self.exe)
        self.start = root / "initial.json"
        self.end = self.folder / "world.json"
        server.initialize(self.db)
        self.generate(42)

    def generate(self, seed):
        subprocess.run([self.exe, "generate", "--landscape=living_v3", "--scope=region",
                        "--width=8", "--height=8", "--width-km=128", "--biome=tundra",
                        "--settler-parties=4", f"--seed={seed}", f"--output={self.start}"],
                       check=True, capture_output=True)

    def test_rotation_restart_and_older_backfill(self):
        checkpoints = self.folder / "checkpoints"
        subprocess.run([self.exe, "advance", f"--input={self.start}", f"--output={self.end}",
                        "--days=35", f"--checkpoint-directory={checkpoints}",
                        "--checkpoint-interval=10", "--checkpoint-keep=2"],
                       check=True, capture_output=True)
        seen = server.scan(self.args, {})
        self.assertEqual(len(seen), 3)
        result = server.read(self.db, "north")
        original = json.loads(self.end.read_text())
        self.assertEqual(result["info"]["population"],
                         sum(p["alive"] for p in original["society"]["people"].values()))
        days = [row[0] for row in result["series"]]
        self.assertEqual(days, sorted(set(days)))
        self.assertEqual(days[-1], 35)
        self.assertTrue(result["terrain"]["cells"])
        self.assertTrue(result["events"])
        self.assertEqual(server.scan(self.args, {}), seen)
        self.assertEqual(server.read(self.db, "north"), result)
        shutil.rmtree(checkpoints)
        self.end.unlink()
        self.assertFalse(server.scan(self.args, seen))
        server.ingest(self.db, self.exe, "north", self.start)
        latest = server.read(self.db, "north")
        self.assertEqual(latest["info"]["day"], 35)
        self.assertEqual(latest["sites"], result["sites"])

    def test_bad_replacement_and_mixed_seed_do_not_destroy_results(self):
        server.ingest(self.db, self.exe, "north", self.start)
        before = server.read(self.db, "north")
        self.end.write_text("{}")
        with self.assertLogs(level="ERROR"):
            self.assertEqual(server.scan(self.args, {}), {})
        self.start.unlink()
        self.generate(43)
        with self.assertRaises(ValueError):
            server.ingest(self.db, self.exe, "north", self.start)
        self.assertEqual(before, server.read(self.db, "north"))

    def test_read_only_http(self):
        with server.ThreadingHTTPServer(("127.0.0.1", 0), server.Handler) as http:
            http.database = self.db
            threading.Thread(target=http.serve_forever, daemon=True).start()
            try:
                root = f"http://127.0.0.1:{http.server_port}"
                with urllib.request.urlopen(root + "/api/runs") as res:
                    self.assertEqual(json.load(res), [])
                server.ingest(self.db, self.exe, "north", self.start)
                with urllib.request.urlopen(root + "/api/runs/north") as res:
                    self.assertEqual(json.load(res)["info"]["seed"], 42)
                for path in ("/server.py", "/../Cargo.toml", "/api/runs/no-such-id"):
                    with self.assertRaises(urllib.error.HTTPError) as err:
                        urllib.request.urlopen(root + path)
                    self.assertEqual(err.exception.code, 404)
                with self.assertRaises(urllib.error.HTTPError) as err:
                    urllib.request.urlopen(root + "/api/runs", data=b"write")
                self.assertEqual(err.exception.code, 501)
            finally:
                http.shutdown()

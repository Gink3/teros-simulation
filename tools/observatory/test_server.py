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
from jobs import Manager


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

    def test_history_window(self):
        import playback
        import zlib
        point = dict(id="s", population=8, food=1, fields=2, status="stable")
        blob = zlib.compress(json.dumps(dict(sites=[point])).encode())
        with server.connect(self.db) as db:
            db.executemany("INSERT INTO frames VALUES(?,?,?,?)",
                           (("demo", day, 0, blob) for day in range(2002)))
            recent = playback.development(db, "demo", "s", 2001)
            self.assertEqual((recent[0][0], recent[-1][0]), (2, 2001))
            first = playback.development(db, "demo", "s", 1)
            self.assertEqual([row[0] for row in first], [0, 1])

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
        self.assertIn("water", result["info"]["quality"])
        trends = {row["day"]: row for row in result["trends"]}
        self.assertIsNone(trends[1]["wildlife"])
        self.assertIsNotNone(trends[30]["wildlife"])
        self.assertEqual(trends[35]["buildings"], result["info"]["buildings"])
        self.assertEqual(trends[35]["fields"], sum(s["fields"] for s in result["sites"]))
        self.assertTrue(result["terrain"]["cells"])
        self.assertTrue(result["events"])
        self.assertIn("people", result["population"])
        self.assertIn("routes", result["economy"])
        exact = [day for day, checkpoint in result["frames"] if checkpoint]
        self.assertEqual(exact, [30, 35])
        self.assertEqual(server.frame_at(self.db, "north", 0)["sites"], [])
        self.assertIsNone(server.frame_at(self.db, "north", 1)["wildlife"])
        self.assertIsNotNone(server.frame_at(self.db, "north", 30)["wildlife"])
        self.assertIsNone(server.frame_at(self.db, "north", 36))
        self.assertEqual(server.scan(self.args, {}), seen)
        self.assertEqual(server.read(self.db, "north"), result)
        shutil.rmtree(checkpoints)
        self.end.unlink()
        self.assertFalse(server.scan(self.args, seen))
        server.ingest(self.db, self.exe, "north", self.start)
        latest = server.read(self.db, "north")
        self.assertEqual(latest["info"]["day"], 35)
        self.assertEqual(latest["sites"], result["sites"])
        self.assertIn((0, 1), latest["frames"])
        self.assertIn((30, 1), latest["frames"])
        self.assertIsNotNone(server.frame_at(self.db, "north", 30)["wildlife"])

    def test_upgrade_and_reindex(self):
        server.ingest(self.db, self.exe, "north", self.start)
        with server.connect(self.db) as db:
            db.execute("DROP TABLE frames")
        server.initialize(self.db)
        self.assertEqual(server.read(self.db, "north")["frames"], [])
        server.ingest(self.db, self.exe, "north", self.start)
        self.assertEqual(server.read(self.db, "north")["frames"], [(0, 1)])

    def test_authenticated_jobs(self):
        with server.ThreadingHTTPServer(("127.0.0.1", 0), server.Handler) as http:
            http.database = self.db
            http.manager = Manager(self.db, self.exe, self.folder.parent, server.ingest)
            root = f"http://127.0.0.1:{http.server_port}"
            threading.Thread(target=http.serve_forever, daemon=True).start()
            token = b"private-test-token-" * 2
            command = dict(name="test", action="start", days=3, interval=1, keep=1,
                           width=8, height=8, width_km=128, settler_parties=2)

            def post(params, auth=token):
                req = urllib.request.Request(root + "/api/jobs", json.dumps(params).encode(),
                    {"Authorization": "Bearer " + auth.decode(), "Content-Type": "application/json"})
                with urllib.request.urlopen(req) as res:
                    return json.load(res)

            try:
                with self.assertRaises(urllib.error.HTTPError) as err:
                    post(command)
                self.assertEqual(err.exception.code, 403)
                http.token = token
                with self.assertRaises(urllib.error.HTTPError) as err:
                    post(command, b"wrong")
                self.assertEqual(err.exception.code, 403)
                for invalid in ([], command | {"name": "../test"}, command | {"days": -1},
                                command | {"output": "/tmp/no"}, command | {"name": "a" * 4100}):
                    with self.assertRaises(urllib.error.HTTPError) as err:
                        post(invalid)
                    self.assertEqual(err.exception.code, 400)
                with self.assertRaises(urllib.error.HTTPError) as err:
                    post(dict(action="configure", concurrency=2), b"wrong")
                self.assertEqual(err.exception.code, 403)
                self.assertEqual(http.manager.status()["concurrency"], 1)
                self.assertEqual(post(dict(action="configure", concurrency=2))["concurrency"], 2)
                self.assertFalse(http.manager.jobs)
                self.assertEqual(post(command)["active"], "test")
                self.assertTrue(http.manager.idle.wait(30))
                with urllib.request.urlopen(root + "/api/status") as res:
                    status = json.load(res)
                    self.assertEqual(status["jobs"][0]["state"], "complete", status)
                    self.assertNotIn("token", status["jobs"][0])
                with urllib.request.urlopen(root + "/api/runs/test/frames/1") as res:
                    self.assertIsNotNone(json.load(res)["wildlife"])
                self.assertEqual(server.scan(self.args, {}), {})
            finally:
                http.shutdown()
                http.manager.close()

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
                self.assertEqual(err.exception.code, 405)
            finally:
                http.shutdown()

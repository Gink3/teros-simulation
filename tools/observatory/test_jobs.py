"""Use python3 -m unittest discover -s tools/observatory after a release build."""
from contextlib import closing
import json
from pathlib import Path
import sqlite3
import tempfile
import threading
import time
import unittest

import jobs
import server


class JobsTest(unittest.TestCase):
    def setUp(self):
        directory = tempfile.TemporaryDirectory()
        self.addCleanup(directory.cleanup)
        root = Path(directory.name)
        self.db = root / "runs.sqlite"
        self.watch = root / "runs"
        self.watch.mkdir()
        self.exe = Path("target/release/teros-simulation").resolve()
        server.initialize(self.db)
        self.start = dict(action="start", name="north", seed=42, width=8, height=8,
                          width_km=128, biome="tundra", settler_parties=4,
                          days=11, interval=4, keep=2)

    def manager(self, ingest=server.ingest):
        manager = jobs.Manager(self.db, self.exe, self.watch, ingest)
        self.addCleanup(manager.close)
        return manager

    def result(self, manager, state):
        manager.worker.join(30)
        status = manager.status()
        json.dumps(status, allow_nan=False)
        self.assertIsNone(status["active"])
        row = status["jobs"][0]
        self.assertEqual(row["state"], state, row["error"])
        return row

    def test_pause_restart_resume_and_rotation(self):
        event, release = threading.Event(), threading.Event()
        indexed = []

        def checkpoint(*args):
            server.ingest(*args)
            indexed.append(args[-1].name)
            if args[-1].name == "day-4.json":
                event.set()
                release.wait(10)

        manager = self.manager(checkpoint)
        self.addCleanup(release.set)
        self.assertEqual(manager.command(self.start)["active"], "north")
        self.assertTrue(event.wait(15))
        with self.assertRaises(ValueError):
            manager.command(self.start | {"name": "other"})
        manager.command({"action": "pause", "name": "north"})
        release.set()
        self.assertEqual(self.result(manager, "paused")["saved_day"], 4)
        manager.close()
        manager = self.manager(checkpoint)
        manager.command({"action": "resume", "name": "north"})
        row = self.result(manager, "complete")
        self.assertEqual(indexed, ["day-0.json", "day-4.json", "day-8.json", "world.json"])
        self.assertEqual(row["day"], 11)
        self.assertGreater(row["days_per_second"], 0)
        self.assertEqual(row["eta_seconds"], 0)
        self.assertEqual(server.read(self.db, "north")["info"]["day"], 11)
        files = sorted((self.watch / "north").glob("*.json"))
        self.assertEqual([p.name for p in files], ["day-8.json", "world.json"])
        self.assertEqual(row["disk_bytes"], sum(p.stat().st_size for p in files))

    def test_shutdown_interrupts_active_engine_and_restores_saved_day(self):
        manager = self.manager()
        manager.command(self.start | dict(days=10000, interval=10000))
        deadline = time.monotonic() + 15
        while time.monotonic() < deadline:
            row = manager.status()["jobs"][0]
            if row["day"] > 0 and row["rss_bytes"] > 0:
                break
            time.sleep(0.01)
        else:
            self.fail("No live progress")
        self.assertIsNotNone(row["eta_seconds"])
        self.assertGreaterEqual(row["peak_rss_bytes"], row["rss_bytes"])
        manager.close()
        self.assertEqual(self.result(manager, "paused")["day"], 0)
        row = self.manager().status()["jobs"][0]
        self.assertEqual((row["state"], row["saved_day"]), ("paused", 0))
        self.assertTrue((self.watch / "north" / "day-0.json").is_file())
        self.assertFalse(list((self.watch / "north" / ".staging").iterdir()))

    def test_size_ceiling_retains_last_save_and_budget_can_be_raised(self):
        manager = self.manager()
        with self.assertLogs(level="ERROR"):
            manager.command(self.start | dict(days=60, interval=10, keep=20, max_mb=1))
            row = self.result(manager, "failed")
        self.assertIn("max_mb", row["error"])
        self.assertGreater(row["saved_day"], 0)
        self.assertEqual(server.read(self.db, "north")["info"]["day"], row["saved_day"])
        folder = self.watch / "north"
        self.assertLessEqual(sum(p.stat().st_size for p in folder.glob("*.json")), jobs.MIB)
        self.assertFalse(list((folder / ".staging").iterdir()))
        manager.command({"action": "resume", "name": "north", "max_mb": 16})
        self.assertEqual(self.result(manager, "complete")["saved_day"], 60)

    def test_restart_interrupted_insertion_and_no_clobber(self):
        def unavailable(*args):
            raise ValueError("Offline")

        manager = self.manager(unavailable)
        with self.assertLogs(level="ERROR"):
            manager.command(self.start)
            self.assertEqual(self.result(manager, "failed")["saved_day"], 0)
        manager.close()
        # Simulate an abrupt service exit between publication and indexing.
        with closing(sqlite3.connect(self.db)) as sql, sql:
            state = json.loads(sql.execute("SELECT data FROM observatory_jobs").fetchone()[0])
            state["state"] = "running"
            sql.execute("UPDATE observatory_jobs SET data=?", (json.dumps(state),))
        manager = self.manager()
        self.assertEqual(manager.status()["jobs"][0]["state"], "paused")
        existing = self.watch / "north" / "day-4.json"
        existing.write_text("external")
        with self.assertLogs(level="ERROR"):
            manager.command(dict(action="resume", name="north"))
            self.assertIn("already in use", self.result(manager, "failed")["error"])
        self.assertEqual(existing.read_text(), "external")
        self.assertEqual(server.read(self.db, "north")["info"]["day"], 0)

    def test_invalid_requests_imported_names_and_read_only(self):
        read_only = jobs.Manager(self.db, self.exe, None, server.ingest)
        self.assertFalse(read_only.status()["available"])
        self.assertGreater(read_only.status()["total_bytes"], 0)
        with self.assertRaises(ValueError):
            read_only.command(self.start)
        manager = self.manager()
        with closing(sqlite3.connect(self.db)) as sql, sql:
            sql.execute("INSERT INTO runs(id) VALUES('north')")
        for override in ({"name": "north"}, {"name": "../x"}, {"days": True}, {"max_mb": 0},
                         {"output": "/etc/passwd"}, {"scope": "planet"}, {"keep": 0},
                         {"interval": 0}, {"seed": "1"}, {"biome": ["forest"]}):
            with self.subTest(override=override), self.assertRaises(ValueError):
                manager.command(self.start | {"name": "other"} | override)
        self.assertFalse(list(self.watch.iterdir()))
        self.assertFalse(manager.status()["jobs"])
        (self.watch / "elsewhere").symlink_to(self.watch, target_is_directory=True)
        with self.assertRaises(ValueError):
            manager.command(self.start | {"name": "elsewhere"})

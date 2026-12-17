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
        self.assertTrue(manager.idle.wait(30))
        status = manager.status()
        json.dumps(status, allow_nan=False)
        self.assertIsNone(status["active"])
        row = status["jobs"][0]
        self.assertEqual(row["state"], state, row["error"])
        return row

    def test_player_sync(self):
        slot = self.watch / "player" / "slot_1.json"
        self.assertEqual(jobs.Worker._player_args(self.watch), [])
        slot.parent.mkdir()
        slot.write_text("{}")
        self.assertEqual(jobs.Worker._player_args(self.watch), [f"--player-save={slot}"])
        slot.unlink()
        slot.symlink_to(self.db)
        with self.assertRaises(ValueError):
            jobs.Worker._player_args(self.watch)

    def test_magic_policy(self):
        self.assertEqual(jobs.configuration({})["magic"], "auto")
        self.assertEqual(jobs.configuration({"magic": "off"})["magic"], "off")
        with self.assertRaises(ValueError):
            jobs.configuration({"magic": "invalid"})

    def test_pack_limit(self):
        self.assertEqual(jobs.configuration({})["pack_limit"], 96)
        self.assertEqual(jobs.configuration({"pack_limit": 256})["pack_limit"], 256)
        for bad in (95, 513, "256", False):
            with self.assertRaises(ValueError):
                jobs.configuration({"pack_limit": bad})
        with self.assertRaises(ValueError):
            jobs.configuration({"pack_limit": 256, "landscape": "living_v2"})

    def test_resident_races(self):
        self.assertEqual(jobs.configuration({})["resident_races"], "human")
        self.assertEqual(jobs.configuration({"resident_races":"mixed"})["resident_races"], "mixed")
        with self.assertRaises(ValueError):
            jobs.configuration({"resident_races":"unknown"})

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
            manager.command(self.start)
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

    def test_fifo_resize_and_independent_pause(self):
        ready = {name: threading.Event() for name in ("one", "two", "three", "four")}
        gates = {name: threading.Event() for name in ready}

        def hold(db, exe, name, path):
            server.ingest(db, exe, name, path)
            if path.name == "day-0.json":
                ready[name].set()
                gates[name].wait(20)

        manager = self.manager(hold)
        for gate in gates.values():
            self.addCleanup(gate.set)
        for name in ready:
            manager.command(self.start | dict(name=name))
        self.assertTrue(ready["one"].wait(15))
        self.assertEqual(manager.status()["queue"], ["two", "three", "four"])
        manager.command(dict(action="configure", concurrency=2))
        self.assertTrue(ready["two"].wait(15))
        self.assertEqual(manager.status()["running"], ["one", "two"])
        with self.assertRaisesRegex(ValueError, "left the queue"):
            manager.command(dict(action="dequeue", name="two"))
        manager.command(dict(action="dequeue", name="three"))
        manager.command(dict(action="resume", name="three"))
        self.assertEqual(manager.status()["queue"], ["four", "three"])
        manager.command(dict(action="configure", concurrency=1))
        manager.command(dict(action="pause", name="one"))
        with manager.lock:
            first = manager.workers["one"]
        gates["one"].set()
        first.join(15)
        self.assertEqual(manager.status()["running"], ["two"])
        self.assertEqual(manager.status()["queue"], ["four", "three"])
        gates["two"].set()
        self.assertTrue(ready["four"].wait(15))
        self.assertFalse(ready["three"].is_set())
        gates["four"].set()
        gates["three"].set()
        self.assertTrue(manager.idle.wait(30))
        rows = {j["name"]: j for j in manager.status()["jobs"]}
        self.assertEqual(rows["one"]["state"], "paused")
        for name in ("two", "three", "four"):
            self.assertEqual(rows[name]["state"], "complete")
            self.assertEqual(server.read(self.db, name)["info"]["day"], 11)

    def test_concurrent_processes_restart_and_queued_work(self):
        manager = self.manager()
        manager.command(dict(action="configure", concurrency=2))
        for name in ("east", "west"):
            manager.command(self.start | dict(name=name, days=10000, interval=10000))
        manager.command(self.start | dict(name="waiting"))
        deadline = time.monotonic() + 15
        while time.monotonic() < deadline:
            rows = manager.status()["jobs"]
            if sum(j["rss_bytes"] > 0 and j["day"] > 0 for j in rows) == 2:
                break
            time.sleep(.01)
        else:
            self.fail("Two live engine processes did not overlap")
        manager.close()
        self.assertEqual(manager.status()["queue"], ["waiting"])
        restored = self.manager()
        self.assertEqual(restored.status()["concurrency"], 2)
        self.assertTrue(restored.idle.wait(20))
        self.assertEqual({r["name"]: r["state"] for r in restored.status()["jobs"]},
                         {"east": "paused", "west": "paused", "waiting": "complete"})

    def test_failure_releases_slot_and_config_validation(self):
        def reject(db, exe, name, path):
            if name == "bad":
                raise ValueError("Fixture refused")
            server.ingest(db, exe, name, path)

        manager = self.manager(reject)
        for value in (0, -1, True, 1.5, "2", jobs.MAX_PARALLEL + 1):
            with self.assertRaises(ValueError):
                manager.command(dict(action="configure", concurrency=value))
        self.assertEqual(manager.status()["concurrency"], 1)
        with self.assertLogs(level="ERROR"):
            manager.command(self.start | dict(name="bad"))
            manager.command(self.start | dict(name="good"))
            self.assertTrue(manager.idle.wait(20))
        self.assertEqual({r["name"]: r["state"] for r in manager.status()["jobs"]},
                         {"bad": "failed", "good": "complete"})

"""Batch transactions and comparison data, with real CLI checkpoints."""
import json
import sqlite3
import tempfile
import threading
import unittest
from pathlib import Path

import jobs
import server


def variant(label, seeds, **settings):
    return dict(label=label, seeds=seeds, config=dict(
        days=5, width=8, height=8, width_km=128, settler_parties=3,
        interval=3, keep=1) | settings)


class BatchTest(unittest.TestCase):
    def setUp(self):
        storage = tempfile.TemporaryDirectory()
        self.addCleanup(storage.cleanup)
        self.db = Path(storage.name) / "results.sqlite"
        self.root = self.db.parent / "runs"
        self.root.mkdir()
        server.initialize(self.db)
        self.request = dict(action="batch", name="spring", variants=[
            variant("forest", [42, 43], biome="forest"),
            variant("desert", [42, 43], biome="desert", landscape="living_v2", days=7)])
        self.manager = self.open_manager()

    def open_manager(self, ingest=server.ingest):
        manager = jobs.Manager(self.db, Path("target/release/teros-simulation"), self.root, ingest)
        self.addCleanup(manager.close)
        return manager

    def test_parallel_results_and_reopen(self):
        self.manager.command(dict(action="configure", concurrency=2))
        state = self.manager.command(self.request)
        self.assertEqual(state["running"], ["spring-001", "spring-002"])
        self.assertEqual(state["queue"], ["spring-003", "spring-004"])
        self.assertTrue(self.manager.idle.wait(30))
        self.manager.close()
        restored = self.open_manager()
        with self.assertRaises(ValueError):
            restored.command(self.request)
        batch, = server.batch_results(self.db)
        self.assertEqual(batch["name"], "spring")
        self.assertEqual(len(batch["runs"]), 4)
        for i, row in enumerate(batch["runs"]):
            self.assertEqual(row["state"], "complete")
            self.assertEqual(row["variant"], "forest" if i < 2 else "desert")
            self.assertEqual(row["config"]["seed"], 42 + i % 2)
            result = row["result"]
            for key, field in (("seed","seed"), ("model","landscape"), ("day","days"), ("biome","biome")):
                self.assertEqual(result[key], row["config"][field])
            world = json.loads((self.root / row["name"] / "world.json").read_text())
            self.assertEqual(result["population"], sum(p["alive"] for p in world["society"]["people"].values()))
            self.assertNotIn("token", row)
        self.assertEqual(len(restored.status()["jobs"]), 4)

    def test_invalid_variants_no_partial_submission(self):
        for invalid in (variant("second", [1,1]), variant("bad", [True]), variant("bad", [-1]),
                        variant("forest", [1]), variant("bad", [3], days=0),
                        variant("bad", [3], seed=3), variant("bad", list(range(99))),
                        variant("../x", [9]), None, {}):
            with self.subTest(invalid=invalid), self.assertRaises(ValueError):
                self.manager.command(self.request | {"variants": [self.request["variants"][0], invalid]})
        self.assertFalse(self.manager.status()["jobs"])
        self.assertFalse(list(self.root.iterdir()))
        self.assertFalse(server.batch_results(self.db))

    def test_collision_rolls_back_folders_and_database(self):
        folder = self.root / "spring-004"
        folder.mkdir()
        (folder / "owner").write_text("original")
        with self.assertRaises(ValueError):
            self.manager.command(self.request)
        self.assertEqual(list(self.root.iterdir()), [folder])
        self.assertEqual((folder / "owner").read_text(), "original")
        self.assertFalse(self.manager.status()["jobs"])
        self.assertFalse(server.batch_results(self.db))
        with sqlite3.connect(self.db) as db:
            self.assertEqual(db.execute("SELECT count(*) FROM observatory_jobs").fetchone()[0], 0)

    def test_partial_results_and_failure_isolation(self):
        self.manager.close()
        ready, release = threading.Event(), threading.Event()

        def gate(db, exe, name, path):
            if name == "spring-001":
                ready.set()
                release.wait(15)
                raise ValueError("fixture failure")
            server.ingest(db, exe, name, path)

        manager = self.open_manager(gate)
        self.addCleanup(release.set)
        manager.command(self.request)
        self.assertTrue(ready.wait(10))
        manager.command(dict(action="dequeue", name="spring-003"))
        rows = server.batch_results(self.db)[0]["runs"]
        self.assertEqual(rows[1]["state"], "queued")
        self.assertEqual(rows[2]["state"], "paused")
        self.assertTrue(all(r["result"] is None for r in rows))
        with self.assertLogs(level="ERROR"):
            release.set()
            self.assertTrue(manager.idle.wait(30))
        self.assertEqual([r["state"] for r in server.batch_results(self.db)[0]["runs"]],
                         ["failed", "complete", "paused", "complete"])

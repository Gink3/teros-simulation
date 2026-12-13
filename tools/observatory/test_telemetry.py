"""Bounded live feed, interruption semantics and deterministic Rust output."""
import json
from pathlib import Path
import subprocess
import tempfile
import time
import unittest
from unittest.mock import patch

import jobs
import server
import telemetry


class TelemetryTest(unittest.TestCase):
    exe = Path("target/release/teros-simulation").resolve()

    def test_bounded_windows_alerts_and_resume(self):
        def sample(day, pop=100):
            return dict(day=day, population=pop, settlements=3, food=14, famine=1,
                        events=[dict(kind="birth", subject="Resident")])

        monitor = telemetry.Monitor({})
        for day in range(100):
            monitor.record(sample(day), 1024)
        save = monitor.snapshot()
        self.assertEqual([len(save[k]) for k in ("series", "events", "alerts")], [60, 8, 5])
        monitor.record(sample(100, 0), 2048)
        self.assertIn([100, "Population reached zero"], monitor.snapshot()["alerts"])
        resumed = telemetry.Monitor(save)
        resumed.record(sample(99), 512)
        self.assertEqual(save, resumed.snapshot())
        self.assertEqual(save["series"][-1][0], 99)
        resumed.record(sample(100, 75), 512)
        self.assertIn("100 to 75", resumed.snapshot()["alerts"][1][1])

    def test_frontier_loss(self):
        monitor = telemetry.Monitor({})
        monitor.record(dict(day=9, population=18, food=4, settlements=1, famine=0,
                            events=[dict(kind="frontier_starvation", subject="A")]), 1024)
        self.assertEqual(monitor.snapshot()["alerts"], [[9, "Famine or starvation reports · 1"]])

    def test_legacy_capabilities(self):
        with patch("subprocess.check_output", return_value=b'{"protocols":{}}'):
            self.assertFalse(telemetry.supported(self.exe))

    def test_observing_does_not_change_world(self):
        self.assertTrue(telemetry.supported(self.exe))
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            source, plain, observed = [root / f"{n}.json" for n in ("start", "a", "b")]
            subprocess.check_output([self.exe, "generate", "--landscape=living_v3", "--seed=42",
                                     "--scope=region", "--width=8", "--height=8", "--width-km=128",
                                     "--settler-parties=4", f"--output={source}"])
            command = [self.exe, "advance", f"--input={source}", "--days=45"]
            normal = subprocess.check_output([*command, f"--output={plain}"])
            self.assertNotIn(b"SETTING_TELEMETRY", normal)
            stream = subprocess.check_output([*command, "--telemetry", f"--output={observed}"])
            self.assertEqual(plain.read_bytes(), observed.read_bytes())
            rows = [json.loads(line.split(b" ", 1)[1]) for line in stream.splitlines()
                    if line.startswith(b"SETTING_TELEMETRY ")]
            self.assertEqual([row["day"] for row in rows], list(range(46)))
            self.assertTrue(any(row["events"] for row in rows))
            self.assertTrue(all(len(row["events"]) <= 8 for row in rows))
            sites = json.loads(observed.read_bytes())["setting_history"]["snapshots"][-1]["regional_sites"]
            self.assertEqual(rows[-1]["food"], sum(s["food_reserve"] for s in sites.values()))

    def test_checkpoint_persistence_and_boundary_deduplication(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            db = root / "data.sqlite"
            server.initialize(db)
            manager = jobs.Manager(db, self.exe, root, server.ingest)
            try:
                manager.command(dict(action="start", name="test", days=6, interval=3,
                                     width=8, height=8, width_km=128, settler_parties=4))
                self.assertTrue(manager.idle.wait(30))
                row = manager.status()["jobs"][0]
                self.assertEqual(row["state"], "complete", row["error"])
                series = row["telemetry"]["series"]
                self.assertEqual([x[0] for x in series], list(range(7)))
                self.assertEqual(tuple(series[-1][:4]), server.read(db, "test")["series"][-1])
            finally:
                manager.close()
            restored = jobs.Manager(db, self.exe, root, server.ingest)
            try:
                self.assertEqual(restored.status()["jobs"][0]["telemetry"], row["telemetry"])
            finally:
                restored.close()

    def test_before_first_checkpoint_and_rollback(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            db = root / "data.sqlite"
            server.initialize(db)
            manager = jobs.Manager(db, self.exe, root, server.ingest)
            try:
                manager.command(dict(action="start", name="test", days=10000, interval=10000,
                                     width=8, height=8, width_km=128, settler_parties=4))
                deadline = time.monotonic() + 15
                while time.monotonic() < deadline:
                    row = manager.status()["jobs"][0]
                    if row["telemetry"] and len(row["telemetry"]["series"]) > 2:
                        break
                    time.sleep(0.02)
                else:
                    self.fail(str(row.get("error") or "No daily samples"))
                self.assertEqual(row["saved_day"], 0)
                self.assertGreater(row["telemetry"]["series"][-1][4], 0)
            finally:
                manager.close()
            row = manager.status()["jobs"][0]
            self.assertEqual(row["state"], "paused")
            self.assertEqual(row["telemetry"]["series"], [])

"""The map endpoint only projects recorded sites from the current validated save."""
import json
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

import server
import site_plan


class PlanTest(unittest.TestCase):
    def test_source_rotation_and_lookup(self):
        with tempfile.TemporaryDirectory() as tmp:
            db = Path(tmp) / "index.sqlite"
            source = Path(tmp) / "world.json"
            source.write_text("{}")
            server.initialize(db)
            with server.connect(db) as conn, patch.object(site_plan, "_export") as export:
                conn.execute("INSERT INTO runs VALUES(?,?,?,?,?)",
                             ("demo", "a", 15, json.dumps({"world": "home"}), b""))
                conn.execute("INSERT INTO plan_sources VALUES(?,?,?,?)",
                             ("demo", str(source), site_plan.stamp(source.stat()), '["s/1"]'))
                def read(day=15, site="s/1"):
                    return site_plan.generate(conn, Path("engine"), "demo", site, day)
                for args in [(14,), (15, "missing")]:
                    with self.assertRaises(ValueError):
                        read(*args)
                export.assert_not_called()
                export.return_value = dict(day=15, world_id="home", window=dict(site="s/1"),
                                           physical=dict(version=1))
                self.assertEqual(read(), export.return_value)
                export.return_value["world_id"] = "different"
                with self.assertRaisesRegex(ValueError, "match"):
                    read()
                source.write_text("changed")
                with self.assertRaisesRegex(ValueError, "changed"):
                    read()
                self.assertEqual(export.call_count, 2)

    def test_campaign_requires_retained_source_and_matching_start(self):
        with tempfile.TemporaryDirectory() as tmp:
            db = Path(tmp) / "index.sqlite"
            source = Path(tmp) / "world.json"
            source.write_text("{}")
            server.initialize(db)
            with server.connect(db) as conn, patch.object(site_plan, "_project") as export:
                conn.execute("INSERT INTO runs VALUES(?,?,?,?,?)",
                             ("demo", "a", 15, json.dumps({"world": "home"}), b""))
                conn.execute("INSERT INTO plan_sources VALUES(?,?,?,?)",
                             ("demo", str(source), site_plan.stamp(source.stat()), '["s/1"]'))
                bundle = dict(day=15, world_id="home", window=dict(site="s/1"), physical=dict(version=1))
                export.return_value = dict(start="s/1", settlements={"s/1": bundle}, campaign=dict(version=1))
                args = (conn, Path("engine"), "demo", "s/1", 15)
                self.assertEqual(site_plan.generate(*args, campaign=True), export.return_value)
                export.return_value["start"] = "unknown"
                with self.assertRaisesRegex(ValueError, "Unexpected"):
                    site_plan.generate(*args, campaign=True)

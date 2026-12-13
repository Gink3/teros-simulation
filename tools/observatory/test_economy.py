"""Run after cargo build --release from the repository root."""
import json
import subprocess
import tempfile
import unittest
from pathlib import Path

import economy


class EconomyTest(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        exe = Path("target/release/teros-simulation").resolve()
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder)
            start, end = root / "start.json", root / "end.json"
            subprocess.run([exe, "generate", "--landscape=living_v3", "--scope=region",
                            "--width=8", "--height=8", "--width-km=128", "--biome=tundra",
                            "--settler-parties=4", "--seed=42", f"--output={start}"],
                           check=True, capture_output=True)
            subprocess.run([exe, "advance", f"--input={start}", f"--output={end}",
                            "--days=35", f"--checkpoint-directory={root / 'checkpoints'}",
                            "--checkpoint-interval=30", "--checkpoint-keep=2"],
                           check=True, capture_output=True)
            cls.opening = json.loads(start.read_text())
            cls.closed = json.loads((root / "checkpoints/day-0000000030.json").read_text())
            cls.current = json.loads(end.read_text())

    def test_current_ledger_and_initial_empty_region(self):
        self.assertEqual(economy.project(self.opening)["sites"], [])
        result = economy.project(self.current)
        self.assertEqual((result["start"], result["day"]), (31, 35))
        row = result["sites"][0]
        site = next(s for s in self.current["regional_graph"]["sites"] if s["id"] == row["id"])
        self.assertEqual(row["stocks"], row["opening_reserve"] + row["harvested"]
                         + row["received"] - row["transferred"] - row["spoiled"] - row["consumed"])
        self.assertEqual(row["consumed"], sum(a["food_consumed"] for a in site["food_action_window"]))
        self.assertGreater(row["consumed"], 0)
        self.assertEqual(row["cover"], site["food_reserve"] // site["population"])
        self.assertEqual(row["missed"], 0)

    def test_month_end_uses_closed_receipts_and_survives_history_rotation(self):
        row = economy.project(self.closed)["sites"][0]
        self.assertEqual(row["missed"], 0)
        rotated = dict(self.closed, setting_history={"events": []})
        after = economy.project(rotated)["sites"][0]
        self.assertIsNone(after["missed"])
        self.assertEqual(after["consumed"], row["consumed"])

    def test_shortfall_uses_mealtime_population(self):
        actions = [dict(action="settlement_food_day", day=d, population=p, food_consumed=n)
                   for d, p, n in [(30, 20, 0), (31, 5, 4), (32, 4, 1)]]
        self.assertEqual(economy._deficit(actions, 31, 32), 4)

    def test_directed_trade_is_distinct_from_orders_and_active_cargo(self):
        # These short frontier saves lack caravans. Add deterministic commercial
        # records to exercise one paid, one in-flight and one rejected voyage.
        a, b = "settlement/7/7", "other"
        trip = dict(home=a, target=b, phase="complete", loaded=10, delivered=7,
                    earned=21, spoilage={"lost": 1})
        groups = {"one": {"commerce": trip},
                  "two": {"commerce": dict(trip, phase="outbound", delivered=0, earned=0)},
                  "three": {"commerce": dict(trip, home=b, target=a, delivered=0, earned=0)}}
        order = dict(site=b, issued_day=12, quantity=15, delivered=7, remaining=8,
                     status="open", bid=3, escrow=24)
        state = dict(self.current["society"], groups=groups, commerce={"orders": {"o": order}})
        result = economy.project(dict(self.current, society=state))
        self.assertEqual(result["orders"], [order])
        forward, back = result["routes"]
        self.assertEqual(forward, dict(origin=a, destination=b, delivered=7, loaded=20,
                                       active=1, trips=2, earned=21, lost=2))
        self.assertEqual((back["origin"], back["destination"], back["delivered"]), (b, a, 0))

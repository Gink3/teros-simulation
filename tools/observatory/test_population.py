"""Run from the simulation repository after cargo build --release."""
import json
import subprocess
import tempfile
import unittest
from pathlib import Path

import population


class PopulationTest(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        # This mixed atlas has an evicted famine, a household departure,
        # an unsuccessful admission and a later return to a different site.
        exe = Path("target/release/teros-simulation").resolve()
        with tempfile.TemporaryDirectory() as folder:
            start = Path(folder) / "start.json"
            end = Path(folder) / "end.json"
            subprocess.run([exe, "generate", "--landscape=living_v3", "--scope=region",
                            "--width=24", "--height=14", "--width-km=384", "--biome=mixed",
                            "--settler-parties=24", "--seed=73", f"--output={start}"],
                           check=True, capture_output=True)
            subprocess.run([exe, "advance", f"--input={start}", f"--output={end}", "--days=315"],
                           check=True, capture_output=True)
            cls.start = json.loads(start.read_text())
            cls.world = json.loads(end.read_text())
            cls.data = population.project(cls.world)

    def test_demographics_and_lineage_follow_the_roster(self):
        p = self.data
        people = self.world["society"]["people"]
        self.assertEqual(len(p["people"]), len(people))
        self.assertEqual(p["living"], sum(row["alive"] for row in people.values()))
        self.assertEqual(p["living"], sum(p["sexes"].values()))
        self.assertEqual(p["living"], sum(b[k] for b in p["ages"] for k in ("male", "female", "unknown")))
        self.assertEqual(p["children"], sum(row["alive"] and p["day"] - row["born_day"] < 16 * 365
                                            for row in people.values()))
        self.assertTrue(any(row["parents"] for row in p["people"]))
        for row in p["people"]:
            person = people[row["id"]]
            self.assertEqual(row["parents"], person.get("parent_ids", []))
            self.assertNotIn("genes", row)
            self.assertNotIn("weights", row)
        json.dumps(p, allow_nan=False)

    def test_deaths_survive_diagnostic_eviction(self):
        p = self.data
        h = self.world["setting_history"]
        self.assertTrue(h["chronicle"]["blocks"])
        self.assertGreater(p["mortality"]["famine_death"], 0)
        self.assertEqual(sum(p["mortality"].values()), p["deaths"])
        self.assertEqual(population.project(dict(self.world, setting_history=dict(h, events=[]))), p)
        for row in p["people"]:
            if not row["alive"]:
                self.assertEqual(row["age"], (row["died"] - row["born"]) // 365)
        unknown = population.project(dict(self.world, setting_history={}))
        self.assertEqual(unknown["mortality"], {"unrecorded": p["deaths"]})

    def test_departures_use_actual_members_and_confirmed_resettlement(self):
        move, = self.data["moves"]
        self.assertEqual(move["count"], len(move["members"]))
        self.assertEqual(move["source"], move["settled"]["name"])
        self.assertNotEqual(move["target"], move["settled"]["name"])
        self.assertGreater(move["settled"]["day"], move["day"])
        self.assertEqual(move["settled"]["kind"], "ruin_refounded")
        self.assertGreater(move["provisions"], 0)
        self.assertNotIn("decision", move)

    def test_founders_are_not_new_births_and_newborns_have_age_zero(self):
        initial = population.project(self.start)
        self.assertEqual(initial["births"], 0)
        state = self.world["society"]
        baby = dict(name="Baby", alive=True, born_day=315, parent_ids=[], location="home")
        updated = dict(state, people=dict(state["people"], baby=baby))
        p = population.project(dict(self.world, society=updated))
        self.assertEqual(p["births"], self.data["births"] + 1)
        self.assertEqual(next(r for r in p["people"] if r["id"] == "baby")["age"], 0)
        self.assertEqual(p["ages"][0]["unknown"], self.data["ages"][0]["unknown"] + 1)

    def test_displacement_and_ring_duplicate(self):
        def event(seq, domain, kind, subject, **data):
            return dict(id=seq, at=86400 * seq, domain=domain, kind=kind, subject=subject, data=data)

        cohort = event(1, "settlement", "migration_cohort", "a", group="trip", quantity=2,
                       destination="b", action_id="move")
        roster = event(2, "population", "people_changed", "a", process="displacement_departure",
                       action_id="move", people=["x", "y"])
        arrival = event(3, "group", "community_reformed", "trip", site="c")
        history = dict(events=[cohort, roster, arrival], chronicle={"index": {"1": 0}, "tail": [cohort]})
        _, moves = population._history(history, {"a": "North", "b": "East", "c": "South"})
        move, = moves
        self.assertEqual(move["members"], ["x", "y"])
        self.assertEqual(move["settled"]["name"], "South")
        self.assertEqual(move["target"], "East")

    def test_invalid_archive_rejected(self):
        archive = self.world["setting_history"]["chronicle"]
        block = dict(archive["blocks"][0], sha256="bad")
        with self.assertRaises(ValueError):
            population.project(dict(self.world, setting_history=dict(chronicle=dict(blocks=[block]))))

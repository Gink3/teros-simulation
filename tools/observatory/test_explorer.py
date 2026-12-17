"""Saved layers and ownership joins, including legacy and same-name households."""

import json
import unittest

import explorer


class ExplorerTest(unittest.TestCase):
    def setUp(self):
        self.world = {
            "regional_plan": {"cells": [
                {"temperature_c": -5.25, "moisture": 0, "drain_to": 1},
                {"temperature_c": 0, "moisture": 0.81, "drain_to": -1}]},
            "regional_graph": {"sites": [
                {"kind": "ruin", "id": "ruin"},
                {"id": "a", "kind": "settlement", "structures": [
                    {"kind": "house", "capacity": 3, "builder_household": "h"}]},
                {"id": "b", "kind": "settlement"}]},
            "society": {
                "groups": {"h": {"name": "Woods"}, "k": {"name": "Woods"}},
                "people": {
                    "p": dict(location="a", alive=True, household_id="h", skills={"building": 3}),
                    "q": dict(location="a", alive=True, household_id="k"),
                    "r": dict(location="a", alive=False, household_id="h"),
                    "s": dict(location="b", alive=True, household_id="h")},
                "sites": {"a": {"farming": {"plots": [{"owner": "p", "phase": "ready"}]}}},
                "commerce": {"wallets": {"h": {"location": "a", "coins": 4}}},
                "works": {"sites": {"a": {"buildings": {"well": {"builder": "q"}}}}},
                "husbandry": {"sites": {"b": {"species": "deer", "management": {"health": 80}}}},
            },
        }

    def test_dyer_receipts_follow_site(self):
        self.world["society"]["commerce"]["textile_receipts"] = {"dyer/a/p": {
            "site": "a", "day": 42, "reward": 8, "person": "p",
            "item": "guild:tunic", "fiber": "guild:linen",
            "state": {"appearance": {"primary": "woad", "trim": "weld"}, "quality": 47},
        }}
        sites = explorer.extract(self.world)["sites"]
        self.assertEqual(sites["b"]["garments"], [])
        self.assertEqual(sites["a"]["garments"][0]["quality"], 47)
        self.assertEqual(sites["a"]["garments"][0]["primary"], "woad")

    def test_trained_counts_only_live_residents_with_spells(self):
        for pid in ["p", "r"]:
            self.world["society"]["people"][pid]["practice"] = dict(known_spells=["prospect"], casts=3)
        self.world["society"]["people"]["q"]["practice"] = dict(known_spells=[], lessons=1)
        sites = explorer.extract(self.world)["sites"]
        self.assertEqual(sites["a"]["trained"], 1)
        self.assertEqual(sites["a"]["households"]["h"]["members"][0][1]["spells"], "prospect")
        self.assertNotIn("trained", sites["b"])

    def test_industry_is_site_local(self):
        self.world["industry"] = {"a": {"produced": {"board": 2}}}
        sites = explorer.extract(self.world)["sites"]
        self.assertIsNone(sites["b"]["industry"])
        self.assertEqual(sites["a"]["industry"]["produced"]["board"], 2)

    def test_columns_keep_missing_and_zero_distinct(self):
        self.world["regional_plan"]["cells"].append({})
        result = explorer.extract(self.world)["fields"]
        self.assertEqual(result["temperature_c"], [-5.25, 0, None])
        self.assertEqual(result["moisture"], [0, 0.81, None])
        self.assertEqual(result["drain_to"], [1, -1, None])
        self.assertNotIn("latitude", result)

    def test_resource_sites_stay_separate_from_settlements(self):
        self.world["regional_graph"]["sites"].append(
            dict(id="pit", kind="resource", resource="iron", chunk=[1, 2], remaining=0,
                 renewable=False, capacity=100))
        result = explorer.extract(self.world)
        self.assertNotIn("pit", result["sites"])
        self.assertEqual(result["resources"], [
            dict(id="pit", resource="iron", chunk=[1, 2], remaining=0,
                 renewable=False, capacity=100)])

    def test_packs_and_resident_races(self):
        self.world["infestations"] = {"packs": [{"species": "troll", "population": 2}], "extinct": []}
        self.world["society"]["people"]["p"]["race_id"] = "elf"
        detail = explorer.extract(self.world)
        self.assertEqual(detail["sites"]["a"]["resident_races"], {"elf": 1, "human": 1})
        self.assertEqual(detail["infestations"]["packs"][0]["population"], 2)

    def test_drilldown(self):
        before = json.dumps(self.world)
        sites = explorer.extract(self.world)["sites"]
        self.assertEqual(json.dumps(self.world), before)
        self.assertEqual(set(sites), {"a", "b"})
        a, b = sites["a"], sites["b"]
        self.assertEqual(a["households"]["h"]["members"], [["p", {"building": 3}]])
        self.assertEqual(a["households"]["k"]["members"], [["q", {}]])
        self.assertEqual(a["households"]["h"]["coins"], 4)
        self.assertNotIn("coins", b["households"]["h"])
        self.assertEqual(a["structures"][0]["capacity"], 3)
        self.assertEqual(a["works"]["well"]["builder"], "q")
        self.assertEqual(a["plots"][0]["owner"], "p")
        self.assertEqual(b["herd"]["health"], 80)

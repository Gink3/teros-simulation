import unittest

import assessments
import playback


class MeasurementTests(unittest.TestCase):
    def setUp(self):
        self.sites = [dict(id="a", population=1, fields=1, food=0),
                      dict(id="b", population=3, fields=0, food=50),
                      dict(id="c", population=0, fields=0, food=0)]
        rows = [dict(s, food_ecology=dict(water=s["id"] == "a"),
                     status="stressed" if s["id"] == "a" else "stable") for s in self.sites]
        self.world = dict(
            generation_settings=dict(initial_residents=5, scope="region", width_km=2),
            regional_wildlife=dict(cohorts=[dict(species="elk", population=0),
                                            dict(species="elk", population=3),
                                            dict(species="hare", population=0)]),
            regional_graph=dict(sites=rows, chunk_grid=[2, 1],
                                roads=[{"from": "a", "to": "b", "condition": 0}]))

    def test_measures_and_open_routes(self):
        q = assessments.measure(self.world, dict(population=4), self.sites)
        self.assertEqual(q, dict(extinct=0, growth=-20, density=2, concentration=75,
                                survival=66.67, stress=50, empty=50, water=50, farm_water=100,
                                cultivation=50, connected=0, diversity=50, types=None, capacity=None, backgrounds=None))
        self.world["regional_graph"]["roads"][0]["condition"] = 10
        self.assertEqual(assessments.measure(self.world, dict(population=4), self.sites)["connected"], 100)

    def test_unknown_measurements(self):
        self.world["generation_settings"] = dict(scope="planet")
        del self.world["regional_graph"]["sites"][0]["food_ecology"]
        del self.world["regional_wildlife"]
        q = assessments.measure(self.world, dict(population=4), self.sites)
        for key in ("water", "farm_water", "diversity", "growth", "density"):
            self.assertIsNone(q[key])
        q = assessments.measure(self.world, dict(population=0), [])
        self.assertEqual(q["extinct"], 1)
        self.assertIsNone(q["concentration"])
        self.assertIsNone(q["empty"])

    def test_coin_distribution(self):
        self.assertIsNone(playback.treasury_gini({"a": 0, "b": 0}))
        self.assertIsNone(playback.treasury_gini({"a": 10}))
        self.assertEqual(playback.treasury_gini({"a": 10, "b": 10}), 0)
        self.assertEqual(playback.treasury_gini({"a": 10, "b": 0}), 50)

    def test_only_explicit_capacity_and_backgrounds(self):
        self.sites[0]["support"] = 0
        self.sites[1]["support"] = 4
        self.world["society"] = dict(people={
            "a": dict(alive=True, politics=dict(cultural_background=dict(origin_profile="lowland"))),
            "b": dict(alive=True),
            "c": dict(alive=False, politics=dict(cultural_background=dict(origin_profile="islands")))})
        q = assessments.measure(self.world, dict(population=4), self.sites)
        self.assertEqual(q["capacity"], 50)
        self.assertEqual(q["backgrounds"], 1)

    def test_sector_history_uses_contemporary_records(self):
        world = dict(regional_graph=dict(sites=[
            dict(id="a", kind="resource", name="Quarry", chunk=[1, 2], remaining=3)]))
        sample = dict(regional_resources={"a": dict(resource="stone", remaining=78)},
                      regional_groups={"g": dict(kind="caravan", location="a", population=1,
                                                 status="travelling"),
                                       "h": dict(status="dissolved")})
        observed = playback.map_records(world, sample)
        self.assertEqual(observed["resources"][0]["remaining"], 78)
        self.assertEqual([g["chunk"] for g in observed["groups"]], [[1, 2]])
        self.assertIsNone(playback.map_records(world, {})["resources"])
        self.assertIsNone(playback.field_count({}))
        self.assertEqual(playback.field_count({"food_support": {}}), 0)

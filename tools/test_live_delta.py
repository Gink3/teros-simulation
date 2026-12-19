"""Only the campaign response codec. No server, GPU or world advance needed."""
from copy import deepcopy
import json
import unittest
from unittest.mock import patch

import live_delta


def replay(source, frame):
    result = deepcopy(source)
    for path, *value in frame["ops"]:
        parent = result
        for key in path[:-1]:
            parent = parent[key]
        if value:
            parent[path[-1]] = value[0]
        else:
            del parent[path[-1]]
    return result


class DeltaTest(unittest.TestCase):
    def setUp(self):
        self.base = {
            "campaign": {"world": "abc", "content": "xyz", "revision": "a"*64, "ack": 1,
                         "ow": {"branch": "f"*32, "archive": "big"*1000}},
            "atlas": {"cells": [[n, 0, 1] for n in range(40)],
                      "towns": {"town/1": {"population": 8}},
                      "sites": {"1,0": ["town/1", "Vale"]}},
            "obsolete": None,
        }
        self.page = deepcopy(self.base)
        self.page["campaign"].update(parent="a"*64, revision="b"*64)
        self.page["atlas"]["towns"]["town/1"]["population"] = 9
        self.page["atlas"]["cells"][5][1] = 3
        del self.page["obsolete"]
        self.page["new"] = None

    def test_sparse_patch_literal_keys_null_and_deletion(self):
        frame = live_delta.encode(self.base, self.page, 4)
        self.assertEqual(frame["events"], ["Vale now has 9 residents."])
        self.assertNotIn("big", json.dumps(frame))
        self.assertLess(len(json.dumps(frame)), len(json.dumps(self.page)) // 3)
        self.assertEqual(self.page, replay(self.base, frame))
        self.assertIn("obsolete", self.base)
        self.assertEqual(self.base["atlas"]["cells"][5][1], 0)

    def test_contract_changes_are_announced_once(self):
        row = {"site": "town/1", "town": "Vale", "giver": "Jo", "title": "Bring timber",
               "state": "offered", "due": 7}
        self.page["start"] = row["site"]
        self.page["campaign"]["requests"] = {"timber@town/1": row}
        for state, note in (("offered", "Frontier"), ("resolved", "no longer"), ("expired", "expired")):
            row["state"] = state
            frame = live_delta.encode(self.base, self.page, 1)
            self.assertIn(note, frame["events"][0])
            self.assertEqual(replay(self.base, frame), self.page)
            self.base["campaign"]["requests"] = deepcopy(self.page["campaign"]["requests"])
            self.assertEqual(live_delta.encode(self.base, self.page, 1)["events"], ["Vale now has 9 residents."])

    def test_boolean_not_numeric_in_nested_state(self):
        self.base["flags"] = [{"active": 1}]
        self.page["flags"] = [{"active": True}]
        result = replay(self.base, live_delta.encode(self.base, self.page, 1))
        self.assertIs(result["flags"][0]["active"], True)

    def test_replacement_and_full_recovery(self):
        self.page["atlas"]["cells"].pop(0)
        self.assertEqual(replay(self.base, live_delta.encode(self.base, self.page, 2)), self.page)
        with patch.object(live_delta, "MAX_OPS", 2):
            frame = live_delta.encode(self.base, self.page, 2)
        self.assertEqual(frame["page"], self.page)
        self.assertNotIn("ops", frame)
        self.assertEqual(frame, live_delta.encode(self.base, self.page, 2, full=True))

    def test_dense_world_retains_local_archive(self):
        self.page["atlas"]["towns"].update({str(i): i for i in range(400)})
        with patch.object(live_delta, "MAX_OPS", 12):
            frame = live_delta.encode(self.base, self.page, 2)
        self.assertEqual(replay(self.base, frame), self.page)
        raw = live_delta.wire(frame, 1234)
        self.assertEqual(json.loads(raw)["remainder"], 1234)
        self.assertNotIn(b"big", raw)
        with patch.object(live_delta, "MAX_REPLY", len(raw) - 1):
            with self.assertRaises(OverflowError):
                live_delta.wire(frame, 1234)

    def test_reject_unrelated_frames(self):
        for key in ("world", "content", "revision", "parent"):
            page = deepcopy(self.page)
            page["campaign"][key] = "a"*64
            if key == "parent":
                page["campaign"][key] = "z"*64
            with self.assertRaises(ValueError):
                live_delta.encode(self.base, page, 1)
        with self.assertRaises(ValueError):
            live_delta.encode(self.base, self.page, -1)


if __name__ == "__main__":
    unittest.main()

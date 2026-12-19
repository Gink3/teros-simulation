"""Campaign reader integration tests without loading a world or starting a simulation."""
from hashlib import sha256
from http.server import ThreadingHTTPServer
import json
from pathlib import Path
from tempfile import TemporaryDirectory
from threading import Thread
import unittest
from urllib.error import HTTPError
from urllib.request import Request, urlopen

import live
import server


class LiveCampaign(unittest.TestCase):
    def setUp(self):
        temp = TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.root = Path(temp.name)
        self.server = ThreadingHTTPServer(("127.0.0.1", 0), server.Handler)
        self.url = f"http://127.0.0.1:{self.server.server_port}"
        Thread(target=self.server.serve_forever, daemon=True).start()
        self.addCleanup(self.server.server_close)
        self.addCleanup(self.server.shutdown)

    def get(self, tag="", sample_tag=""):
        request = Request(self.url + "/api/live", headers={"X-Report-Tag": tag, "X-Sample-Tag": sample_tag})
        with urlopen(request, timeout=3) as response:
            return json.load(response)

    def publish(self, index=1):
        generation = f"{index:032x}"
        folder = self.root / generation
        folder.mkdir()
        data = json.dumps(dict(day=index, food=55, settlements=1, population=5,
                               sites=[dict(name="Vale", food=55, timber=3, housing=9, population=5)],
                               events=[dict(day=index, actor="Ava", kind="forage", subject="Vale")],
                               decisions=[dict(actor="Ava", group="Vale", action="forage", day=index,
                                               actor_id="p1", chosen="forage", options={"forage": 70, "wait": 1},
                                               reason="weighted choice", secret="private")])).encode()
        (folder / "report.json").write_bytes(data)
        current = dict(generation=generation, sequence=index, day=index, clock=3600, seconds=0.02,
                       files={"report.json": sha256(data).hexdigest()}, slot="private", bytes=1048576)
        (self.root / "current.json").write_text(json.dumps({"current": current}))
        return folder

    def activity(self):
        sample = dict(generation=f"{1:032x}", kind="pulse", clock=7200, observed_at=12345678,
                      latency_ms=9, worker_rss_kib=4500, worker_cpu_seconds=1.5,
                      zones=dict(center=[4, 5], active=[dict(name="Ava", place="Vale", activity="working",
                                                            id="p1", secret="private")], nearby=[],
                                 travelers=[dict(kind="merchant", destination="Vale", provisions=4, chunk=[4, 5],
                                                 target=[5, 5], people=[{"name": "private"}])],
                                 wildlife=[dict(species="deer", population=8, pack=False, chunk=[4, 4])]))
        (self.root / "activity.json").write_text(json.dumps(sample))

    def test_read_only_and_rotation(self):
        self.assertEqual(self.get(), {"enabled": False})
        self.server.campaign = live.Campaign(self.root)
        self.assertEqual(self.get(), {"enabled": True})
        self.publish()
        first = self.get()
        self.assertEqual(first["report"]["decisions"][0]["options"]["wait"], 1)
        self.assertNotIn("private", json.dumps(first))
        self.activity()
        second = self.get(first["tag"])
        self.assertNotIn("report", second)
        self.assertEqual(second["sample"]["active"][0]["activity"], "working")
        self.assertNotIn("private", json.dumps(second))
        self.publish(2)
        third = self.get(first["tag"])
        self.assertIsNone(third["sample"])
        self.assertEqual(third["report"]["day"], 2)

    def test_invalid_report_and_traversal(self):
        self.server.campaign = live.Campaign(self.root)
        file = self.publish() / "report.json"
        file.write_bytes(b"{}")
        with self.assertRaises(HTTPError) as error:
            self.get()
        self.assertEqual(error.exception.code, 503)
        file.unlink()
        file.symlink_to(self.root / "current.json")
        with self.assertRaises(HTTPError):
            self.get()
        (self.root / "current.json").write_text('{"current":{"generation":"../private"}}')
        with self.assertRaises(HTTPError):
            self.get()

    def test_sample_cache_and_failure_isolation(self):
        self.server.campaign = live.Campaign(self.root)
        self.publish()
        self.activity()
        first = self.get()
        self.assertEqual(first["sample"]["travelers"][0]["size"], 1)
        self.assertEqual(first["sample"]["wildlife"][0]["population"], 8)
        self.assertGreater(first["age"], 120)
        self.assertNotIn("private", json.dumps(first))
        again = self.get(first["tag"], first["sample_tag"])
        for key in ("history", "report", "sample"):
            self.assertNotIn(key, again)
        path = self.root / "activity.json"
        new = json.loads(path.read_text())
        new["zones"]["wildlife"][0]["population"] = 7
        path.write_text(json.dumps(new))
        update = self.get(first["tag"], first["sample_tag"])
        self.assertEqual(update["sample"]["wildlife"][0]["population"], 7)
        path.write_text("{")
        broken = self.get()
        self.assertTrue(broken["sample_error"])
        self.assertIsNone(broken["sample"])
        self.assertEqual(broken["report"]["population"], 5)

    def test_trend_only_follows_retained_parents(self):
        self.server.campaign = live.Campaign(self.root)
        pointer = self.root / "current.json"
        self.publish(1)
        previous = json.loads(pointer.read_text())["current"]
        self.publish(2)
        current = json.loads(pointer.read_text())["current"]
        current["source"] = previous["generation"]
        pointer.write_text(json.dumps(dict(current=current, previous=previous)))
        result = self.get()
        self.assertEqual([r["sequence"] for r in result["history"]], [2, 1])
        self.assertNotIn(previous["generation"], json.dumps(result))
        pointer.write_text(json.dumps(dict(current=previous, previous=current)))
        self.assertEqual([r["sequence"] for r in self.get()["history"]], [1])

"""Scoped campaign daemon integration. Requires cargo build --bin teros-simulation."""
import json
from pathlib import Path
import subprocess
import tempfile
import unittest


class CampaignDaemon(unittest.TestCase):
    def test_warm_advance_rollback_and_census(self):
        exe = Path("target/debug/teros-simulation").resolve()

        def cli(*args):
            subprocess.run([exe, *args], cwd=root, check=True, stdout=subprocess.DEVNULL)

        def send(**fields):
            server.stdin.write(json.dumps(fields) + "\n")
            server.stdin.flush()
            return json.loads(server.stdout.readline())

        def slot(page, seconds):
            payload = dict(kind="teros_save", format_version=1, playable_region=page,
                           clock_state={"seconds": seconds}, interior_state={"return": {}, "instances": {}},
                           fixture={"floor": {"rendering": {"construction_window": {"window": {"site": page["start"]}}}}})
            (root / "slot.json").write_text(json.dumps(payload))

        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            caps = json.loads(subprocess.check_output([exe, "capabilities"], cwd=root))
            self.assertIn("daemon", caps["commands"])
            self.assertEqual(caps["protocols"]["campaign_daemon"], 1)
            cli("generate", "--seed=41", "--scope=region", "--width=32",
                "--height=16", "--biome=forest", "--landscape=living_v3",
                "--initialization=established", "--output=base.json")
            cli("construction-export", "--campaign=auto", "--input=base.json", "--output=initial.json")
            page = json.loads((root / "initial.json").read_bytes())
            site = page["start"]
            start = page["campaign"]["day"]
            slot(page, 60)
            with subprocess.Popen([exe, "daemon"], cwd=root, text=True,
                                  stdin=subprocess.PIPE, stdout=subprocess.PIPE) as server:
                warm = dict(input="base.json", generation="base")
                self.assertFalse(send(**warm)["reused"])
                self.assertTrue(send(**warm)["reused"])
                self.assertFalse(send(**warm, typo=1)["ok"])
                untouched = set(root.iterdir())
                for bad in [[-1, 0], [32, 0], [0, 16], [0]]:
                    self.assertFalse(send(**warm, center=bad, clock=3600)["ok"])
                self.assertFalse(send(**warm, center=[0, 0], clock=-1)["ok"])
                for tick, center in [(0, [0, 10]), (36000, [31, 15])]:
                    reply = send(**warm, clock=tick, center=center)
                    self.assertTrue(reply["reused"])
                    self.assertEqual(reply["day"], start)
                    self.assertEqual(reply["zones"]["center"], center)
                    self.assertEqual(reply["zones"]["hour"], tick // 3600)
                self.assertEqual(set(root.iterdir()), untouched)
                request = dict(**warm, site=site, slot="slot.json", days=0, seconds=60,
                               clock=60, output="first.json", page="one.json", next="first")
                self.assertEqual(send(**request), {"day": start, "ok": True, "reused": True})
                page = json.loads((root / "one.json").read_bytes())
                zones = page["atlas"]["live_zones"]
                self.assertEqual(zones["day"], start)
                pulse = dict(input="first.json", generation="first", center=zones["center"])
                self.assertEqual(send(**pulse, clock=60)["zones"], zones)
                # Change shifts within one cached sector, then return to the
                # original hour. Evening must never erase the day's duties.
                for hour in (6, 17, 18, 21, 0):
                    observed = send(**pulse, clock=hour * 3600)
                    self.assertTrue(observed["reused"])
                    self.assertEqual(observed["zones"]["hour"], hour)
                    self.assertEqual(observed["zones"]["travelers"], zones["travelers"])
                    self.assertEqual(observed["zones"]["wildlife"], zones["wildlife"])
                self.assertEqual(observed["zones"], zones)
                slot(page, 86500)
                request.update(input="first.json", generation="first", next="second",
                               days=1, seconds=100, clock=86500, output="second.json", page="two.json")
                # Fail after mutation on a non-directory parent. The failed
                # generation must not leak into the next player action.
                self.assertFalse(send(**{**request, "page": "slot.json/page"})["ok"])
                self.assertTrue((root / "second.json").is_file())
                self.assertEqual(send(input="first.json", generation="first"),
                                 {"day": start, "ok": True, "reused": False})
                self.assertEqual(send(**pulse, clock=60)["zones"], zones)
                request["output"] = "second-ok.json"
                self.assertEqual(send(**request), {"day": start + 1, "ok": True, "reused": True})
                page = json.loads((root / "two.json").read_bytes())
                pulse.update(input="second-ok.json", generation="second")
                self.assertEqual(send(**pulse, clock=86500)["zones"], page["atlas"]["live_zones"])
                slot(page, 172900)
                request.update(input="second-ok.json", generation="second", next="third",
                               output="third.json", page="three.json", clock=172900, report="report.json")
                self.assertEqual(send(**request), {"day": start + 2, "ok": True, "reused": True})
                report = json.loads((root / "report.json").read_bytes())
                self.assertEqual(report["day"], start + 2)
                self.assertGreater(report["population"], 0)
                self.assertIn(site, [t["id"] for t in report["sites"]])
                self.assertTrue(report["decisions"][0]["actor"])
                self.assertLessEqual(len(report["decisions"]), 256)
                self.assertTrue(report["events"])
                server.stdin.close()
                self.assertEqual(server.wait(timeout=10), 0)
            cli("validate", "--input=third.json")
            cli("advance", "--input=second-ok.json", "--days=1", "--player-save=slot.json", "--output=control.json")
            self.assertEqual((root / "third.json").read_bytes(), (root / "control.json").read_bytes())


if __name__ == "__main__":
    unittest.main()

"""Targeted persistence checks with a real Greypeak action and cold Rust replay."""
import argparse
import json
import os
from pathlib import Path
import subprocess
import tempfile
import unittest
from unittest.mock import patch

import campaign
from live_worker import Worker


class Recovery(unittest.TestCase):
    def test_retention_bounds(self):
        def record(name, size):
            return {"generation":name, "bytes":size * 1024**2, "live":True}
        older = record("b", 3)
        old = {"current": record("c", 8), "previous": older}
        with patch.dict(os.environ, TEROS_LIVE_MIB="16", TEROS_LIVE_SNAPSHOTS="8"):
            kept, expired = campaign.snapshots(old, record("d", 9))
            self.assertEqual(expired, [older])
            self.assertEqual(len(campaign.records(kept)), 2)
        with patch.dict(os.environ, TEROS_LIVE_SNAPSHOTS="1"):
            with self.assertRaises(ValueError):
                campaign.snapshots(old, record("d", 9))
        with patch.dict(os.environ, TEROS_LIVE_NICE="-1"):
            with self.assertRaises(ValueError):
                Worker("engine")

    def test_interrupted_stage_and_expiry(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            stage = root / ".campaign-stage"
            stage.mkdir()
            (stage / "world.json").write_text("partial")
            campaign.clean_stage(root)
            self.assertFalse(stage.exists())

            def make(name):
                folder = root / (name * 32)
                folder.mkdir()
                (folder / "world.json").write_text("world")
                (folder / "notes").write_text("user notes")
                return dict(generation=folder.name, live=True, files={"world.json": "test"})
            old, new, expired = make("a"), make("b"), make("c")
            journal = dict(base=old["generation"], new=new, retire=[expired])
            campaign.write_pointer(root, campaign.PENDING, journal)
            campaign.finish_pending(root, dict(current=old, previous=expired))
            self.assertFalse((root / new["generation"] / "world.json").exists())
            self.assertTrue((root / new["generation"] / "notes").exists())
            self.assertTrue((root / expired["generation"] / "world.json").exists())
            (root / new["generation"] / "world.json").write_text("world")
            campaign.write_pointer(root, campaign.PENDING, journal)
            campaign.finish_pending(root, dict(current=new, previous=old))
            self.assertFalse((root / expired["generation"] / "world.json").exists())
            self.assertTrue((root / expired["generation"] / "notes").exists())
            self.assertTrue((root / new["generation"] / "world.json").exists())
            self.assertFalse((root / campaign.PENDING).exists())

    def test_replay_repair_and_rollback(self):
        exe = Path("target/debug/teros-simulation").resolve()
        with tempfile.TemporaryDirectory(dir="build") as tmp, patch.dict(
                os.environ, TEROS_LIVE_SNAPSHOTS="3", TEROS_LIVE_MIB="256"):
            root = Path(tmp).resolve()
            if os.environ.get("LIVE_TEST_WORLD"):
                base = Path(os.environ["LIVE_TEST_WORLD"])
            else:
                subprocess.run(["tools/open_world.sh", root / "source"], check=True,
                               stdout=subprocess.DEVNULL, env=dict(os.environ, SIMULATOR=str(exe)))
                base = root / "source/base.json"
            branch = root / "campaign"
            args = argparse.Namespace(action="init", directory=branch, exe=exe,
                                      input=base, site="settlement/5/2")
            initial = campaign.run(args)
            pointer, backup = branch / "current.json", branch / "committed.json"
            args.action = "resume"
            valid = json.loads(pointer.read_bytes())
            self.assertIn("checksum", valid)
            # Bit changes that are still valid JSON must trigger mirror recovery.
            valid["current"]["clock"] += 1
            pointer.write_text(json.dumps(valid))
            self.assertEqual(campaign.run(args), initial)
            self.assertEqual(pointer.read_bytes(), backup.read_bytes())
            pointer.write_text('{"current": {"generation": "wrong"}}')
            self.assertEqual(campaign.run(args), initial)
            self.assertEqual(pointer.read_bytes(), backup.read_bytes())
            worker = Worker(exe)
            self.addCleanup(worker.close)
            args.worker, args.live, args.start_clock = worker, True, 28800
            args.action, args.slot = "sync", root / "input.json"
            generations = [initial]
            for i in range(4):
                page = json.loads((campaign.check(branch, generations[-1]) / "region.json").read_bytes())
                b = page["campaign"]
                if not i:
                    b["ow"] = dict(branch="b"*32, generation=1, mode="explorer")
                if i == 3:
                    b.update(batch="a"*64, events=[dict(action="woodcut", seq=1, site=page["start"])])
                slot = dict(kind="teros_save", format_version=1, playable_region=page,
                            clock_state={"seconds":28800+i*300+(86400 if i==3 else 0)},
                            interior_state={"return":{}, "instances":{}},
                            fixture={"floor":{"rendering":{"construction_window":{"window":{"site":page["start"]}}}}})
                args.slot.write_text(json.dumps(slot))
                if not i:
                    args.http = True
                    with patch.object(campaign.live_delta, "MAX_REPLY", 1):
                        with self.assertRaisesRegex(OverflowError, "response exceeds"):
                            campaign.run(args)
                    self.assertEqual(json.loads(pointer.read_bytes())["current"], initial)
                    self.assertFalse((branch / ".campaign-stage").exists())
                    args.http = False
                generations.append(campaign.run(args))
            worker.close()
            current = generations[-1]
            self.assertEqual(current["ack"], 1)
            self.assertEqual(current["day"], initial["day"]+1)
            self.assertFalse((branch / generations[1]["generation"]).exists())
            self.assertTrue(campaign.check(branch, initial))
            self.assertEqual(campaign.records(json.loads(pointer.read_bytes())), generations[-1:1:-1])
            args.action = "replay"
            self.assertEqual(campaign.run(args), current)
            folder = campaign.check(branch, current)
            self.assertIn("report.json", current["files"])
            (folder / "report.json").unlink()
            pointer.write_bytes(b"{")
            (folder / "world.json").write_bytes(b"interrupted")
            args.action, args.slot = "resume", None
            self.assertEqual(campaign.run(args), current)
            self.assertEqual(pointer.read_bytes(), backup.read_bytes())
            self.assertEqual(campaign.check(branch, current), folder)
            (folder / "slot.json").write_bytes(b"wrong receipt")
            with self.assertRaisesRegex(ValueError, "original submitted slot"):
                campaign.run(args)
            args.slot = root / "input.json"
            self.assertEqual(campaign.run(args), current)
            args.action = "sync"
            self.assertEqual(campaign.run(args), current)
            args.action, args.generation = "recover", generations[2]["generation"]
            self.assertEqual(campaign.run(args), generations[2])
            args.generation = None
            self.assertEqual(campaign.run(args), current)
            pointer.write_bytes(b"{")
            backup.unlink()
            args.generation = current["generation"]
            index = folder / campaign.INDEX
            intact = index.read_bytes()
            index.write_bytes(b"{}")
            with self.assertRaises(ValueError):
                campaign.run(args)
            self.assertFalse(backup.exists())
            index.write_bytes(intact)
            self.assertEqual(campaign.run(args), current)
            self.assertEqual(pointer.read_bytes(), backup.read_bytes())
            pointer.unlink()
            backup.unlink()
            args.action = "init"
            with self.assertRaisesRegex(ValueError, "Existing generations"):
                campaign.run(args)
            args.action = "recover"
            self.assertEqual(campaign.run(args), current)


if __name__ == "__main__":
    unittest.main()

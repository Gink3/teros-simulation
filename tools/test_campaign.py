"""Focused integration with the CLI on a small generated region."""
import argparse
import json
from pathlib import Path
import subprocess
import tempfile
import unittest
from unittest.mock import patch

import campaign


class BranchTest(unittest.TestCase):
    def test_recovery_and_replay(self):
        with tempfile.TemporaryDirectory(dir="build") as tmp:
            root = Path(tmp)
            exe = Path("target/debug/teros-simulation")
            base = root / "source.json"
            subprocess.run([exe, "generate", "--seed=41", "--scope=region", "--width=32",
                            "--height=16", "--biome=forest", "--landscape=living_v3",
                            "--initialization=established", f"--output={base}"], check=True)
            args = argparse.Namespace(directory=root / "branch", exe=exe, input=base,
                                      site="auto", action="init", slot=None)
            initial = campaign.run(args)
            page = json.loads((campaign.check(args.directory, initial) / "region.json").read_bytes())
            self.assertGreater(len(page["roads"]), 0)
            self.assertEqual(page["campaign"]["schema"], "teros_adventure_v1")
            self.assertEqual(campaign.checksum(base), initial["files"]["world.json"])
            args.slot = root / "slot.json"
            args.action = "sync"
            save = dict(kind="teros_save", format_version=1, playable_region=page,
                        clock_state={"seconds": 86401}, interior_state={"return": {}, "instances": {}},
                        fixture={"floor": {"rendering": {"construction_window": {"window": {"site": page["start"]}}}}})
            args.slot.write_text(json.dumps(save))
            with patch.object(campaign, "publish", side_effect=OSError("interrupted")):
                with self.assertRaises(OSError):
                    campaign.run(args)
            pointer = args.directory / "current.json"
            self.assertEqual(json.loads(pointer.read_bytes())["current"], initial)
            after = campaign.run(args)
            self.assertEqual(after["day"], initial["day"] + 1)
            self.assertEqual(campaign.run(args), after)
            args.action = "recover"
            self.assertEqual(campaign.run(args), initial)
            self.assertEqual(campaign.run(args), after)
            args.action = "status"
            (campaign.check(args.directory, after) / "region.json").write_text("{}")
            with self.assertRaisesRegex(ValueError, "Damaged"):
                campaign.run(args)
            args.action = "recover"
            self.assertEqual(campaign.run(args), initial)

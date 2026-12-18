"""Focused integration with the CLI on a small generated region."""
import argparse
import hashlib
import json
import os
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


    def test_open_world_branch(self):
        with tempfile.TemporaryDirectory(dir="build") as tmp:
            root = Path(tmp)
            exe = Path("target/debug/teros-simulation")
            source = root / "source"
            subprocess.run(["tools/open_world.sh", source], check=True,
                           env=dict(os.environ, SIMULATOR=str(exe)))
            args = argparse.Namespace(directory=root / "branch", exe=exe, input=source / "base.json",
                                      site="settlement/5/2", action="init", slot=None)
            initial = campaign.run(args)
            page = json.loads((source / "page.json").read_bytes())
            site = page["start"]
            local = page["settlements"][site]
            pack = local["infestations"]["packs"][0]
            hunter = pack["last_hunt"]["hunter"]
            self.assertTrue(any(p["id"] == hunter and p["skills"]["hunting"] for p in local["adventure"]["residents"]))
            ow = dict(branch="b"*32, generation=1, mode="explorer",
                      party=dict(site=site, person=hunter, id="local:" + hashlib.sha256(hunter.encode()).hexdigest()[:20]),
                      homes={site: dict(source="estate", stage=4, until=page["campaign"]["day"]+7,
                                        bounds=local["adventure"]["plot"]["bounds"],
                                        furniture=[dict(kind="bed")], mounts={"wall": {"item": "fang"}})})
            x, y, _, _ = ow["homes"][site]["bounds"]
            ow["homes"][site]["up"] = [x+1, y+1]
            ow["homes"][site]["upper"] = [
                dict(source="estate", landing=[x+1, y+1], kit=dict(id="guild:straight_stair", state={}),
                     bounds=ow["homes"][site]["bounds"], stage=4, furniture=[], plan={}, mounts={})
            ]
            # Start on dry ground, then offer a real three-tile deck over
            # the north arm and a second one on Eagleridge's west bank.
            ow["bridges"] = {
                "atlas@4,2": [dict(start=[20, 8], axis="x", length=3, kit="guild:rope_bridge")],
                "settlement/5/4": [dict(start=[5, 40], axis="x", length=3, kit="guild:trestle_pier")],
            }
            page["campaign"].update(ow=ow, batch="c"*64, events=[dict(action="lease", site=site, seq=1)])
            rendering = dict(construction_window=dict(window=dict(site=site), world_id=local["world_id"],
                                                       world_seed=local["world_seed"]),
                             pack_history={pack["id"]: dict(slain=1, source_day=local["day"],
                                                            source_start=local["infestations"]["started_day"],
                                                            source_chunk=pack["chunk"])})
            save = dict(kind="teros_save", format_version=1, playable_region=page,
                        clock_state={"seconds": 86401}, interior_state={"return": {}, "instances": {}},
                        fixture={"floor": {"rendering": rendering}})
            args.slot = root / "slot.json"
            args.action = "sync"
            ow["stairs"] = dict(active=site, level=1)
            args.slot.write_text(json.dumps(save))
            with self.assertRaisesRegex(ValueError, "downstairs"):
                campaign.run(args)
            del ow["stairs"]
            args.slot.write_text(json.dumps(save))
            with self.assertRaises(subprocess.CalledProcessError):
                campaign.run(args)
            self.assertEqual(json.loads((args.directory / "current.json").read_bytes())["current"], initial)
            ow["bridges"]["atlas@4,2"][0]["start"] = [64, 61]
            args.slot.write_text(json.dumps(save))
            after = campaign.run(args)
            self.assertEqual(after["branch"], ow["branch"])
            self.assertEqual(after["day"], initial["day"] + 1)
            self.assertEqual(campaign.run(args), after)
            folder = campaign.check(args.directory, after)
            next_page = json.loads((folder / "region.json").read_bytes())
            self.assertEqual(next_page["campaign"]["ow"], ow)
            self.assertIn(site, next_page["campaign"]["estates"])
            world = json.loads((folder / "world.json").read_bytes())
            self.assertEqual(world["society"]["adventuring"], hunter)
            self.assertEqual(next(p["player_kills"] for p in world["infestations"]["packs"]
                                  if p["id"] == pack["id"]), 1)
            save["playable_region"] = next_page
            next_page["campaign"]["ow"]["branch"] = "d"*32
            args.slot.write_text(json.dumps(save))
            with self.assertRaisesRegex(ValueError, "Unrelated expedition"):
                campaign.run(args)
            self.assertEqual(json.loads((args.directory / "current.json").read_bytes())["current"], after)

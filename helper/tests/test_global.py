# SPDX-License-Identifier: GPL-3.0-only
import _guard  # noqa: F401  (first: ends the process outside a fixture)

import os
import unittest

import yaml

import hlib
from hlib import World, option


def load(path):
    with open(path, encoding="utf-8") as handle:
        return yaml.safe_load(handle)


class Global(unittest.TestCase):
    def paths(self, world):
        return os.path.join(world.lutris_dir, "system.yml"), os.path.join(world.runners, "wine.yml")

    def test_global_schema(self):
        world = World("global-schema")
        system, wine = self.paths(world)
        res = world.call("global-schema", runner="wine")
        self.assertEqual(res.rc, 0, res)
        reply = res.reply
        self.assertEqual(reply["file"], {"path": system, "sha256": hlib.sha256_file(system),
                                         "mtime": reply["file"]["mtime"]})
        self.assertEqual(reply["runner_file"]["sha256"], hlib.sha256_file(wine))
        sections = {r["section"] for r in reply["options"]}
        self.assertEqual(sections, {"system", "runner"})
        runner = {r["key"] for r in reply["options"] if r["section"] == "runner"}
        self.assertTrue({"version", "dxvk", "esync", "overrides", "visible_in_side_panel"} <= runner, runner)
        prefix = option(reply, "system", "prefix_command")
        self.assertEqual((prefix["raw"], prefix["value"], prefix["inherited_from"]), ("system-prefix", "system-prefix", None))
        env = option(reply, "system", "env")
        self.assertEqual(env["raw"], {"DXVK_FRAME_RATE": "60", "SYS_ONLY": "system-level"})
        self.assertEqual(env["inherited"], {})
        esync = option(reply, "runner", "esync")
        self.assertEqual((esync["raw"], esync["value"]), (True, True))
        fsync = option(reply, "runner", "fsync")
        self.assertNotIn("raw", fsync)
        self.assertEqual(fsync["inherited_from"], "default")
        self.assertEqual(reply["runner_system"], {"env": {"RUNNER_ONLY": "runner-level"}, "prefix_command": "gamelaunch"})
        self.assertEqual(hlib.sha256_file(system), reply["file"]["sha256"])  # nothing written

    def test_global_apply(self):
        world = World("global-apply")
        system, wine = self.paths(world)
        sha = {"system": hlib.sha256_file(system), "runner": hlib.sha256_file(wine)}
        changes = {
            "system": {"env": {"DXVK_FRAME_RATE": "60", "PROTON_ENABLE_WAYLAND": "1"}, "prefix_command": None},
            "runner": {"fsync": False, "esync": None},
        }
        res = world.call("global-apply", runner="wine", expect=sha, changes=changes)
        self.assertEqual(res.rc, 0, res)
        self.assertEqual(res.reply["status"], "changed")
        self.assertEqual(load(system), {"system": {"env": {"DXVK_FRAME_RATE": "60", "PROTON_ENABLE_WAYLAND": "1"}}})
        doc = load(wine)
        self.assertEqual(doc["wine"], {"fsync": False, "overrides": {"d3d9": "native", "dinput8": "native,builtin"}})
        self.assertEqual(doc["system"], {"env": {"RUNNER_ONLY": "runner-level"}, "prefix_command": "gamelaunch"})
        self.assertEqual(len(world.backups("global-system")), 1)
        self.assertEqual(len(world.backups("global-runner-wine")), 1)
        backup = os.path.join(world.backup_dir("global-system"), world.backups("global-system")[0])
        self.assertEqual(load(backup)["system"]["prefix_command"], "system-prefix")
        # the same again: nothing to do
        again = world.call("global-apply", runner="wine", expect={}, changes={"runner": {"fsync": False}})
        self.assertEqual((again.rc, again.reply["status"]), (0, "unchanged"))

    def test_global_apply_refusals(self):
        world = World("global-refuse")
        system, wine = self.paths(world)
        before = (hlib.read_bytes(system), hlib.read_bytes(wine))
        sha = {"system": hlib.sha256_file(system), "runner": hlib.sha256_file(wine)}
        cases = [
            ({"system": "0" * 64}, {"system": {"prefix_command": "x"}}, "changed-outside"),
            (sha, {"system": {"no_such": 1}}, "unknown-option"),
            (sha, {"runner": {"fsync": "yes"}}, "bad-value"),
            (sha, {"runner": {"version": "no-such-wine"}}, "bad-value"),
            (sha, {"game": {"exe": "x"}}, "unknown-option"),
        ]
        for expect, changes, code in cases:
            res = world.call("global-apply", runner="wine", expect=expect, changes=changes)
            self.assertEqual(res.code, code, (changes, res))
        res = world.call("global-apply", runner="dosbox", expect=sha, changes={})
        self.assertEqual(res.code, "bad-value", res)
        self.assertEqual((hlib.read_bytes(system), hlib.read_bytes(wine)), before)
        self.assertEqual(world.backups("global-system"), [])

    def test_global_apply_no_file(self):
        world = World("global-nofile", system=False)
        system, _ = self.paths(world)
        res = world.call("global-apply", runner="wine", expect={"system": ""},
                         changes={"system": {"env": {"MANGOHUD": "1"}}})
        self.assertEqual(res.rc, 0, res)
        self.assertEqual(load(system), {"system": {"env": {"MANGOHUD": "1"}}})
        self.assertEqual(world.backups("global-system"), [])


if __name__ == "__main__":
    unittest.main()

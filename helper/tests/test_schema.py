# SPDX-License-Identifier: GPL-3.0-only
import _guard  # noqa: F401  (first: ends the process outside a fixture)

import difflib
import json
import os
import unittest

import hlib
from hlib import World, game_key, option

KNOWN_TYPES = {"bool", "range", "choice", "choice_with_entry", "choice_with_search", "string", "file", "directory",
               "command_line", "multiple_file", "mapping"}


class Schema(unittest.TestCase):
    def check_common(self, world, reply, configpath, runner):
        self.assertEqual(reply["runner"], runner)
        self.assertEqual(reply["configpath"], configpath)
        self.assertEqual(reply["file"]["path"], world.game_file(configpath))
        self.assertEqual(reply["file"]["sha256"], world.sha(configpath))
        sections = {row["section"] for row in reply["options"]}
        self.assertEqual(sections, {"game", "runner", "system"} if runner != "linux" else {"game", "runner", "system"} & sections)
        for row in reply["options"]:
            self.assertIn(row["type"], KNOWN_TYPES, row)  # every option carries Lutris's own type (D68)
            for field in ("key", "label", "help", "default", "choices", "available", "visible", "advanced", "value",
                          "inherited_from"):
                self.assertIn(field, row)
            # `Choice` in crates/lco-core/src/lutris_helper.rs reads exactly this
            self.assertEqual(row["choices"] is not None, row["type"].startswith("choice"), row)
            for choice in row["choices"] or []:
                self.assertEqual(set(choice), {"label", "value"}, row)
                self.assertIsInstance(choice["label"], str, row)
        keys = [(r["section"], r["key"]) for r in reply["options"]]
        self.assertEqual(len(keys), len(set(keys)), "an option listed twice")

    def test_helper_schema_wine(self):
        world = World("schema-wine")
        cp = world.add_game(900401, "wine", shape="wine")
        res = world.schema(900401)
        self.assertEqual(res.rc, 0, res)
        reply = res.reply
        self.check_common(world, reply, cp, "wine")
        game = {r["key"] for r in reply["options"] if r["section"] == "game"}
        self.assertTrue({"exe", "args", "working_dir", "prefix", "arch"} <= game, game)
        runner = {r["key"] for r in reply["options"] if r["section"] == "runner"}
        self.assertTrue({"version", "dxvk", "vkd3d", "esync", "fsync", "overrides"} <= runner, runner)
        self.assertNotIn("visible_in_side_panel", runner)  # scope "runner" only: not shown at game level
        self.assertEqual(option(reply, "game", "args")["raw"], "-windowed -lang en")
        self.assertIsNone(option(reply, "game", "args")["inherited_from"])
        esync = option(reply, "runner", "esync")
        self.assertEqual((esync["raw"], esync["value"], esync["type"]), (False, False, "bool"))
        prefix_command = option(reply, "system", "prefix_command")
        self.assertNotIn("raw", prefix_command)
        self.assertEqual((prefix_command["value"], prefix_command["inherited_from"]), ("gamelaunch", "runner"))
        dxvk_version = option(reply, "runner", "dxvk_version")
        self.assertIsInstance(dxvk_version["choices"], list)
        # the schema changed nothing
        self.assertEqual(world.read(cp).decode(), world.fixture_text("wine.yml"))

    def test_helper_schema_linux(self):
        world = World("schema-linux")
        cp = world.add_game(900402, "linux", shape="linux")
        res = world.schema(900402)
        self.assertEqual(res.rc, 0, res)
        reply = res.reply
        self.check_common(world, reply, cp, "linux")
        game = {r["key"] for r in reply["options"] if r["section"] == "game"}
        self.assertTrue({"exe", "args", "working_dir", "ld_preload", "ld_library_path"} <= game, game)
        self.assertEqual(option(reply, "game", "working_dir")["raw"], os.path.join(world.root, "bench"))
        runtime = option(reply, "system", "disable_runtime")
        self.assertEqual((runtime["raw"], runtime["value"]), (True, True))
        # no runners/linux.yml: system keys come from system.yml or the defaults
        self.assertEqual(option(reply, "system", "prefix_command")["inherited_from"], "system")
        self.assertEqual(option(reply, "system", "prefix_command")["value"], "system-prefix")

    def test_helper_schema_steam(self):
        world = World("schema-steam")
        cp = world.add_game(900403, "steam", shape="steam")
        res = world.schema(900403)
        self.assertEqual(res.rc, 0, res)
        reply = res.reply
        self.check_common(world, reply, cp, "steam")
        args = [r for r in reply["options"] if r["key"] == "args"]
        self.assertEqual(sorted(r["section"] for r in args), ["game", "runner"])
        game_args, runner_args = option(reply, "game", "args"), option(reply, "runner", "args")
        self.assertEqual((game_args["raw"], runner_args["raw"]), ("-novid -console", "-silent"))
        self.assertNotEqual(game_args["label"], "")
        self.assertEqual(option(reply, "game", "appid")["raw"], "99901")

    def test_helper_schema_env_raw_inherited(self):
        world = World("schema-env")
        world.add_game(900404, "wine", shape="wine")
        res = world.schema(900404)
        self.assertEqual(res.rc, 0, res)
        env = option(res.reply, "system", "env")
        self.assertEqual(env["type"], "mapping")
        self.assertEqual(env["raw"], {"DXVK_HUD": "fps", "SHAPE_LEVEL": "game"})
        self.assertEqual(env["inherited"], {
            "DXVK_FRAME_RATE": {"value": "60", "source": "system"},
            "SYS_ONLY": {"value": "system-level", "source": "system"},
            "RUNNER_ONLY": {"value": "runner-level", "source": "runner"},
        })
        self.assertEqual(env["value"], {"DXVK_FRAME_RATE": "60", "SYS_ONLY": "system-level",
                                        "RUNNER_ONLY": "runner-level", "DXVK_HUD": "fps", "SHAPE_LEVEL": "game"})
        overrides = option(res.reply, "runner", "overrides")
        self.assertNotIn("raw", overrides)
        self.assertEqual(overrides["inherited"], {"d3d9": {"value": "native", "source": "runner"},
                                                  "dinput8": {"value": "native,builtin", "source": "runner"}})
        # a game with no env of its own: raw is absent, inherited is still there
        world.add_game(900405, "steam", shape="steam")
        env = option(world.schema(900405).reply, "system", "env")
        self.assertNotIn("raw", env)
        self.assertEqual(sorted(env["inherited"]), ["DXVK_FRAME_RATE", "SYS_ONLY"])

    def test_helper_schema_walk_gate(self):
        world = World("walk")
        res = world.call("option-table")
        self.assertEqual(res.rc, 0, res)
        table = res.reply["table"]
        golden_path = os.path.join(hlib.GOLDEN, "option-table.json")
        current = json.dumps(table, indent=1, sort_keys=True) + "\n"
        with open(os.path.join(hlib.FX, "option-table.current.json"), "w", encoding="utf-8") as handle:
            handle.write(current)
        with open(golden_path, encoding="utf-8") as handle:
            golden = handle.read()
        if current != golden:
            diff = "".join(difflib.unified_diff(golden.splitlines(True), current.splitlines(True),
                                                "golden/option-table.json", "this Lutris", n=1))
            self.fail("Lutris's option table changed; review it and copy %s/option-table.current.json over "
                      "helper/tests/golden/option-table.json:\n%s" % (hlib.FX, diff[:6000]))
        self.assertIn("wine", table)
        self.assertGreaterEqual(len(table), 30)
        types = {o["type"] for runner in table.values() for section in runner.values() for o in section}
        self.assertEqual(types - KNOWN_TYPES, set())

    def test_helper_not_in_pga(self):
        world = World("notinpga")
        cp = world.add_game(900406, "wine", shape="wine")
        key = game_key(406)
        backup = world.apply(900406, key, {"game": {"args": "-mine"}}, configpath=cp).reply["backup"]
        sha = world.sha(cp)
        # the game key's backups exist, but the id the request names is not in pga.db
        for res in (world.schema(900499),
                    world.apply(900499, key, {"game": {"args": "-n"}}, expect=sha),
                    world.call("restore", lutris_id=900499, game_key=key, expect={"sha256": sha}, backup=backup)):
            self.assertEqual((res.rc, res.code), (2, "not-installed"), res)
            self.assertIn("is not in pga.db", res.reply["error"])
        self.assertEqual(world.backups(key), [backup])
        self.assertEqual(world.sha(cp), sha)
        listed = world.call("list-backups", lutris_id=900499, game_key=key)
        self.assertEqual([(b["name"], b["restorable"]) for b in listed.reply["backups"]], [(backup, False)])

    def test_helper_not_installed_refused(self):
        world = World("uninstalled")
        cp = world.add_game(900407, "wine", shape="wine")
        key = game_key(407)
        first = world.apply(900407, key, {"game": {"args": "-before-uninstall"}}, configpath=cp)
        self.assertEqual(first.rc, 0, first)
        # Lutris 0.5.22's own uninstall: installed 0, runner '', the yml deleted, the OLD configpath kept
        world.lutris("from lutris.game import Game\nGame(900407).uninstall()\n")
        row = world.lutris("from lutris.database import games\nr = games.get_game_by_field('900407', 'id')\n"
                           "print(r['installed'], repr(r['runner']), r['configpath'])\n").split()
        self.assertEqual(row, ["0", "''", cp])
        self.assertFalse(os.path.exists(world.game_file(cp)))
        backups = world.backups(key)
        sha = hlib.sha256_file(os.path.join(world.backup_dir(key), backups[0]))
        for res in (world.schema(900407),
                    world.apply(900407, key, {"game": {"args": "-x"}}, expect=sha),
                    world.call("restore", lutris_id=900407, game_key=key, backup=backups[0], expect={"sha256": sha})):
            self.assertEqual((res.rc, res.code), (2, "not-installed"), res)
        self.assertFalse(os.path.exists(world.game_file(cp)))
        self.assertEqual(world.backups(key), backups)
        listed = world.call("list-backups", lutris_id=900407, game_key=key)
        self.assertEqual(listed.rc, 0, listed)
        self.assertEqual([b["restorable"] for b in listed.reply["backups"]], [False] * len(backups))
        self.assertEqual(len(listed.reply["backups"]), 1)
        # the same check with installed = 1 but an empty runner, and with the file present
        world.put(world.game_file(cp), world.fixture_text("wine.yml"))
        world.set_row(900407, installed=1, runner="")
        res = world.apply(900407, key, {"game": {"args": "-x"}}, configpath=cp)
        self.assertEqual(res.code, "not-installed", res)
        world.set_row(900407, installed=0, runner="wine")
        res = world.apply(900407, key, {"game": {"args": "-x"}}, configpath=cp)
        self.assertEqual(res.code, "not-installed", res)
        world.set_row(900407, installed=1)
        res = world.apply(900407, key, {"game": {"args": "-x"}}, configpath=cp)
        self.assertEqual((res.rc, res.reply.get("status")), (0, "changed"), res)


if __name__ == "__main__":
    unittest.main()

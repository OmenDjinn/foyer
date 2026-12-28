# SPDX-License-Identifier: GPL-3.0-only
import _guard  # noqa: F401  (first: ends the process outside a fixture)

import os
import subprocess
import unittest

import hlib
import yaml
from hlib import World, game_key, option

ROUNDTRIP_EXPECTED = """game:
  args: -windowed -nosplash
  exe: @FX@/bench/shape-wine.exe
  prefix: @FX@/prefixes/shape-wine
  working_dir: @FX@/bench
system:
  disable_runtime: true
  env:
    DXVK_HUD: fps
    MY_VAR: '1'
    SHAPE_LEVEL: game
  gamemode: true
  postexit_command: /bin/true
  prelaunch_command: /bin/true
  prelaunch_wait: true
wine:
  dxvk: false
  esync: true
  version: lutris-fixture-1.0
"""


def env_block(data):
    """The lines of the `env:` block under `system:` exactly as written."""
    lines = data.decode().splitlines()
    out, inside = [], False
    for line in lines:
        if line == "  env:":
            inside = True
            out.append(line)
            continue
        if inside:
            if line.startswith("    "):
                out.append(line)
                continue
            break
    return out


def stale_config(world, runner, configpath, edits=None, pops=()):
    """A Lutris process that loads the game's config now and saves it (with `edits`) when told: the stale
    Configure window of `lutris.md` "Stale overwrite reproduced". Returns (process, go-file)."""
    loaded = os.path.join(world.root, "stale-loaded-%d" % len(os.listdir(world.root)))
    go = loaded + ".go"
    code = (
        "import os, time\n"
        "from lutris.config import LutrisConfig\n"
        "c = LutrisConfig(runner_slug=%r, game_config_id=%r)\n"
        "open(%r, 'w').close()\n"
        "while not os.path.exists(%r):\n"
        "    time.sleep(0.02)\n"
        "targets = {'game': c.raw_game_config, 'runner': c.raw_runner_config, 'system': c.raw_system_config}\n"
        "for s, kv in %r.items():\n"
        "    targets[s].update(kv)\n"
        "for s, k in %r:\n"
        "    targets[s].pop(k, None)\n"
        "c.save()\n" % (runner, configpath, loaded, go, edits or {}, list(pops))
    )
    prelude = "import gi\ngi.require_version('Gtk', '3.0')\ngi.require_version('Gdk', '3.0')\n"
    env = world.env(XDG_CACHE_HOME=os.path.join(world.root, "test-cache"))
    proc = subprocess.Popen([hlib.PYTHON, "-I", "-c", prelude + code], env=env, stdout=subprocess.PIPE,
                            stderr=subprocess.PIPE)
    if not hlib.wait_until(lambda: os.path.exists(loaded) or proc.poll() is not None):
        raise AssertionError("the stale Lutris process did not load")
    assert os.path.exists(loaded), proc.communicate()[1].decode()[-2000:]
    return proc, go


def release_stale(proc, go):
    hlib.touch(go)
    out, err = proc.communicate(timeout=hlib.CALL_TIMEOUT)
    assert proc.returncode == 0, err.decode()[-2000:]


class Apply(unittest.TestCase):
    def assert_untouched(self, world, cp, sha, key):
        self.assertEqual(world.sha(cp), sha)
        self.assertEqual(world.backups(key), [])
        self.assertEqual(world.journal(key), [])

    def test_helper_apply_roundtrip(self):
        world = World("roundtrip")
        cp = world.add_game(900501, "wine", shape="wine")
        key = game_key(501)
        before = world.read(cp)
        changes = {
            "game": {"args": "-windowed -nosplash", "working_dir": os.path.join(world.root, "bench")},
            "runner": {"esync": True, "dxvk": False},
            "system": {"gamemode": True, "prelaunch_command": "/bin/true", "prelaunch_wait": True,
                       "postexit_command": "/bin/true", "disable_runtime": True,
                       "env": {"DXVK_HUD": "fps", "SHAPE_LEVEL": "game", "MY_VAR": "1"}},
        }
        res = world.apply(900501, key, changes, configpath=cp)
        self.assertEqual(res.rc, 0, res)
        self.assertEqual(res.reply["status"], "changed")
        self.assertEqual(world.read(cp).decode(), ROUNDTRIP_EXPECTED.replace("@FX@", world.root))
        self.assertEqual(res.reply["file"]["sha256"], world.sha(cp))
        self.assertEqual(world.backups(key), [res.reply["backup"]])
        with open(os.path.join(world.backup_dir(key), res.reply["backup"]), "rb") as handle:
            self.assertEqual(handle.read(), before)
        self.assertTrue(res.reply["backup"].endswith("__%s.yml" % cp))
        self.assertEqual(sorted(os.listdir(world.games)), [cp + ".yml"])  # no .tmp, no .lco.tmp
        self.assertEqual(res.reply["changes"]["runner"]["esync"], [False, True])
        self.assertEqual(res.reply["changes"]["system"]["gamemode"], [None, True])
        schema = world.schema(900501).reply
        self.assertEqual(option(schema, "system", "env")["value"]["MY_VAR"], "1")
        self.assertEqual(option(schema, "runner", "esync")["raw"], True)
        # null removes a key
        res = world.apply(900501, key, {"game": {"working_dir": None}}, configpath=cp)
        self.assertEqual(res.reply["status"], "changed", res)
        self.assertNotIn("working_dir", yaml.safe_load(world.read(cp))["game"])

    def test_helper_reset_inherits(self):
        world = World("reset")
        cp = world.add_game(900502, "wine", shape="wine")
        key = game_key(502)
        res = world.apply(900502, key, {"system": {"prefix_command": "game-prefix"}}, configpath=cp)
        self.assertEqual(res.rc, 0, res)
        row = option(world.schema(900502).reply, "system", "prefix_command")
        self.assertEqual((row["raw"], row["value"], row["inherited_from"]), ("game-prefix", "game-prefix", None))
        res = world.apply(900502, key, {"system": {"prefix_command": None}, "runner": {"esync": None}}, configpath=cp)
        self.assertEqual(res.reply["status"], "changed", res)
        schema = world.schema(900502).reply
        row = option(schema, "system", "prefix_command")
        self.assertNotIn("raw", row)
        self.assertEqual((row["value"], row["inherited_from"]), ("gamelaunch", "runner"))
        esync = option(schema, "runner", "esync")
        self.assertEqual((esync["value"], esync["inherited_from"]), (True, "runner"))
        doc = yaml.safe_load(world.read(cp))
        self.assertNotIn("prefix_command", doc.get("system", {}))
        self.assertNotIn("esync", doc["wine"])

    def test_helper_env_semantics(self):
        world = World("envsem")
        cp = world.add_game(900503, "wine", shape="wine")
        key = game_key(503)
        env = {"DXVK_HUD": "fps", "SHAPE_LEVEL": "game", "NEW_VAR": "x", "DXVK_FRAME_RATE": ""}
        res = world.apply(900503, key, {"system": {"env": env}}, configpath=cp)
        self.assertEqual(res.rc, 0, res)
        value = option(world.schema(900503).reply, "system", "env")["value"]
        # merged per variable: the system and runner variables stay, the game's are added, '' switches one off
        self.assertEqual(value, {"DXVK_FRAME_RATE": "", "SYS_ONLY": "system-level", "RUNNER_ONLY": "runner-level",
                                 "DXVK_HUD": "fps", "SHAPE_LEVEL": "game", "NEW_VAR": "x"})
        self.assertEqual(yaml.safe_load(world.read(cp))["system"]["env"], env)
        # leaving an inherited variable out does not remove it
        res = world.apply(900503, key, {"system": {"env": {"DXVK_HUD": "fps"}}}, configpath=cp)
        self.assertEqual(res.reply["status"], "changed", res)
        value = option(world.schema(900503).reply, "system", "env")["value"]
        self.assertEqual(value["DXVK_FRAME_RATE"], "60")
        self.assertEqual(value["SYS_ONLY"], "system-level")
        self.assertNotIn("NEW_VAR", value)

    def test_helper_env_no_edit_unchanged(self):
        world = World("envkeep")
        cp = world.add_game(900504, "wine", shape="wine")
        before = world.read(cp)
        res = world.apply(900504, game_key(504), {"game": {"args": "-noenv"}}, configpath=cp)
        self.assertEqual(res.reply["status"], "changed", res)
        after = world.read(cp)
        self.assertNotEqual(after, before)
        self.assertEqual(env_block(after), env_block(before))
        self.assertEqual(env_block(after), ["  env:", "    DXVK_HUD: fps", "    SHAPE_LEVEL: game"])
        self.assertNotIn("env", res.reply["changes"].get("system", {}))

    # a yml written by hand or by an install script: 0, true and an empty value are no text; they stay
    def test_helper_env_holds_no_text(self):
        world = World("envraw")
        cp = world.add_game(900511, "linux", text="game:\n  exe: /x\nsystem:\n  env:\n    A: 0\n    B: true\n    C:\n")
        key = game_key(511)
        raw = option(world.schema(900511).reply, "system", "env")["raw"]
        self.assertEqual(raw, {"A": 0, "B": True, "C": None})
        res = world.apply(900511, key, {"system": {"env": dict(raw, NEW="x")}}, configpath=cp)
        self.assertEqual(res.reply.get("status"), "changed", res)
        self.assertEqual(yaml.safe_load(world.read(cp))["system"]["env"], {"A": 0, "B": True, "C": None, "NEW": "x"})
        # nothing else gets in without being text
        for wrong in ({"A": 1}, {"A": False}, {"OTHER": 0}):
            res = world.apply(900511, key, {"system": {"env": wrong}}, configpath=cp)
            self.assertEqual((res.rc, res.code), (2, "bad-value"), (wrong, res))

    # Lutris gives some choices as {label: value}; the value is what the file holds
    def test_helper_choices_of_a_mapping(self):
        world = World("choicemap")
        cp = world.add_game(900512, "dolphin", text='game:\n  main_file: /x.iso\n  platform: "0"\n')
        platform = option(world.schema(900512).reply, "game", "platform")
        self.assertEqual(platform["choices"], [{"label": "Nintendo GameCube", "value": "0"},
                                               {"label": "Nintendo Wii", "value": "1"}])
        res = world.apply(900512, game_key(512), {"game": {"platform": "Nintendo Wii"}}, configpath=cp)
        self.assertEqual((res.rc, res.code), (2, "bad-value"), res)
        res = world.apply(900512, game_key(512), {"game": {"platform": "1"}}, configpath=cp)
        self.assertEqual(res.reply.get("status"), "changed", res)
        self.assertEqual(yaml.safe_load(world.read(cp))["game"]["platform"], "1")

    def test_helper_env_override_disable(self):
        world = World("envoverride")
        cp = world.add_game(900505, "wine", shape="wine")
        key = game_key(505)
        # Override: the inherited RUNNER_ONLY copied into the game's raw env (named in explicit_env), then edited
        env = {"DXVK_HUD": "fps", "SHAPE_LEVEL": "game", "RUNNER_ONLY": "runner-level"}
        res = world.apply(900505, key, {"system": {"env": env}}, configpath=cp, explicit_env=["RUNNER_ONLY"])
        self.assertEqual(res.reply["status"], "changed", res)
        self.assertEqual(yaml.safe_load(world.read(cp))["system"]["env"]["RUNNER_ONLY"], "runner-level")
        env["RUNNER_ONLY"] = "game-level"
        res = world.apply(900505, key, {"system": {"env": env}}, configpath=cp)
        self.assertEqual(res.reply["status"], "changed", res)
        # Disable here: the key with ''
        env["SYS_ONLY"] = ""
        res = world.apply(900505, key, {"system": {"env": env}}, configpath=cp)
        self.assertEqual(res.reply["status"], "changed", res)
        held = yaml.safe_load(world.read(cp))["system"]["env"]
        self.assertEqual((held["RUNNER_ONLY"], held["SYS_ONLY"]), ("game-level", ""))
        value = option(world.schema(900505).reply, "system", "env")["value"]
        self.assertEqual((value["RUNNER_ONLY"], value["SYS_ONLY"]), ("game-level", ""))

    def test_helper_env_copy_inherited_refused(self):
        world = World("envcopy")
        cp = world.add_game(900506, "wine", shape="wine")
        key = game_key(506)
        sha = world.sha(cp)
        copied = {"DXVK_HUD": "fps", "SHAPE_LEVEL": "game", "DXVK_FRAME_RATE": "60", "SYS_ONLY": "system-level"}
        res = world.apply(900506, key, {"system": {"env": copied}}, configpath=cp)
        self.assertEqual((res.rc, res.code), (2, "env-copy-inherited"), res)
        self.assert_untouched(world, cp, sha, key)
        # named in explicit_env, the same values are a deliberate Override and are written
        res = world.apply(900506, key, {"system": {"env": copied}}, configpath=cp,
                          explicit_env=["DXVK_FRAME_RATE", "SYS_ONLY"])
        self.assertEqual(res.reply["status"], "changed", res)
        # a new variable with its own value is no copy
        res = world.apply(900506, key, {"system": {"env": dict(copied, OTHER="y")}}, configpath=cp)
        self.assertEqual(res.reply["status"], "changed", res)

    def test_helper_runner_mapping_raw(self):
        world = World("overrides")
        cp = world.add_game(900507, "wine", shape="wine")
        res = world.apply(900507, game_key(507), {"runner": {"overrides": {"dxgi": "native"}}}, configpath=cp)
        self.assertEqual(res.reply["status"], "changed", res)
        self.assertEqual(yaml.safe_load(world.read(cp))["wine"]["overrides"], {"dxgi": "native"})
        row = option(world.schema(900507).reply, "runner", "overrides")
        self.assertEqual(row["raw"], {"dxgi": "native"})
        self.assertEqual(sorted(row["inherited"]), ["d3d9", "dinput8"])

    def test_helper_apply_bad_value(self):
        world = World("badvalue")
        cps = {
            "wine": (900508, world.add_game(900508, "wine", shape="wine")),
            "easyrpg": (900509, world.add_game(900509, "easyrpg", text="game:\n  project_path: /x\n")),
            "zdoom": (900510, world.add_game(900510, "zdoom", text="game:\n  main_file: /x.wad\n")),
        }
        schemas = {r: world.schema(i).reply for r, (i, _) in cps.items()}

        def first(runner, kind):
            for row in schemas[runner]["options"]:
                if row["type"] == kind and row["available"]:
                    return row
            raise AssertionError("no %s option for %s" % (kind, runner))

        rng = first("easyrpg", "range")
        multi = first("zdoom", "multiple_file")
        choice = option(schemas["wine"], "game", "arch")
        offered = [c["value"] for c in choice["choices"]]
        cases = [
            ("wine", "runner", "esync", "false"),
            ("wine", "runner", "esync", 1),
            ("easyrpg", rng["section"], rng["key"], "60"),
            ("easyrpg", rng["section"], rng["key"], True),
            ("easyrpg", rng["section"], rng["key"], rng["max"] + 1),
            ("easyrpg", rng["section"], rng["key"], rng["min"] - 1),
            ("wine", "game", "arch", "win16"),
            ("wine", "game", "args", 5),
            ("zdoom", multi["section"], multi["key"], "/a.wad"),
            ("zdoom", multi["section"], multi["key"], ["/a.wad", 3]),
            ("wine", "system", "env", ["A=1"]),
            ("wine", "system", "env", {"A": 1}),
        ]
        for runner, section, key, value in cases:
            lutris_id, cp = cps[runner]
            sha = world.sha(cp)
            res = world.apply(lutris_id, game_key(lutris_id), {section: {key: value}}, configpath=cp)
            self.assertEqual((res.rc, res.code), (2, "bad-value"), (runner, key, value, res))
            self.assertEqual(res.reply["key"], "%s.%s" % (section, key))
            self.assertTrue(res.reply["expected"])
            self.assertEqual(world.sha(cp), sha, (runner, key, value))
        rights = [
            ("wine", {"runner": {"esync": True}, "game": {"arch": offered[-1], "args": "-ok"},
                      "system": {"env": {"DXVK_HUD": "fps", "SHAPE_LEVEL": "game", "A": "1"}}}),
            ("easyrpg", {rng["section"]: {rng["key"]: rng["max"]}}),
            ("zdoom", {multi["section"]: {multi["key"]: ["/a.wad", "/b.wad"]}}),
        ]
        for runner, changes in rights:
            lutris_id, cp = cps[runner]
            res = world.apply(lutris_id, game_key(lutris_id), changes, configpath=cp)
            self.assertEqual((res.rc, res.reply.get("status")), (0, "changed"), (runner, res))
        # a choice value the file already holds is accepted although it is not offered
        lutris_id, cp = cps["wine"]
        world.put(world.game_file(cp), world.read(cp).decode().replace("  arch: %s\n" % offered[-1], "  arch: win16\n"))
        res = world.apply(lutris_id, game_key(lutris_id), {"game": {"arch": "win16", "args": "-held"}}, configpath=cp)
        self.assertEqual(res.reply.get("status"), "changed", res)

    def test_helper_corrupt_refuses(self):
        world = World("corrupt")
        cp = world.add_game(900511, "wine", shape="corrupt")
        key = game_key(511)
        sha = world.sha(cp)
        res = world.apply(900511, key, {"game": {"args": "x"}}, configpath=cp)
        self.assertEqual((res.rc, res.code), (2, "corrupt-config"), res)
        self.assert_untouched(world, cp, sha, key)
        self.assertEqual(world.schema(900511).code, "corrupt-config")
        # Lutris's own loader reads the broken file as {} (its next save would keep only the new key)
        out = world.lutris("from lutris.config import LutrisConfig\n"
                           "print(LutrisConfig(runner_slug='wine', game_config_id=%r).raw_game_config)\n" % cp)
        self.assertEqual(out.strip(), "{}")
        # a top level that is not a mapping, and a section that is not one
        for text in ("- a\n- b\n", "game: [1, 2]\n", ""):
            world.put(world.game_file(cp), text)
            sha = world.sha(cp)
            res = world.apply(900511, key, {"game": {"args": "x"}}, configpath=cp)
            self.assertEqual((res.rc, res.code), (2, "corrupt-config"), (text, res))
            self.assert_untouched(world, cp, sha, key)

    def test_helper_changed_outside(self):
        world = World("changed")
        cp = world.add_game(900512, "wine", shape="wine")
        key = game_key(512)
        sha = world.sha(cp)
        res = world.apply(900512, key, {"game": {"args": "x"}}, expect="0" * 64)
        self.assertEqual((res.rc, res.code), (2, "changed-outside"), res)
        self.assert_untouched(world, cp, sha, key)
        res = world.call("apply", lutris_id=900512, game_key=key, changes={"game": {"args": "x"}})
        self.assertEqual(res.code, "changed-outside", res)
        self.assert_untouched(world, cp, sha, key)

    def test_helper_tmp_exists(self):
        world = World("tmpexists")
        cp = world.add_game(900513, "wine", shape="wine")
        key = game_key(513)
        sha = world.sha(cp)
        tmp = world.game_file(cp) + ".tmp"
        world.put(tmp, "game:\n  args: half written by Lutris\n")
        res = world.apply(900513, key, {"game": {"args": "x"}}, configpath=cp)
        self.assertEqual((res.rc, res.code), (2, "lutris-saving"), res)
        self.assert_untouched(world, cp, sha, key)
        self.assertTrue(os.path.exists(tmp), "a fresh .tmp is Lutris's: it must stay")

    def test_helper_unknown_option(self):
        world = World("unknown")
        cp = world.add_game(900514, "wine", shape="wine")
        key = game_key(514)
        sha = world.sha(cp)
        for changes, named in (({"game": {"nosuch": "x"}}, "game.nosuch"),
                               ({"game": {"esync": True}}, "game.esync"),
                               ({"runner": {"visible_in_side_panel": False}}, "runner.visible_in_side_panel"),
                               ({"wine": {"esync": True}}, "wine")):
            res = world.apply(900514, key, changes, configpath=cp)
            self.assertEqual((res.rc, res.code, res.reply.get("key")), (2, "unknown-option", named), res)
        self.assert_untouched(world, cp, sha, key)

    def test_helper_race_before_save(self):
        world = World("race")
        cp = world.add_game(900515, "wine", shape="wine")
        key = game_key(515)
        go = os.path.join(world.root, "go")
        # (1) Lutris saves after step 4: the checks of 5c see it, before any backup
        sha = world.sha(cp)
        proc = world.spawn("apply", lutris_id=900515, game_key=key, expect={"sha256": sha},
                           changes={"game": {"args": "-console"}},
                           extra_env={"LCO_HELPER_STOP": "after-check", "LCO_HELPER_RELEASE": go})
        self.assertTrue(proc.wait_phase("stopped", at="after-check"))
        world.lutris_save("wine", cp, edits={"system": {"gamemode": True}})
        hlib.touch(go)
        res = proc.finish()
        self.assertEqual((res.rc, res.code), (2, "changed-outside"), res)
        self.assertEqual(world.backups(key), [])
        held = yaml.safe_load(world.read(cp))
        self.assertEqual((held["system"]["gamemode"], held["game"]["args"]), (True, "-windowed -lang en"))
        os.unlink(go)
        # (2) Lutris saves after the backup, right before save(): the last sha check sees it
        sha = world.sha(cp)
        proc = world.spawn("apply", lutris_id=900515, game_key=key, expect={"sha256": sha},
                           changes={"game": {"args": "-console"}},
                           extra_env={"LCO_HELPER_STOP": "before-final-check", "LCO_HELPER_RELEASE": go})
        self.assertTrue(proc.wait_phase("stopped", at="before-final-check"))
        world.lutris_save("wine", cp, edits={"runner": {"fsync": True}})
        lutris_sha = world.sha(cp)
        hlib.touch(go)
        res = proc.finish()
        self.assertEqual((res.rc, res.code), (2, "changed-outside"), res)
        self.assertEqual(world.sha(cp), lutris_sha)  # Lutris's save is not overwritten
        self.assertEqual(world.journal(key), [])  # no begin: save() was never reached

    def test_helper_symlink_refused(self):
        world = World("symlink")
        cp = world.add_game(900516, "wine", shape="wine")
        key = game_key(516)
        target = os.path.join(world.root, "dotfiles", "game.yml")
        world.put(target, world.read(cp))
        os.unlink(world.game_file(cp))
        os.symlink(target, world.game_file(cp))
        sha = hlib.sha256_file(target)
        for res in (world.apply(900516, key, {"game": {"args": "x"}}, expect=sha), world.schema(900516)):
            self.assertEqual((res.rc, res.code), (2, "symlinked-config"), res)
        self.assertTrue(os.path.islink(world.game_file(cp)))
        self.assertEqual(os.readlink(world.game_file(cp)), target)
        self.assertEqual(hlib.sha256_file(target), sha)
        self.assertEqual(world.backups(key), [])

    def test_helper_readonly_yml(self):
        world = World("readonly")
        cp = world.add_game(900517, "wine", shape="wine")
        key = game_key(517)
        os.chmod(world.game_file(cp), 0o444)
        sha = world.sha(cp)
        res = world.apply(900517, key, {"game": {"args": "x"}}, configpath=cp)
        self.assertEqual((res.rc, res.code), (2, "read-only-config"), res)
        self.assert_untouched(world, cp, sha, key)
        self.assertEqual(os.stat(world.game_file(cp)).st_mode & 0o777, 0o444)

    def test_helper_readonly_dir(self):
        world = World("readonlydir")
        cp = world.add_game(900518, "wine", shape="wine")
        key = game_key(518)
        sha = world.sha(cp)
        os.chmod(world.games, 0o555)
        try:
            res = world.apply(900518, key, {"game": {"args": "x"}}, configpath=cp)
            self.assertEqual((res.rc, res.code), (2, "config-dir-not-writable"), res)
            self.assert_untouched(world, cp, sha, key)
        finally:
            os.chmod(world.games, 0o755)

    def test_helper_unchanged_makes_no_backup(self):
        world = World("unchanged")
        cp = world.add_game(900519, "wine", shape="wine")
        key = game_key(519)
        sha = world.sha(cp)
        mtime = os.stat(world.game_file(cp)).st_mtime_ns
        same = {"game": {"args": "-windowed -lang en", "working_dir": None},
                "runner": {"esync": False}, "system": {"env": {"DXVK_HUD": "fps", "SHAPE_LEVEL": "game"}}}
        res = world.apply(900519, key, same, configpath=cp)
        self.assertEqual((res.rc, res.reply["status"]), (0, "unchanged"), res)
        self.assertNotIn("committing", res.stderr)
        self.assert_untouched(world, cp, sha, key)
        self.assertEqual(os.stat(world.game_file(cp)).st_mtime_ns, mtime)
        # one character more is a change
        res = world.apply(900519, key, {"game": {"args": "-windowed -lang en "}}, configpath=cp)
        self.assertEqual(res.reply["status"], "changed", res)

    def test_helper_refused_save_makes_no_backup(self):
        world = World("refusednobackup")
        cp = world.add_game(900520, "wine", shape="wine")
        key = game_key(520)
        self.assertEqual(world.apply(900520, key, {"game": {"args": "-first"}}, configpath=cp).reply["status"], "changed")
        backups = world.listing()
        folder = {k: v for k, v in backups.items() if k.startswith("data/lutris-console/backups/")
                  and "/locks/" not in k}
        journal = hlib.read_bytes(world.journal_path(key))
        go = os.path.join(world.root, "go")
        for i in range(10):
            if i % 2 == 0:  # step 4: a stale sha
                res = world.apply(900520, key, {"game": {"args": "-r%d" % i}}, expect="1" * 64)
            else:  # step 5c: Lutris saved while the helper read the file
                proc = world.spawn("apply", lutris_id=900520, game_key=key, expect={"sha256": world.sha(cp)},
                                   changes={"game": {"args": "-r%d" % i}},
                                   extra_env={"LCO_HELPER_STOP": "after-check", "LCO_HELPER_RELEASE": go})
                self.assertTrue(proc.wait_phase("stopped", at="after-check"))
                world.lutris_save("wine", cp, edits={"system": {"prelaunch_wait": bool(i % 4 == 1)}})
                hlib.touch(go)
                res = proc.finish()
                os.unlink(go)
            self.assertEqual((res.rc, res.code), (2, "changed-outside"), (i, res))
        now = {k: v for k, v in world.listing().items() if k.startswith("data/lutris-console/backups/")
               and "/locks/" not in k}
        self.assertEqual(now, folder)
        self.assertEqual(hlib.read_bytes(world.journal_path(key)), journal)

    def test_helper_save_junk_steam_yml(self):
        worlds = [("own", World("junk-own"), None)]
        if "steam-junk" in hlib.gate_shapes():
            worlds.append(("gate", World("junk-gate"), "steam-junk"))
        self.assertEqual(len(worlds), 2, "the gate's --yml-shapes fixture is missing")
        for label, world, shape in worlds:
            if shape:
                entry = world.add_shape(shape)
                lutris_id, cp = entry["id"], entry["configpath"]
            else:
                lutris_id, cp = 900521, world.add_game(900521, "steam", shape="steam-junk")
            self.assertIn(b"null: {}", world.read(cp))
            res = world.apply(lutris_id, game_key(lutris_id), {"game": {"args": "-junk"}}, configpath=cp)
            self.assertEqual((res.rc, res.reply.get("status")), (0, "changed"), (label, res))
            self.assertEqual(world.read(cp).decode(), "game:\n  appid: '99902'\n  args: -junk\n", label)

    def test_helper_lutris_save_roundtrip_expected_diff(self):
        shapes = hlib.gate_shapes()
        self.assertEqual(sorted(shapes), ["comment", "linux", "steam", "steam-junk", "wine"],
                         "build the fixture with build_fixture.py --yml-shapes")
        for shape, entry in sorted(shapes.items()):
            for source in ("gate", "own"):
                world = World("lutrissave-%s-%s" % (source, shape))
                if source == "gate":
                    world.add_shape(shape)
                    cp, fx = entry["configpath"], hlib.FX
                    with open(os.path.join(hlib.FX, "yml-shapes", shape + ".yml"), "rb") as handle:
                        self.assertEqual(world.read(cp), handle.read())
                else:
                    cp, fx = world.add_game(900530, entry["runner"], shape=shape), world.root
                before = world.read(cp)
                world.lutris_save(entry["runner"], cp)
                after = world.read(cp).decode()
                self.assertEqual(after, world.expected_text(shape, fx=fx), (source, shape))
                if entry["made_by"] == "lutris":
                    self.assertEqual(after.encode(), before, (source, shape))
                else:
                    self.assertNotEqual(after.encode(), before, (source, shape))

    def test_helper_verify_failure_restores(self):
        world = World("verifyfail")
        cp = world.add_game(900522, "wine", shape="wine")
        key = game_key(522)
        before_sha = world.sha(cp)
        self.assertIsNotNone(hlib.places.find_marker(world.lutris_dir))
        res = world.apply(900522, key, {"game": {"args": "-verify"}}, configpath=cp,
                          extra_env={"LCO_HELPER_FAIL": "after-save"})
        self.assertEqual((res.rc, res.code), (2, "verify-failed"), res)
        backup = os.path.join(world.backup_dir(key), res.reply["backup"])
        journal = world.journal(key)
        self.assertEqual(journal[0]["state"], "begin")
        self.assertEqual(world.sha(cp), hlib.sha256_file(backup))
        self.assertEqual(hlib.sha256_file(backup), journal[0]["before_sha256"])
        self.assertEqual(journal[0]["before_sha256"], before_sha)
        self.assertEqual(journal[-1], {"state": "done", "id": journal[0]["id"], "after_sha256": before_sha,
                                       "restored": True})
        self.assertEqual(sorted(os.listdir(world.games)), [cp + ".yml"])  # no .tmp or .lco.tmp
        res = world.apply(900522, key, {"game": {"args": "-verify"}}, configpath=cp)
        self.assertEqual((res.rc, res.reply.get("status")), (0, "changed"), res)
        self.assertEqual(yaml.safe_load(world.read(cp))["game"]["args"], "-verify")
        # outside test mode the injection is ignored
        res = world.apply(900522, key, {"game": {"args": "-plain"}}, configpath=cp,
                          extra_env={"LCO_HELPER_FAIL": "after-save", "LCO_TEST_MODE": "0", "LGUI_FIXTURE": ""})
        self.assertEqual(res.reply.get("status"), "changed", res)

    def test_helper_stale_gui_overwrite(self):
        world = World("stalegui")
        cp = world.add_game(900523, "wine", shape="wine")
        key = game_key(523)
        proc, go = stale_config(world, "wine", cp, edits={"system": {"gamemode": True}})
        res = world.apply(900523, key, {"game": {"args": "-console-edit"}}, configpath=cp)
        self.assertEqual(res.reply["status"], "changed", res)
        saved_sha, saved_args = res.reply["file"]["sha256"], res.reply["changes"]["game"]["args"][1]
        release_stale(proc, go)  # the Configure window that loaded before our save now saves
        doc = yaml.safe_load(world.read(cp))
        self.assertEqual(doc["game"]["args"], "-windowed -lang en")  # Lutris put the old value back
        self.assertTrue(doc["system"]["gamemode"])
        schema = world.schema(900523).reply
        self.assertNotEqual(schema["file"]["sha256"], saved_sha)
        self.assertEqual(hlib.mask.compare("args", saved_args, option(schema, "game", "args")["raw"]), "differs")

    def test_helper_overwritten_detected(self):
        world = World("overwritten")
        cp = world.add_game(900524, "wine", shape="wine")
        key = game_key(524)

        def check(saved):
            schema = world.schema(900524).reply
            if schema["file"]["sha256"] == saved["sha"]:
                return "same file"
            results = {hlib.mask.compare(k, v, option(schema, s, k).get("raw")) for (s, k), v in saved["keys"].items()}
            return "overwritten" if results - {"equal"} else "kept"

        res = world.apply(900524, key, {"game": {"args": "-mine"}, "runner": {"fsync": True}}, configpath=cp)
        saved = {"sha": res.reply["file"]["sha256"],
                 "keys": {(s, k): pair[1] for s, keys in res.reply["changes"].items() for k, pair in keys.items()}}
        self.assertEqual(check(saved), "same file")
        # Lutris saves the game again from a fresh load (another key): our values are still there
        world.lutris_save("wine", cp, edits={"system": {"gamemode": True}})
        self.assertEqual(check(saved), "kept")
        # the scripted stale Configure case: loaded before our save, saved after it
        proc, go = stale_config(world, "wine", cp, edits={"system": {"mangohud": True}})
        res = world.apply(900524, key, {"game": {"args": "-mine-again"}}, configpath=cp)
        saved = {"sha": res.reply["file"]["sha256"],
                 "keys": {(s, k): pair[1] for s, keys in res.reply["changes"].items() for k, pair in keys.items()}}
        release_stale(proc, go)
        self.assertEqual(check(saved), "overwritten")
        # Lutris's reset of our key (the key popped) is an overwrite too
        res = world.apply(900524, key, {"runner": {"dxvk": False}}, configpath=cp)
        saved = {"sha": res.reply["file"]["sha256"], "keys": {("runner", "dxvk"): False}}
        world.lutris_save("wine", cp, pops=[("runner", "dxvk")])
        self.assertEqual(check(saved), "overwritten")

    def test_helper_overwritten_masked_compare(self):
        world = World("maskcompare")
        cp = world.add_game(900525, "wine", shape="wine")
        key = game_key(525)
        env = {"DXVK_HUD": "fps", "SHAPE_LEVEL": "game", "STEAM_API_KEY": "s3cr3t-1"}
        res = world.apply(900525, key, {"game": {"args": "--token=s3cr3t-1 --fast"}, "system": {"env": env}},
                          configpath=cp)
        self.assertEqual(res.reply["status"], "changed", res)
        saved_args = res.reply["changes"]["game"]["args"][1]
        saved_env = res.reply["changes"]["system"]["env"][1]
        self.assertEqual(saved_args, "--token=*** --fast")
        self.assertEqual(saved_env["STEAM_API_KEY"], "***")
        self.assertNotIn("s3cr3t-1", str(res.reply["changes"]))
        self.assertNotIn("s3cr3t-1", hlib.read_text(world.journal_path(key)))
        # Lutris overwrites both with a different secret: "set, cannot compare", never "equal"
        world.lutris_save("wine", cp, edits={"game": {"args": "--token=s3cr3t-2 --fast"},
                                             "system": {"env": dict(env, STEAM_API_KEY="s3cr3t-2")}})
        doc = yaml.safe_load(world.read(cp))
        self.assertEqual(hlib.mask.compare("args", saved_args, doc["game"]["args"]), "unknown")
        self.assertEqual(hlib.mask.compare("env", saved_env, doc["system"]["env"]), "unknown")
        # a change in the part that is not secret is a plain difference
        self.assertEqual(hlib.mask.compare("args", saved_args, "--token=s3cr3t-2 --slow"), "differs")
        self.assertEqual(hlib.mask.compare("env", saved_env, {"DXVK_HUD": "fps", "SHAPE_LEVEL": "game"}), "differs")
        # with no secret at all the text compares
        self.assertEqual(hlib.mask.compare("args", "-a -b", "-a -b"), "equal")
        # the other spellings of D40
        self.assertEqual(hlib.mask.mask_text("--password hunter2 -x MY_SECRET='a b' TOKEN=t"),
                         "--password *** -x MY_SECRET=*** TOKEN=***")

    def test_helper_mask_spaced_dash_value(self):
        mask_text = hlib.mask.mask_text
        # a secret that starts with one dash is masked (it was left in clear)
        self.assertEqual(mask_text("--token -abc123 --fast"), "--token *** --fast")
        self.assertEqual(mask_text("run --api-key -k3y"), "run --api-key ***")
        # a lone dash is no value
        self.assertEqual(mask_text("--secret - x"), "--secret - x")
        # the next option is not a value
        self.assertEqual(mask_text("--api-key --verbose -x"), "--api-key --verbose -x")
        # not a secret name: as it was
        self.assertEqual(mask_text("--level -3 --fast"), "--level -3 --fast")
        self.assertNotIn("abc123", str(hlib.mask.mask_value("args", "--token -abc123")))


if __name__ == "__main__":
    unittest.main()

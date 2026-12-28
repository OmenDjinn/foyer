# SPDX-License-Identifier: GPL-3.0-only
import _guard  # noqa: F401  (first: ends the process outside a fixture)

import ast
import json
import os
import re
import shutil
import socket
import tempfile
import unittest

import hlib
from hlib import World, game_key


class InfoAndIsolation(unittest.TestCase):
    def test_helper_info(self):
        world = World("info")
        res = world.call("info")
        self.assertEqual(res.rc, 0, res)
        self.assertEqual(len(res.reply_lines), 1, res.stdout)
        reply = res.reply
        self.assertTrue(reply["ok"])
        self.assertEqual(reply["lutris_version"], "0.5.23")
        self.assertTrue(reply["tested"])
        self.assertEqual(reply["helper_version"], "1.0.0")
        self.assertTrue(os.path.isabs(reply["python"]))
        self.assertNotIn("cache_dir_custom", reply)
        # a cache_dir in lutris.conf is reported once
        world.put(os.path.join(world.lutris_dir, "lutris.conf"), "[lutris]\ncache_dir = %s/othercache\n" % world.root)
        self.assertEqual(world.call("info").reply["cache_dir_custom"], "%s/othercache" % world.root)

    def test_helper_untested_version_banner(self):
        world = World("version")
        cp = world.add_game(900301, "wine", shape="wine")
        stub = hlib.make_stub(os.path.join(world.root, "stub-version"), "REAL_INIT()\n__version__ = '9.9.9'\n")
        env = {"LCO_HELPER_PYPATH": stub}
        info = world.call("info", extra_env=env)
        self.assertEqual(info.rc, 0, info)
        self.assertEqual((info.reply["ok"], info.reply["tested"], info.reply["lutris_version"]), (True, False, "9.9.9"))
        schema = world.call("schema", lutris_id=900301, extra_env=env)
        self.assertEqual(schema.rc, 0, schema)
        self.assertFalse(schema.reply["tested"])
        self.assertEqual(hlib.option(schema.reply, "game", "args")["raw"], "-windowed -lang en")
        self.assertEqual(schema.reply["file"]["sha256"], world.sha(cp))
        # the stub path counts only under a marker in test mode: without test mode the real version shows
        plain = world.call("info", extra_env=dict(env, LCO_TEST_MODE="0", LGUI_FIXTURE=""))
        self.assertEqual(plain.reply["lutris_version"], "0.5.23")

    def test_helper_import_fails_unavailable(self):
        world = World("importfail")
        world.add_game(900302, "wine", shape="wine")
        stub = hlib.make_stub(os.path.join(world.root, "stub-broken"),
                              "raise ImportError('stub: lutris cannot be imported')\n")
        env = {"LCO_HELPER_PYPATH": stub}
        info = world.call("info", extra_env=env)
        self.assertEqual(info.rc, 0, info)
        self.assertFalse(info.reply["ok"])
        self.assertEqual(info.reply["cause"], "import lutris failed: ImportError: stub: lutris cannot be imported")
        self.assertNotIn("lutris_version", info.reply)
        schema = world.call("schema", lutris_id=900302, extra_env=env)
        self.assertEqual((schema.rc, schema.code), (2, "import-failed"), schema)

    def test_helper_log_noise_tolerated(self):
        world = World("noise")
        world.add_game(900303, "wine", shape="wine")
        body = ("import sys\nprint('stray print from a stub import')\n"
                "sys.stderr.write('WARNING stub: noisy import\\n')\nos.write(1, b'raw fd write\\n')\nREAL_INIT()\n")
        stub = hlib.make_stub(os.path.join(world.root, "stub-noise"), body)
        res = world.call("schema", lutris_id=900303, extra_env={"LCO_HELPER_PYPATH": stub})
        self.assertEqual(res.rc, 0, res)
        # stdout holds the reply line and nothing else; the noise went to stderr (the debug log)
        self.assertEqual(res.stdout.splitlines(), res.reply_lines)
        self.assertEqual(len(res.reply_lines), 1)
        self.assertIn("stray print from a stub import", res.stderr)
        self.assertIn("raw fd write", res.stderr)
        self.assertIn("WARNING stub: noisy import", res.stderr)
        self.assertEqual(hlib.option(res.reply, "game", "args")["raw"], "-windowed -lang en")

    def test_helper_cache_not_lutris(self):
        world = World("cache")
        cp = world.add_game(900304, "wine", shape="wine")
        for res in (world.call("info"), world.schema(900304),
                    world.apply(900304, game_key(4), {"game": {"args": "-cache"}}, configpath=cp)):
            self.assertEqual(res.rc, 0, res)
            self.assertFalse(os.path.exists(os.path.join(world.cache, "lutris")), "~/.cache/lutris was created")
        helper_cache = os.path.join(world.console, "helper-cache")
        self.assertTrue(os.path.isfile(os.path.join(helper_cache, "lutris", "lutris.log")))
        self.assertEqual(os.stat(helper_cache).st_mode & 0o777, 0o700)

    def test_helper_no_lutris_log_write(self):
        world = World("lutrislog")
        cp = world.add_game(900305, "wine", shape="wine")
        log = os.path.join(world.cache, "lutris", "lutris.log")
        world.put(log, "[INFO:2026-11-24 00:00:00,000:lutris]: the user's own log line\n")
        before = (hlib.read_bytes(log), os.stat(log).st_mtime_ns)
        for res in (world.call("info"), world.schema(900305),
                    world.apply(900305, game_key(5), {"system": {"gamemode": True}}, configpath=cp)):
            self.assertEqual(res.rc, 0, res)
        self.assertEqual((hlib.read_bytes(log), os.stat(log).st_mtime_ns), before)
        self.assertEqual(sorted(os.listdir(os.path.dirname(log))), ["lutris.log"])

    def test_helper_no_network(self):
        # isolate.sh starts the suite in a new network namespace: only the loopback interface exists
        # (/sys is the host's mount; the interface list of this namespace comes from the kernel call)
        self.assertEqual([name for _, name in socket.if_nameindex()], ["lo"])
        world = World("nonet")
        cp = world.add_game(900306, "wine", shape="wine")
        audit = os.path.join(world.root, "audit.jsonl")
        calls = [
            world.call("info", audit_log=audit),
            world.call("schema", lutris_id=900306, audit_log=audit),
            world.call("apply", lutris_id=900306, game_key=game_key(6), expect={"sha256": world.sha(cp)},
                       changes={"game": {"args": "-net"}}, audit_log=audit),
        ]
        for res in calls:
            self.assertEqual(res.rc, 0, res)
        events = hlib.jsonl(audit)
        self.assertTrue(any(e["event"] == "open" for e in events), "the audit hook saw nothing")
        sockets = [e for e in events if e["event"] in ("socket.connect", "socket.sendto", "socket.getaddrinfo")]
        self.assertEqual(sockets, [])

    def test_helper_never_reads_steamgrid(self):
        world = World("gridtest")
        cp = world.add_game(900307, "wine", shape="wine")
        decoy = os.path.join(world.lutris_dir, "steamgrid", "config.json")
        world.put(decoy, '{"api_key": "decoy-not-a-key"}\n')
        audit = os.path.join(world.root, "audit.jsonl")
        key = game_key(7)
        first = world.call("apply", lutris_id=900307, game_key=key, expect={"sha256": world.sha(cp)},
                           changes={"game": {"args": "-grid"}}, audit_log=audit)
        self.assertEqual(first.rc, 0, first)
        results = [
            world.call("info", audit_log=audit),
            world.call("schema", lutris_id=900307, audit_log=audit),
            world.call("list-backups", lutris_id=900307, game_key=key, audit_log=audit),
            world.call("restore", lutris_id=900307, game_key=key, backup=first.reply["backup"],
                       expect={"sha256": world.sha(cp)}, audit_log=audit),
            world.call("journal", audit_log=audit),
        ]
        for res in results:
            self.assertEqual(res.rc, 0, res)
        events = hlib.jsonl(audit)
        opened = [str(e["args"][0]) for e in events if e["event"] in ("open", "os.listdir", "os.scandir") and e["args"]]
        self.assertTrue(any(p.endswith(cp + ".yml") for p in opened), "the audit did not see the game file")
        self.assertEqual([p for p in opened if "steamgrid" in p], [])

    def test_helper_no_config_dir(self):
        world = World("noconfig")
        cp = world.add_game(900308, "wine", shape="wine")
        key = game_key(8)
        before = world.listing(leave_out=("data/lutris-console",))
        audit = os.path.join(world.root, "audit.jsonl")
        res = world.call("apply", lutris_id=900308, game_key=key, expect={"sha256": world.sha(cp)},
                         changes={"game": {"args": "-cfg"}}, audit_log=audit)
        self.assertEqual(res.rc, 0, res)
        for res in (world.call("info"), world.schema(900308), world.call("journal"),
                    world.call("list-backups", lutris_id=900308, game_key=key)):
            self.assertEqual(res.rc, 0, res)
        self.assertFalse(os.path.lexists(os.path.join(world.config, "lutris")))
        self.assertFalse(os.path.lexists(os.path.join(world.cache, "lutris")))
        after = world.listing(leave_out=("data/lutris-console",))
        game = os.path.relpath(world.game_file(cp), world.root)
        changed = sorted(k for k in set(before) | set(after) if before.get(k) != after.get(k))
        self.assertEqual(changed, sorted([game, "audit.jsonl"]))
        console = sorted(os.listdir(world.console))
        self.assertEqual(console, ["backups", "helper-cache"])
        # init_lutris writes lutris.conf; the helper never opens it for writing and never names init_lutris
        events = hlib.jsonl(audit)
        writes = [e for e in events if e["event"] == "open" and len(e["args"]) > 1
                  and isinstance(e["args"][1], str) and any(c in e["args"][1] for c in "wax+")]
        self.assertEqual([e for e in writes if str(e["args"][0]).endswith("lutris.conf")], [])
        for folder, _dirs, files in os.walk(hlib.HELPER_DIR):
            if "tests" in folder.split(os.sep):
                continue
            for name in files:
                if name.endswith(".py"):
                    tree = ast.parse(hlib.read_text(os.path.join(folder, name)))
                    used = {n.id for n in ast.walk(tree) if isinstance(n, ast.Name)}
                    used |= {n.attr for n in ast.walk(tree) if isinstance(n, ast.Attribute)}
                    used |= {a.name for n in ast.walk(tree) if isinstance(n, ast.ImportFrom) for a in n.names}
                    self.assertNotIn("init_lutris", used, name)
        # the abort: ~/.config/lutris appears while a save runs, the helper stops before writing the game file
        key2 = game_key(81)
        sha = world.sha(cp)
        proc = world.spawn("apply", lutris_id=900308, game_key=key2, expect={"sha256": sha},
                           changes={"game": {"args": "-appear"}},
                           extra_env={"LCO_HELPER_STOP": "after-check",
                                      "LCO_HELPER_RELEASE": os.path.join(world.root, "go")})
        self.assertTrue(proc.wait_phase("stopped", at="after-check"))
        os.mkdir(os.path.join(world.config, "lutris"))
        hlib.touch(os.path.join(world.root, "go"))
        res = proc.finish()
        self.assertEqual((res.rc, res.code), (2, "config-dir-appeared"), res)
        self.assertEqual(world.sha(cp), sha)
        self.assertEqual(world.backups(key2), [])

    def test_helper_wrong_root_refused(self):
        world = World("wrongroot")
        cp = world.add_game(900309, "wine", shape="wine")
        other = World("otherroot")
        sha = world.sha(cp)
        for method, extra in (("schema", {}), ("apply", {"game_key": game_key(9), "expect": {"sha256": sha},
                                                         "changes": {"game": {"args": "-w"}}}),
                              ("restore", {"game_key": game_key(9), "expect": {"sha256": sha},
                                           "backup": "20261124T000000Z-001__%s.yml" % cp}),
                              ("list-backups", {"game_key": game_key(9)}), ("journal", {})):
            req = dict(extra, method=method, lutris_id=900309, root=other.lutris_dir)
            res = world.request(req)
            self.assertEqual((res.rc, res.code), (2, "wrong-root"), (method, res))
            res = world.request(dict(req, root=""))
            self.assertEqual(res.code, "wrong-root", (method, res))
        self.assertEqual(world.sha(cp), sha)
        self.assertFalse(os.path.exists(os.path.join(world.console, "backups")))
        # in test mode a game id below 900000 is refused unless the marker says the root is a copy
        low = world.add_game(4242, "wine", shape="wine")
        res = world.apply(4242, game_key(10), {"game": {"args": "-low"}}, configpath=low)
        self.assertEqual(res.code, "wrong-root", res)
        copy_world = World("copyroot", base=os.path.join(tempfile.gettempdir(), "lco-helper-copy"),
                           marker="mode=copy\n")
        low = copy_world.add_game(4242, "wine", shape="wine")
        res = copy_world.apply(4242, game_key(10), {"game": {"args": "-low"}}, configpath=low)
        self.assertEqual((res.rc, res.reply.get("status")), (0, "changed"), res)

    def test_helper_fixture_marker_required(self):
        # /tmp inside isolate.sh is a private tmpfs with no marker above it
        base = os.path.join(tempfile.gettempdir(), "lco-helper-unmarked")
        world = World("unmarked", base=base)
        self.assertIsNone(hlib.places.find_marker(world.lutris_dir))
        cp = world.add_game(900310, "wine", shape="wine")
        sha = world.sha(cp)
        for res in (world.schema(900310), world.apply(900310, game_key(11), {"game": {"args": "-m"}}, configpath=cp)):
            self.assertEqual((res.rc, res.code), (2, "wrong-root"), res)
            self.assertIn("marker", res.reply["error"])
        self.assertEqual(world.sha(cp), sha)
        self.assertFalse(os.path.exists(os.path.join(world.console, "backups")))
        # each of the two folders needs its own marker: a marker in the console folder only, then one in the
        # Lutris data folder only
        for marked in (world.console, world.lutris_dir):
            os.makedirs(marked, exist_ok=True)
            world.put(os.path.join(marked, hlib.places.MARKER), "one folder only\n")
            res = world.apply(900310, game_key(11), {"game": {"args": "-m"}}, configpath=cp)
            self.assertEqual((res.rc, res.code), (2, "wrong-root"), (marked, res))
            self.assertIn("marker", res.reply["error"])
            self.assertEqual(world.sha(cp), sha)
            os.unlink(os.path.join(marked, hlib.places.MARKER))
        self.assertFalse(os.path.exists(os.path.join(world.console, "backups")))
        # the same world with a marker at its root: the same calls work
        world.put(os.path.join(world.root, hlib.places.MARKER), "made by test_helper_fixture_marker_required\n")
        res = world.apply(900310, game_key(11), {"game": {"args": "-m"}}, configpath=cp)
        self.assertEqual((res.rc, res.reply.get("status")), (0, "changed"), res)
        # outside test mode the marker is not needed (the real data folder has none)
        world.put(os.path.join(world.root, hlib.places.MARKER), "")
        os.unlink(os.path.join(world.root, hlib.places.MARKER))
        res = world.call("schema", lutris_id=900310, extra_env={"LCO_TEST_MODE": "0", "LGUI_FIXTURE": ""})
        self.assertEqual(res.rc, 0, res)
        shutil.rmtree(base, ignore_errors=True)

    def test_helper_fixtures_have_no_real_data(self):
        home = hlib.places.passwd_home() or "/home/"
        user = os.path.basename(home.rstrip("/"))
        token = re.compile(r"(^|\s)(-{0,2})([A-Za-z_][A-Za-z0-9_.\-]*)=")
        checked = 0
        for folder, _dirs, files in os.walk(hlib.FIXTURES):
            for name in files:
                path = os.path.join(folder, name)
                text = hlib.read_text(path)
                checked += 1
                self.assertNotIn(home, text, path)
                self.assertNotIn("/home/", text, path)
                self.assertIsNone(re.search(r"\b%s\b" % re.escape(user), text), path)
                for line in text.splitlines():
                    stripped = line.strip()
                    if ":" in stripped and not stripped.startswith("#"):
                        self.assertFalse(hlib.mask.is_secret_name(stripped.split(":", 1)[0]), (path, line))
                    for m in token.finditer(line):
                        self.assertFalse(hlib.mask.is_secret_name(m.group(3)), (path, line))
        self.assertGreaterEqual(checked, 12)

    def test_helper_pga_missing_not_created(self):
        world = World("nopga")
        cp = world.add_game(900311, "wine", shape="wine")
        key = game_key(12)
        backup = world.apply(900311, key, {"game": {"args": "-before"}}, configpath=cp).reply["backup"]
        sha = world.sha(cp)
        os.unlink(world.pga)
        calls = [
            world.schema(900311),
            world.apply(900311, key, {"game": {"args": "-p"}}, configpath=cp),
            world.call("restore", lutris_id=900311, game_key=key, expect={"sha256": sha}, backup=backup),
        ]
        for res in calls:
            self.assertEqual((res.rc, res.code), (2, "not-installed"), res)
            self.assertIn("pga.db not found", res.reply["error"])
        listed = world.call("list-backups", lutris_id=900311, game_key=key)
        self.assertEqual(listed.rc, 0, listed)
        self.assertEqual([(b["name"], b["restorable"]) for b in listed.reply["backups"]], [(backup, False)])
        self.assertEqual(world.backups(key), [backup])
        self.assertFalse(os.path.exists(world.pga))
        self.assertEqual(world.sha(cp), sha)


if __name__ == "__main__":
    unittest.main()

# SPDX-License-Identifier: GPL-3.0-only
import _guard  # noqa: F401  (first: ends the process outside a fixture)

import json
import os
import re
import subprocess
import unittest

import hlib
from hlib import World, game_key

NAME = re.compile(r"^[0-9]{8}T[0-9]{6}Z-([0-9]{3})__(.+)\.yml$")


class Backups(unittest.TestCase):
    def save_n(self, world, lutris_id, key, cp, n, start=0):
        names = []
        for i in range(start, start + n):
            res = world.apply(lutris_id, key, {"game": {"args": "-save-%02d" % i}}, configpath=cp)
            self.assertEqual(res.reply.get("status"), "changed", (i, res))
            names.append(res.reply["backup"])
        return names

    def test_helper_backup_prune(self):
        world = World("prune")
        cp = world.add_game(900601, "wine", shape="wine")
        key = game_key(601)
        names = self.save_n(world, 900601, key, cp, 15)
        self.assertEqual(len(set(names)), 15)
        self.assertEqual(sorted(names), names, "names sort in the order they were made")
        self.assertEqual(world.backups(key), [names[0]] + names[5:])  # the first and the newest 10
        listed = world.call("list-backups", lutris_id=900601, game_key=key).reply["backups"]
        self.assertEqual([b["name"] for b in listed], list(reversed([names[0]] + names[5:])))
        self.assertEqual([b["original"] for b in listed], [False] * 10 + [True])

    def test_helper_backup_original_has_comments(self):
        world = World("original")
        cp = world.add_game(900602, "linux", shape="comment")
        key = game_key(602)
        pristine = world.read(cp)
        self.assertTrue(pristine.startswith(b"# written by hand"))
        names = self.save_n(world, 900602, key, cp, 12)
        kept = world.backups(key)
        self.assertEqual(len(kept), 11)
        self.assertEqual(kept[0], names[0])
        with open(os.path.join(world.backup_dir(key), kept[0]), "rb") as handle:
            self.assertEqual(handle.read(), pristine)
        listed = world.call("list-backups", lutris_id=900602, game_key=key).reply["backups"]
        self.assertEqual((listed[-1]["name"], listed[-1]["original"]), (names[0], True))
        self.assertNotIn(b"#", world.read(cp))  # Lutris's own save dropped the comment

    def test_helper_backup_by_game_key(self):
        world = World("bykey")
        cp = world.add_game(900603, "wine", shape="wine", slug="armyx")
        key = game_key(603)
        first = self.save_n(world, 900603, key, cp, 2)
        # Lutris renames the config when the slug changes (`L/config.py` rename_config); pga follows
        new = world.lutris("from lutris.config import rename_config\nprint(rename_config(%r, 'army-renamed'))\n" % cp)
        new = new.strip()
        self.assertEqual(new, "army-renamed-%d" % hlib.EPOCH)
        world.set_row(900603, configpath=new, slug="army-renamed")
        listed = world.call("list-backups", lutris_id=900603, game_key=key).reply["backups"]
        self.assertEqual(sorted(b["name"] for b in listed), sorted(first))
        self.assertTrue(all(b["restorable"] and b["configpath_in_name"] == cp for b in listed), listed)
        later = self.save_n(world, 900603, key, new, 1, start=10)
        self.assertTrue(later[0].endswith("__%s.yml" % new))
        self.assertEqual(world.backups(key), sorted(first + later))

    def test_helper_backup_modes(self):
        world = World("modes")
        cp = world.add_game(900604, "wine", shape="wine")
        key = game_key(604)
        req = {"method": "apply", "root": world.lutris_dir, "lutris_id": 900604, "game_key": key,
               "expect": {"sha256": world.sha(cp)}, "changes": {"game": {"args": "-modes"}}}
        # a permissive umask must not open the folders or files
        proc = subprocess.run(world.command(), input=json.dumps(req).encode(), capture_output=True,
                              env=world.env(), timeout=hlib.CALL_TIMEOUT, preexec_fn=lambda: os.umask(0))
        res = hlib.Result(proc.returncode, proc.stdout.decode(), proc.stderr.decode())
        self.assertEqual(res.reply.get("status"), "changed", res)
        backups = os.path.join(world.console, "backups")
        for folder in (backups, os.path.join(backups, "games"), world.backup_dir(key),
                       os.path.join(backups, "journal"), os.path.join(backups, "locks")):
            self.assertEqual(oct(os.stat(folder).st_mode & 0o777), oct(0o700), folder)
        for path in (os.path.join(world.backup_dir(key), res.reply["backup"]), world.journal_path(key),
                     os.path.join(backups, "locks", key + ".lock")):
            self.assertEqual(oct(os.stat(path).st_mode & 0o777), oct(0o600), path)
        self.assertEqual(os.stat(os.path.join(world.console, "helper-cache")).st_mode & 0o777, 0o700)

    def test_helper_backup_same_second(self):
        world = World("samesecond")
        cp = world.add_game(900605, "wine", shape="wine")
        key = game_key(605)
        pristine = world.read(cp)
        pinned = {"LCO_HELPER_NOW": "1795400000.25"}  # both saves inside the same second
        names = []
        for args in ("-one", "-two"):
            res = world.apply(900605, key, {"game": {"args": args}}, configpath=cp, extra_env=pinned)
            self.assertEqual(res.reply.get("status"), "changed", res)
            names.append(res.reply["backup"])
        self.assertEqual([NAME.match(n).group(1) for n in names], ["001", "002"])
        self.assertEqual(names[0][:16], names[1][:16])
        self.assertEqual(world.backups(key), names)
        with open(os.path.join(world.backup_dir(key), names[0]), "rb") as handle:
            self.assertEqual(handle.read(), pristine)  # the first is untouched by the second
        listed = world.call("list-backups", lutris_id=900605, game_key=key).reply["backups"]
        self.assertEqual([(b["name"], b["original"]) for b in listed], [(names[1], False), (names[0], True)])
        # a name taken in that second (a stray file) is skipped, never replaced
        stray = names[0][:17] + "003__" + cp + ".yml"
        world.put(os.path.join(world.backup_dir(key), stray), b"stray\n")
        res = world.apply(900605, key, {"game": {"args": "-three"}}, configpath=cp, extra_env=pinned)
        self.assertEqual(NAME.match(res.reply["backup"]).group(1), "004")
        with open(os.path.join(world.backup_dir(key), stray), "rb") as handle:
            self.assertEqual(handle.read(), b"stray\n")


if __name__ == "__main__":
    unittest.main()

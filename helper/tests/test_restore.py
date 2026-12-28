# SPDX-License-Identifier: GPL-3.0-only
import _guard  # noqa: F401  (first: ends the process outside a fixture)

import os
import unittest

import hlib
import yaml
from hlib import World, game_key


class Restore(unittest.TestCase):
    def two_saves(self, world, lutris_id, key, cp):
        names = []
        for args in ("-one", "-two"):
            res = world.apply(lutris_id, key, {"game": {"args": args}}, configpath=cp)
            self.assertEqual(res.reply.get("status"), "changed", res)
            names.append(res.reply["backup"])
        return names

    def restore(self, world, lutris_id, key, backup, cp=None, expect=None, extra_env=None):
        return world.call("restore", lutris_id=lutris_id, game_key=key, backup=backup,
                          expect={"sha256": expect if expect is not None else world.sha(cp)}, extra_env=extra_env)

    def test_helper_restore_after_rename(self):
        world = World("restorerename")
        cp = world.add_game(900801, "wine", shape="wine", slug="armyx")
        key = game_key(801)
        names = self.two_saves(world, 900801, key, cp)
        new = world.lutris("from lutris.config import rename_config\nprint(rename_config(%r, 'armyz'))\n" % cp).strip()
        world.set_row(900801, configpath=new, slug="armyz")
        original = hlib.read_bytes(os.path.join(world.backup_dir(key), names[0]))
        res = self.restore(world, 900801, key, names[0], cp=new)
        self.assertEqual((res.rc, res.reply.get("status")), (0, "restored"), res)
        self.assertEqual(world.read(new), original)
        self.assertEqual(sorted(os.listdir(world.games)), [new + ".yml"])  # no second yml under the old name
        self.assertEqual(res.reply["file"]["sha256"], world.sha(new))
        self.assertTrue(res.reply["backup"].endswith("__%s.yml" % new))
        self.assertEqual(res.reply["changes"], {"game": {"args": ["-two", "-windowed -lang en"]}})

    def test_helper_restore_other_install_refused(self):
        world = World("otherinstall")
        cp = world.add_game(900802, "wine", shape="wine")
        key = game_key(802)
        names = self.two_saves(world, 900802, key, cp)
        # a reinstall: a new config with a new timestamp suffix
        new = "test-900802-1795999999"
        world.put(world.game_file(new), world.fixture_text("linux.yml"))
        world.set_row(900802, configpath=new)
        sha = world.sha(new)
        res = self.restore(world, 900802, key, names[0], cp=new)
        self.assertEqual((res.rc, res.code), (2, "other-install"), res)
        self.assertEqual(world.sha(new), sha)
        self.assertEqual(world.backups(key), names)
        listed = world.call("list-backups", lutris_id=900802, game_key=key).reply["backups"]
        self.assertEqual([b["restorable"] for b in listed], [False, False])
        res = world.apply(900802, key, {"game": {"args": "-new-install"}}, configpath=new)
        listed = world.call("list-backups", lutris_id=900802, game_key=key).reply["backups"]
        self.assertEqual([(b["name"] == res.reply["backup"], b["restorable"]) for b in listed],
                         [(True, True), (False, False), (False, False)])

    def test_helper_restore_sha_precondition(self):
        world = World("restoresha")
        cp = world.add_game(900803, "wine", shape="wine")
        key = game_key(803)
        names = self.two_saves(world, 900803, key, cp)
        sha = world.sha(cp)
        res = self.restore(world, 900803, key, names[0], expect="2" * 64)
        self.assertEqual((res.rc, res.code), (2, "changed-outside"), res)
        self.assertEqual(world.sha(cp), sha)
        self.assertEqual(world.backups(key), names)
        # a corrupt current file can be restored (that is what restore is for), with its sha
        world.put(world.game_file(cp), "game: [broken\n")
        res = self.restore(world, 900803, key, names[0], cp=cp)
        self.assertEqual(res.reply.get("status"), "restored", res)

    def test_helper_restore_atomic_replace(self):
        world = World("atomic")
        cp = world.add_game(900804, "wine", shape="wine")
        key = game_key(804)
        names = self.two_saves(world, 900804, key, cp)
        current = world.read(cp)
        proc = world.spawn("restore", lutris_id=900804, game_key=key, backup=names[0],
                           expect={"sha256": world.sha(cp)}, extra_env={"LCO_HELPER_STOP": "before-replace"})
        self.assertTrue(proc.wait_phase("stopped", at="before-replace"), proc.lines)
        proc.kill()
        self.assertEqual(world.read(cp), current)  # the old file is intact, never half written
        leftover = world.game_file(cp) + ".lco.tmp"
        with open(os.path.join(world.backup_dir(key), names[0]), "rb") as handle:
            self.assertEqual(hlib.read_bytes(leftover), handle.read())  # a whole copy, only beside it
        self.assertFalse(os.path.exists(world.game_file(cp) + ".tmp"))
        res = self.restore(world, 900804, key, names[0], cp=cp)
        self.assertEqual(res.reply.get("status"), "restored", res)
        self.assertEqual(sorted(os.listdir(world.games)), [cp + ".yml"])  # the leftover is gone

    def test_helper_restore_bad_name(self):
        world = World("badname")
        cp = world.add_game(900805, "wine", shape="wine")
        key = game_key(805)
        names = self.two_saves(world, 900805, key, cp)
        outside = os.path.join(world.root, "x.yml")
        world.put(outside, "game:\n  args: outside\n")
        link = "20261124T000000Z-001__%s.yml" % cp
        os.symlink(outside, os.path.join(world.backup_dir(key), link))
        sha = world.sha(cp)
        for bad in ("../x.yml", "a/b", "../../../x.yml", names[0].replace(".yml", ".yaml"), "x.yml",
                    "20261124T000000Z-009__%s.yml" % cp, link, "", None, 5):
            res = self.restore(world, 900805, key, bad, cp=cp)
            self.assertEqual((res.rc, res.code), (2, "bad-value"), (bad, res))
            self.assertEqual(res.reply["key"], "backup")
        res = world.call("restore", lutris_id=900805, game_key="../../x", backup=names[0], expect={"sha256": sha})
        self.assertEqual((res.rc, res.code), (2, "bad-value"), res)
        self.assertEqual(world.sha(cp), sha)
        self.assertEqual(world.backups(key), sorted(names + [link]))

    def test_helper_restore_corrupt_backup(self):
        world = World("corruptbackup")
        cp = world.add_game(900806, "wine", shape="wine")
        key = game_key(806)
        names = self.two_saves(world, 900806, key, cp)
        broken = "20261124T000000Z-001__%s.yml" % cp
        world.put(os.path.join(world.backup_dir(key), broken), "game: [unclosed\n")
        listed = "20261124T000000Z-002__%s.yml" % cp
        world.put(os.path.join(world.backup_dir(key), listed), "- a list\n")
        sha = world.sha(cp)
        for name in (broken, listed):
            res = self.restore(world, 900806, key, name, cp=cp)
            self.assertEqual((res.rc, res.code), (2, "corrupt-backup"), res)
        self.assertEqual(world.sha(cp), sha)
        self.assertEqual(world.backups(key), sorted(names + [broken, listed]))

    def test_helper_restore_journal(self):
        world = World("restorejournal")
        cp = world.add_game(900807, "wine", shape="wine")
        key = game_key(807)
        names = self.two_saves(world, 900807, key, cp)
        res = self.restore(world, 900807, key, names[0], cp=cp)
        self.assertEqual(res.reply.get("status"), "restored", res)
        begin, done = world.journal(key)[-2:]
        self.assertEqual((begin["state"], begin["kind"], begin["backup"], begin["restoring"]),
                         ("begin", "restore", res.reply["backup"], names[0]))
        self.assertEqual(begin["target_sha256"], hlib.sha256_file(os.path.join(world.backup_dir(key), names[0])))
        self.assertEqual(done, {"state": "done", "id": begin["id"], "after_sha256": begin["target_sha256"]})
        # killed after the rename: the next reconcile finds the restored file
        proc = world.spawn("restore", lutris_id=900807, game_key=key, backup=names[1],
                           expect={"sha256": world.sha(cp)}, extra_env={"LCO_HELPER_STOP": "after-replace"})
        self.assertTrue(proc.wait_phase("stopped", at="after-replace"), proc.lines)
        proc.kill()
        entries = world.call("journal").reply["entries"]
        self.assertEqual([(e["kind"], e["result"]) for e in entries], [("restore", "recovered")])
        # killed before the rename: nothing happened, the line is dropped
        proc = world.spawn("restore", lutris_id=900807, game_key=key, backup=names[0],
                           expect={"sha256": world.sha(cp)}, extra_env={"LCO_HELPER_STOP": "before-replace"})
        self.assertTrue(proc.wait_phase("stopped", at="before-replace"), proc.lines)
        proc.kill()
        entries = world.call("journal").reply["entries"]
        self.assertEqual([(e["kind"], e["result"]) for e in entries], [("restore", "dropped")])

    def test_helper_restore_missing_yml_refused(self):
        world = World("restoremissing")
        cp = world.add_game(900808, "wine", shape="wine")
        key = game_key(808)
        names = self.two_saves(world, 900808, key, cp)
        sha = world.sha(cp)
        os.unlink(world.game_file(cp))
        res = self.restore(world, 900808, key, names[0], expect=sha)
        self.assertEqual((res.rc, res.code), (2, "not-installed"), res)
        self.assertFalse(os.path.exists(world.game_file(cp)))
        self.assertEqual(os.listdir(world.games), [])
        self.assertEqual(world.backups(key), names)
        self.assertEqual(yaml.safe_load(hlib.read_bytes(os.path.join(world.backup_dir(key), names[0])))["game"]["args"],
                         "-windowed -lang en")


if __name__ == "__main__":
    unittest.main()

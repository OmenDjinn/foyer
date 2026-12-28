# SPDX-License-Identifier: GPL-3.0-only
import _guard  # noqa: F401  (first: ends the process outside a fixture)

import fcntl
import os
import time
import unittest

import hlib
import yaml
from hlib import World, game_key


def lock_is_free(world, key):
    path = os.path.join(world.console, "backups", "locks", key + ".lock")
    fd = os.open(path, os.O_RDWR)
    try:
        fcntl.flock(fd, fcntl.LOCK_EX | fcntl.LOCK_NB)
        return True
    except BlockingIOError:
        return False
    finally:
        os.close(fd)


def open_begins(world, key):
    lines = world.journal(key)
    done = {line["id"] for line in lines if line["state"] == "done"}
    return [line for line in lines if line["state"] == "begin" and line["id"] not in done]


class Concurrency(unittest.TestCase):
    def stopped_apply(self, world, lutris_id, key, cp, args, at, release=None):
        extra = {"LCO_HELPER_STOP": at}
        if release:
            extra["LCO_HELPER_RELEASE"] = release
        proc = world.spawn("apply", lutris_id=lutris_id, game_key=key, expect={"sha256": world.sha(cp)},
                           changes={"game": {"args": args}}, extra_env=extra)
        self.assertTrue(proc.wait_phase("committing"), proc.lines)
        self.assertTrue(proc.wait_phase("stopped", at=at), proc.lines)
        return proc

    def reconcile(self, world, **fields):
        res = world.call("journal", **fields)
        self.assertEqual(res.rc, 0, res)
        return res.reply["entries"]

    def test_helper_two_writers_lock(self):
        world = World("twowriters")
        cp = world.add_game(900701, "wine", shape="wine")
        key = game_key(701)
        tmp = world.game_file(cp) + ".tmp"
        # Lutris is saving: a fresh .tmp that goes away within 300 ms lets the apply go ahead
        world.put(tmp, "game: {}\n")
        proc = world.spawn("apply", lutris_id=900701, game_key=key, expect={"sha256": world.sha(cp)},
                           changes={"game": {"args": "-after-lutris"}})
        self.assertTrue(proc.wait_phase("waiting-lutris-save"), proc.lines)
        os.unlink(tmp)
        res = proc.finish()
        self.assertEqual(res.reply.get("status"), "changed", res)
        # a fresh one that stays: lutris-saving, the file unchanged, the .tmp left to Lutris
        sha = world.sha(cp)
        world.put(tmp, "game: {}\n")
        res = world.apply(900701, key, {"game": {"args": "-blocked"}}, configpath=cp)
        self.assertEqual((res.rc, res.code), (2, "lutris-saving"), res)
        self.assertIn("waiting-lutris-save", res.stderr)
        self.assertEqual(world.sha(cp), sha)
        self.assertTrue(os.path.exists(tmp))

    def test_helper_stale_tmp_removed(self):
        world = World("staletmp")
        cp = world.add_game(900702, "wine", shape="wine")
        key = game_key(702)
        tmp = world.game_file(cp) + ".tmp"
        world.put(tmp, "game:\n  args: left by a killed Lutris\n")
        old = time.time() - 11
        os.utime(tmp, (old, old))
        res = world.apply(900702, key, {"game": {"args": "-after-crash"}}, configpath=cp)
        self.assertEqual((res.rc, res.reply.get("status")), (0, "changed"), res)
        self.assertTrue(res.reply.get("stale_tmp_removed"))
        self.assertNotIn("waiting-lutris-save", res.stderr)
        self.assertFalse(os.path.exists(tmp))
        self.assertEqual(yaml.safe_load(world.read(cp))["game"]["args"], "-after-crash")

    def test_helper_two_applies_one_game(self):
        world = World("twoapplies")
        cp = world.add_game(900703, "wine", shape="wine")
        key = game_key(703)
        before = world.sha(cp)
        first = self.stopped_apply(world, 900703, key, cp, "-first", "before-save")
        second = world.apply(900703, key, {"game": {"args": "-second"}}, configpath=cp)
        self.assertEqual((second.rc, second.code), (2, "busy-other-save"), second)
        self.assertEqual(len(world.backups(key)), 1)  # only the first's
        first.kill()
        self.assertEqual(world.sha(cp), before)
        self.assertIsInstance(yaml.safe_load(world.read(cp)), dict)
        # another game is not blocked by this game's lock
        other = world.add_game(900704, "wine", shape="wine")
        self.assertEqual(world.apply(900704, game_key(704), {"game": {"args": "-x"}}, configpath=other)
                         .reply.get("status"), "changed")

    def test_helper_lock_released_on_kill(self):
        world = World("lockkill")
        cp = world.add_game(900705, "wine", shape="wine")
        key = game_key(705)
        proc = self.stopped_apply(world, 900705, key, cp, "-killed", "before-save")
        self.assertFalse(lock_is_free(world, key))
        proc.kill()
        self.assertTrue(lock_is_free(world, key))
        res = world.apply(900705, key, {"game": {"args": "-next"}}, configpath=cp)
        self.assertEqual((res.rc, res.reply.get("status")), (0, "changed"), res)

    def test_helper_journal_kill_before_write(self):
        world = World("killbefore")
        cp = world.add_game(900706, "wine", shape="wine")
        key = game_key(706)
        before = world.sha(cp)
        proc = self.stopped_apply(world, 900706, key, cp, "-never", "before-save")
        proc.kill()
        begins = open_begins(world, key)
        self.assertEqual(len(begins), 1)
        self.assertEqual(world.sha(cp), begins[0]["before_sha256"])
        self.assertEqual(world.sha(cp), before)
        entries = self.reconcile(world)
        self.assertEqual([e["result"] for e in entries], ["dropped"])  # no properties_edit row to write
        self.assertEqual([line for line in world.journal(key) if line["state"] == "begin"], [])
        self.assertEqual(open_begins(world, key), [])
        self.assertTrue(lock_is_free(world, key))
        self.assertEqual(self.reconcile(world), [])

    def test_helper_journal_kill_after_write(self):
        world = World("killafter")
        cp = world.add_game(900707, "wine", shape="wine")
        key = game_key(707)
        before = world.sha(cp)
        proc = self.stopped_apply(world, 900707, key, cp, "-landed", "after-save")
        proc.kill()
        begin = open_begins(world, key)[0]
        backup_sha = hlib.sha256_file(os.path.join(world.backup_dir(key), begin["backup"]))
        now = world.sha(cp)
        self.assertNotIn(now, (before, backup_sha, begin["before_sha256"]))
        self.assertEqual(yaml.safe_load(world.read(cp))["game"]["args"], "-landed")
        entries = self.reconcile(world)
        self.assertEqual([e["result"] for e in entries], ["recovered"])
        entry = entries[0]
        self.assertEqual((entry["game_key"], entry["lutris_id"], entry["configpath"], entry["backup"]),
                         (key, 900707, cp, begin["backup"]))
        self.assertEqual(entry["changes"], {"game": {"args": ["-windowed -lang en", "-landed"]}})
        self.assertEqual((entry["before_sha256"], entry["after_sha256"]), (before, now))
        self.assertEqual(entry["helper_version"], "1.0.0")
        self.assertEqual(world.journal(key)[-1], {"state": "done", "id": begin["id"], "after_sha256": now,
                                                  "recovered": True})
        self.assertEqual(self.reconcile(world), [])  # closed: exactly one row

    def test_helper_journal_interrupted(self):
        world = World("interrupted")
        cp = world.add_game(900708, "wine", shape="wine")
        key = game_key(708)
        proc = self.stopped_apply(world, 900708, key, cp, "-half", "after-save")
        proc.kill()
        begin = open_begins(world, key)[0]
        backup = os.path.join(world.backup_dir(key), begin["backup"])
        backup_bytes = hlib.read_bytes(backup)
        # a third content: neither the old file nor the asked values
        world.put(world.game_file(cp), world.read(cp).decode().replace("-half", "-edited-by-hand"))
        entries = self.reconcile(world)
        self.assertEqual([e["result"] for e in entries], ["interrupted"])
        self.assertEqual(entries[0]["backup"], begin["backup"])
        self.assertEqual(hlib.read_bytes(backup), backup_bytes)
        self.assertEqual(self.reconcile(world), [])
        # a secret value cannot be compared, so a landed save of one is "interrupted", never a guess
        world2 = World("interrupted-secret")
        cp2 = world2.add_game(900709, "wine", shape="wine")
        key2 = game_key(709)
        proc = world2.spawn("apply", lutris_id=900709, game_key=key2, expect={"sha256": world2.sha(cp2)},
                            changes={"game": {"args": "--token=s3cr3t-3"}},
                            extra_env={"LCO_HELPER_STOP": "after-save"})
        self.assertTrue(proc.wait_phase("stopped", at="after-save"))
        proc.kill()
        self.assertEqual([e["result"] for e in self.reconcile(world2)], ["interrupted"])

    def test_helper_journal_skips_live_helper(self):
        world = World("livehelper")
        cp = world.add_game(900710, "wine", shape="wine")
        key = game_key(710)
        go = os.path.join(world.root, "go")
        proc = self.stopped_apply(world, 900710, key, cp, "-live", "before-save", release=go)
        entries = self.reconcile(world)
        self.assertEqual([(e["game_key"], e["result"]) for e in entries], [(key, "live")])
        self.assertEqual(len(open_begins(world, key)), 1)  # left alone
        self.assertEqual(self.reconcile(world, game_key=key)[0]["result"], "live")
        hlib.touch(go)
        res = proc.finish()
        self.assertEqual(res.reply.get("status"), "changed", res)  # the console writes 'ok' from this reply
        self.assertEqual(self.reconcile(world), [])
        # a helper killed after its write while a reconcile skipped it: the next reconcile recovers it
        proc = self.stopped_apply(world, 900710, key, cp, "-live-2", "after-save")
        self.assertEqual([e["result"] for e in self.reconcile(world)], ["live"])
        proc.kill()
        self.assertEqual([e["result"] for e in self.reconcile(world)], ["recovered"])


if __name__ == "__main__":
    unittest.main()

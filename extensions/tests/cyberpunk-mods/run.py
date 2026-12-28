#!/usr/bin/env python3
"""Runs extensions/cyberpunk-mods with the real mod engine on a made-up game, in the sandbox the console uses.

  run.py [case ...]          all cases side by side, or the named ones
  LCO_AMETHYST_DIR, LCO_MSVC_RUNTIME_DIR   the engine and the C++ runtime (defaults: this computer's copies)

Nothing of the real game is read or written. Every case has its own folder and its own engine."""
import concurrent.futures
import json
import os
import queue
import re
import shutil
import subprocess
import sys
import tempfile
import threading
import time
import zipfile

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
EXT = os.path.join(REPO, "extensions", "cyberpunk-mods")
THIRD = os.path.dirname(REPO) + "/"  # clones beside this one
ENGINE = os.environ.get("LCO_AMETHYST_DIR", THIRD + "amethyst-mod-manager/2.6.6/AppDir")
RUNTIME = os.environ.get("LCO_MSVC_RUNTIME_DIR", THIRD + "framewarp-kit/msvc-runtime-14.52")
ROOT = os.environ.get("LCO_TEST_ROOT", os.path.expanduser("~/.cache/lco-cyberpunk-mods"))

VANILLA = {
    "bin/x64/Cyberpunk2077.exe": "MZ exe", "bin/x64/d3d12.dll": "the player's own file",
    "bin/x64/winmm.dll": "SCSKiller's loader", "bin/x64/scskiller.ini": "x", "REDprelauncher.exe": "MZ launcher",
    "archive/pc/content/basegame_1.archive": "vanilla archive", "archive/pc/ep1/ep1_1.archive": "vanilla ep1",
    "r6/config/inputUserMappings.xml": "<vanilla/>", "r6/cache/final.redscripts": "vanilla scripts",
    "r6/cache/tweakdb.bin": "vanilla tdb", "engine/config/base.ini": "[vanilla]",
}
CET = "bin/x64/plugins/cyber_engine_tweaks"
ZIPS = {
    "look1": {"shared.archive": "one", "readme.txt": "hi"},
    "look2": {"archive/pc/mod/shared.archive": "two", "archive/pc/mod/zz.archive": "z"},
    "look3": {"archive/pc/mod/shared.archive": "three"},
    "cet": {"bin/x64/version.dll": "MZ v", CET + ".asi": "MZ cet", CET + "/scripts/json.lua": "--"},
    "cetmod": {CET + "/mods/Hello/init.lua": "print('hi')"},
    "red4ext": {"bin/x64/winmm.dll": "RED4ext's loader", "red4ext/RED4ext.dll": "MZ r"},
    "mapping": {"r6/config/inputUserMappings.xml": "<modded/>"},
    "graphics": {"bin/x64/d3d12.dll": "MZ other"},
    "redmod": {"mods/Thing/info.json": '{"name": "Thing", "version": "1"}', "mods/Thing/archives/a.archive": "a"},
    "nothing": {"readme.txt": "only words"},
    "patch": {"archive/pc/patch/old.archive": "P", "archive/pc/patch/old.archive.xl": "PX"},
    "main": {"archive/pc/mod/main.archive": "MAIN"},
    "optional": {"archive/pc/mod/opt.archive": "OPT"},
    "newfile": {"r6/config/added.xml": "<mod/>"},
}
REG = ('WINE REGISTRY Version 2\n\n[Software\\\\Wine\\\\AppDefaults\\\\Cyberpunk2077.exe\\\\DllOverrides] 1\n#time=1\n'
       '"winmm"="native,builtin"\n\n[Software\\\\Wine\\\\DllOverrides] 1\n#time=1\n"dxgi"="native"\n\n[Zed] 1\n"a"="b"\n')


def put(path, text):
    os.makedirs(os.path.dirname(path), exist_ok=True)
    with open(path, "w") as f:
        f.write(text)


def replace(path, text):
    """As the game or Steam writes: a new file under the old name."""
    put(path + ".new", text)
    os.replace(path + ".new", path)


def tree(top):
    out = {}
    for d, _, names in os.walk(top):
        for n in names:
            p = os.path.join(d, n)
            with open(p, "rb") as f:
                out[os.path.relpath(p, top)] = f.read()
    return out


class Fail(Exception):
    def __init__(self, code, message):
        super().__init__(message)
        self.code, self.message = code, message


class Case:
    def __init__(self, name):
        os.makedirs(ROOT, exist_ok=True)
        self.top = tempfile.mkdtemp(prefix=name + "-", dir=ROOT)
        self.apps = os.path.join(self.top, "steamapps")
        self.game = os.path.join(self.apps, "common", "Cyberpunk 2077")
        self.mods = self.game + " Mods"
        self.prefix = os.path.join(self.apps, "compatdata", "1091500", "pfx")
        for rel, text in VANILLA.items():
            put(os.path.join(self.game, rel), text)
        put(os.path.join(self.apps, "common", "Other Game", "save.dat"), "theirs")
        put(os.path.join(self.prefix, "user.reg"), REG)
        put(os.path.join(self.prefix, "system.reg"), "WINE REGISTRY Version 2\n")
        put(os.path.join(self.prefix, "drive_c/windows/system32/msvcp140.dll"), "MZ old")
        self.state = {"build": "77", "updating": False, "running": False, "prefix_busy": False}
        self.vanilla = tree(self.game)
        self.p, self.n, self.heard, self.answers = None, 0, [], {}
        self.start()

    def start(self):
        home = os.path.expanduser("~")
        lib = os.path.join(home, ".local/lib/lutris-console")
        data = os.path.join(self.top, "data")
        os.makedirs(data, exist_ok=True)
        common = os.path.join(self.apps, "common")
        a = ["bwrap", "--die-with-parent", "--unshare-all", "--unshare-user", "--disable-userns", "--new-session",
             "--ro-bind", "/usr", "/usr", "--proc", "/proc", "--dev", "/dev", "--size", "67108864", "--tmpfs", "/tmp"]
        for d in ("/bin", "/sbin", "/lib", "/lib64"):
            a += ["--symlink", os.readlink(d), d] if os.path.islink(d) else ["--ro-bind-try", d, d]
        for f in ("/etc/ld.so.cache", "/etc/localtime", "/etc/alternatives", "/etc/ssl/certs", "/etc/ca-certificates",
                  "/etc/pki"):
            if os.path.exists(f):
                a += ["--ro-bind", os.path.realpath(f), f]
        a += ["--size", "16777216", "--tmpfs", home, "--ro-bind", EXT, EXT, "--ro-bind", ENGINE, lib + "/amethyst",
              "--ro-bind", RUNTIME, lib + "/msvc-runtime", "--bind", data, data, "--bind", common, common,
              "--bind", os.path.dirname(self.prefix), os.path.dirname(self.prefix), "--size", "4096",
              "--tmpfs", common + "/Other Game", "--chdir", EXT, "--", "/usr/bin/python3", "main.py"]
        env = {"PATH": "/usr/bin", "HOME": home, "LANG": "C.UTF-8", "LCO_EXT_DATA_DIR": data}
        self.p = subprocess.Popen(a, env=env, stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True,
                                  stderr=open(os.path.join(self.top, "stderr.txt"), "a"))
        threading.Thread(target=self.read, args=(self.p,), daemon=True).start()
        assert self.call("initialize")["protocol"] == "1.3"

    def read(self, p):
        for line in p.stdout:
            m = json.loads(line)
            if m.get("method") == "host.progress":
                self.heard.append((time.monotonic(), m["params"]))
            elif "id" in m:
                self.answers.setdefault(m["id"], queue.Queue()).put(m)

    def ask(self, method, **params):
        self.n += 1
        q = self.answers.setdefault(self.n, queue.Queue())
        self.p.stdin.write(json.dumps({"jsonrpc": "2.0", "id": self.n, "method": method, "params": params}) + "\n")
        self.p.stdin.flush()
        return self.n, q

    @staticmethod
    def wait(q, limit=60):
        m = q.get(timeout=limit)
        if "error" in m:
            raise Fail(m["error"]["code"], m["error"]["message"])
        return m["result"]

    def call(self, method, **params):
        t = time.monotonic()
        try:
            return self.wait(self.ask(method, **params)[1])
        finally:
            if os.environ.get("TIMES") and time.monotonic() - t > 0.5:
                print("   %5.1f s  %s %s %s" % (time.monotonic() - t, method, params.get("act", ""),
                                                params.get("id") or params.get("name")), flush=True)

    def files(self):
        return dict(self.state, dir=self.game, prefix=self.prefix, mods_dir=self.mods)

    def ref(self):
        return {"key": "steam:1091500", "name": "Cyberpunk 2077", "ids": {"steam_appid": "1091500"}}

    def act(self, act, id="", **more):
        return self.call("mods.act", game=self.ref(), files=self.files(), act=act, id=id, **more)

    def zip(self, which, name=None):
        path = os.path.join(self.mods, "Downloads", (name or which) + ".zip")
        os.makedirs(os.path.dirname(path), exist_ok=True)
        with zipfile.ZipFile(path, "w") as z:
            for k, v in ZIPS[which].items():
                z.writestr(k, v)
        return path

    def install(self, which, name=None, mod_id=0, version="1.0", file_id=5):
        return self.call("mods.install", game=self.ref(), files=self.files(), path=self.zip(which), name=name or which,
                         version=version, nexus={"mod_id": mod_id, "file_id": file_id})

    def list(self):
        return self.call("mods.list", game=self.ref(), files=self.files())

    def ids(self):
        return [r["id"] for r in self.list()["rows"]]

    def text(self, rel):
        try:
            with open(os.path.join(self.game, rel)) as f:
                return f.read()
        except OSError:
            return None

    def refused(self, fn, *words):
        try:
            r = fn()
        except Fail as e:
            for w in words:
                assert w in e.message, (w, e.message)
            return e.message
        raise AssertionError("was not refused: %r" % (r,))

    def clean(self, but=()):
        """The game's folder is as Steam made it."""
        now = tree(self.game)
        diff = {k for k in set(now) | set(self.vanilla) if now.get(k) != self.vanilla.get(k)} - set(but)
        assert not diff, sorted(diff)

    def reg(self):
        """Without the time stamps: the engine renews the one of the section it writes to."""
        with open(os.path.join(self.prefix, "user.reg")) as f:
            return plain_reg(f.read())

    def stop(self):
        self.p.stdin.close()
        self.p.wait(20)


def plain_reg(text):
    return re.sub(r"(?m)^(\[.*\]) \d+$", r"\1", re.sub(r"(?m)^#time=.*\n", "", text))


def whole_life(c):
    s = c.call("mods.summary", game=c.ref())
    assert s["state"] == "none", s
    s = c.call("mods.summary", game=dict(c.ref(), dir=c.game))
    assert s["state"] == "ready", s
    assert c.list()["rows"] == [] and c.list()["can_change"]
    t = time.monotonic()
    r = c.install("look1", "First Look", mod_id=11, version="1.2")
    print("   first mod %.1f s" % (time.monotonic() - t))
    assert "First Look" in r["toast"], r
    assert c.text("archive/pc/mod/shared.archive") == "one"
    c.install("look2", "Second Look", mod_id=12)
    c.install("cet", "Tweaks", mod_id=107)
    c.install("cetmod", "Hello")
    rows = c.list()["rows"]
    assert [r["id"] for r in rows] == ["Second Look", "First Look", "Hello", "Tweaks", "Windows runtime files"], rows
    assert [r["order"] for r in rows] == [1, 2, 0, 0, 0] and [r["movable"] for r in rows] == [True, True] + [False] * 3
    assert rows[1]["version"] == "1.2" and rows[2]["note"] == "", rows
    assert c.text("archive/pc/mod/shared.archive") == "two"
    assert os.path.exists(c.game + "/bin/x64/msvcp140.dll")
    t = time.monotonic()
    c.act("down", "Second Look")
    print("   one move %.1f s" % (time.monotonic() - t))
    assert c.ids()[:2] == ["First Look", "Second Look"] and c.text("archive/pc/mod/shared.archive") == "one"
    c.act("move", "Second Look", to=1)
    assert c.ids()[:2] == ["Second Look", "First Look"] and c.text("archive/pc/mod/shared.archive") == "two"
    c.act("up", "Second Look")  # already first
    c.act("disable", "Second Look")
    assert c.text("archive/pc/mod/shared.archive") == "one" and c.text("archive/pc/mod/zz.archive") is None
    c.act("disable", "Tweaks")
    rows = {r["id"]: r for r in c.list()["rows"]}
    assert "Cyber Engine Tweaks" in rows["Hello"]["note"], rows["Hello"]
    c.act("enable", "Tweaks")
    s = c.call("mods.summary", game=dict(c.ref(), dir=c.game))
    assert (s["state"], s["count"], s["detail"]) == ("count", 5, "4 on"), s
    c.refused(lambda: c.act("move", "Hello", to=1), "order does not matter")
    c.refused(lambda: c.act("enable", "Nobody"), "not here")
    for m in c.ids():
        c.act("remove", m)
    assert c.ids() == [] and os.listdir(c.mods + "/Downloads") == []
    c.clean()
    assert c.reg() == plain_reg(REG), c.reg()


def the_same_file_twice(c):
    """Two mods with one file: the order alone decides, also right after the second one was added."""
    at = "archive/pc/mod/shared.archive"
    c.install("look3", "One")
    assert c.text(at) == "three"
    c.install("look2", "Two")
    assert c.ids() == ["Two", "One"] and c.text(at) == "two"
    c.act("down", "Two")
    assert c.ids() == ["One", "Two"] and c.text(at) == "three"
    c.act("disable", "One")
    assert c.text(at) == "two"
    c.act("remove", "Two")
    assert c.text(at) is None
    c.act("enable", "One")
    assert c.text(at) == "three"
    c.act("remove", "One")
    left = [n for _, _, names in os.walk(c.mods + "/overwrite") for n in names]
    assert left == [], left
    c.clean()


def files_written_in_play(c):
    c.install("cet", "Tweaks")
    c.install("cetmod", "Hello")
    put(c.game + "/" + CET + "/bindings.json", "my keys")
    put(c.game + "/" + CET + "/mods/Hello/db.sqlite3", "my data")
    put(c.game + "/r6/cache/modded/final.redscripts", "compiled")
    put(c.game + "/bin/x64/crash.txt", "the game's own")
    replace(c.game + "/bin/x64/scskiller.ini", "new settings")
    c.install("look1", "Look")
    assert c.text(CET + "/bindings.json") == "my keys" and c.text(CET + "/mods/Hello/db.sqlite3") == "my data"
    assert c.text("bin/x64/crash.txt") == "the game's own" and c.text("bin/x64/scskiller.ini") == "new settings"
    assert c.text("r6/cache/modded/final.redscripts") is None
    # changed again, then kept through off and on
    replace(c.game + "/" + CET + "/bindings.json", "newer keys")
    c.act("disable", "Look")
    assert c.text(CET + "/bindings.json") == "newer keys", c.text(CET + "/bindings.json")
    for m in c.ids():
        c.act("remove", m)
    c.clean(but=["bin/x64/crash.txt", "bin/x64/scskiller.ini"])


def loader_clash(c):
    c.install("red4ext", "RED4ext")
    row = [r for r in c.list()["rows"] if r["id"] == "RED4ext"][0]
    assert "SCSKiller" in row["note"], row
    assert c.text("bin/x64/winmm.dll") == "RED4ext's loader"
    c.install("mapping", "Mapping")
    assert c.text("r6/config/inputUserMappings.xml") == "<modded/>"
    c.act("disable", "RED4ext")
    assert c.text("bin/x64/winmm.dll") == "SCSKiller's loader"
    c.act("disable", "Mapping")
    c.act("disable", "Windows runtime files")
    c.clean()
    assert c.reg() == plain_reg(REG), c.reg()


def refusals(c):
    c.install("look1", "Look")
    for key, word in (("running", "Close the game"), ("updating", "updating"), ("prefix_busy", "still closing")):
        c.state[key] = True
        c.refused(lambda: c.act("disable", "Look"), word)
        c.refused(lambda: c.install("look2", "Two"), word)
        l = c.list()
        assert not l["can_change"] and word in l["notice"] and len(l["rows"]) == 1, l
        c.state[key] = False
    c.refused(lambda: c.install("graphics"), "graphics files")
    c.refused(lambda: c.install("redmod"), "REDmod")
    c.refused(lambda: c.install("nothing"), "nothing in it")
    bad = c.mods + "/Downloads/broken.zip"
    with open(bad, "wb") as f:
        f.write(b"PK\x03\x04 cut off")
    ask = dict(game=c.ref(), files=c.files(), name="Broken", version="", nexus={})
    print("   says:", c.refused(lambda: c.call("mods.install", path=bad, **ask), "could not be unpacked"))
    c.refused(lambda: c.call("mods.install", path="/etc/localtime", **ask), "gone")
    c.refused(lambda: c.call("mods.install", path=c.mods + "/Downloads/../../x.zip", **ask), "gone")
    assert c.ids() == ["Look"] and c.text("archive/pc/mod/shared.archive") == "one"
    # a left-over of hand-made mods blocks nothing that is not ours to delete
    c.act("disable", "Look")
    put(c.game + "/r6/cache/modded/final.redscripts", "by hand")
    c.refused(lambda: c.act("enable", "Look"), "r6/cache/modded")
    assert c.text("r6/cache/modded/final.redscripts") == "by hand"
    c.clean(but=["r6/cache/modded/final.redscripts"])


def the_game_was_updated(c):
    c.install("look1", "Look")
    c.install("mapping", "Mapping")
    assert c.list()["notice"] == "", c.list()["notice"]
    new = {"bin/x64/Cyberpunk2077.exe": "MZ exe 2", "r6/config/inputUserMappings.xml": "<vanilla2/>",
           "archive/pc/content/basegame_2.archive": "new archive"}
    for rel, text in new.items():
        replace(os.path.join(c.game, rel), text)
        c.vanilla[rel] = text.encode()
    c.state["build"] = "78"
    assert "was updated" in c.list()["notice"]
    c.act("apply")
    assert c.list()["notice"] == "" and c.text("r6/config/inputUserMappings.xml") == "<modded/>"
    for m in c.ids():
        c.act("remove", m)
    c.clean()


def names_and_versions(c):
    c.install("look1", "A/B: the look?", mod_id=9, version="1.0")
    assert c.ids() == ["A B the look"], c.ids()
    c.act("disable", "A B the look")
    c.install("look3", "A/B: the look?", mod_id=9, version="2.0")  # the same mod again: replaced, stays off
    rows = c.list()["rows"]
    assert len(rows) == 1 and rows[0]["version"] == "2.0" and not rows[0]["on"], rows
    c.install("look2", "A/B: the look?", mod_id=10)  # another mod with the same name
    assert sorted(c.ids()) == ["A B the look", "A B the look (2)"], c.ids()
    c.act("remove", "A B the look")
    c.act("remove", "A B the look (2)")
    c.clean()


def two_files_of_one_mod(c):
    c.install("main", "Big mod", mod_id=9, file_id=1)
    assert c.list()["rows"][0]["note"] == "", c.list()
    c.install("optional", "Big mod", mod_id=9, file_id=2)
    assert sorted(c.ids()) == ["Big mod", "Big mod (2)"], c.ids()

    def both():
        return c.text("archive/pc/mod/main.archive") == "MAIN" and c.text("archive/pc/mod/opt.archive") == "OPT"
    assert both() and all("Another file of this mod" in r["note"] for r in c.list()["rows"]), c.list()
    # a file that is no good leaves the good ones alone, also when it says it is the same file
    for which, word in (("nothing", "was not added"), ("redmod", "REDmod"), ("graphics", "graphics files")):
        for file_id in (3, 1):
            c.refused(lambda: c.install(which, "Big mod", mod_id=9, file_id=file_id), word)
            assert sorted(c.ids()) == ["Big mod", "Big mod (2)"] and both(), (which, file_id, c.ids())
    c.act("disable", "Big mod (2)")
    assert not any(r["note"] for r in c.list()["rows"]), c.list()
    c.act("remove", "Big mod")
    c.act("remove", "Big mod (2)")
    c.clean()


def the_order_the_game_reads(c):
    def order():
        return (c.text("archive/pc/mod/modlist.txt") or "").split()
    c.install("main", "Main")
    c.install("optional", "Optional")
    assert c.ids() == ["Optional", "Main"] and order() == ["opt.archive", "main.archive"], order()
    c.act("down", "Optional")
    assert c.ids() == ["Main", "Optional"] and order() == ["main.archive", "opt.archive"], order()
    for m in c.ids():
        c.act("remove", m)
    c.clean()


def the_old_patch_folder(c):
    c.install("patch", "Old")
    assert c.text("archive/pc/mod/old.archive") == "P" and c.text("archive/pc/patch/old.archive") is None
    c.install("look1", "Loose")
    c.act("disable", "Old")
    assert c.text("archive/pc/mod/old.archive") is None and c.text("archive/pc/mod/shared.archive") == "one"
    c.act("enable", "Old")
    assert c.text("archive/pc/mod/old.archive") == "P"
    c.act("remove", "Old")
    c.act("remove", "Loose")
    c.clean()
    left = tree(os.path.join(c.mods, "overwrite"))
    assert not left, left


def steam_checked_the_files(c):
    c.install("mapping", "Mapping")
    replace(os.path.join(c.game, "r6/config/inputUserMappings.xml"), VANILLA["r6/config/inputUserMappings.xml"])
    c.act("apply")
    assert c.text("r6/config/inputUserMappings.xml") == "<modded/>"
    c.act("remove", "Mapping")
    c.clean()


def an_update_brings_a_mods_file(c):
    c.install("newfile", "New")
    assert c.text("r6/config/added.xml") == "<mod/>"
    replace(os.path.join(c.game, "r6/config/added.xml"), "<game/>")
    c.vanilla["r6/config/added.xml"] = b"<game/>"
    c.state["build"] = "78"
    c.act("disable", "New")
    assert c.text("r6/config/added.xml") == "<game/>", c.text("r6/config/added.xml")
    c.act("enable", "New")
    assert c.text("r6/config/added.xml") == "<mod/>", c.text("r6/config/added.xml")
    c.act("remove", "New")
    c.clean()


def stopped_in_the_middle(c):
    c.install("look1", "Look")
    # the whole program is killed while mods go in; the next change cleans up
    for wait in (0.3, 0.9, 1.4):
        c.ask("mods.act", game=c.ref(), files=c.files(), act="disable" if c.list()["rows"][0]["on"] else "enable",
              id="Look")
        time.sleep(wait)
        c.p.kill()
        c.p.wait(10)
        c.start()
        with open(os.path.join(c.mods, ".foyer", "mods.json")) as f:
            kept = json.load(f)
        if kept.get("busy") and c.list()["rows"][0]["on"]:
            assert c.list()["notice"], (kept, c.list())
        c.act("apply")
        l = c.list()
        assert l["notice"] == "" and (c.text("archive/pc/mod/shared.archive") == "one") == l["rows"][0]["on"], l
    c.act("remove", "Look")
    c.clean()
    assert c.reg() == plain_reg(REG), c.reg()


def cancel_and_progress(c):
    big = os.path.join(c.mods, "Downloads", "big.zip")
    os.makedirs(os.path.dirname(big), exist_ok=True)
    with zipfile.ZipFile(big, "w", zipfile.ZIP_DEFLATED, compresslevel=1) as z:
        for i in range(400):
            z.writestr("archive/pc/mod/big%03d.archive" % i, os.urandom(1 << 20))
    id, q = c.ask("mods.install", game=c.ref(), files=c.files(), path=big, name="Big", version="", nexus={})
    t = time.monotonic()
    while not any("Unpacking" in p["text"] for _, p in c.heard):
        assert time.monotonic() - t < 20
        time.sleep(0.02)
    # the list still answers at once while the engine works
    t = time.monotonic()
    c.list()
    assert time.monotonic() - t < 0.5
    c.p.stdin.write(json.dumps({"jsonrpc": "2.0", "method": "$/cancel", "params": {"id": id}}) + "\n")
    c.p.stdin.flush()
    try:
        c.wait(q)
        raise AssertionError("was not stopped")
    except Fail as e:
        assert e.code == -32800, e
    assert c.ids() == [], c.ids()
    c.clean()
    c.call("mods.install", game=c.ref(), files=c.files(), path=big, name="Big", version="", nexus={})
    ps = [p for _, p in c.heard]
    assert ps[-1]["done"] and max(p["fraction"] for p in ps) <= 1.0
    assert len({round(p["fraction"], 2) for p in ps}) > 4, [p["fraction"] for p in ps]
    times = [t for t, _ in c.heard]
    assert max((b - a for a, b in zip(times, times[1:])), default=0) < 15
    assert len(c.ids()) == 1


CASES = [whole_life, the_same_file_twice, files_written_in_play, loader_clash, refusals, the_game_was_updated,
         names_and_versions, two_files_of_one_mod, the_order_the_game_reads, the_old_patch_folder,
         steam_checked_the_files, an_update_brings_a_mods_file, stopped_in_the_middle, cancel_and_progress]


def run(fn):
    c, t = None, time.monotonic()
    try:
        c = Case(fn.__name__)
        fn(c)
        assert tree(os.path.join(c.apps, "common", "Other Game")) == {"save.dat": b"theirs"}
        c.stop()
        if not os.environ.get("KEEP"):
            shutil.rmtree(c.top)
        return True, "ok      %-24s %5.1f s" % (fn.__name__, time.monotonic() - t)
    except Exception as e:
        import traceback
        where = traceback.extract_tb(e.__traceback__)
        line = next((f for f in reversed(where) if f.name == fn.__name__), where[-1])
        err = ""
        if c:
            if c.p.poll() is None:
                c.p.kill()
            with open(os.path.join(c.top, "stderr.txt")) as f:
                err = f.read()[-1200:]
        return False, "FAILED  %s line %d: %s: %s\n   folder %s\n%s" % (
            fn.__name__, line.lineno, type(e).__name__, str(e)[:900], c and c.top, err)


def main():
    if not os.path.exists(ENGINE + "/AppRun"):
        sys.exit("no mod engine at " + ENGINE)
    todo = [f for f in CASES if not sys.argv[1:] or f.__name__ in sys.argv[1:]]
    good = 0
    with concurrent.futures.ThreadPoolExecutor(4) as pool:
        for ok, text in pool.map(run, todo):
            print(text, flush=True)
            good += ok
    print("%d of %d passed" % (good, len(todo)))
    sys.exit(good != len(todo))


if __name__ == "__main__":
    main()

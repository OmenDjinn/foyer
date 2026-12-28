"""The changes. Every one goes the same way: take the mods out of the game, put back what the game itself wrote, make the
change on the shelf, put the mods in again. So the game's folder is either clean or holds exactly the mods that are on."""
import filecmp
import os
import re
import shutil
import time
import zipfile

from engine import Cancelled, Engine, EngineError
from shelf import RUNTIME, Shelf, listdir, placed, safe_name

GAME = "cyberpunk_2077"
WHERE = {"game": GAME, "profile": "default"}
LIB = os.path.expanduser("~/.local/lib/lutris-console")
# files the mods write while the game runs: they stay with the mods, so settings such as Cyber Engine Tweaks' own live
# through every change
MOD_TREES = ("bin/x64/plugins/", "red4ext/", "archive/pc/mod/", "mods/", "r6/scripts/", "r6/tweaks/", "r6/input/",
             "r6/storages/", "r6/logs/", "engine/config/platform/pc/")
RUNTIME_DLLS = ("concrt140.dll", "msvcp140.dll", "msvcp140_1.dll", "msvcp140_2.dll", "msvcp140_atomic_wait.dll",
                "msvcp140_codecvt_ids.dll", "vcruntime140.dll", "vcruntime140_1.dll")
OVERRIDES = ("version", "winmm")
# the loader file that RED4ext and SCSKiller both bring
WINMM = "bin/x64/winmm.dll"


class Refused(Exception):
    """A sentence for the user."""


class NotNow(Refused):
    """The same thing may work later: the console keeps a downloaded file and tries again."""


class Work:
    def __init__(self, tell):
        self.tell = tell  # tell(fraction, text)
        self.engine = None
        self.engine_for = None

    # -- the engine ---------------------------------------------------------------------------------------------------

    def close(self):
        if self.engine:
            self.engine.close()
        self.engine, self.engine_for = None, None

    def start(self, f, shelf):
        paths = (f["dir"], f["mods_dir"], f["prefix"])
        if self.engine and self.engine_for == paths and self.engine.alive():
            return self.engine
        self.close()
        app = os.path.join(LIB, "amethyst", "AppRun")
        if not os.path.exists(app):
            raise NotNow("The mod engine (Amethyst Mod Manager) is not installed.")
        home = os.path.join(shelf.own, "engine")
        shutil.rmtree(os.path.join(home, "tmp"), ignore_errors=True)
        e = Engine(app, home, os.path.join(shelf.own, "engine.log"))
        self.engine, self.engine_for = e, paths
        notes = shelf.notes()
        if notes.get("paths") != list(paths):
            self.tell(0.02, "Setting up the mod engine")
            where = {"game": GAME, "game_path": f["dir"], "staging_path": f["mods_dir"], "prefix_path": f["prefix"],
                     "deploy_mode": "hardlink"}
            # the engine takes a folder that already holds something (our notes, the downloads) only with these in it
            for d in ("mods", "profiles"):
                os.makedirs(os.path.join(f["mods_dir"], d), exist_ok=True)
            if notes.get("paths"):
                plan = e.call("games.reconfigure.plan", **where)["plan"]
                e.job("games.reconfigure.start", revision=plan["revision"], confirm=True, **where)
            else:
                e.job("games.configure.start", **where)
            for key, value in (("manage_archive_load_order", True), ("auto_deploy", False)):
                have = option(e.call("games.options.get", **WHERE), key)
                if have is not None and have != value:
                    e.job("games.options.set.start", key=key, value=value, expected_value=have, **WHERE)
            notes["paths"] = list(paths)
            shelf.save(notes)
        return e

    # -- in and out ---------------------------------------------------------------------------------------------------

    @staticmethod
    def busy(shelf, yes):
        """Noted around every change: when it is cut off in the middle, the list says so."""
        notes = shelf.notes()
        if bool(notes.get("busy")) != yes:
            notes["busy"] = yes
            shelf.save(notes)

    def take_out(self, e, f, shelf):
        notes = shelf.notes()
        if not notes.get("in"):
            return
        self.tell(0.1, "Taking the mods out of the game")
        updated = bool(notes.get("build")) and notes["build"] != f["build"]
        keep_changed(shelf, f["dir"], updated)
        e.job("restore.start", **WHERE)
        put_back(shelf, f["dir"], updated)
        notes["in"] = False
        shelf.save(notes)

    def put_in(self, e, f, shelf):
        notes = shelf.notes()
        if not any(on for _, on in shelf.order()):
            clean_registry(f["prefix"], notes.pop("overrides", []))
            notes.pop("build", None)
            shelf.save(notes)
            return
        left = os.path.join(f["dir"], "r6", "cache", "modded")
        if os.path.lexists(left) and (not os.path.isdir(left) or os.listdir(left)):
            raise Refused("The game folder still has r6/cache/modded from mods that were put in by hand. Move that "
                          "folder away, then try again.")
        self.tell(0.6, "Putting the mods into the game")
        before = overrides(f["prefix"])
        # noted first: a cut in the middle must be cleaned up by the next change
        notes["in"], notes["build"] = True, f["build"]
        shelf.save(notes)
        try:
            e.job("deploy.start", on_event=self.moves(0.6, 0.95), **WHERE)
        except (EngineError, Cancelled):
            self.take_out(e, f, shelf)
            raise
        finally:
            mine = set(notes.get("overrides", [])) | {k for k in overrides(f["prefix"]) if k not in before}
            notes = shelf.notes()
            notes["overrides"] = sorted(mine)
            shelf.save(notes)

    def moves(self, lo, hi):
        """Turns the engine's own progress into the bar between `lo` and `hi`."""
        best = [lo]

        def on_event(ev):
            d = ev.get("data") if isinstance(ev.get("data"), dict) else ev
            done, total = d.get("done"), d.get("total")
            if ev.get("type") == "progress" and isinstance(done, (int, float)) and isinstance(total, (int, float)):
                if total > 0:
                    best[0] = max(best[0], lo + (hi - lo) * min(1.0, done / total))
            self.tell(best[0], None)
        return on_event

    def change(self, f, shelf, fn):
        """Out, change, in. The mods go in again also when the change failed."""
        guard(f)
        e = self.start(f, shelf)
        self.busy(shelf, True)
        self.take_out(e, f, shelf)
        try:
            return fn(e)
        finally:
            self.put_in(e, f, shelf)
            self.busy(shelf, False)

    # -- what the page asks for ---------------------------------------------------------------------------------------

    def act(self, f, act, mod, to, cancelled):
        shelf = Shelf(f["mods_dir"])
        order = shelf.order()
        on = dict(order)
        if act == "apply":
            self.change(f, shelf, lambda e: None)
            return "The mods are in the game" if any(on.values()) else "No mod is on"
        if mod not in on:
            raise Refused("That mod is not here anymore.")
        if act in ("enable", "disable"):
            want = act == "enable"
            if on[mod] == want:
                return ""
            self.change(f, shelf, lambda e: e.job("mods.set_enabled.start", changes=[{"name": mod, "enabled": want}],
                                                  **WHERE))
            return ""
        if act == "remove":
            self.change(f, shelf, lambda e: e.job("mods.remove.start", mods=[mod], confirm=True, **WHERE))
            notes = shelf.notes()
            file = (notes["mods"].pop(mod, None) or {}).get("file")
            shelf.save(notes)
            if file and os.path.basename(file) == file:
                drop(os.path.join(f["mods_dir"], "Downloads", file))
            return "%s is deleted" % mod
        # the places are counted among the mods whose order counts
        ranked = [n for n, _ in order if shelf.inside(n)["archives"]]
        if mod not in ranked:
            raise Refused("The order does not matter for this mod.")
        at = ranked.index(mod)
        place = {"up": at - 1, "down": at + 1}.get(act, (to or 1) - 1)
        place = max(0, min(len(ranked) - 1, place))
        if place == at:
            return ""
        side = "before" if place < at else "after"
        self.change(f, shelf, lambda e: e.job("mods.move.start", mods=[mod], position={side: ranked[place]}, **WHERE))
        return ""

    def install(self, f, path, name, version, nexus, cancelled):
        shelf = Shelf(f["mods_dir"])
        guard(f)
        downloads = os.path.join(f["mods_dir"], "Downloads")
        if os.path.dirname(os.path.realpath(path)) != os.path.realpath(downloads) or not os.path.isfile(path):
            raise Refused("The downloaded file is gone.")
        need = os.path.getsize(path) * 4
        if shutil.disk_usage(f["mods_dir"]).free < need:
            raise NotNow("There is not enough room on the game's disk to unpack this mod.")
        e = self.start(f, shelf)
        name = safe_name(name)
        notes = shelf.notes()
        have = dict(shelf.order())
        ident, file = int(nexus.get("mod_id") or 0), int(nexus.get("file_id") or 0)

        def same(own):
            return ident and file and (own.get("mod_id"), own.get("file_id")) == (ident, file)
        # only the very same file takes the place of the one that is here. Another file of the same page is a mod of its own:
        # it may be an extra that the first one needs, and a bad one must not take the good one with it
        base, n = name, 1
        while name in have and not same(notes["mods"].get(name) or {}):
            n += 1
            name = "%s (%d)" % (base, n)
        old, names = name in have, None
        self.busy(shelf, True)
        if old:
            # looked at under another name first: a file that is refused must not have replaced the good one already
            n = 1
            while "%s (new %d)" % (name, n) in have:
                n += 1
            tried = self.unpack(e, shelf, path, "%s (new %d)" % (name, n), False, cancelled, name)
            e.job("mods.remove.start", mods=tried, confirm=True, **WHERE)
            self.take_out(e, f, shelf)
        try:
            names = self.unpack(e, shelf, path, name, old, cancelled)
            for one in names:
                notes = shelf.notes()
                notes["mods"][one] = {"version": version, "mod_id": ident, "file_id": file,
                                      "file": os.path.basename(path), "added": int(time.time())}
                shelf.save(notes)
            self.runtime(e, f, shelf, names)
            self.take_out(e, f, shelf)
        finally:
            try:
                if not shelf.notes().get("in"):
                    self.put_in(e, f, shelf)
            except EngineError as x:
                if not names:
                    raise
                # not to be sent again: it is on the list
                raise Refused("%s is added, but the mods could not be put into the game: %s" % (name, plain(x.message)))
            self.busy(shelf, False)
        return "%s is in the game" % name if len(names) == 1 else "%d mods are in the game" % len(names)

    def unpack(self, e, shelf, path, name, old, cancelled, called=None):
        """The names of the mods that came out. `called` is the name to use in words to the user."""
        called = called or name
        self.tell(0.1, "Unpacking %s" % called)
        ask = dict(archive_path=path, name=name, if_exists="replace" if old else "fail", **WHERE)
        go = dict(on_event=self.moves(0.1, 0.55), cancelled=cancelled)
        before = {n for n, _ in shelf.order()}
        try:
            try:
                r = e.job("downloads.install.start", installer_policy="defaults", **go, **ask)
            except EngineError as x:
                if x.code != "installer_unsupported":
                    raise
                r = e.job("downloads.install.start", installer_policy="verbatim", **go, **ask)
        except EngineError as x:
            if x.code == "installer_layout_required":
                raise Refused("%s was not added: nothing in it goes into the game's folders." % called)
            if x.code == "installer_dependencies_missing":
                raise Refused("%s needs another mod first. Its page on Nexus Mods says which." % called)
            raise Refused("%s could not be unpacked: %s" % (called, plain(x.message)))
        names = [m["name"] for m in r.get("mods") or [] if m.get("name")] or [(r.get("mod") or {}).get("name") or name]
        for one in names:
            x, why = shelf.inside(one), ""
            if x["graphics"]:
                why = "it replaces the graphics files that DLSS and shaders depend on"
            elif x["redmod"]:
                why = "it is a REDmod, and those are not supported yet"
            elif not x["fits"]:
                why = "nothing in it goes into the game's folders"
            if why:
                gone = [n for n in names if n not in before]
                if gone:
                    e.job("mods.remove.start", mods=gone, confirm=True, **WHERE)
                notes = shelf.notes()
                for g in gone:
                    notes["mods"].pop(g, None)
                shelf.save(notes)
                raise Refused("%s was not added: %s." % (called if one == name else one, why))
        return names

    def runtime(self, e, f, shelf, names):
        """Script loaders need a newer C++ runtime than the one the game put in its Windows folder."""
        src = os.path.join(LIB, "msvc-runtime")
        if RUNTIME in dict(shelf.order()) or not all(os.path.isfile(os.path.join(src, d)) for d in RUNTIME_DLLS):
            return
        if not any(p.endswith((".dll", ".asi")) for n in names for p in shelf.inside(n)["paths"]):
            return
        have = os.path.join(f["prefix"], "drive_c", "windows", "system32", "msvcp140.dll")
        if dll_version(have) >= dll_version(os.path.join(src, "msvcp140.dll")):
            return
        z = os.path.join(shelf.own, "engine", "tmp", "runtime.zip")
        os.makedirs(os.path.dirname(z), exist_ok=True)
        with zipfile.ZipFile(z, "w", zipfile.ZIP_DEFLATED) as out:
            for d in RUNTIME_DLLS:
                out.write(os.path.join(src, d), "bin/x64/" + d)
        e.job("downloads.install.start", archive_path=z, name=RUNTIME, if_exists="fail", installer_policy="defaults",
              **WHERE)
        drop(z)


def guard(f):
    if f["running"]:
        raise NotNow("Close the game first. Mods can only change while it is closed.")
    if f["updating"]:
        raise NotNow("Steam is updating the game. Try again when it is done.")
    if not f["prefix"]:
        raise NotNow("Start the game once without mods, so Steam sets it up. Then add mods.")
    if f["prefix_busy"]:
        raise NotNow("A part of the game is still closing. Try again in a moment.")


def option(answer, key):
    """The present value of an option, wherever the engine lists it."""
    todo = [answer]
    while todo:
        x = todo.pop()
        if isinstance(x, dict):
            if x.get("key") == key and "value" in x:
                return x["value"]
            if isinstance(x.get(key), dict) and "value" in x[key]:
                return x[key]["value"]
            if isinstance(x.get(key), bool):
                return x[key]
            todo.extend(x.values())
        elif isinstance(x, list):
            todo.extend(x)
    return None


def keep_changed(shelf, game, updated):
    """Before the mods come out: the engine deletes every file it put in, also one that was written anew since then. Those
    are kept here: settings a mod or the game saved go to `overwrite` and win from now on; a file that a game update or
    SCSKiller put in a mod's place waits in `aside` until the mods are out."""
    try:
        with open(os.path.join(shelf.root, "filemap_deployed.txt"), encoding="utf-8", errors="surrogateescape") as f:
            put = [line for line in f.read().splitlines() if line]
    except OSError:
        return
    # every mod's own one, not just the first: a mod that was added just now, with the same file, is not in the game yet
    source, shelved = {}, set()
    for top in [shelf.overwrite] + [os.path.join(shelf.mods, name) for name, _ in shelf.order()]:
        for folder, _, names in os.walk(top):
            for n in names:
                p = os.path.join(folder, n)
                st = os.lstat(p)
                shelved.add((st.st_dev, st.st_ino))
                source.setdefault(placed(os.path.relpath(p, top).lower()), []).append(p)
    for rel in put:
        now, own = os.path.join(game, rel), source.get(rel.lower(), [])
        if not inside(game, now) or not os.path.isfile(now) or os.path.islink(now):
            continue
        # put in as a second name of the same file: written in place, both changed already
        st = os.stat(now)
        if (st.st_dev, st.st_ino) in shelved or any(filecmp.cmp(now, p, shallow=False) for p in own):
            continue
        back = os.path.join(shelf.root, "filemap_backup", rel)
        had = os.path.isfile(back)
        # Steam's check of the game's files put the game's own one back, and so does the engine now. Kept as a changed one it
        # would win over the mod for good
        if had and filecmp.cmp(now, back, shallow=False):
            continue
        # after an update a file outside the mods' folders is the game's, also one it did not have before
        if rel.lower() == WINMM or (updated and (had or not rel.lower().startswith(MOD_TREES))):
            dst = os.path.join(shelf.aside, rel)
        elif own and inside(shelf.overwrite, own[0]):
            dst = own[0]
        else:
            dst = os.path.join(shelf.overwrite, rel)
        os.makedirs(os.path.dirname(dst), exist_ok=True)
        tmp = dst + ".foyer-new"
        drop(tmp)
        # a second name and not a move: a cut in the middle leaves the game as it is
        try:
            os.link(now, tmp)
        except OSError:
            shutil.copy2(now, tmp)
        os.replace(tmp, dst)


def inside(top, path):
    return os.path.normpath(path).startswith(os.path.normpath(top) + os.sep)


def put_back(shelf, game, updated):
    """After the mods came out, the engine keeps every file that appeared meanwhile in `overwrite`. What a mod wrote stays
    there and goes in again with the mods; what the game, Steam or another program wrote belongs in the game's folder."""
    provided = {p for name, _ in shelf.order() for p in shelf.inside(name)["paths"]}
    for folder, _, names in os.walk(shelf.overwrite, topdown=False):
        for n in names:
            src = os.path.join(folder, n)
            rel = os.path.relpath(src, shelf.overwrite)
            low = rel.replace(os.sep, "/").lower()
            if low.startswith(".mm_") or low.startswith(MOD_TREES):
                continue
            if low.startswith("r6/cache/modded/"):
                drop(src)  # made from the mods' scripts at every start; left here it would stop the next deploy
                continue
            there = os.path.lexists(os.path.join(game, rel))
            if low in provided and low != WINMM and not (updated and there):
                continue  # a mod's own file, changed while playing
            # newer than what is there: the engine put back its copy from before the mods
            dst = os.path.join(game, rel)
            os.makedirs(os.path.dirname(dst), exist_ok=True)
            os.replace(src, dst)
        if folder != shelf.overwrite and not listdir(folder):
            os.rmdir(folder)
    for folder, _, names in os.walk(shelf.aside, topdown=False):
        for n in names:
            src = os.path.join(folder, n)
            dst = os.path.join(game, os.path.relpath(src, shelf.aside))
            os.makedirs(os.path.dirname(dst), exist_ok=True)
            os.replace(src, dst)
        os.rmdir(folder)


def drop(path):
    try:
        os.unlink(path)
    except OSError:
        pass


HEAD = b"[Software\\\\Wine\\\\DllOverrides]"


def section(raw):
    """(start, end) of the global DLL overrides in user.reg's bytes, or None."""
    at = raw.find(b"\n" + HEAD)
    if at < 0:
        return None
    start = raw.index(b"\n", at + 1) + 1
    end = raw.find(b"\n[", start - 1)
    return start, len(raw) if end < 0 else end + 1


def overrides(prefix):
    try:
        with open(os.path.join(prefix, "user.reg"), "rb") as f:
            raw = f.read()
    except OSError:
        return []
    s = section(raw)
    if not s:
        return []
    return [k for k in OVERRIDES if re.search(rb'(?im)^"' + k.encode() + rb'"=', raw[s[0]:s[1]])]


def clean_registry(prefix, mine):
    """Takes the DLL overrides out again that came with the mods, and only those."""
    path = os.path.join(prefix, "user.reg")
    try:
        with open(path, "rb") as f:
            raw = f.read()
    except OSError:
        return
    s = section(raw)
    if not s or not mine:
        return
    part = raw[s[0]:s[1]]
    for k in mine:
        part = re.sub(rb'(?im)^"' + re.escape(k.encode()) + rb'"="native,builtin"\r?\n', b"", part)
    new = raw[:s[0]] + part + raw[s[1]:]
    if new == raw:
        return
    tmp = path + ".foyer"
    with open(tmp, "wb") as f:
        f.write(new)
        f.flush()
        os.fsync(f.fileno())
    shutil.copymode(path, tmp)
    os.replace(tmp, path)


def dll_version(path):
    """The four numbers of a Windows file, (0,) when it is not there or is Wine's own."""
    try:
        with open(path, "rb") as f:
            b = f.read()
    except OSError:
        return (0,)
    i = b.find(b"\xbd\x04\xef\xfe")
    if i < 0 or b"Wine builtin" in b[:200]:
        return (0,)
    ms, ls = (int.from_bytes(b[i + 8 + k:i + 12 + k], "little") for k in (0, 4))
    return (ms >> 16, ms & 65535, ls >> 16, ls & 65535)


def plain(text):
    """The engine's sentence without paths, which say nothing on a TV."""
    s = re.sub(r"(/[^\s'\"]+)+/", "", text or "").strip()
    return (s or "the file may be broken").rstrip(".")[:200]

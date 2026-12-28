"""What is on the disk: the list of mods, what is inside each, and Foyer's own notes about them. Nothing here starts the
engine, so the list opens at once."""
import json
import os
import re

GAME_TOPS = ("bin", "r6", "archive", "red4ext", "engine", "mods", "tools")
MARKS = {
    "Cyber Engine Tweaks": "bin/x64/plugins/cyber_engine_tweaks.asi",
    "RED4ext": "red4ext/red4ext.dll",
    "redscript": "engine/tools/scc.exe",
    "TweakXL": "red4ext/plugins/tweakxl/tweakxl.dll",
    "ArchiveXL": "red4ext/plugins/archivexl/archivexl.dll",
}
RUNTIME = "Windows runtime files"
OLD_PLACE, NEW_PLACE = "archive/pc/patch/", "archive/pc/mod/"


class Shelf:
    def __init__(self, mods_dir):
        self.root = mods_dir
        self.mods = os.path.join(mods_dir, "mods")
        self.overwrite = os.path.join(mods_dir, "overwrite")
        self.own = os.path.join(mods_dir, ".foyer")
        self.aside = os.path.join(self.own, "aside")
        self.notes_file = os.path.join(self.own, "mods.json")
        self.seen = {}

    def notes(self):
        try:
            with open(self.notes_file) as f:
                n = json.load(f)
        except (OSError, ValueError):
            n = {}
        n = n if isinstance(n, dict) else {}
        n.setdefault("mods", {})
        return n

    def save(self, notes):
        os.makedirs(self.own, exist_ok=True)
        tmp = self.notes_file + ".tmp"
        with open(tmp, "w") as f:
            json.dump(notes, f, indent=1)
            f.flush()
            os.fsync(f.fileno())
        os.replace(tmp, self.notes_file)

    def order(self):
        """[(name, on)], the winner of a clash first."""
        try:
            with open(os.path.join(self.root, "profiles", "default", "modlist.txt"), encoding="utf-8") as f:
                lines = f.read().splitlines()
        except OSError:
            return []
        out = []
        for line in lines:
            name = line[1:].strip()
            if line[:1] in "+-" and name and not name.endswith("_separator") and os.path.isdir(
                    os.path.join(self.mods, name)):
                out.append((name, line[0] == "+"))
        return out

    def inside(self, name):
        """What a mod holds, looked at once per version of its folder."""
        top = os.path.join(self.mods, name)
        try:
            stamp = os.stat(os.path.join(top, "meta.ini")).st_mtime_ns
        except OSError:
            stamp = 0
        got = self.seen.get(name)
        if got and got[0] == stamp:
            return got[1]
        info = look(top)
        self.seen[name] = (stamp, info)
        return info


def placed(low):
    """Where the engine puts a mod's file (its path in small letters) in the game."""
    if low.startswith(OLD_PLACE):
        return NEW_PLACE + low[len(OLD_PLACE):]
    if "/" not in low and low.endswith((".archive", ".xl")):
        return NEW_PLACE + low
    return low


def look(top):
    files, size = [], 0
    for folder, _, names in os.walk(top):
        for n in names:
            p = os.path.join(folder, n)
            rel = os.path.relpath(p, top).replace(os.sep, "/").lower()
            if rel == "meta.ini":
                continue
            files.append(rel)
            try:
                size += os.lstat(p).st_size
            except OSError:
                pass
    files.sort()
    has = set(files)

    def under(prefix):
        return any(f.startswith(prefix) for f in files)

    makes = [k for k, v in MARKS.items() if v in has]
    needs = []
    if under("bin/x64/plugins/cyber_engine_tweaks/mods/"):
        needs.append("Cyber Engine Tweaks")
    if under("red4ext/plugins/"):
        needs.append("RED4ext")
    if under("r6/scripts/"):
        needs.append("redscript")
    if under("r6/tweaks/"):
        needs.append("TweakXL")
    if any(f.endswith(".xl") for f in files):
        needs.append("ArchiveXL")
    return {
        "files": len(files),
        "size": size,
        "archives": sum(f.endswith(".archive") for f in files),
        "makes": makes,
        "needs": [n for n in needs if n not in makes],
        "fits": any(f.split("/")[0] in GAME_TOPS and "/" in f or f.endswith((".archive", ".xl")) for f in files),
        "redmod": any(re.fullmatch(r"mods/[^/]+/info\.json", f) for f in files),
        "graphics": "bin/x64/d3d12.dll" in has,
        "winmm": "bin/x64/winmm.dll" in has,
        "paths": {placed(f) for f in files},
    }


def words(names):
    return names[0] if len(names) == 1 else ", ".join(names[:-1]) + " and " + names[-1]


def megabytes(n):
    if n >= 1 << 30:
        return "%.1f GB" % (n / (1 << 30))
    if n >= 1 << 20:
        return "%d MB" % round(n / (1 << 20))
    return "%d KB" % max(1, round(n / 1024))


def rows(shelf, game_dir):
    """The page's rows: the mods whose order counts first, in that order, then the others by name."""
    order = shelf.order()
    notes = shelf.notes()["mods"]
    inside = {name: shelf.inside(name) for name, _ in order}
    made = {m for name, on in order if on for m in inside[name]["makes"]}
    scskiller = any(f.lower().startswith("scskiller") for f in listdir(os.path.join(game_dir, "bin", "x64")))
    ranked = [(n, on) for n, on in order if inside[n]["archives"]]
    plain = sorted(((n, on) for n, on in order if not inside[n]["archives"]), key=lambda x: x[0].lower())
    # the files of one page on Nexus Mods that are on: a main file with an extra one, or an old version with a new one
    files = {}
    for name, on in order:
        own = notes.get(name) or {}
        if on and own.get("mod_id"):
            files.setdefault(own["mod_id"], set()).add(own.get("file_id"))
    out = []
    for i, (name, on) in enumerate(ranked + plain):
        x, own = inside[name], notes.get(name) or {}
        parts = []
        if x["makes"]:
            parts.append("Other mods build on it")
        elif x["archives"]:
            parts.append("Changes how things look or sound")
        elif x["needs"]:
            parts.append("Made with " + words(x["needs"]))
        elif name == RUNTIME:
            parts.append("Microsoft's files that mods need")
        parts.append("%d %s, %s" % (x["files"], "file" if x["files"] == 1 else "files", megabytes(x["size"])))
        note = []
        missing = [n for n in x["needs"] if n not in made]
        if on and missing:
            note.append("Needs %s, which %s off or not here." % (words(missing), "is" if len(missing) == 1 else "are"))
        if x["winmm"] and scskiller:
            note.append("Uses the same file name as SCSKiller, which may miss shaders while this is on.")
        if on and len(files.get(own.get("mod_id"), ())) > 1:
            note.append("Another file of this mod is on too. If one of them is an older version, delete that one.")
        out.append({"id": name, "name": name, "version": str(own.get("version") or ""), "detail": ". ".join(parts),
                    "on": on, "order": i + 1 if x["archives"] else 0, "movable": bool(x["archives"]),
                    "note": " ".join(note)})
    return out


def listdir(p):
    try:
        return os.listdir(p)
    except OSError:
        return []


def safe_name(text):
    """One folder name, on Linux and for the game's Windows side."""
    s = re.sub(r'[<>:"/\\|?*\x00-\x1f]+', " ", text or "")
    s = re.sub(r"\s+", " ", s).strip(" .+-")[:80].strip(" .")
    return s or "Mod"

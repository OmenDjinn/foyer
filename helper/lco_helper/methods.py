# SPDX-License-Identifier: GPL-3.0-only
"""The calls of spec 4.4: info, schema, apply, restore, list-backups, and journal (the reconcile of D56).

Every call except info carries `root`, the Lutris data folder the console resolved; it must be Lutris's
own `settings.DATA_DIR` (`wrong-root`). The steps of apply and restore are numbered as in the spec."""

import calendar
import copy
import json
import os
import sys
import time

import yaml

from . import HELPER_VERSION, TESTED_LUTRIS, lutris_side, mask, pga, places, store
from .wire import Refusal, Wire

STALE_TMP_SECONDS = 10.0
LUTRIS_SAVING_WAIT = 0.3


class Ctx:
    """What a call needs: the environment, the imported Lutris, the test hooks and the folder guard."""

    def __init__(self, env, lutris, settings, hooks, config_dir_existed):
        self.env = env
        self.lutris = lutris
        self.settings = settings
        self.hooks = hooks
        self.config_dir_existed = config_dir_existed

    @property
    def version(self):
        return lutris_side.lutris_version(self.lutris)

    def guard_config_dir(self):
        """Stop when `~/.config/lutris` appeared during the call (it switches Lutris to an empty config)."""
        if not self.config_dir_existed and os.path.lexists(places.lutris_config_dir(self.env)):
            raise Refusal("config-dir-appeared", "%s appeared; stopping" % places.lutris_config_dir(self.env))

    def stop(self, point):
        """Tests only (LCO_HELPER_STOP=<point>): say so on stderr, then wait until the file named by
        LCO_HELPER_RELEASE exists, or for ever (the test kills the helper by its pid)."""
        if not self.hooks or self.env.get("LCO_HELPER_STOP") != point:
            return
        Wire.phase("stopped", at=point)
        release = self.env.get("LCO_HELPER_RELEASE")
        while not (release and os.path.exists(release)):
            time.sleep(0.05)

    def now(self):
        """The clock of the backup names; tests may pin it (LCO_HELPER_NOW=<unix time>)."""
        if self.hooks and self.env.get("LCO_HELPER_NOW"):
            return float(self.env["LCO_HELPER_NOW"])
        return time.time()

    def fail(self, point):
        """Tests only (LCO_HELPER_FAIL=<point>)."""
        return bool(self.hooks and self.env.get("LCO_HELPER_FAIL") == point)


# ---- request fields


def _root(req):
    root = req.get("root")
    if not isinstance(root, str) or not root:
        raise Refusal("wrong-root", "the request has no root")
    return root


def _lutris_id(req):
    value = req.get("lutris_id")
    if not isinstance(value, int) or isinstance(value, bool) or value <= 0:
        raise Refusal("not-installed", "the request has no valid lutris_id")
    return value


def _game_key(req):
    key = req.get("game_key")
    if not isinstance(key, str) or not places.GAME_KEY_RE.match(key):
        raise Refusal("bad-value", "game_key must match g1-<16 hex>", key="game_key", expected="g1-<16 hex>")
    return key


def check_root(ctx, req):
    """The request's root must be Lutris's own data folder. In test mode the root must also lie under a
    `.lco-fixture` marker and the game id be a fixture id (900000 and up) unless the marker says mode=copy."""
    root = _root(req)
    if not lutris_side.data_dir_matches(ctx.settings, root):
        raise Refusal("wrong-root", "root %s is not Lutris's data folder %s" % (root, ctx.settings.DATA_DIR))
    if places.test_mode(ctx.env):
        marker = places.find_marker(root)
        if marker is None:
            raise Refusal("wrong-root", "test mode: no %s marker above %s" % (places.MARKER, root))
        if places.find_marker(places.console_dir(ctx.env)) is None:
            raise Refusal("wrong-root", "test mode: the console folder is not under a marker")
        lutris_id = req.get("lutris_id")
        if isinstance(lutris_id, int) and lutris_id < places.FIXTURE_ID_MIN and not marker[1]:
            raise Refusal("wrong-root", "test mode: game %d is not a fixture game" % lutris_id)
    return root


# ---- the game file


def locate(ctx, row):
    """apply step 1: the yml of an installed game, or a refusal. Nothing is written before these checks."""
    configpath = (row.get("configpath") or "").strip()
    if not row.get("installed") or not (row.get("runner") or "").strip() or not configpath:
        raise Refusal("not-installed", "game %s is not installed (installed=%s, runner=%r, configpath=%r)"
                      % (row.get("id"), row.get("installed"), row.get("runner"), row.get("configpath")))
    if "/" in configpath or "\0" in configpath or configpath in (".", ".."):
        raise Refusal("not-installed", "configpath %r is not a file name" % configpath)
    path = os.path.join(ctx.settings.GAME_CONFIG_DIR, configpath + ".yml")
    if os.path.islink(path):
        raise Refusal("symlinked-config", "%s is a symbolic link" % path)
    if not os.path.isfile(path):
        raise Refusal("not-installed", "the settings file %s does not exist" % path)
    return path


def check_writable(path):
    folder = os.path.dirname(path)
    if not os.access(folder, os.W_OK | os.X_OK):
        raise Refusal("config-dir-not-writable", "%s is not writable" % folder)
    if not os.access(path, os.W_OK):
        raise Refusal("read-only-config", "%s is read-only" % path)


def tmp_rule(path):
    """apply step 2 (D56): a `<yml>.tmp` older than 10 s is a leftover and is removed; a younger one means
    Lutris is saving: wait 300 ms once, then refuse. Returns True when a stale file was removed."""
    tmp = path + ".tmp"
    if not os.path.lexists(tmp):
        return False
    age = time.time() - os.lstat(tmp).st_mtime
    if age > STALE_TMP_SECONDS:
        os.unlink(tmp)
        return True
    Wire.phase("waiting-lutris-save")
    time.sleep(LUTRIS_SAVING_WAIT)
    if os.path.lexists(tmp):
        raise Refusal("lutris-saving", "Lutris is saving this game (%s exists)" % tmp)
    return False


def drop_own_tmp(path):
    """A `<yml>.lco.tmp` left by a restore that was killed before its rename (we hold the game lock)."""
    try:
        os.unlink(path + ".lco.tmp")
    except FileNotFoundError:
        pass


def strict_read(path, code="corrupt-config"):
    """apply step 3: `yaml.safe_load` directly (Lutris's own loader returns {} for a broken file, and the
    next save would wipe the other keys). Returns (bytes, top-level mapping)."""
    with open(path, "rb") as handle:
        data = handle.read()
    try:
        doc = yaml.safe_load(data)
    except yaml.YAMLError as err:
        raise Refusal(code, "%s does not parse: %s" % (path, str(err).splitlines()[0]))
    if not isinstance(doc, dict):
        raise Refusal(code, "%s does not hold a mapping" % path)
    return data, doc


def sections_of(doc, runner_slug, path):
    out = {}
    for section, top in (("game", "game"), ("runner", runner_slug), ("system", "system")):
        value = doc.get(top)
        if value is None:
            value = {}
        if not isinstance(value, dict):
            raise Refusal("corrupt-config", "%s: %s is not a mapping" % (path, top))
        out[section] = value
    return out


def without_falsy(doc):
    """Lutris's save drops top-level keys with an empty value (`L/config.py` save); compare without them."""
    return {k: v for k, v in doc.items() if v}


def applied(doc, runner_slug, changes):
    out = copy.deepcopy(doc)
    for section, keys in changes.items():
        top = runner_slug if section == "runner" else section
        target = out.get(top)
        if not isinstance(target, dict):
            target = {}
        target = dict(target)
        for key, value in keys.items():
            if value is None:
                target.pop(key, None)
            else:
                target[key] = copy.deepcopy(value)
        out[top] = target
    return out


def old_new(sections, changes):
    return {
        section: {key: [copy.deepcopy(sections[section].get(key)), copy.deepcopy(value)] for key, value in keys.items()}
        for section, keys in changes.items()
    }


# ---- info


def info(env, lutris=None, settings=None, cause=None):
    out = {"helper_version": HELPER_VERSION, "python": sys.executable}
    if lutris is None:
        out.update(ok=False, cause="import lutris failed: %s" % cause, tested=False)
        return out
    version = lutris_side.lutris_version(lutris)
    out.update(ok=True, lutris_version=version, tested=version in TESTED_LUTRIS)
    out["lutris_from"] = os.path.dirname(os.path.realpath(lutris.__file__))
    custom = settings.read_setting("cache_dir") if settings is not None else ""
    if custom:
        out["cache_dir_custom"] = custom
    return out


# ---- schema


def schema(ctx, req):
    check_root(ctx, req)
    lutris_id = _lutris_id(req)
    row = pga.game_row(ctx.settings.DB_PATH, lutris_id)
    path = locate(ctx, row)
    data, doc = strict_read(path)
    slug = row["runner"]
    raw = sections_of(doc, slug, path)
    cfg = lutris_side.make_config(slug, row["configpath"])
    lists = lutris_side.option_lists(slug)
    options = lutris_side.schema_options(cfg, lists, raw)
    st = os.stat(path)
    ctx.guard_config_dir()
    return {
        "lutris_id": lutris_id,
        "name": row.get("name"),
        "runner": slug,
        "configpath": row["configpath"],
        "file": {"path": path, "sha256": store.sha256_bytes(data), "mtime": st.st_mtime},
        "options": options,
        "helper_version": HELPER_VERSION,
        "lutris_version": ctx.version,
        "tested": ctx.version in TESTED_LUTRIS,
    }


# ---- apply


def _check_changes(ctx, req, slug, cfg_for_choices, raw):
    changes = req.get("changes")
    if not isinstance(changes, dict):
        raise Refusal("bad-value", "changes must be a mapping", key="changes", expected="a mapping")
    lists = lutris_side.options_by_key(lutris_side.option_lists(slug))
    clean = {}
    for section, keys in changes.items():
        if section not in lists:
            raise Refusal("unknown-option", "unknown section %r" % section, key=str(section))
        if not isinstance(keys, dict):
            raise Refusal("bad-value", "%s must be a mapping" % section, key=section, expected="a mapping")
        for key, value in keys.items():
            option = lists[section].get(key)
            if option is None:
                raise Refusal("unknown-option", "%s.%s is not an option of this game's runner" % (section, key),
                              key="%s.%s" % (section, key))
            lutris_side.check_value(section, option, value, cfg_for_choices, raw[section])
        if keys:
            clean[section] = dict(keys)
    explicit = req.get("explicit_env") or []
    if not isinstance(explicit, list) or not all(isinstance(k, str) for k in explicit):
        raise Refusal("bad-value", "explicit_env must be a list of names", key="explicit_env", expected="names")
    return clean, set(explicit)


def _check_env_copy(cfg, raw, changes, explicit):
    """Refuse an env mapping that copies inherited variables into the game (spec 4.4, `env` is edited raw):
    a name not in the file's env, with the same value as the inherited one, and not named in explicit_env."""
    env = changes.get("system", {}).get("env")
    if not isinstance(env, dict):
        return
    raw_env = raw["system"].get("env") or {}
    inherited = lutris_side.env_inherited(cfg)
    for name, value in env.items():
        if name in raw_env or name in explicit or name not in inherited:
            continue
        held = inherited[name]
        if held is not None and str(held) == value:
            raise Refusal("env-copy-inherited", "env %s would copy the inherited value into the game" % name,
                          key="system.env.%s" % name)


def _unchanged(raw, changes):
    for section, keys in changes.items():
        for key, value in keys.items():
            present = key in raw[section]
            if value is None:
                if present:
                    return False
            elif not present or not lutris_side.same(raw[section][key], value):
                return False
    return True


def apply(ctx, req):
    check_root(ctx, req)
    lutris_id = _lutris_id(req)
    game_key = _game_key(req)
    expect = (req.get("expect") or {}).get("sha256")
    lock = store.GameLock(ctx.env, game_key).take()  # step 0
    try:
        return _apply_locked(ctx, req, lutris_id, game_key, expect)
    finally:
        lock.release()


def _apply_locked(ctx, req, lutris_id, game_key, expect):
    row = pga.game_row(ctx.settings.DB_PATH, lutris_id)  # step 1
    path = locate(ctx, row)
    check_writable(path)
    slug, configpath = row["runner"], row["configpath"]
    mode = os.stat(path).st_mode & 0o777
    drop_own_tmp(path)
    stale_removed = tmp_rule(path)  # step 2
    before, doc = strict_read(path)  # step 3
    strict_before = sections_of(doc, slug, path)
    before_sha = store.sha256_bytes(before)
    if expect != before_sha:  # step 4
        raise Refusal("changed-outside", "the file changed since the form read it")
    ctx.stop("after-read")
    cfg = lutris_side.make_config(slug, configpath)
    changes, explicit = _check_changes(ctx, req, slug, cfg, strict_before)  # step 5
    _check_env_copy(cfg, strict_before, changes, explicit)
    if _unchanged(strict_before, changes):  # step 5b
        out = {"status": "unchanged", "file": {"path": path, "sha256": before_sha}}
        if stale_removed:
            out["stale_tmp_removed"] = True
        return out
    ctx.stop("after-check")
    # step 5c: the refusals that need no write, before the backup
    if lutris_side.loaded_sections(cfg) != strict_before or store.sha256_file(path) != before_sha:
        raise Refusal("changed-outside", "the file changed while it was read")
    ctx.guard_config_dir()
    Wire.phase("committing")  # step 6: the console's kill timeout ends here
    backup = store.write_backup(ctx.env, game_key, configpath, before, now=ctx.now())
    store.prune_backups(ctx.env, game_key)
    pairs = old_new(strict_before, changes)
    masked = mask.mask_changes(pairs)
    ctx.stop("before-final-check")
    if store.sha256_file(path) != before_sha:  # step 7: right before save()
        raise Refusal("changed-outside", "the file changed just before the save", backup=backup)
    begin = {
        "state": "begin", "id": backup, "kind": "apply", "game_key": game_key, "lutris_id": lutris_id,
        "runner": slug, "configpath": configpath, "file": path, "backup": backup, "before_sha256": before_sha,
        "changes": masked, "started_at": int(time.time()), "helper_version": HELPER_VERSION,
        "lutris_version": ctx.version,
    }
    store.journal_append(ctx.env, game_key, begin)
    ctx.stop("before-save")
    targets = {"game": cfg.raw_game_config, "runner": cfg.raw_runner_config, "system": cfg.raw_system_config}
    for section, keys in changes.items():
        for key, value in keys.items():
            if value is None:
                targets[section].pop(key, None)
            else:
                targets[section][key] = copy.deepcopy(value)
    ctx.guard_config_dir()
    cfg.save()  # Lutris's own save: sorted keys, empty sections dropped, <yml>.tmp then rename
    ctx.stop("after-save")
    # step 8: verify from disk, strictly and through a fresh LutrisConfig
    ok = _verify(slug, configpath, path, doc, changes) and not ctx.fail("after-save")
    if not ok:
        store.replace_file(path, before, mode)
        restored_sha = store.sha256_file(path)
        store.journal_append(ctx.env, game_key, {
            "state": "done", "id": backup, "after_sha256": restored_sha, "restored": True})
        raise Refusal("verify-failed", "the saved file did not hold the asked values; the previous file was put back",
                      backup=backup)
    after_sha = store.sha256_file(path)
    store.journal_append(ctx.env, game_key, {"state": "done", "id": backup, "after_sha256": after_sha})
    store.journal_compact(ctx.env, game_key)
    ctx.guard_config_dir()
    out = {
        "status": "changed", "backup": backup, "file": {"path": path, "sha256": after_sha},
        "configpath": configpath, "changes": masked, "helper_version": HELPER_VERSION,
        "lutris_version": ctx.version,
    }
    if stale_removed:
        out["stale_tmp_removed"] = True
    return out


def _verify(slug, configpath, path, before_doc, changes):
    try:
        _, after_doc = strict_read(path, code="verify-failed")
    except Refusal:
        return False
    if without_falsy(after_doc) != without_falsy(applied(before_doc, slug, changes)):
        return False
    fresh = lutris_side.loaded_sections(lutris_side.make_config(slug, configpath))
    for section, keys in changes.items():
        for key, value in keys.items():
            if value is None:
                if key in fresh[section]:
                    return False
            elif key not in fresh[section] or not lutris_side.same(fresh[section][key], value):
                return False
    return True


# ---- restore


def _backup_file(ctx, game_key, name):
    if not isinstance(name, str) or not places.BACKUP_NAME_RE.match(name) or "/" in name or ".." in name:
        raise Refusal("bad-value", "backup must be the plain name of a backup", key="backup",
                      expected="a backup file name of this game")
    folder = os.path.realpath(store.game_dir(ctx.env, game_key))
    path = os.path.join(folder, name)
    if os.path.islink(path) or not os.path.isfile(path) or os.path.dirname(os.path.realpath(path)) != folder:
        raise Refusal("bad-value", "no backup %s for this game" % name, key="backup",
                      expected="a backup file name of this game")
    return path


def restore(ctx, req):
    check_root(ctx, req)
    lutris_id = _lutris_id(req)
    game_key = _game_key(req)
    lock = store.GameLock(ctx.env, game_key).take()  # step 0
    try:
        return _restore_locked(ctx, req, lutris_id, game_key)
    finally:
        lock.release()


def _restore_locked(ctx, req, lutris_id, game_key):
    source = _backup_file(ctx, game_key, req.get("backup"))  # step 1
    name = os.path.basename(source)
    row = pga.game_row(ctx.settings.DB_PATH, lutris_id)  # step 2
    path = locate(ctx, row)  # the destination is always the current configpath (and step 4's refusals)
    check_writable(path)
    configpath = row["configpath"]
    if store.suffix(store.configpath_of_backup(name)) != store.suffix(configpath):  # step 3
        raise Refusal("other-install", "backup %s is from an earlier install of the game" % name)
    drop_own_tmp(path)
    tmp_rule(path)  # step 4
    with open(path, "rb") as handle:
        current = handle.read()
    current_sha = store.sha256_bytes(current)
    if (req.get("expect") or {}).get("sha256") != current_sha:  # step 5 (a corrupt current file is allowed)
        raise Refusal("changed-outside", "the file changed since the list was read")
    target, target_doc = strict_read(source, code="corrupt-backup")  # step 6
    target_sha = store.sha256_bytes(target)
    try:
        current_doc = yaml.safe_load(current)
    except yaml.YAMLError:
        current_doc = None
    current_doc = current_doc if isinstance(current_doc, dict) else {}
    slug = row["runner"]
    pairs = {}
    for section, top in (("game", "game"), ("runner", slug), ("system", "system")):
        old = current_doc.get(top) if isinstance(current_doc.get(top), dict) else {}
        new = target_doc.get(top) if isinstance(target_doc.get(top), dict) else {}
        diff = {k: [copy.deepcopy(old.get(k)), copy.deepcopy(new.get(k))]
                for k in sorted(set(old) | set(new)) if not lutris_side.same(old.get(k), new.get(k))}
        if diff:
            pairs[section] = diff
    masked = {s: {k: [mask.mask_value(k, v[0]), mask.mask_value(k, v[1])] for k, v in keys.items()}
              for s, keys in pairs.items()}
    ctx.guard_config_dir()
    Wire.phase("committing")  # step 7
    backup = store.write_backup(ctx.env, game_key, configpath, current, now=ctx.now())
    store.prune_backups(ctx.env, game_key)
    store.journal_append(ctx.env, game_key, {
        "state": "begin", "id": backup, "kind": "restore", "game_key": game_key, "lutris_id": lutris_id,
        "runner": slug, "configpath": configpath, "file": path, "backup": backup, "restoring": name,
        "before_sha256": current_sha, "target_sha256": target_sha, "changes": masked,
        "started_at": int(time.time()), "helper_version": HELPER_VERSION, "lutris_version": ctx.version,
    })
    mode = os.stat(path).st_mode & 0o777
    store.replace_file(path, target, mode, stop=lambda: ctx.stop("before-replace"))  # step 8
    ctx.stop("after-replace")
    ok = store.sha256_file(path) == target_sha and not ctx.fail("after-replace")  # step 9
    if ok:
        try:
            strict_read(path, code="verify-failed")
        except Refusal:
            ok = False
    if not ok:
        store.replace_file(path, current, mode)
        store.journal_append(ctx.env, game_key, {
            "state": "done", "id": backup, "after_sha256": store.sha256_file(path), "restored": True})
        raise Refusal("verify-failed", "the restored file did not verify; the previous file was put back",
                      backup=backup)
    store.journal_append(ctx.env, game_key, {"state": "done", "id": backup, "after_sha256": target_sha})  # step 10
    store.journal_compact(ctx.env, game_key)
    return {
        "status": "restored", "backup": backup, "restored": name, "file": {"path": path, "sha256": target_sha},
        "configpath": configpath, "changes": masked, "helper_version": HELPER_VERSION,
        "lutris_version": ctx.version,
    }


# ---- list-backups


def _stamp_time(name):
    try:
        return calendar.timegm(time.strptime(name[:16], "%Y%m%dT%H%M%SZ"))
    except ValueError:
        return None


def list_backups(ctx, req):
    check_root(ctx, req)
    lutris_id = _lutris_id(req)
    game_key = _game_key(req)
    current = None
    try:
        row = pga.game_row(ctx.settings.DB_PATH, lutris_id)
        locate(ctx, row)
        current = store.suffix(row["configpath"])
    except Refusal:
        current = None  # not installed or gone: nothing can be restored
    names = store.list_backup_names(ctx.env, game_key)
    out = []
    for index, name in enumerate(names):
        cpath = store.configpath_of_backup(name)
        out.append({
            "name": name,
            "at": _stamp_time(name),
            "size": os.path.getsize(os.path.join(store.game_dir(ctx.env, game_key), name)),
            "configpath_in_name": cpath,
            "restorable": current is not None and store.suffix(cpath) == current,
            "original": index == 0,
        })
    out.reverse()  # newest first; the last one is the Original
    return {"backups": out}


# ---- journal (the reconcile of D56, run by the console at start and when a game's Properties opens)


def _decide(begin):
    """What happened to an open `begin`: (result, sha of the file now or None)."""
    path = begin.get("file") or ""
    try:
        with open(path, "rb") as handle:
            data = handle.read()
    except OSError:
        return "interrupted", None
    sha = store.sha256_bytes(data)
    if sha == begin.get("before_sha256"):
        return "dropped", sha
    if begin.get("target_sha256"):
        return ("recovered" if sha == begin["target_sha256"] else "interrupted"), sha
    try:
        doc = yaml.safe_load(data)
    except yaml.YAMLError:
        return "interrupted", sha
    if not isinstance(doc, dict):
        return "interrupted", sha
    slug = begin.get("runner") or ""
    for section, keys in (begin.get("changes") or {}).items():
        top = slug if section == "runner" else section
        held = doc.get(top) if isinstance(doc.get(top), dict) else {}
        for key, pair in keys.items():
            new = pair[1] if isinstance(pair, list) and len(pair) == 2 else None
            if new is None:
                if key in held:
                    return "interrupted", sha
            elif key not in held or mask.compare(key, new, held[key]) != "equal":
                return "interrupted", sha
    return "recovered", sha


def journal(ctx, req):
    check_root(ctx, req)
    only = req.get("game_key")
    if only is not None:
        _game_key(req)
    folder = os.path.join(places.backups(ctx.env), "journal")
    try:
        files = sorted(f for f in os.listdir(folder) if f.endswith(".jsonl"))
    except FileNotFoundError:
        files = []
    entries = []
    for fname in files:
        game_key = fname[: -len(".jsonl")]
        if not places.GAME_KEY_RE.match(game_key) or (only is not None and game_key != only):
            continue
        path = os.path.join(folder, fname)
        lock = store.GameLock(ctx.env, game_key)
        if not lock.try_take():
            # a helper that is still running holds it: look again later (no pid check: a flock cannot be reused)
            for begin in store.open_begins(store.journal_lines(path)):
                entries.append({"game_key": game_key, "id": begin.get("id"), "result": "live"})
            continue
        try:
            lines = store.journal_lines(path)
            opened = store.open_begins(lines)
            if not opened:
                continue
            drop = set()
            appended = []
            for begin in opened:
                result, sha = _decide(begin)
                entry = {k: begin.get(k) for k in (
                    "game_key", "lutris_id", "configpath", "backup", "kind", "changes", "before_sha256",
                    "helper_version", "lutris_version", "file", "id")}
                entry.update(result=result, at=begin.get("started_at"), after_sha256=sha)
                entries.append(entry)
                if result == "dropped":
                    drop.add(begin.get("id"))
                else:
                    appended.append({"state": "done", "id": begin.get("id"), "after_sha256": sha, result: True})
            keep = [raw for raw, p in lines
                    if not (p and p.get("state") == "begin" and p.get("id") in drop)]
            keep += [json.dumps(a, ensure_ascii=False, sort_keys=True) for a in appended]
            store.journal_rewrite(path, keep)
        finally:
            lock.release()
    return {"entries": entries}


# ---- option table (helper_schema_walk_gate)


def option_table(ctx, req):
    return {"table": lutris_side.walk_option_table()}


# ---- the levels above the games: Lutris's global options (system.yml) and a runner's own (runners/<runner>.yml)

GLOBAL_RUNNERS = ("wine",)
GLOBAL_LOCK = "global"


def _global_runner(req):
    slug = req.get("runner", "wine")
    if slug not in GLOBAL_RUNNERS:
        raise Refusal("bad-value", "runner must be one of %s" % ", ".join(GLOBAL_RUNNERS), key="runner",
                      expected=" | ".join(GLOBAL_RUNNERS))
    return slug


def _global_paths(ctx, slug):
    return {
        "system": os.path.join(ctx.settings.CONFIG_DIR, "system.yml"),
        "runner": os.path.join(ctx.settings.RUNNERS_CONFIG_DIR, slug + ".yml"),
    }


def _global_backup_key(part, slug):
    return "global-system" if part == "system" else "global-runner-" + slug


def _read_level(path):
    """(bytes or None when there is no file, the mapping, its sha256 or "")."""
    if os.path.islink(path):
        raise Refusal("symlinked-config", "%s is a symbolic link" % path)
    if not os.path.exists(path):
        return None, {}, ""
    data, doc = strict_read(path)
    return data, doc, store.sha256_bytes(data)


def _level_section(doc, top, path):
    value = doc.get(top)
    if value is None:
        return {}
    if not isinstance(value, dict):
        raise Refusal("corrupt-config", "%s: %s is not a mapping" % (path, top))
    return value


def _file_ref(path, data, sha):
    out = {"path": path, "sha256": sha}
    if data is not None:
        out["mtime"] = os.stat(path).st_mtime
    return out


def global_schema(ctx, req):
    check_root(ctx, req)
    slug = _global_runner(req)
    paths = _global_paths(ctx, slug)
    sys_data, sys_doc, sys_sha = _read_level(paths["system"])
    run_data, run_doc, run_sha = _read_level(paths["runner"])
    raw = {
        "system": _level_section(sys_doc, "system", paths["system"]),
        "runner": _level_section(run_doc, slug, paths["runner"]),
    }
    sys_cfg, run_cfg = lutris_side.global_configs(slug)
    lists = lutris_side.global_lists(slug)
    options = lutris_side.global_options(sys_cfg, run_cfg, lists, raw)
    ctx.guard_config_dir()
    return {
        "lutris_id": 0,
        "name": "",
        "runner": slug,
        "configpath": "",
        "file": _file_ref(paths["system"], sys_data, sys_sha),
        "runner_file": _file_ref(paths["runner"], run_data, run_sha),
        # what the runner's own file sets for all its games over the global options (it wins over them)
        "runner_system": copy.deepcopy(_level_section(run_doc, "system", paths["runner"])),
        "options": options,
        "helper_version": HELPER_VERSION,
        "lutris_version": ctx.version,
        "tested": ctx.version in TESTED_LUTRIS,
    }


def _check_global_changes(req, lists, cfgs, raw):
    changes = req.get("changes")
    if not isinstance(changes, dict):
        raise Refusal("bad-value", "changes must be a mapping", key="changes", expected="a mapping")
    by_key = lutris_side.options_by_key(lists)
    clean = {}
    for section, keys in changes.items():
        if section not in by_key:
            raise Refusal("unknown-option", "unknown section %r" % section, key=str(section))
        if not isinstance(keys, dict):
            raise Refusal("bad-value", "%s must be a mapping" % section, key=section, expected="a mapping")
        for key, value in keys.items():
            option = by_key[section].get(key)
            if option is None:
                raise Refusal("unknown-option", "%s.%s is not a global option" % (section, key),
                              key="%s.%s" % (section, key))
            lutris_side.check_value(section, option, value, cfgs[section], raw[section])
        if keys:
            clean[section] = dict(keys)
    return clean


def global_apply(ctx, req):
    check_root(ctx, req)
    slug = _global_runner(req)
    lock = store.GameLock(ctx.env, GLOBAL_LOCK).take()
    try:
        return _global_apply_locked(ctx, req, slug)
    finally:
        lock.release()


def _global_apply_locked(ctx, req, slug):
    paths = _global_paths(ctx, slug)
    expect = req.get("expect") or {}
    if not isinstance(expect, dict):
        raise Refusal("bad-value", "expect must be a mapping", key="expect", expected="a mapping")
    tops = {"system": "system", "runner": slug}
    before = {}
    for part in ("system", "runner"):
        data, doc, sha = _read_level(paths[part])
        before[part] = {"data": data, "doc": doc, "sha": sha,
                        "mode": os.stat(paths[part]).st_mode & 0o777 if data is not None else 0o644,
                        "section": _level_section(doc, tops[part], paths[part])}
    lists = lutris_side.global_lists(slug)
    sys_cfg, run_cfg = lutris_side.global_configs(slug)
    cfgs = {"system": sys_cfg, "runner": run_cfg}
    changes = _check_global_changes(req, lists, cfgs, {p: before[p]["section"] for p in before})
    unchanged = True
    for part, keys in changes.items():
        if not _unchanged({part: before[part]["section"]}, {part: keys}):
            unchanged = False
    if unchanged:
        return {"status": "unchanged"}
    for part in changes:
        path = paths[part]
        if expect.get(part) != before[part]["sha"]:
            raise Refusal("changed-outside", "%s changed since the form read it" % path)
        if before[part]["data"] is None:
            folder = os.path.dirname(path)
            if not os.access(folder, os.W_OK | os.X_OK):
                raise Refusal("config-dir-not-writable", "%s is not writable" % folder)
        else:
            check_writable(path)
            drop_own_tmp(path)
            tmp_rule(path)
    loaded = {"system": sys_cfg.system_level.get("system") or {}, "runner": run_cfg.runner_level.get(slug) or {}}
    for part in changes:
        if loaded[part] != before[part]["section"] or _sha_now(paths[part]) != before[part]["sha"]:
            raise Refusal("changed-outside", "%s changed while it was read" % paths[part])
    ctx.guard_config_dir()
    Wire.phase("committing")
    backups = {}
    for part in changes:
        if before[part]["data"] is not None:
            key = _global_backup_key(part, slug)
            name = os.path.basename(paths[part])[: -len(".yml")]
            backups[part] = store.write_backup(ctx.env, key, name, before[part]["data"], now=ctx.now())
            store.prune_backups(ctx.env, key)
    for part in changes:
        if _sha_now(paths[part]) != before[part]["sha"]:
            raise Refusal("changed-outside", "%s changed just before the save" % paths[part], backup=backups.get(part))
    targets = {"system": sys_cfg.raw_system_config, "runner": run_cfg.raw_runner_config}
    for part, keys in changes.items():
        for key, value in keys.items():
            if value is None:
                targets[part].pop(key, None)
            else:
                targets[part][key] = copy.deepcopy(value)
    saved = []
    ok = True
    for part in changes:
        ctx.guard_config_dir()
        cfgs[part].save()
        saved.append(part)
        ok = ok and _verify_level(paths[part], before[part]["doc"], slug, {part: changes[part]})
    if not ok or ctx.fail("after-save"):
        for part in saved:
            data = before[part]["data"]
            if data is None:
                os.unlink(paths[part])
            else:
                store.replace_file(paths[part], data, before[part]["mode"])
        raise Refusal("verify-failed", "the saved files did not hold the asked values; the previous ones were put back",
                      backup=backups.get("system") or backups.get("runner"))
    ctx.guard_config_dir()
    return {
        "status": "changed",
        "backups": backups,
        "files": {part: {"path": paths[part], "sha256": _sha_now(paths[part])} for part in changes},
        "changes": mask.mask_changes(old_new({p: before[p]["section"] for p in before}, changes)),
        "helper_version": HELPER_VERSION,
        "lutris_version": ctx.version,
    }


def _sha_now(path):
    return store.sha256_file(path) if os.path.exists(path) else ""


def _verify_level(path, before_doc, slug, changes):
    try:
        _, after_doc = strict_read(path, code="verify-failed")
    except (Refusal, FileNotFoundError):
        return False
    return without_falsy(after_doc) == without_falsy(applied(before_doc, slug, changes))

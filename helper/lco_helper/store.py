# SPDX-License-Identifier: GPL-3.0-only
"""The console's own files the helper writes (spec 4.4 steps 0, 6 and the journal of D56): the per-game
lock, the yml backups and the save journal. Folders are created 0700 and files 0600 (a yml can hold API
keys in its env). A backup is never replaced: each name takes the lowest free three-digit sequence of
its second and is created with O_CREAT|O_EXCL (review 3; safety-2)."""

import errno
import fcntl
import hashlib
import json
import os
import time

from . import places
from .wire import Refusal

KEEP_NEWEST = 10
JOURNAL_KEEP_LINES = 100  # closed entries kept when a journal is compacted (open ones always stay)
JOURNAL_COMPACT_AT = 200


def sha256_bytes(data):
    return hashlib.sha256(data).hexdigest()


def sha256_file(path):
    with open(path, "rb") as handle:
        return sha256_bytes(handle.read())


def ensure_private_dir(path):
    """mkdir -p with 0700 for every folder it creates (an existing folder keeps its mode)."""
    missing = []
    cur = path
    while not os.path.isdir(cur):
        missing.append(cur)
        parent = os.path.dirname(cur)
        if parent == cur:
            break
        cur = parent
    for folder in reversed(missing):
        try:
            os.mkdir(folder, 0o700)
        except FileExistsError:
            continue
        os.chmod(folder, 0o700)
    return path


def game_dir(env, game_key):
    return os.path.join(places.backups(env), "games", game_key)


def lock_path(env, game_key):
    return os.path.join(places.backups(env), "locks", game_key + ".lock")


def journal_path(env, game_key):
    return os.path.join(places.backups(env), "journal", game_key + ".jsonl")


class GameLock:
    """flock(LOCK_EX | LOCK_NB) on backups/locks/<game_key>.lock, held until the process ends (the kernel
    drops it on a kill). The file is never deleted: a lock file that is created and deleted is no lock."""

    def __init__(self, env, game_key):
        self.path = lock_path(env, game_key)
        self.fd = None

    def try_take(self):
        ensure_private_dir(os.path.dirname(self.path))
        fd = os.open(self.path, os.O_RDWR | os.O_CREAT | os.O_CLOEXEC, 0o600)
        try:
            fcntl.flock(fd, fcntl.LOCK_EX | fcntl.LOCK_NB)
        except OSError as err:
            os.close(fd)
            if err.errno in (errno.EWOULDBLOCK, errno.EAGAIN, errno.EACCES):
                return False
            raise
        self.fd = fd
        return True

    def take(self):
        if not self.try_take():
            raise Refusal("busy-other-save", "another save of this game is running")
        return self

    def release(self):
        if self.fd is not None:
            os.close(self.fd)
            self.fd = None


def utc_stamp(now=None):
    return time.strftime("%Y%m%dT%H%M%SZ", time.gmtime(time.time() if now is None else now))


def write_backup(env, game_key, configpath, data, now=None):
    """Copy `data` (the bytes of the game file) to backups/games/<game_key>/<stamp>-<NNN>__<configpath>.yml,
    mode 0600, with the lowest free sequence of that second; never replaces a file. Returns the name."""
    folder = ensure_private_dir(game_dir(env, game_key))
    stamp = utc_stamp(now)
    taken = {name[: len(stamp) + 4] for name in os.listdir(folder) if name.startswith(stamp + "-")}
    for seq in range(1, 1000):
        head = "%s-%03d" % (stamp, seq)
        if head in taken:
            continue
        name = "%s__%s.yml" % (head, configpath)
        path = os.path.join(folder, name)
        try:
            fd = os.open(path, os.O_WRONLY | os.O_CREAT | os.O_EXCL | os.O_CLOEXEC, 0o600)
        except FileExistsError:
            continue
        try:
            os.fchmod(fd, 0o600)
            view = memoryview(data)
            while view:
                view = view[os.write(fd, view):]
            os.fsync(fd)
        finally:
            os.close(fd)
        return name
    raise Refusal("verify-failed", "no free backup name in this second")


def list_backup_names(env, game_key):
    folder = game_dir(env, game_key)
    try:
        names = os.listdir(folder)
    except FileNotFoundError:
        return []
    return sorted(n for n in names if places.BACKUP_NAME_RE.match(n)
                  and not os.path.islink(os.path.join(folder, n)) and os.path.isfile(os.path.join(folder, n)))


def prune_backups(env, game_key):
    """Keep the oldest backup of the game for ever ("Original") and the newest 10; delete the ones between.
    Returns the deleted names."""
    names = list_backup_names(env, game_key)
    if len(names) <= KEEP_NEWEST + 1:
        return []
    doomed = names[1 : len(names) - KEEP_NEWEST]
    for name in doomed:
        try:
            os.unlink(os.path.join(game_dir(env, game_key), name))
        except FileNotFoundError:
            pass
    return doomed


def configpath_of_backup(name):
    """The config name inside a backup file name (`<stamp>-<NNN>__<configpath>.yml`)."""
    return name.split("__", 1)[1][: -len(".yml")]


def suffix(configpath):
    """The install witness (D53): the timestamp suffix of a config name, the whole name without a `-`."""
    return configpath.rsplit("-", 1)[-1]


# ---- the journal (D56)


def journal_append(env, game_key, entry):
    path = journal_path(env, game_key)
    ensure_private_dir(os.path.dirname(path))
    line = (json.dumps(entry, ensure_ascii=False, sort_keys=True) + "\n").encode("utf-8")
    fd = os.open(path, os.O_WRONLY | os.O_APPEND | os.O_CREAT | os.O_CLOEXEC, 0o600)
    try:
        os.fchmod(fd, 0o600)
        os.write(fd, line)
        os.fsync(fd)
    finally:
        os.close(fd)


def journal_lines(path):
    """[(raw line, parsed dict or None)] of a journal file; a line that does not parse is kept as it is."""
    try:
        with open(path, "rb") as handle:
            raw = handle.read().decode("utf-8", errors="replace").splitlines()
    except FileNotFoundError:
        return []
    out = []
    for line in raw:
        if not line.strip():
            continue
        try:
            parsed = json.loads(line)
        except ValueError:
            parsed = None
        out.append((line, parsed if isinstance(parsed, dict) else None))
    return out


def open_begins(lines):
    """The `begin` entries that have no `done` with the same id, in file order."""
    done = {p.get("id") for _, p in lines if p and p.get("state") == "done"}
    return [p for _, p in lines if p and p.get("state") == "begin" and p.get("id") not in done]


def journal_rewrite(path, keep_lines):
    tmp = path + ".lco.tmp"
    fd = os.open(tmp, os.O_WRONLY | os.O_CREAT | os.O_TRUNC | os.O_CLOEXEC, 0o600)
    try:
        os.fchmod(fd, 0o600)
        os.write(fd, "".join(line + "\n" for line in keep_lines).encode("utf-8"))
        os.fsync(fd)
    finally:
        os.close(fd)
    os.replace(tmp, path)


def journal_compact(env, game_key):
    """Keep a journal short: past JOURNAL_COMPACT_AT lines, keep every open begin and the newest
    JOURNAL_KEEP_LINES lines. Runs under the game lock."""
    path = journal_path(env, game_key)
    lines = journal_lines(path)
    if len(lines) <= JOURNAL_COMPACT_AT:
        return
    open_ids = {p.get("id") for p in open_begins(lines)}
    tail = lines[-JOURNAL_KEEP_LINES:]
    keep = [raw for raw, p in lines if p and p.get("state") == "begin" and p.get("id") in open_ids]
    keep += [raw for raw, _ in tail if raw not in keep]
    journal_rewrite(path, keep)


# ---- writing a game file the way restore does it (spec 4.4 restore step 8)


def replace_file(path, data, mode, stop=None):
    """Write `<path>.lco.tmp` in the same folder with `mode`, fsync, then os.replace onto `path`.
    `stop` (tests) is called between the fsync and the rename."""
    tmp = path + ".lco.tmp"
    fd = os.open(tmp, os.O_WRONLY | os.O_CREAT | os.O_TRUNC | os.O_CLOEXEC, mode & 0o7777)
    try:
        os.fchmod(fd, mode & 0o7777)
        view = memoryview(data)
        while view:
            view = view[os.write(fd, view):]
        os.fsync(fd)
    finally:
        os.close(fd)
    if stop is not None:
        stop()
    os.replace(tmp, path)
    dir_fd = os.open(os.path.dirname(path), os.O_RDONLY | os.O_CLOEXEC)
    try:
        os.fsync(dir_fd)
    finally:
        os.close(dir_fd)

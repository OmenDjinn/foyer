# SPDX-License-Identifier: GPL-3.0-only
"""Shared code of the helper tests: throwaway Lutris worlds and a runner for the helper.

A World is a folder under the test fixture (so it lies under the fixture's `.lco-fixture` marker) with its
own HOME, XDG_* folders, Lutris data folder (a pga.db made by Lutris's own `schema.syncdb`, game files from
`helper/tests/fixtures/` or from the gate's `build_fixture.py --yml-shapes`) and console folder. The helper
runs in it as the console runs it: `python3 -I lco_lutris_helper.py`, one JSON request on stdin. Code of
Lutris that a test runs itself (a stale save, `rename_config`, an uninstall) runs in a child process with
the world's environment and a cache of its own, so the helper's cache rules can be checked."""

import importlib.util
import json
import os
import shutil
import signal
import sqlite3
import subprocess
import sys
import tempfile
import threading
import time

HERE = os.path.dirname(os.path.realpath(__file__))
HELPER_DIR = os.path.dirname(HERE)
HELPER = os.path.join(HELPER_DIR, "lco_lutris_helper.py")
AUDIT_RUN = os.path.join(HERE, "audit_run.py")
FIXTURES = os.path.join(HERE, "fixtures")
EXPECTED = os.path.join(FIXTURES, "expected")
GOLDEN = os.path.join(HERE, "golden")
PYTHON = "/usr/bin/python3" if os.path.exists("/usr/bin/python3") else sys.executable
EPOCH = 1795210000  # the config-name suffix of every fixture game (the gate's --epoch)
CALL_TIMEOUT = 60

sys.path.insert(0, HELPER_DIR)
from lco_helper import mask, places  # noqa: E402,F401  (no Lutris import)


def fixture_root():
    """The test fixture folder (the one with the marker): LGUI_FIXTURE inside isolate.sh, else the
    marker folder of HOME (the guard already checked that one exists)."""
    fx = os.environ.get("LGUI_FIXTURE")
    if fx and os.path.isfile(os.path.join(fx, places.MARKER)):
        return os.path.realpath(fx)
    return places.find_marker(os.environ["HOME"])[0]


FX = fixture_root()
WORLDS = os.path.join(FX, "helper-worlds")
SHAPES_JSON = os.path.join(FX, "yml-shapes", "shapes.json")


def game_key(n):
    return "g1-%016x" % n


def sha256_file(path):
    import hashlib

    with open(path, "rb") as handle:
        return hashlib.sha256(handle.read()).hexdigest()


def read_bytes(path):
    with open(path, "rb") as handle:
        return handle.read()


def read_text(path):
    with open(path, encoding="utf-8") as handle:
        return handle.read()


def touch(path):
    with open(path, "w", encoding="utf-8"):
        pass


def jsonl(path):
    return [json.loads(line) for line in read_text(path).splitlines() if line.strip()]


def real_lutris_dir():
    spec = importlib.util.find_spec("lutris")
    return list(spec.submodule_search_locations)[0]


def gate_shapes():
    """{shape: entry of yml-shapes/shapes.json} of the gate's fixture, or {} when it was built without them."""
    try:
        with open(SHAPES_JSON, encoding="utf-8") as handle:
            return json.load(handle)
    except FileNotFoundError:
        return {}


class Result:
    def __init__(self, rc, stdout, stderr):
        self.rc = rc
        self.stdout = stdout
        self.stderr = stderr
        lines = [line for line in stdout.splitlines() if line.startswith("LCO1 ")]
        self.reply_lines = lines
        self.reply = json.loads(lines[-1][5:]) if lines else None

    @property
    def code(self):
        return (self.reply or {}).get("code")

    def __repr__(self):
        return "Result(rc=%r, reply=%r, stderr=...%s)" % (self.rc, self.reply, self.stderr[-600:])


class Proc:
    """A helper started in the background (the stop tests). Its stderr lines are collected on a thread;
    wait_phase waits on a condition, never on a fixed sleep."""

    def __init__(self, popen):
        self.popen = popen
        self.lines = []
        self.cond = threading.Condition()
        self.stdout = ""
        self.reader = threading.Thread(target=self._read, daemon=True)
        self.reader.start()

    def _read(self):
        for raw in self.popen.stderr:
            with self.cond:
                self.lines.append(raw.decode("utf-8", errors="replace").rstrip("\n"))
                self.cond.notify_all()
        with self.cond:
            self.lines.append(None)
            self.cond.notify_all()

    def phases(self):
        out = []
        for line in self.lines:
            if line and line.startswith("LCO1 "):
                try:
                    out.append(json.loads(line[5:]))
                except ValueError:
                    pass
        return out

    def wait_phase(self, name, timeout=CALL_TIMEOUT, at=None):
        def seen():
            ended = None in self.lines
            hit = any(p.get("phase") == name and (at is None or p.get("at") == at) for p in self.phases())
            return hit or ended

        with self.cond:
            self.cond.wait_for(seen, timeout)
            return any(p.get("phase") == name and (at is None or p.get("at") == at) for p in self.phases())

    def kill(self):
        os.kill(self.popen.pid, signal.SIGKILL)
        self.popen.wait(timeout=CALL_TIMEOUT)
        self.reader.join(timeout=CALL_TIMEOUT)
        self.popen.stdout.close()
        self.popen.stderr.close()

    def finish(self):
        out = self.popen.stdout.read().decode("utf-8", errors="replace")
        rc = self.popen.wait(timeout=CALL_TIMEOUT)
        self.reader.join(timeout=CALL_TIMEOUT)
        self.popen.stdout.close()
        self.popen.stderr.close()
        return Result(rc, out, "\n".join(line for line in self.lines if line is not None))


_TEMPLATE = None


def _template_pga():
    """One empty pga.db made by Lutris's own schema code, copied into every world."""
    global _TEMPLATE
    if _TEMPLATE and os.path.exists(_TEMPLATE):
        return _TEMPLATE
    world = World("template", with_pga=False)
    world.lutris("from lutris.database import schema\nschema.syncdb()\n")
    _TEMPLATE = os.path.join(WORLDS, "template-pga-%s.db" % os.path.basename(world.root))
    shutil.copyfile(world.pga, _TEMPLATE)
    return _TEMPLATE


class World:
    def __init__(self, name, base=None, marker=None, with_pga=True, system=True):
        base = base or WORLDS
        os.makedirs(base, exist_ok=True)
        self.root = tempfile.mkdtemp(prefix=name + "-", dir=base)
        if marker is not None:
            with open(os.path.join(self.root, places.MARKER), "w", encoding="utf-8") as handle:
                handle.write(marker)
        self.home = os.path.join(self.root, "home")
        self.data = os.path.join(self.root, "data")
        self.config = os.path.join(self.root, "config")
        self.cache = os.path.join(self.root, "cache")
        self.state = os.path.join(self.root, "state")
        self.lutris_dir = os.path.join(self.data, "lutris")
        self.games = os.path.join(self.lutris_dir, "games")
        self.runners = os.path.join(self.lutris_dir, "runners")
        self.console = os.path.join(self.data, "lutris-console")
        self.pga = os.path.join(self.lutris_dir, "pga.db")
        self.bench = os.path.join(self.root, "bench")
        for folder in (self.home, self.config, self.cache, self.state, self.games, self.runners, self.bench):
            os.makedirs(folder, exist_ok=True)
        if system:
            self.put(os.path.join(self.lutris_dir, "system.yml"), self.fixture_text("system.yml"))
            self.put(os.path.join(self.runners, "wine.yml"), self.fixture_text("runners/wine.yml"))
        if with_pga:
            shutil.copyfile(_template_pga(), self.pga)

    # ---- files

    @staticmethod
    def put(path, text, mode=None):
        os.makedirs(os.path.dirname(path), exist_ok=True)
        data = text.encode("utf-8") if isinstance(text, str) else text
        with open(path, "wb") as handle:
            handle.write(data)
        if mode is not None:
            os.chmod(path, mode)

    def fixture_text(self, rel):
        with open(os.path.join(FIXTURES, rel), encoding="utf-8") as handle:
            return handle.read().replace("@FX@", self.root)

    def expected_text(self, shape, fx=None):
        with open(os.path.join(EXPECTED, shape + ".yml"), encoding="utf-8") as handle:
            return handle.read().replace("@FX@", fx or self.root)

    def game_file(self, configpath):
        return os.path.join(self.games, configpath + ".yml")

    def read(self, configpath):
        with open(self.game_file(configpath), "rb") as handle:
            return handle.read()

    def sha(self, configpath):
        return sha256_file(self.game_file(configpath))

    def backup_dir(self, key):
        return os.path.join(self.console, "backups", "games", key)

    def backups(self, key):
        try:
            return sorted(os.listdir(self.backup_dir(key)))
        except FileNotFoundError:
            return []

    def journal_path(self, key):
        return os.path.join(self.console, "backups", "journal", key + ".jsonl")

    def journal(self, key):
        try:
            with open(self.journal_path(key), encoding="utf-8") as handle:
                return [json.loads(line) for line in handle if line.strip()]
        except FileNotFoundError:
            return []

    def listing(self, leave_out=()):
        """Every path under the world with its size and mtime, except the subtrees in `leave_out`."""
        out = {}
        for folder, dirs, files in os.walk(self.root):
            rel = os.path.relpath(folder, self.root)
            if any(rel == s or rel.startswith(s + "/") for s in leave_out):
                dirs[:] = []
                continue
            for name in dirs + files:
                path = os.path.join(folder, name)
                if os.path.relpath(path, self.root) in leave_out:
                    continue
                st = os.lstat(path)
                out[os.path.relpath(path, self.root)] = (st.st_size, st.st_mtime_ns) if name in files else "dir"
        return out

    # ---- games

    def add_game(self, game_id, runner, shape=None, text=None, installed=1, slug=None, name=None, configpath=None):
        """A game row and its yml (from helper/tests/fixtures/<shape>.yml, or `text`). Returns the configpath."""
        name = name or "Test %d" % game_id
        slug = slug or "test-%d" % game_id
        configpath = configpath if configpath is not None else "%s-%d" % (slug, EPOCH)
        if shape is not None:
            text = self.fixture_text(shape + ".yml")
        if text is not None and configpath:
            self.put(self.game_file(configpath), text)
        conn = sqlite3.connect(self.pga)
        try:
            conn.execute(
                "INSERT INTO games (id, name, slug, runner, platform, installed, configpath, directory, installed_at)"
                " VALUES (?, ?, ?, ?, 'Linux', ?, ?, ?, ?)",
                (game_id, name, slug, runner, installed, configpath, self.bench, EPOCH),
            )
            conn.commit()
        finally:
            conn.close()
        return configpath

    def add_shape(self, shape):
        """A game of the gate's --yml-shapes set: its row and a copy of its game file (same id, configpath)."""
        entry = gate_shapes()[shape]
        with open(entry["game_file"], "rb") as handle:
            data = handle.read()
        self.add_game(entry["id"], entry["runner"], text=data, slug=entry["configpath"].rsplit("-", 1)[0],
                      configpath=entry["configpath"])
        return entry

    def set_row(self, game_id, **fields):
        conn = sqlite3.connect(self.pga)
        try:
            for key, value in fields.items():
                conn.execute("UPDATE games SET %s = ? WHERE id = ?" % key, (value, game_id))
            conn.commit()
        finally:
            conn.close()

    # ---- running

    def env(self, **extra):
        env = {k: v for k, v in os.environ.items() if not k.startswith("LCO_")}
        env.update(HOME=self.home, XDG_DATA_HOME=self.data, XDG_CONFIG_HOME=self.config,
                   XDG_CACHE_HOME=self.cache, XDG_STATE_HOME=self.state, LCO_TEST_MODE="1")
        env.update({k: str(v) for k, v in extra.items() if v is not None})
        return env

    def command(self, audit_log=None):
        if audit_log:
            return [PYTHON, "-I", AUDIT_RUN, audit_log, HELPER]
        return [PYTHON, "-I", HELPER]

    def request(self, req, extra_env=None, audit_log=None, root=True):
        req = dict(req)
        if root and "root" not in req and req.get("method") != "info":
            req["root"] = self.lutris_dir
        proc = subprocess.run(self.command(audit_log), input=json.dumps(req).encode("utf-8"),
                              capture_output=True, env=self.env(**(extra_env or {})), timeout=CALL_TIMEOUT)
        return Result(proc.returncode, proc.stdout.decode("utf-8", errors="replace"),
                      proc.stderr.decode("utf-8", errors="replace"))

    def call(self, method, extra_env=None, audit_log=None, **fields):
        fields["method"] = method
        return self.request(fields, extra_env=extra_env, audit_log=audit_log)

    def spawn(self, method, extra_env=None, **fields):
        fields["method"] = method
        fields.setdefault("root", self.lutris_dir)
        popen = subprocess.Popen(self.command(), stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                                 stderr=subprocess.PIPE, env=self.env(**(extra_env or {})))
        popen.stdin.write(json.dumps(fields).encode("utf-8"))
        popen.stdin.close()
        return Proc(popen)

    def apply(self, lutris_id, key, changes, expect=None, configpath=None, extra_env=None, **more):
        if expect is None:
            expect = self.sha(configpath)
        return self.call("apply", lutris_id=lutris_id, game_key=key, expect={"sha256": expect}, changes=changes,
                         extra_env=extra_env, **more)

    def schema(self, lutris_id):
        return self.call("schema", lutris_id=lutris_id)

    def lutris(self, code, check=True):
        """Run Lutris's own code in this world (never the helper's cache: the test has its own)."""
        prelude = ("import gi\ngi.require_version('Gtk', '3.0')\ngi.require_version('Gdk', '3.0')\n"
                   "from lutris import settings\n"
                   "assert settings.DATA_DIR == %r, settings.DATA_DIR\n" % self.lutris_dir)
        env = self.env(XDG_CACHE_HOME=os.path.join(self.root, "test-cache"))
        proc = subprocess.run([PYTHON, "-I", "-c", prelude + code], capture_output=True, env=env,
                              timeout=CALL_TIMEOUT)
        if check and proc.returncode != 0:
            raise AssertionError("Lutris code failed: %s" % proc.stderr.decode("utf-8", errors="replace")[-2000:])
        return proc.stdout.decode("utf-8", errors="replace")

    def lutris_save(self, runner, configpath, edits=None, pops=()):
        """Lutris's own LutrisConfig load and save (what a Configure window does), with optional edits:
        {section: {key: value}}."""
        code = (
            "from lutris.config import LutrisConfig\n"
            "c = LutrisConfig(runner_slug=%r, game_config_id=%r)\n"
            "edits = %r\n"
            "targets = {'game': c.raw_game_config, 'runner': c.raw_runner_config, 'system': c.raw_system_config}\n"
            "for s, kv in edits.items():\n"
            "    targets[s].update(kv)\n"
            "for s, k in %r:\n"
            "    targets[s].pop(k, None)\n"
            "c.save()\n" % (runner, configpath, edits or {}, list(pops))
        )
        self.lutris(code)


def option(reply, section, key):
    for row in reply["options"]:
        if row["section"] == section and row["key"] == key:
            return row
    raise KeyError("%s.%s" % (section, key))


def make_stub(folder, body):
    """A stand-in `lutris` package for LCO_HELPER_PYPATH (tests only): `body` runs in the package's
    __init__; REAL_INIT() then runs the real package's __init__ with the real folder as its path."""
    pkg = os.path.join(folder, "lutris")
    os.makedirs(pkg, exist_ok=True)
    real = real_lutris_dir()
    text = (
        "import os, sys\n"
        "__path__ = [%r]\n"
        "def REAL_INIT():\n"
        "    path = os.path.join(%r, '__init__.py')\n"
        "    with open(path, encoding='utf-8') as handle:\n"
        "        exec(compile(handle.read(), path, 'exec'), globals())\n"
        "%s\n" % (real, real, body)
    )
    with open(os.path.join(pkg, "__init__.py"), "w", encoding="utf-8") as handle:
        handle.write(text)
    return folder


def wait_until(predicate, timeout=CALL_TIMEOUT, interval=0.02):
    """Poll a condition (a file that another process writes); fails the test on timeout."""
    deadline = time.monotonic() + timeout
    while time.monotonic() < deadline:
        if predicate():
            return True
        time.sleep(interval)
    return predicate()

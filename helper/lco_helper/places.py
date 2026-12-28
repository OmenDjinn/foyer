# SPDX-License-Identifier: GPL-3.0-only
"""Folders, the marker lookup of spec 4.9 and test mode. Nothing here imports Lutris.

The console's folder is `$XDG_DATA_HOME/lutris-console` (default `~/.local/share/lutris-console`), the
same rule as `lco_core::categories::backup_dir()`. The helper keeps there: `backups/games/<game_key>/`
(the yml backups), `backups/locks/<game_key>.lock` (the per-game lock), `backups/journal/<game_key>.jsonl`
(the save journal) and `helper-cache/` (its own XDG_CACHE_HOME, so importing Lutris never creates
`~/.cache/lutris` or appends to the live `lutris.log`)."""

import os
import pwd
import re

MARKER = ".lco-fixture"
FIXTURE_ID_MIN = 900000
GAME_KEY_RE = re.compile(r"^g1-[0-9a-f]{16}$")
BACKUP_NAME_RE = re.compile(r"^[0-9]{8}T[0-9]{6}Z-[0-9]{3}__[A-Za-z0-9._-]+\.yml$")


def _abs_env(env, name, default):
    value = env.get(name) or ""
    return value if os.path.isabs(value) else default


def home(env):
    return env.get("HOME") or passwd_home() or "/"


def data_home(env):
    return _abs_env(env, "XDG_DATA_HOME", os.path.join(home(env), ".local", "share"))


def config_home(env):
    return _abs_env(env, "XDG_CONFIG_HOME", os.path.join(home(env), ".config"))


def console_dir(env):
    return os.path.join(data_home(env), "lutris-console")


def helper_cache(env):
    return os.path.join(console_dir(env), "helper-cache")


def lutris_config_dir(env):
    """`~/.config/lutris`: Lutris switches to it (an empty config) as soon as it exists, so the helper never
    creates it and stops when it appears (spec 4.4)."""
    return os.path.join(config_home(env), "lutris")


def backups(env):
    return os.path.join(console_dir(env), "backups")


def passwd_home():
    try:
        return pwd.getpwuid(os.getuid()).pw_dir
    except KeyError:
        return None


def find_marker(path, passwd=None):
    """The one marker lookup (spec 4.9, the Rust `lco_core::policy::find_marker`): `path` made absolute with
    realpath (a missing path has no marker), then the path and each parent, nearest first; the first folder
    that holds a regular file `.lco-fixture` (not a link) is the marker folder. The walk stops before the
    passwd home or any folder above it, and before `/`. Returns (folder, copy) or None; `copy` is true when
    the marker file has the word `mode=copy`."""
    if not path or not os.path.exists(path):
        return None
    cur = os.path.realpath(path)
    home_dir = passwd if passwd is not None else passwd_home()
    home_real = os.path.realpath(home_dir) if home_dir else None
    while True:
        parent = os.path.dirname(cur)
        if parent == cur:
            return None  # `/`
        if home_real is not None and (home_real == cur or home_real.startswith(cur.rstrip("/") + "/")):
            return None  # the passwd home or a folder above it
        f = os.path.join(cur, MARKER)
        if os.path.isfile(f) and not os.path.islink(f):
            try:
                with open(f, encoding="utf-8", errors="replace") as handle:
                    copy = "mode=copy" in handle.read().split()
            except OSError:
                copy = False
            return (cur, copy)
        cur = parent


def test_mode(env):
    """The console's test-mode rule (`lco_desktop::fakes_required`): LCO_TEST_MODE is 1 or true, or the
    sandbox variable LGUI_FIXTURE is set."""
    value = (env.get("LCO_TEST_MODE") or "").strip().lower()
    return value in ("1", "true") or bool(env.get("LGUI_FIXTURE"))


def hooks_allowed(env, root=None):
    """The test-only injection variables (LCO_HELPER_STOP, LCO_HELPER_FAIL, LCO_HELPER_PYPATH and the
    rest) count only in test mode and when the console's folder, and the root when the call has one, lie
    under a marker. Anywhere else they are ignored."""
    if not test_mode(env):
        return False
    if find_marker(console_dir(env)) is None and find_marker(data_home(env)) is None:
        return False
    return root is None or find_marker(root) is not None

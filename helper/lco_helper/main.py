# SPDX-License-Identifier: GPL-3.0-only
"""stdin (one JSON request) to one `LCO1 <json>` line on stdout.

Order matters: the helper's own XDG_CACHE_HOME is set and the real stdout is moved aside BEFORE anything
imports gi or Lutris (importing Lutris creates `<cache>/lutris/lutris.log` and logs to it, `L/util/log.py`;
with the helper's own cache the import never touches `~/.cache/lutris`). Only XDG_CACHE_HOME is changed;
the rest of the session environment stays (some option flags depend on DISPLAY)."""

import json
import os
import sys
import traceback

from . import methods, places, store
from .wire import EXIT_CRASH, EXIT_OK, EXIT_REFUSED, Refusal, Wire

MAX_REQUEST = 4 * 1024 * 1024
CALLS = ("info", "schema", "apply", "restore", "list-backups", "journal", "option-table", "global-schema", "global-apply")


def _read_request():
    raw = sys.stdin.buffer.read(MAX_REQUEST + 1)
    if len(raw) > MAX_REQUEST:
        raise Refusal("bad-value", "the request is too large", key="request", expected="at most 4 MiB")
    try:
        req = json.loads(raw.decode("utf-8") or "{}")
    except ValueError as err:
        raise Refusal("bad-value", "the request is not JSON: %s" % err, key="request", expected="JSON")
    if not isinstance(req, dict):
        raise Refusal("bad-value", "the request is not an object", key="request", expected="an object")
    method = req.get("method")
    if method not in CALLS:
        raise Refusal("bad-value", "unknown method %r" % (method,), key="method", expected=" | ".join(CALLS))
    return req


def run():
    env = os.environ
    wire = Wire()
    store.ensure_private_dir(places.helper_cache(env))
    os.environ["XDG_CACHE_HOME"] = places.helper_cache(env)
    config_dir_existed = os.path.lexists(places.lutris_config_dir(env))
    wire.take_stdout()
    try:
        req = _read_request()
        method = req["method"]
        root = req.get("root") if isinstance(req.get("root"), str) else None
        hooks = places.hooks_allowed(env, root)
        extra = env.get("LCO_HELPER_PYPATH") if hooks else None
        try:
            lutris, settings = methods.lutris_side.import_lutris(extra)
        except Exception as err:  # ImportError, a gi version clash, an error inside Lutris's import
            cause = ("%s: %s" % (type(err).__name__, err)).strip()
            if method == "info":
                wire.reply(methods.info(env, cause=cause))
                return EXIT_OK
            raise Refusal("import-failed", "import lutris failed: %s" % cause)
        if method == "info":
            wire.reply(methods.info(env, lutris, settings))
            return EXIT_OK
        ctx = methods.Ctx(env, lutris, settings, hooks, config_dir_existed)
        handler = {
            "schema": methods.schema,
            "apply": methods.apply,
            "restore": methods.restore,
            "list-backups": methods.list_backups,
            "journal": methods.journal,
            "option-table": methods.option_table,
            "global-schema": methods.global_schema,
            "global-apply": methods.global_apply,
        }[method]
        result = handler(ctx, req)
        ctx.guard_config_dir()
        wire.reply(result)
        return EXIT_OK
    except Refusal as refusal:
        wire.reply(refusal.reply())
        return EXIT_REFUSED
    except Exception as err:  # a bug: the cause on stderr, one reply line all the same
        traceback.print_exc(file=sys.stderr)
        wire.reply({"error": "%s: %s" % (type(err).__name__, err), "code": "internal"})
        return EXIT_CRASH

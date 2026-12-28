# SPDX-License-Identifier: GPL-3.0-only
"""Run the helper with a Python audit hook (tests only): `python3 -I audit_run.py LOG HELPER`.

Every `open` (builtins.open, io.open, os.open), socket, subprocess and sqlite3.connect event of the helper
run is written to LOG as one JSON line, so a test can show that no path under `steamgrid` is opened and that
no network call is made (spec 10.1 `helper_never_reads_steamgrid`, `helper_no_network`)."""

import json
import runpy
import sys

LOG = open(sys.argv[1], "a", encoding="utf-8")  # opened before the hook, so writing to it is not an event
WATCH = ("open", "os.listdir", "os.scandir", "sqlite3.connect", "subprocess.Popen", "os.system", "os.exec")


def _plain(value):
    if isinstance(value, bytes):
        return value.decode("utf-8", errors="replace")
    if isinstance(value, (str, int, float, bool)) or value is None:
        return value
    return repr(value)


def hook(event, args):
    if event in WATCH or event.startswith("socket."):
        LOG.write(json.dumps({"event": event, "args": [_plain(a) for a in args]}) + "\n")
        LOG.flush()


sys.addaudithook(hook)
helper = sys.argv[2]
sys.argv = [helper]
runpy.run_path(helper, run_name="__main__")

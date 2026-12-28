# SPDX-License-Identifier: GPL-3.0-only
"""Import this FIRST in every helper/tests/test_*.py (spec 4.9, 10.7; tests/lint/helper_guard.sh checks the
position). It ends the process at import unless HOME and every XDG_*_HOME resolve to a path equal to or
below a folder that the marker lookup finds (a `.lco-fixture` file, the walk of spec 4.9, the helper's own
`places.find_marker`) and that folder is not the passwd home. Lutris and the helper create `~/.cache/lutris`
and `lutris.log` at import, so a check after `from lutris ...` would come too late.

It uses os._exit, not sys.exit: unittest's loader catches SystemExit from an import and runs the rest."""

import os
import sys

_HERE = os.path.dirname(os.path.realpath(__file__))
sys.path.insert(0, os.path.dirname(_HERE))

from lco_helper import places  # noqa: E402  (os, pwd and re only; imports nothing of Lutris)


def _inside_marker(path):
    if not path:
        return False
    marker = places.find_marker(path)
    if marker is None:
        return False
    folder = marker[0]
    home = places.passwd_home()
    if home and os.path.realpath(home) == folder:
        return False
    real = os.path.realpath(path)
    return real == folder or real.startswith(folder.rstrip("/") + "/")


def _check():
    names = ["HOME"] + sorted(k for k in os.environ if k.startswith("XDG_") and k.endswith("_HOME"))
    for name in names:
        value = os.environ.get(name)
        if name == "HOME" and not value:
            return "HOME is not set"
        if value and not _inside_marker(value):
            return "%s=%s is not inside a %s folder" % (name, value, places.MARKER)
    return None


_why = _check()
if _why is not None:
    sys.stderr.write("helper tests: refusing to run: %s (run them through make helper-test)\n" % _why)
    sys.stderr.flush()
    os._exit(3)

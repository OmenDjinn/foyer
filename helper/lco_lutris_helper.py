#!/usr/bin/python3
# SPDX-License-Identifier: GPL-3.0-only
"""lutris-console's Properties helper (spec 4.4). Run as `python3 -I lco_lutris_helper.py` with one JSON
request on stdin; it prints one line `LCO1 <json>` on stdout and exits 0 (a reply), 2 (a refusal with a
code) or 1 (a bug). It imports Lutris (GPL-3.0-only), so it is a separate process. See README."""

import os
import sys

# Our folder goes LAST: Lutris finds its data folder from sys.path[0] (`L/util/datapath.py`), which must stay
# the interpreter's own entry. With -I the script's folder is not on the path; without it, it is removed.
HERE = os.path.dirname(os.path.realpath(__file__))
sys.path[:] = [p for p in sys.path if os.path.realpath(p or ".") != HERE] + [HERE]

from lco_helper.main import run  # noqa: E402

if __name__ == "__main__":
    sys.exit(run())

# SPDX-License-Identifier: GPL-3.0-only
"""The lutris-console Properties helper (spec 4.4): reads and writes a game's Lutris settings file with
Lutris's own code. It imports Lutris (GPL-3.0-only), so it runs as its own process, one per call.

Modules: wire (LCO1 framing), places (folders, the marker lookup, test mode), store (lock, backups,
journal), mask (secret masking, D40), pga (read-only pga.db), lutris_side (everything that imports
Lutris), methods (the calls), main (stdin to reply)."""

HELPER_VERSION = "1.0.0"

# Lutris versions the fixture tests of `schema` (a wine, a linux and a steam game) passed on (spec 4.4,
# "Version check"). Any other version still runs; `info.tested` is then false and the console shows a banner.
TESTED_LUTRIS = ("0.5.22", "0.5.23")

#!/usr/bin/env python3
"""Writes the recorded PresentMon sessions the picture net's last steps look at (n62 and up).

    python3 -I make_sessions.py OUT-DIR

OUT-DIR gets six capture files (pmcap-<game>-yyMMdd-HHmmss.csv, local time, and the run is TZ=UTC) and the
index `sessions.json` the console keeps for the sessions it recorded itself. Three sessions are of fixture
game 900003 "Blue Harbor", two of 900002 "Alpha Strike" and one of "Mystery Quest", which the library does not
know (no key in the index: the game gets the picture of its first letter). Fixed values and fixed seeds: the
same files every time. The net's clock is LCO_FROZEN_NOW=1795210000 (2026-11-20 21:26:40 UTC).
"""
import json
import os
import random
import sys
from datetime import datetime, timezone

# file stamp (UTC), game key, game name, seconds, frame time (ms) mean, jitter (ms), hitch every N frames
SESSIONS = [
    ("2026-11-20 18:40:00", "900003", "Blue Harbor", 50, 16.67, 0.25, 0),
    ("2026-11-19 21:10:00", "900003", "Blue Harbor", 45, 16.67, 1.1, 190),
    ("2026-11-17 20:00:00", "900003", "Blue Harbor", 40, 22.5, 3.0, 70),
    ("2026-11-20 12:05:00", "900002", "Alpha Strike", 48, 8.33, 0.6, 240),
    ("2026-11-18 22:30:00", "900002", "Alpha Strike", 42, 10.4, 2.2, 90),
    ("2026-11-16 15:45:00", "", "Mystery Quest", 36, 33.3, 0.8, 0),
]


def one(path, game, secs, mean, jitter, hitch, seed):
    rnd = random.Random(seed)
    head = "Application,ProcessID,SwapChainAddress,PresentRuntime,PresentMode,TimeInSeconds,MsBetweenPresents,MsBetweenDisplayChange"
    rows = [head]
    t, n = 0.0, 0
    exe = game.replace(" ", "") + ".exe"
    while t < secs:
        n += 1
        ms = mean + rnd.uniform(-jitter, jitter)
        if hitch and n % hitch == 0:
            ms += mean * 3.5
        ms = max(ms, 1.0)
        t += ms / 1000.0
        rows.append("%s,4242,0xAAA,DXGI,Hardware: Independent Flip,%.6f,%.4f,%.4f" % (exe, t, ms, ms))
    with open(path, "w", newline="") as f:
        f.write("\n".join(rows) + "\n")


def main():
    out = sys.argv[1]
    os.makedirs(out, exist_ok=True)
    index = {}
    for i, (stamp, key, game, secs, mean, jitter, hitch) in enumerate(SESSIONS):
        at = datetime.strptime(stamp, "%Y-%m-%d %H:%M:%S").replace(tzinfo=timezone.utc)
        name = "pmcap-%s-%s.csv" % (game, at.strftime("%y%m%d-%H%M%S"))
        one(os.path.join(out, name), game, secs, mean, jitter, hitch, 1000 + i)
        if key:
            start = int(at.timestamp())
            index[name] = {"key": key, "name": game, "limit": "", "started": start, "ended": start + secs}
    with open(os.path.join(out, "sessions.json"), "w") as f:
        json.dump({"v": 1, "sessions": index}, f, indent=1, sort_keys=True)
        f.write("\n")


main()

#!/usr/bin/env python3
"""Seed the console's download records for the picture net: `<fixture>/data/lutris-console/downloads.json`, the file
`lco_services::downloads` keeps between runs. A hidden run is a trial: it goes on with nothing, so the active one is
shown as waiting with what it has, the finished ones as they were. Sizes and times are fixed: the pictures do not move."""
import json
import pathlib
import sys

fx = pathlib.Path(sys.argv[1])
out = fx / "data/lutris-console/downloads.json"
out.parent.mkdir(parents=True, exist_ok=True)
MB = 1024 * 1024
records = [
    {"id": "seed-active", "name": "Cyber Engine Tweaks 1.35.0", "detail": "Cyberpunk 2077 · Nexus Mods",
     "url": "https://example.invalid/cet.zip", "dir": "/x/Downloads/Foyer/Cyberpunk 2077", "path": "/x/Downloads/Foyer/Cyberpunk 2077/cet.zip",
     "art": "", "state": "active", "total": 48 * MB, "done": 19 * MB, "speed": 3 * MB, "error": "",
     "added_at": 1795209000, "finished_at": 0},
    {"id": "seed-done", "name": "Vortex-less HD Reworked Project", "detail": "Cyberpunk 2077 · Nexus Mods",
     "url": "https://example.invalid/hd.zip", "dir": "/x/Downloads/Foyer/Cyberpunk 2077", "path": "/x/Downloads/Foyer/Cyberpunk 2077/hd.zip",
     "art": "", "state": "done", "total": 1288490189, "done": 1288490189, "speed": 0, "error": "",
     "added_at": 1795200000, "finished_at": 1795203000},
    {"id": "seed-failed", "name": "proton-ge-9-27.tar.gz", "detail": "Browser",
     "url": "https://example.invalid/ge.tar.gz", "dir": "/x/Downloads/Foyer", "path": "",
     "art": "", "state": "failed", "total": 0, "done": 0, "speed": 0, "error": "the server could not be reached",
     "added_at": 1795201000, "finished_at": 1795201100},
]
requests = [{"id": r["id"], "url": r["url"], "name": r["name"], "detail": r["detail"], "sub_dir": "", "file_name": "", "headers": [], "art": ""} for r in records]
out.write_text(json.dumps({"records": records, "requests": requests}))
print(out)

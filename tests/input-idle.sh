#!/bin/bash
# The SDL reader on the real SDL library, hidden (nested KWin in the isolate.sh sandbox: no /dev/input,
# so no pad is seen or opened). It must idle with at most 40 OS wake-ups a second and no CPU (measured on the thread; the old SDL wait woke
# up about 950 times a second) and still stop within half a second.
#   tests/input-idle.sh
set -u
ROOT=$(cd "$(dirname "$0")/.." && pwd); cd "$ROOT" || exit 2
O=$ROOT/target/it/input; rm -rf "$O"; mkdir -p "$O"
nice -n 15 cargo test -p lco-input --test sdl_smoke --no-run -j4 --message-format=json 2>/dev/null >"$O/build.json"
BIN=$(python3 -I -c '
import json,sys
for l in open(sys.argv[1]):
    try: m=json.loads(l)
    except Exception: continue
    if m.get("reason")=="compiler-artifact" and m.get("target",{}).get("name")=="sdl_smoke" and m.get("executable"): print(m["executable"])
' "$O/build.json" | tail -1)
[[ -x $BIN ]] || { echo "could not find the sdl_smoke test binary" >&2; exit 2; }
env -u WAYLAND_DISPLAY -u DISPLAY -u PULSE_SERVER -u PIPEWIRE_REMOTE -u DBUS_SESSION_BUS_ADDRESS \
  nice -n 15 tests/bench/run-hidden.sh --out "$O/shot.png" --size 1280x720 --delay 45 \
  -- "$BIN" --include-ignored --nocapture --test-threads=1 >"$O/run.log" 2>&1
rc=$?
cat "$O/shot.png.d/command.log" 2>/dev/null
[[ $rc -eq 0 ]] || { echo "INPUT IDLE FAIL: run-hidden exit $rc (see $O/run.log)"; exit 1; }
grep -q 'test result: ok. 3 passed' "$O/shot.png.d/command.log" || { echo "INPUT IDLE FAIL"; exit 1; }
echo "INPUT IDLE PASS"

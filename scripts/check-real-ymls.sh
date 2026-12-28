#!/bin/bash
# Manual check M1 (spec 11, 10.5 item 3: the manual half of the helper criterion), run once before L2.
#
#   scripts/check-real-ymls.sh [--folder DIR]      copies YOUR games/*.yml (read-only) and checks the copies
#   scripts/check-real-ymls.sh --from-fixture DIR  checks a fixture that exists already (tests)
#
# It copies the game files with `tests/fixture/build_fixture.py --mode copy-real` into DIR (default
# ~/.cache/lco-check-ymls; never steamgrid/, never your files themselves), then, inside
# tests/bench/isolate.sh, runs on each copy the Lutris-save round trip of the helper test
# helper_lutris_save_roundtrip_expected_diff (its code: helper/tests/hlib.py World.lutris_save, Lutris's own
# LutrisConfig load and save, in a scratch world under DIR). It prints the count it found and checked and
# each changed file:
#   known removal: <name>       only the lines `system: {}` and `null: {}` went (expected)
#   unexpected change: <name>   anything else (quoting, long lines, unicode, lists, a normalised env value)
#   not checked: <name> (...)   it could not be read, or Lutris could not save it
# (a file Lutris cannot parse is read as empty and saved as `{}`: an unexpected change)
# Its output (the count and the list) goes into the live-round record.
# Exit: 0 every file checked and only known removals; 1 a file checked 0 times, fewer checked than found, or
# an unexpected change; 2 usage or a folder without the .lco-fixture marker.
set -u
HERE=$(cd "$(dirname "$(readlink -f "$0")")" && pwd)
ROOT=$(cd "$HERE/.." && pwd)
usage="usage: scripts/check-real-ymls.sh [--folder DIR] | --from-fixture DIR"
DIR=$HOME/.cache/lco-check-ymls FROM=0
case $# in
  0) ;;
  2) case $1 in --folder) DIR=$2 ;; --from-fixture) DIR=$2 FROM=1 ;; *) echo "$usage" >&2; exit 2 ;; esac ;;
  *) echo "$usage" >&2; exit 2 ;;
esac
[[ $DIR == /* ]] || { echo "check-real-ymls.sh: DIR must be an absolute path" >&2; exit 2; }
SESSION_UNSET=(-u WAYLAND_DISPLAY -u DISPLAY -u PULSE_SERVER -u PIPEWIRE_REMOTE -u DBUS_SESSION_BUS_ADDRESS)
if [[ $FROM -eq 0 ]]; then
  env "${SESSION_UNSET[@]}" python3 -I "$ROOT/tests/fixture/build_fixture.py" "$DIR" --mode copy-real --force >"$DIR.build.log" 2>&1 \
    || { echo "check-real-ymls.sh: the copy failed, see $DIR.build.log" >&2; exit 1; }
fi
[[ -f $DIR/.lco-fixture ]] || { echo "check-real-ymls.sh: $DIR has no .lco-fixture marker (not a fixture)" >&2; exit 2; }

read -r -d '' CHECK <<'PY'
import difflib, os, re, shutil, sqlite3, sys, urllib.parse

sys.path.insert(0, sys.argv[1])
import hlib  # noqa: E402  (helper/tests/hlib.py: the helper tests' worlds; FX is this fixture)

src = os.path.join(hlib.FX, "data", "lutris", "games")
found = sorted(f for f in os.listdir(src) if f.endswith(".yml")) if os.path.isdir(src) else []
runner = {}
pga = os.path.join(hlib.FX, "data", "lutris", "pga.db")
if os.path.exists(pga):
    db = sqlite3.connect("file:" + urllib.parse.quote(pga, safe="/") + "?mode=ro&immutable=1", uri=True)
    runner = {cp: r for cp, r in db.execute("SELECT configpath, runner FROM games") if cp}
KNOWN = re.compile(r"^(system|null): \{\}$")
world = hlib.World("check-real-ymls", with_pga=False)
checked, report = 0, []
for name in found:
    cp = name[:-4]
    try:
        shutil.copyfile(os.path.join(src, name), world.game_file(cp))
        before = world.read(cp)
        world.lutris_save(runner.get(cp) or None, cp)
    except (AssertionError, OSError) as e:
        report.append(f"not checked: {name} ({(str(e).strip().splitlines() or [type(e).__name__])[-1][:200]})")
        continue
    checked += 1
    after = world.read(cp)
    if after == before:
        continue
    text = before.decode("utf-8", errors="replace")
    expected = "".join(l for l in text.splitlines(keepends=True) if not KNOWN.match(l.rstrip("\n")))
    if after.decode("utf-8", errors="replace") == expected:
        report.append(f"known removal: {name}")
    else:
        report.append(f"unexpected change: {name}")
        diff = difflib.unified_diff(text.splitlines(), after.decode("utf-8", errors="replace").splitlines(),
                                    "before", "after", lineterm="", n=1)
        report.extend("    " + l for l in list(diff)[:40])
print(f"found {len(found)} game files, checked {checked}")
for line in report:
    print(line)
bad = checked == 0 or checked < len(found) or any(l.startswith("unexpected") for l in report)
sys.exit(1 if bad else 0)
PY
env "${SESSION_UNSET[@]}" "$ROOT/tests/bench/isolate.sh" "$DIR" clean -- /usr/bin/python3 -I -c "$CHECK" "$ROOT/helper/tests"

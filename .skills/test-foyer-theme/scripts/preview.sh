#!/bin/bash
# Pictures of a theme in the real app, without opening a window: the console runs hidden, on a made-up library, and walks
# through the theme with the steps of a file.
#
#   preview.sh THEME-DIR [--steps FILE] [--out DIR] [--size WxH] [--bin PATH] [--motion 0..1]
#
#   THEME-DIR   the folder with theme.toml
#   --steps     the walk (default: walk.txt beside this script; keys.txt tests whether the keys arrive). Lines "MS WHAT": wait MS
#               milliseconds, then do WHAT. The words are explained at the top of walk.txt
#   --out       where the pictures go (default target/theme-preview/<id>)
#   --size      the size of the hidden screen (default 1920x1080)
#   --bin       the console (default target/release/lutris-console)
#   --motion    how much moves: 0 (default) nothing, so that pictures are still; 1 everything
#
# Needs Linux with bubblewrap (bwrap), kwin_wayland, spectacle, python3 with Pillow, and Lutris: the made-up library is
# written with Lutris's own code. Your desktop, your games and the network are not touched.
# Exit: 0 every picture was taken and every step happened; 1 something went wrong (it says what); 2 bad use.
set -u
HERE=$(cd "$(dirname "$0")" && pwd -P)
ROOT=$(cd "$HERE/../../.." && pwd -P)
STEPS=$HERE/walk.txt; OUT=; SIZE=1920x1080; BIN=$ROOT/target/release/lutris-console; MOTION=0; THEME=
die() { echo "preview.sh: $1" >&2; exit "${2:-2}"; }
while [[ $# -gt 0 ]]; do
  case $1 in
    --steps|--out|--size|--bin|--motion)
      [[ $# -ge 2 ]] || die "$1 needs a value"
      case $1 in --steps) STEPS=$2 ;; --out) OUT=$2 ;; --size) SIZE=$2 ;; --bin) BIN=$2 ;; --motion) MOTION=$2 ;; esac
      shift 2 ;;
    -*) die "unknown option $1" ;;
    *) [[ -z $THEME ]] || die "one theme at a time"; THEME=$1; shift ;;
  esac
done
[[ -n $THEME ]] || die "usage: preview.sh THEME-DIR [--steps FILE] [--out DIR] [--size WxH] [--bin PATH] [--motion 0..1]"
[[ -f $THEME/theme.toml ]] || die "no theme.toml in $THEME"
[[ -f $STEPS ]] || die "no walk at $STEPS"
[[ $SIZE =~ ^[0-9]+x[0-9]+$ ]] || die "--size wants WxH, not $SIZE"
[[ $MOTION =~ ^(0|1|0\.[0-9]+|1\.0+)$ ]] || die "--motion wants a number from 0 to 1, not $MOTION"
[[ -x $BIN ]] || die "no console at $BIN. Build it: cargo build --release -p lco-ui --bin lutris-console (docs/building.md)"
for p in bwrap kwin_wayland spectacle python3; do command -v "$p" >/dev/null || die "$p is not installed"; done
THEME=$(readlink -f "$THEME"); STEPS=$(readlink -f "$STEPS"); BIN=$(readlink -f "$BIN")
ID=$(sed -n 's/^id[[:space:]]*=[[:space:]]*"\([^"]*\)".*/\1/p' "$THEME/theme.toml" | head -1)
[[ $ID =~ ^[a-z][a-z0-9-]*$ ]] || die "theme.toml has no usable id"
BAD=$(grep -nvE '^[[:space:]]*(#|$)|^[0-9]+ [^ ]' "$STEPS" | head -3)
[[ -z $BAD ]] || die "these lines of $STEPS are not \"MS WHAT\": $BAD"
OUT=$(readlink -m "${OUT:-$ROOT/target/theme-preview/$ID}")
# the old pictures are removed: only from a folder of its own
[[ ! -e $OUT/theme.toml ]] || die "$OUT is a theme: choose another folder for the pictures"
if compgen -G "$OUT/*.png" >/dev/null && [[ ! -e $OUT/fixture.log ]]; then die "$OUT has pictures that this script did not make: choose another folder"; fi
WANT=$(grep -cE '^[0-9]+ shot [^ ]' "$STEPS")

# a theme with an error never gets as far as a picture: say what is wrong at once
CHECK=$(dirname "$BIN")/lco-theme
[[ -x $CHECK ]] || CHECK=$ROOT/target/release/lco-theme
if [[ -x $CHECK ]]; then
  SAID=$(LCO_USE_SOURCE_THEMES=1 "$CHECK" check "$THEME" 2>&1) || { grep -v screen-missing <<<"$SAID" >&2; die "the theme has errors" 1; }
else
  echo "preview.sh: no lco-theme beside the console: the theme is not checked first" >&2
fi

# everything made up lives in one new folder, removed at the end
TMP=$(mktemp -d -t foyer-theme-preview.XXXXXX) || die "cannot make a temporary folder" 1
trap 'rm -rf --one-file-system "$TMP"' EXIT
FX=$TMP/fixture; RUN=$TMP/run.png.d; EPOCH=1795210000
mkdir -p "$RUN" "$OUT"
python3 -I "$ROOT/tests/fixture/build_fixture.py" "$FX" --mode synthetic --games 40 --covers --epoch "$EPOCH" > "$OUT/fixture.log" 2>&1 \
  || die "the made-up library failed (see $OUT/fixture.log)" 1
python3 -I "$ROOT/tests/nxe-net/seed_art.py" "$FX" "$ROOT/tests/nxe-net/art" >> "$OUT/fixture.log" 2>&1 || die "the pictures failed (see $OUT/fixture.log)" 1
mkdir -p "$FX/data/lutris-console/nxe" "$FX/config/lutris-console" "$FX/themes"
cat > "$FX/data/lutris-console/nxe/settings.toml" <<T
seen = true
name = "Player One"
sounds = false
volume = 0
music-volume = 0
intro-sound = false
motion = $MOTION
avatar-moves = false
[params]
attract-wait = "off"
T
echo "theme = \"$ID\"" > "$FX/config/lutris-console/ui.toml"
# only this theme beside the library, so that a run is the same on every computer
cp -rL "$THEME" "$FX/themes/$ID" && mkdir "$FX/builtin" && cp -rL "$ROOT/themes/lco" "$FX/builtin/lco" || die "copying the theme failed" 1
# "expect Global.property=VALUE" is this script's own step: the app says the value, and the end of this script compares
sed -E 's/^([0-9]+) expect ([A-Za-z]+\.[a-z0-9-]+)=.*/\1 say \2/' "$STEPS" > "$RUN/steps"
LIMIT=$(awk '$1 ~ /^[0-9]+$/ {s += $1} END {print int(s / 1000) + 20}' "$STEPS")
env -u WAYLAND_DISPLAY -u DISPLAY -u DBUS_SESSION_BUS_ADDRESS -u PULSE_SERVER -u PIPEWIRE_REMOTE \
  "$ROOT/tests/bench/run-hidden.sh" --out "$TMP/run.png" --size "$SIZE" --fixture "$FX" --path-mode clean \
  --marker "$RUN/never" --timeout "$LIMIT" --clean-exit \
  --env "LCO_LUTRIS_DATA_DIR=$FX/data/lutris" --env "LCO_BUILTIN_THEMES=$FX/builtin" --env "LCO_THEMES_DIR=$FX/themes" \
  --env "LCO_NXE_FILES=$ROOT/nxe" --env LCO_E2E_NXE=1 --env "NXE_STEPS=$RUN/steps" --env NXE_NO_PAD=1 --env NXE_TRIAL=1 \
  --env LCO_ARIA2C=/bin/true --env "LCO_FROZEN_NOW=$EPOCH" --env "LCO_E2E_NOW=$EPOCH" --env TZ=UTC --env LANG=C.UTF-8 \
  --env LC_ALL=C.UTF-8 --env "RUST_LOG=warn,lutris_console=info,lco_nxe=info" \
  -- "$BIN" > "$OUT/run.log" 2>&1
RC=$?
sed 's/\x1b\[[0-9;]*m//g' "$RUN/command.log" > "$OUT/console.log" 2>/dev/null
rm -f "$OUT"/*.png
N=0
for f in "$RUN"/*.png; do [[ -e $f ]] || continue; mv "$f" "$OUT/"; N=$((N + 1)); done
[[ $RC == 0 ]] || { grep -E ' ERROR ' "$OUT/console.log" | head -5 >&2; die "the console did not run to the end (see $OUT/console.log and $OUT/run.log)" 1; }
MISSED=$(grep -E ' (ERROR|WARN) lco_nxe: (step |no picture|set |call )' "$OUT/console.log" | head -5)
[[ -z $MISSED ]] || { echo "$MISSED" >&2; die "a step did not happen" 1; }
[[ $N == "$WANT" ]] || die "$N pictures, the walk asks for $WANT" 1
python3 -I - "$STEPS" "$OUT/console.log" <<'PY' || die "the theme did not do what the walk expects" 1
import re, sys
want, bad = [], 0   # every value the walk asked for, in order: (line, name, value or None for a plain "say")
for no, line in enumerate(open(sys.argv[1], encoding="utf-8"), 1):
    m = re.match(r"\d+ (say|expect) (.*)", line.strip())
    if m and m[1] == "say":
        want += [(no, q.strip(), None) for q in m[2].split(",")]
    elif m:
        name, _, value = m[2].partition("=")
        want.append((no, name, value))
got = re.findall(r" lco_nxe: ([A-Za-z]+\.[a-z0-9-]+) = (?:Ok\(Value::\w+\((.*)\)\)|(.*))$", open(sys.argv[2], encoding="utf-8").read(), re.M)
for i, (no, name, value) in enumerate(want):
    have = (got[i][1].strip('"') or got[i][2]) if i < len(got) and got[i][0] == name else "nothing"
    if value is None:
        print(f"  {name} = {have}")
    elif re.sub(r"\.0$", "", have) != value:
        bad += 1
        print(f"  line {no}: {name} is \"{have}\", expected \"{value}\"", file=sys.stderr)
checks = sum(1 for w in want if w[2] is not None)
if checks:
    print(f"{checks - bad} of {checks} expectations met")
sys.exit(1 if bad else 0)
PY
echo "$N pictures in $OUT"

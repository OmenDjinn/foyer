#!/bin/bash
# The NXE picture net (one-host stage 0, tests/nxe-net/README.md): the NXE console is driven through a fixed
# walk (tests/nxe-net/steps, the NXE_STEPS harness of crates/lco-nxe/src/lib.rs) in a hidden nested KWin, on a
# made-up library (tests/fixture/build_fixture.py, synthetic, fixed seed and epoch), with its clock stopped
# (LCO_FROZEN_NOW) and every movement, sound and the avatar off (tests/nxe-net/settings.toml). Each `shot` of
# the walk is compared with tests/nxe-net/golden/<name>.png by tests/golden/compare.py.
#
#   tests/nxe-net/run.sh              walk once into target/nxe-net/run1, compare with the goldens (exit 1 on a difference)
#   tests/nxe-net/run.sh --update     walk twice, require the same pixels in both, then copy them over golden/*.png
#   tests/nxe-net/run.sh --twice      walk twice and require the same pixels in both (determinism), then compare
#   tests/nxe-net/run.sh --sources    print what the pictures are made from (golden/source.txt holds the goldens')
#   options: --bin PATH (default target/bench/release/lutris-console; lco-theme must stand beside it)
#            --only GLOB   compare (or with --update, re-baseline) only the pictures whose name matches; the walk
#                          is always whole
#            --steps FILE  another walk (a trial: with it, --update is refused)
#            --out DIR     where the runs go (default target/nxe-net)
#            --size WxH    screen size (default 1280x720; the goldens are of that size)
#            --nxe DIR     the NXE files to draw with (default nxe/, LCO_NXE_FILES): a changed copy, for a trial
#
# Nothing touches the real desktop, the real Lutris data or the network (tests/bench/run-hidden.sh). The fixture is
# built in /tmp/lco-nxe-net/run1 (and run2), a fixed path (see NET_TMP below).
# Exit: 0 all pictures match; 1 a picture differs or is missing; 2 bad use; 3 the font environment changed
# (compare.py); 4 a run failed (see its run-hidden.log), or a step of the walk did not happen.
set -u
HERE=$(cd "$(dirname "$0")" && pwd -P); ROOT=$(cd "$HERE/../.." && pwd -P)
BIN=$ROOT/target/bench/release/lutris-console; UPDATE=0; TWICE=0; SOURCES=0; ONLY='*'; STEPS=$HERE/steps; NETSTEPS=$HERE/steps; GOLDEN=$HERE/golden; SHADERS=0; SAVES=0
OUT=$ROOT/target/nxe-net; SIZE=1280x720; NXE=$ROOT/nxe
# an option that takes a value: refuse a missing one (`shift 2` on one word would loop for ever)
val() { [[ $# -ge 2 && -n $2 && $2 != --* ]] || { echo "run.sh: $1 needs a value" >&2; exit 2; }; }
while [[ $# -gt 0 ]]; do
  case $1 in
    --shaders) SHADERS=1; STEPS=$HERE/steps-shaders; NETSTEPS=$STEPS; GOLDEN=$HERE/golden-shaders; shift ;;
    --saves) SAVES=1; STEPS=$HERE/steps-saves; NETSTEPS=$STEPS; GOLDEN=$HERE/golden-saves; shift ;;
    --update) UPDATE=1; shift ;; --twice) TWICE=1; shift ;; --sources) SOURCES=1; shift ;;
    --bin) val "$@"; BIN=$(readlink -f "$2"); shift 2 ;; --only) val "$@"; ONLY=$2; shift 2 ;;
    --steps) val "$@"; STEPS=$(readlink -f "$2"); shift 2 ;; --out) val "$@"; OUT=$(readlink -m "$2"); shift 2 ;;
    --size) val "$@"; SIZE=$2; shift 2 ;; --nxe) val "$@"; NXE=$(readlink -f "$2"); shift 2 ;;
    *) echo "run.sh: unknown option $1" >&2; exit 2 ;;
  esac
done
[[ -x $BIN ]] || { echo "run.sh: no console at $BIN (cargo build --release --target-dir target/bench -p lco-ui -p lco-themes --bins)" >&2; exit 2; }
[[ -x $(dirname "$BIN")/lco-theme ]] || { echo "run.sh: no lco-theme beside $BIN" >&2; exit 2; }
[[ -f $STEPS ]] || { echo "run.sh: no walk at $STEPS" >&2; exit 2; }
[[ $UPDATE == 1 && $STEPS != "$NETSTEPS" ]] && { echo "run.sh: --update takes the net's own walk only" >&2; exit 2; }
[[ $UPDATE == 1 && $NXE != "$ROOT/nxe" ]] && { echo "run.sh: --update takes the shipped nxe/ only" >&2; exit 2; }
[[ -d $NXE/nxe ]] || { echo "run.sh: no NXE theme in $NXE/nxe" >&2; exit 2; }
[[ $UPDATE == 1 && $SIZE != 1280x720 ]] && { echo "run.sh: --update takes the goldens' size only" >&2; exit 2; }
[[ $SIZE =~ ^[0-9]+x[0-9]+$ ]] || { echo "run.sh: --size wants WxH, not $SIZE" >&2; exit 2; }
# a new golden is only written from two walks with the same pixels
[[ $UPDATE == 1 ]] && TWICE=1

# The walk's own lines: "MS WHAT" (the harness reads a bad MS as 0 and only logs an unknown WHAT, so a line
# that is not "MS WHAT" is refused here; like the harness, only a line starting with # is a comment), and how
# many pictures it takes.
BAD=$(grep -nvE '^(#|[[:space:]]*$)' "$STEPS" | grep -vE '^[0-9]+:[[:space:]]*[0-9]+ [^ ]' | head -3)
[[ -z $BAD ]] || { echo "run.sh: these lines of $STEPS are not \"MS WHAT\":" >&2; echo "$BAD" >&2; exit 2; }
WANT=$(grep -cE '^[[:space:]]*[0-9]+ shot [^ ]' "$STEPS")

# the stopped clock: the fixture's epoch (its "last played" times are a few hours to months before it)
EPOCH=1795210000
export GOLDEN_ENV=$ROOT/tests/golden/env.txt GOLDEN_HINT="tests/nxe-net/run.sh --update"
# the net's tolerance is compare.py's default; a value left in the shell must not loosen it
unset GOLDEN_MAX_PX GOLDEN_IGNORE_DIR
CMP=(python3 -I "$ROOT/tests/golden/compare.py")

# What the pictures are made from. The NXE files and the theme API library are read at run time, so a changed
# file there changes pictures without a rebuild; the binary carries the Rust side. golden/source.txt keeps the
# goldens' sums, and every run says which of them differ today (a failing picture with only the binary changed
# points at the Rust side, with only nxe/ changed at the theme).
tree_sum() { (cd "$1" && find -L . -type f -print0 | LC_ALL=C sort -z | xargs -0 sha256sum | sha256sum | cut -c1-16); }
sources() {
  echo "binary $(sha256sum < "$BIN" | cut -c1-16)"
  echo "nxe $(tree_sum "$NXE")"
  echo "themes-lco $(tree_sum "$ROOT/themes/lco")"
  echo "walk $(cat "$STEPS" "$HERE/settings.toml" "$HERE/ui.toml" | sha256sum | cut -c1-16)"
  echo "size $SIZE"
}
if [[ $SOURCES == 1 ]]; then
  echo "# What the NXE net's goldens were made from (tests/nxe-net/run.sh --update writes it; every run prints"
  echo "# the lines that differ today). Sums are the first 16 hex digits of SHA-256."
  echo "made $(date -u +%Y-%m-%dT%H:%M:%SZ) at git $(git -C "$ROOT" rev-parse --short HEAD 2>/dev/null)$(git -C "$ROOT" diff --quiet HEAD -- 2>/dev/null || echo ' plus uncommitted changes')"
  sources
  exit 0
fi

# the binary this run measures, and whether the code is newer than it (test files are not in the binary)
echo "binary: $BIN ($(date -r "$BIN" '+%Y-%m-%d %H:%M'), sha256 $(sha256sum < "$BIN" | cut -c1-16))"
NEWER=$(find "$ROOT/crates" "$ROOT/vendor" "$ROOT/Cargo.lock" -newer "$BIN" \
  \( -name '*.rs' -o -name '*.slint' -o -name 'Cargo.toml' -o -name 'Cargo.lock' \) \
  -not -path '*/tests/*' -not -path '*/benches/*' -not -name 'tests.rs' -not -name '*_tests.rs' -not -name '*_tests_*.rs' -print -quit 2>/dev/null)
[[ -n $NEWER ]] && echo "run.sh: WARNING the binary is older than ${NEWER#"$ROOT"/}: rebuild to test today's code" >&2

# the font environment first: it decides every picture, and a run takes 90 s
ENVMSG=$("${CMP[@]}" --env-check 2>&1); rc=$?
[[ $rc == 0 ]] || { echo "$ENVMSG" >&2; [[ $rc == 3 ]] && exit 3; exit 4; }

# The fixture lives at one fixed path, whatever --out is: its made-up game scripts carry their own path, so
# "Size on disk" on the game page (and anything else that shows a path or its length) is the same in every run,
# and in both walks of --twice: the second one builds its fixture anew in the same place.
# One net run at a time (the lock); the fixture of the last run stays there to look at. The folder must be a
# real folder of this user: /tmp is shared, and the script empties folders below it.
NET_TMP=/tmp/lco-nxe-net
[[ -L $NET_TMP ]] && { echo "run.sh: $NET_TMP is a link, not touching it" >&2; exit 4; }
mkdir -p "$NET_TMP" || { echo "run.sh: cannot make $NET_TMP" >&2; exit 4; }
[[ -d $NET_TMP && ! -L $NET_TMP && -O $NET_TMP ]] || { echo "run.sh: $NET_TMP is not a folder of yours" >&2; exit 4; }
exec 9>"$NET_TMP/lock"
flock -n 9 || { echo "run.sh: another net run holds $NET_TMP/lock" >&2; exit 4; }

# Is anything mounted at or below $1? (/proc/mounts escapes a space; findmnt prints the targets as they are)
mounted_below() {
  local t
  while IFS= read -r t; do [[ $t == "$1" || $t == "$1"/* ]] && return 0; done < <(findmnt -rn -o TARGET | sed 's/\\x20/ /g')
  return 1
}
# A folder this script made (pictures, logs, a fixture), emptied before it is used again: only one that carries
# the net's mark (or an older run's files), never across a mount.
fresh() {
  if [[ -e $1 ]]; then
    if mounted_below "$1"; then echo "run.sh: something is mounted at or below $1, not touching it" >&2; return 4; fi
    if [[ -n $(ls -A "$1") && ! -e $1/.nxe-net && ! -e $1/run-hidden.log && ! -e $1/fixture ]]; then
      echo "run.sh: $1 holds files this script did not make, not touching it (choose another --out)" >&2; return 4
    fi
    rm -rf --one-file-system "$1"
  fi
  mkdir -p "$1" && : > "$1/.nxe-net"
}

# one walk into $OUT/<name>: prints its picture count on success, the reason on failure
walk() {
  local name=$1 R=$OUT/$1 FX=$NET_TMP/run1/fixture
  fresh "$R" || return 4
  fresh "$NET_TMP/run1" || return 4
  local D=$R/run.png.d
  python3 -I "$ROOT/tests/fixture/build_fixture.py" "$FX" --mode synthetic --games 40 --covers --epoch "$EPOCH" \
    > "$R/fixture.log" 2>&1 || { echo "run.sh: the fixture failed (see $R/fixture.log)" >&2; return 4; }
  mkdir -p "$FX/data/lutris-console/nxe" "$FX/config/lutris-console" "$D"
  cp "$HERE/settings.toml" "$FX/data/lutris-console/nxe/settings.toml"
  # pictures for game 900003 (the pictures of the new shots, art/): a hidden run has no SteamGrid mod to fetch them
  python3 -I "$HERE/seed_art.py" "$FX" "$HERE/art" || { echo "run.sh: seeding the art failed" >&2; return 4; }
  cp "$HERE/ui.toml" "$FX/config/lutris-console/ui.toml"
  echo "xbox_trailers = true" >>"$FX/config/lutris-console/config.toml"   # as the goldens were taken
  # the download records of the Downloads page (n90-n92): three fixed ones; no engine runs in a hidden run
  python3 -I "$HERE/seed_downloads.py" "$FX" > /dev/null || { echo "run.sh: seeding the downloads failed" >&2; return 4; }
  python3 -I "$HERE/seed_nexus.py" "$FX" "$HERE/art" > /dev/null || { echo "run.sh: seeding Nexus Mods failed" >&2; return 4; }
  # four captures with their thumbnails for the guide's Share tab (n88...): no ffmpeg runs
  python3 -I "$HERE/seed_captures.py" "$FX" "$EPOCH" > /dev/null || { echo "run.sh: seeding the captures failed" >&2; return 4; }
  # the older captures of the Captures page (n101...), brought in by the walk's step `captures ../more`
  python3 -I "$HERE/seed_captures.py" "$FX" "$EPOCH" --more > /dev/null || { echo "run.sh: seeding more captures failed" >&2; return 4; }
  # the third walk alone: backups of eight of the games, and the settings the stand-in Ludusavi is started with
  local saves=()
  if [[ $SAVES == 1 ]]; then
    python3 -I "$HERE/seed_saves.py" "$FX" "$EPOCH" > "$R/saves.log" 2>&1 || { echo "run.sh: seeding the save backups failed (see $R/saves.log)" >&2; return 4; }
    saves=(--env "LCO_LUDUSAVI=$HERE/fake-ludusavi" --env "LCO_LUDUSAVI_CONFIG=$FX/ludusavi")
  fi
  # the recorded PresentMon sessions of the walk's last steps (`sessions sessions`: brought in by the step, after n54)
  python3 -I "$HERE/make_sessions.py" "$D/sessions" || { echo "run.sh: making the sessions failed" >&2; return 4; }
  cp "$STEPS" "$D/steps"
  # the contract library alone: the pictures are of a console with no theme beside NXE (its Themes page has a row for each other one)
  mkdir -p "$FX/builtin" && cp -rL "$ROOT/themes/lco" "$FX/builtin/lco" || { echo "run.sh: copying themes/lco failed" >&2; return 4; }
  # the settings of the Shaders page show where SCSKiller is: the console starts in $D, and there the stand-in has the same
  # name in every run and every checkout
  ln -sfn "$HERE/fake-scskiller" "$D/SCSKiller"
  # the limit follows the walk: the steps' own times and a minute for the start and the end, never under 480 s
  local limit
  limit=$(awk '!/^#/ && $1 ~ /^[0-9]+$/ {s += $1} END {l = int(s / 1000) + 60; print (l > 480 ? l : 480)}' "$STEPS")
  env -u WAYLAND_DISPLAY -u DISPLAY -u DBUS_SESSION_BUS_ADDRESS -u PULSE_SERVER -u PIPEWIRE_REMOTE \
    "$ROOT/tests/bench/run-hidden.sh" --out "$R/run.png" --size "$SIZE" --fixture "$FX" --path-mode clean \
    --marker "$D/never" --timeout "$limit" --clean-exit \
    --env "LCO_LUTRIS_DATA_DIR=$FX/data/lutris" --env "LCO_BUILTIN_THEMES=$FX/builtin" --env "LCO_NXE_FILES=$NXE" \
    $([[ $SHADERS == 1 ]] && echo "--env LCO_SCSKILLER=./SCSKiller") --env LCO_E2E_NXE=1 --env "NXE_STEPS=$D/steps" --env NXE_NO_PAD=1 --env NXE_TRIAL=1 \
    --env LCO_ARIA2C=/bin/true "${saves[@]}" \
    --env "LCO_HELPER_CMD=$HERE/pinned-helper.py" \
    --env "LCO_NEXUS_CANNED=$FX/nexus-canned" \
    --env "LCO_FROZEN_NOW=$EPOCH" --env "LCO_E2E_NOW=$EPOCH" --env TZ=UTC --env LANG=C.UTF-8 --env LC_ALL=C.UTF-8 \
    --env "RUST_LOG=warn,lutris_console=info,lco_nxe=info,lco_base=info" \
    -- "$BIN" > "$R/run-hidden.log" 2>&1
  local rc=$?
  if [[ $rc != 0 ]]; then echo "run.sh: run $name failed with $rc (see $R/run-hidden.log and $D/)" >&2; return 4; fi
  mkdir -p "$R/shots"
  local n=0 f
  for f in "$D"/*.png; do [[ -e $f ]] || continue; mv "$f" "$R/shots/"; n=$((n + 1)); done
  grep -rqs "the clock is frozen at $EPOCH" "$D" \
    || { echo "run.sh: run $name did not stop the clock (an older binary?)" >&2; return 4; }
  # The harness only logs a step that went wrong (an unknown key, a failed `set` or `call`, a picture it could
  # not take) and the console still exits 0, so its log is read here. A `call` with fewer arguments than the
  # signature is dropped by the typed answers (E3-5c) with one warning, so that warning fails the run too.
  # A write to a member the typed path has no route for is dropped with one error (E3-5d.2): that fails it too.
  local missed
  missed=$(sed 's/\x1b\[[0-9;]*m//g' "$D/command.log" 2>/dev/null \
    | grep -E ' (ERROR|WARN) lco_nxe: (step |no picture|set |call )| WARN lco_nxe::live::e3spike: [^ ]+: the arguments do not decode| ERROR lco_nxe::live[^ ]*: [^ ]+: no typed route' \
    | head -5)
  [[ -z $missed ]] || { echo "run.sh: run $name: a step of the walk did not happen:" >&2; echo "$missed" >&2; return 4; }
  [[ $n == "$WANT" ]] || { echo "run.sh: run $name took $n pictures, the walk asks for $WANT (see $D/)" >&2; return 4; }
  echo "run $name: $n pictures"
}

names_of() { local f; for f in "$1"/*.png; do [[ -e $f ]] || continue; f=${f##*/}; f=${f%.png}; [[ $f == $ONLY ]] && echo "$f"; done; }
# every walk picture has a golden and every golden a walk picture (the whole set, whatever --only is)
consistent() { local all; mapfile -t all < <(ONLY='*' names_of "$OUT/run1/shots"); "${CMP[@]}" --consistent "$GOLDEN" "${all[@]}"; }

cd "$ROOT" || exit 4   # compare.py writes its diff pictures to target/golden/diff-<name>.png from here
walk run1 || exit $?
mapfile -t NAMES < <(names_of "$OUT/run1/shots")
[[ ${#NAMES[@]} -gt 0 ]] || { echo "run.sh: no picture matches $ONLY" >&2; exit 2; }
if [[ $TWICE == 1 ]]; then
  walk run2 || exit $?
  echo "== the two runs, pixel for pixel"
  # (the figure is drawn in 3D: the graphics card rounds a channel up in one walk and down in the next)
  GOLDEN_IGNORE_DIR=$GOLDEN GOLDEN_STEP=1 "${CMP[@]}" --exact "$OUT/run1/shots" "$OUT/run2/shots" "${NAMES[@]}" \
    || { echo "run.sh: the two runs differ" >&2; exit 1; }
fi
if [[ $UPDATE == 1 ]]; then
  mkdir -p "$GOLDEN"
  for n in "${NAMES[@]}"; do cp "$OUT/run1/shots/$n.png" "$GOLDEN/$n.png"; done
  # the same pixels, packed tighter (PIL's optimizer; the comparison reads pixels, not bytes)
  PNGS=("${NAMES[@]/#/$GOLDEN/}")
  python3 -I -c 'import sys; from PIL import Image
for p in sys.argv[1:]: Image.open(p).save(p, optimize=True)' "${PNGS[@]/%/.png}"
  if [[ $ONLY == '*' ]]; then
    "$HERE/run.sh" --sources $([[ $SHADERS == 1 ]] && echo --shaders) $([[ $SAVES == 1 ]] && echo --saves) --bin "$BIN" > "$GOLDEN/source.txt"
    echo "updated ${#NAMES[@]} goldens in $GOLDEN (and golden/source.txt)"
  else
    # the other goldens still come from the sources source.txt names
    echo "updated ${#NAMES[@]} goldens in $GOLDEN (golden/source.txt kept: only some pictures were re-made)"
  fi
  consistent || { echo "run.sh: the goldens and the walk disagree; remove or add the pictures named above" >&2; exit 1; }
  exit 0
fi
[[ -d $GOLDEN ]] || { echo "run.sh: no goldens yet in $GOLDEN (tests/nxe-net/run.sh --update)" >&2; exit 1; }
# what changed since the goldens were made (information: a changed source is expected to move pixels)
if [[ -f $GOLDEN/source.txt ]]; then
  CHANGED=$(diff <(grep -E '^(binary|nxe|themes-lco|walk|size) ' "$GOLDEN/source.txt") <(sources) | sed -n 's/^> \([^ ]*\) .*/\1/p' | tr '\n' ' ')
  echo "since the goldens: ${CHANGED:-the same binary, NXE files, theme API library and walk}${CHANGED:+changed}"
else
  echo "run.sh: no golden/source.txt, so what changed since the goldens is not known" >&2
fi
BAD=0
if [[ $ONLY == '*' ]]; then
  consistent || BAD=1
else
  # a golden the walk no longer draws is a failure, not a picture skipped
  for n in $(names_of "$GOLDEN"); do
    [[ -e $OUT/run1/shots/$n.png ]] || { echo "MISSING picture $n: the walk took no $n.png"; BAD=1; }
  done
fi
"${CMP[@]}" "$GOLDEN" "$OUT/run1/shots" "${NAMES[@]}" || exit $?
exit $BAD

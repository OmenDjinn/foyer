#!/bin/bash
# Window activation inside a hidden nested KWin (tests/bench/run-hidden.sh): a client window loses the
# focus to a fullscreen "game" window, then the activation strategies bring it back.
# Never touches the real desktop: everything runs in the nested compositor in the isolate.sh sandbox.
#
#   crates/lco-desktop/tests/nested_activate.sh
#
# Builds its test client (fclient, eistart.py, eiinj) from tests/e2e/focus-client into target/focus-client
# (FOCUS_DIR=<dir> builds it there instead), the same client as the focus e2e. Result: PASS/FAIL lines in target/it/activate/shot.png.d/result.txt, exit code 0 on pass.
set -u
SELF=$(readlink -f "${BASH_SOURCE[0]}")
ROOT=$(cd "$(dirname "$SELF")/../../.." && pwd)
FOCUS_DIR=${FOCUS_DIR:-$ROOT/target/focus-client}

if [[ ${1:-} == --inner ]]; then
  # ---- runs inside the nested session (private bus, nested WAYLAND_DISPLAY) ----
  # never run this part anywhere else: it moves windows
  [[ -n ${HIDDEN_SOCKET:-} && ${HIDDEN_SOCKET:-} == "${WAYLAND_DISPLAY:-}" ]] \
    || { echo "nested_activate.sh --inner runs only inside tests/bench/run-hidden.sh" >&2; exit 3; }
  OUT=$2; ACT=$ROOT/target/debug/examples/activate; FC=$FOCUS_DIR/fclient
  R=$OUT/result.txt; : > "$R"; LOG=$OUT/events.log
  active() { local a; a=$(kdotool getactivewindow 2>/dev/null); [[ -n $a ]] && kdotool getwindowclassname "$a" 2>/dev/null || echo none; }
  win() { kdotool search --class "^$1\$" 2>/dev/null | head -1; }
  start() { : > "$OUT/$1.cmd"; "$FC" "$1" "$2" "$OUT/$1.cmd" "$LOG" "${@:3}" >> "$OUT/$1.out" 2>&1 & echo $! > "$OUT/$1.pid"; sleep 1.5; }
  expect_active() { local want=$1 label=$2 got; sleep 0.7; got=$(active)
    if [[ $got == "$want" ]]; then echo "PASS $label (active=$got)" >> "$R"; else echo "FAIL $label (active=$got, wanted $want)" >> "$R"; fi; }
  # KWin's own answer: is our script still loaded? (a leak would add one per Guide press)
  script_loaded() { dbus-send --session --print-reply --dest=org.kde.KWin /Scripting org.kde.kwin.Scripting.isScriptLoaded string:lutris-console-activate 2>&1 | awk '/boolean/{print $2; f=1} END{if(!f) print "no answer"}'; }
  expect_unloaded() { local got; got=$(script_loaded)
    if [[ $got == false ]]; then echo "PASS $1 (isScriptLoaded=$got)" >> "$R"; else echo "FAIL $1 (isScriptLoaded=$got)" >> "$R"; fi; }
  # act MODE ARGS...: run the activate example, keep its report line in the result file, and leave
  # it in $REPORT for expect_report (r21-TP-2: the window being active is not the whole answer;
  # KWin's own report has to say what happened)
  act() { REPORT=$("$ACT" "$@" 2>&1); echo "$REPORT" >> "$R"; }
  expect_report() { local label=$1 want=$2
    if [[ $REPORT == "$want" ]]; then echo "PASS $label (report: $REPORT)" >> "$R"; else echo "FAIL $label (report: $REPORT, wanted: $want)" >> "$R"; fi; }
  expect_report_re() { local label=$1 re=$2
    if [[ $REPORT =~ $re ]]; then echo "PASS $label (report: $REPORT)" >> "$R"; else echo "FAIL $label (report: $REPORT, wanted /$re/)" >> "$R"; fi; }
  reset_to_G() { kdotool windowactivate "$(win G)" >/dev/null 2>&1; sleep 0.7; }
  # real input first, as a user would have: it is what makes plain xdg-activation fail
  rm -f "$OUT/ei.fifo"; mkfifo "$OUT/ei.fifo"; exec 9<>"$OUT/ei.fifo"
  if [[ -x $FOCUS_DIR/eistart.py ]]; then "$FOCUS_DIR/eistart.py" "$OUT/ei.fifo" > "$OUT/ei.log" 2>&1 & EIP=$!; sleep 2; fi
  start C ff0000
  start "Foyer" cc00ff
  start G 0000ff fullscreen
  CPID=$(cat "$OUT/C.pid")
  echo -n kmkb >&9; sleep 0.5
  expect_active G "setup: fullscreen G has the focus, C does not"
  act kwin "$CPID"; expect_active C "KwinScript brings C above fullscreen G"
  expect_report "KWin reports success for the real pid" "kwin: Ok(())"
  expect_unloaded "the script is unloaded after a successful run"
  reset_to_G; echo -n kb >&9
  act runner 0; expect_active "Foyer" "WindowsRunner activates the window titled Foyer"
  reset_to_G; echo -n kb >&9
  kdotool windowminimize "$(win C)"; sleep 0.5
  act kwin "$CPID"; expect_active C "KwinScript restores a minimized window"
  expect_report "KWin reports success for the minimized window" "kwin: Ok(())"
  reset_to_G; echo -n kb >&9
  act chain "$CPID"; expect_active C "Chain (KwinScript first)"
  expect_report "the chain reports KwinScript" "chain: Requested(KwinScript)"
  act chain "$CPID"   # a second call inside the debounce is a new process: no state; just must not crash
  expect_report "a second chain call is a new process and works too" "chain: Requested(KwinScript)"
  act kwin 999999; echo "(pid with no window: no focus change expected)" >> "$R"
  expect_report_re "KWin reports no window for a pid that has none" '^kwin: Err\("the script found no window of this process"\)$'
  expect_active C "a pid with no window changes no focus"
  reset_to_G; echo -n kb >&9
  act chain 999999; expect_active "Foyer" "a chain with a wrong pid falls through to the WindowsRunner"
  expect_report "the chain reports WindowsRunner for a wrong pid" "chain: Requested(WindowsRunner)"
  expect_unloaded "the script is unloaded after a run that found no window"
  # the question "does the game still have a window?" (a pause waits for it), as a game closes
  reset_to_G; GPID=$(cat "$OUT/G.pid")
  act look 999999 "$GPID"; expect_report "a game with a window has one" "look: Ok(true)"
  act look "$CPID"; expect_report "a window behind another one counts" "look: Ok(true)"
  kdotool windowminimize "$(win C)"; sleep 0.5
  act look "$CPID"; expect_report "a minimized window counts" "look: Ok(true)"
  # the question "how much of the screen has the game?" (its start page waits for that)
  act shows "$GPID"; expect_report "a fullscreen game fills its screen" "shows: Ok(Full)"
  act shows 999999; expect_report "a game without a window shows nothing" "shows: Ok(Nothing)"
  act shows "$CPID"; expect_report "a minimized window is not seen" "shows: Ok(Nothing)"
  WPID=$(cat "$OUT/Foyer.pid")
  act shows "$WPID"; expect_report "a window leaves the screen free" "shows: Ok(Part)"
  kdotool windowmove "$(win Foyer)" 0 0 windowsize "$(win Foyer)" 1280 720; sleep 0.7
  act shows "$WPID"; expect_report "a window as large as the screen fills it" "shows: Ok(Full)"
  act shows 999999 "$WPID" "$GPID"; expect_report "one of several processes is enough" "shows: Ok(Full)"
  got=$(dbus-send --session --print-reply --dest=org.kde.KWin /Scripting org.kde.kwin.Scripting.isScriptLoaded string:lutris-console-shows 2>&1 | awk '/boolean/{print $2}')
  if [[ $got == false ]]; then echo "PASS the shows script is unloaded" >> "$R"; else echo "FAIL the shows script is unloaded (isScriptLoaded=$got)" >> "$R"; fi
  # KWin gives two scripts that come and go at the same time one number, so ours take turns
  ids=(); for _ in $(seq 10); do for w in look shows; do "$ACT" $w "$GPID" >> "$OUT/many.txt" 2>&1 & ids+=($!); done; done; wait "${ids[@]}"
  got=$(grep -c "^look: Ok(true)$\|^shows: Ok(Full)$" "$OUT/many.txt")
  if [[ $got == 20 ]]; then echo "PASS twenty questions at once are all answered" >> "$R"; else echo "FAIL twenty questions at once ($got answered: $(sort "$OUT/many.txt" | uniq -c | tr '\n' ';'))" >> "$R"; fi
  expect_active G "the questions change no focus"
  # G ends while a leftover of the game (a sleep) still runs
  sleep 60 & LEFT=$!
  kill "$GPID"; for _ in $(seq 50); do kill -0 "$GPID" 2>/dev/null || break; sleep 0.02; done
  act look "$GPID" "$LEFT"; expect_report "a game that closed its window has none" "look: Ok(false)"
  kill "$LEFT" 2>/dev/null
  got=$(dbus-send --session --print-reply --dest=org.kde.KWin /Scripting org.kde.kwin.Scripting.isScriptLoaded string:lutris-console-look 2>&1 | awk '/boolean/{print $2}')
  if [[ $got == false ]]; then echo "PASS the look script is unloaded" >> "$R"; else echo "FAIL the look script is unloaded (isScriptLoaded=$got)" >> "$R"; fi
  for n in C "Foyer" G; do [[ -f "$OUT/$n.pid" ]] && kill "$(cat "$OUT/$n.pid")" 2>/dev/null; done
  [[ -n ${EIP:-} ]] && kill "$EIP" 2>/dev/null
  touch "$OUT/done"
  exit 0
fi

# ---- outer ----
[[ -e ${HOME}/.config/lutris ]] && { echo "real lutris config exists before the run" >&2; exit 97; }
cd "$ROOT" || exit 2
"$ROOT/tests/e2e/focus-client/build.sh" "$FOCUS_DIR" >/dev/null || { echo "building the focus client failed" >&2; exit 2; }
[[ -x $FOCUS_DIR/fclient && -x $FOCUS_DIR/eistart.py && -x $FOCUS_DIR/eiinj ]] \
  || { echo "the test client is missing in $FOCUS_DIR (fclient, eiinj, eistart.py)" >&2; exit 2; }
# a compile error must stop the run: a stale example would test the old code (r23-GW-1)
BUILD_LOG=$(nice -n 15 cargo build -j "${JOBS:-4}" -p lco-desktop --example activate 2>&1); BUILD_RC=$?
echo "$BUILD_LOG" | tail -2
[[ $BUILD_RC -eq 0 ]] || { echo "building the activate example failed" >&2; exit 2; }
BASE=$ROOT/target/it/activate; rm -rf "$BASE"; mkdir -p "$BASE"
OUT=$BASE/shot.png.d   # run-hidden binds this folder read-write into the sandbox
env -u WAYLAND_DISPLAY -u DISPLAY -u PULSE_SERVER -u PIPEWIRE_REMOTE -u DBUS_SESSION_BUS_ADDRESS \
  nice -n 15 tests/bench/run-hidden.sh --out "$BASE/shot.png" --size 1280x720 --marker "$OUT/done" --timeout 90 \
  --env KDE_SESSION_VERSION=6 --env XDG_CURRENT_DESKTOP=KDE --env FOCUS_DIR="$FOCUS_DIR" \
  -- "$SELF" --inner "$OUT" 2>&1 | tail -5
cat "$OUT/result.txt"
# every step must have reported: a run that died halfway leaves a prefix of the PASS lines and no FAIL
bad=0
grep -q '^FAIL' "$OUT/result.txt" && bad=1
for want in "PASS setup: fullscreen G" "PASS KwinScript brings C above fullscreen G" \
  "PASS WindowsRunner activates the window titled Foyer" "PASS KwinScript restores a minimized window" \
  "PASS Chain (KwinScript first)" "PASS the script is unloaded after a successful run" \
  "PASS the script is unloaded after a run that found no window" \
  "PASS KWin reports success for the real pid" "PASS KWin reports success for the minimized window" \
  "PASS the chain reports KwinScript" "PASS KWin reports no window for a pid that has none" \
  "PASS a chain with a wrong pid falls through to the WindowsRunner" \
  "PASS the chain reports WindowsRunner for a wrong pid" "PASS a fullscreen game fills its screen" \
  "PASS a window leaves the screen free" "PASS twenty questions at once are all answered" "PASS the questions change no focus"; do
  grep -qF "$want" "$OUT/result.txt" || { echo "missing: $want"; bad=1; }
done
[[ -f $OUT/done ]] || { echo "the inner script did not finish"; bad=1; }
[[ $bad -eq 0 ]]

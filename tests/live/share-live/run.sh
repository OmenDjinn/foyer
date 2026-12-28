#!/bin/bash
# Kept from the 2026-12-22 live check of the Share slices (research/share-improvements.md section 7). CONSOLE=<binary>
# picks the console (default: the installed one); OUT_DIR the output folder. Counter-Strike = Lutris id 50 here.
# Live check of the Share slices A/B/D on the installed console: a scripted console (its own transient unit, kept
# below other windows on DP-1 by a temp KWin rule) launches Half-Life (Lutris id 51), a virtual pad presses Guide+X
# (quick clip) and Guide+RB (screenshot), the recorder is killed once (restart), then the game and the console end.
# Everything it starts, it stops by pid or by unit. Output folder: $OUT (log, pictures, findings).
set -u
S=$(cd "$(dirname "$0")" && pwd)
OUT=${OUT_DIR:-$HOME/Dev/sandbox/share-live}/out-$(date +%H%M%S); mkdir -p "$OUT"; cp "$S/steps" "$OUT/steps"
UNIT=lco-share-live-$$
LOG=$OUT/console.log
CONSOLE=${CONSOLE:-$HOME/.local/bin/lutris-console}
KW=$HOME/.claude/scripts/kwin-test-rule
say() { echo "[$(date +%H:%M:%S)] $*" | tee -a "$OUT/findings.txt"; }
cleanup() {
  say "cleanup"
  systemctl --user stop "$UNIT" 2>/dev/null
  "$KW" remove org.lutrisconsole.Console >/dev/null 2>&1; "$KW" remove hl_linux >/dev/null 2>&1
}
trap cleanup EXIT

# nobody else's console on the real desktop (the app lock), and no game of the user's
for i in $(seq 1 60); do pgrep -x lutris-console >/dev/null || break; sleep 5; done
if pgrep -x lutris-console >/dev/null; then say "another console still runs: $(pgrep -a -x lutris-console | head -2)"; exit 2; fi
if pgrep -f '[h]l_linux' >/dev/null; then say "Half-Life already runs"; exit 2; fi

"$KW" add org.lutrisconsole.Console >/dev/null && "$KW" add hl_linux >/dev/null
kscreen-doctor --dpms on >/dev/null 2>&1
say "monitors: $(for c in /sys/class/drm/card*-DP-*; do echo -n "$(basename $c | sed 's/card1-//')=$(cat $c/status)/$(cat $c/dpms) "; done)"
say "console: $CONSOLE $(sha256sum "$CONSOLE" | cut -c1-16)"
systemd-run --user --unit "$UNIT" --collect -p KillMode=mixed \
  -E NXE_STEPS="$OUT/steps" \
  -E RUST_LOG="warn,lutris_console=info,lco_core=info,lco_input=info,lco_desktop=info,lco_nxe=info,lco_overlay=info" \
  sh -c "exec '$CONSOLE' > '$LOG' 2>&1" || { say "unit did not start"; exit 2; }
say "console unit $UNIT started"
sleep 3; "$KW" check org.lutrisconsole.Console 2>&1 | tee -a "$OUT/findings.txt"

# the game and the recorder (the walk launches at ~10.5 s)
for i in $(seq 1 150); do grep -q "recorder started for" "$LOG" && break; sleep 1; done
grep -q "recorder started for" "$LOG" || { say "no recorder start within 150 s"; grep -E "share|running games|launch" "$LOG" | tail -12 | tee -a "$OUT/findings.txt"; exit 3; }
say "first recorder start: $(grep -m1 'recorder started for' "$LOG" | sed 's/.*share: //')"
sleep 4
"$KW" check hl_linux 2>&1 | tee -a "$OUT/findings.txt"
grep -E "monitor .* is not connected|TOAST|recorder ended|started again|Starting|not answer" "$LOG" | sed 's/.*share: //' | head -8 | tee -a "$OUT/findings.txt"
# wait for a recorder that stays (no end within 8 s of its start)
for i in $(seq 1 60); do
  last=$(grep -n "recorder started for" "$LOG" | tail -1 | cut -d: -f1); ends=$(grep -c "recorder ended by itself" "$LOG")
  starts=$(grep -c "recorder started for" "$LOG")
  [[ $starts -gt $ends ]] && break; sleep 2
done
say "starts=$(grep -c 'recorder started for' "$LOG") ends=$(grep -c 'recorder ended by itself' "$LOG")"
GSR=$(pgrep -f '[g]sr/gpu-screen-recorder' | head -1); say "gsr pid: ${GSR:-none}"
[[ -z $GSR ]] && { say "no recorder alive"; exit 3; }
say "ring fills 25 s"; sleep 25

# Guide + X: the quick clip
say "chord guide+x"
python3 "$S/vpad.py" chord guide+x idle 2 2>&1 | tee -a "$OUT/findings.txt"
sleep 3; grep -E "quick|chord|SaveClip|Clip" "$LOG" | tail -4 | sed 's/^.*INFO//' | tee -a "$OUT/findings.txt"
say "wait for the clip (30 s of ring + the save)"; sleep 32
ls -la --time-style=+%H:%M:%S "$HOME/Videos/Foyer/Counter-Strike/" 2>&1 | tail -3 | tee -a "$OUT/findings.txt"

# Guide + RB: the screenshot from the recorder
say "chord guide+rb"
python3 "$S/vpad.py" chord guide+rb idle 2 2>&1 | tee -a "$OUT/findings.txt"
sleep 6; grep -E "quick|Shot|screenshot" "$LOG" | tail -3 | sed 's/^.*INFO//' | tee -a "$OUT/findings.txt"
ls -la --time-style=+%H:%M:%S "$HOME/Pictures/Foyer/Counter-Strike/" 2>&1 | tail -3 | tee -a "$OUT/findings.txt"

# the recorder dies: a restart after 2 s
say "kill -SEGV $GSR"
kill -SEGV "$GSR"; sleep 6
grep -E "ended by itself|started again|recorder started for" "$LOG" | tail -3 | sed 's/.*share: //' | tee -a "$OUT/findings.txt"
GSR2=$(pgrep -f '[g]sr/gpu-screen-recorder' | head -1); say "gsr pid after the kill: ${GSR2:-none}"
ls "$HOME/Videos/Foyer/.incoming/" 2>&1 | tee -a "$OUT/findings.txt"

# the game ends: the recorder goes with it
HL=$(pgrep -f '[h]l_linux' | head -1); say "hl_linux pid: ${HL:-none}"
[[ -n $HL ]] && kill -TERM "$HL"; sleep 8
grep -E "running games|stop|Off" "$LOG" | tail -4 | sed 's/^.*INFO//' | tee -a "$OUT/findings.txt"
say "gsr after the game: $(pgrep -f '[g]sr/gpu-screen-recorder' | head -1 || echo none)"
ls -la "$HOME/Videos/Foyer/.incoming/" 2>&1 | tail -4 | tee -a "$OUT/findings.txt"
cp "$(ls -t ${XDG_RUNTIME_DIR:-/run/user/1000}/lutris-console/share/gsr.log 2>/dev/null | head -1)" "$OUT/gsr.log" 2>/dev/null
say "done: $OUT"

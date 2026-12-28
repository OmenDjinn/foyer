#!/bin/bash
# run-hidden.sh: run a command inside a nested kwin_wayland --virtual, in the
# isolate.sh sandbox, take a screenshot and tear everything down by PID.
#
# usage: run-hidden.sh [options] -- COMMAND [ARG...]
#   --out PNG            screenshot file (default ./hidden-shot.png)
#   --size WxH           nested screen size (default 2560x1440)
#   --outputs N          number of virtual outputs (default 1; kwin --output-count)
#   --delay S            seconds to wait before the screenshot (default 4)
#   --marker FILE        instead of the delay: wait until FILE exists (path as the command sees it,
#                        e.g. under the fixture); gives up after --timeout seconds
#   --timeout S          marker wait limit (default 60)
#   --fixture DIR        fixture folder (HOME, XDG_*_HOME); default a new temp folder
#   --path-mode M        clean (default) or session, see isolate.sh
#   --env K=V            extra variable for the command (repeatable)
#   --keep               keep the fixture folder
#   --no-gpu             do not expose GPU device nodes (KWin may then fail)
#   --clean-exit         exit 6 when the command's own exit status (command.rc) is not 0, which also covers a
#                        command that was still running when the teardown killed it (rc 143 or 137)
#
# The command also gets LCO_AUDIO=fake and LCO_AUDIO_LOG=<png>.d/audio.log unless --env gives them (phase 6a).
# The command runs with WAYLAND_DISPLAY set to the nested socket, DISPLAY unset, HOME and
# XDG_*_HOME in the fixture, no access to /dev/input, the real session bus, the network or
# the real Lutris data. Output folder (next to the PNG, named <png>.d): kwin.log, inner.log,
# command.log, command.rc.
# exit: 0 ok; 1 no screenshot; 6 --clean-exit and the command did not exit with 0; 5 leftover processes; 97 real ~/.config/lutris appeared;
# other non-zero: setup failure. Never uses the real desktop.
set -u
HERE=$(cd "$(dirname "$0")" && pwd -P)
OUT=./hidden-shot.png; SIZE=2560x1440; NOUT=1; DELAY=4; MARKER=; TMO=60; FIX=; MODE=clean; KEEP=0; GPU=1; CLEAN=0
EXTRA=()
while [[ $# -gt 0 ]]; do
  case $1 in
    --out) OUT=$2; shift 2 ;;
    --size) SIZE=$2; shift 2 ;;
    --outputs) NOUT=$2; shift 2 ;;
    --delay) DELAY=$2; shift 2 ;;
    --marker) MARKER=$2; shift 2 ;;
    --timeout) TMO=$2; shift 2 ;;
    --fixture) FIX=$2; KEEP=1; shift 2 ;;
    --path-mode) MODE=$2; shift 2 ;;
    --env) EXTRA+=(--env "$2"); shift 2 ;;
    --keep) KEEP=1; shift ;;
    --no-gpu) GPU=0; shift ;;
    --clean-exit) CLEAN=1; shift ;;
    --) shift; break ;;
    *) echo "run-hidden.sh: unknown option $1" >&2; exit 2 ;;
  esac
done
[[ $# -gt 0 ]] || { echo "run-hidden.sh: no command (put it after --)" >&2; exit 2; }
[[ $SIZE =~ ^[0-9]+x[0-9]+$ ]] || { echo "run-hidden.sh: bad --size $SIZE" >&2; exit 2; }
W=${SIZE%x*}; H=${SIZE#*x}
OUT=$(readlink -m "$OUT"); SHOTNAME=$(basename "$OUT"); OUTDIR="$OUT.d"
mkdir -p "$OUTDIR" "$(dirname "$OUT")"
if [[ -z $FIX ]]; then FIX=$(mktemp -d -t lco-fixture.XXXXXX); fi
FIX=$(readlink -m "$FIX")

# the command, quoted, as a script the nested session runs
{ echo '#!/bin/bash'; printf 'exec'; printf ' %q' "$@"; echo; } > "$OUTDIR/cmd.sh"
chmod 700 "$OUTDIR/cmd.sh"

DEVS=()
if [[ $GPU == 1 ]]; then
  for d in /dev/dri/renderD128 /dev/nvidia0 /dev/nvidiactl /dev/nvidia-uvm /dev/nvidia-uvm-tools /dev/nvidia-modeset; do
    [[ -e $d ]] && DEVS+=(--dev "$d")
  done
fi

# phase 6a: no hidden run plays sound on the speakers. The app gets the fake audio sink (nothing is opened) and
# writes its audio event log next to the screenshot, unless the caller passed its own LCO_AUDIO or LCO_AUDIO_LOG
has_env() { local e; for e in "${EXTRA[@]}"; do [[ $e == "$1="* ]] && return 0; done; return 1; }
has_env LCO_AUDIO || EXTRA+=(--env "LCO_AUDIO=fake")
has_env LCO_AUDIO_LOG || EXTRA+=(--env "LCO_AUDIO_LOG=$OUTDIR/audio.log")

PIDFILE=$(mktemp -t lco-bwrap-pid.XXXXXX)
T0=$(date +%s.%N)
"$HERE/isolate.sh" --rw "$OUTDIR" --pidfile "$PIDFILE" "${DEVS[@]}" \
  --env "HIDDEN_OUT=$OUTDIR" --env "HIDDEN_SHOT=$SHOTNAME" --env "HIDDEN_DELAY=$DELAY" \
  --env "HIDDEN_TIMEOUT=$TMO" ${MARKER:+--env "HIDDEN_MARKER=$MARKER"} \
  --env "HIDDEN_SOCKET=lco-nested" "${EXTRA[@]}" \
  "$FIX" "$MODE" -- "$HERE/nested-outer.sh" "$OUTDIR" "$W" "$H" "$NOUT"
RC=$?
echo "run-hidden: total $(awk -v a="$(date +%s.%N)" -v b="$T0" 'BEGIN{printf "%.2f", a-b}') s, isolate exit $RC"

# Nothing may be left: the sandbox's bwrap PID is gone and no process of this user still
# carries this fixture's LGUI_FIXTURE marker in its environment.
sleep 0.3
BP=$(cat "$PIDFILE" 2>/dev/null); rm -f "$PIDFILE"
LEFT=()
[[ -n $BP ]] && kill -0 "$BP" 2>/dev/null && LEFT+=("$BP")
for e in /proc/[0-9]*/environ; do
  p=${e#/proc/}; p=${p%/environ}
  [[ $p == $$ ]] && continue
  if { tr '\0' '\n' < "$e" | grep -qxF "LGUI_FIXTURE=$FIX"; } 2>/dev/null; then LEFT+=("$p"); fi
done
if [[ ${#LEFT[@]} -gt 0 ]]; then
  echo "run-hidden: LEFTOVER processes: ${LEFT[*]}" >&2
  ps -o pid,ppid,etime,args -p "$(IFS=,; echo "${LEFT[*]}")" >&2
  exit 5
fi
echo "run-hidden: no processes left behind"
[[ -f $FIX/shim.log ]] && { echo "run-hidden: shim calls:"; sed 's/^/  /' "$FIX/shim.log"; }
if [[ $KEEP == 1 ]]; then echo "run-hidden: fixture kept: $FIX"; else rm -rf "$FIX"; fi
[[ $RC == 0 || $RC == 97 ]] || { echo "run-hidden: see $OUTDIR/kwin.log and $OUTDIR/inner.log" >&2; exit "$RC"; }
[[ -s $OUTDIR/$SHOTNAME ]] && mv -f "$OUTDIR/$SHOTNAME" "$OUT"
if [[ $RC == 0 && ! -s $OUT ]]; then echo "run-hidden: no screenshot at $OUT (see $OUTDIR/inner.log)" >&2; exit 1; fi
if [[ $CLEAN == 1 && $RC == 0 ]]; then
  CRC=$(cat "$OUTDIR/command.rc" 2>/dev/null)
  [[ $CRC == 0 ]] || { echo "run-hidden: --clean-exit: the command exited with '${CRC:-no status}' (see $OUTDIR/command.log)" >&2; exit 6; }
fi
exit "$RC"

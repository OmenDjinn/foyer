#!/bin/bash
# Runs inside the nested KWin as its session client. Reads $HIDDEN_OUT/cmd.sh (written by
# run-hidden.sh), runs it in the background, takes one spectacle screenshot after a delay
# or when a marker file appears, then stops the command by PID.
#
# Environment (from run-hidden.sh through isolate.sh --env):
#   HIDDEN_OUT      output folder (bind-mounted rw)
#   HIDDEN_SOCKET   the nested Wayland socket name
#   HIDDEN_SHOT     PNG file name inside HIDDEN_OUT (default shot.png)
#   HIDDEN_DELAY    seconds to wait before the screenshot (default 4)
#   HIDDEN_MARKER   if set: wait for this file instead of the delay (path inside the sandbox)
#   HIDDEN_TIMEOUT  max seconds to wait for the marker (default 60)
set -u
cd "$HIDDEN_OUT" || exit 3
exec > inner.log 2>&1
# The system bus is not isolated by dbus-run-session. isolate.sh hides /run/dbus; refuse to run a
# test if the system bus socket is reachable anyway (power actions must never see a real logind).
for sock in /run/dbus/system_bus_socket /var/run/dbus/system_bus_socket; do
  if [[ -e $sock ]]; then echo "inner: FATAL $sock is reachable inside the sandbox"; exit 3; fi
done
echo "inner: system bus socket unreachable (ok)"
unset DISPLAY
export WAYLAND_DISPLAY=$HIDDEN_SOCKET LCO_HIDDEN=1
SHOT=${HIDDEN_SHOT:-shot.png}; DELAY=${HIDDEN_DELAY:-4}; TMO=${HIDDEN_TIMEOUT:-60}

bash "$HIDDEN_OUT/cmd.sh" > "$HIDDEN_OUT/command.log" 2>&1 &
CP=$!
echo "$CP" > "$HIDDEN_OUT/command.pid"
echo "inner: command pid $CP"

if [[ -n ${HIDDEN_MARKER:-} ]]; then
  for ((i = 0; i < TMO * 10; i++)); do
    [[ -e $HIDDEN_MARKER ]] && { echo "inner: marker seen after $((i / 10)).$((i % 10 )) s"; break; }
    kill -0 "$CP" 2>/dev/null || { echo "inner: command exited before the marker"; break; }
    sleep 0.1
  done
  [[ -e $HIDDEN_MARKER ]] || echo "inner: marker NOT seen (timeout or command exited)"
  sleep 0.5
else
  sleep "$DELAY"
fi

if kill -0 "$CP" 2>/dev/null; then echo "inner: command still running at shot time"; else echo "inner: command already gone at shot time"; fi
spectacle -b -n -f -o "$HIDDEN_OUT/$SHOT" > spectacle.log 2>&1
echo "inner: spectacle rc=$?"

# stop the command by PID only
if kill -0 "$CP" 2>/dev/null; then
  kill -TERM "$CP" 2>/dev/null
  for _ in $(seq 1 50); do kill -0 "$CP" 2>/dev/null || break; sleep 0.1; done
  kill -KILL "$CP" 2>/dev/null
fi
wait "$CP" 2>/dev/null; echo $? > "$HIDDEN_OUT/command.rc"
echo "inner: command rc=$(cat "$HIDDEN_OUT/command.rc")"

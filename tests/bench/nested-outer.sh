#!/bin/bash
# Runs INSIDE isolate.sh (so inside bwrap, on the private bus). Starts a nested
# kwin_wayland --virtual and has it run nested-inner.sh as its session client; KWin exits
# when that script ends (--exit-with-session).
# usage: nested-outer.sh OUTDIR WIDTH HEIGHT OUTPUT-COUNT
set -u
OUT=$1; W=$2; H=$3; N=$4
HERE=$(cd "$(dirname "$0")" && pwd -P)
export HIDDEN_OUT=$OUT HIDDEN_SOCKET=lco-nested
exec kwin_wayland --virtual --no-lockscreen --no-global-shortcuts \
  --width "$W" --height "$H" --output-count "$N" \
  --socket "$HIDDEN_SOCKET" --exit-with-session "$HERE/nested-inner.sh" > "$OUT/kwin.log" 2>&1

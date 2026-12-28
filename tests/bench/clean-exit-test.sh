#!/bin/bash
# Self-test of run-hidden.sh --clean-exit: a command that exits 3 must make the run fail with 6, a
# command that exits 0 must pass, and without the option the status stays 0 (startup.sh relies on that).
# Also run-hidden.sh called through a symbolic link to the repo whose path the sandbox does not have (a
# link in the home folder, from the user's shell): it must pass (it runs its own scripts by their canonical path).
#   tests/bench/clean-exit-test.sh      (hidden: nested KWin in the bwrap sandbox, about 20 s)
set -u
ROOT=$(cd "$(dirname "$0")/../.." && pwd -P); cd "$ROOT" || exit 2
O=$ROOT/target/clean-exit-test; rm -rf "$O"; mkdir -p "$O"
UNSET=(-u WAYLAND_DISPLAY -u DISPLAY -u PULSE_SERVER -u PIPEWIRE_REMOTE -u DBUS_SESSION_BUS_ADDRESS)
fail=0
try() { # label want-rc run-hidden-options... -- command...
  local label=$1 want=$2; shift 2
  env "${UNSET[@]}" nice -n 15 "${RH:-tests/bench/run-hidden.sh}" --out "$O/$label.png" --delay 2 "$@" >"$O/$label.log" 2>&1
  local rc=$?
  if [[ $rc -eq $want ]]; then echo "ok   $label (exit $rc)"; else echo "FAIL $label: exit $rc, wanted $want (see $O/$label.log)"; fail=1; fi
}
try still-running-clean 6 --clean-exit -- bash -c 'sleep 30'
try exit3-clean 6 --clean-exit -- bash -c 'exit 3'
try exit3-plain 0 -- bash -c 'exit 3'
try ok-clean 0 --clean-exit -- bash -c 'exit 0'
# /tmp, not $TMPDIR: isolate.sh mounts an empty /tmp, so the link's path does not exist inside the sandbox
L=$(mktemp -d /tmp/lco-link.XXXXXX) && ln -s "$ROOT" "$L/repo" || exit 2
RH=$L/repo/tests/bench/run-hidden.sh try through-a-link 0 --clean-exit -- bash -c 'exit 0'
rm -rf "$L"
exit $fail

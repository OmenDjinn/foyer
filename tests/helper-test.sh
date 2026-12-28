#!/bin/bash
# The Python helper's tests (spec 10.7 "Targets", 10.1): the unittest suite of helper/tests on a freshly built
# synthetic fixture with the helper tests' game files (build_fixture.py --yml-shapes), inside tests/bench/isolate.sh
# (HOME and every XDG_*_HOME in the fixture, no network, no session, no real home).
#
#   tests/helper-test.sh                 run every test; fail on exit 5 (no test ran), on skipped= or
#                                        expected failures= in the summary, and on any failure
#   tests/helper-test.sh -k PATTERN...   run only the tests that match (unittest -k, repeatable)
#   --log FILE                           also write the unittest output there (default target/gate/helper-run.log)
#   --reuse                              reuse the fixture if it was built by this script before (self-tests)
#
# Before the helper exists (helper/lco_lutris_helper.py not in the tree: the gate, base and themekit merges) it
# prints "helper-test: no helper yet, skipped" and exits 0. From the lutris merge on, helper/tests must exist.
# LCO_HELPER_ROOT=<dir> points at another helper folder (holding lco_lutris_helper.py and tests/): the gate's
# self-tests use it for an empty suite. FIXTURE_DIR (default target/fixture-helper) is the fixture folder.
#
# Exit: 0 pass (or skipped before the helper exists), 1 fail.
set -u
set -o pipefail
ROOT=$(cd "$(dirname "$0")/.." && pwd -P); cd "$ROOT" || exit 1
HELPER_ROOT=$(readlink -m "${LCO_HELPER_ROOT:-$ROOT/helper}")
SUITE=$HELPER_ROOT/tests
FX=$(readlink -m "${FIXTURE_DIR:-$ROOT/target/fixture-helper}")
LOG=$ROOT/target/gate/helper-run.log
PATTERNS=(); REUSE=0
while [[ $# -gt 0 ]]; do
  case $1 in
    -k) PATTERNS+=(-k "${2:?-k needs a pattern}"); shift 2 ;;
    --log) LOG=$(readlink -m "${2:?--log needs a file}"); shift 2 ;;
    --reuse) REUSE=1; shift ;;
    *) echo "helper-test: unknown argument $1" >&2; exit 1 ;;
  esac
done

if [[ ! -f $HELPER_ROOT/lco_lutris_helper.py ]]; then
  echo "helper-test: no helper yet, skipped"
  exit 0
fi
[[ -d $SUITE ]] || { echo "helper-test: FAIL: $SUITE is missing (the helper exists, so its tests must)"; exit 1; }

REAL_CFG=$(getent passwd "$(id -u)" | cut -d: -f6)/.config/lutris
CFG_BEFORE=absent; [[ -e $REAL_CFG ]] && CFG_BEFORE=present

if [[ $REUSE == 1 && -f $FX/.lco-fixture && -f $FX/yml-shapes/shapes.json ]]; then
  :
else
  mkdir -p "$(dirname "$FX")"
  env -u WAYLAND_DISPLAY -u DISPLAY -u DBUS_SESSION_BUS_ADDRESS -u PULSE_SERVER -u PIPEWIRE_REMOTE \
    python3 -I tests/fixture/build_fixture.py "$FX" --mode synthetic --yml-shapes --epoch 1795210000 --force \
    >"$FX.build.log" 2>&1 || { echo "helper-test: FAIL: fixture build failed, see $FX.build.log"; exit 1; }
fi

# The exact discover command (10.7); the suite path is absolute because isolate.sh runs in the fixture folder.
CMD=(python3 -I -m unittest discover -v -s "$SUITE")
CMD+=("${PATTERNS[@]}")
mkdir -p "$(dirname "$LOG")"
echo "helper-test: ${CMD[*]} (fixture $FX)"
tests/bench/isolate.sh "$FX" clean -- "${CMD[@]}" 2>&1 | tee "$LOG"
rc=${PIPESTATUS[0]}

if [[ $CFG_BEFORE == absent && -e $REAL_CFG ]]; then
  echo "helper-test: FAIL: $REAL_CFG appeared"; exit 1
fi
[[ ${#PATTERNS[@]} -gt 0 ]] && exit "$rc"

if [[ $rc -eq 5 ]] || grep -q '^Ran 0 tests' "$LOG"; then
  echo "helper-test: FAIL: no test ran (unittest exit $rc)"; exit 1
fi
bad=0
if [[ $rc -ne 0 ]]; then echo "helper-test: FAIL: unittest exit $rc"; bad=1; fi
if grep -Eq '^(OK|FAILED) \(.*(skipped=|expected failures=)' "$LOG"; then
  echo "helper-test: FAIL: a test was skipped or expected to fail: $(grep -E '^(OK|FAILED) \(' "$LOG")"; bad=1
fi
[[ $bad == 0 ]] && echo "helper-test: PASS ($(grep -E '^Ran [0-9]+ tests' "$LOG"))"
exit $bad

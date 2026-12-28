#!/bin/bash
# The pre-merge gate: runs the steps one after the other, prints how long each took, and stops at the first failure
# (KEEP_GOING=1: runs every step, then prints a green/red table, so one run lists every red step; `make check-all` and
# `make check-partial` set it). A lock keeps two gates from running nested sessions at once, also from different
# worktrees of the repo: it lives in the git common dir, which all worktrees share.
#   tests/check-all.sh [JOBS=4]                  the full gate: check, lint, helper-test, run-hidden-test, nested-activate,
#                                                input-idle, release, install-test, core-readback, core-integration, api-doc,
#                                                check-docs-strict (the Hub e2e, golden, bench and ids steps were removed with
#                                                the Hub on 2026-12-19; the NXE pictures run by tests/nxe-net/run.sh, the RAM
#                                                and frame numbers by tests/bench/nxe-*.sh, outside this gate)
#   LCO_GATE_STEPS="a b" tests/check-all.sh      only these steps; set but empty, it exits 2 and runs nothing
# Each step's output goes to target/gate/<step>.log (a pipe with pipefail). A step written
# `core-integration:basic` runs tests/integration-core/run.sh with LCO_IT_PART=basic.
# A red step with KEEP_GOING=1 lets the rest run; the table at the end lists every step.
set -u
set -o pipefail
ROOT=$(cd "$(dirname "$0")/.." && pwd -P); cd "$ROOT" || exit 2
if [[ -v LCO_GATE_STEPS && -z ${LCO_GATE_STEPS//[[:space:]]/} ]]; then
  echo "check-all: LCO_GATE_STEPS is set but empty: no step to run " >&2
  exit 2
fi
# JOBS is the only parallelism knob: drop a jobserver inherited from a `make -jN` that started this script (an
# alias such as `make='make -j16'` would otherwise make cargo ignore -j and build with N jobs)
unset MAKEFLAGS MFLAGS CARGO_MAKEFLAGS
mkdir -p target/gate
LOCK=$(git rev-parse --path-format=absolute --git-common-dir 2>/dev/null)/lco-gate.lock
[[ $LOCK != /lco-gate.lock ]] || LOCK=$ROOT/target/.gate.lock   # not a git checkout: per checkout
exec 8>"$LOCK"
flock -n 8 || { echo "another gate runs (lock $LOCK, shared by all worktrees)" >&2; exit 2; }
JOBS=${1:-4}
FULL_STEPS=(check lint helper-test run-hidden-test nested-activate input-idle release install-test core-readback core-integration api-doc check-docs-strict)
STEPS=("${FULL_STEPS[@]}")
[[ -n ${LCO_GATE_STEPS:-} ]] && read -ra STEPS <<<"$LCO_GATE_STEPS"   # for testing the gate itself
rm -f target/gate/*.log

run_step() { # name arg
  case $1 in
    run-hidden-test) tests/bench/isolate-guard-test.sh && tests/bench/clean-exit-test.sh ;;
    core-readback) crates/lco-core/tests/readback.sh ;;
    core-integration) LCO_IT_PART=${2:-all} tests/integration-core/run.sh ;;
    check-docs-strict) python3 scripts/check-docs.py --strict ;;
    api-doc) python3 scripts/gen-theme-api-doc.py --check ;;
    *) make JOBS="$JOBS" "$1" ;;
  esac
}

declare -A T R; rc=0; busy=
for s in "${STEPS[@]}"; do
  name=${s%%:*}; arg=; [[ $s == *:* ]] && arg=${s#*:}
  t0=$(date +%s)
  echo "=== $s (log target/gate/$name.log)"
  run_step "$name" "$arg" 2>&1 | tee "target/gate/$name.log"
  r=$?; T[$s]=$(( $(date +%s) - t0 )); R[$s]=$r
  if [[ $r -ne 0 ]]; then echo "=== $s FAILED (exit $r)"; rc=1; [[ ${KEEP_GOING:-0} == 1 ]] || break; fi
done
echo "--- step timings (seconds)"
for s in "${STEPS[@]}"; do
  [[ -n ${T[$s]:-} ]] || continue
  if [[ ${R[$s]} -eq 0 ]]; then st=green
  elif [[ $s == "$busy" ]]; then st="not measured (exit 75)"
  else st="RED (exit ${R[$s]})"; fi
  printf '%-22s %5s  %s\n' "$s" "${T[$s]}" "$st"
done
if [[ $rc -ne 0 ]]; then
  echo "CHECK-ALL FAIL"
  [[ -z $busy ]] || echo "(and $busy was not measured, exit 75: a red step decides the verdict)"
  exit 1
fi
if [[ -n $busy ]]; then echo "CHECK-ALL NOT MEASURED ($busy exit 75)"; exit 75; fi
echo "CHECK-ALL PASS"
exit 0

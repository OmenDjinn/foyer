#!/bin/bash
# `make lint` and `make lint-partial` (spec 10.7): run every lint script once, then require a `PASS <id>` line for
# every id the lint step proves (tests/lint/ids.py --list --step lint: the lint_* ids of the spec and the
# bench_frame_selftest_* ids of the phase perf spec, which tests/lint/tools_selftest.sh prints), so an id with no
# script fails. --partial leaves out
# lint_test_ids (tests/lint/test_ids.py needs every test to exist; the Makefile leaves the script out).
#   tests/lint/lib/run-lint.sh [--partial] SCRIPT...
# The output of every script is printed (check-all.sh keeps it in target/gate/lint.log) and kept in
# target/gate/lint-run.out. Exit 1 when a script exits non-zero or a lint id has no PASS line.
set -u
set -o pipefail
ROOT=$(cd "$(dirname "$0")/../../.." && pwd -P); cd "$ROOT" || exit 1
PARTIAL=0; [[ ${1:-} == --partial ]] && { PARTIAL=1; shift; }
OUT=$ROOT/target/gate/lint-run.out; mkdir -p "$(dirname "$OUT")"; : >"$OUT"
declare -A RC
for s in "$@"; do
  echo "=== lint: $s" | tee -a "$OUT"
  t0=$(date +%s)
  case $s in
    *.py) python3 -I "$s" 2>&1 | tee -a "$OUT" ;;
    *.sh) bash "$s" 2>&1 | tee -a "$OUT" ;;
    *) echo "lint: not a lint script: $s" | tee -a "$OUT"; false ;;
  esac
  RC[$s]=$?
  echo "=== lint: $s exit ${RC[$s]} ($(( $(date +%s) - t0 )) s)" | tee -a "$OUT"
done
bad=0
ids=$(python3 -I tests/lint/ids.py --list --step lint) || { echo "lint: FAIL: tests/lint/ids.py --list --step lint failed"; exit 1; }
for id in $ids; do
  [[ $PARTIAL == 1 && $id == lint_test_ids ]] && continue
  grep -qx "PASS $id" "$OUT" || { echo "lint: FAIL: no line 'PASS $id' (the spec's id has no script, or its script failed)"; bad=1; }
done
for s in "$@"; do
  [[ ${RC[$s]} == 0 ]] || { echo "lint: FAIL: $s exited ${RC[$s]}"; bad=1; }
done
n=$(grep -c '^PASS ' "$OUT")
[[ $bad == 0 ]] && echo "LINT PASS ($# scripts, $n PASS lines)" || echo "LINT FAIL"
exit $bad

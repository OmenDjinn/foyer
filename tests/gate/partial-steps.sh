#!/bin/bash
# The step list of `make check-partial MERGE=<name>` (spec 10.7): check lint-partial helper-test, the merge's row of
# tests/gate/partial.txt in the order of tests/check-all.sh, and merge-ids. Exit 2 for an unknown merge name.
#   tests/gate/partial-steps.sh <merge>
set -u
ROOT=$(cd "$(dirname "$0")/../.." && pwd -P)
m=${1:-}
row=$(grep -E "^${m}:" "$ROOT/tests/gate/partial.txt" 2>/dev/null)
[[ -n $m && -n $row ]] || { echo "partial-steps: unknown merge '$m'" >&2; exit 2; }
# the order of the full gate (the STEPS line of tests/check-all.sh)
order=$(grep -E '^FULL_STEPS=\(' "$ROOT/tests/check-all.sh" | sed -E 's/^FULL_STEPS=\((.*)\)/\1/')
[[ -n $order ]] || { echo "partial-steps: no FULL_STEPS line in tests/check-all.sh" >&2; exit 2; }
read -ra want <<<"${row#*:}"
out=(check lint-partial helper-test)
for s in $order; do
  for w in "${want[@]}"; do
    [[ ${w%%:*} == "$s" ]] && out+=("$w")
  done
done
for w in "${want[@]}"; do
  [[ " $order " == *" ${w%%:*} "* ]] || { echo "partial-steps: $w is not a step of tests/check-all.sh" >&2; exit 2; }
done
out+=(merge-ids)
echo "${out[*]}"

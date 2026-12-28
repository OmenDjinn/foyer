#!/bin/bash
# Runs one lint of lib/rustlints.py the way every gate lint runs: first its self-test (the checker on its own bad
# samples must fail them), then the check of the tree with its baseline allow file. Prints `PASS <id>` only when
# both hold; with a third argument the self-test has its own id and PASS line.
#   lib/run-rustlint.sh LINT ID [SELFTEST-ID]
set -u
HERE=$(cd "$(dirname "$0")" && pwd -P)
lint=$1 id=$2 stid=${3:-}
st=0; python3 -I "$HERE/rustlints.py" "$lint" --self-test || st=1
if [[ -n $stid ]]; then
  if [[ $st == 0 ]]; then echo "PASS $stid"; else echo "FAIL $stid"; fi
fi
rc=0; python3 -I "$HERE/rustlints.py" "$lint" || rc=1
if [[ $st == 0 && $rc == 0 ]]; then echo "PASS $id"; exit 0; fi
echo "FAIL $id"; exit 1

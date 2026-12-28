#!/bin/bash
# Run test ids of the phase 4 spec by the runner table of spec 10.7, and those of docs/phase6a-spec.md section 5
# (the logic is tests/gate/run_id.py; `--merge` also takes the phase 6a merges handheld orbit flow blades host).
#   tests/run-id.sh <crate|helper|script> <id>...    tests/run-id.sh --id <id>...    tests/run-id.sh --merge <name>
# Exit 0 pass; 2 an id matched no test; 1 a test or cargo failed ("cargo failed"); 75 a bench was not measured.
exec python3 -I "$(dirname "$0")/gate/run_id.py" "$@"

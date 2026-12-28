#!/bin/bash
# lint_one_witness (spec 10.9, 4.7): the identity witness (the detail suffix rule, svc: and slug: fingerprints) only in lco-base; production code only; baseline tests/lint/one_witness.allow.
# The checker is tests/lint/lib/rustlints.py one_witness; it runs its self-test first. Run by `make lint`.
exec "$(dirname "$0")/lib/run-rustlint.sh" one_witness lint_one_witness

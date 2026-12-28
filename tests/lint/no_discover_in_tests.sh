#!/bin/bash
# lint_no_discover_in_tests (spec 4.9): no LutrisPaths::discover() in test code (tests pass explicit paths); baseline tests/lint/no_discover.allow.
# The checker is tests/lint/lib/rustlints.py no_discover_in_tests; it runs its self-test first. Run by `make lint`.
exec "$(dirname "$0")/lib/run-rustlint.sh" no_discover_in_tests lint_no_discover_in_tests

#!/bin/bash
# lint_no_sql_format (spec 10.1 "Lints"): no format! with SELECT, INSERT, UPDATE or DELETE outside lco-rules and the lco-state migrations; baseline tests/lint/sql_format.allow.
# The checker is tests/lint/lib/rustlints.py no_sql_format; it runs its self-test first. Run by `make lint`.
exec "$(dirname "$0")/lib/run-rustlint.sh" no_sql_format lint_no_sql_format

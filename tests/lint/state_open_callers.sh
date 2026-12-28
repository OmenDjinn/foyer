#!/bin/bash
# lint_state_open_callers (spec 4.6, 10.9): StateDb::open( only in the start-up path (lco-ui main.rs, app.rs), the extension host attach (lco-ext host.rs) and tests.
# The checker is tests/lint/lib/rustlints.py state_open_callers; it runs its self-test first. Run by `make lint`.
exec "$(dirname "$0")/lib/run-rustlint.sh" state_open_callers lint_state_open_callers

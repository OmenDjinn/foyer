#!/bin/bash
# lint_ui_no_db (spec 10.1 "Lints", r28-TG-5): every file of crates/lco-ui/src and crates/lco-api/src: no rusqlite::, StateDb, with_state or categories::<fn> outside a closure passed to bg or a fn of tests/lint/ui_no_db.allow.
# The checker is tests/lint/lib/rustlints.py ui_no_db; it runs its self-test first. Run by `make lint`.
exec "$(dirname "$0")/lib/run-rustlint.sh" ui_no_db lint_ui_no_db

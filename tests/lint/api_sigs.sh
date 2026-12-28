#!/bin/bash
# lint_api_sigs_match (spec 10.9 "Added by the M0 completeness commit", 12.1 "M1 exit"): a signature in a settled
# docs/phase4/api-*.md (one of its first lines is `Settled by the lead at <commit>`) that is not in the crate source
# byte for byte fails. Whole items are compared, not lines: each item of a ```rust block (a fn up to its `{` or `;`,
# a struct, enum or const whole, an impl or trait header with the items inside it) must be in the source of the
# crate the file is about (api-rules: lco-rules and lco-core's sort and search; api-data: lco-state; api-lutris:
# lco-core and lco-desktop), outside test code, inside the same impl block; whitespace and comments do not count.
# A file without the settled line is not checked yet; no file at all passes. The checker's self-test runs first
# (reordered, retyped and dropped parameters, a changed return type or derive, another crate's fn, a test module's
# fn and a method of another impl must fail; real items must pass). Code: tests/lint/lib/apisigs.py.
# The spec's 10.7 table has no row for this id (decision G-10 in docs/phase4/gate.md): this script prints it.
#   tests/lint/api_sigs.sh [DOCS-DIR]     (default docs/phase4)
set -u
ROOT=$(cd "$(dirname "$0")/../.." && pwd -P)
exec python3 -I "$ROOT/tests/lint/lib/apisigs.py" ${1:+"$1"}

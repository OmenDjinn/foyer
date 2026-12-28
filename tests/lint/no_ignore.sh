#!/bin/bash
# lint_no_ignore and lint_no_ignore_fails_on_ignore (spec 10.1, 10.7): every #[ignore] in crates/, also `#[cfg_attr(<pred>, ignore)]` (G-51), has its line in tests/lint/ignore.allow; no skip or expectedFailure in helper/tests. The self-test is the second id: a temp crate with #[ignore] and a temp helper test with a skip must fail.
# The checker is tests/lint/lib/rustlints.py no_ignore; it runs its self-test first. Run by `make lint`.
exec "$(dirname "$0")/lib/run-rustlint.sh" no_ignore lint_no_ignore lint_no_ignore_fails_on_ignore

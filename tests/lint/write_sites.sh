#!/bin/bash
# lint_write_sites (spec 10.1 "Lints"): no new Lutris write call site (categories::<fn>, the helper spawn) outside lco_core::categories and lutris_helper.rs; baseline tests/lint/write_sites.allow.
# The checker is tests/lint/lib/rustlints.py write_sites; it runs its self-test first. Run by `make lint`.
exec "$(dirname "$0")/lib/run-rustlint.sh" write_sites lint_write_sites

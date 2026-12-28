# SPDX-License-Identifier: GPL-3.0-only
"""Masking of secret-looking values (D40, spec 4.4 step 9, D55). A name is secret when it contains KEY,
TOKEN, SECRET, PASSWORD or PASSWD (any case). The value of such an option, of such an env variable, and
in free text the value part of every NAME=value, --NAME=value and --NAME value token with such a NAME,
becomes `***`. No hash of any value is kept anywhere (D79). The journal's `changes` use this masking;
the comparison below is the one the journal reconcile uses ("set, cannot compare" for a secret)."""

import re

SECRET_WORDS = ("KEY", "TOKEN", "SECRET", "PASSWORD", "PASSWD")
MASK = "***"

_VALUE = r"(\"[^\"]*\"|'[^']*'|\S*)"
_ASSIGN = re.compile(r"(^|\s)(-{0,2})([A-Za-z_][A-Za-z0-9_.\-]*)=" + _VALUE)
# the value of `--NAME value`: a token that does not start with `--` (the next option) and is not a
# lone `-`; one that starts with one dash (`--token -abc`) is masked too, a short option there only
# loses its text in the masked copy (review 1 of the build, p4-rv1-code-13 (d): it was left in clear).
# crates/lco-core/src/mask.rs has the same pattern (mask_matches_the_helper).
_SPACED = re.compile(r"(^|\s)--([A-Za-z_][A-Za-z0-9_.\-]*)(\s+)(\"[^\"]*\"|'[^']*'|-?[^\s\-]\S*)")


def is_secret_name(name):
    upper = str(name).upper()
    return any(word in upper for word in SECRET_WORDS)


def mask_text(text):
    def assign(m):
        if is_secret_name(m.group(3)) and m.group(4):
            return "%s%s%s=%s" % (m.group(1), m.group(2), m.group(3), MASK)
        return m.group(0)

    def spaced(m):
        if is_secret_name(m.group(2)):
            return "%s--%s%s%s" % (m.group(1), m.group(2), m.group(3), MASK)
        return m.group(0)

    return _SPACED.sub(spaced, _ASSIGN.sub(assign, text))


def mask_value(name, value):
    """The masked form of `value` for the option or variable `name`."""
    if value is None or isinstance(value, bool):
        return value
    if is_secret_name(name):
        if isinstance(value, dict):
            return {k: (MASK if v not in (None, "") else v) for k, v in value.items()}
        return MASK if value != "" else value
    if isinstance(value, dict):
        return {k: mask_value(k, v) for k, v in value.items()}
    if isinstance(value, list):
        return [mask_value(name, v) for v in value]
    if isinstance(value, str):
        return mask_text(value)
    return value


def mask_changes(changes):
    """{section: {key: [old, new]}} with both sides masked."""
    return {
        section: {key: [mask_value(key, pair[0]), mask_value(key, pair[1])] for key, pair in keys.items()}
        for section, keys in changes.items()
    }


def compare(name, saved_masked, current):
    """Does the file still hold a value that was saved as `saved_masked` (masked text)? "equal", "differs",
    or "unknown" when the texts are equal only after masking (a secret: set, but cannot compare)."""
    current_masked = mask_value(name, current)
    if current_masked != saved_masked:
        return "differs"
    if current_masked != current:
        return "unknown"
    return "equal"

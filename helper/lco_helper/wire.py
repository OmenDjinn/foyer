# SPDX-License-Identifier: GPL-3.0-only
"""LCO1 framing (spec 4.4, D73). The reply is ONE stdout line `LCO1 <json>`; progress lines
(`LCO1 {"phase":"committing"}`) go to stderr. Lutris warnings and stray prints never reach the reply
stream: `Wire.take_stdout()` moves the real stdout aside and points fd 1 at stderr before Lutris is
imported, so even a print from C code lands in the debug log."""

import json
import os
import sys

PREFIX = "LCO1 "

# Exit codes: 0 a reply (it may say "error" for info), 2 a refusal with a code, 1 a crash of the helper.
EXIT_OK = 0
EXIT_REFUSED = 2
EXIT_CRASH = 1


class Refusal(Exception):
    """A call the helper refuses: `code` is one of the codes of spec 4.4 step 9 (and 6.2), `error` a
    plain sentence for the debug log, `extra` more fields of the reply (`key`, `expected`, ...)."""

    def __init__(self, code, error, **extra):
        super().__init__(error)
        self.code = code
        self.error = error
        self.extra = extra

    def reply(self):
        out = {"error": self.error, "code": self.code}
        out.update(self.extra)
        return out


def plain(value):
    """JSON for values Lutris keeps (tuples, sets, paths, ...): lists for sequences, text for the rest."""
    if isinstance(value, (tuple, set, frozenset)):
        return [plain(v) for v in value]
    if isinstance(value, dict):
        return {str(k): plain(v) for k, v in value.items()}
    if isinstance(value, list):
        return [plain(v) for v in value]
    if value is None or isinstance(value, (bool, int, float, str)):
        return value
    return str(value)


def encode(obj):
    return PREFIX + json.dumps(plain(obj), ensure_ascii=False, sort_keys=True, separators=(",", ":"))


class Wire:
    def __init__(self):
        self._out = None

    def take_stdout(self):
        """Keep a private copy of fd 1 for the reply and send everything else written to fd 1 to stderr."""
        sys.stdout.flush()
        fd = os.dup(1)
        os.dup2(2, 1)
        self._out = os.fdopen(fd, "w", encoding="utf-8")

    def reply(self, obj):
        line = encode(obj) + "\n"
        if self._out is None:
            sys.stdout.write(line)
            sys.stdout.flush()
        else:
            self._out.write(line)
            self._out.flush()

    @staticmethod
    def phase(name, **extra):
        """A progress line on stderr, for example committing (the console's kill timeout ends there)."""
        body = {"phase": name}
        body.update(extra)
        sys.stderr.write(encode(body) + "\n")
        sys.stderr.flush()

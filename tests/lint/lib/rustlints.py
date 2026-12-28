#!/usr/bin/env python3
"""The source lints of spec 10.1 "Lints" and 10.9 that read Rust files, with their baselines.

    rustlints.py LINT [--root DIR] [--allow FILE]     check the tree; exit 1 on a failure
    rustlints.py LINT --self-test                      run LINT on its own bad samples; it must fail them

LINT is one of: write_sites, no_sql_format, ui_no_db, one_witness, state_open_callers, no_discover_in_tests,
no_ignore. The shell scripts tests/lint/<lint>.sh call this module and print the PASS lines of the spec ids.

A hit is a place in the source (file, enclosing fn) where the lint's pattern matches. Comments never hit; string
contents hit only where the lint is about a string (SQL text, "slug:" fingerprints). A hit is allowed by a line
of the lint's allow file (a baseline, spec 10.1 "Baselines"):

    path | what | reason | removed by

`what` is the enclosing fn name, `(top level)` for a hit outside any fn, or `*` for every hit of the file. A line
without a reason fails; a line whose hit is gone fails too (the list only shrinks). `removed by` names the agent row
or commit that deletes the hit, or `permanent`.

Test code (a `#[cfg(test)]` item, a file under a `tests/` folder, a file whose name has `_tests`, or a file that a
`#[cfg(test)] #[path = ...] mod` includes) is skipped by the lints that read production code only (decision G-5 in
docs/phase4/gate.md); `no_sql_format` and `no_ignore` read it too, and `no_discover_in_tests` reads only it.
"""

import argparse
import pathlib
import re
import sys
import tempfile

ROOT = pathlib.Path(__file__).resolve().parents[3]
TOP = "(top level)"


# ---------------------------------------------------------------- masking
def mask(text):
    """Two views of a Rust source with the same length and line breaks: `code` has comments and the contents of
    string and char literals blanked; `nocom` has only the comments blanked."""
    code, nocom = list(text), list(text)
    n, i = len(text), 0

    def blank(view, a, b):
        for k in range(a, b):
            if view[k] != "\n":
                view[k] = " "

    while i < n:
        c = text[i]
        if c == "/" and i + 1 < n and text[i + 1] == "/":
            j = text.find("\n", i)
            j = n if j < 0 else j
            blank(code, i, j)
            blank(nocom, i, j)
            i = j
            continue
        if c == "/" and i + 1 < n and text[i + 1] == "*":
            depth, j = 1, i + 2
            while j < n and depth:
                if text.startswith("/*", j):
                    depth, j = depth + 1, j + 2
                elif text.startswith("*/", j):
                    depth, j = depth - 1, j + 2
                else:
                    j += 1
            blank(code, i, j)
            blank(nocom, i, j)
            i = j
            continue
        prev = text[i - 1] if i else " "
        m = re.compile(r'b?r(#*)"').match(text, i) if c in "br" and not (prev.isalnum() or prev == "_") else None
        if m:
            end = text.find('"' + m.group(1), m.end())
            end = n if end < 0 else end
            blank(code, m.end(), end)
            i = end + 1 + len(m.group(1))
            continue
        if c == '"' or (c == "b" and i + 1 < n and text[i + 1] == '"' and not (prev.isalnum() or prev == "_")):
            start = i + (2 if c == "b" else 1)
            j = start
            while j < n and text[j] != '"':
                j += 2 if text[j] == "\\" else 1
            blank(code, start, min(j, n))
            i = j + 1
            continue
        if c == "'":
            if i + 1 < n and text[i + 1] == "\\":
                j = text.find("'", i + 2)
                if j > 0 and j - i < 12:
                    blank(code, i + 1, j)
                    i = j + 1
                    continue
            elif i + 2 < n and text[i + 2] == "'":
                blank(code, i + 1, i + 2)
                i += 3
                continue
        i += 1
    return "".join(code), "".join(nocom)


def match_close(code, start, open_ch, close_ch):
    """Index just past the bracket that closes the one at `start` (code view), or len(code)."""
    depth = 0
    for k in range(start, len(code)):
        ch = code[k]
        if ch == open_ch:
            depth += 1
        elif ch == close_ch:
            depth -= 1
            if depth == 0:
                return k + 1
    return len(code)


CFG_TEST = re.compile(r"#\[\s*cfg\s*\(\s*(?:all\s*\(\s*)?test\b")
FN = re.compile(r"\bfn\s+([A-Za-z_][A-Za-z0-9_]*)")
# `bg(..)` and the writer queue `write_job(..)` (spec 9 `lco-writer`; ui M2 step 2): both run the closure on a worker
BG = re.compile(r"(?<![A-Za-z0-9_])(?:bg|write_job)\s*\(")
PATH_ATTR = re.compile(r'#\[\s*path\s*=\s*"([^"]+)"\s*\]')


class Source:
    def __init__(self, path, rel, text):
        self.path, self.rel, self.text = path, rel, text
        self.code, self.nocom = mask(text)
        self.line_starts = [0] + [m.end() for m in re.finditer("\n", text)]
        self.test_ranges, self.test_mods = self._test_items()
        self.fns = self._fns()
        self.bgs = self._bgs()

    def line_of(self, pos):
        lo, hi = 0, len(self.line_starts) - 1
        while lo < hi:
            mid = (lo + hi + 1) // 2
            if self.line_starts[mid] <= pos:
                lo = mid
            else:
                hi = mid - 1
        return lo + 1

    def _item_end(self, pos):
        """From `pos` (after attributes), the end of the item: its closing brace, or its `;`."""
        k = pos
        while k < len(self.code):
            ch = self.code[k]
            if ch == "{":
                return match_close(self.code, k, "{", "}"), "block"
            if ch == ";":
                return k + 1, "decl"
            if ch == "(":
                k = match_close(self.code, k, "(", ")")
                continue
            k += 1
        return len(self.code), "decl"

    def _test_items(self):
        ranges, mods = [], []
        for m in CFG_TEST.finditer(self.code):
            k = match_close(self.code, m.start() + 1, "[", "]")
            # further attributes
            while True:
                rest = re.compile(r"\s*#\[").match(self.code, k)
                if not rest:
                    break
                k = match_close(self.code, rest.end() - 1, "[", "]")
            end, kind = self._item_end(k)
            ranges.append((m.start(), end))
            if kind == "decl":
                decl = self.nocom[m.start():end]
                mm = re.search(r"\bmod\s+([A-Za-z_][A-Za-z0-9_]*)\s*;", decl)
                if mm:
                    pa = PATH_ATTR.search(decl)
                    mods.append(pa.group(1) if pa else mm.group(1) + ".rs")
        return ranges, mods

    def _fns(self):
        out = []
        for m in FN.finditer(self.code):
            k = m.end()
            # the body starts at the first `{` outside parentheses and angle-free text, before any `;`
            while k < len(self.code) and self.code[k] not in "{;":
                if self.code[k] == "(":
                    k = match_close(self.code, k, "(", ")")
                    continue
                k += 1
            if k < len(self.code) and self.code[k] == "{":
                out.append((m.start(), match_close(self.code, k, "{", "}"), m.group(1)))
        return out

    def _bgs(self):
        """The bodies of the closures passed straight to `bg(...)`: `bg(move || { .. })`, `bg(|| expr)`. Only the
        body runs on the worker; anything else inside the parentheses (an argument expression, a block that builds
        the closure) runs on the UI thread before the job is queued, so it is not exempt."""
        out = []
        for m in BG.finditer(self.code):
            if re.search(r"\bfn\s+$", self.code[max(0, m.start() - 8):m.start()]):
                continue
            paren = self.code.index("(", m.start())
            end = match_close(self.code, paren, "(", ")")
            c = re.compile(r"\s*(?:move\s*)?\|").match(self.code, paren + 1)
            if not c:
                continue
            bar = self.code.find("|", c.end())   # the end of the parameters (`||`: right after the first bar)
            if bar < 0 or bar >= end:
                continue
            k = bar + 1
            while k < end and self.code[k].isspace():
                k += 1
            if k < end and self.code[k] == "{":
                out.append((k, match_close(self.code, k, "{", "}")))
            else:
                out.append((k, end - 1))
        return out

    def in_test(self, pos):
        return any(a <= pos < b for a, b in self.test_ranges)

    def in_bg(self, pos):
        return any(a <= pos < b for a, b in self.bgs)

    def fn_at(self, pos):
        best = None
        for a, b, name in self.fns:
            if a <= pos < b and (best is None or a > best[0]):
                best = (a, name)
        return best[1] if best else TOP


def is_test_file(rel, test_files):
    p = pathlib.PurePosixPath(rel)
    return "tests" in p.parts[:-1] or "_tests" in p.name or p.name == "tests.rs" or rel in test_files


def load_sources(root, base="crates"):
    root = pathlib.Path(root)
    files = sorted(p for p in (root / base).rglob("*.rs") if "target" not in p.relative_to(root).parts)
    sources = {}
    for p in files:
        rel = p.relative_to(root).as_posix()
        sources[rel] = Source(p, rel, p.read_text(encoding="utf-8", errors="replace"))
    test_files = set()
    for rel, s in sources.items():
        for mod in s.test_mods:
            test_files.add((pathlib.PurePosixPath(rel).parent / mod).as_posix())
    return sources, test_files


# ---------------------------------------------------------------- allow files
class AllowError(Exception):
    pass


def read_allow(path):
    """[(line no, path, what, reason, removed_by, raw)]; a malformed line or a line without a reason raises."""
    out, errors = [], []
    p = pathlib.Path(path)
    if not p.exists():
        return out, errors
    for n, raw in enumerate(p.read_text(encoding="utf-8").splitlines(), 1):
        line = raw.strip()
        if not line or line.startswith("#"):
            continue
        cols = [c.strip() for c in line.split(" | ")]
        if len(cols) != 4 or not all(cols[:2]):
            errors.append(f"{p.name}:{n}: want `path | what | reason | removed by`: {raw}")
            continue
        if not cols[2] or not cols[3]:
            errors.append(f"{p.name}:{n}: a line needs a reason and a `removed by`: {raw}")
            continue
        out.append((n, cols[0], cols[1], cols[2], cols[3], raw))
    return out, errors


def judge(hits, allow_path, label):
    """hits: [(rel, fn, line, text)]. Returns failure lines (new hits, stale allow lines, bad allow lines)."""
    lines, bad = read_allow(allow_path) if allow_path else ([], [])
    used = set()
    for rel, fn, ln, text in hits:
        hit_ok = False
        for n, path, what, _r, _rb, _raw in lines:
            if path == rel and (what == "*" or what == fn):
                used.add(n)
                hit_ok = True
        if not hit_ok:
            bad.append(f"{rel}:{ln}: {label} in {fn}: {text.strip()[:140]}")
    for n, path, what, _r, _rb, raw in lines:
        if n not in used:
            bad.append(f"{pathlib.Path(allow_path).name}:{n}: stale line, its hit is gone: {raw.strip()}")
    return bad


# ---------------------------------------------------------------- the lints
CAT_CALL = re.compile(r"\bcategories::(?:([a-z_][a-z0-9_]*)|\{([^}]*)\})")


def cat_hits(view):
    """`categories::<fn or module>` and `categories::{..., fn, ...}`; `categories::Flag` (a type) is not a hit."""
    for m in CAT_CALL.finditer(view):
        if m.group(1) or any(re.match(r"\s*[a-z_]", item) for item in (m.group(2) or "").split(",") if item.strip()):
            yield m.start()


def lint_write_sites(sources, test_files):
    hits = []
    for rel, s in sources.items():
        if rel.startswith("crates/lco-core/src/categories/") or rel == "crates/lco-core/src/lutris_helper.rs":
            continue
        if is_test_file(rel, test_files):
            continue
        spots = list(cat_hits(s.code))
        spots += [m.start() for m in re.finditer(r"\blutris_helper::[a-z_]", s.code)]
        spots += [m.start() for m in re.finditer(r"lco_lutris_helper", s.nocom)]
        for pos in sorted(set(spots)):
            if not s.in_test(pos):
                hits.append((rel, s.fn_at(pos), s.line_of(pos), s.text.splitlines()[s.line_of(pos) - 1]))
    return hits


SQL_WORD = re.compile(r"\b(SELECT|INSERT|UPDATE|DELETE)\b")
FORMAT = re.compile(r"\bformat!\s*\(\s*")
STRLIT = re.compile(r'(b?r(#*)"(.*?)"\2|"((?:[^"\\]|\\.)*)")', re.S)


def lint_no_sql_format(sources, test_files):
    hits = []
    for rel, s in sources.items():
        if rel.startswith("crates/lco-rules/"):
            continue
        if rel.startswith("crates/lco-state/src/") and pathlib.PurePosixPath(rel).name.startswith("migrat"):
            continue
        for m in FORMAT.finditer(s.code):
            lit = STRLIT.match(s.nocom, m.end())
            if lit and SQL_WORD.search(lit.group(3) if lit.group(3) is not None else (lit.group(4) or "")):
                ln = s.line_of(m.start())
                hits.append((rel, s.fn_at(m.start()), ln, s.text.splitlines()[ln - 1]))
    return hits


UI_DB = re.compile(r"rusqlite::|\bStateDb\b|\bwith_state\b")


def lint_ui_no_db(sources, test_files):
    hits = []
    for rel, s in sources.items():
        if not rel.startswith(("crates/lco-ui/src/", "crates/lco-api/src/")) or is_test_file(rel, test_files):
            continue
        spots = [m.start() for m in UI_DB.finditer(s.code)] + list(cat_hits(s.code))
        for pos in sorted(set(spots)):
            if s.in_test(pos) or s.in_bg(pos):
                continue
            ln = s.line_of(pos)
            hits.append((rel, s.fn_at(pos), ln, s.text.splitlines()[ln - 1]))
    return hits


RSPLIT = re.compile(r"\.\s*(?:rsplit\s*\(\s*'-'\s*\)|rsplitn\s*\(\s*2\s*,\s*'-'\s*\)|rsplit_once\s*\(\s*'-'\s*\))")
FP_LIT = re.compile(r'"(?:svc|slug):')


def receiver_words(view, pos):
    """The identifiers of the expression chain right before `pos` (`g.configpath`, `self.detail.as_str()`)."""
    k, words = pos, []
    while k > 0:
        seg = view[:k]
        m = re.search(r"([A-Za-z_][A-Za-z0-9_]*)\s*(\(\s*\))?\s*$", seg)
        if not m:
            break
        words.append(m.group(1))
        k = m.start()
        dot = re.search(r"\.\s*$", view[:k])
        if not dot:
            break
        k = dot.start()
    return words


def lint_one_witness(sources, test_files):
    hits = []
    for rel, s in sources.items():
        if rel.startswith("crates/lco-base/") or is_test_file(rel, test_files):
            continue
        spots = []
        for m in RSPLIT.finditer(s.nocom):
            if any(w in word.lower() for word in receiver_words(s.nocom, m.start()) for w in ("config", "detail", "path")):
                spots.append(m.start())
        spots += [m.start() for m in FP_LIT.finditer(s.nocom)]
        for pos in sorted(set(spots)):
            if s.in_test(pos):
                continue
            ln = s.line_of(pos)
            hits.append((rel, s.fn_at(pos), ln, s.text.splitlines()[ln - 1]))
    return hits


# spec 4.6: StateDb::open( only in the start-up path, lco-ext's host attach and tests (decision G-6: the places
# are built in, not an allow file: the start-up path is main.rs and app.rs of lco-ui, the attach is host.rs)
STATE_OPEN_PLACES = ("crates/lco-state/src/", "crates/lco-ui/src/main.rs", "crates/lco-nxe/src/live/org.rs",
                     "crates/lco-ext/src/host.rs")


def lint_state_open_callers(sources, test_files):
    hits = []
    for rel, s in sources.items():
        if is_test_file(rel, test_files) or any(rel == p or (p.endswith("/") and rel.startswith(p))
                                                 for p in STATE_OPEN_PLACES):
            continue
        for m in re.finditer(r"\bStateDb::open\s*\(", s.code):
            if s.in_test(m.start()):
                continue
            ln = s.line_of(m.start())
            hits.append((rel, s.fn_at(m.start()), ln, s.text.splitlines()[ln - 1]))
    return hits


def lint_no_discover_in_tests(sources, test_files):
    hits = []
    for rel, s in sources.items():
        whole = is_test_file(rel, test_files)
        for m in re.finditer(r"\bLutrisPaths::discover\s*\(\s*\)", s.code):
            if whole or s.in_test(m.start()):
                ln = s.line_of(m.start())
                hits.append((rel, s.fn_at(m.start()), ln, s.text.splitlines()[ln - 1]))
    return hits


IGNORE = re.compile(r"#\[\s*ignore\b")
CFG_ATTR = re.compile(r"#\[\s*cfg_attr\s*\(")
PY_SKIP = re.compile(r"\b(skip|skipIf|skipUnless|expectedFailure|skipTest|SkipTest)\b")


def split_top(text):
    """The top-level comma-separated parts of an attribute's arguments (brackets nest; a comma inside a string does
    not split)."""
    parts, depth, cur, quote, esc = [], 0, [], False, False
    for ch in text:
        if quote:
            if esc:
                esc = False
            elif ch == "\\":
                esc = True
            elif ch == '"':
                quote = False
        elif ch == '"':
            quote = True
        elif ch in "([{":
            depth += 1
        elif ch in ")]}":
            depth -= 1
        elif ch == "," and depth == 0:
            parts.append("".join(cur).strip())
            cur = []
            continue
        cur.append(ch)
    parts.append("".join(cur).strip())
    return [x for x in parts if x]


def cfg_attr_ignore(args):
    """For the arguments of `#[cfg_attr(<pred>, attr, ...)]` (comments blanked, strings kept): the predicate under
    which the test is ignored when one attr is `ignore` or `ignore = ".."` (a nested cfg_attr gives `all(a, b)`);
    None when no attr ignores."""
    parts = split_top(args)
    for a in parts[1:]:
        if re.match(r"ignore\b", a):
            return parts[0]
        m = re.match(r"cfg_attr\s*\((.*)\)\s*$", a, re.S)
        inner = cfg_attr_ignore(m.group(1)) if m else None
        if inner is not None:
            return f"all({parts[0]}, {inner})"
    return None


def cfg_attr_ignores(s):
    """[(start, end, predicate)] of every `#[cfg_attr(..)]` of a Source that ignores a test under that predicate."""
    out = []
    for m in CFG_ATTR.finditer(s.code):
        close = match_close(s.code, m.end() - 1, "(", ")")
        pred = cfg_attr_ignore(s.nocom[m.end():close - 1])
        if pred is not None:
            out.append((m.start(), match_close(s.code, m.start() + 1, "[", "]"), pred))
    return out


def lint_no_ignore(sources, test_files, root=ROOT):
    """#[ignore] in crates/, also as `#[cfg_attr(<pred>, ignore)]` (G-51): every one needs an allow line naming its
    test fn (the reason lives there when the attribute has no reason string); unittest skips in helper/tests always
    fail."""
    hits = []
    for rel, s in sources.items():
        found = [(m.start(), match_close(s.code, m.start() + 1, "[", "]"), None) for m in IGNORE.finditer(s.code)]
        for start, end, pred in sorted(found + cfg_attr_ignores(s)):
            fm = FN.search(s.code, end)
            name = fm.group(1) if fm else TOP
            ln = s.line_of(start)
            attr = s.nocom[start:end]
            reason = "" if re.search(r'ignore\s*=\s*"', attr) else " (no reason string)"
            how = "" if pred is None else f" (ignored under cfg_attr({pred}, ..))"
            hits.append((rel, name, ln, s.text.splitlines()[ln - 1] + reason + how))
    extra = []
    helper = pathlib.Path(root) / "helper" / "tests"
    if helper.is_dir():
        for p in sorted(helper.rglob("*.py")):
            for n, line in enumerate(p.read_text(encoding="utf-8", errors="replace").splitlines(), 1):
                code = line.split("#", 1)[0]
                if PY_SKIP.search(code):
                    extra.append(f"{p.relative_to(root)}:{n}: a skipped or expected-failure test: {line.strip()}")
    return hits, extra


LINTS = {
    "write_sites": (lint_write_sites, "tests/lint/write_sites.allow", "a Lutris write call site"),
    "no_sql_format": (lint_no_sql_format, "tests/lint/sql_format.allow", "format! with SQL"),
    "ui_no_db": (lint_ui_no_db, "tests/lint/ui_no_db.allow", "a database or Lutris call outside bg"),
    "one_witness": (lint_one_witness, "tests/lint/one_witness.allow", "a second copy of the identity witness"),
    "state_open_callers": (lint_state_open_callers, None, "StateDb::open( outside the start-up path"),
    "no_discover_in_tests": (lint_no_discover_in_tests, "tests/lint/no_discover.allow",
                             "LutrisPaths::discover() in a test"),
    "no_ignore": (lint_no_ignore, "tests/lint/ignore.allow", "an #[ignore]d test"),
}


def run(lint, root, allow):
    fn, default_allow, label = LINTS[lint]
    sources, test_files = load_sources(root)
    allow = allow if allow is not None else (pathlib.Path(root) / default_allow if default_allow else None)
    if lint == "no_ignore":
        hits, extra = fn(sources, test_files, root)
    else:
        hits, extra = fn(sources, test_files), []
    return judge(hits, allow, label) + extra, len(sources), len(hits)


# ---------------------------------------------------------------- self-tests: each lint must fail its bad sample
SAMPLES = {
    "write_sites": ('fn hide(p: &P) { lco_core::categories::set_flag(p, 1, Flag::Hidden, true, None).ok(); }\n'
                    'fn typed(_f: lco_core::categories::Flag) {}\n', 1),
    "no_sql_format": ('fn q(t: &str) -> String { format!("SELECT id FROM {t} WHERE x = 1") }\n'
                      'fn ok(t: &str) -> String { format!("select is a word, {t}") }\n', 1),
    "ui_no_db": ('fn draw(h: &mut Hub) { h.with_state(|s| s.kv_get("a")); }\n'
                 'fn job(h: &mut Hub) { h.bg(move || { with_state(|s| s.kv_get("a")); Bg::None }); }\n'
                 'fn short(h: &mut Hub) { h.bg(|| with_state(|s| s.kv_get("a"))); }\n'
                 'fn queued(h: &mut Hub) { h.write_job(move || { with_state(|s| s.kv_get("a")); Bg::None }); }\n'
                 # evaluated on the UI thread before the job is queued: an argument expression, a block that builds
                 # the closure
                 'fn eager(h: &mut Hub) { h.bg(job_for(h.with_state(|s| s.kv_get("a")))); }\n'
                 'fn built(h: &mut Hub) { h.bg({ let v = h.with_state(|s| s.kv_get("a")); move || { drop(v); Bg::None } }); }\n',
                 3),
    "one_witness": ('fn suffix(configpath: &str) -> &str { configpath.rsplit(\'-\').next().unwrap() }\n'
                    'fn fp(id: &str) -> String { format!("slug:{id}") }\n'
                    'fn name(n: &str) -> &str { n.rsplit(\'-\').next().unwrap() }\n', 2),
    "state_open_callers": ('fn load(p: &Path) { let _db = StateDb::open(p).unwrap(); }\n'
                           'fn other(p: &Path) { let _db = StateDb::open_no_migrate(p, true).unwrap(); }\n', 1),
    "no_discover_in_tests": ('fn real() { let _ = LutrisPaths::discover(); }\n'
                             '#[cfg(test)]\nmod tests {\n    #[test]\n    fn t() { let _ = LutrisPaths::discover(); }\n}\n',
                             1),
    "no_ignore": ('#[test]\n#[ignore = "needs a fixture"]\nfn slow() {}\n#[test]\n#[ignore]\nfn bare() {}\n'
                  # the cfg_attr forms (G-51): with and without a reason, nested; an allow() under cfg_attr is no hit
                  '#[test]\n#[cfg_attr(not(feature = "e2e"), ignore)]\nfn gated() {}\n'
                  '#[test]\n#[cfg_attr(test, ignore = "needs a, b")]\nfn gated_reason() {}\n'
                  '#[test]\n#[cfg_attr(unix, cfg_attr(test, ignore))]\nfn nested() {}\n'
                  '#[test]\n#[cfg_attr(test, allow(dead_code), must_use)]\nfn not_ignored() {}\n', 5),
}


def self_test(lint):
    """The lint on a temp tree with its bad sample and no allow lines must report exactly the sample's hits; with an
    allow line per hit it must pass; with one stale allow line it must fail again."""
    text, want = SAMPLES[lint]
    problems = []
    with tempfile.TemporaryDirectory(prefix=f"lco-lint-{lint}-") as tmp:
        rel = "crates/lco-ui/src/sample.rs"
        p = pathlib.Path(tmp) / rel
        p.parent.mkdir(parents=True)
        p.write_text(text)
        allow = pathlib.Path(tmp) / "sample.allow"
        allow.write_text("")
        bad, _n, nhits = run(lint, tmp, allow)
        if nhits != want or len(bad) != want:
            problems.append(f"the bad sample gave {nhits} hits and {len(bad)} failures, want {want}: {bad}")
        sources, test_files = load_sources(tmp)
        fn = LINTS[lint][0]
        hits = fn(sources, test_files, tmp)[0] if lint == "no_ignore" else fn(sources, test_files)
        allow.write_text("".join(f"{r} | {f} | sample | permanent\n" for r, f, _l, _t in hits))
        bad, _n, _h = run(lint, tmp, allow)
        if bad:
            problems.append(f"an allow line per hit did not pass: {bad}")
        allow.write_text(allow.read_text() + f"{rel} | gone_fn | sample | permanent\n")
        bad, _n, _h = run(lint, tmp, allow)
        if len(bad) != 1 or "stale" not in bad[0]:
            problems.append(f"a stale allow line did not fail: {bad}")
        allow.write_text(f"{rel} | * |  | permanent\n")
        bad, _n, _h = run(lint, tmp, allow)
        if not any("needs a reason" in b for b in bad):
            problems.append("an allow line without a reason did not fail")
        if lint == "no_ignore":
            h = pathlib.Path(tmp) / "helper" / "tests"
            h.mkdir(parents=True)
            (h / "test_x.py").write_text("import _guard\nimport unittest\n@unittest.skip('x')\ndef test_a(): pass\n")
            allow.write_text("".join(f"{r} | {f} | sample | permanent\n" for r, f, _l, _t in hits))
            bad, _n, _h = run(lint, tmp, allow)
            if not any("skipped" in b for b in bad):
                problems.append("a unittest skip in helper/tests did not fail")
    return problems


def main(argv=None):
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("lint", choices=sorted(LINTS))
    ap.add_argument("--root", default=str(ROOT))
    ap.add_argument("--allow")
    ap.add_argument("--self-test", action="store_true")
    ap.add_argument("--hits", action="store_true", help="print every hit as an allow line (to seed a baseline)")
    a = ap.parse_args(argv)
    if a.self_test:
        problems = self_test(a.lint)
        for pr in problems:
            print(f"FAIL {a.lint} self-test: {pr}")
        print(f"{a.lint}: self-test {'failed' if problems else 'ok (the bad sample fails, the baseline rules hold)'}")
        return 1 if problems else 0
    if a.hits:
        sources, test_files = load_sources(a.root)
        fn = LINTS[a.lint][0]
        hits = fn(sources, test_files, a.root)[0] if a.lint == "no_ignore" else fn(sources, test_files)
        for rel, f, ln, text in hits:
            print(f"{rel} | {f} | ? | ?    # line {ln}: {text.strip()[:100]}")
        return 0
    bad, nfiles, nhits = run(a.lint, a.root, pathlib.Path(a.allow) if a.allow else None)
    for b in bad:
        print(f"FAIL {a.lint}: {b}")
    print(f"{a.lint}: {nfiles} files, {nhits} hits, {len(bad)} failures")
    return 1 if bad else 0


if __name__ == "__main__":
    sys.exit(main())

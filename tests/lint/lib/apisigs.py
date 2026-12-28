#!/usr/bin/env python3
"""lint_api_sigs_match (spec 10.9 "Added by the M0 completeness commit", 12.1 "M1 exit"): a signature in a settled
docs/phase4/api-<name>.md that is not in the crate source byte for byte fails.

    apisigs.py [DOCS-DIR] [--root DIR]     check; exit 1 on a failure
    apisigs.py --self-test                 the checker on its own temp crates and docs; exit 1 when it is wrong

A file is settled when one of its first five lines starts with `Settled by the lead at <commit>`; a file without it
is not checked yet, and no file at all passes. Each ```rust block of a settled file is read as Rust items, comments
left out:

  fn            from the first token of the item (its attributes included) to its first `{` or `;`; a body that
                the block shows is part of the item
  struct, enum, union, const, static, type, use, mod x;, macro_rules!   the whole item
  a struct whose shown body has no field (`pub struct X {` then only a comment such as `// private fields`, then
                `}`): its attributes and header up to its `{`, and the struct in the source must have no `pub` field
                (`pub(crate)` and the like are private to the ui); an enum or union is always compared whole (G-45)
  impl, trait, mod x {    the header up to its `{` is an item, and the items inside are looked for inside that block
                          of the source (the doc's `}` closes it; a block that ends first closes it too)

An item matches when its token sequence (whitespace and line breaks ignored, comments left out on both sides) is in
the source of the crate the file is about (CRATES below: `crates/<crate>/src`, test code left out: `#[cfg(test)]`
items, `tests/` folders, files a `#[cfg(test)] mod` includes), inside the matching impl, trait or mod block for an
item that the doc shows inside one. So a reordered, retyped, dropped or added parameter, a changed return type, a
derive taken away or a method moved to another type fails, and so does a line of another crate or of a test.
"""

import argparse
import pathlib
import re
import sys
import tempfile

HERE = pathlib.Path(__file__).resolve().parent
ROOT = HERE.parents[2]
sys.path.insert(0, str(HERE))
import rustlints  # noqa: E402  (test ranges and test files, the same rules as the other source lints)

# spec 12.1 "M1 exit": rules, data and lutris commit api-rules.md, api-data.md and api-lutris.md
# (api-rules.md also lists `sort.rs` and `search.rs` of lco-core, which 12.1 gives the rules row; api-lutris.md
# lists `lco_desktop::lutris`)
CRATES = {"api-rules.md": ("lco-rules", "lco-core"), "api-data.md": ("lco-state",),
          "api-lutris.md": ("lco-core", "lco-desktop")}
SETTLED = re.compile(r"^Settled by the lead at \S+")
BLOCK = re.compile(r"^```rust\n(.*?)^```", re.S | re.M)

TOKEN = re.compile(r"""
    (?P<raw>b?r(?P<h>\#*)".*?"(?P=h))
  | (?P<str>b?"(?:[^"\\]|\\.)*")
  | (?P<chr>b?'(?:\\(?:x[0-9a-fA-F]{2}|u\{[0-9a-fA-F]+\}|.)|[^'\\\n])')
  | (?P<life>'[A-Za-z_][A-Za-z0-9_]*)
  | (?P<word>[A-Za-z0-9_]+)
  | (?P<op>->|=>|::)
  | (?P<ws>\s+)
  | (?P<p>.)
""", re.X | re.S)


class Tok:
    __slots__ = ("t", "line")

    def __init__(self, t, line):
        self.t, self.line = t, line


def tokens(text, first_line=1):
    """The tokens of Rust text, comments left out; each with its line number."""
    out, i, n, line = [], 0, len(text), first_line
    while i < n:
        if text.startswith("//", i):
            j = text.find("\n", i)
            i = n if j < 0 else j
            continue
        if text.startswith("/*", i):
            depth, j = 1, i + 2
            while j < n and depth:
                if text.startswith("/*", j):
                    depth, j = depth + 1, j + 2
                elif text.startswith("*/", j):
                    depth, j = depth - 1, j + 2
                else:
                    j += 1
            line += text.count("\n", i, j)
            i = j
            continue
        m = TOKEN.match(text, i)
        if m.lastgroup != "ws":
            out.append(Tok(m.group(0), line))
        line += m.group(0).count("\n")
        i = m.end()
    return out


def match_close(toks, k):
    """Index just past the bracket that closes the one at toks[k]."""
    pairs = {"{": "}", "(": ")", "[": "]"}
    o, c, depth = toks[k].t, pairs[toks[k].t], 0
    for j in range(k, len(toks)):
        if toks[j].t == o:
            depth += 1
        elif toks[j].t == c:
            depth -= 1
            if depth == 0:
                return j + 1
    return len(toks)


def scan(toks, k, stops, opens, angles=False):
    """The index of the first token in `stops` at depth 0 from k (len(toks) if none); the brackets in `opens` nest,
    and with `angles` also `<` `>` (`->` is one token, so its `>` is not counted)."""
    depth, angle = 0, 0
    closers = {{"(": ")", "[": "]", "{": "}"}[o] for o in opens}
    while k < len(toks):
        t = toks[k].t
        if depth == 0 and angle == 0 and t in stops:
            return k
        if t in opens:
            depth += 1
        elif t in closers:
            depth -= 1
        elif angles and t == "<":
            angle += 1
        elif angles and t == ">" and angle > 0:
            angle -= 1
        k += 1
    return len(toks)


QUALS = {"pub", "async", "unsafe", "default", "auto", "extern"}
STARTS = QUALS | {"fn", "struct", "enum", "union", "trait", "impl", "type", "const", "static", "use", "mod",
                  "macro_rules", "#"}


def item_kind(toks, i):
    """('fn' | 'data' | 'block' | 'decl' | 'macro', index of the keyword) or (None, i)."""
    k = i
    while k < len(toks):
        t = toks[k].t
        if t == "pub":
            k += 1
            if k < len(toks) and toks[k].t == "(":
                k = match_close(toks, k)
            continue
        if t == "extern":
            k += 1
            if k < len(toks) and toks[k].t.startswith('"'):
                k += 1
            if k < len(toks) and toks[k].t == "crate":
                return "decl", k
            continue
        if t in ("async", "unsafe", "default", "auto"):
            k += 1
            continue
        if t == "const":
            j = k + 1
            while j < len(toks) and toks[j].t in ("async", "unsafe", "extern") or (
                    j < len(toks) and toks[j].t.startswith('"')):
                j += 1
            if j < len(toks) and toks[j].t == "fn":
                return "fn", j
            return "decl", k
        if t == "fn":
            return "fn", k
        if t in ("struct", "enum", "union"):
            return "data", k
        if t in ("trait", "impl"):
            return "block", k
        if t == "mod":
            j = scan(toks, k, {"{", ";"}, "([")
            return ("block" if j < len(toks) and toks[j].t == "{" else "decl"), k
        if t in ("static", "type", "use"):
            return "decl", k
        if t == "macro_rules":
            return "macro", k
        return None, i
    return None, i


class Unit:
    def __init__(self, toks, ctx, line, opaque=False):
        self.toks, self.ctx, self.line = toks, ctx, line   # ctx: the headers (token lists) of the blocks around it
        self.opaque = opaque   # a struct shown without fields: toks end with its `{`

    def text(self, limit=160):
        s = " ".join(t.t for t in self.toks)
        return s if len(s) <= limit else s[:limit - 3] + "..."


def parse(toks, i, ctx, units, errors):
    """Read items from toks[i:] into units; returns the index after the `}` that closes ctx (or the end)."""
    attrs = []
    n = len(toks)
    while i < n:
        t = toks[i].t
        if t == "}":
            if ctx:
                return i + 1
            errors.append(f"line {toks[i].line}: a `}}` that closes no impl, trait or mod")
            i += 1
            continue
        if t == "#" and i + 1 < n and toks[i + 1].t in ("[", "!"):
            j = i + 1 + (toks[i + 1].t == "!")
            if j < n and toks[j].t == "[":
                end = match_close(toks, j)
                attrs += toks[i:end]
                i = end
                continue
        kind, kw = item_kind(toks, i)
        if kind is None:
            errors.append(f"line {toks[i].line}: not a Rust item: `{t}` (a settled block holds items copied from "
                          "the code)")
            ln = toks[i].line
            while i < n and toks[i].t != "}" and toks[i].line == ln:
                i += 1
            attrs = []
            continue
        start_line = (attrs[0] if attrs else toks[i]).line
        if kind == "fn":
            j = scan(toks, kw, {"{", ";"}, "([")
            if j >= n:
                errors.append(f"line {start_line}: a fn without `{{` or `;`")
                return n
            end = j + 1
            if toks[j].t == "{" and j + 1 < n:
                nxt = toks[j + 1]
                if nxt.t == "}" and nxt.line == toks[j].line:
                    end = j + 2   # `{}` on one line: an empty body
                elif nxt.t != "}" and nxt.t not in STARTS:
                    end = match_close(toks, j)   # the block shows the body
            units.append(Unit(attrs + toks[i:end], ctx, start_line))
            i = end
        elif kind == "data":
            j = scan(toks, kw, {"{", ";", "("}, "[", angles=True)
            if j >= n:
                errors.append(f"line {start_line}: a struct or enum without `{{`, `(` or `;`")
                return n
            opaque = False
            if toks[j].t == "{":
                end = match_close(toks, j)
                # a struct shown with no field (its body only a comment): checked by its attributes and header
                opaque = toks[kw].t == "struct" and end == j + 2
            elif toks[j].t == "(":
                end = scan(toks, match_close(toks, j), {";"}, "([{") + 1
            else:
                end = j + 1
            units.append(Unit(attrs + toks[i:j + 1] if opaque else attrs + toks[i:end], ctx, start_line, opaque))
            i = end
        elif kind == "block":
            j = scan(toks, kw, {"{", ";"}, "([")
            if j >= n or toks[j].t != "{":
                errors.append(f"line {start_line}: an impl, trait or mod without `{{`")
                return n
            units.append(Unit(attrs + toks[i:j + 1], ctx, start_line))
            i = parse(toks, j + 1, ctx + [toks[i:j + 1]], units, errors)
        elif kind == "macro":
            j = scan(toks, kw, {"{", "(", "["}, "")
            end = match_close(toks, j) if j < n else n
            units.append(Unit(attrs + toks[i:end], ctx, start_line))
            i = end
        else:
            j = scan(toks, kw, {";"}, "([{")
            # a value the doc cut after its first line (`pub const NAMES: [&str; 8] = [`): the item ends where a
            # new line starts with the next item, or at the end of the block; what is shown must match
            cut = next((k for k in range(kw + 1, min(j, n)) if toks[k].line > toks[k - 1].line
                        and toks[k].t in STARTS - {"const", "static", "type", "use"}), None)
            if cut is not None or j >= n:
                end = cut if cut is not None else n
                units.append(Unit(attrs + toks[i:end], ctx, start_line))
                i = end
            else:
                units.append(Unit(attrs + toks[i:j + 1], ctx, start_line))
                i = j + 1
        attrs = []
    if attrs:
        errors.append(f"line {attrs[0].line}: an attribute with no item after it")
    return n


class SourceFile:
    def __init__(self, rel, texts):
        self.rel, self.texts = rel, texts
        self.where = {}
        for k, t in enumerate(texts):
            self.where.setdefault(t, []).append(k)
        self.close = {}
        stack = []
        for k, t in enumerate(texts):
            if t == "{":
                stack.append(k)
            elif t == "}" and stack:
                self.close[stack.pop()] = k

    def find(self, needle, lo, hi):
        """Start indexes of needle (a list of texts) in texts[lo:hi]."""
        m = len(needle)
        return [k for k in self.where.get(needle[0], ()) if lo <= k and k + m <= hi and self.texts[k:k + m] == needle]

    def has(self, unit_texts, ctx, lo=0, hi=None, opaque=False):
        hi = len(self.texts) if hi is None else hi
        if not ctx:
            for k in self.find(unit_texts, lo, hi):
                if not opaque:
                    return True
                brace = k + len(unit_texts) - 1   # the header ends with the struct's `{`
                body = self.texts[brace + 1:self.close.get(brace, brace + 1)]
                if not any(t == "pub" and body[x + 1:x + 2] != ["("] for x, t in enumerate(body)):
                    return True
            return False
        head = ctx[0]
        for k in self.find(head, lo, hi):
            brace = k + len(head) - 1
            end = self.close.get(brace)
            if end is not None and self.has(unit_texts, ctx[1:], brace + 1, end, opaque):
                return True
        return False


def load_crate(root, crate):
    """The non-test source files of crates/<crate>/src, test items blanked, as SourceFile objects; None if absent."""
    base = f"crates/{crate}/src"
    if not (pathlib.Path(root) / base).is_dir():
        return None
    sources, test_files = rustlints.load_sources(root, base)
    out = []
    for rel, s in sources.items():
        if rustlints.is_test_file(rel, test_files):
            continue
        text = list(s.text)
        for a, b in s.test_ranges:
            for k in range(a, min(b, len(text))):
                if text[k] != "\n":
                    text[k] = " "
        out.append(SourceFile(rel, [t.t for t in tokens("".join(text))]))
    return out


def check(docs, root, crates=None):
    """(failures, settled names, not settled names, items checked) for the api-*.md files of docs."""
    crates = CRATES if crates is None else crates
    bad, settled, unsettled, cache, count = [], [], [], {}, 0
    for f in sorted(pathlib.Path(docs).glob("api-*.md")):
        text = f.read_text(encoding="utf-8")
        if not any(SETTLED.match(h.strip()) for h in text.splitlines()[:5]):
            unsettled.append(f.name)
            continue
        settled.append(f.name)
        names = crates.get(f.name)
        if not names:
            bad.append(f"{f.name}: no crate is named for this file (CRATES in tests/lint/lib/apisigs.py: "
                       f"{', '.join(sorted(crates))})")
            continue
        files = []
        for c in names:
            if c not in cache:
                cache[c] = load_crate(root, c)
            if cache[c] is None:
                bad.append(f"{f.name}: crates/{c}/src does not exist")
            else:
                files += cache[c]
        for m in BLOCK.finditer(text):
            first = text.count("\n", 0, m.start(1)) + 1
            units, errors = [], []
            parse(tokens(m.group(1), first), 0, [], units, errors)
            bad += [f"{f.name}:{e}" for e in errors]
            count += len(units)
            for u in units:
                want = [t.t for t in u.toks]
                ctx = [[t.t for t in h] for h in u.ctx]
                if not any(sf.has(want, ctx, opaque=u.opaque) for sf in files):
                    inside = f" inside `{' '.join(ctx[-1])}`" if ctx else ""
                    how = (" (a struct shown without fields: its attributes and header up to `{`, with no `pub` field "
                           "in the source)") if u.opaque else ""
                    bad.append(f"{f.name}:{u.line}: not in the source of {', '.join(names)}{inside} byte for byte"
                               f"{how}: {u.text()}")
    return bad, settled, unsettled, count


# ---------------------------------------------------------------- self-test
SELF_SRC = {
    "crates/lco-base/src/lib.rs": '''//! A stand-in crate.
mod play;
pub use play::*;
/// The kinds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// One.
    One,
    Two, // trailing comment
}
impl Kind {
    pub fn len(&self) -> u32 {
        2
    }
}
/// A total.
pub fn play_total_unknown(
    runner: &str,
    store: &str,
    source: Option<&str>,
    playtime_hours: f64,
    last_played: Option<i64>,
) -> bool {
    let _ = (runner, store, source, playtime_hours, last_played);
    true
}
pub struct Holder {
    pub name: String,
    count: u32,
}
impl Holder {
    /// Make one.
    pub fn new(name: &str) -> Holder {
        Holder { name: name.into(), count: 0 }
    }
    pub fn count(&self) -> u32 {
        self.count
    }
}
/// Opaque: every field private to other crates.
#[derive(Debug)]
pub struct Opaque {
    inner: u32,
    pub(crate) n: u8,
}
#[derive(Debug, Clone, Default)]
pub struct Cache<T> {
    items: Vec<T>,
}
pub const URL: &str = "https://example.invalid/a//b";
pub const NAMES: [&str; 2] = [
    "a",
    "b",
];
#[cfg(test)]
mod tests {
    pub fn only_in_a_test(a: u8) -> u8 {
        a
    }
}
''',
    "crates/lco-other/src/lib.rs": '''pub fn of_another_crate(x: u8) -> u8 {
    x
}
pub struct Other;
impl Other {
    pub fn len(&self) -> u32 {
        0
    }
}
''',
}
REAL_FN = """/// A total.
pub fn play_total_unknown(
    runner: &str,
    store: &str,
    source: Option<&str>,
    playtime_hours: f64,
    last_played: Option<i64>,
) -> bool {"""
SELF_CASES = [
    # (label, block, passes)
    ("a real multi-line fn", REAL_FN, True),
    ("the same fn on one line", "pub fn play_total_unknown(runner: &str, store: &str, source: Option<&str>, "
                                "playtime_hours: f64, last_played: Option<i64>,) -> bool {", True),
    ("two parameters swapped", REAL_FN.replace("    runner: &str,\n    store: &str,", "    store: &str,\n    runner: &str,"),
     False),
    ("a parameter retyped", REAL_FN.replace("playtime_hours: f64", "playtime_hours: f32"), False),
    ("a parameter dropped", REAL_FN.replace("    source: Option<&str>,\n", ""), False),
    ("the return type changed", REAL_FN.replace(") -> bool {", ") -> Option<bool> {"), False),
    ("an invented single line", "pub fn invented_by_the_selftest(x: u8) -> u9;", False),
    ("a real enum with its derive", "#[derive(Debug, Clone, Copy, PartialEq, Eq)]\npub enum Kind {\n    One,\n    Two,\n}",
     True),
    ("the enum with a derive taken away", "#[derive(Debug, Clone, PartialEq, Eq)]\npub enum Kind {\n    One,\n    Two,\n}",
     False),
    ("a struct with a field retyped", "pub struct Holder {\n    pub name: String,\n    count: u64,\n}", False),
    ("a struct shown with its fields, whole", "pub struct Holder {\n    pub name: String,\n    count: u32,\n}", True),
    ("a struct with private fields shown as a comment",
     "#[derive(Debug)]\npub struct Opaque {\n    // private fields\n}", True),
    ("a generic struct with private fields shown as a comment",
     "#[derive(Debug, Clone, Default)]\npub struct Cache<T> {\n    // private fields\n}", True),
    ("that struct with a derive the source does not have",
     "#[derive(Debug, Clone)]\npub struct Opaque {\n    // private fields\n}", False),
    ("that struct with a type parameter the source does not have",
     "#[derive(Debug)]\npub struct Opaque<T> {\n    // private fields\n}", False),
    ("a struct with a pub field shown as private fields", "pub struct Holder {\n    // private fields\n}", False),
    ("an enum shown with no variants (enums are compared whole)",
     "#[derive(Debug, Clone, Copy, PartialEq, Eq)]\npub enum Kind {\n    // variants\n}", False),
    ("methods inside their impl", "impl Holder {\n    pub fn new(name: &str) -> Holder {\n    pub fn count(&self) -> u32 {\n}",
     True),
    ("a method under another type's impl", "impl Holder {\n    pub fn len(&self) -> u32 {\n}", False),
    ("a const with // in its string", 'pub const URL: &str = "https://example.invalid/a//b";', True),
    ("a const whose value the doc cuts", "pub const NAMES: [&str; 2] = [\npub fn len(&self) -> u32 {", True),
    ("that const retyped", "pub const NAMES: [&str; 3] = [\npub fn len(&self) -> u32 {", False),
    ("a fn of another crate", "pub fn of_another_crate(x: u8) -> u8 {", False),
    ("a fn of a #[cfg(test)] module", "pub fn only_in_a_test(a: u8) -> u8 {", False),
    ("prose in a rust block", "pub fn play_total_unknown(\nsee the source\n", False),
]


def self_test():
    problems = []
    with tempfile.TemporaryDirectory(prefix="lco-apisigs-") as t:
        t = pathlib.Path(t)
        for rel, src in SELF_SRC.items():
            (t / rel).parent.mkdir(parents=True, exist_ok=True)
            (t / rel).write_text(src)
        (t / "crates/lco-base/src/play.rs").write_text("pub fn x() {}\n")
        docs = t / "docs"
        docs.mkdir()
        crates = {"api-x.md": ("lco-base",)}
        for label, block, passes in SELF_CASES:
            (docs / "api-x.md").write_text(f"Settled by the lead at abc1234\n\n```rust\n{block}\n```\n")
            bad, settled, _u, _n = check(docs, t, crates)
            if settled != ["api-x.md"] or (not bad) != passes:
                problems.append(f"{label}: want {'pass' if passes else 'fail'}, got {bad or 'pass'}")
        (docs / "api-x.md").write_text("Not settled yet\n\n```rust\npub fn invented_by_the_selftest(x: u8) -> u9;\n```\n")
        bad, settled, uns, _n = check(docs, t, crates)
        if bad or settled or uns != ["api-x.md"]:
            problems.append(f"an unsettled file was checked: {bad} {settled} {uns}")
        (docs / "api-x.md").rename(docs / "api-y.md")
        (docs / "api-y.md").write_text(f"Settled by the lead at abc1234\n\n```rust\n{REAL_FN}\n```\n")
        bad, _s, _u, _n = check(docs, t, crates)
        if not any("no crate is named" in b for b in bad):
            problems.append(f"a settled file with no crate passed: {bad}")
    return problems


def main(argv=None):
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("docs", nargs="?")
    ap.add_argument("--root", default=str(ROOT))
    ap.add_argument("--self-test", action="store_true")
    a = ap.parse_args(argv)
    problems = self_test()
    for p in problems:
        print(f"FAIL lint_api_sigs_match: self-test: {p}")
    if problems:
        return 1
    print(f"api_sigs: self-test ok ({len(SELF_CASES)} cases: reordered, retyped and dropped parameters, another "
          "crate, test code, another impl and a struct shown without its pub fields fail)")
    if a.self_test:
        return 0
    bad, settled, unsettled, count = check(pathlib.Path(a.docs or pathlib.Path(a.root) / "docs/phase4"), a.root)
    for b in bad:
        print("FAIL lint_api_sigs_match:", b)
    print(f"api_sigs: settled {settled or 'none'} ({count} items checked); not settled yet {unsettled or 'none'}")
    if bad:
        print("FAIL lint_api_sigs_match")
        return 1
    print("PASS lint_api_sigs_match")
    return 0


if __name__ == "__main__":
    sys.exit(main())

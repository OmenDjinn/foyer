#!/usr/bin/env python3
"""No unit test sits behind the cargo feature `e2e` (spec 9, R3-7; docs/phase4/gate.md G-38).

    feature_tests.py [--root DIR]     exit 1 when a `#[test]` or `#[cfg(test)]` is inside code gated by the feature
                                      (an item, a `mod x;` file, or a file with an inner `#![cfg(..)]`), a test is
                                      ignored only without the feature (`#[cfg_attr(not(feature = "e2e"), ignore)]`
                                      and the like), or a `[[test]]` or `[[bench]]` target of a Cargo.toml has `e2e`
                                      in its required-features
    feature_tests.py --self-test      the check on its own samples

`make check` runs `cargo test` without the feature (the release binary never has it), so a test behind the feature
would never run in check.log, the log the ids step reads. A `#[cfg(<predicate>)]` gates by the feature when the
predicate is false for `cargo test` without it (test on, feature "e2e" off) and true with it: `feature = "e2e"`,
`all(test, feature = "e2e")`, `all(feature = "e2e", unix)` and so on (other names count as on: the check errs
towards a hit). `any(test, feature = "e2e")` and `not(feature = "e2e")` are compiled for the tests, so they are
fine. `#[cfg_attr(<predicate>, ignore)]` puts a test behind the feature the other way round: when the predicate is
true without the feature and false with it, `cargo test` in check reports the test ignored and no step runs it with
the feature (G-51; lint_no_ignore also asks an ignore.allow line for every cfg_attr ignore). No crate has the
feature `e2e` any more (the Hub's end-to-end scripts are gone); the check stays for a feature that comes back.
"""

import argparse
import pathlib
import re
import sys
import tempfile
import tomllib

HERE = pathlib.Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import rustlints  # noqa: E402

CFG = re.compile(r"#(!?)\[\s*cfg\s*\(")
TEST = re.compile(r"#\[\s*test\s*\]|" + rustlints.CFG_TEST.pattern)
PRED_TOKEN = re.compile(r'\s*(?:([A-Za-z_][A-Za-z0-9_]*)|("(?:[^"\\]|\\.)*")|(.))', re.S)


def cfg_value(pred, e2e):
    """The value of a cfg predicate for `cargo test` (test on) with the feature e2e on or off; other names and
    key-value pairs count as on. None when the text is not a predicate."""
    toks = [m.group(1) or m.group(2) or m.group(3) for m in PRED_TOKEN.finditer(pred) if m.group(0).strip()]
    pos = [0]

    def nxt():
        t = toks[pos[0]] if pos[0] < len(toks) else None
        pos[0] += 1
        return t

    def one():
        name = nxt()
        if name is None or not re.match(r"^[A-Za-z_]", name):
            raise ValueError(name)
        if pos[0] < len(toks) and toks[pos[0]] == "(" and name in ("all", "any", "not"):
            nxt()
            vals = []
            while pos[0] < len(toks) and toks[pos[0]] != ")":
                vals.append(one())
                if pos[0] < len(toks) and toks[pos[0]] == ",":
                    nxt()
            if nxt() != ")" or (name == "not" and len(vals) != 1):
                raise ValueError(name)
            return all(vals) if name == "all" else any(vals) if name == "any" else not vals[0]
        if pos[0] < len(toks) and toks[pos[0]] == "=":
            nxt()
            val = nxt()
            if val is None or not val.startswith('"'):
                raise ValueError(val)
            return e2e if (name, val) == ("feature", '"e2e"') else True
        return True   # test, unix, debug_assertions, ...

    try:
        v = one()
        return v if pos[0] == len(toks) else None
    except (ValueError, IndexError):
        return None


def gated(pred):
    """True when the predicate keeps code out of `cargo test` without the feature but in with it (an unreadable
    predicate that names the feature counts as gated)."""
    off, on = cfg_value(pred, False), cfg_value(pred, True)
    if off is None or on is None:
        return 'feature' in pred and '"e2e"' in pred
    return on and not off


def ignored_without(pred):
    """True when `#[cfg_attr(pred, ignore)]` ignores the test in `cargo test` without the feature and not with it (an
    unreadable predicate that names the feature counts)."""
    off, on = cfg_value(pred, False), cfg_value(pred, True)
    if off is None or on is None:
        return 'feature' in pred and '"e2e"' in pred
    return off and not on


def cargo_hits(root):
    """`[[test]]` and `[[bench]]` targets whose required-features hold e2e (cargo test without it skips them)."""
    out = []
    root = pathlib.Path(root)
    for toml in sorted([root / "Cargo.toml", *root.glob("crates/*/Cargo.toml")]):
        if not toml.is_file():
            continue
        try:
            data = tomllib.loads(toml.read_text(encoding="utf-8"))
        except tomllib.TOMLDecodeError as e:
            out.append(f"{toml.relative_to(root)}: does not parse: {e}")
            continue
        for kind in ("test", "bench"):
            for t in data.get(kind, []):
                if "e2e" in (t.get("required-features") or []):
                    out.append(f"{toml.relative_to(root)}: [[{kind}]] {t.get('name', '?')} has required-features "
                               f"with e2e: `cargo test` in make check never builds it")
    return out


def hits(root):
    sources, _t = rustlints.load_sources(root)
    gated_files, ranges = set(), []
    for rel, s in sources.items():
        for m in CFG.finditer(s.nocom):
            close = rustlints.match_close(s.nocom, m.end() - 1, "(", ")")
            if not gated(s.nocom[m.end():close - 1]):
                continue
            if m.group(1):   # an inner attribute: the whole file
                gated_files.add(rel)
                continue
            a_end = rustlints.match_close(s.code, m.start() + 1, "[", "]")
            k = a_end
            while True:
                more = re.compile(r"\s*#\[").match(s.code, k)
                if not more:
                    break
                k = rustlints.match_close(s.code, more.end() - 1, "[", "]")
            end, kind = s._item_end(k)
            decl = s.nocom[k:end]
            mm = re.match(r"\s*(?:pub(?:\([^)]*\))?\s+)?mod\s+([A-Za-z_][A-Za-z0-9_]*)\s*;", decl)
            if kind == "decl" and mm:
                pa = rustlints.PATH_ATTR.search(s.nocom[m.start():end])
                mod = pa.group(1) if pa else mm.group(1) + ".rs"
                base = pathlib.PurePosixPath(rel).parent
                for cand in (base / mod, base / mm.group(1) / "mod.rs"):
                    gated_files.add(cand.as_posix())
            ranges.append((rel, m.start(), a_end, end))
    out = cargo_hits(root)   # one line per gated item or file that holds a test
    for rel, s in sources.items():
        for start, _end, pred in rustlints.cfg_attr_ignores(s):
            if ignored_without(pred):
                out.append(f"{rel}:{s.line_of(start)}: a test ignored without the feature e2e and run with it "
                           f"(cfg_attr({pred}, ignore)): `cargo test` in make check never runs it")
    for rel, a, a_end, b in ranges:
        s = sources[rel]
        t = TEST.search(s.code, a_end, b)
        if t:
            out.append(f"{rel}:{s.line_of(t.start())}: a test behind the feature e2e (the cfg on line "
                       f"{s.line_of(a)}): `cargo test` in make check never runs it")
    for rel in sorted(gated_files & set(sources)):
        s = sources[rel]
        t = TEST.search(s.code)
        if t:
            out.append(f"{rel}:{s.line_of(t.start())}: a test in a file behind the feature e2e")
    return sorted(set(out))


SAMPLES = [
    ("a test module behind the feature", '#[cfg(feature = "e2e")]\nmod drawn {\n    #[test]\n    fn t() {}\n}\n', {}, 1),
    ("a test behind the feature on a fn", '#[cfg(feature = "e2e")]\n#[test]\nfn t() {}\n', {}, 1),
    ("a file behind the feature", '#[cfg(feature = "e2e")]\nmod pointer;\n',
     {"pointer.rs": "#[cfg(test)]\nmod tests {\n    #[test]\n    fn t() {}\n}\n"}, 1),
    ("an inner #![cfg(feature)]", '#![cfg(feature = "e2e")]\n#[test]\nfn t() {}\n', {}, 1),
    ("gated code without tests, tests outside, any(test, ...)",
     '#[cfg(feature = "e2e")]\nfn drawn() -> u8 {\n    1\n}\n#[cfg(any(test, feature = "e2e"))]\nfn both() {}\n'
     '#[cfg(test)]\nmod tests {\n    #[test]\n    fn t() {}\n}\n', {}, 0),
    ("a test module behind all(test, feature)",
     '#[cfg(all(test, feature = "e2e"))]\nmod drawn_only {\n    #[test]\n    fn t() {}\n}\n', {}, 1),
    ("a test fn behind all(feature, unix)", '#[cfg(all(feature = "e2e", unix))]\n#[test]\nfn t() {}\n', {}, 1),
    ("a file behind all(test, feature)", '#[cfg(all(test, feature = "e2e"))]\nmod drawn_tests;\n',
     {"drawn_tests.rs": "#[test]\nfn t() {}\n"}, 1),
    ("an inner #![cfg(all(test, feature))]", '#![cfg(all(test, feature = "e2e"))]\n#[test]\nfn t() {}\n', {}, 1),
    ("not(feature) and any(not(feature), ...) are compiled without the feature",
     '#[cfg(not(feature = "e2e"))]\nmod plain {\n    #[test]\n    fn t() {}\n}\n'
     '#[cfg(all(test, not(feature = "e2e")))]\nmod plain2 {\n    #[test]\n    fn t() {}\n}\n', {}, 0),
    ("a [[test]] target that requires the feature", "fn main() {}\n",
     {"../Cargo.toml": '[package]\nname = "lco-ui"\n\n[[test]]\nname = "drawn"\nrequired-features = ["e2e"]\n'}, 1),
    ("a [[bench]] target that requires the feature", "fn main() {}\n",
     {"../Cargo.toml": '[package]\nname = "lco-ui"\n\n[[bench]]\nname = "b"\nharness = false\n'
                       'required-features = ["e2e", "other"]\n'}, 1),
    # cfg_attr(<pred>, ignore) (G-51): ignored without the feature and run with it is behind the feature
    ("a test ignored without the feature", '#[test]\n#[cfg_attr(not(feature = "e2e"), ignore)]\nfn t() {}\n', {}, 1),
    ("a test ignored without the feature, with a reason",
     '#[cfg(test)]\nmod tests {\n    #[test]\n    #[cfg_attr(not(feature = "e2e"), ignore = "needs e2e, x")]\n'
     '    fn t() {}\n}\n', {}, 1),
    ("a nested cfg_attr ignore under all(test, not(feature))",
     '#[test]\n#[cfg_attr(test, cfg_attr(not(feature = "e2e"), ignore))]\nfn t() {}\n', {}, 1),
    ("cfg_attr ignores that do not depend on the feature, or only with it, and a cfg_attr allow",
     '#[test]\n#[cfg_attr(test, ignore)]\nfn a() {}\n#[test]\n#[cfg_attr(feature = "e2e", ignore)]\nfn b() {}\n'
     '#[test]\n#[cfg_attr(not(feature = "e2e"), allow(dead_code))]\nfn c() {}\n', {}, 0),
    ("[[test]] and [[bench]] targets without the feature", "fn main() {}\n",
     {"../Cargo.toml": '[package]\nname = "lco-ui"\n\n[[test]]\nname = "t"\n\n[[bench]]\nname = "b"\n'
                       'required-features = ["other"]\n'}, 0),
]


def self_test():
    problems = []
    for label, text, extra, want in SAMPLES:
        with tempfile.TemporaryDirectory(prefix="lco-feature-tests-") as t:
            d = pathlib.Path(t) / "crates/lco-ui/src"
            d.mkdir(parents=True)
            (d / "main.rs").write_text(text)
            for name, body in extra.items():
                (d / name).resolve().write_text(body)
            got = hits(t)
            if len(got) != want:
                problems.append(f"{label}: {len(got)} hits, want {want}: {got}")
    return problems


def main(argv=None):
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--root", default=str(HERE.parents[2]))
    ap.add_argument("--self-test", action="store_true")
    a = ap.parse_args(argv)
    if a.self_test:
        problems = self_test()
        for p in problems:
            print(f"feature_tests self-test: {p}")
        return 1 if problems else 0
    found = hits(a.root)
    for f in found:
        print(f)
    return 1 if found else 0


if __name__ == "__main__":
    sys.exit(main())

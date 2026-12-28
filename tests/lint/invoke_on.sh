#!/bin/bash
# lint_invoke_on_args (spec 10.1 "Lints", r28-CA-9): every `invoke-on(` in docs/, themes/ and the API draft has three
# arguments (action, target kind, target id), and a second argument that is a quoted string is a target kind (game,
# collection, section, none, managed, rule-node, pair, preset, undo). A placeholder in angle brackets as the second
# argument (`invoke-on("collection.delete", <id>, "")`, the old wrong form) fails; a bare word or expression
# (`kind`, `string`, a Slint property) is a signature or code and is accepted.
# Not read (decision G-9 in docs/phase4/gate.md): docs/phase4-spec-history.md and docs/hardening/ (records that quote
# the old wrong form; phase 4 edits none of them, 12.1) and themes/_golden-api*/ (generated compile-only themes
# that call every callback with empty strings). Self-test first. Run by `make lint`.
set -u
ROOT=$(cd "$(dirname "$0")/../.." && pwd -P)
python3 -I - "$ROOT" <<'PY'
import pathlib, re, sys, tempfile
root = pathlib.Path(sys.argv[1])
KINDS = {"game", "collection", "section", "none", "managed", "rule-node", "pair", "preset", "undo"}
SKIP = ("docs/phase4-spec-history.md", "docs/hardening/", "themes/_golden-api")

def args_of(text, start):
    depth, cur, out, q = 0, "", [], None
    for ch in text[start:start + 600]:
        if q:
            cur += ch
            if ch == q:
                q = None
            continue
        if ch in "\"'" and depth >= 1:
            q = ch; cur += ch; continue
        if ch == "(":
            depth += 1
            if depth == 1:
                continue
        elif ch == ")":
            depth -= 1
            if depth == 0:
                out.append(cur.strip()); return out
        elif ch == "," and depth == 1:
            out.append(cur.strip()); cur = ""; continue
        cur += ch
    return None

def check(files, rel_to):
    bad, n = [], 0
    for f in files:
        text = f.read_text(encoding="utf-8", errors="replace")
        for m in re.finditer(r"invoke-on\(", text):
            n += 1
            line = text.count("\n", 0, m.start()) + 1
            where = f"{f.relative_to(rel_to)}:{line}"
            a = args_of(text, m.end() - 1)
            if a is None:
                bad.append(f"{where}: invoke-on( is not closed"); continue
            if len(a) < 3:
                bad.append(f"{where}: {len(a)} argument(s), want 3 (action, target kind, target id): invoke-on({', '.join(a)})"); continue
            second = a[1]
            if re.fullmatch(r'"[^"]*"', second) and second.strip('"') not in KINDS:
                bad.append(f"{where}: the second argument {second} is not a target kind")
            elif second.startswith("<"):
                bad.append(f"{where}: the second argument {second} is a placeholder, not a target kind")
    return bad, n

def files_under(base):
    out = []
    for sub in ("docs", "themes"):
        for p in sorted((base / sub).rglob("*")):
            rel = p.relative_to(base).as_posix()
            if p.is_file() and not any(rel.startswith(s) for s in SKIP) and p.suffix in (".md", ".slint", ".txt", ".toml", ".json"):
                out.append(p)
    return out

with tempfile.TemporaryDirectory(prefix="lco-invoke-") as t:
    t = pathlib.Path(t); (t / "docs").mkdir(); (t / "themes").mkdir()
    (t / "docs/a.md").write_text('ok: `Actions.invoke-on("collection.new", "none", "category")`\n'
                                 'sig: Actions.invoke-on(action, kind, target)\n')
    good, _ = check(files_under(t), t)
    (t / "docs/b.md").write_text('bad: invoke-on("collection.delete", <id>, "")\nbad: invoke-on("collection.rename", "x")\n'
                                 'bad: invoke-on("collection.rename", "collections", "7")\n')
    worse, _ = check(files_under(t), t)
    if good or len(worse) != 3:
        print(f"FAIL lint_invoke_on_args: self-test (good gave {good}, bad gave {len(worse)} failures, want 3)")
        sys.exit(1)
bad, n = check(files_under(root), root)
for b in bad:
    print("FAIL lint_invoke_on_args:", b)
print(f"invoke_on: {n} calls read")
if bad:
    print("FAIL lint_invoke_on_args"); sys.exit(1)
print("PASS lint_invoke_on_args")
PY

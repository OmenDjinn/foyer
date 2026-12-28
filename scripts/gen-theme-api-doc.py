#!/usr/bin/env python3
"""Generate docs/themes/api-reference.md from themes/lco/api.slint (the single source of truth).

    scripts/gen-theme-api-doc.py            write the file
    scripts/gen-theme-api-doc.py --check    exit 1 if the file is out of date
    scripts/gen-theme-api-doc.py --out F    write to F instead (the self-test uses this)
    scripts/gen-theme-api-doc.py --src F    read the api from F instead of themes/lco/api.slint (the self-test)

The page has: the version (from Lco.api-major and api-minor), the header comment of api.slint (who
owns what, the key rules including Escape and Nav.close-layer), the navigation vocabulary, every
global and struct with its doc comments, and the widget library (properties, callbacks, public
functions of every `export component` in themes/lco/widgets-*.slint and the files of EXTRA_LIBRARY). The first line of the header must
name the same version and list every version up to it, or the script fails (also with --check) and writes
nothing (review pperf-rv-safety-4: the header said 1.2 under a 1.3 api).
"""
import re, sys, pathlib

ROOT = pathlib.Path(__file__).resolve().parent.parent
SRC = ROOT / "themes/lco/api.slint"
if "--src" in sys.argv:
    SRC = pathlib.Path(sys.argv[sys.argv.index("--src") + 1])
OUT = ROOT / "docs/themes/api-reference.md"


def code_of(line):
    """The line without a trailing // comment and without string literals."""
    line = re.sub(r'"(?:[^"\\]|\\.)*"', '""', line)
    return line.split("//")[0]


MEMBER = re.compile(r"(in|out|in-out)\s+property\b|(pure\s+)?callback\b|(pure\s+)?public\s+function\b|(pure\s+)?function\b")


def block_comment(lines, start):
    """Consecutive // lines from index `start`, with the `// ` prefix removed (dashed rules dropped)."""
    out = []
    for raw in lines[start:]:
        t = raw.rstrip()
        if not t.startswith("//") or t.startswith("///"):
            break
        t = t[2:]
        t = t[1:] if t.startswith(" ") else t
        if set(t.strip()) == {"-"}:
            continue
        out.append(t)
    return out


def header_and_vocabulary(text):
    lines = text.splitlines()
    header = block_comment(lines, 0)
    vocab = []
    for i, raw in enumerate(lines):
        if raw.startswith("// Navigation vocabulary"):
            # the comment block right after the dashed rules
            j = i + 1
            while j < len(lines) and lines[j].startswith("// ---"):
                j += 1
            vocab = block_comment(lines, j)
            break
    return header, vocab


def parse(text, widgets=False):
    items = []  # (kind, name, doc, members)
    doc, cur = [], None
    depth = 0
    # the last member's statement goes on over the next line: it did not end in `;` or `,`
    goes_on = False
    for raw in text.splitlines():
        line = raw.strip()
        if cur is None:
            if line.startswith("///"):
                doc.append(line[3:].strip())
                continue
            m = re.match(r"export (global|struct|component) (\w+)(?: inherits \w+)?\s*\{?", line)
            if m:
                cur = {"kind": m.group(1), "name": m.group(2), "doc": " ".join(doc), "members": []}
                items.append(cur)
                doc = []
                if line.endswith("}") and line.count("{") == line.count("}"):
                    cur = None
                continue
            if not line.startswith("//"):
                doc = []
            continue
        if depth > 0:
            # inside a function body: not a member; only the closing brace matters
            depth += code_of(line).count("{") - code_of(line).count("}")
            continue
        if line == "}":
            cur = None
            doc = []
            continue
        if line.startswith("///"):
            doc.append(line[3:].strip())
            continue
        if line.startswith("//") or not line:
            continue
        if goes_on and line[0] in "?:" and not line.startswith("::"):
            # the rest of an expression that goes on over the next line (`? a : b`): one member. Only when
            # the member before it is not finished: after `strength: 1.0;` such a line belongs to the
            # next statement (a binding that is no member), not to the property
            m_, d_ = cur["members"][-1]
            cur["members"][-1] = (m_.rstrip(";") + " " + line.rstrip(",;") + ";", d_)
            goes_on = not line.endswith((";", ","))
            continue
        goes_on = False
        c = code_of(line)
        opens = c.count("{") - c.count("}")
        if "function" in c and "{" in c:
            # a function body, on one line or several: show the signature only
            line = re.sub(r"\s*\{.*$", "", line)
            depth = max(opens, 0)
        elif opens > 0:
            # a function (or a nested block) with a body: show the signature only
            depth = opens
            line = re.sub(r"\s*\{.*$", "", line)
        if widgets and not MEMBER.match(line):
            doc = []
            continue
        goes_on = not code_of(raw).strip().endswith((";", ",", "{", "}"))
        cur["members"].append((line.rstrip(",;") + (";" if re.match(r"(in|out|in-out|pure|public|callback|function)\b", line) else ""), " ".join(doc)))
        doc = []
    # the newest version's members must say something (older versions' bare tags are history)
    cur_v = re.search(r"version (\d+\.\d+)", text)
    for it in items:
        for code, d in it["members"] + [(it["name"], it["doc"])]:
            if cur_v and d.strip() in (cur_v.group(1), cur_v.group(1) + ":"):
                sys.exit("empty doc comment (version tag only) on " + it["name"] + ": " + code)
    return items


def check_header(first, major, minor):
    """Line 1 of api.slint names version `major.minor` and ends with the list of every version up to it."""
    ver = f"{major}.{minor}"
    want = ", ".join(f"{major}.{i}" for i in range(int(minor) + 1))
    named = re.search(r"THEME API, version (\d+\.\d+)\b", first)
    listed = re.search(r"Versions in this file: ([0-9., ]+)\.\s*$", first)
    wrong = []
    if not named or named.group(1) != ver:
        wrong.append(f"names version {named.group(1) if named else '(none)'}")
    if not listed or listed.group(1).strip() != want:
        wrong.append(f"lists the versions {listed.group(1).strip() if listed else '(none)'}, not {want}")
    if wrong:
        sys.exit(f"{SRC}: the header (line 1) {' and '.join(wrong)}, but Lco.api-major and api-minor say {ver}: "
                 "change the header, then run this script")


def fence(lines):
    while lines and not lines[0].strip():
        lines = lines[1:]
    while lines and not lines[-1].strip():
        lines = lines[:-1]
    return ["```text", *[l.rstrip() for l in lines], "```", ""]


# the files of themes/lco that export components next to api.slint: the widget files, and the files of
# the layout, motion and text parts that NXE's library added (merged into the one library in 1.9)
EXTRA_LIBRARY = ("figure", "glyphs", "motion", "page", "shelf", "text")
# widgets-organize.slint only re-exports these parts; the doc keeps their reading order
ORGANIZE_PARTS = ("marks", "lists", "rules", "props", "filter", "grouped")


def library_order(path):
    """Sort key: widget files by name, with the organize parts in reading order where the one
    widgets-organize.slint used to be."""
    stem = path.stem
    if stem.startswith("widgets-organize-"):
        return ("widgets-organize", ORGANIZE_PARTS.index(stem[len("widgets-organize-"):]))
    return (stem, -1)


def library_files():
    lib = ROOT / "themes/lco"
    files = sorted(lib.glob("widgets-*.slint"), key=library_order) + [lib / f"{n}.slint" for n in EXTRA_LIBRARY]
    missing = [f.name for f in files if not f.is_file()]
    if missing:
        sys.exit(f"{lib}: missing library files {missing}")
    return files


def main():
    items = parse(SRC.read_text())
    text_src = SRC.read_text()
    header, vocab = header_and_vocabulary(text_src)
    widgets = []
    for f in library_files():
        for it in parse(f.read_text(), widgets=True):
            if it["kind"] == "component":
                it["file"] = f.name
                widgets.append(it)
    # the version comes from the api itself: `Lco.api-major` and `Lco.api-minor`
    major = re.search(r"in property <int> api-major:\s*(\d+);", text_src)
    minor = re.search(r"in property <int> api-minor:\s*(\d+);", text_src)
    if not (major and minor):
        sys.exit("api-major / api-minor not found in api.slint")
    ver = f"{major.group(1)}.{minor.group(1)}"
    check_header(text_src.splitlines()[0] if text_src else "", major.group(1), minor.group(1))
    out = [f"# Theme API {ver}: reference", "",
           "Generated from `themes/lco/api.slint` by `scripts/gen-theme-api-doc.py`. Do not edit by hand; "
           "run the script. The prose rules (routes, layers, focus, fallback) are in `docs/themes/guide.md` "
           "and `docs/phase3-spec.md` section 5.", ""]
    out += ["## The contract in short", "", *fence(header)]
    if vocab:
        out += ["## Navigation vocabulary", "", *fence(vocab)]
    for kind, title in (("global", "Globals"), ("struct", "Structs"), ("component", "Components")):
        sel = [i for i in items if i["kind"] == kind]
        if not sel:
            continue
        out += [f"## {title}", ""]
        for i in sel:
            out += [f"### `{i['name']}`", ""]
            if i["doc"]:
                out += [i["doc"], ""]
            if i["members"]:
                out.append("| Member | Note |")
                out.append("|---|---|")
                for m, d in i["members"]:
                    m = m.replace("|", "\\|")
                    out.append(f"| `{m}` | {d.replace('|', '/')} |")
                out.append("")
    if widgets:
        out += ["## Widget library", "",
                "Import from `@lco/widgets.slint`. Style comes in through `in property <WStyle> st`; data and "
                "intent go through the properties and callbacks below. Widgets that take keys are focus scopes "
                "with `public function take-focus()`.", ""]
        for w in widgets:
            out += [f"### `{w['name']}`", ""]
            if w["doc"]:
                out += [w["doc"], ""]
            if w["members"]:
                out += ["| Member | Note |", "|---|---|"]
                for m, d in w["members"]:
                    out.append(f"| `{m.replace('|', chr(92) + '|')}` | {d.replace('|', '/')} |")
                out.append("")
    text = "\n".join(out) + "\n"
    if "--out" in sys.argv:
        pathlib.Path(sys.argv[sys.argv.index("--out") + 1]).write_text(text)
        return
    if "--check" in sys.argv:
        sys.exit(0 if OUT.exists() and OUT.read_text() == text else 1)
    OUT.write_text(text)
    print("wrote", OUT, len(items), "items")


main()

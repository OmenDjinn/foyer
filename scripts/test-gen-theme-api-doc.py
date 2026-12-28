#!/usr/bin/env python3
"""Self-test of scripts/gen-theme-api-doc.py (runs in `make check`). It writes the page to a temp
file and checks what the page must contain. `gen-theme-api-doc.py --check` (is the committed page
current?) runs in `make check-all`, after the integrator regenerates it."""
import pathlib, re, subprocess, sys, tempfile

ROOT = pathlib.Path(__file__).resolve().parent.parent
GEN = ROOT / "scripts/gen-theme-api-doc.py"
api = (ROOT / "themes/lco/api.slint").read_text()

def gen(path):
    r = subprocess.run([sys.executable, str(GEN), "--out", str(path)], capture_output=True, text=True)
    assert r.returncode == 0, r.stderr
    return pathlib.Path(path).read_text()

with tempfile.TemporaryDirectory() as d:
    a = gen(pathlib.Path(d) / "a.md")
    b = gen(pathlib.Path(d) / "b.md")
assert a == b, "the generator is not deterministic"
maj = re.search(r"in property <int> api-major:\s*(\d+);", api).group(1)
mnr = re.search(r"in property <int> api-minor:\s*(\d+);", api).group(1)
assert a.startswith(f"# Theme API {maj}.{mnr}: reference"), a[:60]
for need in ("## The contract in short", "## Navigation vocabulary", "Escape (B) in any layer calls Nav.close-layer()",
             "Routes (pages, in the route stack)", "## Widget library", "### `Button`", "### `Focusable`",
             "`callback activated();`", "`public function take-focus();`", "### `Nav`"):
    assert need in a, f"missing from the generated page: {need}"
# no function bodies leak into the tables
for line in a.splitlines():
    if line.startswith("| `") and "function" in line:
        assert "{" not in line, line
# every `export component` of the widget files is documented
for f in sorted((ROOT / "themes/lco").glob("widgets-*.slint")):
    for name in re.findall(r"^export component (\w+)", f.read_text(), re.M):
        assert f"### `{name}`" in a, f"{f.name}: {name} is not in the page"

def members(src, glob="Lco"):
    """Names of the properties, callbacks and functions at the top level of `export global <glob>`
    (bodies of functions are skipped, comments are dropped)."""
    src = re.sub(r"//[^\n]*", "", src)
    i = src.index(f"export global {glob}")
    j = src.index("{", i)
    depth, top, k = 0, "", j
    while True:
        c = src[k]
        if c == "{":
            depth += 1
        if depth == 1 and c not in "{}":
            top += c
        if c == "}":
            depth -= 1
            if depth == 0:
                break
            if depth == 1:
                top += ";"   # a function body ends a member
        k += 1
    return re.findall(r"\b(?:property\s*<[^>]*>|callback|function)\s+([\w-]+)", top)

# the parser itself: a multi-line `public pure function` body is followed by more members
sample = """export global Lco {
    in property <int> a: 1;
    public pure function f(x: int) -> int {
        if (x > 1) { return 2; }
        return 3;
    }
    callback after-function();
    // property <int> in-comment
    out property <string> last;
}"""
assert members(sample) == ["a", "f", "after-function", "last"], members(sample)

# the parser: a line that starts with `?` or `:` goes with the member before it only while that member is
# unfinished (no `;`); after a finished member it belongs to the next statement (review: ScrimGradient.strength)
ns = {"__file__": str(GEN)}
exec(GEN.read_text().rsplit("\nmain()", 1)[0], ns)
sample = """export component C inherits Rectangle {
    in property <float> strength: 1.0;
    opacity: root.strength;
    background: root.to == "a" ? red
        : blue;
    out property <length> y: strip.y;
    background-x: root.cur-row > 1 ? 1px
        : 2px;
    in property <bool> lands: root.cur == root.last ? root.snapping
        : root.other ? true
        : false;
    callback done();
}"""
rows = [m for m, _ in ns["parse"](sample, widgets=True)[0]["members"]]
assert rows == ["in property <float> strength: 1.0;", "out property <length> y: strip.y;",
                "in property <bool> lands: root.cur == root.last ? root.snapping : root.other ? true : false;",
                "callback done();"], rows
for need in ("`in property <float> strength: 1.0;`", "`out property <length> strip-y: strip.y;`"):
    assert need in a, f"missing from the generated page: {need}"
names = members(api)
assert len(names) >= 15, names
for n in names:
    assert re.search(r"`[^`\n]*\b" + re.escape(n) + r"\b", a), f"Lco member {n} is not in the generated page"
# the header's version is the api's (review pperf-rv-safety-4): a header that still names an older version, or whose
# list of versions stops before the api's, makes the generator fail (also with --check), naming both
ver = f"{maj}.{mnr}"
older = f"{maj}.{int(mnr) - 1}"
first = api.splitlines()[0]
assert f"THEME API, version {ver} " in first, f"the header of api.slint does not name version {ver}: {first[:80]}"
listed = ", ".join(f"{maj}.{i}" for i in range(int(mnr) + 1))
assert first.rstrip().endswith(f"Versions in this file: {listed}."), first[-80:]
with tempfile.TemporaryDirectory() as d:
    for label, bad in (("an older version", first.replace(f"version {ver} ", f"version {older} ", 1)),
                       ("a short list", first.replace(f"Versions in this file: {listed}.",
                                                      f"Versions in this file: {listed.rsplit(', ', 1)[0]}."))):
        assert bad != first, label
        src = pathlib.Path(d) / "api.slint"
        src.write_text(api.replace(first, bad, 1))
        for extra in ((), ("--check",)):
            r = subprocess.run([sys.executable, str(GEN), "--src", str(src), "--out", str(pathlib.Path(d) / "x.md"), *extra],
                               capture_output=True, text=True)
            assert r.returncode != 0, f"{label} {extra}: the generator passed a header that is not version {ver}"
            assert ver in r.stderr and "header" in r.stderr, f"{label}: {r.stderr}"
        assert not (pathlib.Path(d) / "x.md").exists(), f"{label}: a page was written"
# a member of the newest version with a bare "/// <ver>:" doc is refused, and the real api has none
assert not re.search(rf"^\s*///\s*{re.escape(ver)}:?\s*$", api, re.M), "an empty newest-version doc comment in api.slint"
with tempfile.TemporaryDirectory() as d:
    src = pathlib.Path(d) / "api.slint"
    src.write_text(api.replace("in property <bool> vrr-scale-shown;", "in property <bool> vrr-scale-shown;\n    /// " + ver + ":\n    in property <float> empty-doc-probe;", 1))
    r = subprocess.run([sys.executable, str(GEN), "--src", str(src), "--out", str(pathlib.Path(d) / "x.md")], capture_output=True, text=True)
    assert r.returncode != 0 and "empty doc comment" in r.stderr, r.stderr
# the launch-options page id doc says the page is listed for every game with Environment
for text in (api, (GEN.parent.parent / "docs/themes/guide.md").read_text()):
    assert "when PresentMon for Linux is installed." not in text, "the presentmon page id doc says it is only listed when installed"
print("gen-theme-api-doc self-test ok")

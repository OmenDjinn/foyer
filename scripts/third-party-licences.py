#!/usr/bin/env python3
"""Write docs/third-party-licences.txt: the licence texts and copyright lines of everything that is linked into the
programs. It goes along with every download, because those licences ask for it.

    scripts/third-party-licences.py            write the file
    scripts/third-party-licences.py --check    exit 1 if the file is out of date
    scripts/third-party-licences.py --of DIR --package NAME --name TITLE --out FILE
        [--parts DIR]                          the same for another Rust program (packaging/arch/foyer-inputplumber,
                                               foyer-ludusavi); DIR holds the texts of what is in it and is no crate

The crates are the ones scripts/third-party-crates.py lists. Their texts are read from the sources cargo keeps on this
PC (offline). Texts that are the same are written once, with every crate they belong to. Where a crate leaves the choice
and one of its licences is MIT, the MIT text is the one that is taken. docs/licences/crates holds the texts of crates
that come without one, docs/licences/parts those of the libraries that are no crates (Skia and what is in it, a font).
"""
import argparse
import json
import pathlib
import re
import subprocess
import sys

ROOT = pathlib.Path(__file__).resolve().parent.parent
TEXTS = ROOT / "docs/licences"
OUT = ROOT / "docs/third-party-licences.txt"
PACKAGES = ["lco-ui", "lco-themes", "lco-core", "lco-setup"]
FEATURES = ["--features", "lco-setup/gui"]  # the window of the setup wizard
NAMES = re.compile(r"^(licen[cs]es?|copying|copyright|notice|unlicense|ofl)([-._].*)?$", re.I)
OTHER_CHOICE = re.compile(r"apache|unlicense|zlib|bsl|boost|0bsd|cc0", re.I)
# crates without a text of their own: the file in docs/licences/crates
LENT = {"cookie-factory": "cookie-factory", "dasp_sample": "dasp_sample", "jsonschema-regex": "jsonschema",
        "jsonschema-value": "jsonschema", "lyon_algorithms": "lyon", "lyon_extra": "lyon", "lyon_geom": "lyon",
        "lyon_path": "lyon", "profiling": "profiling", "skia-bindings": "rust-skia", "skia-safe": "rust-skia",
        "spirv": "spirv", "symphonia": "symphonia", "taffy": "taffy", "uuid-simd": "simd", "vsimd": "simd",
        # InputPlumber's
        "packed_struct": "packed_struct", "ratatui": "ratatui", "ratatui-core": "ratatui", "ratatui-crossterm": "ratatui",
        "ratatui-widgets": "ratatui", "uhidrs-sys": "uhidrs-sys", "virtual-usb": "virtual-usb",
        # Ludusavi's
        "fluent-langneg": "fluent-langneg", "gpu-alloc": "gpu-alloc", "gpu-alloc-types": "gpu-alloc",
        "gpu-descriptor": "gpu-descriptor", "gpu-descriptor-types": "gpu-descriptor", "hexf-parse": "hexf",
        "intl_pluralrules": "intl_pluralrules", "number_prefix": "number_prefix", "pulp-wasm-simd-flag": "pulp",
        "svg_fmt": "svg_fmt", "typed-path": "typed-path"}
# and those whose names begin so
LENT_ALL = {"symphonia-": "symphonia", "iced_": "iced", "zune-": "zune"}
RULE = "=" * 100


def cargo(at, *args):
    return subprocess.run(["cargo", *args, "--offline", "--locked"], cwd=at, check=True, capture_output=True, text=True).stdout


def linked(at, packages, features):
    """{(name, version)} of the crates the programs link, without procedural macros and build tools."""
    out = cargo(at, "tree", "--target", "x86_64-unknown-linux-gnu", "-e", "normal,no-proc-macro", "--prefix", "none",
                "--format", "{p}", *features, *(x for p in packages for x in ("-p", p)))
    return {(p[0], p[1].removeprefix("v")) for p in (line.split() for line in out.splitlines()) if len(p) > 1}


def texts(folder, licence):
    """The licence files of a crate; without the ones of a choice that is not taken."""
    files = [f for f in folder.iterdir() if f.is_file() and NAMES.match(f.name)]
    for sub in folder.iterdir():
        if sub.is_dir() and re.fullmatch(r"licen[cs]es?", sub.name, re.I):
            files += [f for f in sub.rglob("*") if f.is_file()]
    choice = " OR " in licence or "/" in licence
    if choice and "MIT" in licence and any("mit" in f.name.lower() for f in files):
        files = [f for f in files if not OTHER_CHOICE.search(f.name) or "mit" in f.name.lower()]
    # Slint is used under the GPL, whose text is the file LICENSE; its two paid or royalty-free licences do not apply here
    return [f for f in sorted(files) if not re.match(r"GPL-3\.0|LicenseRef-Slint|LICENSE\.md$", f.name) or "slint" not in folder.name]


def clean(text):
    return "\n".join(line.rstrip() for line in text.replace("\r\n", "\n").replace("\f", "").strip("\n").split("\n"))


def page(at, packages, features, title, parts):
    meta = json.loads(cargo(at, "metadata", "--format-version", "1", "--filter-platform", "x86_64-unknown-linux-gnu", *features))
    known = {(p["name"], p["version"]): p for p in meta["packages"]}
    own = set(meta["workspace_members"])
    found, bare, slint = {}, [], []
    for nv in sorted(linked(at, packages, features)):
        p = known[nv]
        if p["id"] in own:
            continue
        name, folder, licence = nv[0], pathlib.Path(p["manifest_path"]).parent, p["license"] or p["license_file"] or ""
        files = texts(folder, licence)
        lent = LENT.get(name) or next((t for start, t in LENT_ALL.items() if name.startswith(start)), None)
        if not files and lent:
            files = [TEXTS / "crates" / f"{lent}.txt"]
        if not files and "Slint" in licence:
            slint.append(f"{name} {nv[1]}")
        elif not files:
            bare.append(f"{name} {nv[1]} ({licence})")
        for f in files:
            t = clean(f.read_text(encoding="utf-8", errors="replace"))
            found.setdefault(" ".join(t.split()), (t, []))[1].append(f"{name} {nv[1]}")
    if bare:
        sys.exit("third-party-licences: no text for " + ", ".join(bare) + ": put one into docs/licences/crates and name it in LENT")
    out = [f"Licences of the parts of other people in {title}", "",
           "Made by scripts/third-party-licences.py of Foyer; do not edit.",
           "Each text stands under the parts it belongs to. Where a part may be used under one of several licences, the text",
           "here is the one that was chosen.", ""]
    if slint:
        out += ["Under the GNU General Public License version 3, whose text is in the file LICENSE, Copyright (c) SixtyFPS GmbH",
                "<info@slint.dev>: " + ", ".join(slint) + ".", ""]
    for f in parts:
        out += [RULE, clean(f.read_text(encoding="utf-8")), ""]
    for t, crates in sorted(found.values(), key=lambda e: e[1][0].lower()):
        out += [RULE, ", ".join(dict.fromkeys(crates)), "", t, ""]
    return "\n".join(out)


a = argparse.ArgumentParser()
a.add_argument("--check", action="store_true")
a.add_argument("--of", type=pathlib.Path)
a.add_argument("--package", action="append", default=[])
a.add_argument("--name")
a.add_argument("--parts", type=pathlib.Path)
a.add_argument("--out", type=pathlib.Path, default=OUT)
a = a.parse_args()
if a.of:
    text = page(a.of, a.package, [], a.name or a.of.name, sorted(a.parts.glob("*.txt")) if a.parts else [])
else:
    text = page(ROOT, PACKAGES, FEATURES, "Foyer", sorted((TEXTS / "parts").glob("*.txt")))
if a.check:
    if not a.out.exists() or a.out.read_text(encoding="utf-8") != text:
        print(f"{a.out} is out of date: run scripts/third-party-licences.py")
        sys.exit(1)
    print("third-party-licences: ok")
else:
    a.out.write_text(text, encoding="utf-8")
    print(f"wrote {a.out} ({len(text) // 1024} KB)")

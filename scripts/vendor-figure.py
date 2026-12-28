#!/usr/bin/env python3
"""Makes the figure crates of vendor/ again: the six crates lco-avatar needs that are not in the lock file from crates.io
(vendor/README.md).

    scripts/vendor-figure.py <folder of the shallow clones>   writes them and vendor/figure-crates.sha256
    scripts/vendor-figure.py --check                          compares them with the list (no clones, no network needed)

Taken over: src/, Cargo.toml and the licence files, nothing else (glTF's sample files have licences of their own, glam's .github has a
broken link that a documentation check would trip over). The sources are byte for byte those of the clones; the only change is in the
Cargo.toml files: [workspace], [dev-dependencies], [[bench]], [[example]] and [badges] are taken out, `include`, `readme` and
`[lib] bench` too, the path dependency of gltf points at its place beside it, and gltf may have dead code.
"""
import hashlib
import os
import re
import shutil
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
VENDOR = os.path.join(ROOT, "vendor")
LIST = "figure-crates.sha256"
GLTF = "50d65229477fe5f785c2c90df21eb59c93ea2261"  # secret-scan: ok (a commit)
GLAM = "26f184cbb7e6e71c35c624aad1eeb5e33d6ac88d"  # secret-scan: ok (a commit)
BYTEORDER = "ec068eefa042d494475db125c4b034bd8e9e34dd"  # secret-scan: ok (a commit)
INFLECTIONS = "1fee82d0b0fa14c6f797ee6f9eac6109389ea07f"  # secret-scan: ok (a commit)
# name: (folder in the clones, upstream, version, commit, licence, licence files)
CRATES = {
    "gltf": ("gltf-rs", "https://github.com/gltf-rs/gltf", "1.4.1", GLTF, "MIT OR Apache-2.0", ["LICENSE-MIT", "LICENSE-APACHE"]),
    "gltf-json": ("gltf-rs/gltf-json", "https://github.com/gltf-rs/gltf", "1.4.1", GLTF, "MIT OR Apache-2.0", ["LICENSE-MIT", "LICENSE-APACHE"]),
    "gltf-derive": ("gltf-rs/gltf-derive", "https://github.com/gltf-rs/gltf", "1.4.1", GLTF, "MIT OR Apache-2.0", ["LICENSE-MIT", "LICENSE-APACHE"]),
    "glam": ("glam-rs", "https://github.com/bitshifter/glam-rs", "0.34.3", GLAM, "MIT OR Apache-2.0", ["LICENSE-MIT", "LICENSE-APACHE", "ATTRIBUTION.md"]),
    "byteorder": ("byteorder", "https://github.com/BurntSushi/byteorder", "1.5.0", BYTEORDER, "Unlicense OR MIT", ["COPYING", "LICENSE-MIT", "UNLICENSE"]),
    "inflections": ("inflections", "https://github.com/calebmer/inflections", "1.1.1", INFLECTIONS, "MIT", ["LICENSE"]),
}
DROP_TABLES = ("workspace", "dev-dependencies", "bench", "example", "badges", "profile.bench", "package.metadata.docs.rs")


def toml(text, name):
    """drops whole tables by name, line by line, so that nothing else changes"""
    out, skip, multi = [], False, False
    for line in text.splitlines():
        m = re.match(r"\s*\[\[?([^\]]+)\]\]?\s*(#.*)?$", line)
        if m and not multi:
            t = m.group(1).strip()
            skip = t in DROP_TABLES or t.endswith(".dev-dependencies")
        if skip:
            continue
        if multi:  # inside an `include = [` that goes over several lines
            multi = not line.strip().startswith("]")
            continue
        if re.match(r"include\s*=\s*\[\s*$", line):
            multi = True
            continue
        if re.match(r"(include|readme|bench)\s*=", line):
            continue
        out.append(line)
    text = "\n".join(out).rstrip() + "\n"
    if name == "gltf":
        text = text.replace('path = "gltf-json"', 'path = "../gltf-json"')
        # without its feature "utils" one trait in it has no user; a path dependency's warnings are shown in every build
        text += '\n[lints.rust]\ndead_code = "allow"\n'
    if name == "glam":
        # its tests need crates that are not here
        text = re.sub(r"\n# (rand_xoshiro|It tracks|\"alloc\" is).*", "", text)
    return text


def hashes():
    got = {}
    for name in CRATES:  # vendor/ holds other crates too
        for root, dirs, files in os.walk(os.path.join(VENDOR, name)):
            dirs.sort()
            for f in sorted(files):
                p = os.path.join(root, f)
                got[os.path.relpath(p, VENDOR)] = hashlib.sha256(open(p, "rb").read()).hexdigest()
    return got


def check():
    want = {}
    for line in open(os.path.join(VENDOR, LIST), encoding="utf-8"):
        if line.strip() and not line.startswith("#"):
            h, p = line.rstrip("\n").split("  ", 1)
            want[p] = h
    got = hashes()
    bad = [f"missing: {p}" for p in sorted(want) if p not in got]
    bad += [f"not in the list: {p}" for p in sorted(got) if p not in want]
    bad += [f"changed: {p}" for p in sorted(want) if p in got and got[p] != want[p]]
    print("\n".join(bad) if bad else f"vendor: {len(want)} files of the figure crates as listed")
    return 1 if bad or not want else 0


def head_of(clone):
    """the commit a shallow clone stands at"""
    head = open(os.path.join(clone, ".git", "HEAD"), encoding="utf-8").read().strip()
    if not head.startswith("ref: "):
        return head
    p = os.path.join(clone, ".git", head[5:])
    if os.path.exists(p):
        return open(p, encoding="utf-8").read().strip()
    packed = open(os.path.join(clone, ".git", "packed-refs"), encoding="utf-8")
    return next((x.split()[0] for x in packed if x.strip().endswith(head[5:])), "unknown")


def main():
    if sys.argv[1:] == ["--check"]:
        return check()
    if len(sys.argv) != 2 or sys.argv[1].startswith("-"):
        print(__doc__)
        return 2
    ref = sys.argv[1]
    for name, (folder, _, _, commit, _, _) in CRATES.items():
        head = head_of(os.path.join(ref, folder.split("/")[0]))
        if head != commit:
            print(f"{name}: the clone stands at {head}, expected {commit}")
            return 1
    cut = set()
    for name, (folder, _, _, _, _, lic_files) in CRATES.items():
        src, dst = os.path.join(ref, folder), os.path.join(VENDOR, name)
        clone = os.path.join(ref, folder.split("/")[0])
        shutil.rmtree(dst, ignore_errors=True)
        os.makedirs(dst)
        for f in lic_files:
            p = os.path.join(src, f)
            if not os.path.exists(p):  # gltf-json and gltf-derive link to the licence of the workspace
                p = os.path.join(clone, f)
            open(os.path.join(dst, f), "wb").write(open(p, "rb").read())
        for r, dirs, files in os.walk(os.path.join(src, "src")):
            dirs.sort()
            for f in sorted(files):
                p = os.path.join(r, f)
                q = os.path.join(dst, "src", os.path.relpath(p, os.path.join(src, "src")))
                os.makedirs(os.path.dirname(q), exist_ok=True)
                open(q, "wb").write(open(p, "rb").read())
        t = open(os.path.join(src, "Cargo.toml"), encoding="utf-8").read()
        open(os.path.join(dst, "Cargo.toml"), "w", encoding="utf-8").write(toml(t, name))
        if toml(t, name) != t:
            cut.add(name)
    got = hashes()
    with open(os.path.join(VENDOR, LIST), "w", encoding="utf-8") as o:
        o.write("# made by scripts/vendor-figure.py; --check compares\n")
        for name, (_, url, version, commit, licence, _) in CRATES.items():
            o.write(f"# {name} {version}, {url} at {commit}, {licence}, {'its Cargo.toml cut' if name in cut else 'unchanged'}\n")
        for p in sorted(got):
            o.write(f"{got[p]}  {p}\n")
    print(f"vendor: {len(got)} files, {sum(os.path.getsize(os.path.join(VENDOR, p)) for p in got)} bytes")
    return 0


if __name__ == "__main__":
    sys.exit(main())

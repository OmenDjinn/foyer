#!/usr/bin/env python3
"""Licence and trade-dress audit of the shipped themes (spec phase 3, 9.5).

    scripts/audit-assets.py [--assets-only] [THEMES_DIR]        (default: themes/ next to this script)

`--assets-only` skips the manifest checks (for the test fixtures in tests/e2e/themes, some of which have
deliberately broken manifests) and keeps the file checks.

Checks every shipped theme folder (names starting with `_` are test fixtures and are skipped):
  * theme.toml has `license` (GPL-3.0-only, the project's licence, or a GPL-compatible one) and, when the
    theme ships fonts, images, sounds or icons, a non-empty `assets_license`;
  * every [[font]] names its licence;
  * a theme with assets or fonts has a NOTICE.md, ASSETS-LICENSE or CREDITS file next to its manifest, and
    every licence named in `assets_license` (ISC, MIT, OFL...) has its notice text in that file or in a
    licence file inside the theme;
  * every file under assets/ and fonts/, and every other file that is not a manifest, a notice or a .slint
    source, is named in the theme's notice file (its relative path, like `assets/glyphs/bell.svg`); a stray
    file with no source and licence line fails (a licence file next to the fonts is exempt);
  * the widget library themes/lco ships only .slint files;
  * no file name contains a console or store trademark (the forbidden list below);
  * no file hash is on the deny list (scripts/audit-deny-hashes.txt, one sha256 per line). The list ships
    empty: it takes the hash of a file found to be trademarked art, and this repository does not keep such
    art to hash.
Prints one line per problem, exits 1 when there are any. Reads files only; no network.
"""
import hashlib
import os
import pathlib
import re
import sys
import tomllib

FORBIDDEN = ["playstation", "xbox", "nintendo", "sony", "microsoft", "valve", "steam", "epicgames", "gog"]
OK_LICENSES = {"GPL-3.0-only", "GPL-3.0-or-later", "MIT", "Apache-2.0", "CC0-1.0", "CC-BY-4.0", "MPL-2.0", "ISC", "OFL-1.1"}
ASSET_EXT = {".png", ".jpg", ".jpeg", ".svg", ".ogg", ".wav", ".flac", ".mp3", ".ttf", ".otf", ".woff", ".woff2"}
NOTICE_FILES = ["NOTICE.md", "NOTICE", "ASSETS-LICENSE", "ASSETS-LICENSE.md", "CREDITS", "CREDITS.md"]
# the words a notice text must contain for each licence the manifest claims
NOTICE_MARKERS = {"ISC": "Permission to use, copy, modify", "MIT": "Permission is hereby granted", "OFL": "SIL Open Font License"}


SOURCE_OK = {".slint", ".toml", ".md"}


def audit(themes_dir: pathlib.Path, assets_only: bool = False) -> list[str]:
    problems: list[str] = []
    lib = themes_dir / "lco"
    if lib.is_dir():
        for f in sorted(p for p in lib.rglob("*") if p.is_file()):
            if f.suffix.lower() != ".slint":
                problems.append(f"lco: {f.relative_to(lib)} is not a .slint file; the widget library ships source only")
    deny = set()
    # LCO_AUDIT_DENY names another list (the self-test scripts/test-audit-assets.py uses it)
    dh = pathlib.Path(os.environ.get("LCO_AUDIT_DENY") or pathlib.Path(__file__).with_name("audit-deny-hashes.txt"))
    if dh.exists():
        deny = {l.strip() for l in dh.read_text().splitlines() if l.strip() and not l.startswith("#")}
    for t in sorted(p for p in themes_dir.iterdir() if p.is_dir() and not p.name.startswith("_") and p.name != "lco"):  # lco is the widget library, not a theme
        man = t / "theme.toml"
        if not man.exists():
            problems.append(f"{t.name}: no theme.toml")
            continue
        try:
            m = tomllib.loads(man.read_text())
        except tomllib.TOMLDecodeError:
            m = {}
            if not assets_only:
                problems.append(f"{t.name}: theme.toml does not parse")
        lic = m.get("license", "")
        if assets_only:
            pass
        elif not lic:
            problems.append(f"{t.name}: theme.toml has no license")
        elif not all(part.strip() in OK_LICENSES for part in re.split(r"\s+(?:OR|AND)\s+", lic)):
            problems.append(f"{t.name}: license {lic!r} is not on the accepted list")
        files = [f for f in t.rglob("*") if f.is_file()]
        def is_asset(f: pathlib.Path) -> bool:
            top = f.relative_to(t).parts[0]
            licence_file = f.name.upper().startswith(("OFL", "LICENSE", "COPYING"))
            if licence_file or f.name in NOTICE_FILES:
                return False
            return f.suffix.lower() in ASSET_EXT or top in ("assets", "fonts") or f.suffix.lower() not in SOURCE_OK | {".txt"} and f.name != "theme.toml"

        assets = [f for f in files if is_asset(f)]
        fonts = m.get("font", [])
        for f in fonts:
            if not f.get("license"):
                problems.append(f"{t.name}: font {f.get('file', f.get('family', '?'))} names no licence")
        notice_text = ""
        for n in NOTICE_FILES:
            if (t / n).exists():
                notice_text += (t / n).read_text(errors="replace")
        for f in files:
            if f.name.upper().startswith(("OFL", "LICENSE", "COPYING")):
                notice_text += f.read_text(errors="replace")
        for f in assets:
            if f.relative_to(t).as_posix() not in notice_text:
                problems.append(f"{t.name}: {f.relative_to(t)} is not named in the notice file with its source and licence")
        if (assets or fonts) and not assets_only:
            al = m.get("assets_license", "")
            if not al:
                problems.append(f"{t.name}: ships assets but theme.toml has no assets_license")
            if not notice_text:
                problems.append(f"{t.name}: ships assets but has no NOTICE.md / ASSETS-LICENSE / CREDITS file")
            for key, marker in NOTICE_MARKERS.items():
                if re.search(rf"\b{key}", al) and marker not in notice_text:
                    problems.append(f"{t.name}: assets_license names {key} but its notice text is not in the theme folder")
            if re.search(r"own simple shapes|app's own", al):
                problems.append(f"{t.name}: assets_license claims the assets are the app's own; name the real sources")
        for f in files:
            low = f.name.lower()
            for bad in FORBIDDEN:
                if bad in low:
                    problems.append(f"{t.name}: file name {f.relative_to(t)} contains {bad!r} (trademark)")
            if is_asset(f) and hashlib.sha256(f.read_bytes()).hexdigest() in deny:
                problems.append(f"{t.name}: {f.relative_to(t)} is on the deny list")
    return problems


if __name__ == "__main__":
    args = [a for a in sys.argv[1:] if a != "--assets-only"]
    d = pathlib.Path(args[0]) if args else pathlib.Path(__file__).resolve().parent.parent / "themes"
    ps = audit(d, "--assets-only" in sys.argv[1:])
    for p in ps:
        print(p)
    print(f"audit-assets: {len(ps)} problem(s) in {d}")
    sys.exit(1 if ps else 0)

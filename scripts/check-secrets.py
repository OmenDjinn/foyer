#!/usr/bin/env python3
"""Scan the repository for key-like strings (the rule "never hardcode API keys").

    scripts/check-secrets.py [ROOT]      scan the files git tracks (or every file under ROOT when it is not a checkout)
    scripts/check-secrets.py --self-test  plant a key in a temporary tree and check that the scan fails on it

A finding is an assignment of a long token to a name that says key, secret, token, password or client_secret
(IGDB, Twitch, SteamGridDB, RetroAchievements, generic), or a token of a known shape. Placeholders are fine:
a value that says example, dummy, test, fake, xxx, your, changeme, or that is built from one repeated character.
A line that ends with `# secret-scan: ok` (or `// secret-scan: ok`) is skipped, with a reason beside it.
Exit 0 when nothing is found.
"""
import os
import re
import subprocess
import sys
import tempfile

NAME = r"(?:api[_-]?key|apikey|secret|token|passwd|password|client[_-]?secret|client[_-]?id|access[_-]?key|igdb|twitch|steamgriddb|retroachievements|ra[_-]?key)"
PATTERNS = [
    ("assignment", re.compile(r"""(?ix)\b[\w.-]*""" + NAME + r"""[\w.-]*["']?(?:\s*:\s*&?[\w<>']+)?\s*(?:=|:|=>)\s*["']([A-Za-z0-9_\-]{32,40})["']""")),
    ("hex40", re.compile(r"""(?i)["'][0-9a-f]{40}["']""")),
    ("github", re.compile(r"\bgh[pousr]_[A-Za-z0-9]{36,}\b")),
    ("aws", re.compile(r"\bAKIA[0-9A-Z]{16}\b")),
    ("slack", re.compile(r"\bxox[abprs]-[A-Za-z0-9-]{10,}\b")),
    ("private-key", re.compile(r"-----BEGIN [A-Z ]*PRIVATE KEY-----")),
]
PLACEHOLDER = re.compile(r"(?i)example|dummy|test|fake|xxx|your|changeme|placeholder|sample|redact|0000|1234|abcdef|deadbeef")
SKIP_DIRS = {"target", ".git", ".worktrees", "node_modules"}
SKIP_EXT = (".png", ".jpg", ".jpeg", ".gif", ".webp", ".ico", ".ttf", ".otf", ".woff", ".woff2", ".zip", ".lcox", ".lock", ".mp4", ".ogg", ".wav", ".svg", ".db")
# files that hold hashes by design (lock files, manifests of checksums, the ledger copy)
SKIP_FILES = {"ledger-snapshot.json", "Cargo.lock", "check-secrets.py"}  # the last one holds the planted keys of its own self-test


def files(root):
    try:
        out = subprocess.run(["git", "-C", root, "ls-files", "-z"], capture_output=True, check=True).stdout
        names = [n for n in out.decode("utf-8", "replace").split("\0") if n]
        if names:
            return [os.path.join(root, n) for n in names]
    except (OSError, subprocess.CalledProcessError):
        pass
    res = []
    for base, dirs, fs in os.walk(root):
        dirs[:] = [d for d in dirs if d not in SKIP_DIRS]
        res += [os.path.join(base, f) for f in fs]
    return res


def scan_text(text):
    found = []
    for n, line in enumerate(text.splitlines(), 1):
        if "secret-scan: ok" in line:
            continue
        for kind, rx in PATTERNS:
            m = rx.search(line)
            if not m:
                continue
            val = m.group(1) if m.groups() else m.group(0)
            if PLACEHOLDER.search(val) or len(set(val.strip("\"'"))) <= 3:
                continue
            if kind in ("assignment", "hex40") and re.fullmatch(r"[0-9a-f]{40}", val.strip("\"'")) and "sha" in line.lower():
                continue
            found.append((n, kind))
    return found


def scan(root):
    bad = []
    for p in files(root):
        if os.path.basename(p) in SKIP_FILES or p.endswith(SKIP_EXT) or not os.path.isfile(p):
            continue
        try:
            with open(p, encoding="utf-8") as f:
                text = f.read()
        except (OSError, UnicodeDecodeError):
            continue
        for n, kind in scan_text(text):
            bad.append(f"{os.path.relpath(p, root)}:{n}: looks like a hardcoded key ({kind})")
    return bad


def self_test():
    d = tempfile.mkdtemp(prefix="lco-secrets-")
    planted = {
        "a.rs": 'const IGDB_CLIENT_SECRET: &str = "q7Zk2mV9xR4tLp8sWd3Yc6HbN1jFa5GuE0";\n',
        "b.py": 'steamgriddb_api_key = "9f8e7d6c5b4a39281706f5e4d3c2b1a0"\n',
        "c.toml": 'token = "ghp_' + "A1b2C3d4E5" * 4 + '"\n',
    }
    clean = {
        "ok.rs": 'let api_key = "your-api-key-here-xxxxxxxxxxxxxxxxxxxxx";\nlet h = "a94a8fe5ccb19ba61c4c0873d391e987982fbbd3"; // sha1 of the test\n',
        "ok2.md": "Enter the key in Settings. The secret is kept in the keyring.\n",
    }
    for name, text in {**planted, **clean}.items():
        open(os.path.join(d, name), "w").write(text)
    bad = scan(d)
    hit = {b.split(":")[0] for b in bad}
    problems = []
    for name in planted:
        if name not in hit:
            problems.append(f"the planted key in {name} was not found")
    for name in clean:
        if name in hit:
            problems.append(f"{name} is clean but was flagged")
    if problems:
        print("\n".join(problems))
        return 1
    print("check-secrets self-test: ok")
    return 0


def main():
    args = [a for a in sys.argv[1:] if not a.startswith("--")]
    if "--self-test" in sys.argv[1:]:
        sys.exit(self_test())
    root = os.path.abspath(args[0]) if args else os.path.abspath(os.path.join(os.path.dirname(os.path.abspath(__file__)), ".."))
    bad = scan(root)
    if bad:
        print("\n".join(bad))
        print(f"check-secrets: {len(bad)} problem(s)")
        sys.exit(1)
    print("check-secrets: ok")


main()

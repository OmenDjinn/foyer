#!/usr/bin/env python3
"""Self-test of the deny list of audit-assets.py (r26-AG-6): a file whose sha256 is on the list fails the audit,
the same file passes when the list is empty. The shipped list is empty because the repository keeps no
trademarked art to hash; this proves the mechanism works the day a hash is added."""
import hashlib
import os
import pathlib
import subprocess
import sys
import tempfile

HERE = pathlib.Path(__file__).resolve().parent
d = pathlib.Path(tempfile.mkdtemp(prefix="lco-audit-"))
t = d / "themes" / "mine"
(t / "assets").mkdir(parents=True)
png = b"\x89PNG\r\n\x1a\nnot a real picture"
(t / "assets" / "a.png").write_bytes(png)
(t / "theme.toml").write_text('id = "mine"\nlicense = "MIT"\nassets_license = "CC0-1.0"\n')
(t / "NOTICE.md").write_text("assets/a.png: made for this test, CC0-1.0\n")
deny = d / "deny.txt"


def run(listed):
    deny.write_text((hashlib.sha256(png).hexdigest() if listed else "") + "\n")
    r = subprocess.run([sys.executable, "-I", str(HERE / "audit-assets.py"), str(d / "themes")], capture_output=True, text=True, env=dict(os.environ, LCO_AUDIT_DENY=str(deny)))
    return r.returncode, r.stdout


rc, out = run(False)
assert rc == 0, f"a clean theme must pass: {out}"
rc, out = run(True)
assert rc == 1 and "is on the deny list" in out, f"a listed hash must fail: {rc} {out}"
print("ok audit-assets deny list self-test")

#!/usr/bin/env python3
"""Self-test of tests/golden/compare.py: the tolerance, strict regions and the dense-cell rule must
fail pictures that differ only a little, and pass identical ones."""
import os, subprocess, sys, tempfile
from PIL import Image

HERE = os.path.dirname(os.path.abspath(__file__))
CMP = os.path.join(HERE, "..", "tests", "golden", "compare.py")

def run(gdir, ndir, name, env=None):
    e = dict(os.environ, **(env or {}))
    r = subprocess.run([sys.executable, "-I", CMP, gdir, ndir, name], capture_output=True, text=True, env=e, cwd=gdir)
    return r.returncode, r.stdout

def main():
    bad = 0
    def check(label, cond):
        nonlocal bad
        print(("ok   " if cond else "FAIL ") + label)
        bad += 0 if cond else 1
    with tempfile.TemporaryDirectory() as t:
        g, n = os.path.join(t, "g"), os.path.join(t, "n")
        os.makedirs(g); os.makedirs(n)
        base = Image.new("RGBA", (400, 300), (30, 30, 40, 255))
        base.save(os.path.join(g, "a.png"))
        base.save(os.path.join(n, "a.png"))
        check("identical pictures pass", run(g, n, "a")[0] == 0)
        # a badge: 12x10 = 120 pixels changed a lot, inside the 200 px total
        im = base.copy(); im.paste((250, 250, 250, 255), (100, 100, 112, 110)); im.save(os.path.join(n, "a.png"))
        rc, out = run(g, n, "a")
        check("a small badge (120 px) is a dense cell and fails", rc == 1 and "24x24 cell" in out)
        # a scattered change: 30 single pixels far apart pass (rounding noise)
        im = base.copy()
        for i in range(30):
            im.putpixel((10 + i * 12, 5 + (i % 5) * 50), (255, 255, 255, 255))
        im.save(os.path.join(n, "a.png"))
        check("30 scattered pixels still pass", run(g, n, "a")[0] == 0)
        # a strict region: one pixel in it fails
        open(os.path.join(g, "strict.txt"), "w").write("a 0 0 50 20  # hint bar\n")
        im = base.copy(); im.putpixel((5, 5), (255, 255, 255, 255)); im.save(os.path.join(n, "a.png"))
        rc, out = run(g, n, "a")
        check("one pixel in a strict region fails", rc == 1 and "strict region" in out)
        im = base.copy(); im.putpixel((200, 200), (255, 255, 255, 255)); im.save(os.path.join(n, "a.png"))
        check("the same pixel outside the region passes", run(g, n, "a")[0] == 0)
        # a change inside the strict region of 1 level (below the per-channel tolerance) is not a change
        im = base.copy(); im.putpixel((5, 5), (31, 30, 40, 255)); im.save(os.path.join(n, "a.png"))
        check("a change under the channel tolerance passes in a strict region", run(g, n, "a")[0] == 0)
        # a region with a size prefix applies to that size only (the bars sit elsewhere at other sizes)
        open(os.path.join(g, "strict.txt"), "w").write("400x300:a 0 0 50 20\n200x150:a 0 100 50 150\n")
        im = base.copy(); im.putpixel((5, 5), (255, 255, 255, 255)); im.save(os.path.join(n, "a.png"))
        rc, out = run(g, n, "a")
        check("a region for this picture size fails on a changed pixel", rc == 1 and "strict region" in out)
        im = base.copy(); im.putpixel((5, 120), (255, 255, 255, 255)); im.save(os.path.join(n, "a.png"))
        check("a region for another picture size does not apply", run(g, n, "a")[0] == 0)
    return 1 if bad else 0

sys.exit(main())

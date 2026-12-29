#!/usr/bin/env python3
"""Compare golden PNGs with fresh renders.

usage: compare.py GOLDEN_DIR NEW_DIR [NAME...]   tolerance: per-channel 3, at most 200 pixels differ
       compare.py --exact DIR_A DIR_B             the same pixels required (GOLDEN_STEP=1: a channel may be one step off)
       compare.py --consistent GOLDEN_DIR NAME... every NAME has a golden and every golden has a NAME
       compare.py --region X0 Y0 X1 Y1 A.png B.png  not one pixel of the rectangle may differ (tolerance 0)
       compare.py --env-check                     the font environment is the one env.txt records (exit 3)
       compare.py --write-env [PATH]              record the font environment (default tests/golden/env.txt)
Font pin (spec 10.3): before any pixel check, a golden folder inside tests/golden (or any folder when
GOLDEN_ENV names an env file) is compared with tests/golden/env.txt: the `fc-match` answer for the theme
font families and the SHA-256 of each matched file. A difference exits 3 with "golden environment
changed: font", so a font update is not mistaken for a screen bug and not "fixed" by re-baselining
one picture; record the new environment with --write-env in its own commit.
A golden folder may hold `ignore.txt`: lines `NAME-GLOB X0 Y0 X1 Y1  # reason` for small regions that are
animated on purpose (a caret, a spinner, a loading bar); those pixels are blanked in both pictures first.
A folder may also hold `strict.txt` (same line format; the glob may be `WxH:GLOB`, so a region applies to
pictures of one size only, the hint bar sits at a different place at every size): in those regions not one pixel may differ, and in any
picture a 24x24 cell with 40 or more changed pixels fails even when the total is under the limit (a whole
badge or a changed hint label is small in total but dense in one place).
Renders are deterministic (`--twice` checks it), so the tolerance only absorbs a driver or font
rounding change; a changed label, icon or card is thousands of pixels.
Writes target/golden/diff-<name>.png (differences amplified) for failures.
"""
import hashlib, os, subprocess, sys
from PIL import Image, ImageChops

HERE = os.path.dirname(os.path.abspath(__file__))
ENV_FILE = os.path.join(HERE, "env.txt")
# the family the shipped themes name in [[font]] (themes/base/theme.toml) and the fallback that
# draws every glyph it lacks
ENV_FAMILIES = ("Open Sans", "sans-serif")

CH_TOL, MAX_PX = 3, 200
CELL, CELL_MAX = 24, 40

def load(p):
    return Image.open(p).convert("RGBA")

def ignores(gdir, name, fname="ignore.txt", size=None):
    out = []
    try:
        lines = open(os.path.join(gdir, fname)).read().splitlines()
    except OSError:
        return out
    import fnmatch
    for l in lines:
        w = l.split("#")[0].split()
        if len(w) != 5:
            continue
        # the name glob may be `WxH:GLOB`: the line applies to pictures of that size only
        want, _, glob = w[0].rpartition(":")
        if want and size is not None and want != "%dx%d" % size:
            continue
        if fnmatch.fnmatch(name, glob):
            out.append(tuple(int(v) for v in w[1:]))
    return out

def dense_cell(w, h, changed):
    """The first CELL x CELL cell (x, y) holding CELL_MAX or more changed pixels, or None.
    `changed` is a list of (x, y)."""
    count = {}
    for x, y in changed:
        k = (x // CELL, y // CELL)
        count[k] = count.get(k, 0) + 1
    for k, v in sorted(count.items()):
        if v >= CELL_MAX:
            return (k[0] * CELL, k[1] * CELL, v)
    return None

def blank(im, boxes):
    for b in boxes:
        im.paste((0, 0, 0, 255), b)
    return im

def consistent(gdir, names):
    """Scenario list and golden folder agree both ways (a scenario without a golden is never compared,
    a golden without a scenario is never refreshed)."""
    have = {f[:-4] for f in os.listdir(gdir) if f.endswith(".png")}
    bad = 0
    for n in sorted(set(names) - have):
        print(f"FAIL scenario {n} has no golden in {gdir}"); bad += 1
    for n in sorted(have - set(names)):
        print(f"FAIL golden {n}.png in {gdir} has no scenario"); bad += 1
    if len(set(names)) != len(names):
        print("FAIL duplicate scenario names"); bad += 1
    if not bad:
        print(f"ok   {len(names)} scenarios and goldens agree in {gdir}")
    return 1 if bad else 0

def font_env():
    """The font environment as the hidden renders see it: fontconfig with an empty HOME (the nested
    session's HOME is a fixture, so the user's own fonts never take part). Lines, in order."""
    home = os.path.join(HERE, "..", "..", "target", "golden", "fc-home")
    os.makedirs(home, exist_ok=True)
    env = {"PATH": os.environ.get("PATH", "/usr/bin:/bin"), "HOME": os.path.abspath(home)}
    out = []
    for fam in ENV_FAMILIES:
        r = subprocess.run(["fc-match", "-f", "%{family[0]}|%{style[0]}|%{file}", fam],
                           capture_output=True, text=True, env=env)
        if r.returncode != 0 or "|" not in r.stdout:
            out.append(f"font {fam}: fc-match failed ({r.returncode})")
            continue
        out.append(f"font {fam}: {r.stdout.strip()}")
        path = r.stdout.strip().rsplit("|", 1)[1]
        try:
            digest = hashlib.sha256(open(path, "rb").read()).hexdigest()
        except OSError as e:
            digest = f"unreadable ({e.strerror})"
        out.append(f"sha256 {path} {digest}")
    return out

def env_file_for(gdir):
    """The env file that pins `gdir`, or None: GOLDEN_ENV if set, else env.txt for a folder inside
    tests/golden (a scratch folder of a self-test is not pinned)."""
    if os.environ.get("GOLDEN_ENV"):
        return os.environ["GOLDEN_ENV"]
    g, h = os.path.realpath(gdir), os.path.realpath(HERE)
    return ENV_FILE if g == h or g.startswith(h + os.sep) else None

def env_check(gdir=HERE):
    """0 when the recorded font environment is today's, else 3 (with the reason printed)."""
    path = env_file_for(gdir)
    if path is None:
        return 0
    try:
        want = [l for l in open(path).read().splitlines() if l.strip() and not l.startswith("#")]
    except OSError:
        print(f"golden environment changed: font (no record at {path}; run compare.py --write-env)")
        return 3
    have = font_env()
    if want != have:
        gone = [l for l in want if l not in have]
        new = [l for l in have if l not in want]
        print("golden environment changed: font")
        for l in gone:
            print(f"  recorded: {l}")
        for l in new:
            print(f"  now:      {l}")
        print("  (re-check the pictures after a font update; record it with `compare.py --write-env`)")
        return 3
    return 0

def write_env(path=ENV_FILE):
    with open(path, "w") as f:
        f.write("# The font environment of the goldens (spec 10.3), written by `compare.py --write-env`.\n")
        f.write("# compare.py exits 3 with \"golden environment changed: font\" when today's differs.\n")
        for l in font_env():
            f.write(l + "\n")
    print(f"wrote {path}")
    return 0

def region_diff(a, b, rect):
    """How many pixels of `rect` (x0, y0, x1, y1) differ at all between two pictures (tolerance 0)."""
    if a.size != b.size:
        return -1
    x0, y0, x1, y1 = rect
    ca, cb = a.convert("RGBA").crop(rect), b.convert("RGBA").crop(rect)
    raw = ImageChops.difference(ca, cb).tobytes()
    return sum(1 for i in range(0, len(raw), 4) if max(raw[i:i + 4]) > 0)

def hint(rc):
    """A red run after a deliberate change (a new scenario, a changed picture) is fixed by re-baselining."""
    h = os.environ.get("GOLDEN_HINT")
    if rc and h:
        print(f"hint: if the pictures changed on purpose, run `{h}` and look at every UPDATED picture")
    return rc

def main(argv):
    if argv and argv[0] == "--consistent":
        return hint(consistent(argv[1], argv[2:]))
    if argv and argv[0] == "--env-check":
        rc = env_check()
        if rc == 0:
            print("ok   golden environment: font")
        return rc
    if argv and argv[0] == "--write-env":
        return write_env(argv[1] if len(argv) > 1 else ENV_FILE)
    if argv and argv[0] == "--region":
        rect, pa, pb = tuple(int(v) for v in argv[1:5]), argv[5], argv[6]
        n = region_diff(load(pa), load(pb), rect)
        print(f"{'ok  ' if n == 0 else 'FAIL'} region {rect}: {n} px differ")
        return 0 if n == 0 else 1
    exact = False
    if argv and argv[0] == "--exact":
        exact, argv = True, argv[1:]
    gdir, ndir, names = argv[0], argv[1], argv[2:]
    if not exact:
        rc = env_check(gdir)
        if rc:
            return rc
    if not names:
        names = sorted(f[:-4] for f in os.listdir(ndir) if f.endswith(".png"))
    bad = 0
    for n in names:
        gp, np_ = os.path.join(gdir, n + ".png"), os.path.join(ndir, n + ".png")
        if not os.path.exists(gp):
            print(f"MISSING golden {gp}"); bad += 1; continue
        boxes = ignores(os.environ.get("GOLDEN_IGNORE_DIR", gdir), n)  # --exact: set it to the golden folder
        a, b = blank(load(gp), boxes), blank(load(np_), boxes)
        if a.size != b.size:
            print(f"FAIL {n}: size {a.size} vs {b.size}"); bad += 1; continue
        diff = ImageChops.difference(a, b)
        raw = diff.tobytes()
        tol = (1 if os.environ.get("GOLDEN_STEP") == "1" else 0) if exact else CH_TOL
        w = a.width
        changed = [(i // 4 % w, i // 4 // w) for i in range(0, len(raw), 4) if max(raw[i:i + 4]) > tol]
        n_bad = len(changed)
        frac = n_bad / (a.width * a.height)
        # GOLDEN_MAX_PX: a state with `tol_frac` and a written reason (states.toml; none is planned)
        limit = 0 if exact else int(os.environ.get("GOLDEN_MAX_PX", MAX_PX))
        ok = n_bad <= limit
        why = ""
        if ok and not exact:
            strict = ignores(os.environ.get("GOLDEN_IGNORE_DIR", gdir), n, "strict.txt", a.size)
            hit = [b for b in strict if any(b[0] <= x < b[2] and b[1] <= y < b[3] for x, y in changed)]
            cell = dense_cell(a.width, a.height, changed)
            if hit:
                ok, why = False, f" (a pixel changed in the strict region {hit[0]})"
            elif cell:
                ok, why = False, f" ({cell[2]} changed pixels in the 24x24 cell at {cell[0]},{cell[1]})"
        print(f"{'ok  ' if ok else 'FAIL'} {n}: {n_bad} px differ ({frac*100:.4f}%){why}")
        if not ok:
            bad += 1
            os.makedirs("target/golden", exist_ok=True)
            diff.point(lambda v: min(255, v * 8)).convert("RGB").save(
                "target/golden/diff-%s.png" % n.replace("/", "_"))
    return hint(1 if bad else 0)

if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))

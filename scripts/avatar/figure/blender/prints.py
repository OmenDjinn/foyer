# The prints that a look chooses for its chest (row "print"): one picture of their own, prints.png, and one patch of cloth on the chest of each top that takes one.
# The patch shows one cell of the picture; which one is said by the look (rows.json: the place in the picture of the material "print.chest"), so a print more costs
# no triangle. What a top has printed on it by itself (the T-shirt's mountain, the long sleeves' stripe) is another piece, "top:<x>/own", which goes away for it.
import os
import numpy as np
import face
SIDE = 192                                    # pixels of a cell
COLS, ROWS = 5, 4
# id and label, in the order of the cells and of the form. The ids are for ever; a new print goes to the end (then a row more: the places are worked out anew by take-figure.py)
PRINTS = [("peak", "Mountain"), ("arrows", "Arrows"), ("wave", "Waves"), ("seven", "Seven"), ("star", "Star"), ("leaf", "Leaf"), ("stripe", "Stripe"), ("sun", "Sun"),
          ("pad", "Game controller"), ("ghost", "Ghost"), ("cat", "Cat"), ("bolt", "Lightning"), ("heart", "Pixel heart"), ("rocket", "Rocket"), ("crown", "Crown"), ("dpad", "D-pad"),
          ("paw", "Paw"), ("planet", "Planet"), ("smile", "Smile"), ("flame", "Flame")]
# the tops that take one: middle of the patch (x = 0) and its side in metres, on the first body and on the second
CHEST = {"tee": (.962, .960, .176, .160), "tank": (.932, .930, .164, .150), "longsleeve": (.955, .953, .168, .152), "hoodie": (.956, .955, .146, .138), "hood": (.956, .955, .146, .138), "blockhoodie": (.956, .955, .146, .138)}

def of(B, n, tops):
    """the item "print:<n>": what a figure in the top n puts on when its look has a print ("none": when it wants none). It hides the top's own print, and the hoodies' long
    strings, which have the print's colour and would run through it: shorter ones come with it. The patch itself is cut out of the top's finished cloth (patch)"""
    from wear import Item
    short = getattr(getattr(tops, n)(B), "short", None) if n in CHEST else None
    return Item("print:" + n, [short] if short else [], ["top/own"] + (["top/long"] if short else []))
def patch(B, n, cloth):
    """the front of a top's main cloth, cut along the print's square and lifted by 0.9 mm, with the cloth's own weights: it goes wherever that goes"""
    from geo import clip_uv
    k = 0 if B.name == "a" else 1; y, w = CHEST[n][k], CHEST[n][2 + k]
    for s in cloth:
        c = s.v[s.t]; f = np.cross(c[:, 1] - c[:, 0], c[:, 2] - c[:, 0])
        r = clip_uv(s.v, s.n, s.t, lambda p: np.stack([p[:, 0] / w + 0.5, (p[:, 1] - y) / w + 0.5], 1), (f[:, 2] > 0) & (c[:, :, 2].mean(1) > 0), s.w)
        if r: p, nn, t, uv, q = r; yield p + nn * 0.0009, nn, t, np.stack([uv[:, 0], 1 - uv[:, 1]], 1), B.rig.top4(q).astype(np.float32)

def cell(k=0): return ("prints", COLS, ROWS, k % COLS, k // COLS)

# ---------------------------------------------------------------- the drawings: -100 .. 100 each way, white, tinted by the slot; what is cut out shows the cloth
def cut(c, d): c.v[..., 3] *= np.clip(0.5 + d / 1.2, 0, 1)
def box(c, x, y, a, b, r=0.0):
    p, q = np.abs(c.x - x) - a + r, np.abs(c.y - y) - b + r; return np.hypot(np.maximum(p, 0), np.maximum(q, 0)) + np.minimum(np.maximum(p, q), 0) - r
def join(a, b, k): h = np.clip(0.5 + 0.5 * (b - a) / k, 0, 1); return b + (a - b) * h - k * h * (1 - h)
def turned(c, deg):
    """the cell's own places, turned about its middle"""
    r = np.radians(deg); o = face._Shift(c); o.__dict__ = dict(c.__dict__); o.x, o.y = c.x * np.cos(r) + c.y * np.sin(r), -c.x * np.sin(r) + c.y * np.cos(r); return o
def pad(c):
    d = box(c, 0, 12, 66, 34, 30)
    for m in (-1, 1): d = join(d, c.stroke([(m * 58, 12), (m * 70, -46)], [32, 19]), 14)
    c.put(d, W); cut(c, np.minimum(box(c, -42, 16, 19, 6.5, 2), box(c, -42, 16, 6.5, 19, 2)))
    for x, y in ((0, 15), (0, -15), (15, 0), (-15, 0)): cut(c, c.disc(42 + x, 16 + y, 7.6))
    for m in (-1, 1): cut(c, c.disc(m * 17, -9, 10.5))
def ghost(c):
    b = np.interp(c.x, [-62, -40, -20, 0, 20, 40, 62], [-62, -78, -58, -76, -58, -78, -62]); d = np.where(c.y > 18, np.hypot(c.x, (c.y - 18) * 0.92) - 60, np.abs(c.x) - 60); d = np.maximum(d, b - c.y)
    for m in (-1, 1): d = join(d, c.stroke([(m * 52, -4), (m * 80, 14)], [17, 10]), 8)
    c.put(d, W)
    for m in (-1, 1): cut(c, c.disc(m * 23, 26, 11.5, 17))
    cut(c, c.disc(0, -12, 11, 14))
def cat(c):
    d = c.disc(0, -12, 76, 60)
    for m in (-1, 1): d = join(d, c.poly([(m * 74, 80), (m * 12, 40), (m * 70, -10)]) - 3, 5)
    c.put(d, W)
    for m in (-1, 1):
        cut(c, c.poly([(m * 62, 56), (m * 38, 38), (m * 60, 26)])); cut(c, c.disc(m * 31, -2, 11, 15))
        for y, z in ((-20, -14), (-36, -40)): cut(c, c.stroke([(m * 46, y), (m * 88, z)], 2.6))
        cut(c, c.stroke([(0, -36), (m * 9, -46), (m * 20, -41)], 3.0))
    cut(c, c.poly([(-10, -22), (10, -22), (0, -35)]) - 1.5)
def bolt(c): c.put(c.poly([(20, 90), (-52, -14), (-8, -14), (-26, -90), (54, 22), (10, 22), (44, 90)]) - 2, W)
def heart(c):
    s = 24.0
    for j, r in enumerate((".##.##.", "#.#####", "#######", ".#####.", "..###..", "...#...")):
        for i, x in enumerate(r):
            if x == "#": c.put(np.maximum(np.abs(c.x - (i - 3) * s), np.abs(c.y - (2.5 - j) * s)) - s / 2 - 0.3, W)
def rocket(c):
    o = turned(c, -38); d = np.maximum(np.maximum(np.hypot(o.x - 62, o.y - 6) - 90, np.hypot(o.x + 62, o.y - 6) - 90), -34 - o.y)
    fin = np.minimum(o.poly([(-20, -4), (-52, -36), (-50, -58), (-16, -30)]), o.poly([(20, -4), (52, -36), (50, -58), (16, -30)]))
    c.put(np.minimum(d - 2, fin - 2), W); cut(c, o.disc(0, 22, 13)); c.put(o.disc(0, 22, 6.5), W)
    for x, y, w in ((0, -88, 8.5), (-17, -66, 5.5), (17, -66, 5.5)): c.put(o.stroke([(x, -45), (x, y)], [w, 1.5]), W)
def crown(c):
    c.put(c.poly([(-68, -56), (-80, 34), (-38, -2), (0, 58), (38, -2), (80, 34), (68, -56)]) - 2, W)
    for x, y in ((-80, 40), (0, 66), (80, 40)): c.put(c.disc(x, y, 11.5), W)
    cut(c, box(c, 0, -33, 90, 3.6)); cut(c, np.abs(c.x) + np.abs(c.y + 8) * 0.8 - 12)
def dpad(c):
    c.put(np.minimum(box(c, 0, 0, 30, 86, 9), box(c, 0, 0, 86, 30, 9)), W); cut(c, c.disc(0, 0, 14))
    for x, y in ((0, 1), (0, -1), (1, 0), (-1, 0)): cut(c, c.poly([(x * 70, y * 70), (x * 46 + y * 17, y * 46 + x * 17), (x * 46 - y * 17, y * 46 - x * 17)]) - 1)
def paw(c):
    d = join(join(c.disc(0, -20, 34, 30), c.disc(-26, -44, 26, 23), 16), c.disc(26, -44, 26, 23), 16); c.put(d, W)
    for x, y, a in ((-64, 6, 24), (-25, 48, 9), (25, 48, -9), (64, 6, -24)): t = turned(c, a); r = np.radians(a); c.put(t.disc(x * np.cos(r) + y * np.sin(r), -x * np.sin(r) + y * np.cos(r), 17.5, 25), W)
def planet(c):
    o = turned(c, 20); q = np.hypot(o.x / 92, o.y / 27); ring = np.abs(q - 0.86) * 27 - 4.2; front = o.y < 0; ball = c.disc(0, 0, 50)
    c.put(ball, W); cut(c, np.where(front, ring - 6.5, 99)); c.put(np.where(front, ring, np.maximum(ring, 7 - ball)), W)
def smile(c):
    c.put(c.disc(0, 0, 82), W)
    for m in (-1, 1): cut(c, c.disc(m * 27, 22, 10.5, 18))
    t = np.radians(np.linspace(202, 338, 11)); cut(c, c.stroke([(np.cos(a) * 50, 2 + np.sin(a) * 50) for a in t], [5, 6.5, 7.5, 8, 8, 8, 8, 8, 7.5, 6.5, 5], 4))
def flame(c):
    p = np.array(LICK, float)
    for _ in range(3): q = np.roll(p, -1, 0); p = np.stack([p * 0.75 + q * 0.25, p * 0.25 + q * 0.75], 1).reshape(-1, 2)      # the corners cut, three times: round
    def tongue(k, x, y): return c.poly([(x + a * k, y + b * k) for a, b in p])
    c.put(tongue(1.0, 0, -2) - 1, W); cut(c, tongue(0.46, 4, -42))
LICK = [(-14, 100), (24, 62), (30, 24), (40, 26), (44, 50), (68, 12), (68, -34), (48, -88), (-46, -88), (-70, -40), (-66, 0), (-42, 34), (-38, 8), (-26, 16), (-12, 50)]
W = (1, 1, 1)

def draw(folder):
    cv = face.Canvas(COLS * SIDE, ROWS * SIDE, COLS, ROWS)
    for k, (n, _) in enumerate(PRINTS):
        c = cv.cell(k % COLS, k // COLS, 100, 100)
        if n in face.PRINTS: face.pic(c, n)                                 # the old ones by the hand that draws them in mark.png
        else: globals()[n](c)
    cv.png(os.path.join(folder, "prints.png"))

if __name__ == "__main__":
    import sys; draw(sys.argv[1])

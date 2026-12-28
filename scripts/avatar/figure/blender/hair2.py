# The newer hairstyles (hair.py is complete without them and imports this at its end): a braid, shoulder-length waves, an afro.
import numpy as np
from sdf import *
from wear import *
from hair import Hair, drop, pulled, ring, grow, thin, polar, leaves, SOFT, FULL

LOW = 1.185          # how far down a plait is seen over a scarf
def braid(B):
    """combed back to a low tie at the nape of the skull, from it a plait of three strands down the back to a second tie, loose ends at the temples"""
    h = Hair(B, 29); h.cap(SOFT, grow(0.006, 0.008), thin(0.05, 0.12)); tie = h.at(180, 30, 0.018); pulled(h, tie, 13, 0.020)
    for m in (1, -1): h.way([(m * 16, 52, .006), (m * 42, 40, .020), (m * 60, 14, .017), (m * 66, -16, .012), (m * 66, -38, .012)], 0.0170, (0.5, 1, 0.9, 0.7, 0.20), 1.6, None)
    s = tie + V(0, 0.004, -0.014); n = 17; yb = 1.115; end = V(0, yb, -0.150); links = []
    for i in range(n):                                      # the plait: a spine from the tie that falls back and then straight down, and on it the links, two strands that cross, each link a tilted ellipsoid
        t = i / (n - 1); c = s + (end - s) * t + V(0, 0, -0.050 * np.sin(np.pi * min(t * 1.5, 1.0)) * (1 - t)); r = 0.0230 * (1 - 0.40 * t ** 1.5); side = 1 if i % 2 else -1
        links.append((c + V(0.0070 * side * (1 - 0.5 * t), 0, 0), r, side))
    def plait(p):
        d = np.full(len(p), FAR, F32)
        for c, r, side in links:
            k = np.abs(p - c).max(1) < r * 2.4
            if k.any(): d[k] = smin(d[k], ell(p[k], c, (r * 0.78, r * 1.18, r * 0.86), rot("z", 28 * side)), 0.0075)
        return d
    h.add(plait)
    # under a cap the plait stays, as the pony tail does: it comes out through the opening at the back and hangs over the strap. Under a hat without an opening it comes out from under the edge (what is over the cut is hidden, with the upper tie)
    c = tie + V(0, 0, -0.010); out = leaves(B, c, (0, 0.25, 1), [c] + [s + (end - s) * t + V(0, 0, -0.050 * np.sin(np.pi * min(t * 1.5, 1.0)) * (1 - t)) for t in np.linspace(0, 1, 6)] + [end + V(0, -0.040, 0)], 0.029, 0.031)
    # Under a scarf its end is tucked in: the loops lie as far behind the neck as the plait hangs, which went in at their top and came out of their lower edge as a stray tip. So what
    # hangs below LOW, inside the loops, is a part of its own that the scarf hides (gear.py), and a round stopper inside the plait closes it there should it swing out of the loops
    k = min(links, key=lambda l: abs(l[0][1] - LOW)); stop = Piece(lambda p: ell(p, V(0, LOW, k[0][2]), (k[1] * 0.62, k[1] * 0.80, k[1] * 0.58)), "hair", "cloth", 90, V(0, LOW, k[0][2]) - 0.035, V(0, LOW, k[0][2]) + 0.035, 0.0034, head="long")
    it = h.item("braid", 3800, 0.0034, True, lo=(-0.30, 1.05, -0.42), extra=[ring(c, 0.0220, 0.0100, (0, 0.25, 1), "extra|out"), ring(end + V(0, 0.004, 0.0), 0.0150, 0.0080, (0, 1, 0), "extra|low"), stop], out=out, whole=False)
    it.pieces[0].paint = [(lambda p: np.where(p[:, 2] < -0.10, LOW - p[:, 1], -9.0), 0.0, 9.0, "hair|low")]; return it

def waves(B):
    """to the shoulders, parted in the middle, in soft waves that curl out a little at the ends"""
    h = Hair(B, 23); h.cap(SOFT, grow(0.008, 0.012), 0.07); p = (0, 78)
    def inner(q):
        """what closes the hair behind the locks: a curtain round the back of the neck"""
        y = q[:, 1]; t = np.clip((1.42 - y) / 0.26, 0, 1); rx = 0.152 - 0.012 * t; rz = 0.152 - 0.010 * t; a, z = np.abs(q[:, 0]), -(q[:, 2] + 0.010)
        r = np.sqrt((a / rx) ** 2 + (np.maximum(z, 0) / rz) ** 2 + (np.maximum(-z, 0) / 0.6) ** 2) + 1e-6; d = np.abs((r - 1) * 0.145) - 0.014; return smax(smax(smax(d, y - 1.44, 0.02), 1.205 + 0.008 * np.sin(q[:, 0] * 48) - y, 0.016), -(z + 0.015 + 0.02 * t), 0.02)
    h.add(inner)
    for k, az in enumerate(list(range(76, 180, 15)) + list(range(180, 285, 15))):
        a = az if az < 181 else az - 360; e = 1.200 + 0.014 * np.sin(az * 0.7) - 0.010 * step(100, 180, abs(a)); drop(h, a, (a * 0.5 + 180 if 120 < az < 240 else p[0], 80), 0.046, e, 0.030, 0.034, flat=1.7, wave=0.011 * (-1 if k % 2 else 1), tip=0.45, inn_=0.010)
    for m, az in ((1, (3, 16, 38, 58, 69, 72)), (-1, (-3, -16, -38, -58, -69, -72))):               # two curtains on each side that frame the face
        h.way([(az[0], 70, .004), (az[1], 58, .024), (az[2], 44, .026), (az[3], 24, .025), (az[4], -4, .022), (az[5], -26, .014)], 0.038, (0.5, 1, 1, 0.95, 0.8, 0.40), 1.9)
        h.way([(az[0] + 2 * m, 67, .004), (az[1] - 7 * m, 52, .022), (az[2] - 9 * m, 41, .022), (az[3] - 7 * m, 24, .019), (az[4] - 5 * m, 4, .015), (az[5] - 4 * m, -18, .010)], 0.030, (0.5, 1, 1, 0.9, 0.7, 0.32), 1.8)
    return h.item("waves", 4400, 0.0090, True, lo=(-0.34, 1.05, -0.36))

def afro(B):
    """a round cloud of curls, the front line high on the forehead, the ears free"""
    h = Hair(B, 61); C = h.H.C + V(0, 0.016, -0.018); xs, ys = np.radians([a for a, _ in FULL]), np.radians([e for _, e in FULL])
    h.cap(FULL, grow(0.010, 0.022), thin(0.06, 0.14)); n = 150; g = np.pi * (3 - np.sqrt(5)); lumps = []
    for i in range(n):
        e = np.arcsin(1 - 2 * (i + 0.5) / n); a = (i * g + np.pi) % (2 * np.pi) - np.pi; l = float(curve(np.array([abs(a)]), xs, ys)[0])
        if e < l + 0.03: continue
        d = V(np.sin(a) * np.cos(e), np.sin(e), np.cos(a) * np.cos(e)); lumps.append((C + d * (0.165 + h.r(0.006)), 0.040 + h.r(0.005)))
    def cloud(p):
        d = np.full(len(p), FAR, F32); az, el = polar(p, h.H.C); cut = (curve(np.abs(az), xs, ys) + 0.02 - el) * 0.17           # nothing below the front line
        for c, r in lumps:
            k = np.abs(p - c).max(1) < r + 0.03
            if k.any(): d[k] = smin(d[k], ball(p[k], c, r), 0.030)
        return smax(smin(d, ball(p, C, 0.178), 0.030), cut, 0.020)
    h.add(cloud); return h.item("afro", 4200, 0.0, lo=(-0.32, 1.12, -0.34), hi=(0.32, 1.80, 0.30), h=0.0042)

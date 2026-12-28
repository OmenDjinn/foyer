# Tops, third batch (the older ones are in tops.py and tops2.py, which stay as they were):
# a padded vest, a varsity jacket, a cardigan and a tank top.
import numpy as np
from sdf import *
from wear import *
from tops import Top, sc, nk

def sleeveless(T, ys, xs, scoop=None, th=0.0095, k=0.010):
    """the shell of a top without sleeves: the trunk of a Top, cut at the arm holes (|x| beyond xs at the heights ys), at the neck (its round opening and an own scoop), at the hem, and hollowed out so that every cut edge shows a thin wall"""
    ys, xs = np.array(ys, F32), np.array(xs, F32)
    def f(p):
        d = T.trunk(p) - T.folds(p)
        d = smax(d, T.hem_line(p) - p[:, 1], 0.007)
        d = smax(d, np.abs(p[:, 0]) - np.interp(p[:, 1], ys, xs), k)
        o, h = T.hole(p); c = smax(o, -0.055 - h, 0.006)
        if scoop is not None: c = np.minimum(c, scoop(p))
        d = smax(d, -c, 0.006)
        return smax(d, -(T.trunk(p) + th), 0.004)
    return f

def discs(C, f, r, h, cols=12):
    """round flat buttons at the points C on the surface f, r wide and standing h proud of it: a ready surface (an 11 mm button out of a grid of 2 mm comes out as a blob, and costs three times the triangles)"""
    V_, N_, T_ = [], [], []; w = 2 * np.pi * np.arange(cols) / cols
    for c in np.asarray(C, F32).reshape(-1, 3):
        g = np.array([(f((c + d)[None]) - f((c - d)[None]))[0] for d in np.eye(3, dtype=F32) * 0.004]); n = g / np.linalg.norm(g); a = np.cross((0, 1, 0), n); a /= np.linalg.norm(a); b = np.cross(n, a); ring = np.cos(w)[:, None] * a + np.sin(w)[:, None] * b; k = len(V_) * (3 * cols + 1)
        V_.append(np.concatenate([c + ring * r - n * 0.002, c + ring * r + n * h * 0.55, c + ring * r * 0.80 + n * h, (c + n * h)[None]])); N_.append(np.concatenate([ring, ring * 0.75 + n * 0.66, ring * 0.20 + n * 0.98, n[None]]))
        i = np.arange(cols); j = (i + 1) % cols; T_ += [k + np.concatenate([np.stack([o + i, o + j, o + cols + j], 1), np.stack([o + i, o + cols + j, o + cols + i], 1)]) for o in (0, cols)] + [k + np.stack([2 * cols + i, 2 * cols + j, np.full(cols, 3 * cols)], 1)]
    return np.concatenate(V_).astype(F32), np.concatenate(N_).astype(F32), np.concatenate(T_).astype(np.int32)

def box2(p, cx, cy, hx, hy):
    """distance to a flat box in the picture plane"""
    q = np.stack([np.abs(p[:, 0] - cx) - hx, np.abs(p[:, 1] - cy) - hy], 1)
    return np.linalg.norm(np.maximum(q, 0), axis=1) + np.minimum(np.maximum(q[:, 0], q[:, 1]), 0)

def tank(B):
    """a sleeveless top with wide arm holes and a scoop neck; the shoulders and arms stay bare, and under the arm holes and the scoop is the body's own skin"""
    T = Top(B, 0.0105, 0.704, sc(B, 0.0575, 0.0530, 0), 0.60, (1.164, nk(B, 0.0605), 0.40), flare=A(B, 0.010, 0.006), loose=A(B, 0.70, 0.40))
    T.body_folds(1.3)
    kx = A(B, 1.0, 0.90); ys = [0.80, 0.88, 0.94, 1.00, 1.06, 1.10, 1.14, 1.19]; xs = [x * kx for x in (0.20, 0.140, 0.119, 0.113, 0.109, 0.106, 0.103, 0.100)]
    rx = A(B, 0.070, 0.064)
    def scoop(p):
        s = np.sqrt((p[:, 0] / rx) ** 2 + (np.maximum(1.118 - p[:, 1], 0) / 0.078) ** 2) - 1
        return np.maximum(s * 0.07, -(p[:, 2] + 0.03))
    shell = sleeveless(T, ys, xs, scoop, th=0.0165)          # the wall at the arm holes and the scoop goes in under the skin: ending 1 mm over it (0.0095), its inner edge crossed the skin in a ragged line
    def rim(p):
        """the knitted edge of the scoop: a wide band, flush with the cloth and a hair proud of it, in the main colour with ribs of another tone"""
        s = scoop(p); return smax(smax(T.trunk(p) - 0.0030, np.abs(s + 0.011) - 0.0110, 0.003), np.maximum(0.015 - p[:, 2], -(T.trunk(p) + 0.004)), 0.003)
    def rt(p, n): return (0.84 + 0.16 * np.cos(np.arctan2(p[:, 0], 1.118 - p[:, 1]) * 95)).astype(F32)
    skin = lambda p: smax(smax(B.trunk(p), 0.76 - p[:, 1], 0.004), p[:, 1] - 1.16, 0.004)
    under = lambda p: (B.trunk(p) < -0.0015) & (p[:, 1] > 0.80)          # the shell's inner side, inside the body: not built
    # merge 3: what no picture shows (measured on both bodies: three outfits, ten moments, twelve directions): the skin in the cloth's wall and behind the hem's hollow, and the hollow's own inner side above the hem. Near the
    # arm holes and the scoop the old margin of 3.5 mm stays: a triangle there is seen beside the edge although its corners lie in the wall. Beside the shoulder straps nothing goes (one looked through the body there with
    # the arm up, both bodies), and on body b the hollow's front stays: it is seen through the arm hole from the side (a's is not). Measured again with 46 moments x 60 views, whole against cut
    hidden = lambda p: ((shell(p) < np.where(p[:, 1] < 0.955, -0.0016, -0.0035)) | (p[:, 1] < 0.797)) & ~((p[:, 1] > 1.070) & (np.abs(p[:, 0]) > 0.064))
    hollow = lambda p: (T.trunk(p) < -0.0080) & (p[:, 1] > 0.790) & (p[:, 1] < 0.925) & (p[:, 2] < A(B, 1.0, 0.030))
    return Item("top:tank", [Piece(shell, "top", "cloth", 4600, *ALL, 0.0040, parts=T.parts, tone=T.tone(0.012), inside=under, unseen=hollow),
                             Piece(rim, "top", "cloth", 900, (-0.15, 1.02, 0.0), (0.15, 1.16, 0.25), 0.0030, parts=only_trunk, tone=rt),
                             Piece(skin, "skin", "skin", 2500, (-0.20, 0.74, -0.22), (0.20, 1.17, 0.22), 0.0036, parts=only_trunk, unseen=hidden)], ["skin:torso"])

def vest(B):
    """a padded gilet over a long-sleeved shirt in the second colour: upright channels, a stand collar, a zip, big arm holes"""
    g = 0.0190; T = Top(B, g, 0.768, sc(B, 0.0680, 0.0640, 0.0490), 0.20, (1.164, 0.0690 * A(B, 1.0, 0.92), 0.40), flare=0.006, loose=A(B, 0.90, 0.66), nape=1.22)
    T.body_folds(0.5)
    I = Top(B, 0.0085, 0.738, sc(B, 0.0505, 0.0455, 0.0345), 1.92, (1.162, 0.0630 * A(B, 1.0, 0.92), 0.42), flare=0.004, loose=A(B, 0.62, 0.38))
    I.body_folds(0.8); I.cap_folds(0.8); I.elbow_folds(1.0); I.wrist_folds(0.9)
    kx = A(B, 1.0, 0.90); ys = [0.80, 0.88, 0.93, 0.99, 1.05, 1.10, 1.14, 1.19]; xs = [x * kx for x in (0.20, 0.150, 0.124, 0.120, 0.119, 0.118, 0.116, 0.112)]
    shell0 = sleeveless(T, ys, xs, None, th=0.0100)
    HALF, DEEP = 6.5, 0.0060                                                                        # channels from the middle of the front (a seam, under the zip) to the middle of the back (the middle of a channel); how far they bulge
    def around(p): return np.arctan2(p[:, 0], p[:, 2]) * (HALF / np.pi)
    def lines(p): return np.where((T.trunk(p) > -0.005) & (p[:, 1] > T.hem + 0.010) & (p[:, 1] < 1.140), 2 * around(p), -99.0)          # the mesh gets a row of corners on every seam and every crest, on the outer side
    def chan(p):
        """0 at a seam .. 1 in the middle of a channel: upright rings round the trunk"""
        return np.abs(np.sin(np.pi * around(p))) ** 0.75 * step(T.hem + 0.004, T.hem + 0.034, p[:, 1]) * step(1.150, 1.110, p[:, 1])
    def quilt(p): return shell0(p) - DEEP * chan(p)
    def tone(p, n): return np.clip(0.70 + 0.30 * chan(p), 0.4, 1.0).astype(F32) * T.tone(0.0)(p, n)
    def collar(p):
        c = V(0, 1.150, -0.034); ax = unit((0, 1, 0.30)); q = p - c; h = q @ ax; f = q - h[:, None] * ax; r = np.sqrt(f[:, 0] ** 2 + (f[:, 1] ** 2 + f[:, 2] ** 2) * 0.92); R0 = A(B, 0.0720, 0.0670); h = h + 0.30 * np.maximum(-q[:, 2], 0)
        d = np.sqrt(np.maximum(np.abs(r - (R0 + 0.02 * np.clip(h, 0, 0.05))) - 0.0050, 0) ** 2 + np.maximum(np.abs(h - 0.026) - 0.030, 0) ** 2) - 0.0080
        return smax(d, -np.maximum(T.raw(p) + 0.003, 0.0 - T.hole(p)[0] - 0.002), 0.004)
    def zip_():
        y = np.linspace(T.hem + 0.016, 1.126, 40); P = np.zeros((40, 3, 3), F32)
        for k, o in enumerate((-0.0040, 0.0, 0.0040)): P[:, k] = np.stack([np.full(40, o), y, np.full(40, 0.22)], 1)
        q = P.reshape(-1, 3).astype(F32)
        for _ in range(60): q[:, 2] -= np.clip(quilt(q) - 0.0012, -0.02, 0.02) * 0.8
        return sheet(q.reshape(40, 3, 3), 0.0036)
    def inner(p):
        """the shirt; under the padding its trunk is 5 mm slimmer: it lay half a millimetre inside the padding and bit through its lower edge at the back"""
        return I(p) + 0.005 * step(T.hem - 0.004, T.hem + 0.012, p[:, 1]) * step(-0.004, -0.024, np.abs(p[:, 0]) - np.interp(p[:, 1], ys, xs)) * step(1.130, 1.100, p[:, 1])
    wi = I.band(0.020, "top2", 420, over=-0.0020, deep=0.003)
    return Item("top:vest", [Piece(quilt, "top", "cloth", 3800, *ALL, 0.0036, parts=T.parts, tone=tone, lines=lines, e=0.0030),
                             Piece(inner, "top2", "cloth", 4400, *ALL, 0.0042, parts=I.parts, tone=I.tone(0.012)), wi,
                             Piece(collar, "top", "cloth", 900, (-0.2, 1.06, -0.2), (0.2, 1.30, 0.2), 0.0034, parts=only_trunk),
                             Piece(None, "extra2", "cloth", 0, *ALL, parts=only_trunk, mesh=zip_)], SLEEVES + ["skin:torso"])

def varsity(B):
    """a college jacket: wool body in the main colour, sleeves in the second, a striped knitted collar, knitted cuffs and hem, a row of snaps and a big letter on the chest"""
    g = 0.0205; T = Top(B, g, 0.722, sc(B, 0.0640, 0.0595, 0.0440), 1.92, (1.164, 0.0680 * A(B, 1.0, 0.92), 0.40), flare=0.008, loose=A(B, 0.80, 0.55), puff=0.006, blouse=(0.775, 0.055, 0.008), nape=1.20)
    T.body_folds(1.2); T.cap_folds(1.2); T.elbow_folds(1.2); T.wrist_folds(1.1)
    cc = V(0, 1.168, -0.034); cax = unit((0, 1, 0.34))
    def collar0(p, grow=0.0):
        q = p - cc; h = q @ cax; f = q - h[:, None] * cax; r = np.sqrt(f[:, 0] ** 2 + (f[:, 1] ** 2 + f[:, 2] ** 2) * 0.92); R0 = A(B, 0.0715, 0.0665); h = h + 0.30 * np.maximum(-q[:, 2], 0)
        d = np.sqrt(np.maximum(np.abs(r - (R0 + 0.04 * np.clip(h, 0, 0.05) + 0.0006 * np.cos(np.arctan2(p[:, 0], p[:, 2]) * 30))) - 0.0045, 0) ** 2 + np.maximum(np.abs(h - 0.024) - 0.032, 0) ** 2) - 0.0075 - grow
        return smax(d, -np.maximum(T.raw(p) + 0.003, 0.0 - T.hole(p)[0] - 0.002), 0.004), h
    # the rib collar: rings, cut at fixed heights along the collar's own axis, so that every band is a closed ring with a clean edge (the stripes are bands of two pieces)
    BANDS = [(-0.020, 0.011), (0.025, 0.038), (0.052, 0.075)]; STRIPES = [(0.011, 0.025), (0.038, 0.052)]
    def ring(bands, grow):
        def f(p):
            d, h = collar0(p, grow); s = np.full(len(p), FAR, F32)
            for lo, hi in bands: s = np.minimum(s, np.abs(h - 0.5 * (lo + hi)) - 0.5 * (hi - lo))
            return np.maximum(d, s)
        return f
    collar, stripes = ring(BANDS, 0.0), ring(STRIPES, 0.0010)
    Bt = snap(T.raw, [(0, y, 0.13) for y in (1.062, 1.000, 0.938, 0.876, 0.814, 0.752)]) + V(0, 0, 0.0016)
    def snaps(p):
        d = np.full(len(p), FAR, F32)
        for c in Bt: q = p - c; d = np.minimum(d, np.sqrt(np.maximum(np.sqrt(q[:, 0] ** 2 + q[:, 1] ** 2) - 0.0050, 0) ** 2 + np.maximum(np.abs(q[:, 2]) - 0.0010, 0) ** 2) - 0.0026)
        return d
    def seam(p): return smax(smax(smax(T.raw(p) - 0.0030, np.abs(p[:, 0]) - 0.0100, 0.003), np.maximum(p[:, 1] - 1.080, T.hem_line(p) + 0.004 - p[:, 1]), 0.003), np.maximum(0.02 - p[:, 2], -(T.raw(p) + 0.003)), 0.003)
    cx, cy = A(B, 0.053, 0.046), 1.000                                    # (near the middle: further out it runs round the chest's side and is cut off in the view from the front)
    def letter(p):
        """an F, felt, stands 4 mm off the chest"""
        f = np.minimum(np.minimum(box2(p, cx - 0.0153, cy, 0.0085, 0.0390), box2(p, cx + 0.0017, cy + 0.0308, 0.0255, 0.0082)), box2(p, cx - 0.0009, cy + 0.0025, 0.0200, 0.0078))
        return smax(smax(T.raw(p) - 0.0032, f, 0.0020), np.maximum(0.02 - p[:, 2], -(T.raw(p) + 0.004)), 0.003)
    def lt(p, n): return (0.90 + 0.10 * np.cos(p[:, 1] * 700 + p[:, 0] * 300)).astype(F32)
    w = T.waist(0.050, "top2", 1100, 0.0055, rib=0.0014)
    return Item("top:varsity", [T.main(tris=4700, paint=[T.raglan()]),
                                Piece(collar, "top2", "cloth", 1000, (-0.2, 1.06, -0.2), (0.2, 1.32, 0.2), 0.0025, parts=only_trunk),
                                Piece(stripes, "top", "cloth", 900, (-0.2, 1.06, -0.2), (0.2, 1.32, 0.2), 0.0025, parts=only_trunk),
                                Piece(seam, "top", "cloth", 300, (-0.05, 0.66, 0.0), (0.05, 1.10, 0.25), 0.0030, parts=only_trunk),
                                Piece(snaps, "top2", "shoe", 480, (-0.02, 0.72, 0.0), (0.02, 1.09, 0.26), 0.0016, parts=trunk_legs),
                                Piece(letter, "top2", "cloth", 700, (0.0, 0.92, 0.0), (0.16, 1.08, 0.25), 0.0028, parts=only_trunk, tone=lt),
                                w, T.band(0.050, "top", 700, over=-0.0050, deep=0.004, rib=0.0012)], SLEEVES + ["skin:torso"])

def cardigan(B):
    """an open knitted jacket with a chunky edge and a few big buttons, over a T-shirt in the second colour"""
    # Its lower edge is at 0.700, as a T-shirt's. It was a long one at first (0.655 and 0.660), made before the pleated skirt of M1b and its settled hang of M1c were there. That
    # skirt hangs out over the thighs' padded colliders from 0.785 down (the pad was 90 mm when this was measured; it is 55 now, sway.py), and below 0.69 it stood further out than any top can: with the edge at 0.655 it came through the knitted
    # band at both hips in every standing picture (up to 61 mm outside the band on body a and 53 on body b, 73 in the shift of weight; 0.685: 16, 0.695: 2, 0.700: 8 inside, which
    # is what the hoodie has). Width does not help: 30 mm more at the hips left it 47 mm outside. So the band is 44 mm high, not 56, the pockets are 12 mm less high and 10 mm further up, and the buttons closer.
    g = 0.0185; hem = 0.700; T = Top(B, g, hem, sc(B, 0.0640, 0.0590, 0.0440), 1.92, (1.164, 0.0680 * A(B, 1.0, 0.92), 0.40), flare=0.024, loose=A(B, 0.92, 0.70), puff=0.005, nape=1.22)
    T.body_folds(1.1); T.cap_folds(1.2); T.elbow_folds(1.2); T.wrist_folds(1.0)
    I = Top(B, 0.0085, 0.712, sc(B, 0.0505, 0.0470, 0), 0.62, (1.162, 0.0640 * A(B, 1.0, 0.92), 0.42), flare=0.004, loose=A(B, 0.62, 0.38)); I.body_folds(0.8)
    gapw = lambda y: 0.030 + 0.034 * step(1.15, 0.80, y)
    gapd = lambda p: np.maximum(np.abs(p[:, 0] - 0.004) - gapw(p[:, 1]), 0.02 - p[:, 2])
    def shell(p): return smax(smax(T(p), -gapd(p), 0.010), -smax(I.smooth(p) + 0.0025, 0.02 - p[:, 2], 0.01), 0.004)
    def inner(p): return smax(smax(I(p), -0.045 + 0.055 * step(1.10, 1.04, p[:, 1]) - p[:, 2], 0.01), np.abs(p[:, 0]) - 0.130, 0.01)          # the T-shirt's front, as far as the opening can show it; the rest of it, sleeves and all, is never seen
    def lining(p): return (T.raw(p) < -0.005) & (np.abs(p[:, 0] - 0.004) > gapw(p[:, 1]) + 0.040) & (p[:, 1] > hem + 0.030) & (p[:, 1] < 1.10)          # the jacket's inner side away from the opening: not built
    tt = T.tone(0.0)
    def knit(p, n): return (tt(p, n) * (1 - 0.09 * step(0.13, 0.115, np.abs(p[:, 0])) * (0.5 + 0.5 * np.cos(np.arctan2(p[:, 0], p[:, 2]) * 70)))).astype(F32)
    def edge(p):
        """the chunky rib along both edges of the opening"""
        u = np.abs(p[:, 0] - 0.004) - gapw(p[:, 1]); d = smax(T.raw(p) - 0.0050, np.abs(u - 0.0125) - 0.0200, 0.004)
        d = smax(d, np.maximum(0.02 - p[:, 2], -(T.raw(p) + 0.0045)), 0.003); return smax(d, np.maximum(T.hem_line(p) + 0.002 - p[:, 1], p[:, 1] - 1.16), 0.004)
    def et(p, n): return (0.86 + 0.14 * np.cos(p[:, 1] * 520)).astype(F32)
    neck = T.rib("top").f
    def backneck(p): return smax(neck(p), -gapd(p), 0.004)          # the rib around the neck, from one edge of the opening round the nape to the other
    xb = lambda y: 0.004 + gapw(y) + 0.0175
    band = lambda p: T.raw(p) - 0.0050
    Bt = snap(band, [(xb(y), y, 0.13) for y in (1.030, 0.938, 0.850, 0.764)])          # on the rib, not on the cloth under it; the scarf's ends hang down to between the first and the second
    def pocket(p):
        q = mirror(p); R = rot("z", A(B, 14, 8)); u = (q - V(A(B, 0.104, 0.090), 0.800, 0)) @ R; d = smax(smax(T.raw(p) - 0.0046, np.abs(u[:, 0]) - 0.0360, 0.004), np.abs(u[:, 1]) - 0.0340, 0.004)
        return smax(smax(d, 0.02 - p[:, 2], 0.004), -(T.raw(p) + 0.004), 0.003)
    w = T.waist(0.044, "top", 1400, 0.0050, rib=0.0014); wf = w.f; w.f = lambda p: smax(wf(p), -gapd(p), 0.006); w.parts = T.parts
    bd = T.band(0.050, "top", 700, over=-0.0050, deep=0.004, rib=0.0012)
    return Item("top:cardigan", [Piece(shell, "top", "cloth", 4400, *ALL, 0.0042, parts=T.parts, tone=knit, inside=lining),
                                 Piece(inner, "top2", "cloth", 1300, *ALL, 0.0044, parts=I.parts, tone=I.tone(0.012)), I.rib("top2", 900),
                                 Piece(edge, "top", "cloth", 1200, (-0.2, hem - 0.01, 0.0), (0.2, 1.17, 0.25), 0.0034, parts=T.parts, tone=et),
                                 Piece(backneck, "top", "cloth", 900, (-0.12, 1.08, -0.22), (0.12, 1.26, 0.14), 0.0024, parts=only_trunk),
                                 Piece(None, "top2", "shoe", 0, *ALL, parts=T.parts, mesh=lambda: discs(Bt, band, 0.0118, 0.0030)),
                                 Piece(pocket, "top", "cloth", 360, (-0.2, 0.70, 0.0), (0.2, 0.90, 0.25), 0.0030, parts=T.parts), w, bd], SLEEVES + ["skin:torso"])

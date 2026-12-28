# Things on the head: glasses, headphones. They follow the head's own shape, so they fit both heads.
import numpy as np
from sdf import *
from wear import *
from body import EYE_X, EYE_Y

def glasses(B):
    H = B.head
    def f(p):
        d = np.full(len(p), FAR, F32)
        for m in (1, -1):
            c = V((EYE_X + 0.001) * m, EYE_Y + 0.002, 0.1530); R = rot("y", 17 * m) @ rot("x", -4); u = (p - c) @ R; u[:, 1] -= 0.10 * (u[:, 0] * m)
            e = (np.abs(u[:, 0] / 0.0470) ** 3 + np.abs(u[:, 1] / 0.0330) ** 3) ** (1 / 3); g = np.hypot((e - 1) * 0.037, np.maximum(np.abs(u[:, 2]) - 0.0016, 0)) - (0.0042 + 0.0016 * step(0, 0.03, u[:, 1])); d = np.minimum(d, g)
            d = np.minimum(d, tube(p, [(0.112 * m, EYE_Y + 0.014, 0.137), (0.144 * m, EYE_Y + 0.017, 0.108), (0.1625 * m, EYE_Y + 0.018, 0.055), (0.1665 * m, EYE_Y + 0.021, 0.005), (0.1590 * m, EYE_Y + 0.020, -0.026), (0.1440 * m, EYE_Y + 0.016, -0.046)], (0.0048, 0.0046, 0.0042, 0.0040, 0.0040, 0.0038), 5, 0.05))
        return np.minimum(d, tube(p, [(-0.022, EYE_Y + 0.010, 0.1610), (0, EYE_Y + 0.018, 0.1640), (0.022, EYE_Y + 0.010, 0.1610)], (0.0044, 0.0040, 0.0044), 5, 0.05))
    return Item("extra:glasses", [Piece(f, "extra2", "shoe", 1500, (-0.22, EYE_Y - 0.09, -0.08), (0.22, EYE_Y + 0.09, 0.24), 0.0026, head="head")])
def headphones(B):
    """cups in three sizes (hair.PHONES) and seven bands (hair.BANDS): a band is a smooth arc that rests on the hairs it is for, a little pressed in; every hair hides what does not fit it"""
    import hair
    C, A = B.head.C, np.radians(np.arange(0, 101, 5)); h = A[1]
    def reach(names):
        """how far the hair (or the skull) reaches from the middle of the head where a band lies, the wider one of both sides: angle from the crown -> radius"""
        fs = [B.head.skull] + [getattr(hair, n)(B).pieces[0].f for n in names]; r = np.full(len(A), 0.10); t = np.linspace(0.36, 0.10, 261).astype(F32)
        for k, a in enumerate(A):
            for m in (1, -1):
                for z in (-0.024, -0.016, -0.008): p = np.stack([m * t * np.sin(a), C[1] + t * np.cos(a), np.full(len(t), z)], 1).astype(F32); on = np.where(np.minimum.reduce([f(p) for f in fs]) < 0)[0]; r[k] = max(r[k], t[on[0]] if len(on) else 0.10)
        return r
    def arc(R, cx, press, rad=0.0100):
        """the middle of the band: the tight line over everything, softened, then set down until it is pressed in by `press` at one place; it ends in the cup"""
        r = R.copy(); r[-1] = np.hypot(cx, 1.452 - C[1])
        for _ in range(400): r[1:-1] = np.maximum(r[1:-1], 2 * r[:-2] * r[2:] * np.cos(h) / (r[:-2] + r[2:])); r[0] = max(r[0], r[1] * np.cos(h))
        for _ in range(5): q = np.concatenate([[r[1]], r, [2 * r[-1] - r[-2]]]); r = q[:-2] * .25 + q[1:-1] * .5 + q[2:] * .25
        k = A <= np.radians(75); r = r + (np.max((R + rad - press - r)[k])) * (1 - step(np.radians(75), np.radians(98), A)); a = np.radians(np.linspace(-84, 84, 25)); x = np.interp(np.abs(a), A, r)
        return [(-cx, 1.452, -0.016)] + [(float(q * np.sin(b)), float(C[1] + q * np.cos(b)), -0.016) for q, b in zip(x, a)] + [(cx, 1.452, -0.016)]
    def cup(p, cx): return np.minimum(ell(p, (cx + 0.008, 1.416, -0.016), (0.022, 0.050, 0.044)), ell(p, (-cx - 0.008, 1.416, -0.016), (0.022, 0.050, 0.044)))
    def pad(p, cx): return np.minimum(torus(p, (cx - 0.008, 1.415, -0.016), 0.032, 0.0150, (1, 0, 0), 1.0), torus(p, (-cx + 0.008, 1.415, -0.016), 0.032, 0.0150, (1, 0, 0), 1.0))
    P = []; z = (-0.30, 1.30, -0.14), (0.30, 1.86, 0.14); W = reach(hair.PHONES["wide"]); CX = {"close": 0.1715, "mid": 0.1790, "wide": float(np.interp(np.radians(96), A, W)) + 0.015, "huge": float(np.interp(np.radians(96), A, reach(hair.PHONES["huge"]))) + 0.015}
    for tag, names in hair.BANDS.items():          # not everything counts: over the bun's knot and messy's tufts no band would fit, they stand out over it
        R = reach(()) + 0.0015 if tag == "close-bare" else np.maximum(reach(("tail",)), reach(("bun",)) * (A > np.radians(18))) if tag == "close-tied" else W if tag == "wide" else reach(("sweep",)) if tag == "mid-high" else reach(names)
        pts = arc(R, CX[tag.split("-")[0]], {"mid-full": 0.0060, "close-tied": 0.0060, "close-bare": 0.0020}.get(tag, 0.0035))
        def band(p, pts=pts): return tube(p, pts, [0.0100] * len(pts), 3, 0.08)
        P.append(Piece(band, "extra2|" + tag, "shoe", 440, *z, 0.004, head="head", unseen=lambda p, cx=CX[tag.split("-")[0]]: cup(p, cx) < -0.0015))
    for tag, cx in CX.items():
        def cups(p, cx=cx): return cup(p, cx)
        def pads(p, cx=cx): return pad(p, cx)
        P += [Piece(cups, "extra|" + tag, "shoe", 420, *z, 0.004, head="head", unseen=lambda p, cx=cx: np.minimum(pad(p, cx), B.head.skull(p)) < -0.0015), Piece(pads, "extra2|" + tag, "cloth", 420, *z, 0.004, head="head", unseen=lambda p, cx=cx: np.minimum(cup(p, cx), B.head.skull(p)) < -0.0015)]
    return Item("extra:headphones", P)

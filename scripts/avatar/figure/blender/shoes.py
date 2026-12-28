# Shoes, in the frame of a foot: x outwards, y up from the floor, z along the foot from under the ankle.
import numpy as np
from sdf import *
from wear import *

class Shoe:
    def __init__(s, B, G=1.0, short=0.91, high=1.13): s.B, s.G, s.short, s.high, s.mid = B, G * A(B, 1.05, 0.95), short, high, {}; s.lo, s.hi = (-0.34, -0.01, -0.18), (0.34, 0.30, 0.30)
    def local(s, p, sd, m):
        H, F = s.B.rig.M[sd + "Foot"], s.B.rig.R[sd + "Foot"]; q = ((p - V(H[0], 0, H[2])) @ F) / s.G; q[:, 0] *= m; q[:, 2] /= s.short; q[:, 1] /= 1 + (s.high - 1) * step(0.010, 0.045, q[:, 1]); return q
    def both(s, g, far=FAR):
        def f(p):
            d = np.full(len(p), far, F32)
            for sd, m in SIDES:
                on = p[:, 0] * m > -0.02
                if on.any(): d[on] = np.minimum(d[on], g(s.local(p[on], sd, m)) * (s.G if far == FAR else 1))
            return d
        return f
    def foot(s, q, grow=0.0):                              # seen from above: heel, middle, ball, toes
        q = q.copy(); q[:, 1] = 0; a = smin(cone(q, (0.000, 0, -0.031), (0.004, 0, 0.030), 0.0390 + grow, 0.0405 + grow), cone(q, (0.004, 0, 0.030), (0.008, 0, 0.100), 0.0405 + grow, 0.0520 + grow), 0.03)
        return smin(a, cone(q, (0.008, 0, 0.100), (-0.002, 0, 0.158), 0.0520 + grow, 0.0430 + grow), 0.03)
    def toe(s, z): return 0.011 * step(0.095, 0.205, z) ** 1.5             # the tip stands off the floor a little
    def leg(s, y):
        """where the leg's middle is (x, z) at a height of the shoe's frame: the legs stand apart, so it is not over the ankle"""
        if y not in s.mid:
            H = s.B.rig.M["leftFoot"]; g = np.linspace(-0.07, 0.07, 57); x, z = np.meshgrid(g, g); p = np.stack([H[0] + x.ravel(), np.full(x.size, y * s.G * (1 + (s.high - 1) * step(0.010, 0.045, y))), H[2] + z.ravel()], 1).astype(F32)
            q = s.local(p[s.B.leg(p, "left") < 0].mean(0, keepdims=True), "left", 1)[0]; s.mid[y] = float(q[0]), float(q[2])
        return s.mid[y]
    def rim(s, y, dy=0.0): x, z = s.leg(y); return x, y + dy, z            # the middle of the opening at a height
    def upper(s, q, top=0.104, r=0.0400, ring=0.0090, low=0.0, dish=True):
        """the closed upper with a padded edge around the leg; the opening is a shallow bowl (no thin walls that could tear)"""
        d = smin(ell(q, (0.003, 0.034, 0.118), (0.0500, 0.0390, 0.0820)), ell(q, (0.000, 0.048, -0.016), (0.0410, 0.0580, 0.0545)), 0.05)
        d = smin(d, cone(q, (0.003, 0.048, 0.085), (0.001, 0.086 - low, 0.018), 0.0400, 0.0380), 0.035)
        d = smin(d, cone(q, (0.001, 0.066, -0.010), s.rim(max(0.092, top - 0.004)), 0.0410, r), 0.03)
        d = smax(d, s.foot(q, -0.0030), 0.014) if top < 0.12 else smax(d, smin(s.foot(q, -0.0030), smax(cone(q, (0.0, 0.10, -0.012), s.rim(top), 0.050, r + 0.004), 0.09 - q[:, 1], 0.01), 0.02), 0.014)
        d = smax(d, plane(q, s.rim(top), (0, 1, -0.16)), 0.007); d = smax(d, 0.016 - q[:, 1], 0.005)
        if ring: d = smin(d, torus(q, s.rim(top, -0.0015), r - ring * 0.45, ring, (0, 1, -0.16), 0.85), 0.005)
        return smax(d, -ell(q, s.rim(top, 0.010), (r - ring * 1.15, 0.017, r - ring * 1.15)), 0.004) if dish else d
    def sole(s, q, h=0.0270, grow=0.0020, heel=0.006):
        y = q[:, 1] - s.toe(q[:, 2]); hh = h + heel * step(0.06, -0.06, q[:, 2]); e = s.foot(q, grow) + 0.06 * np.maximum(y - 0.012, 0) * step(0.10, -0.06, q[:, 2])
        return smax(e, np.abs(y - hh / 2) - hh / 2, 0.008)
    def on(s, up, lift, *g):
        """a layer that lies on the upper: up to `lift` above it, inside the shapes g"""
        def f(q):
            u = up(q); d = u - lift
            for x in g: d = smax(d, x(q), 0.003)
            return smax(d, -(u + 0.004), 0.002)
        return f
    def lace(s, up, rows, r=0.0046, lift=0.0012):
        """bars across the instep, put onto the upper: (y, z) near it, half the width"""
        L = []
        for y, z, w in rows:
            x = np.linspace(-1, 1, 7); L.append(project(lambda p: up(p) - lift, np.stack([0.002 + x * w, np.full(7, y) - 0.10 * w * x * x, np.full(7, z) - 0.06 * w * x * x], 1).astype(F32), 14, 0.02))
        def f(q):
            d = np.full(len(q), FAR, F32)
            for c in L: d = np.minimum(d, tube(q, c, [r * 0.72, r, r * 1.04, r * 1.06, r * 1.04, r, r * 0.72], 3, 0.05))
            return d
        f.mid = [c[3] for c in L]; return f
    def bow(s, c, size=1.0):
        """two loops and two ends at a place on the instep"""
        def f(q):
            d = ell(q, c + V(0, 0.002, 0.002), V(0.0062, 0.0052, 0.0052) * size)
            for m in (1, -1):
                d = np.minimum(d, tube(q, [c + V(a * m, b, e) * size for a, b, e in ((0.001, 0.001, 0.002), (0.013, 0.0065, 0.004), (0.025, 0.000, 0.003), (0.022, -0.0075, 0.004), (0.004, 0.000, 0.004))], [0.0036 * size] * 5, 4, 0.05)); d = np.minimum(d, tube(q, [c + V(a * m, b, e) * size for a, b, e in ((0.001, 0.000, 0.003), (0.009, -0.010, 0.008), (0.012, -0.020, 0.011))], [0.0034 * size, 0.0034 * size, 0.0028 * size], 4, 0.05))
            return d
        return f
    def sock(s, y0, y1, up, top, over=0.0036, slot="shoe2|shaft", tris=420, roll=0.0, under=()):
        """a sock around the bare leg that looks out of the shoe (under the rim it stays inside the shoe); gone under long trousers. Only its outer side is built; the skin under it is hidden (zones of make.py: 9 mm under its upper edge)"""
        leg = lambda p: np.minimum(s.B.leg(p, "left"), s.B.leg(p, "right")); full = lambda q: up(q, False)               # up None: no edge to stay inside of
        def f(p):
            d = np.full(len(p), FAR, F32)
            for sd, m in SIDES:
                o = s.B.leg(p, sd) - over - 0.0008 * np.cos((p[:, 1] - y0) * 2 * np.pi / 0.0115) - roll * bump(p[:, 1], y1 - 0.010, 0.016); o = smax(smax(o, np.abs(p[:, 1] - (y0 + y1) / 2) - (y1 - y0) / 2, 0.005), -(o + 0.012), 0.003)
                on = (o < 0.02) & (up is not None)
                if on.any(): q = s.local(p[on], sd, m); o[on] = smax(o[on], np.minimum(full(q) + 0.0030, -0.0040 - plane(q, s.rim(top), (0, 1, -0.16))) * s.G, 0.002)
                d = np.minimum(d, o)
            return d
        return Piece(f, slot, "cloth", tris, s.lo, s.hi, 0.0024, inside=lambda p: leg(p) < -0.0035, unseen=s.buried(*under) if under else None)
    def buried(s, *g, by=0.0015):
        """wear.Piece's unseen: what lies at least `by` deep inside the shapes g (functions in the foot's frame) of the same shoe"""
        f = s.both(lambda q: np.minimum.reduce([x(q) for x in g])); return lambda p: f(p) < -by
    def pc(s, g, slot, tris, h=0.0035, kind="shoe", paint=(), tone=None, under=()): return Piece(s.both(g), slot, kind, tris, s.lo, s.hi, h, paint=paint, tone=tone, unseen=s.buried(*under) if under else None)
    def at(s, g): return s.both(g, 9.0)
    def tone_of(s, g):
        """a tone function from a function of the foot's frame (what the pieces' tone is given are world points)"""
        def f(p, n):
            out = np.ones(len(p), F32)
            for sd, m in SIDES:
                on = p[:, 0] * m > -0.02
                if on.any(): out[on] = g(s.local(p[on], sd, m))
            return out
        return f
dark = lambda k: (lambda p, n: np.full(len(p), k, F32))
def tongue(s, up, z0, z1, w0, w1, lift=0.0014): return s.on(up, lift, lambda q: np.abs(q[:, 0] - 0.002) - w0 - (w1 - w0) * np.clip((q[:, 2] - z0) / (z1 - z0), 0, 1), lambda q: np.maximum(z0 - q[:, 2], q[:, 2] - z1), lambda q: 0.050 - q[:, 1])
def sneakers(B):
    """short, high and round, with five rows of laces, a padded collar, a sock"""
    s = Shoe(B); up = lambda q, dish=True: s.upper(q, 0.104, dish=dish); cap = s.on(up, 0.0022, lambda q: plane(q, (0, 0.030, 0.152), (0, 0.46, -1)), lambda q: 0.019 - q[:, 1])
    L = s.lace(up, ((0.066, 0.124, 0.0190), (0.074, 0.107, 0.0205), (0.082, 0.090, 0.0215), (0.091, 0.073, 0.0220), (0.100, 0.056, 0.0220))); knot = s.bow(L.mid[-1] + V(0, 0.0052, -0.004))
    flank = s.on(up, 0.0022, lambda q: np.abs((q[:, 2] - 0.028) * 0.80 + (q[:, 1] - 0.058) * 0.60) - 0.0085, lambda q: np.abs(q[:, 1] - 0.058) - 0.024, lambda q: 0.018 - q[:, 0])          # a slanted bar on the outer side, our own sign
    heel = s.on(up, 0.0024, lambda q: np.abs(q[:, 0]) - 0.0130, lambda q: np.abs(q[:, 1] - 0.066) - 0.030, lambda q: q[:, 2] + 0.034)
    line_ = s.at(lambda q: q[:, 1] - s.toe(q[:, 2]) - 0.0185)
    return Item("shoes:sneakers", [s.pc(up, "shoe", 1500, tone=dark(0.96), under=(s.sole, cap)), s.pc(s.sole, "shoe2", 900, 0.0030, paint=[(line_, -0.0024, 0.0024, "shoe3")], under=(up,)), s.pc(cap, "shoe", 520, 0.0020, tone=dark(0.80), under=(up, s.sole)), s.pc(tongue(s, up, 0.046, 0.130, 0.0225, 0.0185), "shoe", 300, 0.0028, "cloth", tone=dark(0.66), under=(up,)),
                                   s.pc(L, "shoe2", 560, 0.0024, under=(up,)), s.pc(knot, "shoe2|shaft", 360, 0.0022), s.pc(flank, "shoe3", 220, 0.0026, under=(up,)), s.pc(heel, "shoe3", 180, 0.0026, under=(up,)), s.sock(0.090, 0.170, up, 0.104, 0.0034, roll=0.0022, under=(up,))], ["skin:feet", "skin:heels", "skin:ankles"])

def boots(B):
    """tall laced boots: a long shaft, laces up it, a heavy toe cap and a chunky lugged sole"""
    s = Shoe(B, 1.03, 0.93, 1.10); r = A(B, 0.0485, 0.0455); T = 0.186; up = lambda q, dish=True: s.upper(q, T, r, 0.0090, -0.012, dish)
    cap = s.on(up, 0.0050, lambda q: plane(q, (0, 0.030, 0.118), (0, 0.52, -1)), lambda q: 0.034 - q[:, 1])
    rows = [(0.074, 0.110, 0.0190), (0.083, 0.090, 0.0205), (0.093, 0.070, 0.0210)]; rows2 = [(0.108, 0.048, 0.0205)] + [(y, s.leg(y)[1] + 0.036, 0.0185) for y in (0.126, 0.142, 0.158, 0.172)]
    L = s.lace(up, rows); L2 = s.lace(up, rows2)
    heel = lambda q: smax(smax(s.foot(q, 0.0060), np.abs(q[:, 1] - 0.024) - 0.024, 0.005), q[:, 2] + 0.012, 0.004)
    def lug(q):
        a = np.arctan2(q[:, 0], q[:, 2] - 0.050); return 0.5 + 0.5 * np.tanh(3.5 * np.cos(a * 22))
    def sole(q):
        e = s.sole(q, 0.036, 0.0050, 0.0); return smax(e, -(np.maximum(q[:, 1] - 0.012, np.maximum(q[:, 2] - 0.050, -0.010 - q[:, 2]))), 0.003)
    ltone = s.tone_of(lambda q: (1.0 - 0.40 * lug(q) * step(0.026, 0.020, q[:, 1]) * step(0.004, 0.010, q[:, 1])).astype(F32))
    base = lambda q: np.minimum(sole(q), heel(q))
    cut_ = s.both(lambda q: q[:, 1]); edge_ = s.both(lambda q: plane(q, s.rim(T - 0.013), (0, 1, -0.16)))
    it = Item("shoes:boots", [s.pc(up, "shoe", 2200, paint=[(cut_, 0.098 * s.G, 0.34, "shoe|shaft"), (edge_, 0.0, 0.2, "shoe2|shaft")], under=(base, cap)), s.pc(base, "shoe3", 1500, 0.0032, tone=ltone, under=(up,)), s.pc(cap, "shoe", 640, 0.0022, tone=dark(0.82), under=(up, base)), s.pc(tongue(s, up, 0.060, 0.120, 0.0235, 0.0185), "shoe", 220, 0.0028, "cloth", tone=dark(0.62), under=(up,)),
                                s.pc(L, "shoe2", 360, 0.0022, under=(up,)), s.pc(L2, "shoe2|shaft", 520, 0.0022, under=(up,)), s.sock(0.176, 0.268, up, T, 0.0034, tris=700, roll=0.0022, under=(up,))], ["skin:feet", "skin:heels", "skin:ankles", "skin:calves"])
    it.pieces[0].unseen = (lambda h: lambda p: h(p) & ~((p[:, 1] > 0.050) & (p[:, 2] > 0.088)))(it.pieces[0].unseen); it.pieces[3].unseen = None          # merge 3: under long trousers the shaft is hidden, and from behind and below one looks over the ankle's edge at the inner side of the tongue and of the toe
    return it

def loafers(B):
    """low shoes to slip into"""
    s = Shoe(B, 0.98, 0.93, 1.10); up = lambda q, dish=False: s.upper(q, 0.088, 0.0400, 0.0055, 0.016, dish=False)
    bowl = lambda q: ell(q, (0.000, 0.102, 0.010), (0.0320, 0.0230, 0.0560), rot("x", -6))
    top = lambda q: smax(up(q), -bowl(q), 0.0045)
    band = s.on(up, 0.0034, lambda q: np.abs(q[:, 2] - 0.094 - 0.10 * (q[:, 1] - 0.06)) - 0.0120, lambda q: 0.036 - q[:, 1])
    seam = s.on(up, 0.0026, lambda q: np.abs(ell(q, (0.002, 0.066, 0.118), (0.0335, 0.05, 0.046))) - 0.0026, lambda q: 0.050 - q[:, 1])
    heel = lambda q: smax(smax(s.foot(q, 0.0006), np.abs(q[:, 1] - 0.015) - 0.015, 0.004), q[:, 2] + 0.004, 0.003)
    return Item("shoes:loafers", [s.pc(top, "shoe", 1900, paint=[(s.at(lambda q: bowl(q) - 0.0030), -9.0, 0.0, "shoe2")]), s.pc(lambda q: np.minimum(s.sole(q, 0.0150, 0.0024, 0.0), heel(q)), "shoe3", 760, 0.0032), s.pc(band, "shoe2", 420, 0.0022), s.pc(seam, "shoe", 620, 0.0017, tone=dark(0.66)), s.sock(0.062, 0.110, None, 0, 0.0030, tris=520)], ["skin:feet", "skin:heels"])

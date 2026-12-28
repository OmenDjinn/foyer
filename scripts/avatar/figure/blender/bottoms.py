# Bottoms: jeans, joggers, shorts, skirt. Modelled on the standing legs (a little apart).
import numpy as np
from sdf import *
from wear import *

LEGS = ["skin:hips", "skin:upperthighs", "skin:thighs", "skin:shins", "skin:calves", "skin:ankles", "skin:heels", "skin:torso", "shoes/shaft"]
class Legs:
    """r: radii at the hip, half way down the thigh, at the knee, half way down the shin, at the hem; hem: height of the lower edge; top: upper edge"""
    def __init__(s, B, r, hem, top=0.792, crotch=0.020, back=0.0, rise=0.0, grow=0.0075, low=0.012):
        b = B.b; s.B, s.r, s.hem, s.crotch, s.top, s.back, s.rise = B, r, hem, crotch, top, back, rise; s.folds = Folds()
        s.L = B.loft.grown(grow); s.lines = {}
        for sd, m in SIDES:
            S, E, H = B.leg_line(sd); L = lambda a, c, t, z=0.0: a + (c - a) * t + V(0, 0, z); d = unit(H - E); F = H + d * (0.086 - low)
            s.lines[sd] = np.column_stack([np.array([S + V(0, 0.012, -0.004), L(S, E, 0.5, -0.002), E + V(0, 0, 0.003), L(E, H, 0.48, -0.008), H + V(0, 0, -0.004), F + V(0, 0, -0.004)], F32), np.array([r[0], r[1], r[2], r[3], (r[3] + 2 * r[4]) / 3, r[4]], F32)])
    def leg(s, p, sd, grow=0.0):
        c = s.lines[sd]; return tube(p, c[:, :3], c[:, 3] + grow, 5, 0.5)
    def axis(s, sd, y):
        """middle and radius of a trouser leg at a height"""
        c = spline(s.lines[sd], 8); i = np.argsort(c[:, 1]); return np.array([np.interp(y, c[i, 1], c[i, k]) for k in (0, 1, 2)]), float(np.interp(y, c[i, 1], c[i, 3]))
    def hem_line(s, p): return s.hem + s.rise * step(-0.03, 0.06, p[:, 2] - 0.0) + 0.0
    def smooth(s, p):
        d = s.L(p, 0.0, 0.648, s.top, 0.026); return smin(d, smin(s.leg(p, "left"), s.leg(p, "right"), 0.010), s.crotch)
    def raw(s, p):
        return s.smooth(p) - s.folds(p)
    def __call__(s, p):
        d = smax(s.raw(p), s.hem_line(p) - p[:, 1], 0.006)
        for sd, m in SIDES: d = smax(d, -smax(s.leg(p, sd, -0.0095), p[:, 1] - s.hem_line(p) - 0.020, 0.006), 0.004)
        return d
    def fold(s, pts, amp, w, e0=0.35, e1=0.65, lips=1.25): s.folds.add(snap(s.smooth, pts), amp, w, e0, e1, lips)
    def mid(s, p):
        """z of the middle of the leg at a point's height"""
        c = s.lines["left"]; return np.interp(p[:, 1], c[::-1, 1], c[::-1, 2]).astype(F32)
    def midx(s, p): c = s.lines["left"]; return np.interp(p[:, 1], c[::-1, 1], c[::-1, 0]).astype(F32)
    def ring(s, sd, y, a0, a1, amp, w, dy=0.0):
        """a fold around one leg: from angle a0 to a1 (0 = front, 90 = outer side), dy: how much higher it ends"""
        m = 1 if sd == "left" else -1; pts = []
        for k in np.linspace(0, 1, 6):
            c, r = s.axis(sd, y + dy * (k - 0.5)); a = np.radians(a0 + (a1 - a0) * k); pts.append(c + np.array([np.sin(a) * m * r, 0, np.cos(a) * r]))
        s.fold(pts, amp, w, 0.4, 0.6)
    def hip_folds(s, k=1.0):
        """the pull from the crotch over the thighs, front and back"""
        for m in (1, -1):
            j = 1.0 if m > 0 else 0.80
            s.fold([(.010 * m, .664, .11), (.052 * m, .688, .11), (.112 * m, .704, .08)], .0058 * k * j, .0130); s.fold([(.012 * m, .646, .11), (.060 * m, .650, .11), (.124 * m, .652, .08)], .0062 * k, .0140)
            s.fold([(.022 * m, .622, .11), (.066 * m, .606, .11), (.112 * m, .584, .07)], .0052 * k * j, .0150)
            s.fold([(.008 * m, .640, -.12), (.062 * m, .622, -.12), (.124 * m, .630, -.08)], .0074 * k, .0150); s.fold([(.026 * m, .608, -.11), (.072 * m, .588, -.11), (.122 * m, .586, -.07)], .0056 * k * j, .0150)
    def knee_folds(s, k=1.0):
        """bent cloth behind the knee, one slanted crease over and under the kneecap, a long one down the shin; different on both sides"""
        for sd, m in SIDES:
            j = 0.0 if m > 0 else 0.012
            s.ring(sd, .350 + j, -85, 60, .0068 * k, .0150, 0.030 * m); s.ring(sd, .432 - j, -80, 40, .0054 * k, .0165, -0.036)
            s.ring(sd, .410 + j, 105, 255, .0078 * k, .0145, 0.018); s.ring(sd, .372 + j, 100, 250, .0088 * k, .0140, -0.020); s.ring(sd, .330 + j, 110, 250, .0064 * k, .0150, 0.030)
            s.ring(sd, .285, 30, 165, .0054 * k, .0190, 0.11); s.ring(sd, .262 + j, -160, -40, .0054 * k, .0190, 0.10); s.ring(sd, .510 + j, 100, 220, .0048 * k, .0190, 0.08); s.ring(sd, .52 - j, -70, 30, .0040 * k, .0200, 0.09)
    def hem_folds(s, k=1.0):
        """trousers that stand on the shoes fall into a few large folds over them"""
        for sd, m in SIDES:
            j = 0.0 if m > 0 else 0.008
            for y, a0, a1, am, dy, w in ((s.hem + .050 + j, -110, 70, .0105, .024, .0165), (s.hem + .094 - j, -70, 115, .0100, -.030, .0165), (s.hem + .140 + j, -115, 40, .0074, .034, .0165), (s.hem + .190, -40, 120, .0052, -.040, .0180),
                                         (s.hem + .064, 110, 265, .0090, .020, .0160), (s.hem + .112 + j, 100, 235, .0080, -.030, .0160), (s.hem + .160, 130, 270, .0056, .030, .0170)): s.ring(sd, y, a0, a1, am * k, w, dy * m)
    def shade(s, seam=0.0, base=0.88, depth=0.28):
        """furrows darker, crests a little lighter; a line over the hem"""
        def f(p, n):
            out = base + depth * np.clip(s.folds(p) / 0.0060, -1.3, 0.45)
            if seam: out = out * (1 - 0.20 * np.exp(-((p[:, 1] - s.hem_line(p) - seam) / 0.0028) ** 2))
            return np.clip(out, 0.35, 1.0)
        return f
    def main(s, tris=6400, paint=(), tone=None, h=0.0045): return Piece(s, "bottom", "cloth", tris, (-0.34, s.hem - 0.04, -0.24), (0.34, 0.84, 0.26), h, foot=False, paint=paint, tone=tone)
    def edge(s, h, slot="bottom2"): return [(lambda p: np.where(p[:, 1] < 0.6, p[:, 1], -9.0), s.hem - 0.05, s.hem + h, slot)]
    def cuff(s, half, slot="bottom2", tris=900, over=0.0016, thick=0.002, rib=0.0):
        def f(p):
            d = np.full(len(p), FAR, F32)
            for sd, m in SIDES:
                c, r = s.axis(sd, s.hem + half); q = p - c.astype(F32); o = np.sqrt(q[:, 0] ** 2 + q[:, 2] ** 2)
                if rib: o = o - rib * np.cos(np.arctan2(q[:, 0], q[:, 2]) * 24)
                d = np.minimum(d, np.sqrt(np.maximum(np.abs(o - r - over) - thick, 0) ** 2 + np.maximum(np.abs(q[:, 1]) - half * 0.80, 0) ** 2) - half * 0.40)
            return d
        return Piece(f, slot, "cloth", tris, (-0.34, s.hem - 0.04, -0.2), (0.34, s.hem + 0.12, 0.24), 0.0035, foot=False)

def denim(L, fade=1.0):
    """worn places: lighter on the thighs and knees and on the folds' crests; darker seams at the sides and at the inside"""
    g = L.shade(0.0, 0.76, 0.28)
    def f(p, n):
        out = g(p, n); y = p[:, 1]
        for sd, m in SIDES:
            c = L.lines[sd]; x = np.interp(y, c[::-1, 1], c[::-1, 0]); r = np.interp(y, c[::-1, 1], c[::-1, 3]); u = (p[:, 0] - x) / r; on = p[:, 0] * m > 0
            w = np.exp(-(u / 0.50) ** 2) * (n[:, 2] > 0) * (0.26 * bump(y, 0.50, 0.15) + 0.24 * bump(y, 0.375, 0.10) + 0.10 * bump(y, 0.24, 0.16)) + np.exp(-(u / 0.6) ** 2) * (n[:, 2] < 0) * (0.18 * bump(y, 0.58, 0.16) + 0.10 * bump(y, 0.30, 0.16))
            out = np.where(on, out + w * fade, out)
            seam = np.abs(p[:, 2] - np.interp(y, c[::-1, 1], c[::-1, 2])); out = np.where(on & (y < 0.62) & (np.abs(u) > 0.75), out * (1 - 0.26 * np.exp(-(seam / 0.0055) ** 2)), out)
        return np.clip(out, 0.3, 1.0)
    return f
def line_at(L, h, w=0.0013): return (lambda p: np.where(p[:, 1] < 0.5, p[:, 1] - L.hem_line(p), -9.0), h - w, h + w, "bottom2")
def poly(p, pts):
    """distance in the picture plane (x, y) to a line through points"""
    pts = np.asarray(pts, F32); best = np.full(len(p), 9.0, F32)
    for a, b in zip(pts, pts[1:]):
        ba = b - a; q = p[:, :2] - a; h = np.clip(q @ ba / float(ba @ ba), 0, 1); best = np.minimum(best, np.linalg.norm(q - h[:, None] * ba, axis=1))
    return best
def front(f): return lambda p: f(p) + 9.0 * (p[:, 2] < 0.015)
def back(f): return lambda p: f(p) + 9.0 * (p[:, 2] > -0.015)
def shell(L, region, t=0.004, under=0.003):
    """a layer on the cloth: up to t above it, inside the region (a function, negative inside)"""
    return lambda p: smax(smax(L.raw(p) - t, region(p), 0.003), -(L.raw(p) + under), 0.003)
def band(y0, y1): return lambda p: np.abs(p[:, 1] - (y0 + y1) / 2) - (y1 - y0) / 2
def jeans(B):
    L = Legs(B, sc2(B, 0.0800, 0.0740, 0.0640, 0.0665, 0.0760), 0.026, rise=0.034); L.hip_folds(); L.knee_folds(); L.hem_folds()
    top = 0.775
    # the fly and the front pockets' curves are creases in the cloth (folds), the back pockets and the waistband are layers on it
    fly = front(lambda p: poly(p, [(0.0070, 0.700), (0.0075, 0.665), (0.0060, 0.630), (-0.0020, 0.606)]) - 0.0032)
    pk = lambda m: front(lambda p: poly(np.column_stack([p[:, 0] * m, p[:, 1], p[:, 2]]), [(0.074, 0.705), (0.066, 0.676), (0.071, 0.650), (0.088, 0.632), (0.112, 0.623)]) - 0.0030)
    welt = lambda p: np.minimum(fly(p), np.minimum(pk(1)(p), pk(-1)(p)))
    # clear of the crotch's folds and of each other (at x 0.053, y 0.650 the two ran together into a bow tie on the seat); the upper edge lies under most tops
    seat = lambda m: back(lambda p: np.maximum(np.abs(p[:, 0] * m - 0.068) - 0.0325, np.maximum(np.abs(p[:, 1] - 0.676) - 0.037, (-0.041 + 0.50 * np.abs(p[:, 0] * m - 0.068)) - (p[:, 1] - 0.676))))
    paint = [line_at(L, 0.0145)]
    dn = denim(L)
    def tone(p, n): return np.clip(dn(p, n) * (1 - 0.34 * np.exp(-((p[:, 1] - 0.746) / 0.0030) ** 2)), 0.3, 1.0).astype(F32)
    a = lambda p: np.arctan2(p[:, 0], p[:, 2] + 0.01)
    def loops(p):
        d = np.full(len(p), 9.0, F32)
        for k in (-150, -90, -35, 35, 90, 150, 180):
            dd = np.abs((np.degrees(a(p)) - k + 180) % 360 - 180) * 0.0019 - 0.0055; d = np.minimum(d, dd)
        return smax(d, band(0.752, 0.793)(p), 0.002)
    cloth = lambda p: np.minimum(shell(L, band(0.752, 0.797), 0.0034)(p), shell(L, loops, 0.0058)(p))
    buckle = lambda p: front(lambda q: smax(np.abs(q[:, 0]) - 0.0175, np.abs(q[:, 1] - top) - 0.0135, 0.003))(p)
    hole = lambda p: smax(np.abs(p[:, 0]) - 0.0100, np.abs(p[:, 1] - top) - 0.0075, 0.002)
    belt = lambda p: np.minimum(shell(L, band(0.7625, 0.7875), 0.0044)(p), shell(L, lambda q: smax(buckle(q), -hole(q), 0.002), 0.0070)(p))
    btone = lambda p, n: np.where(front(lambda q: np.abs(q[:, 0]) - 0.0200)(p) < 0, 1.0, 0.72).astype(F32) * np.where(np.abs(p[:, 1] - top) < 0.0045, 0.9, 1.0)
    pocket = lambda p: np.minimum(shell(L, seat(1), 0.0024)(p), shell(L, seat(-1), 0.0024)(p))
    welts = shell(L, welt, 0.0022)
    flat = lambda p, n: np.full(len(p), 0.12, F32)           # no edge light on ridges of 2 mm: it broke up into pale specks
    return Item("bottom:jeans", [L.main(3300, paint, tone), Piece(cloth, "bottom", "cloth", 450, (-0.34, 0.74, -0.26), (0.34, 0.82, 0.28), 0.0034, foot=False, tone=dark(0.92)),
                                 Piece(belt, "bottom2", "cloth", 320, (-0.34, 0.74, -0.26), (0.34, 0.82, 0.28), 0.0030, foot=False, tone=btone),
                                 Piece(welts, "bottom", "cloth", 340, (-0.2, 0.58, 0.0), (0.2, 0.72, 0.28), 0.0030, foot=False, tone=dark(0.70), open=flat, inside=lambda p: L.raw(p) < -0.0012),          # (its inner side, behind the trousers' cloth, is not built)
                                 Piece(pocket, "bottom", "cloth", 420, (-0.2, 0.58, -0.26), (0.2, 0.74, 0.0), 0.0032, foot=False, tone=dark(0.94), open=flat, paint=[(lambda p: np.minimum(seat(1)(p), seat(-1)(p)), -0.0068, -0.0040, "bottom2")])], LEGS)
def joggers(B):
    """baggy through the thigh, a tapered shin, a ribbed cuff at the ankle; a waistband with a cord; a stripe down the outside"""
    L = Legs(B, sc2(B, 0.0795, 0.0790, 0.0640, 0.0540, 0.0490), 0.092, low=0.0); L.hip_folds(1.1); L.knee_folds(1.25)
    for sd, m in SIDES:
        for y, a0, a1, am, dy in ((.185, -120, 60, .0090, .022), (.215, -50, 140, .0080, -.022), (.200, 100, 260, .0080, .016)): L.ring(sd, y, a0, a1, am, .0150, dy * m)
    side = lambda p: np.abs(p[:, 2] - L.mid(p)) + 9.0 * (np.abs(p[:, 0]) < np.abs(L.midx(p))) + 9.0 * (p[:, 1] > 0.745) + 9.0 * (p[:, 1] < L.hem + 0.03)
    rib = lambda p, n: np.clip(0.80 + 0.20 * np.cos(np.arctan2(p[:, 0], p[:, 2] + 0.01) * 36), 0.5, 1.0).astype(F32)
    cord = lambda p: np.minimum(*[tube(p, snap(lambda q: L.raw(q) - 0.0030, [(m * (0.010 + 0.004 * k), 0.772 - 0.016 * k, 0.118 + 0.002 * k) for k in range(5)]), [0.0024] * 5, 4, 0.04) for m in (1, -1)])
    w = lambda p: shell(L, band(0.745, 0.797), 0.0032)(p)
    return Item("bottom:joggers", [L.main(4300, [(side, -0.1, 0.0150, "bottom2")], L.shade(0.0, 0.88, 0.34)), L.cuff(0.030, "bottom2", 1000, -0.0006, 0.0016, rib=0.0009),
                                   Piece(w, "bottom2", "cloth", 600, (-0.34, 0.73, -0.26), (0.34, 0.82, 0.28), 0.0034, foot=False, tone=rib),
                                   Piece(cord, "bottom", "cloth", 160, (-0.05, 0.70, 0.08), (0.05, 0.80, 0.16), 0.0030, foot=False, tone=dark(1.0))], LEGS)
def shorts(B):
    L = Legs(B, sc2(B, 0.0795, 0.0860, 0.0920, 0.0920, 0.0920), 0.395); L.hip_folds(1.1)
    for sd, m in SIDES: L.ring(sd, .470, -60, 60, .0050, .0200, .08 * m); L.ring(sd, .450, 100, 220, .0056, .0200, -.06 * m); L.ring(sd, .520, 60, 150, .0046, .0200, .08)
    def pocket(p):
        d = np.full(len(p), FAR, F32)
        for sd, m in SIDES:
            c, r = L.axis(sd, 0.470); q = p - c.astype(F32); e = np.abs(np.arctan2(q[:, 0] * m, q[:, 2]) - np.radians(84)) * r - 0.050
            f = smax(smax(L.raw(p) - 0.0075, e, 0.006), np.abs(p[:, 1] - 0.474) - 0.054, 0.006); flap = smax(smax(L.raw(p) - 0.0125, e - 0.004, 0.005), np.abs(p[:, 1] - 0.520) - 0.017, 0.005); d = np.minimum(d, np.where(p[:, 0] * m > 0, np.minimum(f, flap), FAR))
        return smax(d, -(L.raw(p) + 0.003), 0.003)
    loops = lambda p: smax(np.min([np.abs((np.degrees(np.arctan2(p[:, 0], p[:, 2] + 0.01)) - k + 180) % 360 - 180) * 0.0019 - 0.0050 for k in (-120, -60, 60, 120, 180)], axis=0), band(0.752, 0.793)(p), 0.002)
    wb = lambda p: np.minimum(shell(L, band(0.748, 0.797), 0.0046)(p), shell(L, loops, 0.0072)(p))
    sh = L.shade(0.0, 0.88, 0.28); wtone = lambda p, n: np.clip(sh(p, n) * (1 - 0.30 * np.exp(-((p[:, 1] - 0.742) / 0.0030) ** 2)), 0.3, 1.0).astype(F32)
    return Item("bottom:shorts", [L.main(3000, [line_at(L, 0.018)], wtone), Piece(wb, "bottom", "cloth", 600, (-0.34, 0.73, -0.26), (0.34, 0.82, 0.28), 0.0034, foot=False, tone=dark(0.92)), Piece(pocket, "bottom", "cloth", 800, (-0.36, 0.38, -0.24), (0.36, 0.58, 0.26), 0.0036, foot=False)], ["skin:torso", "skin:hips", "skin:upperthighs"] + ["skin:thighs"] * 0)
def skirt(B):
    b = B.b
    L0 = Loft(B.loft.y, list(np.maximum(B.loft.rx, [x if y < 0.72 else 0 for x, y in zip([b["leg_x"] + b["leg_r"][0]] * 13, B.loft.y)])), [max(x, 0.092) if y < 0.72 else x for x, y in zip(B.loft.zf, B.loft.y)], [max(x, 0.104) if y < 0.72 else x for x, y in zip(B.loft.zb, B.loft.y)], n=2.2, cz=-0.006)
    def off(p):
        y = p[:, 1]; a = np.arctan2(p[:, 0], p[:, 2] + 0.01); k = step(0.750, 0.45, y); t = (a * 18 / (2 * np.pi) + 0.2) % 1.0; pl = np.tanh(1.5 * (1 - 4 * np.abs(t - 0.5))) / np.tanh(1.5)             # knife pleats, flat on top and in the fold
        return 0.0075 + (0.082 - 0.040 * np.sin(a) ** 2) * k + 0.0125 * pl * k * step(0.76, 0.56, y), pl * k
    def f(p):
        g = off(p)[0]; y = p[:, 1]; q = p.copy(); q[:, 1] = np.maximum(y, 0.60); d = L0(q, 0.0) - g; d = smax(smax(d, 0.452 + 0.016 * step(0.03, -0.10, p[:, 2]) - y, 0.006), y - 0.800, 0.01); return smax(d, -np.maximum(L0(q, 0.0) - g + 0.0095, y - 0.52), 0.004)
    def weigh(p):
        """the front lies on the nearer thigh (shared over a width that is narrow at the crotch and wide at the hem), the back stays with the hips; from nothing at the hip line to all of it at mid-thigh"""
        W = B.weights(p, None, False, (None, None, lambda q, sd: np.full(len(q), FAR, F32))); I = B.rig.idx; y = p[:, 1]; r = np.hypot(p[:, 0], p[:, 2] + 0.01) + 1e-6; c = (p[:, 2] + 0.01) / r
        k = step(0.745, 0.600, y) * np.interp(c, (-1, -0.6, 0.0, 0.55, 0.85, 1.0), (0.58, 0.70, 0.96, 0.97, 0.90, 0.86)).astype(F32); w = mix(0.022, 0.120, step(0.66, 0.46, y)); l = step(-1, 1, p[:, 0] / w); W *= (1 - k)[:, None]
        W[:, I["leftUpperLeg"]] += k * l; W[:, I["rightUpperLeg"]] += k * (1 - l); up_ = step(0.655, 0.715, y)[:, None]; return B.rig.top4(W * (1 - up_) + B.weights(p, None, False) * up_)          # under a top's hem as trousers do, so that the hem and the skirt move together
    S_ = Legs(B, sc2(B, 0.0800, 0.0735, 0.066, 0.066, 0.066), 0.500, grow=0.0050)                    # short trousers underneath: nobody looks into an empty drum
    # their top is pulled in by 2.5 cm (from nothing at y 0.56): the skin of the hips is hidden under the skirt anyway, and a top that lay 1 cm inside the
    # swinging skirt came through it in big steps (dark dashes); the ends on the thighs keep their size
    under = lambda p: smax(smax(S_.smooth(p) + 0.025 * step(0.56, 0.66, p[:, 1]), 0.500 - p[:, 1], 0.005), p[:, 1] - 0.665, 0.01)
    waist = lambda p: smax(smax(f(p) - 0.0046, band(0.752, 0.805)(p), 0.003), -(f(p) + 0.003), 0.003)
    return Item("bottom:skirt", [Piece(f, "bottom", "cloth", 2700, (-0.36, 0.40, -0.34), (0.36, 0.84, 0.34), 0.0038, weigh=weigh, foot=False, paint=[(lambda p: p[:, 1] - 0.016 * step(0.03, -0.10, p[:, 2]), 0.468, 0.4705, "bottom2")], tone=lambda p, n: np.clip(0.90 + 0.12 * off(p)[1], 0.5, 1.0).astype(F32), unseen=lambda p: waist(p) < -0.0015), Piece(waist, "bottom", "cloth", 400, (-0.36, 0.73, -0.34), (0.36, 0.84, 0.34), 0.0034, weigh=weigh, foot=False, tone=dark(0.92), unseen=lambda p: f(p) < -0.0015), Piece(under, "bottom", "cloth", 900, (-0.30, 0.46, -0.24), (0.30, 0.82, 0.24), 0.005, foot=False, tone=lambda p, n: np.full(len(p), 0.42, F32), inner=True, unseen=lambda p: (p[:, 1] > 0.612) & (f(p) < -0.004))], ["skin:torso", "skin:hips", "skin:upperthighs"])
dark = lambda k: (lambda p, n: np.full(len(p), k, F32))
def sc2(B, *r): return tuple(x * A(B, 1.0, k) for x, k in zip(r, (1.06, 1.02, 0.94, 0.92, 0.94)))

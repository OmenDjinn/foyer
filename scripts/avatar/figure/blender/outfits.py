# Costumes: whole suits that take the place of top and bottom: dress, jumpsuit, robe, astronaut, pirate, ninja.
# Slots: outfit (the cloth), outfit2 (its trim), outfit3 to outfit5 (fixed colours of a costume: buttons, a shirt, lamps; usual colours in post.py, no row).
import numpy as np
from sdf import *
from wear import *
from tops import Top, sc, nk
from bottoms import Legs, LEGS, sc2, dark

no_leg = lambda p, sd: np.full(len(p), FAR, F32)
units = lambda v: np.asarray(v, F32) / np.maximum(np.linalg.norm(v, axis=-1, keepdims=True), 1e-9).astype(F32)          # each row to length 1
hang = (None, no_arm, None)                                # skirts: the hands hang close to the cloth, but do not move it
def layer(F, region, out, under=0.004, r=0.004):
    """a layer of cloth on the shape F: out metres thick on it, under metres into it, where region is negative"""
    def f(p): return smax(smax(F(p) - out, region(p), r), -(F(p) + under), 0.003)
    return f
def ring_(y0, y1, w=None):
    """between two heights; w: a function that moves both"""
    def f(p): y = p[:, 1] - (w(p) if w else 0.0); return np.maximum(y0 - y, y - y1)
    return f
def shoulders(B, parts):
    """the usual weights, only that the cloth right beside the neck goes with the chest and the collar bone, as the neck's skin under it does, and not with the shoulder's half way bone:
    a lifted arm pulled the cloth away from the neck there and the skin came out. Depends on the place alone, so that layers that lie on each other move alike"""
    I = B.rig.idx
    def weigh(p):
        W = B.weights(p, None, False, parts); k = 0.92 * step(0.128, 0.084, np.hypot(p[:, 0], p[:, 2] + 0.018)) * step(1.095, 1.135, p[:, 1])
        for sd in ("left", "right"):
            for b in ("ShoulderHalf", "UpperArmSwing", "UpperArm"): a = W[:, I[sd + b]] * k; W[:, I[sd + b]] -= a; W[:, I[sd + "Shoulder"]] += 0.38 * a; W[:, I["upperChest"]] += 0.62 * a
        return B.rig.top4(W)
    return weigh
def pgon(p, pts):
    """signed distance in the picture plane (x, y) to a closed outline (negative inside)"""
    q = p[:, :2].astype(np.float64); pts = np.asarray(pts, np.float64); best = np.full(len(q), 9.0); ins = np.zeros(len(q), bool)
    for a, b in zip(pts, np.roll(pts, -1, 0)):
        ba = b - a; r = q - a; h = np.clip(r @ ba / float(ba @ ba), 0, 1); best = np.minimum(best, np.linalg.norm(r - h[:, None] * ba, axis=1))
        c = (a[1] > q[:, 1]) != (b[1] > q[:, 1]); ins ^= c & (q[:, 0] < (b[0] - a[0]) * (q[:, 1] - a[1]) / ((b[1] - a[1]) or 1e-12) + a[0])
    return np.where(ins, -best, best).astype(F32)
class Cloth:
    """hanging cloth as a clean grid, not a cut-out of a solid: its two sides have the same corners, so that no bent pose can push the inside through the outside
    (a decimated shell grew 24 cm long triangles on its smooth inside, and those stood out of the bent cloth in shards).
    P: (columns, rows, 3), the middle of the cloth, rows from the hem up, columns against the clock seen from above; ring: the last column joins the first"""
    def __init__(s, P, thick, ring=True):
        P = np.asarray(P, np.float64); s.ring = ring; m, k = P.shape[:2]; s.m, s.k = m, k; Q = np.concatenate([P[-1:], P, P[:1]]) if ring else P
        N = np.cross(np.gradient(Q, axis=0), np.gradient(Q, axis=1)); N /= np.maximum(np.linalg.norm(N, axis=2), 1e-9)[:, :, None]; s.N = N[1:-1] if ring else N
        s.P = P; s.th = (np.zeros((m, k)) + thick)[:, :, None] / 2; s.O, s.I = P + s.N * s.th, P - s.N * s.th
    def strip(s, rows, wrap):
        """(points, normals, triangles) of a band of grid points: rows = [(points (n, 3), normals (n, 3)), ...]"""
        n = len(rows[0][0]); v = np.concatenate([r[0] for r in rows]); nn = np.concatenate([r[1] for r in rows]); i = np.arange(n if wrap else n - 1); j = (i + 1) % n; T = []
        for r in range(len(rows) - 1): a, b = r * n, (r + 1) * n; T += [np.stack([i + a, j + a, j + b], 1), np.stack([i + a, j + b, i + b], 1)]
        return v, nn, np.concatenate(T)
    def mesh(s, r0=0, r1=None, inner=True, hem=False, ends=True):
        """rows r0..r1; inner: the back side too (or: up to that row); hem: the rounded edge at r0"""
        r1 = s.k - 1 if r1 is None else r1; ri = min(r1, inner) if inner is not True and inner is not False else r1 if inner else r0; out = []; u = lambda x: x / np.maximum(np.linalg.norm(x, axis=1), 1e-9)[:, None]
        out.append(s.strip([(s.O[:, r], s.N[:, r]) for r in range(r0, r1 + 1)], s.ring))
        if ri > r0: out.append(s.strip([(s.I[:, r], -s.N[:, r]) for r in range(r0, ri + 1)], s.ring))
        if hem: e = u(s.P[:, r0] - s.P[:, r0 + 1]); out.append(s.strip([(s.O[:, r0], u(s.N[:, r0] + 0.5 * e)), (s.P[:, r0] + e * s.th[:, r0] * 0.8, e), (s.I[:, r0], u(0.5 * e - s.N[:, r0]))], s.ring))
        if not s.ring and ends:
            for c, d in ((0, 1), (-1, -2)): R = slice(r0, max(ri, r0 + 1) + 1); e = u(s.P[c, R] - s.P[d, R]); out.append(s.strip([(s.O[c, R], u(s.N[c, R] + 0.5 * e)), (s.P[c, R] + e * s.th[c, R] * 0.8, e), (s.I[c, R], u(0.5 * e - s.N[c, R]))], False))
        V_, N_, T_, b = [], [], [], 0
        for v, n, t in out: V_.append(v); N_.append(n); T_.append(t + b); b += len(v)
        v, n, t = np.concatenate(V_).astype(F32), np.concatenate(N_).astype(F32), np.concatenate(T_).astype(np.int32); fn = np.cross(v[t[:, 1]] - v[t[:, 0]], v[t[:, 2]] - v[t[:, 0]])
        t = t[np.linalg.norm(fn, axis=1) > 1e-10]; fn = np.cross(v[t[:, 1]] - v[t[:, 0]], v[t[:, 2]] - v[t[:, 0]]); bad = np.einsum("ij,ij->i", fn, n[t].sum(1)) < 0; t[bad] = t[bad][:, ::-1]; return v, n, t
    def part(s, c0, c1):
        """some of its columns (c0..c1), with the whole cloth's own normals, so that two parts in two colours meet without a gap"""
        o = Cloth.__new__(Cloth); o.ring = False; o.k = s.k; o.P, o.N, o.th, o.O, o.I = (x[c0:c1 + 1] for x in (s.P, s.N, s.th, s.O, s.I)); o.m = len(o.P); return o
def around(L, a, y):
    """the radius of a Loft (seen from its middle line) at the azimuth a and the height y"""
    a, y = np.broadcast_arrays(a, y); cz = np.interp(y.ravel(), L.y0 + np.arange(L.tab.shape[1]) * 0.001, L.tab[5]); p = np.stack([np.sin(a.ravel()), y.ravel(), np.cos(a.ravel()) + cz], 1).astype(F32); return (1 - L(p, 0.0)).reshape(a.shape).astype(np.float64), cz.reshape(a.shape)
def azi(p, z=0.0): return np.arctan2(p[:, 0], p[:, 2] - z)

def skirt_weigh(B, narrow=0.030, wide=0.150, hem=0.46):
    """hangs on the upper legs, shared left and right over a width that grows towards the hem, all of it from the middle of the thigh down (the short skirt leaves its
    back with the hips; here that would be a third bone, and with the chains too many for one point). The hands do not take part."""
    I = B.rig.idx
    def weigh(p):
        W = B.weights(p, None, False, hang); y = p[:, 1]; r = np.hypot(p[:, 0], p[:, 2] + 0.01) + 1e-6; c = (p[:, 2] + 0.01) / r
        s = np.exp(-(c / 0.55) ** 2)                                                            # at the sides the leg takes over slowly: a leg that leans in or out bends the outline, it does not break it
        k = step(0.770, 0.580 - 0.130 * s, y).astype(F32); w = mix(narrow, wide, step(0.72, hem, y)); l = step(-1, 1, p[:, 0] / w)
        W *= (1 - k)[:, None]
        W[:, I["leftUpperLeg"]] += k * l; W[:, I["rightUpperLeg"]] += k * (1 - l); return B.rig.top4(W)
    return weigh

def dress(B):
    """a knee-long dress: fitted, short sleeves, a flared skirt in soft folds, a sash with a bow behind"""
    T = Top(B, 0.0085, 0.866, sc(B, 0.0570, 0.0545, 0), 0.52, (1.160, nk(B, 0.0650), 0.46), flare=0.0, loose=A(B, 0.30, 0.10))
    T.body_folds(0.75, waist=False); T.cap_folds(1.0)
    ys = [.36, .46, .54, .62, .68, .72, .77, .83, .875, .92]
    L = Loft(ys, A(B, [.222, .205, .191, .179, .170, .163, .154, .139, .1270, .1275], [.222, .205, .191, .179, .170, .163, .150, .127, .1085, .1080]),
             A(B, [.202, .187, .170, .152, .138, .130, .122, .112, .1060, .1085], [.200, .184, .166, .147, .132, .122, .112, .098, .0890, .0885]),
             A(B, [.210, .193, .175, .156, .140, .130, .116, .102, .0940, .0945], [.212, .194, .176, .157, .142, .132, .116, .098, .0870, .0885]), n=2.1, cz=-0.004)
    HEM, TOP = 0.402, 0.893
    fold = lambda a, y: (np.cos(9 * a + 0.9 * np.sin(2 * a + 0.7) + 0.4), step(0.82, 0.44, y) * (1 - 0.5 * np.sin(a) ** 2))                 # nine soft folds, deep at the hem, none at the waist; shallow at the sides, where the hands hang
    def wave(p): return fold(azi(p, -0.004), p[:, 1])
    def cloth(p): w, k = wave(p); return L(p, 0.0) - 0.0155 * w * k
    n_ = 108; a = np.linspace(-np.pi, np.pi, n_, endpoint=False)[:, None]; hem = HEM + 0.0040 * fold(a, 0.0)[0] + 0.006 * step(0.03, -0.10, 0.2 * np.cos(a))
    up_ = np.concatenate([[0, 0.016, 0.034], np.linspace(0.034, TOP - HEM, 12)[1:]])[None, :]; y = hem + up_ / up_[0, -1] * (TOP - hem); r, cz = around(L, a, y); w, k = fold(a, y); r = r + 0.0155 * w * k
    G = Cloth(np.stack([r * np.sin(a), y, r * np.cos(a) + cz], 2), 0.0075)
    weigh = skirt_weigh(B, hem=0.42)
    def tone(p, n):
        w, k = wave(p); g = np.cos(27 * azi(p) + 2.0 * np.sin(3 * azi(p))) * step(0.80, 0.86, p[:, 1])          # deep folds at the hem, small gathers under the sash
        return np.clip(0.88 + 0.15 * w * k + 0.07 * g, 0.5, 1.0).astype(F32)
    S_ = Legs(B, sc2(B, 0.0750, 0.0690, 0.0625, 0.0625, 0.0625), 0.500, grow=0.0050)
    under = lambda p: smax(smax(S_.smooth(p) + 0.025 * step(0.56, 0.66, p[:, 1]), 0.500 - p[:, 1], 0.005), p[:, 1] - 0.665, 0.01)
    body = lambda p: smin(T.smooth(p), L(p, 0.0), 0.010)
    slope = lambda p: 0.005 * np.sin(azi(p) + 0.6)
    sash = layer(body, ring_(0.850, 0.902, slope), 0.0060, 0.004)
    zb = float(snap(body, [(0.0, 0.874, -0.12)])[0, 2]) - 0.004
    def bow(p):
        d = np.full(len(p), FAR, F32); m = near(p, V(-0.14, 0.78, zb - 0.10), V(0.14, 0.95, zb + 0.05), 0.0)
        if not m.any(): return d
        q = p[m]; o = np.full(len(q), FAR, F32)
        for s_ in (1, -1):
            R = rot("z", 10 * s_) @ rot("y", -16 * s_); c = V(0.049 * s_, 0.881, zb - 0.016); x = (q - c) @ R; u = np.clip(x[:, 0] * s_ / 0.045, -1, 1)
            e = ell(q, c, V(0.047, 1.0, 1.0) * V(1, 0.033, 0.0190), R)                       # a full loop, pinched at the knot, with two creases that run out of it
            e = e + 0.0040 * step(0.7, -0.8, u) * np.exp(-((np.abs(x[:, 1]) - 0.006 - 0.006 * (u + 1)) / 0.0045) ** 2); o = smin(o, e, 0.004)
        o = smin(o, ell(q, V(0, 0.878, zb - 0.017), V(0.0165, 0.0200, 0.0150)), 0.004); d[m] = o; return d
    tails = layer(lambda p: cloth(p) * 1.0, lambda p: np.maximum(np.minimum(pgon(p, [(0.004, 0.872), (0.034, 0.872), (0.074, 0.640), (0.050, 0.662), (0.030, 0.630)]), pgon(p, [(-0.004, 0.872), (-0.030, 0.872), (-0.060, 0.600), (-0.040, 0.624), (-0.018, 0.594)])), p[:, 2] + 0.02), 0.0130, 0.0035)
    z = (-0.36, 0.36, -0.34), (0.36, 0.94, 0.34)
    main = T.main("outfit", 4200, tone=T.tone(seam=0, depth=0.24)); main.weigh = shoulders(B, T.parts)
    return Item("outfit:dress", [
        main, T.rib("outfit2", 900, 0.0150), T.band(0.018, "outfit2", 420, over=-0.0030, back=0.0050, deep=0.001, thick=0.0022),
        Piece(None, "outfit", "cloth", 0, *z, weigh=weigh, tone=tone, mesh=lambda: G.mesh(2, None, 8)),
        Piece(None, "outfit2", "cloth", 0, *z, weigh=weigh, tone=tone, mesh=lambda: G.mesh(1, 2)),
        Piece(None, "outfit", "cloth", 0, *z, weigh=weigh, tone=tone, mesh=lambda: G.mesh(0, 1, hem=True)),
        Piece(sash, "outfit2", "cloth", 900, (-0.3, 0.80, -0.3), (0.3, 0.95, 0.3), 0.0034, parts=only_trunk, tone=lambda p, n: np.clip(0.93 + 0.07 * np.sin((p[:, 1] - slope(p)) * 420 + 1.5 * np.sin(2 * azi(p))), 0, 1).astype(F32)),
        Piece(bow, "outfit2", "cloth", 900, (-0.14, 0.80, zb - 0.09), (0.14, 0.95, zb + 0.05), 0.0032, parts=only_trunk, tone=dark(0.95)),
        Piece(tails, "outfit2", "cloth", 760, (-0.14, 0.56, -0.34), (0.14, 0.90, 0.0), 0.0034, weigh=weigh, foot=False, tone=lambda p, n: (0.92 * tone(p, n) + 0.06).astype(F32)),
        Piece(under, "outfit", "cloth", 900, (-0.30, 0.46, -0.24), (0.30, 0.82, 0.24), 0.005, foot=False, tone=dark(0.42), inner=True)],
        ["skin:torso", "skin:shoulders", "skin:hips", "skin:upperthighs"])

# ---------------------------------------------------------------- overalls
class Suit:
    """an overall in one piece: a top T and trousers L that run into each other round the waist (T's own hem and L's own top edge are not there)"""
    def __init__(s, T, L, k=0.030, cut_=0.745, more=None):
        """more: a relief besides the folds of T and L (metres outwards at a point)"""
        s.T, s.L, s.k, s.cut, s.more = T, L, k, cut_, more or (lambda p: 0.0); s.parts = (lambda p: s.trunk(p), T.sleeve, lambda p, sd: L.leg(p, sd))
    def waist(s, f, p): return smax(f, s.cut - p[:, 1], 0.020)
    def trunk(s, p): return smin(s.waist(s.T.trunk(p), p), s.L.L(p, 0.0, 0.648, s.L.top, 0.026), s.k)
    def smooth(s, p): return smin(s.waist(s.T.smooth(p), p), s.L.smooth(p), s.k)
    def raw(s, p): return s.smooth(p) - s.T.folds(p) - s.L.folds(p) - s.more(p)
    def __call__(s, p):
        T, L = s.T, s.L; d = smax(s.raw(p), L.hem_line(p) - p[:, 1], 0.006); o, h = T.hole(p); t = T.trunk(p)
        d = smax(d, -smax(o, -0.055 - h, 0.006), 0.006); d = smax(d, -np.maximum(t + 0.0105, -(h + 0.030)), 0.005)
        for sd, m in SIDES:
            c, u = along(T.B, sd, T.end); rr = T.radius(T.end) - 0.0085; d = smax(d, -smax(cone(p, c - u * 0.06, c + u * 0.06, rr, rr), -(plane(p, c, u) + 0.018), 0.006), 0.004)
            d = smax(d, -smax(L.leg(p, sd, -0.0095), p[:, 1] - L.hem_line(p) - 0.020, 0.006), 0.004)
        return d
    def tone(s, base=0.88, depth=0.28):
        def f(p, n): return np.clip(base + depth * np.clip((s.T.folds(p) + s.L.folds(p) + s.more(p)) / 0.0058, -1.3, 0.45), 0.4, 1.0).astype(F32)
        return f
    def main(s, slot="outfit", tris=9000, paint=(), tone=None, f=None, h=0.0042):
        pc = Piece(f or s, slot, "cloth", tris, *ALL, h, foot=False, parts=s.parts, weigh=shoulders(s.T.B, s.parts), paint=paint, tone=tone or s.tone()); pc.relax = True; return pc
    def belt(s, y0, y1, slot, out=0.0055, tris=900, tone=None):
        return Piece(layer(s.trunk, ring_(y0, y1), out, 0.004), slot, "cloth", tris, (-0.3, y0 - 0.02, -0.3), (0.3, y1 + 0.02, 0.3), 0.0034, parts=only_trunk, tone=tone)
def stripes(pts, w, slot):
    """a paint entry: the cloth within w of lines that lie on it (one list of points each); w: a number"""
    def f(p): return np.min([line(p, q, 8, 0.10)[0] for q in pts], axis=0)
    return (f, -1.0, w, slot)
def collar(T, y=1.166, R0=None, tilt=0.38, half=0.020, slot="outfit", tris=900, gap=0.0, open_=0.06):
    """a stand collar round the neck; gap: how far it is open in front"""
    B = T.B; R0 = R0 or A(B, 0.0690, 0.0635); c = V(0, y, -0.034); ax = unit((0, 1, tilt))
    def f(p):
        q = p - c; h = q @ ax; e = q - h[:, None] * ax; r = np.sqrt(e[:, 0] ** 2 + (e[:, 1] ** 2 + e[:, 2] ** 2) * 0.92); h = h + 0.30 * np.maximum(-q[:, 2], 0)
        d = np.sqrt(np.maximum(np.abs(r - (R0 + open_ * np.maximum(h, 0))) - 0.0030, 0) ** 2 + np.maximum(np.abs(h - half + 0.006) - half - 0.006, 0) ** 2) - 0.0060
        if gap: d = smax(d, -np.maximum(np.abs(p[:, 0]) - gap - 0.25 * np.maximum(h, 0), -p[:, 2]), 0.006)
        return smax(d, -np.maximum(T.raw(p) + 0.0035, 0.010 - T.hole(p)[0]), 0.004)
    return Piece(f, slot, "cloth", tris, (-0.2, 1.06, -0.2), (0.2, 1.30, 0.2), 0.0034, parts=only_trunk)
def strip_(f, y0, y1, half, n, thick, x=lambda y: 0.0 * y, lift=0.0012, z=0.24):
    """a thin strip that lies on the front of f from the height y0 to y1 (a zip, a placket's edge)"""
    y = np.linspace(y0, y1, n); P = np.stack([np.stack([x(y) + o, y, np.full(n, z)], 1) for o in (-half, 0.0, half)], 1); q = P.reshape(-1, 3).astype(F32)
    for _ in range(60): q[:, 2] -= np.clip(f(q) - lift, -0.02, 0.02) * 0.8
    return sheet(q.reshape(n, 3, 3), thick)

def jumpsuit(B):
    """a racing overall: stand collar, a zip from the collar down, a belt, bold blocks from the shoulder to the cuff and down the legs, a number"""
    T = Top(B, 0.0150, 0.70, sc(B, 0.0605, 0.0565, 0.0425), 1.93, (1.164, nk(B, 0.0655), 0.40), flare=0.0, loose=A(B, 0.42, 0.22), blouse=(0.875, 0.055, 0.007), over=-0.010, nape=1.12)
    T.body_folds(1.1, waist=False); T.cap_folds(1.2); T.elbow_folds(1.2); T.wrist_folds(1.0)
    L = Legs(B, sc2(B, 0.0850, 0.0830, 0.0755, 0.0740, 0.0760), 0.030, top=0.800, rise=0.030, grow=0.0135); L.hip_folds(1.0); L.knee_folds(1.15); L.hem_folds(0.8)
    S = Suit(T, L); pts = []
    for sd, m in SIDES:
        s_ = []
        for t in (0.10, 0.35, 0.65, 1.0, 1.3, 1.65, 2.05): c, u = along(B, sd, t); o = unit(V(m, 0, 0) - u * float(V(m, 0, 0) @ u)); s_.append(c + o * T.radius(min(t, T.end)))
        pts.append(list(snap(S.smooth, [(0.052 * m, 1.150, -0.020), (0.090 * m, 1.140, -0.018)] + s_)))
        l_ = []
        for y in (0.79, 0.72, 0.62, 0.50, 0.385, 0.25, 0.12, 0.0): c, r = L.axis(sd, y); l_.append((c[0] + m * r, y, c[2]))
        pts.append(list(snap(S.smooth, l_)))
    arms, legs = [pts[0], pts[2]], [pts[1], pts[3]]
    zy = lambda p: np.exp(-(p[:, 0] / 0.011) ** 2) * (p[:, 2] > 0) * (p[:, 1] > 0.70)
    g = S.tone(); tone = lambda p, n: (g(p, n) * (1 - 0.30 * zy(p))).astype(F32)
    calm = lambda p: 1 - step(0.040, 0.014, np.abs(p[:, 0])) * step(0.0, 0.04, p[:, 2])
    T.calm = calm; b0, b1 = 0.797, 0.841
    buckle = lambda p: smax(layer(S.smooth, lambda q: smax(np.abs(q[:, 0]) - 0.026, np.abs(q[:, 1] - 0.819) - 0.0195, 0.003), 0.0095, -0.002)(p), 0.02 - p[:, 2], 0.004)
    px, py = -A(B, 0.064, 0.058), 0.985                                                    # a pocket on the other side of the chest, its flap in the second colour
    pocket = layer(S.raw, lambda p: np.maximum(smax(np.abs(p[:, 0] - px) - 0.031, np.abs(p[:, 1] - py) - 0.034, 0.006), 0.02 - p[:, 2]), 0.0030, 0.003, 0.003)
    flap = layer(S.raw, lambda p: np.maximum(smax(np.abs(p[:, 0] - px) - 0.034, np.abs(p[:, 1] - py - 0.026) - 0.0125, 0.004), 0.02 - p[:, 2]), 0.0052, 0.003, 0.003)
    return Item("outfit:jumpsuit", [
        S.main(tris=9400, paint=[stripes(arms, 0.037, "outfit2"), stripes(legs, 0.027, "outfit2")], tone=tone),
        collar(T, slot="outfit2"), Piece(None, "outfit3", "shoe", 0, *ALL, parts=trunk_legs, mesh=lambda: strip_(S.raw, 0.690, 1.118, 0.0042, 36, 0.0036)),
        S.belt(b0, b1, "outfit2", tris=900), Piece(buckle, "outfit3", "shoe", 200, (-0.04, 0.78, 0.0), (0.04, 0.86, 0.25), 0.0026, parts=only_trunk),
        Piece(pocket, "outfit", "cloth", 260, (px - 0.05, 0.93, 0.0), (px + 0.05, 1.04, 0.25), 0.0030, parts=only_trunk), Piece(flap, "outfit2", "cloth", 200, (px - 0.05, 0.98, 0.0), (px + 0.05, 1.04, 0.25), 0.0028, parts=only_trunk),
        T.band(0.026, "outfit2", 520, over=-0.0030, deep=0.003)],
        list(dict.fromkeys(SLEEVES + LEGS)), [dict(cell="seven", x=A(B, 0.062, 0.056), y=1.000, w=0.094, slot="outfit2"), dict(cell="seven", y=0.985, w=0.210, back=True, slot="outfit2")])

# ---------------------------------------------------------------- the robe
def columns(mesh, m, keep):
    """the triangles of a Cloth's mesh (m columns) whose three corners lie in the columns keep (a list), with only the points they use"""
    v, n, t = mesh; k = np.isin(np.arange(len(v)) % m, keep)[t].all(1); u, i = np.unique(t[k], return_inverse=True); return v[u], n[u], i.reshape(-1, 3).astype(np.int32)
def robe_weigh(B):
    """hangs on the upper legs and, from the knee down, on the lower legs, the front a little less, so that a shin that swings back does not take the hem under the floor: kneeling, kicking and sitting legs keep the cloth in front of them"""
    I = B.rig.idx
    def weigh(p):
        W = B.weights(p, None, False, hang); y = p[:, 1]; r = np.hypot(p[:, 0], p[:, 2] + 0.01) + 1e-6; c = (p[:, 2] + 0.01) / r; s = np.exp(-(c / 0.55) ** 2)
        k = step(0.780, 0.600 - 0.110 * s, y).astype(F32); low = (step(0.475, 0.290, y) * (1 - 0.3 * step(0.0, 0.7, c))).astype(F32); e = np.abs(p[:, 0]); l = (0.5 + np.sign(p[:, 0]) * (0.12 * np.minimum(e / 0.024, 1) + 0.38 * step(0.010, mix(0.044, 0.092, step(0.72, 0.30, y)), e))).astype(F32)   # the band down the front widens less than the cloth beside it
        W *= (1 - k)[:, None]
        for sd, q in (("left", l), ("right", 1 - l)): W[:, I[sd + "UpperLeg"]] += k * q * (1 - low); W[:, I[sd + "LowerLeg"]] += k * q * low
        return B.rig.top4(W)
    return weigh
def rope(axis, turns, off, r):
    """two strands laid round each other: axis(p) -> (how far out of the rope's middle, how high, the place along it in turns, a bound far away)"""
    def f(p):
        u, v, s, d = axis(p); g = 2 * np.pi * turns * s; a = np.hypot(u - off * np.cos(g), v - off * np.sin(g)); b = np.hypot(u + off * np.cos(g), v + off * np.sin(g)); return np.maximum(smin(a, b, 0.0015) - r, d)
    return f

def stars(f, at, size, lift):
    """small stars that lie on f: (x, y, 1 in front or -1 behind) each, two sizes in turn; as flat fans that follow the cloth, lift metres over it"""
    V_, N_, T_ = [], [], []
    for i, (x, y, side) in enumerate(at):
        a = np.arange(10) * np.pi / 5 + 0.25 * np.sin(i * 2.4); r = np.where(np.arange(10) % 2, 0.44, 1.0) * size[i % len(size)]; c = np.array([[x, y]]); o = np.stack([np.sin(a) * r, np.cos(a) * r], 1); q = np.concatenate([c, c + o * 0.5, c + o])
        q = np.concatenate([q, np.full((21, 1), 0.24 * side)], 1).astype(F32)
        for _ in range(80): q[:, 2] -= side * np.clip(f(q), -0.02, 0.02) * 0.8
        n = gradient(f, q, 0.002)[0]; j = np.arange(10); k = (j + 1) % 10
        t = np.concatenate([np.stack([0 * j, j + 1, k + 1], 1), np.stack([j + 1, j + 11, k + 11], 1), np.stack([j + 1, k + 11, k + 1], 1)]); V_.append(q + n * lift); N_.append(n)
        w = V_[-1]; fn = np.cross(w[t[:, 1]] - w[t[:, 0]], w[t[:, 2]] - w[t[:, 0]]); bad = (fn * n[t[:, 0]]).sum(1) < 0; t[bad] = t[bad][:, ::-1]; T_.append(t + 21 * i)
    return np.concatenate(V_).astype(F32), np.concatenate(N_).astype(F32), np.concatenate(T_).astype(np.int32)

def robe(B):
    """a wizard's robe down to the ankles: bell sleeves, a cape collar over the shoulders, a rope for a belt, a gold band down the front and round the edges"""
    T = Top(B, 0.0150, 0.830, sc(B, 0.0640, 0.0700, 0.1080), 1.94, (1.160, nk(B, 0.0660), 0.42), flare=0.0, loose=A(B, 0.55, 0.30), blouse=(0.905, 0.060, 0.008))
    T.body_folds(1.1, waist=False); T.elbow_folds(1.1)
    ys = [.05, .12, .22, .32, .42, .52, .62, .70, .77, .83, .875, .92]
    L = Loft(ys, A(B, [.232, .226, .217, .208, .199, .190, .181, .173, .163, .150, .1400, .1420], [.232, .226, .217, .208, .199, .192, .186, .179, .165, .141, .1220, .1240]),
             A(B, [.184, .173, .154, .137, .130, .127, .127, .127, .125, .120, .1160, .1190], [.176, .166, .150, .134, .127, .123, .122, .121, .116, .107, .1005, .1015]),
             A(B, [.122, .122, .123, .125, .127, .129, .130, .128, .122, .114, .1070, .1080], [.124, .124, .126, .129, .132, .135, .137, .135, .127, .110, .1000, .1010]), n=2.15, cz=-0.004)
    HEM, TOP = 0.110, 0.867; BW = 0.024; M = 92; H = 3                                             # TOP: puts a row of points at 0.712, where the legs take over from the hips; BW: half the front band; H: columns on each side of its middle
    calm = lambda x, z: 1 - step(BW + 0.045, BW + 0.004, np.abs(x)) * (z > 0)
    fold = lambda a, y: (np.cos(10 * a + 0.9 * np.sin(2 * a + 0.7) + 0.4), step(0.84, 0.36, y))
    a0 = np.arange(M)[:, None] - M // 2; hem = HEM + 0.004 * step(0.3, -0.6, np.cos(a0 / M * 2 * np.pi))
    up_ = np.concatenate([[0, 0.017, 0.034], np.linspace(0.034, TOP - HEM, 15)[1:]])[None, :]; y = hem + up_ / up_[0, -1] * (TOP - hem)
    def surf(a): r, cz = around(L, a, y); w, k = fold(a, y); r = r + 0.0165 * w * k * calm(r * np.sin(a), np.cos(a)); return r * np.sin(a), r * np.cos(a) + cz, r
    want = BW * np.clip(a0 / H, -1, 1) + 0.0 * y; a = want / 0.15
    for _ in range(30): x, z, r = surf(a); a = a + (want - x) / r
    ab = np.abs(a); lead = np.sign(a0) * (ab + (np.maximum(np.abs(a0), H) - H) / (M / 2 - H) * (np.pi - ab)); a = np.where(np.abs(a0) <= H, a, lead); x, z, r = surf(a)
    G = Cloth(np.stack([x, y, z], 2), 0.0080); mid = [M // 2 + i for i in range(-H, H + 1)]; side = [i % M for i in range(M // 2 + H, M // 2 + M - H + 1)]
    weigh = robe_weigh(B)
    def wave(p): w, k = fold(azi(p, -0.004), p[:, 1]); return w * k * calm(p[:, 0], p[:, 2])
    def tone(p, n): g = np.cos(30 * azi(p) + 2.0 * np.sin(3 * azi(p))) * step(0.78, 0.85, p[:, 1]) * calm(p[:, 0], p[:, 2]); return np.clip(0.87 + 0.17 * wave(p) + 0.07 * g, 0.45, 1.0).astype(F32)
    def deep(p):
        """the bodice, its sleeves hollow up to near the elbow: one looks into them"""
        d = smax(T.raw(p), np.minimum(T.hem_line(p) - p[:, 1], 0.200 - np.abs(p[:, 0])), 0.007); o, h = T.hole(p); d = smax(d, -smax(o, -0.055 - h, 0.006), 0.006); d = smax(d, -np.maximum(T.L(p, -0.0095), p[:, 1] - T.hem - 0.016), 0.004)
        for sd, m in SIDES: c0, _ = along(B, sd, 1.30); c1, u = along(B, sd, 2.30); d = smax(d, -cone(p, c0, c1, T.radius(1.30) - 0.0105, T.radius(2.30) - 0.0095), 0.004)
        return d
    front = (lambda p: np.where(p[:, 2] > 0.02, np.abs(p[:, 0]), 9.0), -1.0, BW, "outfit2")
    cape_r = lambda p: norm((p - V(0, 1.150, -0.012)) * V(1, 1.18, 1.02)) - A(B, 0.176, 0.160) - 0.0045 * np.cos(6 * azi(p, -0.012) + 0.5)
    cape = layer(T.smooth, lambda p: smax(cape_r(p), 0.0025 - T.hole(p)[0], 0.004), 0.0110, 0.003, 0.004)
    body = lambda p: smin(T.trunk(p), L(p, 0.0), 0.010); Y = 0.862
    slope = lambda p: Y - 0.007 * np.cos(azi(p)) + 0.004 * np.sin(azi(p) + 0.4)
    belt = rope(lambda p: (body(p) - 0.0080, p[:, 1] - slope(p), azi(p) / (2 * np.pi), -9.0), 15, 0.0062, 0.0085)
    fz = lambda x, y: float(around(L, np.array([np.arctan2(x, 0.13)]), np.array([y]))[0][0])
    ends = []
    for x0, x1, y1 in ((0.036, 0.052, 0.640), (0.050, 0.086, 0.585)):
        ys_ = np.linspace(Y - 0.004, y1, 7); xs = x0 + (x1 - x0) * np.linspace(0, 1, 7) ** 0.8; q = snap(lambda p: L(p, 0.0), [(x, y, 0.16) for x, y in zip(xs, ys_)]); q[:, 2] += 0.0165; ends.append(q)
    def tail(p):
        d = np.full(len(p), FAR, F32)
        for q in ends:
            e, _ = line(p, q, 10, 0.03); d = np.minimum(d, e - 0.0095 - 0.0012 * np.cos(2 * np.pi * (p[:, 1] - 0.6 * (p[:, 0] - q[0, 0])) / 0.022)); k = q[-1]
            d = smin(d, ell(p, k, V(0.0150, 0.0130, 0.0135)), 0.003); d = smin(d, cone(p, k + V(0, -0.012, 0), k + V(0.003, -0.050, 0.002), 0.0090, 0.0170), 0.003); d = smax(d, (k[1] - 0.056 + 0.003 * np.cos(p[:, 0] * 600)) - p[:, 1], 0.003)
        return smin(d, ell(p, ends[0][0] + V(0.007, 0.003, 0.002), V(0.0200, 0.0170, 0.0150)), 0.004)
    S_ = Legs(B, sc2(B, 0.0720, 0.0590, 0.0450, 0.0460, 0.0460), 0.085, low=0.0, grow=0.0010)
    zz = (-0.36, 0.0, -0.34), (0.36, 0.94, 0.34)
    bodice = Piece(deep, "outfit", "cloth", 4700, *ALL, 0.0042, weigh=shoulders(B, T.parts), tone=T.tone(seam=0, depth=0.26), paint=[T.on_arms(1.74, 9.0, "outfit2"), front])
    skirt_ = lambda p: L(p, 0.0) - 0.0165 * wave(p)
    low = [(0.085, 0.500, 1), (0.150, 0.330, 1), (0.095, 0.190, 1), (-0.080, 0.690, 1), (-0.140, 0.500, 1), (-0.075, 0.300, 1), (-0.160, 0.215, 1), (0.070, 0.640, -1), (-0.080, 0.540, -1), (0.120, 0.480, -1), (-0.030, 0.290, -1), (-0.140, 0.200, -1), (0.060, 0.170, -1)]
    high = [(-0.062, 0.915, 1), (0.060, 0.950, -1), (-0.060, 0.985, -1)] + [(float(c[0]), float(c[1]), s) for sd, t, s in (("left", 0.62, 1), ("left", 1.40, 1), ("right", 0.95, 1), ("right", 0.70, -1), ("left", 1.10, -1), ("right", 1.45, -1)) for c in (along(B, sd, t)[0],)]
    cloth = lambda f, slot, keep: Piece(None, slot, "cloth", 0, *zz, weigh=weigh, tone=tone, mesh=lambda: columns(f(), M, keep))
    return Item("outfit:robe", [
        bodice,
        cloth(lambda: G.mesh(2, None, 8), "outfit", side), cloth(lambda: G.mesh(2, None, 8), "outfit2", mid), Piece(None, "outfit2", "cloth", 0, *zz, weigh=weigh, tone=tone, mesh=lambda: G.mesh(0, 2, hem=True)),
        Piece(None, "outfit2", "cloth", 0, *zz, weigh=weigh, mesh=lambda: stars(skirt_, low, (0.0200, 0.0145), 0.0065)), Piece(None, "outfit2", "cloth", 0, *ALL, weigh=shoulders(B, T.parts), mesh=lambda: stars(T.raw, high, (0.0150, 0.0130), 0.0020)),
        Piece(cape, "outfit", "cloth", 1300, (-0.3, 0.92, -0.26), (0.3, 1.22, 0.26), 0.0036, weigh=shoulders(B, T.parts), paint=[(cape_r, -0.020, 1.0, "outfit2"), (lambda p: T.hole(p)[0], -1.0, 0.0125, "outfit2")], tone=lambda p, n: np.full(len(p), 0.93, F32)),
        Piece(belt, "outfit3", "cloth", 1300, (-0.3, 0.82, -0.3), (0.3, 0.90, 0.3), 0.0028, parts=only_trunk, tone=dark(0.95)),
        Piece(tail, "outfit3", "cloth", 700, (-0.02, 0.48, 0.0), (0.16, 0.90, 0.30), 0.0028, weigh=weigh, foot=False, tone=dark(0.95)),
        Piece(lambda p: smax(S_(p), p[:, 1] - 0.36, 0.010), "outfit", "cloth", 480, (-0.36, 0.05, -0.24), (0.36, 0.40, 0.24), 0.005, foot=False, tone=dark(0.40), inner=True)],
        [z for z in dict.fromkeys(["skin:torso", "skin:shoulders", "skin:upperarms", "skin:elbows"] + LEGS)])

# ---------------------------------------------------------------- the astronaut
def gloves(B, slot, tris, out=0.0045, tips=None):
    """the body's own hands, out metres thicker (tips on the fingers), with a cuff that goes up into the sleeve"""
    tips = out if tips is None else tips
    def f(p):
        d = np.full(len(p), FAR, F32)
        for sd, m in SIDES:
            S, E, H = B.arm_line(sd); u = unit(H - E); w = p[:, 0] * m > 0.12; q = p[w]
            if len(q): g = smin(B.hand(q, sd) - mix(out, tips, step(0.040, 0.078, (q - H) @ u)), cone(q, H - u * 0.045, H + u * 0.004, B.b["arm_r"][4] + 0.013, B.b["arm_r"][4] + 0.008), 0.012); d[w] = smax(g, -((q - H) @ u + 0.040), 0.004)
        return d
    return Piece(f, slot, "cloth", tris, (-0.56, 0.42, -0.16), (0.56, 1.0, 0.24), 0.0028)
RING = lambda B: (V(0, 1.174, -0.024), A(B, 0.1020, 0.0970), 0.0160, unit((0, 1, 0.22)))          # the neck ring: its middle, its radius, how thick, its axis; a helmet sits on it
def astronaut(B):
    """a white puffy space suit: a big ring at the neck, a control box with lamps on the chest, a hose, red bands, gloves, a pack on the back (a zone of its own: the bag takes its place)"""
    T = Top(B, A(B, 0.0225, 0.0175), 0.70, sc(B, 0.0740, 0.0715, 0.0560), 1.91, (1.164, nk(B, 0.0655), 0.40), flare=0.0, loose=A(B, 0.70, 0.45), puff=0.004, blouse=(0.875, 0.060, 0.008), over=0.0, nape=1.12)
    T.body_folds(1.2, waist=False); T.cap_folds(1.3); T.wrist_folds(1.0)
    L = Legs(B, sc2(B, 0.0915, 0.0930, 0.0850, 0.0860, 0.0640), 0.080, top=0.800, grow=0.0215, low=0.0); L.hip_folds(1.2)
    def bellows(p):                                                                          # rings round the elbows and the knees
        t = T.arm_t(p); k = np.where(p[:, 0] > 0, 1.0, 1.02); a = 0.0046 * np.cos((t * k - 1.0) * 2 * np.pi / 0.118) * step(0.33, 0.24, np.abs(t - 1.0)); y = p[:, 1] - 0.392 - 0.10 * (p[:, 2] - 0.0) * step(0.06, 0.0, np.abs(p[:, 2]))
        return (a + 0.0050 * np.cos(y * 2 * np.pi / 0.030) * step(0.078, 0.055, np.abs(y))).astype(F32)
    S = Suit(T, L, more=bellows); c, R0, r0, ax = RING(B)
    ring = lambda p: torus(p, c, R0, r0, ax); under = lambda p: torus(p, c - ax * 0.0215, R0 + 0.0070, 0.0110, ax)
    yb = 0.972; zf = float(snap(S.smooth, [(x, y, 0.2) for x in (0.0, 0.03, -0.03) for y in (yb - 0.03, yb + 0.03)])[:, 2].max()) + 0.012
    chest = lambda p: smax(box(p, V(0, yb, zf - 0.010), V(0.064, 0.043, 0.032), 0.011), -(S.raw(p) + 0.010), 0.003)
    panel = lambda p: box(p, V(0, yb + 0.002, zf + 0.0215), V(0.053, 0.032, 0.0040), 0.003)
    knob = lambda x, y, r_: lambda p: smax(np.sqrt((p[:, 0] - x) ** 2 + (p[:, 1] - yb - y) ** 2) - r_, np.abs(p[:, 2] - zf - 0.0265) - 0.0055, 0.004)
    lamp = lambda x, slot: Piece(knob(x, -0.012, 0.0098), slot, "shoe", 110, (x - 0.02, yb - 0.03, zf), (x + 0.02, yb + 0.01, zf + 0.05), 0.0022, parts=only_trunk)
    dial = lambda p: np.minimum(np.minimum(smax(np.maximum(np.abs(p[:, 0] + 0.019) - 0.0235, np.abs(p[:, 1] - yb - 0.017) - 0.0080), np.abs(p[:, 2] - zf - 0.0245) - 0.0035, 0.002), knob(0.017, 0.017, 0.0075)(p)), knob(0.037, 0.017, 0.0075)(p))
    zb = float(snap(S.smooth, [(0.0, y, -0.2) for y in (0.86, 0.95, 1.02)])[:, 2].min()); yp = 0.950
    pack = lambda p: smin(box(p, V(0, yp, zb - 0.034), V(0.112, 0.146, 0.046), 0.026), box(p, V(0, yp - 0.040, zb - 0.056), V(0.080, 0.080, 0.040), 0.020), 0.010)
    frame = lambda p: smax(box(p, V(0, yp, zb + 0.004), V(0.119, 0.152, 0.026), 0.016), -(S.raw(p) + 0.012), 0.003)
    def ptone(p, n):
        g = np.minimum(np.abs(np.abs(p[:, 1] - yp + 0.040) - 0.046), 9) + 9 * (np.abs(p[:, 0]) > 0.058); e = np.abs(np.abs(p[:, 0]) - 0.058) + 9 * (np.abs(p[:, 1] - yp + 0.040) > 0.046)
        return (0.95 - 0.42 * np.exp(-(np.minimum(g, e) / 0.0030) ** 2)).astype(F32)
    hose = snap(lambda p: S.smooth(p) - 0.010, [(0.050, yb - 0.036, 0.2), (0.078, yb - 0.075, 0.2), (0.108, yb - 0.115, 0.16), (0.142, yb - 0.110, 0.08), (0.158, yb - 0.075, 0.0), (0.150, yb - 0.045, -0.06), (0.120, yb - 0.040, -0.12)])
    hose[0] = V(0.048, yb - 0.030, zf + 0.004)
    front = list(hose[:5]) + [hose[4] + V(-0.040, 0.004, -0.016)]                           # it goes into the suit at the side; from there to the pack it is the pack's (the bag hides both)
    def htone(p, n): d, s_ = line(p, hose, 8, 0.10); return (0.80 + 0.18 * np.cos(s_ * 2 * np.pi * 26)).astype(F32)
    thigh = (lambda p: p[:, 1] - 0.10 * p[:, 0] * np.sign(p[:, 0]), 0.522, 0.560, "outfit2")
    return Item("outfit:astronaut", [
        S.main(tris=7100, paint=[T.on_arms(1.40, 1.54, "outfit2"), thigh]), gloves(B, "outfit", 1800, 0.0070, 0.0027), L.cuff(0.020, "outfit2", 460, -0.0010, 0.0030),
        Piece(under, "outfit2", "shoe", 420, (-0.16, 1.05, -0.2), (0.16, 1.25, 0.16), 0.0036, parts=only_trunk), Piece(ring, "outfit3", "shoe", 640, (-0.16, 1.05, -0.2), (0.16, 1.25, 0.16), 0.0036, parts=only_trunk),
        S.belt(0.783, 0.812, "outfit3", out=0.0045, tris=640), T.band(0.022, "outfit2", 460, over=-0.0030, deep=0.003),
        Piece(chest, "outfit3", "shoe", 380, (-0.09, 0.90, zf - 0.07), (0.09, 1.04, zf + 0.05), 0.0032, parts=only_trunk), Piece(panel, "outfit3", "shoe", 90, (-0.07, 0.92, zf), (0.07, 1.02, zf + 0.04), 0.0024, parts=only_trunk, tone=dark(0.26)),
        Piece(dial, "outfit3", "shoe", 260, (-0.06, 0.96, zf), (0.06, 1.02, zf + 0.05), 0.0022, parts=only_trunk), lamp(-0.032, "outfit2"), lamp(0.0, "outfit5"), lamp(0.032, "outfit4"),
        Piece(lambda p: tube(p, front, [0.0105] * len(front), 6, 0.3), "outfit3", "shoe", 370, (-0.05, 0.78, -0.10), (0.24, 1.0, 0.26), 0.0034, parts=only_trunk, tone=htone), Piece(lambda p: tube(p, hose[4:], [0.0102] * 3, 6, 0.3), "outfit3|pack", "shoe", 170, (0.05, 0.78, -0.20), (0.24, 1.0, 0.06), 0.0034, parts=only_trunk, tone=htone),
        Piece(frame, "outfit3|pack", "shoe", 300, (-0.16, 0.76, zb - 0.06), (0.16, 1.14, zb + 0.08), 0.0042, parts=only_trunk), Piece(pack, "outfit|pack", "cloth", 900, (-0.16, 0.76, zb - 0.13), (0.16, 1.14, zb + 0.05), 0.0036, parts=only_trunk, tone=ptone)],
        list(dict.fromkeys(SLEEVES + LEGS + ["skin:hands"])), [dict(cell="star", x=A(B, -0.094, -0.088), y=1.045, w=0.034, slot="outfit2")])

# ---------------------------------------------------------------- the pirate
def tube_cloth(B, sd, ts, rs, n, thick, wave=None):
    """hanging cloth round an arm: rows at the places ts along it (see along()) with the radii rs; wave(angle) -> how much each row's radius waves (one number per row)"""
    m = 1 if sd == "left" else -1; a = np.linspace(-np.pi, np.pi, n, endpoint=False); P = np.zeros((n, len(ts), 3))
    for k, (t, r) in enumerate(zip(ts, rs)):
        c, u = along(B, sd, t); f = unit(V(0, 0, 1) - u * float(u[2])); o = unit(np.cross(u, f)) * m; R = r + (wave(a)[k] if wave else 0.0 * a); P[:, k] = c + (f[None] * np.cos(a)[:, None] - o[None] * np.sin(a)[:, None]) * R[:, None]
    G = Cloth(P, thick); mid = P.mean(0)[None]
    return G if np.einsum("ijk,ijk->", G.N, P - mid) > 0 else Cloth(P[::-1], thick)
def studs(at, r, h, n=9):
    """round buttons: at = [(middle on the cloth, normal), ...], r wide, h high"""
    V_, N_, T_, b = [], [], [], 0; a = np.arange(n) * 2 * np.pi / n
    for c, w in at:
        c, w = np.asarray(c, np.float64), unit(np.asarray(w, F32)).astype(np.float64); x = np.cross(w, (0.0, 1.0, 0.0) if abs(w[1]) < 0.9 else (1.0, 0.0, 0.0)); x /= np.linalg.norm(x); y = np.cross(w, x); e = np.cos(a)[:, None] * x + np.sin(a)[:, None] * y
        V_ += [(c + w * h)[None], c + e * r * 0.62 + w * h * 0.84, c + e * r + w * h * 0.30, c + e * r - w * 0.0030]; N_ += [w[None], units(w + 0.45 * e), units(w * 0.55 + e), e]
        i = np.arange(n); j = (i + 1) % n; T_.append(np.stack([0 * i, 1 + i, 1 + j], 1) + b)
        for k in (0, 1): p, q = 1 + k * n, 1 + (k + 1) * n; T_ += [np.stack([p + i, q + i, q + j], 1) + b, np.stack([p + i, q + j, p + j], 1) + b]
        b += 1 + 3 * n
    v, n_, t = np.concatenate(V_).astype(F32), np.concatenate(N_).astype(F32), np.concatenate(T_).astype(np.int32); fn = np.cross(v[t[:, 1]] - v[t[:, 0]], v[t[:, 2]] - v[t[:, 0]]); bad = np.einsum("ij,ij->i", fn, n_[t].sum(1)) < 0; t[bad] = t[bad][:, ::-1]; return v, n_, t
def join(*ms):
    """several meshes in one"""
    b = np.cumsum([0] + [len(m[0]) for m in ms]); return np.concatenate([m[0] for m in ms]), np.concatenate([m[1] for m in ms]), np.concatenate([m[2] + k for m, k in zip(ms, b)]).astype(np.int32)
def onto(f, q, lift=0.0, n=60):
    """points moved along z onto the front of f, lift over it"""
    q = np.asarray(q, F32).copy()
    for _ in range(n): q[:, 2] -= np.clip(f(q) - lift, -0.02, 0.02) * 0.8
    return q

def pirate(B):
    """a pirate captain: a long open coat with wide lapels, big turned-back cuffs and gold buttons over a loose shirt with a frill, a sash under a belt with a big buckle, breeches and stockings"""
    T = Top(B, A(B, 0.0195, 0.0145), 0.842, sc(B, 0.0635, 0.0610, 0.0540), 1.72, (1.164, nk(B, 0.0690), 0.40), flare=0.0, loose=A(B, 0.50, 0.35), nape=1.20)
    T.body_folds(1.1, waist=False); T.cap_folds(1.3); T.elbow_folds(1.3)
    I = Top(B, A(B, 0.0100, 0.0065), 0.790, sc(B, 0.0500, 0.0500, 0), 0.20, (1.168, nk(B, 0.0530), 0.42), flare=0.0, loose=A(B, 0.62, 0.36)); I.body_folds(0.8, waist=False)
    for m in (1, -1): I.fold([(.052 * m, 1.02, .12), (.046 * m, .95, .12), (.030 * m, .885, .12)], .0050, .0110); I.fold([(.026 * m, .965, .12), (.020 * m, .92, .12), (.012 * m, .875, .12)], .0044, .0100)
    gapw = lambda y: 0.030 + 0.046 * step(1.16, 0.86, y)
    def shell(p):
        gap = np.maximum(np.abs(p[:, 0]) - gapw(p[:, 1]), 0.02 - p[:, 2]); d = smax(T.raw(p), np.minimum(T.hem_line(p) - p[:, 1], 0.185 - np.abs(p[:, 0])), 0.006); o, h = T.hole(p); d = smax(smax(d, -smax(o, -0.055 - h, 0.006), 0.006), -gap, 0.008); return smax(d, -smax(I.smooth(p) + 0.0025, 0.02 - p[:, 2], 0.01), 0.004)
    inner = lambda p: smax(smax(smax(I(p), np.abs(p[:, 0]) - 0.108 + 0.044 * step(1.02, 1.09, p[:, 1]), 0.01), 0.0 - p[:, 2], 0.01), 0.836 - p[:, 1], 0.004)
    # ---- the coat's tails
    ys = [.36, .44, .54, .62, .70, .77, .83, .90]
    L = Loft(ys, A(B, [.215, .194, .180, .177, .174, .162, .147, .138], [.218, .200, .185, .180, .176, .159, .133, .120]), A(B, [.190, .180, .168, .158, .147, .136, .122, .113], [.186, .176, .162, .150, .137, .124, .110, .100]),
             A(B, [.208, .198, .183, .168, .151, .133, .113, .103], [.208, .198, .183, .168, .150, .130, .107, .095]), n=2.06, cz=-0.004)
    HEM, TOP = 0.432, 0.868; M = 53; xe = lambda y: 0.078 + 0.050 * step(0.86, 0.44, y)
    fold = lambda a, y: ((np.cos(9 * a + 0.8 * np.sin(2 * a + 0.4) + 0.6)), step(0.80, 0.42, y))
    # (at the sides the coat is narrow and its folds shallow: the hands hang there)
    e_ = lambda a: step(0.55, 1.05, np.abs((a + np.pi) % (2 * np.pi) - np.pi))                          # the front edges fall straight
    vent = lambda a, y: np.exp(-((np.abs(a) - np.pi) / 0.075) ** 2) * step(0.80, 0.70, y)
    up_ = np.concatenate([[0, 0.017], np.linspace(0.017, TOP - HEM, 11)[1:]])[None, :]; y = HEM + up_ + 0.0 * np.zeros((M, 1))
    rb = lambda a: around(T.L, a, np.full(np.shape(a), 0.860))[0] - 0.0050
    def surf(a): r, cz = around(L, a, y); w, k = fold(a, y); r = r + (0.0150 - 0.0120 * np.sin(a) ** 4) * w * k * e_(a) - 0.020 * vent((a + np.pi) % (2 * np.pi) - np.pi, y); q = step(0.862, 0.800, y); return r * q + rb(a) * (1 - q), cz
    ae = np.full((M, y.shape[1]), 0.6)
    for _ in range(30): r, cz = surf(ae); ae = ae + (xe(y) - r * np.sin(ae)) / r
    u = np.concatenate([[0, 0.0135], np.linspace(0.0135, 1 - 0.0135, M - 2)[1:-1], [1 - 0.0135, 1]])[:, None]; a = ae + (2 * np.pi - 2 * ae) * u; r, cz = surf(a)
    G = Cloth(np.stack([r * np.sin(a), y, r * np.cos(a) + cz], 2), 0.0080, ring=False); weigh = skirt_weigh(B, hem=0.42)
    def tone(p, n):
        b = azi(p, -0.004); w, k = fold(b, p[:, 1]); out = 0.87 + 0.17 * w * k * e_(b) - 0.38 * vent(b, p[:, 1]); s_ = n[:, 0] * np.sin(b) + n[:, 2] * np.cos(b)
        return (np.clip(out, 0.4, 1.0) * np.where(s_ < -0.2, 0.55, 1.0)).astype(F32)
    tails = lambda r0, r1, c0, c1, **k: Piece(None, *k.pop("how"), 0, *ALL, weigh=weigh, tone=tone, mesh=lambda: G.part(c0, c1).mesh(r0, r1, **k))
    # ---- lapels, collar, cuffs, buttons
    y0, y1 = 0.872, 1.140; wide = lambda y: A(B, 0.062, 0.057) * np.clip(np.interp(y, [y0, 0.96, 1.08, 1.150], [0.34, 0.68, 1.0, 1.02]), 0, 2)
    def leaf(m, o0, o1, nc, lift, thick):
        o = np.linspace(o0, o1, nc); P = np.zeros((nc, 13, 3), F32)
        for i, k in enumerate(o): yy = np.linspace(y0 - 0.010 * k, y1 - 0.034 * k, 13); P[i] = np.stack([m * (gapw(yy) - 0.0035 + k * wide(yy)), yy, np.full(13, 0.20)], 1)
        q = onto(T.smooth, P.reshape(-1, 3)).reshape(P.shape); g = gradient(T.smooth, q.reshape(-1, 3), 0.003)[0].reshape(P.shape); return sheet(q + g * (lift + 0.0020 * np.sin(np.pi * np.clip(o, 0, 1)) + 0.0010 * o)[:, None, None], thick)
    lap = lambda: join(*[leaf(m, 0.0, 0.92, 5, 0.0032, 0.0040) for m in (1, -1)]); pipe = lambda: join(*[leaf(m, 0.88, 1.03, 3, 0.0036, 0.0056) for m in (1, -1)])
    neck = collar(T, y=1.166, half=0.022, slot="outfit2", tris=600, gap=0.036, open_=0.12); cn, ax = V(0, 1.166, -0.034), unit((0, 1, 0.38)); neck.paint = [(lambda p: (p - cn) @ ax + 0.30 * np.maximum(-(p - cn)[:, 2], 0), 0.0385, 1.0, "outfit3")]
    inner_ = lambda a: np.maximum(-np.sin(a), 0) ** 1.5                                              # cuffs and frills are flatter on the side of the body, where the coat's tails hang
    R = lambda t: float(T.radius(t)); C_ = {sd: tube_cloth(B, sd, (1.300, 1.342, 1.50, 1.66, 1.735, 1.745), (R(1.3) + 0.0185, R(1.34) + 0.0175, R(1.5) + 0.0120, R(1.66) + 0.0075, R(1.72) + 0.0045, R(1.72) - 0.0040), 24, 0.0060, lambda a: [-k * inner_(a) for k in (0.0100, 0.0095, 0.0070, 0.0045, 0.0015, 0.0)]) for sd, _ in SIDES}
    def spot(sd, t, deg, out): c, u_ = along(B, sd, t); m = 1 if sd == "left" else -1; f = unit(V(0, 0, 1) - u_ * float(u_[2])); o = unit(np.cross(u_, f)) * m; k = np.radians(deg); w = f * np.cos(k) - o * np.sin(k); return c + w * (R(t) + out), w
    at = [spot(sd, t, 62, o) for sd, _ in SIDES for t, o in ((1.44, 0.0165), (1.56, 0.0130), (1.67, 0.0100))]
    def on(f, x, y_, lift, side=1): q = snap(f, [(x, y_, 0.2 * side)]); g = gradient(f, q, 0.003)[0]; return q[0] + g[0] * lift, g[0]
    for m in (1, -1):
        for y_, k in ((1.070, 0.60), (1.010, 0.60), (0.950, 0.58), (0.895, 0.52)): at.append(on(T.smooth, m * (gapw(y_) + k * float(wide(y_))), y_, 0.0068))
        at.append(on(T.smooth, 0.044 * m, 0.862, 0.0005, -1))
    # ---- shirt: a stand round the neck, the frill, full sleeves with a frill
    band_ = collar(I, y=1.167, R0=A(B, 0.0575, 0.0520), half=0.0135, slot="outfit5", tris=420, open_=0.02)
    def frill(k):
        y_, h, w0, w1 = 1.142 - 0.043 * k, 0.058, 0.015 + 0.004 * k, 0.032 + 0.008 * k; u = np.linspace(-1, 1, 23)[:, None]; v = np.array([0.0, 0.45, 1.0])[None, :]; x = u * (w0 + (w1 - w0) * v ** 0.8); yy = y_ - h * v * (1 - 0.16 * np.abs(u) ** 2) + 0.0 * u
        q = onto(I.smooth, np.stack([x, yy, np.full(x.shape, 0.20)], 2).reshape(-1, 3)).reshape(23, 3, 3); q[:, :, 2] += 0.0036 + 0.0050 * v + 0.0044 * v * np.cos(u * 4.0 * np.pi + 0.5 * k); return sheet(q, 0.0032)
    ftone = lambda p, n: np.clip(0.93 + 0.0 * p[:, 0], 0, 1).astype(F32)
    rip = lambda a: [0.0010 * np.cos(6 * a), 0.0020 * np.cos(6 * a), 0.0022 * np.cos(6 * a + 0.4), 0.0012 * np.cos(9 * a), 0.0045 * np.cos(9 * a) - 0.0050 * inner_(a), 0.0080 * np.cos(9 * a) - 0.0110 * inner_(a)]
    sl = lambda sd: tube_cloth(B, sd, (1.62, 1.79, 1.87, 1.915, 1.985, 2.085), list(sc(B, 0.0450, 0.0470, 0.0395)) + [A(B, 0.0335, 0.0305), A(B, 0.0430, 0.0395), A(B, 0.0560, 0.0520)], 28, 0.0036, rip)
    def sleeves():
        out = []
        for sd, _ in SIDES: g = sl(sd); g = Cloth(g.P[:, ::-1][::-1], 0.0036); out.append(g.mesh(0, None, 2, hem=True))          # rows from the frill's edge up
        return join(*out)
    # ---- sash, belt, breeches, stockings
    K = Legs(B, sc2(B, 0.0855, 0.0890, 0.0800, 0.0530, 0.0480), 0.318, top=0.800, grow=0.0100, low=0.0); K.hip_folds(1.1)
    for sd, m in SIDES: K.ring(sd, .372, -100, 60, .0060, .0140, .020 * m); K.ring(sd, .392, 80, 250, .0062, .0140, -.018 * m); K.ring(sd, .440, -60, 100, .0056, .0170, .06 * m); K.ring(sd, .470, 100, 230, .0050, .0170, -.05 * m)
    W = lambda p: smin(I.trunk(p), K.L(p, 0.0, 0.648, 0.800, 0.026), 0.020); front = lambda p: 0.0 - p[:, 2]
    seat = lambda p: K(p) + 0.020 * np.exp(-(p[:, 0] / 0.045) ** 2) * step(-0.030, -0.075, p[:, 2]) * step(0.52, 0.60, p[:, 1]) + 0.009 * step(0.120, 0.165, np.abs(p[:, 0])) * step(0.400, 0.460, p[:, 1]) * step(0.680, 0.600, p[:, 1])          # flatter behind the coat's back pleat (in a run the seat came through its bottom) and at the outer side under the coat
    slope = lambda p: 0.10 * p[:, 0] * 0.6
    def under(p):                                          # what is worn under the coat stays inside it
        a = azi(p, -0.004); r, cz = around(L, a, p[:, 1]); q = step(0.862, 0.800, p[:, 1]); return np.hypot(p[:, 0], p[:, 2] - cz) - (r * q + rb(a) * (1 - q)) + 0.0090
    sash_ = layer(W, lambda p: np.maximum(ring_(0.792, 0.872, slope)(p), front(p)), 0.0085, 0.004)
    belt_ = layer(W, lambda p: np.maximum(ring_(0.817, 0.849, slope)(p), front(p)), 0.0130, 0.003)
    sash, belt = [lambda p, f=f, o=o: smax(f(p), np.maximum(np.minimum(under(p) + o, np.abs(p[:, 0]) - 0.066), np.abs(p[:, 0]) - 0.088), 0.003) for f, o in ((sash_, 0.0), (belt_, 0.001))]
    bk = lambda p: np.maximum(np.abs(p[:, 0] + 0.004) - 0.034, np.abs(p[:, 1] - 0.833) - 0.0275)
    buckle = layer(W, lambda p: np.maximum(smax(bk(p), -(bk(p) + 0.0105), 0.003), front(p)), 0.0185, -0.004)
    ends = layer(lambda p: np.minimum(K.smooth(p), W(p)), lambda p: np.maximum(np.minimum(pgon(p, [(0.050, 0.812), (0.082, 0.812), (0.112, 0.600), (0.084, 0.612), (0.066, 0.592)]), pgon(p, [(0.040, 0.812), (0.068, 0.812), (0.070, 0.660), (0.050, 0.644), (0.030, 0.656)]) + 0.0), 0.02 - p[:, 2]), 0.0125, 0.003)
    knot = lambda p: smax(ell(p, on(W, 0.060, 0.822, 0.010)[0], V(0.0230, 0.0215, 0.0165)) - 0.0022 * np.cos(p[:, 1] * 420 + p[:, 0] * 160), -(W(p) + 0.004), 0.003)
    stocking = lambda p: smax(smax(np.minimum(B.leg(p, "left"), B.leg(p, "right")) - mix(-0.0016, 0.0024, step(0.274, 0.300, p[:, 1])), p[:, 1] - 0.345, 0.004), 0.052 - p[:, 1], 0.004)
    pleat = lambda p, n: np.clip(0.93 + 0.08 * np.sin((p[:, 1] - slope(p)) * 400 + 1.2 * np.sin(20 * p[:, 0])), 0, 1).astype(F32)
    return Item("outfit:pirate", [
        Piece(shell, "outfit", "cloth", 2850, *ALL, 0.0042, weigh=shoulders(B, T.parts), tone=T.tone(0)),
        tails(1, None, 1, M - 2, how=("outfit", "cloth"), ends=False), tails(0, 1, 1, M - 2, how=("outfit3", "cloth"), hem=True, ends=False), tails(0, None, 0, 1, how=("outfit3", "cloth"), hem=True), tails(0, None, M - 2, M - 1, how=("outfit3", "cloth"), hem=True),
        Piece(None, "outfit2", "cloth", 0, *ALL, weigh=shoulders(B, T.parts), mesh=lap), Piece(None, "outfit3", "cloth", 0, *ALL, weigh=shoulders(B, T.parts), mesh=pipe), neck,
        Piece(None, "outfit2", "cloth", 0, *ALL, parts=only_arm, mesh=lambda: join(*[g.mesh(1, None, 2) for g in C_.values()])), Piece(None, "outfit3", "cloth", 0, *ALL, parts=only_arm, mesh=lambda: join(*[g.mesh(0, 1, hem=True) for g in C_.values()])),
        Piece(None, "outfit3", "shoe", 0, *ALL, weigh=shoulders(B, T.parts), mesh=lambda: studs(at, 0.0088, 0.0050, 8)),
        Piece(inner, "outfit5", "cloth", 760, *ALL, 0.0045, parts=only_trunk, tone=I.tone(0)), band_, Piece(None, "outfit5", "cloth", 0, *ALL, parts=only_trunk, tone=ftone, mesh=lambda: join(*[frill(k) for k in (2, 1, 0)])), Piece(None, "outfit5", "cloth", 0, *ALL, parts=only_arm, mesh=sleeves),
        Piece(sash, "outfit2", "cloth", 480, (-0.25, 0.76, -0.03), (0.25, 0.90, 0.25), 0.0034, parts=only_trunk, tone=pleat), Piece(belt, "outfit4", "shoe", 300, (-0.25, 0.78, -0.03), (0.25, 0.88, 0.25), 0.0034, parts=only_trunk), Piece(buckle, "outfit3", "shoe", 300, (-0.06, 0.78, 0.03), (0.06, 0.89, 0.25), 0.0026, parts=only_trunk),
        Piece(ends, "outfit2", "cloth", 420, (0.0, 0.57, 0.0), (0.14, 0.84, 0.26), 0.0034, weigh=weigh, foot=False, tone=dark(0.93)), Piece(knot, "outfit2", "cloth", 220, (0.02, 0.78, 0.0), (0.12, 0.87, 0.26), 0.0030, parts=only_trunk),
        Piece(seat, "outfit4|legs", "cloth", 1550, (-0.34, 0.28, -0.24), (0.34, 0.84, 0.26), 0.0045, foot=False, tone=K.shade()), K.cuff(0.0125, "outfit3|legs", 480, 0.0032, 0.0030), Piece(stocking, "outfit5|legs", "cloth", 560, (-0.34, 0.03, -0.20), (0.34, 0.37, 0.20), 0.0040, tone=dark(0.94))],
        [z for z in dict.fromkeys(SLEEVES + LEGS + ["skin:torso"]) if z != "shoes/shaft"])

# ---------------------------------------------------------------- the ninja
def ribbon(f, pts, half, lift, thick, n, cols=3):
    """a flat band that lies on f along the points pts: half its width and lift over the cloth (each a number, or one per row)"""
    c = spline([tuple(map(float, q)) for q in pts], 12).astype(np.float64); s = np.concatenate([[0], np.cumsum(np.linalg.norm(np.diff(c, axis=0), axis=1))]); c = np.stack([np.interp(np.linspace(0, s[-1], n), s, c[:, k]) for k in range(3)], 1).astype(F32)
    q = project(f, c, 10, 0.03); g = gradient(f, q, 0.003)[0]; o = units(np.cross(g, np.gradient(q, axis=0))); w = (np.zeros(n) + half)[:, None]
    P = np.stack([q + o * w * k for k in np.linspace(-1, 1, cols)]).reshape(-1, 3).astype(F32); P = project(f, P, 8, 0.03); P = P + gradient(f, P, 0.003)[0] * np.tile(np.zeros(n) + lift, cols)[:, None].astype(F32); return sheet(P.reshape(cols, n, 3), thick)
def bound(f, frame, s0, s1, turns, off, lip, slant, n=18, close=0.004):
    """a limb wound with strips of cloth: frame(s) -> (middle, front, outer side) of the limb at s; from s0 (tucked in) to s1, each turn's lower edge stands lip over the next; off: metres over f (a number, or a function of s); close: how far under off the last edge is tucked in"""
    a = np.linspace(-np.pi, np.pi, n, endpoint=False); V_, N_, T_, b = [], [], [], 0; i = np.arange(n); j = (i + 1) % n
    def ring(s, h):
        P = np.zeros((n, 3), F32); D = np.zeros((n, 3), F32)
        for k in range(n): c, x, o = frame(float(np.clip(s + slant * np.cos(a[k] - 0.6), min(s0, s1) - 0.2, max(s0, s1) + 0.2))); D[k] = x * np.cos(a[k]) + o * np.sin(a[k]); P[k] = c
        r = np.full(n, 0.045, F32)
        for _ in range(40): r -= np.clip(f(P + D * r[:, None]) - h, -0.01, 0.01) * 0.85
        return P + D * r[:, None], D
    step_ = (s1 - s0) / turns; rows = []; o = off if callable(off) else lambda s: off
    for k in range(turns): a_, b_, last = s0 + step_ * k, s0 + step_ * (k + 1), k == turns - 1; rows += [(a_, o(a_), b_, o(b_) + lip), (b_, o(b_) + lip, s0 + step_ * (k + (0.90 if last else 1.06)), o(b_) - (close if last else 0.0004))]
    for s_, h0, e_, h1 in rows:
        (p, d), (q, _) = ring(s_, h0), ring(e_, h1); t = np.roll(p, -1, 0) - np.roll(p, 1, 0); g = units(np.cross(t, q - p)); g = g * np.sign((g * d).sum(1).mean() if abs((g * d).sum(1).mean()) > 0.35 else float((g @ (frame(s1)[0] - frame(s0)[0])).mean()))
        V_ += [p, q]; N_ += [g, g]; T_ += [np.stack([i, i + n, j + n], 1) + b, np.stack([i, j + n, j], 1) + b]; b += 2 * n
    v, n_, t = np.concatenate(V_).astype(F32), np.concatenate(N_).astype(F32), np.concatenate(T_).astype(np.int32); fn = np.cross(v[t[:, 1]] - v[t[:, 0]], v[t[:, 2]] - v[t[:, 0]]); bad = np.einsum("ij,ij->i", fn, n_[t].sum(1)) < 0; t[bad] = t[bad][:, ::-1]; return v, n_, t
def ninja(B):
    """a ninja without the hood: a jacket wrapped left over right with a bold edge, a sash with a knot and two ends, forearms and shins wound with strips of cloth and tied crosswise, slim trousers"""
    T = Top(B, A(B, 0.0135, 0.0105), 0.708, sc(B, 0.0575, 0.0560, 0.0520), 1.36, (1.164, nk(B, 0.0655), 0.40), flare=0.012, loose=A(B, 0.36, 0.20), nape=1.10)
    T.body_folds(0.9, waist=False); T.cap_folds(1.2); T.elbow_folds(1.0)
    xo = lambda y: 0.058 - 0.128 * (1.150 - y) / 0.300; xu = lambda y: -xo(y)                      # the edges of the upper and the lower panel
    def main(p):
        x, y = p[:, 0], p[:, 1]; v = np.maximum(np.maximum(x - xo(y), xu(y) - x), -p[:, 2]); return smax(T(p), -v, 0.004)
    I = Top(B, A(B, 0.0060, 0.0062), 0.90, sc(B, 0.0480, 0.0480, 0), 0.10, (1.176, nk(B, 0.0465), 0.42), flare=0.0, loose=0.1)
    inner = lambda p: smax(smax(smax(I(p), np.abs(p[:, 0]) - 0.088, 0.01), -0.075 - p[:, 2], 0.01), 0.965 - p[:, 1], 0.004)
    neck = collar(I, y=1.162, R0=A(B, 0.0600, 0.0545), half=0.0205, slot="outfit4", tris=520, open_=0.10)
    # ---- the bold edge: from the back of the neck down the front, left over right
    hw = 0.0145; back = [(0.0, 1.139, -0.126), (0.046, 1.143, -0.106), (0.074, 1.148, -0.052), (0.075, 1.144, 0.008)]
    side = lambda m, ys: [(m * x, y, z) for x, y, z in back] + list(onto(T.smooth, [(m * (xo(y) + hw * 0.75), y, 0.20) for y in ys]))
    edge = lambda: ribbon(T.smooth, side(-1, (1.110, 1.070, 1.03, 0.990))[:0:-1] + side(1, (1.110, 1.06, 1.01, 0.96, 0.91, 0.87, 0.845)), hw, np.interp(np.arange(52), [0, 14, 24, 48, 51], [0.0026, 0.0030, 0.0056, 0.0056, 0.0010]), 0.0050, 52)
    skirt_ = lambda: ribbon(T.smooth, [(-0.050, 0.812, 0.12), (-0.046, 0.77, 0.13), (-0.040, 0.7125, 0.13)], 0.0085, 0.0034, 0.0044, 8)
    # ---- the sash
    slope = lambda p: 0.05 * p[:, 0]
    pleat = lambda p, n: np.clip(0.90 + 0.12 * np.sin((p[:, 1] - slope(p)) * 330 + 1.0 * np.sin(18 * p[:, 0])), 0, 1).astype(F32)
    sash = Piece(layer(T.trunk, ring_(0.795, 0.866, slope), 0.0085, 0.005), "outfit2", "cloth", 1000, (-0.3, 0.76, -0.3), (0.3, 0.91, 0.3), 0.0036, parts=only_trunk, tone=pleat)
    def on(f, x, y_, lift): q = snap(f, [(x, y_, 0.2)]); g = gradient(f, q, 0.003)[0]; return q[0] + g[0] * lift
    kc = on(T.trunk, 0.058, 0.832, 0.0125); knot = lambda p: smax(ell(p, kc, V(0.0200, 0.0255, 0.0160)) - 0.0013 * np.cos(p[:, 0] * 300 + 40 * p[:, 1]), -(T.trunk(p) + 0.004), 0.003)
    # ---- trousers, then the wound shins
    K = Legs(B, sc2(B, 0.0805, 0.0760, 0.0705, 0.0665, 0.0665), 0.330, top=0.800, grow=0.0090, low=0.0); K.hip_folds(1.1)
    for sd, m in SIDES: K.ring(sd, .384, -100, 60, .0050, .0140, .020 * m); K.ring(sd, .404, 80, 250, .0052, .0140, -.018 * m); K.ring(sd, .446, -60, 100, .0048, .0170, .06 * m)
    lap = lambda p: np.minimum(T.smooth(p), K.smooth(p)); w_ = np.interp(np.arange(14), [0, 4, 13], [0.010, 0.0155, 0.0200])
    ends = lambda: join(ribbon(lap, [(0.050, 0.815, 0.14), (0.042, 0.765, 0.15), (0.026, 0.705, 0.14), (0.014, 0.662, 0.13)], w_, 0.0065, 0.0050, 14), ribbon(lap, [(0.063, 0.815, 0.14), (0.067, 0.765, 0.14), (0.064, 0.700, 0.14), (0.058, 0.635, 0.13)], w_, 0.0105, 0.0050, 14))
    def shin(sd):
        c = lambda y: K.axis(sd, y)[0] if y >= K.hem else None; S, E, H = B.leg_line(sd); m = 1 if sd == "left" else -1
        def fr(y): k = (y - E[1]) / (H[1] - E[1]); u = unit(H - E); x = unit(V(0, 0, 1) - u * float(u[2])); return E + (H - E) * k, x, unit(np.cross(u, x)) * -m
        return fr
    def fore(sd):
        m = 1 if sd == "left" else -1
        def fr(t): c, u = along(B, sd, max(t, 1.0001)); x = unit(V(0, 0, 1) - u * float(u[2])); return c, x, -unit(np.cross(u, x)) * m
        return fr
    al, aa = 0.0070, 0.0066; at = lambda s: float(mix(0.0040, al, step(0.100, 0.200, np.asarray(s))))                      # thinner at the ankle, where it goes into a boot
    legs = lambda: join(*[bound(lambda p, sd=sd: B.leg(p, sd), shin(sd), 0.342, 0.120, 7, at, 0.0024, 0.004 * m, 20, close=0.0060) for sd, m in SIDES])
    sock = lambda p: smax(smax(np.minimum(B.leg(p, "left"), B.leg(p, "right")) - mix(0.0008, 0.0024, step(0.112, 0.128, p[:, 1])), p[:, 1] - 0.150, 0.004), 0.050 - p[:, 1], 0.004)                      # from under the cloth down into any shoe
    def low(p): k = step(0.250, 0.190, p[:, 1])[:, None]; return (B.weights(p, None, False, None) * (1 - k) + B.weights(p, None, True, None) * k).astype(F32)                      # the shin's cloth goes with the foot as a shoe does
    arms = lambda: join(*[bound(lambda p, sd=sd: B.arm(p, sd), fore(sd), 1.24, 1.93, 7, aa, 0.0028, 0.035 * m, 18) for sd, m in SIDES])
    def cords(f, fr, s0, s1, turns, r, h, half):
        out = []
        for g in (1, -1):
            pts = []
            for k in np.linspace(0, 1, 15): s = s0 + (s1 - s0) * k; c, x, o = fr(s); a = g * (np.pi * turns * (k - 0.5)) + np.pi * (turns % 1); pts.append(c + (x * np.cos(a) + o * np.sin(a)) * r)
            out.append(ribbon(f, pts, half, h + (0.0008 if g > 0 else 0.0), 0.0030, 22))
        return join(*out)
    def tie(f, fr, s, r, h, half): return ribbon(f, [fr(s)[0] + (fr(s)[1] * np.cos(a) + fr(s)[2] * np.sin(a)) * r for a in np.linspace(0, 2 * np.pi, 13)], half, h, 0.0034, 19)
    lc = lambda: join(*[tie(lambda p, sd=sd: B.leg(p, sd) - at(0.131) - 0.0024, shin(sd), 0.131, 0.05, 0.0030, 0.0062) for sd, _ in SIDES], *[cords(lambda p, sd=sd: B.leg(p, sd) - mix(0.0040, al, step(0.100, 0.200, p[:, 1])) - 0.0024, shin(sd), 0.318, 0.129, 4, 0.06, 0.0022, 0.0050) for sd, _ in SIDES])
    ac = lambda: join(*[tie(lambda p, sd=sd: B.arm(p, sd) - aa - 0.0028, fore(sd), 1.86, 0.04, 0.0030, 0.0056) for sd, _ in SIDES], *[cords(lambda p, sd=sd: B.arm(p, sd) - aa - 0.0028, fore(sd), 1.36, 1.86, 3, 0.045, 0.0022, 0.0046) for sd, _ in SIDES])
    return Item("outfit:ninja", [
        Piece(main, "outfit", "cloth", 3900, *ALL, 0.0042, parts=T.parts, weigh=shoulders(B, T.parts), tone=T.tone(0, depth=0.42)), Piece(inner, "outfit4", "cloth", 480, *ALL, 0.0038, parts=only_trunk, tone=I.tone(0)), neck,
        Piece(None, "outfit2", "cloth", 0, *ALL, weigh=shoulders(B, T.parts), mesh=lambda: join(edge(), skirt_())), sash, Piece(knot, "outfit2", "cloth", 260, (0.02, 0.78, 0.0), (0.12, 0.89, 0.26), 0.0030, parts=only_trunk),
        Piece(None, "outfit2", "cloth", 0, *ALL, parts=trunk_legs, foot=False, mesh=ends), T.band(0.014, "outfit2", 400, over=-0.0020, deep=0.003, thick=0.0026),
        Piece(K, "outfit", "cloth", 2300, (-0.34, 0.28, -0.24), (0.34, 0.84, 0.26), 0.0045, foot=False, tone=K.shade(depth=0.42)), K.cuff(0.0110, "outfit2", 440, 0.0012, 0.0030),
        Piece(None, "outfit3", "cloth", 0, *ALL, weigh=low, mesh=legs), Piece(sock, "outfit", "cloth", 240, (-0.34, 0.03, -0.20), (0.34, 0.17, 0.20), 0.0040, tone=dark(0.55)), Piece(None, "outfit3", "cloth", 0, *ALL, parts=only_arm, mesh=arms),
        Piece(None, "outfit2", "cloth", 0, *ALL, weigh=low, mesh=lc), Piece(None, "outfit2", "cloth", 0, *ALL, parts=only_arm, mesh=ac)],
        list(dict.fromkeys(SLEEVES + LEGS)), [dict(cell="leaf", y=1.000, w=0.120, back=True, slot="outfit2")])

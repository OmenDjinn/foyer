# More shoes: high-tops and sandals. In the frame of a foot, as shoes.py has it: x outwards, y up from the floor, z along the foot from under the ankle.
import numpy as np
from sdf import *
from wear import *
from shoes import Shoe, dark

def leg_r(B, y):
    """the radius of the bare leg at a height of the world (by the area of its section)"""
    H = B.rig.M["leftFoot"]; g = np.linspace(-0.09, 0.09, 121); x, z = np.meshgrid(g, g); p = np.stack([H[0] + x.ravel(), np.full(x.size, y), H[2] + z.ravel()], 1).astype(F32)
    return float(np.sqrt((B.leg(p, "left") < 0).sum() * (g[1] - g[0]) ** 2 / np.pi))
def sides(s, g, far=FAR):
    """as Shoe.both, for shapes that also need the world's points (the leg's skin): g(points of the foot's frame, points of the world, side) in metres of the world"""
    def f(p):
        d = np.full(len(p), far, F32)
        for sd, m in SIDES:
            on = p[:, 0] * m > -0.02
            if on.any(): d[on] = np.minimum(d[on], g(s.local(p[on], sd, m), p[on], sd))
        return d
    return f
def bars(s, up, rows, r=0.0046, lift=0.0012):
    """laces: bars across the front, put onto the upper. rows: (x, y, z) of the middle near the surface, half the width"""
    L = []
    for x0, y, z, w in rows:
        x = np.linspace(-1, 1, 7); L.append(project(lambda p: up(p) - lift, np.stack([x0 + x * w, np.full(7, y) - 0.10 * w * x * x, np.full(7, z) - 0.06 * w * x * x], 1).astype(F32), 14, 0.02))
    def f(q):
        d = np.full(len(q), FAR, F32)
        for c in L: d = np.minimum(d, tube(q, c, [r * 0.72, r, r * 1.04, r * 1.06, r * 1.04, r, r * 0.72], 3, 0.05))
        return d
    f.mid = [c[3] for c in L]; return f

def ankle(B, foot, leg):
    """weights for a shoe with a shaft. The body bends the ankle within 6 cm of height; there a stiff shaft folds into sharp shards when the foot is pulled far up (sitting on
    the floor). These spread the bend from `foot` (below it all foot) to `leg` (above it all leg; heights of the world); the skin under the shaft is hidden up to y 0.161"""
    I = B.rig.idx
    def f(v):
        W = np.array(B.weights(v, None, True, None))
        for sd, _ in SIDES:
            lo, ft, to = I[sd + "LowerLeg"], I[sd + "Foot"], I[sd + "Toes"]; t = W[:, lo] + W[:, ft] + W[:, to]; k = step(leg, foot, v[:, 1]); q = W[:, to] / np.maximum(W[:, ft] + W[:, to], 1e-6)
            W[:, lo] = t * (1 - k); W[:, ft] = t * k * (1 - q); W[:, to] = t * k * q
        return W
    return f
def ready(s, up, q, T, away=None):
    """both feet of a thin surface that is given point for point (q in the foot's frame, triangles T) as make.py takes it: (points, normals, triangles). It lies on the upper and
    has its normals; away: (n, 3) in the foot's frame, how much each normal leans outwards (at a rim that turns down to the upper)"""
    vs, ns, ts = [], [], []; away = 0 * q if away is None else away
    for sd, m in SIDES:
        H, F = s.B.rig.M[sd + "Foot"], s.B.rig.R[sd + "Foot"]; w = lambda q: (np.stack([q[:, 0] * m, q[:, 1] * s.high, q[:, 2] * s.short], 1) * s.G) @ F.T                              # back from the foot's frame (Shoe.local)
        v = (w(q) + V(H[0], 0, H[2])).astype(F32); g, _ = gradient(s.both(up), v, 0.0012); nn = g + w(away) / s.G; nn /= norm(nn)[:, None]
        c = np.cross(v[T[:, 1]] - v[T[:, 0]], v[T[:, 2]] - v[T[:, 0]]); t = np.where(((c * nn[T].sum(1)).sum(1) < 0)[:, None], T[:, ::-1], T) + len(q) * len(vs); vs.append(v); ns.append(nn.astype(F32)); ts.append(t)
    return np.concatenate(vs), np.concatenate(ns), np.concatenate(ts)
def badge(s, up, y, z, rings, lifts, n=24):
    """a round flat thing on the outer side of the upper, as a ready surface (a shape of 4 cm with a budget of 200 triangles gets a polygon for an outline): circles of the
    radii `rings` round (y, z) of the foot's frame, `lifts` above the upper, joined by bands; the first radius 0 is the middle. Both feet"""
    a = np.arange(n) * 2 * np.pi / n; P = []; T = []; O = []
    for r, u in zip(rings, lifts):
        o = np.zeros((1, 3), F32) if r == 0 else np.stack([0 * a, np.sin(a), np.cos(a)], 1).astype(F32); q = V(0, y, z) + r * o; lo, hi = np.zeros(len(q), F32), np.full(len(q), 0.10, F32)
        for _ in range(26): q[:, 0] = (lo + hi) / 2; k = up(q) < u; lo = np.where(k, q[:, 0], lo); hi = np.where(k, hi, q[:, 0])                         # where a line from the side meets the upper
        P.append(q); O.append(0.75 * o * (r / max(rings)) ** 8)
    at = np.cumsum([0] + [len(q) for q in P]); j = np.arange(n); k = (j + 1) % n
    for i in range(len(P) - 1):
        if len(P[i]) == 1: T.append(np.stack([0 * j, at[1] + j, at[1] + k], 1)); continue
        A_, B_ = at[i], at[i + 1]; T += [np.stack([A_ + j, B_ + j, B_ + k], 1), np.stack([A_ + j, B_ + k, A_ + k], 1)]
    q, T, O = (np.concatenate(x) for x in (P, T, O)); return Piece(None, "shoe2|shaft", "shoe", 0, s.lo, s.hi, mesh=lambda: ready(s, up, q, T, O))
def tongue_(s, up, mid, half, lift, z0, z1, rows):
    """the tongue: a strip up the front of the upper and over its top edge, as a ready surface (200 triangles of a thin shape fell into spikes on one body, and laces sank into
    it). mid: the middle in x at a height, z0: where it starts on the toe box, z1: where it ends behind the top edge; `rows` rows, evenly far apart. Returns (points, triangles, lean)"""
    a = np.linspace(-0.2, np.pi / 2, 400); C = V(0, 0.045, -0.005); o = np.stack([0 * a, np.sin(a), np.cos(a)], 1); lo, hi = np.zeros(400), np.full(400, 0.20)
    for _ in range(26): r = (lo + hi) / 2; q = (C + o * r[:, None]).astype(F32); q[:, 0] = mid(q[:, 1]); k = up(q) < 0; lo = np.where(k, r, lo); hi = np.where(k, hi, r)          # seen from inside the ankle each direction meets the front once
    q = q[(q[:, 2] < z0) & (q[:, 2] > z1)]; far = np.concatenate([[0], np.cumsum(norm(np.diff(q, axis=0)))]); q = np.stack([np.interp(np.linspace(0, far[-1], rows), far, q[:, i]) for i in range(3)], 1)
    x = V(-1, -0.95, -0.5, 0, 0.5, 0.95, 1); up_ = V(-0.0030 - lift, 0, 0, 0, 0, 0, -0.0030 - lift); n = len(x); P = np.repeat(q, n, 0).astype(F32); P[:, 0] += np.tile(x, rows) * half
    P = project(lambda p: up(p) - lift, P, 10, 0.01); g, _ = gradient(up, P, 0.0012); P = P + g * np.tile(up_, rows)[:, None]                                                    # the two outer columns go down into the canvas
    i = (np.arange(rows - 1)[:, None] * n + np.arange(n - 1)[None]).ravel(); T = np.concatenate([np.stack([i, i + 1, i + n + 1], 1), np.stack([i, i + n + 1, i + n], 1)])
    lean = np.zeros((len(P), 3), F32); lean[:, 0] = np.tile(V(-1.2, -0.5, 0, 0, 0, 0.5, 1.2), rows); return P.astype(F32), T, lean
def bare(it):
    """the pieces of these shoes take no baked shade from the trousers the model wears while it is made (make.py reads `bare`): with shorts or a skirt everything of them is
    seen, and a shade of jeans that are not there turned the white laces grey and the heel of the bare foot dark"""
    for pc in it.pieces: pc.bare = True
    return it

def hightops(B):
    """canvas basketball shoes: a shaft to above the ankle, a big rubber toe cap and a thick rubber band round a flat sole, laces up a slanted front, a round patch on the outer
    ankle, a strip up the heel that ends in a pull tab. shoe: the canvas. shoe2: the rubber (cap, band, sole), the laces, the patch, the heel strip. shoe3: the line on the
    band, the ring on the patch, the tread under the sole. No sock: the bare leg goes into the collar (the skin ends 15 mm under its edge)"""
    s = Shoe(B, 1.0, 0.94, 1.08); G = s.G; W = A(B, 0.180, 0.176); T = W / (G * 1.08)                       # W: the collar's height in the world, T: in the shoe's frame
    r = (leg_r(B, W - 0.006) + A(B, 0.0062, 0.0070)) / G; ring = 0.0050; c0 = V(0.000, 0.062, -0.012); c1 = V(*s.rim(T)); tilt = (0, 1, 0.10)
    mid = lambda y: c0[None] + (c1 - c0)[None] * np.clip((np.asarray(y, F32)[:, None] - c0[1]) / (c1[1] - c0[1]), 0, 1.15)      # the shaft's middle at a height
    def up(q, dish=True):
        d = smin(ell(q, (0.002, 0.032, 0.124), (0.0495, 0.0345, 0.0790)), ell(q, (0.000, 0.046, -0.018), (0.0390, 0.0560, 0.0525)), 0.05)                 # a long low toe box, an upright heel
        d = smin(d, cone(q, (0.002, 0.032, A(B, 0.0746, 0.080)), (0.001, 0.088, A(B, 0.0095, 0.016)), 0.0385, 0.0375), 0.030)                                     # the front: steep, so it gets into a trouser leg low down (y 0.11 jeans, 0.13 the joggers' cuff)
        d = smin(d, cone(q, c0, s.rim(T - 0.004), 0.0395, r), 0.024)                                                                                     # the shaft round the leg
        d = smax(d, smin(s.foot(q, -0.0030), smax(cone(q, (0.0, 0.094, -0.012), s.rim(T), 0.052, r + 0.006), 0.084 - q[:, 1], 0.01), 0.02), 0.012)
        d = smax(d, plane(q, s.rim(T), tilt), 0.006); d = smax(d, 0.016 - q[:, 1], 0.005)
        d = smin(d, torus(q, s.rim(T, -0.0015), r - ring * 0.45, ring, tilt, 0.85), 0.005)
        return smax(d, -ell(q, s.rim(T, 0.010), (r - ring * 1.15, 0.017, r - ring * 1.15)), 0.004) if dish else d
    full = lambda q: up(q, False)
    yp = lambda q: q[:, 1] - s.toe(q[:, 2])
    cap = s.on(full, 0.0034, lambda q: plane(q, (0, 0.030, 0.141), (0, 0.42, -1)), lambda q: 0.019 - q[:, 1])
    rubber = lambda q: np.minimum(s.sole(q, 0.0330, 0.0018, 0.0), cap(q))
    tongue = tongue_(s, full, lambda y: mid(np.minimum(y, T))[:, 0] + 0.002, 0.0215, 0.0020, 0.134, float(c1[2]) + r * 0.62, 15)
    yy = np.linspace(0.066, T - 0.014, 60); mx = mid(yy)[:, 0] + 0.002; lo, hi = mid(yy)[:, 2], np.full(60, 0.16)                                       # eight rows of laces, evenly far apart along the front
    for _ in range(20): zz = (lo + hi) / 2; k = full(np.stack([mx, yy, zz], 1).astype(F32)) < 0; lo = np.where(k, zz, lo); hi = np.where(k, hi, zz)
    far = np.concatenate([[0], np.cumsum(np.hypot(np.diff(yy), np.diff(zz)))]); ats = np.linspace(0, far[-1], 8); rows = [(np.interp(a, far, mx), np.interp(a, far, yy), np.interp(a, far, zz), 0.0195 - 0.0015 * k / 7) for k, a in enumerate(ats)]
    L = bars(s, full, rows[:4], lift=0.0026); L2 = bars(s, full, rows[4:], lift=0.0026); knot = s.bow(L2.mid[-1] + V(0, 0.0050, 0.004), 0.95)
    pc_ = V(0, 0.103, float(mid([0.103])[0, 2]) - 0.004)                                                                                                 # the patch: on the outer ankle bone
    badge_ = [badge(s, full, pc_[1], pc_[2], r_, l_) for r_, l_ in (((0, 0.0138), (0.0036, 0.0032)), ((0.0156, 0.0176, 0.0190), (0.0031, 0.0028, -0.0004)), ((0.0138, 0.0156), (0.0032, 0.0031)))]; badge_[2].slot = "shoe3|shaft"      # a plain disc with a thin dark ring near its edge
    tb = c1 + V(0, 0.004, -(r + 0.0005)); tab = lambda q: box(q, tb, (0.0085, 0.0125, 0.0036), 0.0034, rot("x", 9))
    # under long trousers the shaft is hidden from a line that lies inside the trouser leg all round, also when the ankle bends and the heel sinks out of the joggers' cuff
    # (check.py: under()): high enough at the heel, higher in front, where the foot slopes out of the leg
    cut_ = s.both(lambda q: q[:, 1] - A(B, 0.0140, 0.0180) * step(-0.020, 0.040, q[:, 2])); Y = 0.118 * G; shaft = lambda slot: (cut_, Y, 0.34, slot + "|shaft")
    # the strip up the heel is cut out of the canvas (a layer on it folded into white teeth when the foot is pulled up). Two straight cuts, one at each side of the middle, so
    # that its edges are straight; the front of the shoe and the inside of the wall lie on one side of both
    def across(q): m = mid(q[:, 1]); x = q[:, 0] - m[:, 0]; return np.where((q[:, 2] < m[:, 2]) & (full(q) > -0.0030), x, np.abs(x) + 0.0120)
    across_ = s.at(across); made = []
    def canvas(strip):
        from geo import build, cut, compact                                                                                                              # here, not above: geo needs Blender, the shapes alone do not
        if not made:
            v, n, t = build(s.both(up), s.lo, s.hi, 0.0035, 1340)
            for lv in (-0.0090, 0.0090): v, n, t = cut(v, n, t, across_(v), lv)
            made.append((v, n, t))
        v, n, t = made[0]; used, t = compact(v, t[(np.abs(across_(v[t].mean(1))) < 0.0090) == strip]); return v[used], n[used], t
    gone = lambda g: (lambda f: lambda p: f(p) < 0)(s.both(g)); under_ = gone(lambda q: full(q) - 0.0012)                                                                                                        # the backs of the laces lie in the tongue (it is 2 mm thick)
    line_ = s.at(lambda q: yp(q) - 0.0245); tread = s.at(yp)
    hid = gone(lambda q: np.minimum(rubber(q) + 0.0010, np.where(q[:, 1] < T - 0.022, up(q, False) + 0.0035, 1.0)))
    if B.name == "b": hid = (lambda h: lambda p: h(p) & (p[:, 2] < 0.092))(hid)                                        # on b the cap opens beside the toes when the foot rolls: the canvas under it stays
    it = bare(Item("shoes:hightops", [*[Piece(None, c, "shoe", 0, s.lo, s.hi, mesh=lambda k=k: canvas(k), paint=[shaft(c)], unseen=hid) for c, k in (("shoe", False), ("shoe2", True))],
                                   Piece(s.both(rubber), "shoe2", "shoe", 1040, s.lo, s.hi, 0.0030, unseen=gone(lambda q: full(q) + 0.0010), paint=[(line_, -0.0019, 0.0019, "shoe3"), (tread, -0.05, 0.0050, "shoe3")]),
                                   Piece(None, "shoe", "shoe", 0, s.lo, s.hi, mesh=lambda: ready(s, full, *tongue), paint=[shaft("shoe")], tone=dark(0.55)),
                                   Piece(s.both(L), "shoe2", "shoe", 330, s.lo, s.hi, 0.0024, unseen=under_), Piece(s.both(L2), "shoe2|shaft", "shoe", 320, s.lo, s.hi, 0.0024, unseen=under_), s.pc(knot, "shoe2|shaft", 250, 0.0022),
                                   *badge_,
                                   s.pc(tab, "shoe2|shaft", 90, 0.0022)], ["skin:feet", "skin:heels", "skin:ankles"]))
    for pc in it.pieces: pc.weigh = ankle(B, 0.066, 0.160)
    return it

def sandals(B):
    """open sandals on a bare foot: a sole with a footbed, two wide straps over the foot, one round the ankle with a buckle on the outer side, held by a strap down each side
    of the heel. The body has no feet (its legs end in the shoes), so the foot is the sandal's own: heel, instep, ball, a big toe and the other toes as one, grown out of the
    leg's own shape. The body's skin ends at y 0.101 (zone skin:heels is hidden); this foot begins 3 mm above that, and the ankle strap lies over the join.
    The ankle strap is a part of its own, shoes:sandals/strap, that no trousers hide: a joggers' cuff rises over it when the ankle bends, and without it the open end of the foot
    was seen there. shoe: the straps. shoe2: the footbed and the buckle. shoe3: the sole under it"""
    s = Shoe(B, 1.05, 0.93, 1.0); G = s.G; ya = float(B.rig.M["leftFoot"][1]) / G; YR = 0.1015                                                           # YR: the ankle strap's height in the world
    def plan(q, grow=0.0):
        """the sole seen from above: heel, middle, ball, toes (closer round the bare foot than a shoe's)"""
        q = q.copy(); q[:, 1] = 0; a = smin(cone(q, (0.000, 0, -0.023), (0.004, 0, 0.030), 0.0350 + grow, 0.0390 + grow), cone(q, (0.004, 0, 0.030), (0.008, 0, 0.100), 0.0390 + grow, 0.0500 + grow), 0.03)
        return smin(a, cone(q, (0.008, 0, 0.100), (-0.004, 0, 0.150), 0.0500 + grow, 0.0400 + grow), 0.03)
    hs = lambda z: 0.0185 + 0.0050 * step(0.06, -0.06, z)                                                                                                # the sole: thicker under the heel
    bed = lambda q: hs(q[:, 2]) + s.toe(q[:, 2])                                                                                                         # the footbed's height
    def sole(q):
        o = plan(q); h = hs(q[:, 2]) + 0.0030 * step(-0.0105, -0.0020, o); y = q[:, 1] - s.toe(q[:, 2]); return smax(o, np.abs(y - h / 2) - h / 2, 0.006)   # a raised edge round the footbed
    def foot(q):
        p = np.column_stack([q[:, 0], q[:, 1] - bed(q), q[:, 2]]).astype(F32)                                                                             # heights over the footbed
        d = smin(ell(p, (0.000, 0.030, -0.021), (0.0310, 0.0345, 0.0295)), cone(p, (0.000, 0.034, -0.006), (0.005, 0.018, 0.092), 0.0320, 0.0220), 0.020)
        d = smin(d, ell(p, (0.008, 0.012, 0.100), (0.0450, 0.0190, 0.0400)), 0.022)
        toes = smin(cone(p, (-0.0225, 0.0130, 0.126), (-0.0230, 0.0120, 0.166), 0.0142, 0.0130), ell(p, (0.0145, 0.0105, 0.143), (0.0250, 0.0110, 0.0290), rot("y", 22)), 0.004)
        d = smin(d, toes, 0.012)
        for x, y, z in ((0.0245, ya - 0.008, -0.008), (-0.0250, ya - 0.002, -0.001)): d = smin(d, ell(q, (x, y, z), (0.0105, 0.0120, 0.0130)), 0.010)     # the ankle's bones
        return smax(d, -(p[:, 1] + 0.0015), 0.003)
    skin_ = lambda q, p, sd: smin(B.leg(p, sd), foot(q) * G, 0.014)
    def layer(lift, *g, root=0.0):
        """lies on the skin: up to `lift` above it (more near the footbed, where a strap is sewn on), inside the shapes g(points of the foot's frame, points of the world) in metres of the world"""
        def f(q, p, sd):
            u = skin_(q, p, sd); yb = q[:, 1] - bed(q); d = u - (lift + root * step(0.014, 0.0, yb)) * G
            for x in g: d = smax(d, x(q, p), 0.003)
            return smax(smax(d, -(u + 0.004), 0.002), (-0.0020 - yb) * G, 0.002)
        return f
    over = lambda z0, k, w, top: (lambda q, p: np.maximum(np.abs(q[:, 2] - z0 - k * q[:, 0]) - w, q[:, 1] - bed(q) - top) * G)                          # across the foot
    side = lambda q, p: np.maximum((np.abs((q[:, 2] - 0.035) * 0.868 + (q[:, 1] - bed(q)) * 0.496) - 0.0100) * G, p[:, 1] - YR - 0.004)                  # from the sole up each side of the heel to the ankle strap
    ring = lambda q, p: np.abs(p[:, 1] - YR) - 0.0105
    parts_ = [layer(0.0032, over(0.1070, -0.12, 0.0135, 0.2), root=0.0040), layer(0.0032, over(0.0500, -0.05, 0.0150, 0.064), root=0.0040), layer(0.0030, side, root=0.0040)]
    straps = sides(s, lambda q, p, sd: np.minimum(np.minimum(parts_[0](q, p, sd), parts_[1](q, p, sd)), parts_[2](q, p, sd)))
    mx, mz = s.leg(YR / G)
    def strap(q, p, sd):
        """round the ankle; it stands off more in front and at the sides, where the leg's skin comes out when the foot is stretched (sitting on the floor)"""
        x, z = q[:, 0] - mx, q[:, 2] - mz; k = step(-0.35, 0.75, z / np.maximum(np.hypot(x, z), 1e-4)); u = skin_(q, p, sd) - 0.0034 * k * G
        return smax(smax(u - 0.0038 * G, ring(q, p), 0.003), -(u + 0.004), 0.002)
    def buckle(q, p, sd):
        u = skin_(q, p, sd); a, b = q[:, 2] + 0.004, (p[:, 1] - YR) / G
        fr = smax(np.maximum(np.abs(a) - 0.0100, np.abs(b) - 0.0128), -np.maximum(np.abs(a) - 0.0048, np.abs(b) - 0.0076), 0.0015)
        return smax(smax(np.abs(u - 0.0052 * G) - 0.0022 * G, fr * G, 0.002), (0.010 - q[:, 0]) * G, 0.002)
    sk = sides(s, skin_); inner = lambda p: sk(p) < -0.0016; deep = lambda p: sk(p) < -0.0010          # what of a strap lies in the skin nobody sees (0.3 mm deep was too little: the ankle strap ended at the skin itself, and its edge was seen in a walk)
    def tone(p, n):
        """the furrow between the big toe and the others"""
        out = np.ones(len(p), F32)
        for sd, m in SIDES:
            on = p[:, 0] * m > -0.02
            if not on.any(): continue
            q = s.local(p[on], sd, m); yb = q[:, 1] - bed(q); k = 0.34 * np.exp(-((q[:, 0] + 0.0090) / 0.0030) ** 2) * step(0.124, 0.134, q[:, 2])
            out[on] = 1 - k * step(0.004, 0.012, yb)
        return out
    lo, hi = (-0.34, -0.01, -0.18), (0.34, 0.18, 0.30); h = 0.0026
    # the skin is open at the top (no lid, so its normals there are the leg's own) and ends under the ankle strap, 4 mm past its lower edge: with skin under the whole strap, the
    # skin came through the strap's few triangles where the ankle bends far (sitting on the floor: 110 degrees)
    return bare(Item("shoes:sandals", [Piece(sk, "skin", "skin", 2200, (-0.34, 0.1045 - 39.5 * h, -0.18), (0.34, 0.104, 0.30), h, tone=tone, inside=lambda p: (s.at(lambda q: q[:, 1] - bed(q))(p) < -0.0008) | (p[:, 1] > YR - 0.0060), unseen=lambda p: (straps(p) < -0.0018) & (p[:, 1] < YR - 0.0140)),          # not the skin behind the ankle strap: it ends there and must reach behind it
                                  s.pc(sole, "shoe3", 800, 0.0030, paint=[(s.at(lambda q: q[:, 1] - s.toe(q[:, 2])), 0.0085, 0.2, "shoe2")]),
                                  Piece(straps, "shoe", "shoe", 1300, lo, hi, 0.0026, inside=inner, unseen=deep),
                                  Piece(sides(s, strap), "shoe|strap", "shoe", 900, lo, hi, 0.0026, inside=inner, unseen=deep),
                                  Piece(sides(s, buckle), "shoe2|strap", "shoe", 160, lo, hi, 0.0020)], ["skin:feet", "skin:heels"]))

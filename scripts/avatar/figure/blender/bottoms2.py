# Newer bottoms (the older ones are in bottoms.py, which stays as it was): cargo trousers, overalls, a long skirt.
import numpy as np
from sdf import *
from wear import *
from bottoms import Legs, LEGS, sc2, dark, shell, band, front, back, poly, line_at, denim
from tops import Top, sc
import tops

# ---------------------------------------------------------------- the overalls and the tops
# How each top is worn with the overalls (bottom:overalls). ONE LINE PER TOP; a top that is not here is worn "over".
#   "thin"   the top is tucked in, and the bodice (bib, back, straps) that lies on a thin top is drawn: for a top whose trunk is not wider than the shirt's (g up to 0.0130: the bodice is cut for the shirt, the widest of them, see overalls())
#   "thick"  the same with the wider bodice, that lies on the hoodie (g up to 0.0175, a pocket on the belly)
#   "open"   the top hangs open over an inner shirt: only a narrow bib with the straps' ends shows in the opening, on that shirt
#   "over"   the top is closed over the overalls: no bodice, the trousers show under the top's hem like any other trousers
BIB = {"tee": "thin", "team": "thin", "longsleeve": "thin", "shirt": "thin", "hoodie": "thick", "jacket": "open", "puffer": "over",
       "tank": "thin", "hood": "thick", "cardigan": "open", "vest": "over", "varsity": "over", "poncho": "over", "trench": "over",
       "fan": "thin", "blockhoodie": "thick", "paneljacket": "over"}      # the vest, the college jacket and the panel jacket are closed in front
ZONE = {"thin": "bib", "thick": "bib-wide", "open": "bib-open"}        # the item's three bodices, each a zone of its own (bottom:overalls/bib, ...): a figure shows one of them at most
def top_hides(name):
    """what a top hides of the overalls (make.py adds it to the top's own list): the bodices that are not its own"""
    kind, _, n = name.partition(":")
    if kind != "top": return []
    return ["bottom/" + z for k, z in ZONE.items() if k != BIB.get(n, "over")]

# ---------------------------------------------------------------- helpers
def leg_axis(L):
    """sd -> function(points) -> (x, z of the middle of the trouser leg at each point's height, its radius there)"""
    C = {}
    for sd, _ in SIDES: c = spline(L.lines[sd], 8); C[sd] = c[np.argsort(c[:, 1])]
    return lambda p, sd: tuple(np.interp(p[:, 1], C[sd][:, 1], C[sd][:, k]).astype(F32) for k in (0, 2, 3))

def tris(P, N, ring=False):
    """quads, each cut along its shorter diagonal, facing the way the normals do"""
    m, k = P.shape[:2]; i = np.arange(m * k).reshape(m, k); a, b = (i, np.roll(i, -1, 0)) if ring else (i[:-1], i[1:]); q = np.stack([a[:, :-1], b[:, :-1], b[:, 1:], a[:, 1:]], -1).reshape(-1, 4); v, n = P.reshape(-1, 3), N.reshape(-1, 3)
    d = (np.linalg.norm(v[q[:, 0]] - v[q[:, 2]], axis=1) <= np.linalg.norm(v[q[:, 1]] - v[q[:, 3]], axis=1))[:, None]
    t = np.concatenate([np.where(d, q[:, [0, 1, 2]], q[:, [0, 1, 3]]), np.where(d, q[:, [0, 2, 3]], q[:, [1, 2, 3]])]); f = np.cross(v[t[:, 1]] - v[t[:, 0]], v[t[:, 2]] - v[t[:, 0]]); t = t[np.linalg.norm(f, axis=1) > 1e-12]
    f = np.cross(v[t[:, 1]] - v[t[:, 0]], v[t[:, 2]] - v[t[:, 0]]); bad = np.einsum("ij,ij->i", f, n[t].sum(1)) < 0; t[bad] = t[bad][:, ::-1]; return v.astype(F32), n.astype(F32), t.astype(np.int32)
def soft(m, n):
    """a patch's edges: their normals half way up to the cloth's, a low edge must not shine like the figure's outline does"""
    k = n.reshape(-1, 3).mean(0); k /= np.linalg.norm(k); v = m[1] * 0.55 + k * 0.85; v = np.where((m[1] @ k)[:, None] > 0.6, m[1], v); return m[0], (v / np.linalg.norm(v, axis=1)[:, None]).astype(F32), m[2]
def one(ms):
    """several nets as one"""
    b = np.cumsum([0] + [len(m[0]) for m in ms]); return np.concatenate([m[0] for m in ms]), np.concatenate([m[1] for m in ms]), np.concatenate([m[2] + k for m, k in zip(ms, b)])
def seat_on(L):
    """-> function(x, y, h): places on the back of the trousers -> points h over the cloth, normals"""
    def seat(x, y, h):
        x, y = np.broadcast_arrays(np.asarray(x, np.float64), np.asarray(y, np.float64)); sh = x.shape; x, y = x.ravel(), y.ravel(); hi = np.full(len(x), -0.24); lo = hi.copy(); live = np.ones(len(x), bool); at = lambda z: L.raw(np.stack([x, y, z], 1).astype(F32))
        for z in np.linspace(-0.235, 0.0, 95):
            q = np.where(live, z, lo); v = at(q) < 0; hi = np.where(live & ~v, z, hi); lo = np.where(live, z, lo); live &= ~v
        for _ in range(12): m = (lo + hi) / 2; v = at(m) < 0; lo = np.where(v, m, lo); hi = np.where(v, hi, m)
        p = np.stack([x, y, (lo + hi) / 2], 1); n = gradient(L.smooth, p.astype(F32))[0].astype(np.float64); return (p + n * h).reshape(sh + (3,)), n.reshape(sh + (3,))
    return seat
def laid(seat, x, y, h, lines=()):
    """a patch laid on the seat, on both sides: a grid of places (columns, rows) h over the cloth with its edges down to it. lines: rows of places (x, y) with a thread.
    -> functions that make the patch, its threads"""
    x, y = np.broadcast_arrays(x, y)
    def cloth():
        ms = []
        for m in (1, -1):
            q, n = seat(m * x, y, h); d, _ = seat(m * x, y, -0.0015); mm = [tris(q, n)]
            for a, i, e in ((q[:, 0], d[:, 0], q[:, 0] - q[:, 1]), (q[:, -1], d[:, -1], q[:, -1] - q[:, -2]), (q[0], d[0], q[0] - q[1]), (q[-1], d[-1], q[-1] - q[-2])):
                e = e / np.linalg.norm(e, axis=1)[:, None]; mm.append(tris(np.stack([a, i], 0), np.stack([e, e], 0)))
            ms.append(soft(one(mm), n))
        return one(ms)
    def sewn():
        ms = []
        for m in (1, -1):
            for u, v in lines: q, n = seat(m * np.asarray(u), v, h + 0.0008); t = np.gradient(q, axis=0); s_ = np.cross(t, n); s_ /= np.linalg.norm(s_, axis=1)[:, None]; ms.append(tris(np.stack([q - s_ * 0.0012, q + s_ * 0.0012], 1), np.stack([n, n], 1)))
        return one(ms)
    return cloth, sewn

# ---------------------------------------------------------------- cargo trousers
def cargo(B):
    """wide straight legs that stack on the shoe, a bellows pocket with a flap on the outside of each thigh, a seam over and under each knee,
    flap pockets on the seat (the flaps' buttons: second colour). It had a waistband, loops and a webbing belt too, 860 triangles: every top lies over them, and of 5 760
    pictures (six tops, 16 turns, 4 pitches, every clip) not one showed the belt from the front"""
    L = Legs(B, sc2(B, 0.0810, 0.0850, 0.0835, 0.0845, 0.0870), 0.030, rise=0.018)
    for sd, m in SIDES: L.lines[sd][:, 0] += m * np.array([0, 0.002, 0.005, 0.007, 0.009, 0.009], F32)          # the width goes to the outside: the legs do not grow into each other
    L.hip_folds(0.9); L.knee_folds(0.60); L.hem_folds(1.15)
    ax = leg_axis(L)
    Y0, Y1, HALF, OUT, AZ = 0.386, 0.514, 0.059, 0.028, 76.0          # the pocket: lower and upper edge, half its width along the cloth, how far it stands off, where round the leg its middle is (0 front, 90 outside; 76: from the front one sees the pocket's face and its flap, at 94 only a dark tab beside the leg). So low that the bellows shows under a hanging hand (it reaches down to 0.49)
    FLAP = 0.0295                                                                                                # how far the flap stands off: flatter than the bellows, for the hands (hop, cheer, getting up) brush over it: at 0.034 they went 17 mm into it
    def place(p, sd, m):
        cx, cz, r = ax(p, sd); a = np.arctan2((p[:, 0] - cx) * m, p[:, 2] - cz) - np.radians(AZ); return a * r      # along the cloth from the pocket's middle line
    edge = lambda u: Y1 - 0.022 - 0.013 * np.clip(1 - np.abs(u) / HALF, 0, 1)                                    # the flap's lower edge: a shallow point in the middle
    def pocket(p):
        d = np.full(len(p), FAR, F32); y = p[:, 1]; raw = L.raw(p)
        for sd, m in SIDES:
            u = place(p, sd, m); e = np.abs(u) - HALF
            T = OUT * (0.68 + 0.32 * step(Y1, Y0 + 0.035, y))                                                   # a bellows: fuller at the bottom
            f = smax(smax(raw - T, e, 0.008), np.abs(y - (Y0 + Y1) / 2) - (Y1 - Y0) / 2, 0.008)
            F_ = FLAP * step(Y1 + 0.036, Y1 + 0.006, y)                                               # the flap is sewn on above the pocket and lies over its top
            g = smax(smax(raw - F_, e - 0.0045, 0.006), np.maximum(edge(u) - y, y - (Y1 + 0.036)), 0.005)
            d = np.minimum(d, np.where(p[:, 0] * m > 0, np.minimum(f, g), FAR))
        return smax(d, -(raw + 0.003), 0.003)
    def ptone(p, n):
        out = np.full(len(p), 0.95, F32); y = p[:, 1]
        for sd, m in SIDES:
            u = place(p, sd, m); on = p[:, 0] * m > 0; e = edge(u); body = y < e
            t = np.where(body, 0.86 - 0.36 * np.exp(-((y - e + 0.004) / 0.0080) ** 2) - 0.16 * np.exp(-(u / 0.0045) ** 2) - 0.16 * step(HALF - 0.008, HALF + 0.002, np.abs(u)),      # under the flap's edge it is dark, a pleat down the middle, the side walls
                         1.0 - 0.16 * np.exp(-((y - e - 0.005) / 0.0030) ** 2) - 0.12 * step(HALF - 0.004, HALF + 0.004, np.abs(u)))                                      # a stitched line along the flap's edge
            out = np.where(on, t, out)
        return np.clip(out, 0.4, 1.0).astype(F32)
    # a button on each flap, over its point
    Bt = []
    for sd, m in SIDES:
        q = np.array([[0, Y1 - 0.016, 0]], F32); cx, cz, r = ax(q, sd); a = np.radians(AZ)
        c = snap(lambda x: L.raw(x) - FLAP, [(cx[0] + m * np.sin(a) * (r[0] + OUT), Y1 - 0.016, cz[0] + np.cos(a) * (r[0] + OUT))])[0]
        g, _ = gradient(L.raw, c[None]); Bt.append(c - g[0] * 0.0030)
    buttons = lambda p: np.minimum(ball(p, Bt[0], 0.0078), ball(p, Bt[1], 0.0078))
    # the seat: a pocket with a flap on each side; the front: the fly
    seat = seat_on(L); px = np.linspace(-1, 1, 9)[:, None]; t = np.linspace(0, 1, 7)[None]; SX = 0.0740
    patch, _ = laid(seat, SX + px * (0.0325 - 0.0030 * (1 - t)), (0.6040 + 0.008 * np.abs(px) ** 3) * (1 - t) + 0.6620 * t, 0.0054)
    tip = lambda k=0.0: 0.6480 + k + 0.0080 * np.abs(px[:, 0]); rows = np.stack([tip(), tip(0.0045), tip(0.0150), 0 * px[:, 0] + 0.6860], 1)
    lid, lidline = laid(seat, SX + px * 0.0360, rows, 0.0088, [(SX + px[:, 0] * 0.0345, tip(0.0045))])
    ptone2 = lambda p, n: (0.94 - 0.40 * np.exp(-((p[:, 1] - 0.6470) / 0.0060) ** 2)).astype(F32)
    fly = front(lambda p: poly(p, [(0.0070, 0.708), (0.0075, 0.665), (0.0060, 0.630), (-0.0020, 0.606)]) - 0.0032)
    sh = L.shade(0.0, 0.88, 0.30)
    def tone(p, n):
        out = sh(p, n); y = p[:, 1]
        out = out * (1 - 0.34 * np.exp(-((y - 0.746) / 0.0030) ** 2))                                            # under the waistband
        k = step(-0.01, 0.03, n[:, 2]) * (np.exp(-((y - 0.452) / 0.0030) ** 2) + np.exp(-((y - 0.312) / 0.0030) ** 2))      # a seam over and under the knee, in front
        cx, cz, r = ax(p, "left"); side = np.exp(-((p[:, 2] - cz + 0.004) / 0.0040) ** 2) * (np.abs(p[:, 0]) > cx) * (y < 0.70)   # the side seam
        for sd, m in SIDES:                                                                                      # the pocket's shade on the leg: small, the pocket is told from the leg by it
            e = np.maximum(np.abs(place(p, sd, m)) - HALF, np.maximum(y - Y1 - 0.036, Y0 - y)); out = out * (1 - 0.24 * (p[:, 0] * m > 0) * np.exp(-(np.maximum(e, 0) / 0.0090) ** 2))
        return np.clip(out * (1 - 0.24 * np.clip(k, 0, 1)) * (1 - 0.18 * side), 0.3, 1.0).astype(F32)
    legs = L.main(4600, [line_at(L, 0.0165)], tone, 0.0045); corner = lambda p: (p[:, 1] < 0.425) & (p[:, 2] > 0.045)          # the pocket's lower front corner lifts off the knee when it bends: nothing goes there
    legs.unseen = lambda p: ((pocket(p) < -0.0015) & ~corner(p)) | (p[:, 1] > 0.776)          # behind the pockets, and over every top's hem
    return Item("bottom:cargo", [legs,
                                 Piece(pocket, "bottom", "cloth", 2000, (-0.40, Y0 - 0.03, -0.20), (0.40, Y1 + 0.07, 0.22), 0.0034, foot=False, tone=ptone, unseen=lambda p: (L.raw(p) < -0.0012) & ~corner(p)),
                                 Piece(buttons, "bottom2", "shoe", 160, (-0.40, Y1 - 0.05, -0.20), (0.40, Y1 + 0.02, 0.22), 0.0022, foot=False),
                                 Piece(shell(L, fly, 0.0034), "bottom", "cloth", 200, (-0.05, 0.58, 0.0), (0.05, 0.72, 0.28), 0.0032, foot=False, tone=dark(0.80)),
                                 Piece(None, "bottom", "cloth", 0, *ALL, mesh=patch, foot=False, tone=ptone2), Piece(None, "bottom", "cloth", 0, *ALL, mesh=lid, foot=False, tone=dark(0.98)),
                                 Piece(None, "bottom2", "cloth", 0, *ALL, mesh=lidline, foot=False)], LEGS)

# ---------------------------------------------------------------- overalls
BRASS = (.780, .610, .300)                                           # the metal of its buttons: a colour of its own, not one of the wardrobe's slots
class Dungarees(Legs):
    """trousers with room at the waist and a low crotch: a top is tucked into them"""
    def __init__(s, B, r, hem, **k):
        super().__init__(B, r, hem, **k); l = B.loft; y = np.array(l.y); w = step(0.560, 0.645, y) * step(0.800, 0.745, y)
        s.L = Loft(l.y, np.array(l.rx) + 0.0075 + 0.003 * w, np.array(l.zf) + 0.0075 + A(B, 0.0190, 0.0150) * w, np.array(l.zb) + 0.0075 + 0.0090 * w, l.n, l.cz, l.nb)
    def smooth(s, p):
        d = s.L(p, 0.0, 0.612, s.top, 0.030); return smin(d, smin(s.leg(p, "left"), s.leg(p, "right"), 0.012), s.crotch)
# the edge of a bodice from the middle of the front (0 degrees) round the side (90) to the middle of the back (180): (angle, height; angle at which its thread meets the trousers)
EDGE = np.array([(0, 1.030, 0), (9, 1.030, 8), (18, 1.030, 15), (27, 1.030, 22), (32.5, 1.0285, 28), (34.5, 1.016, 33), (36, 0.985, 37), (38.5, 0.945, 41.5), (42.5, 0.906, 46.5), (48.5, 0.872, 52), (57, 0.846, 59), (67, 0.828, 68), (78, 0.8185, 78),
                 (90, 0.816, 90), (102, 0.8185, 102), (113, 0.828, 112.5), (123, 0.846, 121.5), (131, 0.872, 129), (137.5, 0.904, 136), (142.5, 0.934, 142.5), (147, 0.9535, 148.5), (152, 0.957, 154.5), (161, 0.957, 162.5), (170.5, 0.957, 171), (180, 0.957, 180)])
# body a has the wider chest: with the edge above, the outer ends of the longsleeve's stripes (95 mm from the middle) and of the shirt's chest pocket (103 mm) looked out beside the bib as white dashes and a sliver
EDGE_A = np.concatenate([EDGE[:3], [(28, 1.030, 22), (35.5, 1.0285, 28.5), (38.5, 1.016, 34), (43, 0.990, 38.5), (44.5, 0.945, 43), (46.5, 0.906, 47.5), (50.5, 0.872, 52.5)], EDGE[10:]])
# the narrow bib that shows in the opening of a jacket: only its front, its sides lie under the jacket
SLIM = np.array([(0, 1.030, 0), (6, 1.030, 7.5), (12, 1.030, 15), (17.5, 1.030, 22), (22.5, 1.030, 29), (25.5, 1.030, 36)])
def bodice(B, L, T, cloth, gap, zone, slim=False, hold=None):
    """bib, back panel, straps and buttons on the top T, gap over its cloth; cloth: the shapes that must stay under it (the top's own cloth with its folds, a pocket, a knitted hem).
    hold: what the top's lower edge hangs on (the parts of its weights), if not what the top itself hangs on. -> pieces.
    A regular net: its columns run up from the hips and lean with the edge, its rows follow the edge, so that the edge and the stitched line along it are clean"""
    CZ = -0.008; parts = only_trunk if slim else T.parts; EDGE_ = A(B, EDGE_A, EDGE)
    def ray(f, az, y):
        """how far from the axis f ends, at an angle (degrees) and a height"""
        a = np.radians(np.asarray(az, np.float64)); y = np.broadcast_to(np.asarray(y, np.float64), a.shape); s = a.shape; a, y = a.ravel(), y.ravel(); d = np.stack([np.sin(a), 0 * a, np.cos(a)], 1); c = np.stack([0 * a, y, 0 * a + CZ], 1)
        at = lambda r: f((c + d * r[:, None]).astype(F32)); hi = np.full(len(a), 0.26); lo = hi.copy(); live = np.ones(len(a), bool)
        for r in np.linspace(0.255, 0.03, 76):
            q = np.where(live, r, lo); v = at(q) < 0; hi = np.where(live & ~v, r, hi); lo = np.where(live, r, lo); live &= ~v
            if not live.any(): break
        for _ in range(14): m = (lo + hi) / 2; v = at(m) < 0; lo = np.where(v, m, lo); hi = np.where(v, hi, m)
        return ((lo + hi) / 2).reshape(s)
    def stands(q, n):
        """how far the cloth under the bodice stands out over the points q (0: not at all)"""
        out = np.zeros(len(q))
        for h in np.arange(0.0, 0.0151, 0.0010):
            p = (q + n * h).astype(F32); inside = np.zeros(len(p), bool)
            for f in cloth: inside |= f(p) < 0
            out = np.where(inside, h + 0.0010, out)
        return out
    def spread(x, k, ring=True):
        """a bump keeps its height and gets soft sides"""
        for _ in range(k):
            a, b = (np.roll(x, 1, 0), np.roll(x, -1, 0)) if ring else (np.vstack([x[:1], x[:-1]]), np.vstack([x[1:], x[-1:]])); x = np.maximum(x, (a + b + np.hstack([x[:, :1], x[:, :-1]]) + np.hstack([x[:, 1:], x[:, -1:]])) / 4)
        return x
    low_ = lambda a: (0 * a + 0.7180 if slim else 0.646 - 0.034 * np.sin(a) ** 2 + 0.030 * step(-0.05, -0.75, np.cos(a)))                                                              # the height at which it meets the trousers: in the back above their pockets; the narrow one between the hem of the jacket's shirt and the lower edge of the jacket's band, so that its two ends lie under the band
    # how far out the bodice is, from a table (angle, height)
    GA = np.arange(-180, 180, 3.0); GY = np.arange(0.600, 1.0601, 0.005); ga, gy = np.meshgrid(GA, GY, indexing="ij"); LOW = 0.700 if slim else 0.688
    top = ray(T.trunk, ga, np.maximum(gy, max(LOW, T.hem - 0.006))); leg = ray(L.raw, ga, np.maximum(gy, 0.640 - 0.036 * step(0.35, 0.65, np.abs(np.sin(np.radians(ga)))))); edge = np.interp(np.abs(ga), EDGE_[:, 0], EDGE_[:, 1])
    a = np.radians(ga); d = np.stack([np.sin(a), 0 * a, np.cos(a)], -1).reshape(-1, 3); q = d * top.reshape(-1, 1) + np.stack([0 * a, np.maximum(gy, T.hem + 0.002), 0 * a + CZ], -1).reshape(-1, 3)
    up = np.zeros(len(q)); on_ = (gy < edge + 0.012).ravel(); t0 = np.stack([d[:, 2], 0 * d[:, 0], -d[:, 0]], 1)                                                      # looked at in nine places round each point: a shirt's button is smaller than the table's steps
    for u in (-0.0024, 0, 0.0024):
        for v in (-0.0017, 0, 0.0017): up[on_] = np.maximum(up[on_], stands((q + t0 * u + np.array([0, v, 0]))[on_], d[on_]))
    up = np.maximum(up.reshape(top.shape) + 0.0025 - gap, 0) * (up.reshape(top.shape) > 0); up = spread(up, 4)
    for _ in range(2): up = (up + spread(up, 1)) / 2
    low = low_(a); k = step(0, 1, (gy - low) / ((0.742 if slim else 0.700) - low)); TAB = (top + gap + up) * k + (leg + 0.0020) * (1 - k); LIE = top * k + leg * (1 - k); TAB, LIE = np.vstack([TAB, TAB[:1]]), np.vstack([LIE, LIE[:1]])          # LIE: the cloth it lies on
    TAB = np.maximum(TAB, np.vstack([leg, leg[:1]]) + 0.0020)                                                                                                                    # never inside the trousers (the narrow one was, by 1 mm: a ragged edge)
    def rad(az, y, TAB=TAB):
        i = ((np.asarray(az) + 180) % 360) / 3.0; i = np.clip(i, 0, len(GA) - 1e-4); j = np.clip((np.asarray(y) - GY[0]) / 0.005, 0, len(GY) - 1.0001); i0, j0 = i.astype(int), j.astype(int); u, w = i - i0, j - j0
        return (TAB[i0, j0] * (1 - u) + TAB[i0 + 1, j0] * u) * (1 - w) + (TAB[i0, j0 + 1] * (1 - u) + TAB[i0 + 1, j0 + 1] * u) * w
    def on(az, y, h=0.0):
        """points on the bodice, h over it, and its normals"""
        az, y = np.broadcast_arrays(np.asarray(az, np.float64), np.asarray(y, np.float64)); h = np.broadcast_to(h, az.shape); a = np.radians(az); s, c = np.sin(a), np.cos(a); e = 3.0; r = rad(az, y); ra = (rad(az + e, y) - rad(az - e, y)) / np.radians(2 * e); ry = (rad(az, y + 0.006) - rad(az, y - 0.006)) / 0.012
        n = np.cross(np.stack([ra * s + r * c, 0 * r, ra * c - r * s], -1), np.stack([ry * s, 0 * r + 1, ry * c], -1)); n /= np.linalg.norm(n, axis=-1)[..., None]; return np.stack([r * s, y, r * c + CZ], -1) + n * h[..., None], n
    def weigh(p):
        """it moves with the cloth that it lies on: from the top's hem up all as the top does there, below as the trousers do (a share of the trousers left at the
        hem let a leg that swings back draw the bodice in, and the hoodie's hem came through)"""
        a = np.degrees(np.arctan2(p[:, 0], p[:, 2] - CZ)); q = np.stack([p[:, 0], p[:, 2] - CZ], 1); l = np.linalg.norm(q, axis=1); q = q * (np.maximum(l - np.maximum(rad(a, p[:, 1]) - rad(a, p[:, 1], LIE), 0), 0.02) / l)[:, None]; q = np.stack([q[:, 0], p[:, 1], q[:, 1] + CZ], 1).astype(F32)
        k = step(HEM - 0.018, HEM - 0.001, p[:, 1])[:, None]; e = step(0.775, 0.800, p[:, 1])[:, None] if hold else 1.0; t = B.weights(q, None, False, parts); t = t * e + B.weights(q, None, False, hold) * (1 - e) if hold else t; return B.rig.top4(t * k + B.weights(q, None, False) * (1 - k))
    slot, two = "bottom|" + zone, "bottom2|" + zone; O = []; HEM = T.hem - 0.009 if hold else T.hem                          # a knitted hem hangs 2 mm lower than the top: a row of the net lies under it and moves with it
    def add(m, sl=slot, kind="cloth", tone=None, w=weigh): O.append(Piece(None, sl, kind, 0, *ALL, mesh=m, foot=False, parts=parts, weigh=w, tone=tone)); return O[-1]
    # the chest pocket's place: half its width, lower and upper edge
    PW, PY0, PY1 = (0.036, 0.880, 0.960) if slim else (0.043, 0.872, 0.962)
    # the columns: both halves; the rows: up to the waistband at fixed heights, from there in equal parts to the edge
    E = SLIM if slim else EDGE_; C = np.concatenate([(E * [-1, 1, -1])[1:][::-1], E]) if slim else np.concatenate([E, (E * [-1, 1, -1])[1:-1][::-1]]); az1, y1, az0 = C.T; y0 = low_(np.radians(az0))
    WB0, WB1, UP = 0.7520, 0.7885, 0.0030                            # the waistband: from, to, how thick
    a_ = 0.700 if slim else 0.692; rows = [(y0, 0), (y0 + 0.0060, 0), (y0 + (a_ - y0) * 0.50, 0), (a_ + 0.004, 0)] * (not slim) + [(y0 - 0.0035, 0), (y0 + 0.0005, 0), (y0 + 0.0060, 0), (y0 + 0.0125, 0)] * slim + [(HEM, 0) if hold else (0.716, 0)] * (not slim) + [(0.736 if not hold else 0.730, 0), (WB0 - 0.0010, 0), (WB0 + 0.0012, UP), ((WB0 + WB1) / 2, UP), (WB1 - 0.0012, UP), (WB1 + 0.0010, 0)]
    S1, S2, S3 = 0.0125, 0.0100, 0.0046                              # the stitched line runs between S1 and S2 under the edge
    rows += [(WB1 + 0.0010 + (y1 - S1 - WB1 - 0.0010) * f, 0) for f in (0.16, 0.33, 0.50, 0.67, 0.84, 1.0)]; seam = len(rows) - 1; rows += [(y1 - S2, 0), (y1 - S3, 0), (y1, 0)]
    Y = np.stack([np.broadcast_to(y, len(C)) for y, _ in rows], 1); AZ = az0[:, None] + (az1 - az0)[:, None] * np.clip((Y - 0.70) / np.maximum(y1 - 0.70, 1e-3)[:, None], 0, 1); P, N = on(AZ, Y, np.array([h for _, h in rows])[None])
    # its lower end lies 2 mm over the trousers and dives into them in its last row: a clean line, and with the trousers' own normals and tone nobody sees it (ended in the cloth at a grazing angle it was a ragged one)
    g = gradient(L.raw, P[:, :4].reshape(-1, 3).astype(F32))[0].reshape(-1, 4, 3); b = np.array([1.0, 1.0, 0.55, 0.15] if slim else [1.0, 1.0, 0.75, 0.25])[None, :, None]; N[:, :4] = N[:, :4] * (1 - b) + g * b; N[:, :4] /= np.linalg.norm(N[:, :4], axis=2)[:, :, None]; P[:, 0] -= g[:, 0] * 0.0050
    leg_tone = denim(L)
    def tone(p, n):
        """darker where the waistband and the pocket throw their shade"""
        x, y = np.abs(p[:, 0]), p[:, 1]; front_ = p[:, 2] > 0; out = np.where((y > WB0) & (y < WB1), 0.97, np.where(y > WB1, 0.93, 0.90))
        out = out - 0.26 * np.exp(-((y - WB0 + 0.0010) / 0.0026) ** 2) - 0.18 * np.exp(-((y - WB1 - 0.0010) / 0.0026) ** 2)
        e = np.maximum(x - PW, np.maximum(y - PY1, PY0 + 0.016 * np.minimum(x / PW, 1) ** 1.5 - y)); out = np.clip(out - 0.30 * front_ * np.exp(-(np.maximum(e, 0) / 0.0045) ** 2) * (e > -0.004), 0.3, 1.0); k = step(0.734, 0.7185, y) if slim else step(0.705, 0.660, y); return (out * (1 - k) + leg_tone(p, n) * k).astype(F32)
    ring = not slim; add(lambda: tris(P[:, :seam + 1], N[:, :seam + 1], ring), tone=tone); add(lambda: tris(P[:, seam:seam + 2], N[:, seam:seam + 2], ring), two); add(lambda: tris(P[:, seam + 1:], N[:, seam + 1:], ring), tone=tone)
    # the edge: 3 mm thick, turned in, and the inside a little way down
    def rim():
        a, n = P[:, -1], N[:, -1]; th = min(0.0030, gap - 0.0008); e_ = np.gradient(np.concatenate([P[-1:, -1], P[:, -1], P[:1, -1]]) if ring else P[:, -1], axis=0); e_ = e_[1:-1] if ring else e_; e = np.cross(n, e_); e /= np.linalg.norm(e, axis=1)[:, None]; e = np.where(((P[:, -1] - P[:, -3]) * e).sum(1)[:, None] < 0, -e, e)
        i = a - n * th; j = P[:, -3] - N[:, -3] * th; return one([tris(np.stack([a, i], 1), np.stack([e, e], 1), ring), tris(np.stack([i, j], 1), np.stack([-n, -N[:, -3]], 1), ring)])
    add(rim, tone=dark(0.80))
    # ribbons and patches that lie on the bodice
    def patch(cols, h):
        """a grid (columns, rows, 2: angle and height) h over the cloth, with its edges down to it"""
        G = np.asarray(cols, np.float64); q, n = on(G[..., 0], G[..., 1], h); d, _ = on(G[..., 0], G[..., 1], -0.0006); ms = [tris(q, n)]
        for a, i, e in ((q[:, 0], d[:, 0], q[:, 0] - q[:, 1]), (q[:, -1], d[:, -1], q[:, -1] - q[:, -2]), (q[0], d[0], q[0] - q[1]), (q[-1], d[-1], q[-1] - q[-2])):
            e = e / np.maximum(np.linalg.norm(e, axis=1), 1e-9)[:, None]; ms.append(tris(np.stack([a, i], 0), np.stack([e, e], 0)))
        return soft(one(ms), n)
    def thread(az, y, h, w=0.0013):
        """a stitched line, 2.6 mm wide, through places (angle, height): only its upper side"""
        q, n = on(np.asarray(az, np.float64), np.asarray(y, np.float64), h); t = np.gradient(q, axis=0); s = np.cross(t, n); s /= np.linalg.norm(s, axis=1)[:, None]; return tris(np.stack([q - s * w, q + s * w], 1), np.stack([n, n], 1))
    def ang(x, y):
        """places in front given as x (metres from the middle) -> angles"""
        x, y = np.broadcast_arrays(np.asarray(x, np.float64), np.asarray(y, np.float64)); az = np.degrees(x / 0.125)
        for _ in range(8): az = np.degrees(np.arcsin(np.clip(x / rad(az, y), -0.99, 0.99)))
        return az
    # the chest pocket: straight on top, a blunt point below, a stitched line along its edge, under its opening and down its middle
    px = np.linspace(-1, 1, 9); foot_ = lambda x, k=0.0: PY0 + k + 0.016 * np.abs(x) ** 1.5; PH = 0.0026 if hold else 0.0036                 # on the hoodie, the thickest top with a bib, it is thinner: a scarf's end lies there and it looked out of it by a hair
    def pocket():
        t = np.linspace(0, 1, 5); X = np.broadcast_to(px[:, None] * PW, (9, 5)); y = foot_(px)[:, None] * (1 - t) + PY1 * t; return patch(np.stack([ang(X, y), y], -1), PH)
    add(pocket, tone=lambda p, n: np.where(p[:, 1] > PY1 - 0.0150, 1.0, 0.97).astype(F32))
    def sewn():
        k = 0.0042; w = PW - k; x = px * w; y = np.full(9, PY1 - 0.0150); h = PH + 0.0007; ys = np.linspace(PY0 + k, PY1 - 0.0165, 4); m = 0.011
        u = np.concatenate([[(-w, PY1 - 0.0165)], np.stack([x, foot_(px, k)], 1), [(w, PY1 - 0.0165)]]); return one([thread(ang(x, y), y, h), thread(ang(np.full(4, m), ys), ys, h), thread(ang(u[:, 0], u[:, 1]), u[:, 1], h)])
    add(sewn, two)
    if not slim:                                                     # the openings of the front pockets on the hips
        def hips():
            t = np.linspace(0, 1, 9); y = 0.7490 - 0.058 * np.sin(t * np.pi / 2) ** 1.6; return one([thread(m * (40 + 36 * t ** 0.8), y, 0.0008) for m in (1, -1)])
        add(hips, two)
        add(lambda: thread(np.append(az0, az0[0] + 360), WB0 + 0.0042, UP + 0.0007, 0.0010), two)
    # the straps: from the bib's corners over the shoulders to the back panel (under a jacket: up to the shoulder)
    W, TH, SA, M = (0.0100, 0.0030, 8.2, 18) if slim else (0.0165, 0.0032, 26.5, 23)          # half the width, how thick, where on the bib, how many rows. Under a jacket the buttons and their loops lie inside its opening (33 mm to one side at that height): what stands out under its cloth would come through it
    def strap():
        c1, _ = on(np.full(3, SA), np.array([0.990, 1.010, 1.030]), 0.0); c2, _ = on(np.array([161.0, 161.0]), np.array([0.955, 0.935]), 0.0); lie = lambda p: T.smooth(p)
        rough = [tuple(c1[0]), tuple(c1[2])] + ([(0.029, 1.075, 0.100), (0.041, 1.120, 0.070), (0.054, 1.150, 0.030)] if slim else [(0.067, 1.072, 0.105), (0.074, 1.118, 0.075), (0.077, 1.150, 0.028), (0.077, 1.158, -0.020), (0.074, 1.142, -0.064), (0.066, 1.100, -0.105), (0.057, 1.040, -0.125), (0.048, 0.990, -0.125), tuple(c2[0]), tuple(c2[1])])
        c = spline(np.array(rough, F32), 10); g = lambda q: gradient(lie, q)[0]
        for _ in range(3): l = np.concatenate([[0], np.cumsum(np.linalg.norm(np.diff(c, axis=0), axis=1))]); c = np.stack([np.interp(np.linspace(0, l[-1], M), l, c[:, k]) for k in range(3)], 1).astype(F32); c = project(lie, c, 8, 0.03); c[1:-1] = (c[:-2] + 2 * c[1:-1] + c[2:]) / 4
        c = project(lie, c, 6, 0.03); n = g(c); t_ = np.gradient(c, axis=0); s = np.cross(t_, n); s /= np.linalg.norm(s, axis=1)[:, None]; q = np.stack([project(lie, (c + s * W * u).astype(F32), 6, 0.02) for u in (-1, -0.5, 0, 0.5, 1)], 1).astype(np.float64); n = np.stack([g(q[:, k].astype(F32)) for k in range(5)], 1)
        for _ in range(2): n = (np.roll(n, 1, 0) * 0 + np.concatenate([n[:1], n[:-1]]) + 2 * n + np.concatenate([n[1:], n[-1:]])) / 4; n /= np.linalg.norm(n, axis=2)[:, :, None]
        y = q[:, 2, 1]; f_ = q[:, 2, 2] > 0; end = np.where(f_, step(1.050, 1.028, y), step(0.985, 0.957, y))[:, None]                 # at its ends it lies on the bib, in between on the top
        h = stands(q.reshape(-1, 3), n.reshape(-1, 3)).reshape(q.shape[:2]); h = spread(h, 3, False); h = np.maximum(h + 0.0012, (gap + 0.0014) * end); h = np.maximum(h, h.max(1)[:, None] - 0.0022); h[1:-1] = np.maximum(h[1:-1], (h[:-2] + h[2:]) / 2)
        return q + n * h[:, :, None], n, s
    ST = strap()
    def bands():
        ms = []; q, n, s = ST; o = q + n * TH; i = q - n * 0.0010; e0, e1 = unit(q[0, 2] - q[1, 2]), unit(q[-1, 2] - q[-2, 2])
        for k in (np.array([1, 1, 1]), np.array([-1, 1, 1])):
            for r in ((o, n), (np.stack([o[:, 0], i[:, 0]], 1), np.stack([-s, -s], 1)), (np.stack([o[:, -1], i[:, -1]], 1), np.stack([s, s], 1)), (np.stack([o[0], i[0]], 0), np.tile(e0, (2, 5, 1))), (np.stack([o[-1], i[-1]], 0), np.tile(e1, (2, 5, 1)))): ms.append(tris(r[0] * k, r[1] * k))
        return one(ms)
    add(bands, tone=dark(0.97), w=None)
    # the metal: a button on each corner of the bib, over the strap's end, in a wire loop; two buttons on each side of the hips
    def disc(c, n, r, h, k, small=False):
        n = unit(n); u = unit(np.cross(n, (0, 1, 0.01))); w = np.cross(n, u); a = np.linspace(0, 2 * np.pi, k, endpoint=False); e = np.cos(a)[:, None] * u + np.sin(a)[:, None] * w; P_, N_ = [], []
        for rr, hh, t in ((1.0, -0.2, 0.0), (1.0, 0.60, 0.35), (0.82, 1.0, 0.9), (0.56, 0.90, 0.9), (0.04, 0.66, 1.0))[:3 if small else 5] + (((0.04, 0.85, 1.0),) if small else ()): P_.append(c + e * r * rr + n * h * hh); q = e * (1 - t) + n * t; N_.append(q / np.linalg.norm(q, axis=1)[:, None])
        return tris(np.stack(P_, 1), np.stack(N_, 1), True)
    def loop(c, n, up, w, l, r=0.0020):
        """a wire bent to a rounded frame round the button"""
        n = unit(n); up = unit(up - n * (up @ n)); s = np.cross(up, n); a = np.linspace(0, 2 * np.pi, 16, endpoint=False) + np.pi / 16; q = lambda v: np.sign(v) * np.abs(v) ** 0.55; o = c + (q(np.cos(a)) * w)[:, None] * s + (q(np.sin(a)) * l)[:, None] * up
        t = np.roll(o, -1, 0) - np.roll(o, 1, 0); t /= np.linalg.norm(t, axis=1)[:, None]; x = np.cross(t, n); b = np.linspace(0, 2 * np.pi, 4); N_ = np.stack([x * np.cos(k) + n * np.sin(k) for k in b], 1); return tris(o[:, None] + N_ * r, N_, True)
    def metal():
        q, n, _ = ST; k = int(np.argmin(np.abs(q[:M // 2, 2, 1] - 1.003))); c, n = q[k, 2] + n[k, 2] * (TH + 0.0010), n[k, 2]; up = unit(q[k + 1, 2] - q[k, 2]); R_ = [disc(c, n, 0.0082, 0.0040, 10), loop(c + n * 0.0010 + up * 0.0045, n, up, W + 0.0014, 0.0140, 0.0016)] if slim else [disc(c, n, 0.0112, 0.0050, 11), loop(c + n * 0.0010 + up * 0.0060, n, up, W + 0.0028, 0.0185)]
        flip = lambda m: (m[0] * np.array([-1, 1, 1], F32), m[1] * np.array([-1, 1, 1], F32), m[2][:, ::-1]); R_ += [flip(m) for m in R_]
        if not slim:
            for m in (1, -1):
                for y, h in ((0.7680, UP), (0.7965, 0.0)): c, n = on(np.array([90.0 * m]), np.array([y]), h - 0.0002); R_.append(disc(c[0], n[0], 0.0078, 0.0042, 8, True))
        return one(R_)
    add(metal, "|" + zone, "shoe").rgb = BRASS
    return O
def overalls(B):
    """denim dungarees: roomy straight trousers with a low crotch and turned-up cuffs; over the top a bib with a chest pocket, a back panel, straps with
    brass buttons, a waistband with buttons at the sides. How a top is worn with them: the table BIB at the head of this file"""
    L = Dungarees(B, sc2(B, 0.0830, 0.0800, 0.0745, 0.0765, 0.0800), 0.040, rise=0.018)
    for sd, m in SIDES: L.lines[sd][:, 0] += m * np.array([0, 0.001, 0.003, 0.004, 0.005, 0.005], F32); L.lines[sd][:, 2] += np.array([0, 0, 0, 0.001, 0.0045, 0.0045], F32)      # a little forward at the hem: the laces' top knot came through in a hop
    L.hip_folds(0.75); L.knee_folds(0.70); L.hem_folds(0.80)
    # the tops the bodices are cut for (the same numbers as in tops.py), and the cloth that must stay under them
    shirt = Top(B, 0.0130, 0.694, sc(B, 0.0585, 0.0540, 0.0480), 0.92, (1.162, 0.0635 * A(B, 1.0, 0.92), 0.44), flare=A(B, 0.012, 0.008), loose=A(B, 0.66, 0.42), nape=1.12)
    hoodie = Top(B, 0.0175, 0.716, sc(B, 0.0620, 0.0575, 0.0425), 1.90, (1.156, 0.0660 * A(B, 1.0, 0.92), 0.42), flare=0.010, loose=A(B, 0.80, 0.55), puff=0.007, blouse=(0.765, 0.055, 0.010))
    inner = Top(B, 0.0085, 0.738, sc(B, 0.0500, 0.0500, 0), 0.20, (1.160, 0.0620 * A(B, 1.0, 0.92), 0.42), flare=0.004, loose=A(B, 0.62, 0.36))
    s, h, j = tops.shirt(B).pieces, tops.hoodie(B).pieces, tops.jacket(B).pieces; thin = [getattr(tops, n)(B).pieces[0].f for n in ("tee", "team", "longsleeve")]
    cuff = L.cuff(0.0200, "bottom", 720, over=0.0040, thick=0.0026); cuff.tone = lambda p, n: (1.0 - 0.30 * step(0.0, -0.8, n[:, 1])).astype(F32)
    # the seat pockets: patches laid on the seat, with a stitched line along their edge and under their opening
    PX, PW, P0, P1 = 0.0700, 0.0320, 0.5960, 0.6680; px = np.linspace(-1, 1, 7); foot_ = lambda k=0.0: P0 + k + 0.013 * np.abs(px) ** 1.4; t = np.linspace(0, 1, 6)[None]; k = 0.0042
    patches, sewn = laid(seat_on(L), PX + px[:, None] * (PW - 0.0035 * (1 - t)), foot_()[:, None] * (1 - t) + P1 * t, 0.0036,
                         [(PX + np.concatenate([[-(PW - k)], px * (PW - k - 0.0035), [PW - k]]), np.concatenate([[P1 - 0.0125], foot_(k), [P1 - 0.0125]])), (PX + px * (PW - k), np.full(7, P1 - 0.0110))])
    return Item("bottom:overalls", [L.main(3500, (), denim(L), 0.0045), cuff, Piece(None, "bottom", "cloth", 0, *ALL, mesh=patches, foot=False, tone=dark(0.97)), Piece(None, "bottom2", "cloth", 0, *ALL, mesh=sewn, foot=False),
                                    Piece(shell(L, band(0.756, 0.797), 0.0034), "bottom", "cloth", 300, (-0.34, 0.74, -0.26), (0.34, 0.82, 0.28), 0.0036, foot=False, tone=dark(0.85))]
                + bodice(B, L, shirt, thin + [s[0].f, s[2].f, s[3].f, s[4].f], 0.0046, "bib") + bodice(B, L, hoodie, [h[0].f, h[2].f, h[4].f], 0.0046, "bib-wide", hold=only_trunk) + bodice(B, L, inner, [j[2].f], 0.0040, "bib-open", True), LEGS + ["top:vest/tail"])

# ---------------------------------------------------------------- long skirt
MAXI_HEM = 0.222                                                     # the middle of the shin (knee 0.385, ankle 0.086), a little under it: the shin's skin ends at 0.205, see below
MAXI_Y = (0.395, 0.232)                                              # where its four spring chains have their joints (sway.py): at the knee, at the hem
MAXI_KNEE = (0.405, 0.365)                                           # from all on the thigh to all on the shin, in front: a short way, at the joint (0.385). A long way over the knee cut the corner of a bent knee, and the kneecap came through
MAXI_BACK = 0.120                                                    # behind the knee the way is longer by this much, above and below: there the cloth has room, and a short way drew a hard line across the back of the skirt (a knee that bends takes about 0.20 of the cloth behind it away: over less than twice that way it folds over itself; 0.050 was tried and still showed the line)
def longskirt(B):
    """to the middle of the shin: an A-line that opens to the knee and falls from there, soft folds that deepen towards the hem,
    a border over the hem in the second colour. It is laid out as a regular net (columns down the folds, rows round the figure), not taken from a solid and thinned out: the
    edges run along the folds, so it creases like cloth when a leg swings under it (as a thinned solid it tore into slits).
    Above the knee it lies on the thighs as the short skirt does (no spring: a spring lags a fast thigh, and the thigh comes through). Under the knee it belongs to the
    shins and hangs on four spring chains (one in front of and one behind each shin, sway.py): every part of a leg carries its own cloth, and the chains let it hang
    from a lifted knee and lie on a kicked-up shin. The body's own legs are hidden under it down to the shins; it brings a thinner pair of its own (no foot, no hip),
    which is all one can see when looking up under the hem"""
    b = B.b
    L0 = Loft(B.loft.y, list(np.maximum(B.loft.rx, [x if y < 0.72 else 0 for x, y in zip([b["leg_x"] + b["leg_r"][0]] * 13, B.loft.y)])), [max(x, 0.092) if y < 0.72 else x for x, y in zip(B.loft.zf, B.loft.y)],
              [max(x, 0.104) if y < 0.72 else x for x, y in zip(B.loft.zb, B.loft.y)], n=2.2, cz=-0.006)
    CZ = -0.010; ang = lambda p: np.arctan2(p[:, 0], p[:, 2] - CZ)
    wave = lambda a: 0.55 * np.cos(8 * a + 0.4) + 0.30 * np.cos(5 * a - 1.1) + 0.15 * np.cos(13 * a + 2.0)          # eight soft folds, none like its neighbour
    hem = lambda a: MAXI_HEM - 0.005 * wave(a)
    fold = lambda a, y: wave(a) * step(0.705, 0.330, y)
    def off(a, y):
        t = np.clip((0.745 - y) / (0.745 - MAXI_HEM), 0, 1); k = t * t * (3 - 2 * t)                # opens slowly under the waistband (it stays inside a top's hem), falls straight at the hem
        return 0.0075 + (0.042 + 0.030 * np.sin(a) ** 2) * k + 0.0200 * fold(a, y)
    def radius(a, y):
        """how far from the axis the cloth is at the angle a and the height y"""
        a, y = np.broadcast_arrays(np.asarray(a, np.float64), np.asarray(y, np.float64)); s = a.shape; a, y = a.ravel(), y.ravel(); r = np.full(a.shape, 0.16); g = off(a, y); yy = np.maximum(y, 0.60)
        for _ in range(24): r = r - 0.9 * (L0(np.stack([r * np.sin(a), yy, r * np.cos(a) + CZ], 1).astype(F32), 0.0) - g)
        return r.reshape(s)
    NA = 120; AN = np.linspace(-np.pi, np.pi, NA, endpoint=False) + np.pi / NA
    RT = np.linspace(-np.pi, np.pi, 181); RY = np.linspace(0.20, 0.82, 125); RR = radius(RT[:, None], RY[None, :])
    def rad(a, y):
        """the same from a table"""
        i = np.clip((a + np.pi) / (2 * np.pi) * 180, 0, 179.999); j = np.clip((y - 0.20) / 0.62 * 124, 0, 123.999); i0, j0 = i.astype(int), j.astype(int); u, w = i - i0, j - j0
        return (RR[i0, j0] * (1 - u) + RR[i0 + 1, j0] * u) * (1 - w) + (RR[i0, j0 + 1] * (1 - u) + RR[i0 + 1, j0 + 1] * u) * w
    def net(an, rows, thin, out):
        """rows: list of (function of the angles -> heights); thin: how far inside the cloth. -> points and normals (columns, rows, 3)"""
        P, N = [], []
        for y in rows:
            y = y(an) if callable(y) else np.full(len(an), y); r = radius(an, y) - thin; e = 1e-3; ra = (radius(an + e, y) - radius(an - e, y)) / (2 * e); ry = (radius(an, y + e) - radius(an, y - e)) / (2 * e)
            s, c = np.sin(an), np.cos(an); P.append(np.stack([r * s, y, r * c + CZ], 1)); ta = np.stack([ra * s + r * c, ra * 0, ra * c - r * s], 1); ty = np.stack([ry * s, ry * 0 + 1, ry * c], 1)
            n = np.cross(ta, ty); n /= np.linalg.norm(n, axis=1)[:, None]; N.append(n * out)
        return np.stack(P, 1), np.stack(N, 1)
    def tris(P, N):
        """a closed ring of quads, each cut along its shorter diagonal, facing the way its normals do"""
        m, k = P.shape[:2]; i = np.arange(m * k).reshape(m, k); j = np.roll(i, -1, 0); q = np.stack([i[:, :-1], j[:, :-1], j[:, 1:], i[:, 1:]], -1).reshape(-1, 4); v, n = P.reshape(-1, 3), N.reshape(-1, 3)
        d = (np.linalg.norm(v[q[:, 0]] - v[q[:, 2]], axis=1) <= np.linalg.norm(v[q[:, 1]] - v[q[:, 3]], axis=1))[:, None]
        t = np.concatenate([np.where(d, q[:, [0, 1, 2]], q[:, [0, 1, 3]]), np.where(d, q[:, [0, 2, 3]], q[:, [1, 2, 3]])])
        f = np.cross(v[t[:, 1]] - v[t[:, 0]], v[t[:, 2]] - v[t[:, 0]]); bad = np.einsum("ij,ij->i", f, n[t].sum(1)) < 0; t[bad] = t[bad][:, ::-1]; return v.astype(F32), n.astype(F32), t.astype(np.int32)
    at = lambda d: (lambda a: hem(a) + d)
    def blend(y0, d1, n):
        """n rows from the flat height y0 down to d1 over the wavy hem (without the first)"""
        return [(lambda a, t=t: y0 * (1 - t) + (hem(a) + d1) * t) for t in np.linspace(0, 1, n + 1)[1:]]
    TOP = [0.772, 0.750, 0.730, 0.710]                                # over the folds half the columns do. It ends under the hem of the shortest top: a waistband and 3 cm more of cloth were made here, and no picture showed them (16 turns, 4 pitches, every clip)
    HI = [0.690, 0.668, 0.645, 0.620, 0.594, 0.567, 0.540, 0.513, 0.486, 0.461, 0.438, 0.418, 0.402, 0.388, 0.374, 0.358, 0.340]
    B0, B1, TH = 0.040, 0.020, 0.0056                                 # the border: from, to (over the hem); how thick the cloth is
    def upper():
        """the hip with half the columns, a strip that joins them to all the columns, the folds"""
        rows = HI + blend(0.340, B0, 3); v, n, t = tris(*net(AN, rows, 0.0, 1)); half = AN[::2] + np.pi / NA; w, m, u = tris(*net(half, TOP, 0.0, 1)); k, h, c = len(rows), len(half), len(v)
        a = np.arange(h); lo = lambda i: (i % NA) * k; up = lambda i: c + (i % h) * len(TOP) + len(TOP) - 1          # the first row of the folds, the last row of the hip; the hip's column a lies between the folds' 2a and 2a + 1
        s = np.concatenate([np.stack([lo(2 * a), lo(2 * a + 1), up(a)], 1), np.stack([lo(2 * a + 1), up(a + 1), up(a)], 1), np.stack([lo(2 * a + 1), lo(2 * a + 2), up(a + 1)], 1)])
        v, n = np.concatenate([v, w]), np.concatenate([n, m]); f = np.cross(v[s[:, 1]] - v[s[:, 0]], v[s[:, 2]] - v[s[:, 0]]); bad = np.einsum("ij,ij->i", f, n[s].sum(1)) < 0; s[bad] = s[bad][:, ::-1]
        return v, n, np.concatenate([t, u + c, s]).astype(np.int32)
    def border(): return tris(*net(AN, [at(B0), at(B1)], 0.0, 1))
    def under():
        """the hem's edge, turned in"""
        P, N = net(AN, [at(B1), at(0.0022)], 0.0, 1); lip, ln = net(AN, [at(0.0)], TH / 2, 1); P2, N2 = net(AN, [at(0.0022)], TH, -1)
        ln = ln * 0 + np.array([0, -1.0, 0]); a = tris(np.concatenate([P, lip, P2], 1), np.concatenate([N, ln, N2], 1)); return a
    def inside():
        """the cloth's inside up to a hand's breadth over the knees, and there a dark floor across it, that the legs go through. (Closed at the hips, one looked through the open hem of a sitting figure up to the top's hem)"""
        P, N = net(AN[::2] , [at(0.0022), at(0.030), 0.290, 0.340, 0.374, 0.402, 0.440, 0.486], TH, -1); v, n, t = tris(P, N); m, k = P.shape[:2]
        c = len(v); v = np.concatenate([v, [[0, 0.488, CZ]]]).astype(F32); n = np.concatenate([n, [[0, -1, 0]]]).astype(F32); i = np.arange(m) * k + k - 1; j = np.roll(i, -1); L = np.stack([i, j, np.full(m, c)], 1)
        f = np.cross(v[L[:, 1]] - v[L[:, 0]], v[L[:, 2]] - v[L[:, 0]])[:, 1] > 0; L[f] = L[f][:, ::-1]; return v, n, np.concatenate([t, L.astype(np.int32)])
    def weigh(p):
        """as the short skirt above the knee (the front and the sides lie on the nearer thigh, the back shares with the hips), but from the hip line down all of it is on the thighs
        (a part left on the hips would hang through the floor when the figure sits), and under the knee on the shins: the chains take that. Taken at the cloth's outside
        for its inside too, so the two never pass through each other"""
        a = ang(p); y = p[:, 1]; r = rad(a, y); q = np.stack([r * np.sin(a), y, r * np.cos(a) + CZ], 1).astype(F32); W = B.weights(q, None, False, (None, None, lambda q, sd: np.full(len(q), FAR, F32))); I = B.rig.idx; c = np.cos(a)
        k = step(0.745, 0.600, y) * np.interp(c, (-1, -0.6, 0.0, 0.55, 0.85, 1.0), (0.58, 0.70, 0.96, 0.97, 0.90, 0.86)).astype(F32); k = np.maximum(k, step(0.640, 0.540, y))
        w = mix(0.022, 0.120, step(0.66, 0.46, y)); l = step(-1, 1, q[:, 0] / w); W *= (1 - k)[:, None]
        b_ = MAXI_BACK * step(0.55, -0.55, c); s = np.clip((MAXI_KNEE[0] + b_ - y) / (MAXI_KNEE[0] - MAXI_KNEE[1] + 2 * b_), 0, 1); s = s * s * (3 - 2 * s)
        for sd, m in ((("left", l), ("right", 1 - l))): W[:, I[sd + "UpperLeg"]] += k * m * (1 - s); W[:, I[sd + "LowerLeg"]] += k * m * s
        up_ = step(0.655, 0.715, y)[:, None]; return B.rig.top4(W * (1 - up_) + B.weights(q, None, False) * up_)
    tone = lambda p, n: np.clip(0.90 + 0.15 * fold(ang(p), p[:, 1]), 0.5, 1.0).astype(F32)
    # the legs one sees under the hem: a little thinner than the body's (nothing over the knee touches the cloth from inside), up into the dark
    thin = lambda y: 0.0006 + 0.0054 * step(0.27, 0.36, y) + 0.0060 * step(0.415, 0.465, y)
    leg = lambda p: smax(smax(np.minimum(B.leg(p, "left"), B.leg(p, "right")) + thin(p[:, 1]), p[:, 1] - 0.505, 0.004), 0.2015 - p[:, 1], 0.002)       # from under the calves' upper edge (0.205, make.py)
    def leg_w(p):
        W = B.weights(p, None, False) * 0; I = B.rig.idx; s = step(MAXI_KNEE[0], MAXI_KNEE[1], p[:, 1])
        for sd, on in (("left", p[:, 0] > 0), ("right", p[:, 0] <= 0)): W[:, I[sd + "UpperLeg"]] = on * (1 - s); W[:, I[sd + "LowerLeg"]] = on * s
        return W
    cloth = lambda m, slot, tn: Piece(None, slot, "cloth", 0, *ALL, mesh=m, weigh=weigh, foot=False, tone=tn)
    return Item("bottom:longskirt", [cloth(upper, "bottom", tone), cloth(border, "bottom2", tone), cloth(under, "bottom", tone), cloth(inside, "bottom", dark(0.55)),
                                     Piece(leg, "skin|legs", "skin", 900, (-0.24, 0.19, -0.16), (0.24, 0.515, 0.16), 0.0045, weigh=leg_w, foot=False, inner=True, unseen=lambda p: p[:, 1] > 0.4865, tone=lambda p, n: (1 - 0.45 * step(0.27, 0.40, p[:, 1])).astype(F32))],
                ["skin:torso", "skin:hips", "skin:upperthighs", "skin:thighs", "skin:shins"])

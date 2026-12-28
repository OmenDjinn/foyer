# Hair: a smooth cap on the skull plus locks that lie on it or hang from it. Angles in degrees around the middle of the head:
# az 0 = front, + to the figure's left; el 0 = the height of the middle, 90 = the crown.
import numpy as np
from sdf import *
from wear import *

PHONES = {"close": ("buzz", "tail", "bun", "puffs", "braid"), "mid": ("crop", "messy", "part", "sweep", "curls", "pixie"), "wide": ("bob", "long", "waves"), "huge": ("afro",)}          # the size of the headphones' cups for every hair
BANDS = {"close-bare": ("buzz",), "close-tied": ("tail", "bun", "puffs", "braid"), "mid-part": ("part",), "mid-crop": ("crop",), "mid-full": ("curls", "pixie"), "mid-high": ("sweep", "messy"), "wide": PHONES["wide"], "huge": PHONES["huge"]}          # and their band
# Hats come in one size: a hat hugs the skull and ends on the hat line (below), and the hair that would be under it is not drawn. For that every hair's mesh is cut, when everything
# else about it is done (split(), which post.py calls last), into parts of its own: "hair:<name>/under", what lies over the cut (every worn hat hides it by "hair/under");
# "hair:<name>/out", a tail or a plait from its tie on, with the tie (a hat without an opening hides it by "hair/out"; it comes out through the cap's opening at the back); and the
# rest, "hair:<name>" (sideburns, nape, lengths), which stays, closed by a lid where it is thick. Without a hat all the parts are drawn, and together they are the hair as it was made
# in one piece: the cut only adds points on the old triangles' edges and gives them what the edge has there (place, normal, shade, tone, weights, place on the picture of strands).
# The head's hair behind a tail sways with the tail (the weights fall off slowly: tail and head are one piece of hair). A hat without an opening hides the tail, but the tail's
# joints still swing, and what sways with them would swing with a tail that is not there and tear open (seen: a hole at the back of the head in a bow). So that hair goes to the
# part "out" too, with its piece of the lid: without a hat and with a cap it is drawn and moves as it always did. And every hat without an opening gets the same triangles once
# more, moved by the head alone, as a mesh of its own, "hat:<name>/nape" (hair, in the hair's colour): it is drawn with that hat only, and every hair but the tail hides it by
# "hat/nape". (A part can only hide, not show: so what is to be seen with a hat only must belong to the hat.)
# HATZ is what is left of the old sizes: one zone that every hair wears ("hat/fit" names every hat's cloth; a hood that hides hats hides that, and "hat/nape", below). Hats
# hide the headphones.
HATZ = {"fit": ("crop", "messy", "part", "sweep", "buzz", "curls", "pixie", "bob", "long", "tail", "bun", "puffs", "braid", "waves", "afro")}
HAT_HIDES = ["hair/under"]          # what a hat (anything that sits on the hat line) hides of every hair
HAT_OUT = ["hair/out"]              # and what a hat without an opening at the back hides too: a tail, a plait
HAT_NAPE = "nape"                   # the mesh of such a hat that is the hair behind a hidden tail, at rest (above)
def hides(name): return ["extra/" + z for z in dict.fromkeys([*PHONES, *BANDS]) if name not in PHONES.get(z, ()) + BANDS.get(z, ())] + ["hat/" + z for z, n in HATZ.items() if name not in n]
# ---- the hat line: a plane round the head, through the forehead and a little lower behind. Heights are over the head's middle (Head.C), depths are z from it.
HAT_Y, HAT_TILT = 0.0192, 0.0550          # its height at depth 0 and how much it rises per metre towards the face (front about 10 degrees over the middle, sides 6.5, back 3.5)
HAT_UP, HAT_IN = 0.0030, 0.0100           # hair stays up to this much over the line, as far out as this from the skull: that edge is inside every hat's cloth and is not seen
# further out the cut falls: at first by so much for every metre (never less than the bucket hat's brim falls, 0.78 and at most 0.874 in its waves, so that no hair comes through
# the brim), and steeper the further out it is (the bend, 1/m: with every metre the fall grows by twice that). So thick hair comes out from under a hat's edge on a round shoulder
# and not on a ledge. HAT_CUT: (fall, bend) of every hair; long, heavy hair leaves the hat more steeply (it hangs), a cloud of curls stays full.
HAT_FALL = 0.90
HAT_CUT = {"": (HAT_FALL, 9.0), "bob": (2.40, 24.0), "long": (2.40, 24.0), "waves": (2.40, 24.0), "pixie": (2.40, 24.0), "afro": (1.50, 14.0), "curls": (HAT_FALL, 7.0)}
def hat_y(z): return HAT_Y + HAT_TILT * z
def fall(out, cut): out = np.maximum(out, 0); return cut[0] * out + cut[1] * out * out
def skull_far(B, d):
    """how far the skull reaches from the head's middle along the directions d (n, 3)"""
    d = np.asarray(d, F32).reshape(-1, 3); t = np.full(len(d), 0.17, F32)
    for _ in range(24): t = t - B.head.skull((B.head.C + d * t[:, None]).astype(F32))
    return t
_LINE = {}
def hat_rim(B):
    """the hat line on the skull, both sides alike: (degrees from the face 0..180, degrees over the middle, metres from the middle, metres from the head's upright axis)"""
    if B.name not in _LINE:
        az = np.arange(0, 180.5, 2.0); a = np.radians(az); e = np.full(len(a), 0.1)
        for _ in range(16):
            r = skull_far(B, np.stack([np.sin(a) * np.cos(e), np.sin(e), np.cos(a) * np.cos(e)], 1)); e = np.arcsin(np.clip(hat_y(r * np.cos(e) * np.cos(a)) / r, -0.9, 0.9))
        _LINE[B.name] = (az, np.degrees(e), r.astype(np.float64), (r * np.cos(e)).astype(np.float64))
    return _LINE[B.name]
def ring_out(B, p):
    """(degrees from the face, -180..180; metres outside the ring that lies HAT_IN off the skull on the hat line) of points"""
    A, _, _, RHO = hat_rim(B); q = np.asarray(p, np.float64) - B.head.C; az = np.degrees(np.arctan2(q[:, 0], q[:, 2])); return az, np.hypot(q[:, 0], q[:, 2]) - np.interp(np.abs(az), A, RHO) - HAT_IN
def under(B, bend=HAT_CUT[""]):
    """a function of points: > 0 where hair is under a hat (metres over the cut)"""
    C = B.head.C
    def u(p): q = np.asarray(p, np.float64) - C; return q[:, 1] - hat_y(q[:, 2]) - HAT_UP + fall(ring_out(B, p)[1], bend)
    return u
def cut_at(B, az, out, bend=HAT_CUT[""]):
    """points on the cut: az degrees from the face, out metres outside the ring"""
    A, _, _, RHO = hat_rim(B); C = np.asarray(B.head.C, np.float64); az, out = np.broadcast_arrays(np.asarray(az, np.float64), np.asarray(out, np.float64)); az = (az + 180) % 360 - 180; a = np.radians(az)
    rho = np.interp(np.abs(az), A, RHO) + HAT_IN + out; z = rho * np.cos(a); return np.stack([C[0] + rho * np.sin(a), C[1] + hat_y(z) + HAT_UP - fall(out, bend), C[2] + z], -1)
def leaves(B, c, axis, pts, r0, r1, far=0.0125, clear=None):
    """> 0 on a tail or a plait from its tie on: behind the tie's ring (c: its middle; axis: the way it faces, towards the face), within r0 (growing to r1) of the line pts that the
    tail takes, and `far` off the skull. clear: further along the line only what is that far off the skull (a tail hangs clear of the head, and what lies on the head there is not the
    tail; a plait lies on the head's hair all the way down, it has no such rule). Before the ring the hair that runs into it stays too, as wide as the ring's hole: it closes the hole.
    The hair of the head round the tie that is thicker than a cap's cloth stays with the tail: it is seen in the cap's opening, where the hair is gathered into the tie."""
    c = np.asarray(c, np.float64); a = np.asarray(unit(axis), np.float64); pts = np.asarray(pts, F32)
    def k(p):
        q = np.asarray(p, F32); d, t = line(q, pts, 6, r1 + 0.03); off = far if clear is None else far + (clear - far) * step(0.03, 0.10, t); x = c - np.asarray(p, np.float64); s = x @ a
        return np.minimum(np.minimum(np.maximum(s, np.minimum(0.021 - np.linalg.norm(x - s[:, None] * a, axis=1), s + 0.025)), r0 + (r1 - r0) * step(0.0, 0.30, t) - d), B.head.skull(q) - off).astype(np.float64)
    return k
def slice_(A, t, f, fixed=None, where=None):
    """cuts the triangles of a mesh along f = 0. A: its arrays, one value per point (the first is the points themselves); t: the triangles. Every array is carried to the new points
    in proportion along the edge, so that what is drawn afterwards is what was drawn before. Where an edge crosses is found on the edge itself (f may bend along it), not from the
    values at its two ends. fixed: an array of the points (their weights): an edge whose two ends differ in it is not cut between them, the cut goes through its nearer end (the new
    point is that end once more). A point between two ends that move differently does not stay on the edge when the figure moves, and the surface would not be the one it was; so
    the cut is a little ragged there and the surface is exact. where: only edges with both ends in it are treated so. -> (A, t, s): s is f at the points, exactly 0 at the new ones
    (they come last)"""
    v = A[0]; s = np.asarray(f(v), np.float64).copy(); s[s == 0] = 1e-9; side = s > 0; x = side[t]; cross = x.any(1) & ~x.all(1)
    if not cross.any(): return A, t, s
    tc = t[cross]; e = np.concatenate([tc[:, [0, 1]], tc[:, [1, 2]], tc[:, [2, 0]]]); e = np.unique(np.sort(e[side[e[:, 0]] != side[e[:, 1]]], 1), axis=0); a, b = e[:, 0], e[:, 1]; lo, hi = np.zeros(len(e)), np.ones(len(e))
    for _ in range(20): m = (lo + hi) / 2; k = (np.asarray(f(v[a] + (v[b] - v[a]) * m[:, None])) > 0) == side[a]; lo = np.where(k, m, lo); hi = np.where(k, hi, m)
    w = (lo + hi) / 2
    if fixed is not None: k = np.abs(fixed[a] - fixed[b]).reshape(len(e), -1).max(1) > 1e-4; k = k & where[a] & where[b] if where is not None else k; w = np.where(k, np.round(w), w)
    new = {(int(i), int(j)): len(v) + n for n, (i, j) in enumerate(e)}; A = [np.concatenate([x, x[a] + (x[b] - x[a]) * (w[:, None] if x.ndim > 1 else w)]) for x in A]; out = []
    for i, j, k in tc.tolist():
        while side[i] == side[j] or side[i] == side[k]: i, j, k = j, k, i          # i alone on its side
        p, q = new[(min(i, j), max(i, j))], new[(min(i, k), max(i, k))]; out += [(i, p, q), (p, j, k), (p, k, q)]
    return A, np.concatenate([t[~cross], np.array(out, t.dtype)]), np.concatenate([s, np.zeros(len(e))])
def polar(p, c):
    q = p - c; r = norm(q); return np.arctan2(q[:, 0], q[:, 2]), np.arcsin(np.clip(q[:, 1] / np.maximum(r, 1e-6), -1, 1))
class Hair:
    def __init__(s, B, seed=3): s.B, s.H, s.rng, s.L, s.shell = B, B.head, np.random.default_rng(seed), [], []
    def at(s, az, el, up=0.0):
        a, e = np.radians(az), np.radians(el); d = V(np.sin(a) * np.cos(e), np.sin(e), np.cos(a) * np.cos(e)); t = 0.17
        for _ in range(16): t -= float(s.H.skull((s.H.C + d * t)[None])[0])
        return s.H.C + d * (t + up)
    def r(s, a): return s.rng.uniform(-a, a)
    def lock(s, pts, w, prof=(0.55, 1.0, 0.98, 0.74, 0.22), flat=1.5, ridge=None):
        x = np.linspace(0, 1, len(pts)); s.L.append((np.array(pts, F32), [w * float(np.interp(t, np.linspace(0, 1, len(prof)), prof)) for t in x], flat, ridge))
    def way(s, pts, w, prof, flat=1.5, ridge=None):
        """a lock through points given as (az, el, height over the skull)"""
        s.lock([s.at(*q) for q in pts], w, prof, flat, ridge)
    def over(s, a0, a1, w, up=(0.012, 0.010), lift=0.02, curl=0.0, n=5, prof=(0.55, 1.0, 0.98, 0.74, 0.22), flat=1.5, ridge=None):
        """a lock that follows the skull from (az, el) to (az, el)"""
        pts = []
        for k in range(n):
            t = k / (n - 1); pts.append(s.at(a0[0] + (a1[0] - a0[0]) * t + curl * t * t, a0[1] + (a1[1] - a0[1]) * t, up[0] + (up[1] - up[0]) * t + lift * np.sin(np.pi * t)))
        s.lock(pts, w, prof, flat, ridge); return pts
    def cap(s, line, thick, soft=0.07, bump_=None):
        xs, ys = np.radians([a for a, _ in line]), np.radians([e for _, e in line])
        def f(p):
            az, el = polar(p, s.H.C); t = thick(az, el) if callable(thick) else thick
            if bump_ is not None: t = t + bump_(az, el)
            w = soft(az) if callable(soft) else soft; k = step(-w, w, el - curve(np.abs(az), xs, ys)); return s.H.skull(p) - (t * k - 0.012 * (1 - k))
        s.shell.append(f)
    def add(s, f): s.shell.append(f)
    def item(s, name, tris=5600, k=0.0060, long=False, lo=(-0.30, 1.10, -0.32), hi=(0.30, 1.90, 0.34), h=0.0038, extra=(), n=4, tone=None, out=None, whole=True):
        S = Strands(s.L, s.H.C, n) if s.L else None
        def f(p):
            d = np.full(len(p), FAR, F32)
            for g in s.shell: d = smin(d, g(p), 0.010) if len(s.shell) > 1 else np.minimum(d, g(p))
            d = S(p, d, k) if S else d
            return smax(d, 0.021 - smin(s.B.trunk(p), np.minimum(s.B.arm(p, "left"), s.B.arm(p, "right")), 0.03), 0.008) if long else d          # long hair lies on the shoulders, it does not go into them
        # .hat: what split() needs to cut the finished mesh for a hat: the shape, how steeply the cut bends down, and what leaves through a cap's opening (out: leaves(); whole: all of
        # it, as a tail that hangs free behind the head; not whole: only what is over the cut, as a plait that lies on the head and comes out from under any hat's edge further down)
        it = Item("hair:" + name, [Piece(f, "hair", "hair", tris, lo, hi, h, head="long" if long else "head", inside=lambda p: s.H.skull(p) < -0.004, tone=tone or s.tone, uv=s.uv)] + list(extra), hides(name))
        it.hat = dict(f=f, bend=HAT_CUT.get(name, HAT_CUT[""]), out=out, whole=whole); return it
    def strand(s, p, only=None):
        """points on the picture of strands: (the lock they belong to, -1 = the cap; u; v). The lines run the way the lock goes, on the cap from the crown downwards. only: the locks are given"""
        az, el = polar(p, s.H.C); u, v = 0.015 + 0.97 * np.abs(az) / np.pi, np.clip(0.95 - 0.9 * (p[:, 1] - 1.0) / 0.75, 0.02, 0.98); L = np.full(len(p), -1)
        best = np.full(len(p), FAR, F32)
        for g in s.shell: best = np.minimum(best, g(p))
        best = best - 0.003 if s.shell else best
        for i, (P, r, _, _) in enumerate(s.L):
            c = spline(np.column_stack([P, np.asarray(r, F32)]), 4); m = len(c) - 1; lo, hi = c[:, :3].min(0) - 0.05, c[:, :3].max(0) + 0.05; on = np.all((p > lo) & (p < hi), 1) if only is None else only == i
            if not on.any(): continue
            q = p[on]; bd = np.full(len(q), FAR, F32); bu = np.zeros(len(q), F32); bv = np.zeros(len(q), F32)
            for k in range(m):
                a, b = c[k, :3], c[k + 1, :3]; e = b - a; l = float(e @ e)
                if l < 1e-12: continue
                h = np.clip((q - a) @ e / l, 0, 1); w = q - a - h[:, None] * e; d = norm(w) - (c[k, 3] + (c[k + 1, 3] - c[k, 3]) * h); o = (a + b) / 2 - s.H.C; o = unit(o - unit(e) * float(o @ unit(e))); x = np.cross(unit(e), o); n = d < bd
                bd = np.where(n, d, bd); bu = np.where(n, np.arctan2(w @ x, w @ o) / (2 * np.pi) + 0.5, bu); bv = np.where(n, (k + h) / m, bv)
            n = bd < best[on] if only is None else np.full(len(q), True); idx = np.where(on)[0][n]; best[idx] = bd[n]; L[idx] = i; u[idx] = bu[n]; v[idx] = 0.05 + 0.9 * bv[n]
        return L if only is None else only, u, v
    def uv(s, p, t):
        """the place of a mesh on the picture of strands. A triangle lies on the lock its middle belongs to, whole, so that the lines of two locks meet at an edge and never run into each other: (which points, triangles, uv)"""
        t = np.asarray(t); m = p[t].mean(1); L, _, _ = s.strand(m)
        for _ in range(3):                                                        # a single triangle among others goes with them
            e = np.sort(np.concatenate([t[:, [0, 1]], t[:, [1, 2]], t[:, [2, 0]]]), 1).astype(np.int64); k = e[:, 0] * len(p) + e[:, 1]; o = np.argsort(k, kind="stable"); a, b = o[:-1][k[o][:-1] == k[o][1:]], o[1:][k[o][:-1] == k[o][1:]]; n = len(t)
            N = np.full((n, 3), -9); N[a % n, a // n] = L[b % n]; N[b % n, b // n] = L[a % n]; x = np.sort(N, 1); L = np.where((x[:, 0] == x[:, 1]) & (x[:, 1] > -9), x[:, 0], np.where((x[:, 1] == x[:, 2]) & (x[:, 1] > -9), x[:, 1], L))
        _, mu, _ = s.strand(m, L); l = np.repeat(L, 3); _, u, v = s.strand(p[t.ravel()], l); w = np.where(l >= 0, np.round(np.repeat(mu, 3) - u), 0).astype(np.int64)          # w: a lock is closed, its two ends meet underneath
        key = (t.ravel().astype(np.int64) * (len(s.L) + 1) + l + 1) * 3 + w + 1; k, first, inv = np.unique(key, return_index=True, return_inverse=True)
        u = np.where(l >= 0, 0.14 + (l * 0.618) % 1 * 0.46 + 0.25 * (u + w), u)
        return t.ravel()[first], inv.reshape(t.shape).astype(np.int32), np.stack([np.clip(u[first], 0.01, 0.99), np.clip(v[first], 0.02, 0.98)], 1).astype(F32)
    def tone(s, p, n):
        """darker near the roots at the sides and the nape, lighter on top where the light falls; uneven like hair"""
        return np.clip(0.74 + 0.26 * step(0.002, 0.050, s.H.skull(p)), 0.5, 1.0)
# where hair begins: (azimuth, elevation); the front line, the temple, the sideburn, behind the ear, the nape (low, and running out thin there)
LINE = [(0, 36), (22, 35.5), (40, 32), (52, 22), (60, 6), (67, -12), (75, -24), (85, -22), (97, 0), (108, -12), (122, -38), (140, -58), (160, -64), (180, -66)]          # tapered
NEAT = [(0, 35), (22, 35), (40, 33), (54, 26), (62, 17), (67, 6), (70, -8), (73, -25), (87, -25), (97, 0), (108, -14), (122, -42), (138, -58), (160, -60), (180, -60)]        # a straight sideburn, a square nape
FULL = [(0, 33), (22, 34), (40, 32), (52, 24), (62, 8), (68, -8), (76, -18), (86, -16), (97, -2), (108, -20), (122, -44), (140, -60), (160, -66), (180, -67)]           # round
SOFT = [(0, 38), (22, 37), (40, 31), (53, 17), (62, -2), (70, -14), (80, -18), (90, -8), (104, 0), (122, -38), (145, -60), (165, -66), (180, -68)]                       # long hair's
def thin(front=0.045, back=0.17):
    """a clear line at the forehead, running out towards the nape"""
    return lambda az: front + (back - front) * step(np.radians(98), np.radians(140), np.abs(az))
def grow(a, b): return lambda az, el: a + b * step(0.0, 0.85, el)

def nape(h, on, rows, seed=0.0, w=0.034):
    """the back of short hair: rows of flat, wide locks that lie on one another and run out into the skin"""
    for e0, e1, n, up, sp in rows:
        for az in np.linspace(-sp, sp, n):
            az += h.r(3); h.way([on(180 + az * .80, e0, -.004), on(180 + az * .92, e0 * .64 + e1 * .36, up), on(180 + az, e0 * .30 + e1 * .70 + h.r(2), up * .75), on(180 + az * 1.04, e1 + h.r(4), up * .10 - .001)], w, (0.55, 1, 0.86, 0.30), 3.0)

def crop(B):
    """short at the sides, a textured top of big pointed locks, brushed forward and up"""
    h = Hair(B, 3); th = lambda az, el: 0.0048 + step(0.0, 0.85, el) * (0.0175 + 0.0075 * step(0.35, -0.25, np.cos(az) * np.cos(el))); h.cap(LINE, th, thin()); P = (0.85, 1.0, 0.72, 0.06)
    on = lambda az, el, up: (az, el, float(th(np.radians(az), np.radians(el))) + up)
    for az, w, lean, up, e in ((-49, 27, 3, .0165, 46), (-33, 33, 5, .0320, 50), (-14, 36, 8, .0425, 54), (7, 37, 11, .0450, 55), (27, 34, 9, .0370, 51), (44, 28, 2, .0215, 46)):
        h.way([(az, 36 - abs(az) * .10, -.020), (az + lean * .2, e - 8, up * .48), (az + lean * .8, e + 4, up), (az + lean * 1.8, e + 14 + h.r(3), up * 1.06 + h.r(.003))], w / 1000, P, 1.85)
    for az, up in ((-62, .020), (-38, .0300), (-8, .0320), (22, .0310), (48, .025)): h.way([(az, 48 - abs(az) * .1, .000), (az + 4, 58, .030), (az + 12, 70 + h.r(2), up), (az + 28, 80 + h.r(4), up * 1.08)], 0.034, P, 2.0)
    for az in (-100, -50, 0, 50): h.way([(az, 64, .004), (az + 10, 76, .0220), (az + 40, 86, .0225), (az + 90, 84, .0235 + h.r(.002))], 0.032, P, 2.0)
    nape(h, on, ((78, 34, 6, .0058, 84), (46, -2, 7, .0040, 70), (8, -40, 7, .0024, 58)))
    return h.item("crop", 5200, 0.0034)

def messy(B):
    """tousled: thin sides, a soft top of loose tufts that fall to one side and forward, some of them standing off"""
    h = Hair(B, 31); th = lambda az, el: 0.0060 + 0.026 * step(0.10, 0.95, el); h.cap(LINE, th, thin()); P = (0.80, 1.0, 0.80, 0.10); on = lambda az, el, up: (az, el, float(th(np.radians((az + 180) % 360 - 180), np.radians(el))) + up)
    # the front: from the crown forward, the tips over the forehead, all to its right
    for az, el, w, da, up, e1 in ((44, 62, 30, -2, .022, 33), (28, 66, 34, -14, .030, 36), (10, 68, 36, -20, .034, 33), (-8, 68, 36, -24, .034, 36), (-26, 64, 34, -26, .030, 30), (-44, 58, 30, -22, .022, 24)):
        h.way([on(az, el + 6, -.006), on(az + da * .35, el - 4, up * .85), on(az + da * .75, e1 + 12, up * .95), on(az + da + h.r(3), e1 + 1, up * .62), on(az + da * 1.25 + h.r(3), e1 - 6, up * .46)], w / 1000, (0.7, 1.0, 0.95, 0.62, 0.10), 1.6)
    # long loose locks from the crown over the sides and the back; their pointed tips stand off and break the outline
    for az, e1, w, da, up in ((-64, 40, 30, 10, .022), (-88, 35, 33, 18, .026), (-112, 38, 34, 12, .023), (-136, 32, 35, 20, .027), (-160, 37, 35, 14, .024), (176, 31, 36, 20, .027), (152, 37, 35, 13, .024), (128, 32, 34, 20, .027), (104, 38, 33, 12, .023), (80, 35, 32, 16, .025), (58, 42, 28, 8, .020)):
        h.way([on(az - da * .6, 80, .000), on(az - da * .2, 68, up * .70), on(az + da * .2, 56, up), on(az + da * .6, 45 + h.r(2), up * .95), on(az + da + h.r(3), e1, up * 1.15)], w / 1000, (0.60, 1.0, 1.0, 0.70, 0.06), 2.3)
    for az, w, da, up in ((-140, 30, 22, .046), (-84, 30, -20, .048), (-34, 28, -26, .050), (28, 28, 24, .046), (88, 30, 22, .048), (150, 30, -22, .046)):
        h.way([on(az, 86, .010), on(az + da * .3, 76, up * .75), on(az + da * .7, 66, up), on(az + da + h.r(4), 56 + h.r(2), up * 1.04)], w / 1000, (0.60, 1.0, 0.78, 0.06), 2.1)
    nape(h, on, ((46, 10, 7, .0070, 84), (26, -22, 7, .0046, 68), (-4, -48, 7, .0024, 56)))
    return h.item("messy", 5600, 0.0065)

def part(B):
    """neat, parted on its left, combed over to the right, a straight sideburn"""
    h = Hair(B, 21); a0 = np.radians(33)
    def thick(az, el):
        s_ = 0.16 * np.cos(el) * np.sin(az - a0); on = step(-0.12, 0.10, np.cos(az - a0) * np.cos(el))      # s_: how far from the parting, + to its left; it ends at the crown
        r = 0.011 + 0.032 * step(0.0, -0.050, s_) * step(0.30, 0.95, el); l = 0.011 + 0.013 * step(0.0, 0.034, s_) * step(0.35, 0.95, el); k = step(-0.006, 0.006, s_); both = 0.008 + 0.026 * step(0.25, 1.0, el) * (0.42 + 0.58 * step(-0.6, 0.5, np.cos(az)))      # rounder at the back of the crown
        return 0.0055 * (1 - step(-0.1, 0.5, el)) + step(-0.1, 0.5, el) * (both * (1 - on) + (r * (1 - k) + l * k - 0.006 * np.exp(-(s_ / 0.006) ** 2)) * on)
    h.cap(NEAT, thick, thin(0.040, 0.13))
    on = lambda az, el, up: (az, el, float(thick(np.radians((az + 180) % 360 - 180), np.radians(el))) + up)
    nape(h, on, ((70, 20, 8, .0030, 66), (42, -8, 8, .0026, 62), (8, -40, 8, .0014, 54)), w=0.040)
    for k, (e0, m, az, e1, up) in enumerate(((35, -6, -52, 33, .040), (45, -20, -66, 37, .046))): h.way([(32, e0 + 3, .000), (18, e0 + 9, up * .80), (m, e0 + 13, up), ((m + az) / 2 - 4, (e0 + e1) / 2 + 12, up * .86), (az, e1 + 7, .026), (az - 8, e1 - 5, .009)], 0.041, (0.40, 0.95, 1.0, 0.9, 0.22), 1.9)
    return h.item("part", 4600, 0.0140)

def sweep(B):
    """longer on top, swept up and back from the forehead, short sides"""
    h = Hair(B, 23); th = grow(0.0055, 0.014); h.cap(LINE, th, thin()); on = lambda az, el, up: (az, el, float(th(np.radians(az), np.radians(el))) + up)
    def at(x, phi):
        """(az, el) of a point on a line that runs straight from the front to the back; x: degrees to the side, phi: 0 = front, 90 = top"""
        x, f = np.radians(x), np.radians(phi); d = (np.sin(x), np.cos(x) * np.sin(f), np.cos(x) * np.cos(f)); return float(np.degrees(np.arctan2(d[0], d[2]))), float(np.degrees(np.arcsin(d[1])))
    for x, w, up in ((-46, 26, .0095), (-34, 32, .0255), (-20, 35, .0405), (-7, 36, .050), (7, 36, .051), (20, 35, .0425), (34, 32, .0275), (46, 26, .0105)):
        j = h.r(.0025); h.way([(*at(x, p), u) for p, u in ((37, -.020), (44, up * .72 + .004), (56, up + j), (72, up * .98), (92, up * .84), (112, up * .66), (132, up * .50 + .002), (152, .010), (170 + h.r(5), .002))], w / 1000, (0.80, 1.0, 1.0, 1.0, 0.95, 0.85, 0.25), 1.5)
    nape(h, on, ((24, -20, 6, .0040, 58), (0, -46, 7, .0024, 56)))
    return h.item("sweep", 5400, 0.0056)

def curls(B):
    """round, short curls, a full outline"""
    h = Hair(B, 17); xs, ys = np.radians([a for a, _ in FULL]), np.radians([e for _, e in FULL]); th = lambda az, el: 0.005 + 0.036 * step(-0.55, 0.6, el) * step(-0.02, 0.40, el - curve(np.abs(az), xs, ys))
    h.cap(FULL, lambda az, el: th(az, el) * 0.82, thin(0.06, 0.14)); n = 178; g = np.pi * (3 - np.sqrt(5)); B_ = []
    for i in range(n):
        e = np.degrees(np.arcsin(1 - 2 * (i + 0.5) / n)); a = (np.degrees(i * g) + 180) % 360 - 180; l = float(np.degrees(curve(np.array([np.radians(abs(a))]), xs, ys)[0]))
        if e < l + 3: continue
        t_ = float(th(np.radians(a), np.array([np.radians(e)]))[0]); k = t_ / 0.041; R_ = 0.0165 + 0.0085 * k + h.r(0.0012); c = h.at(a + h.r(4), e + 1 + h.r(2), t_ * 0.74 + h.r(0.0030)); o = unit(c - h.H.C); u = unit(np.cross(o, V(h.r(1), 1, h.r(1)))); B_.append((c, R_, o, u, np.cross(o, u), h.r(np.pi), 1 if i % 2 else -1))
    def balls(p):
        """every curl is a ball with one soft groove that winds in towards its middle"""
        d = np.full(len(p), FAR, F32)
        for c, R_, o, u, w, ph, sg in B_:
            q = p - c; near_ = np.abs(q).max(1) < R_ + 0.030
            if not near_.any(): continue
            q = q[near_]; r = norm(q); a = np.arctan2(q @ w, q @ u); z = np.clip(q @ o / np.maximum(r, 1e-6), -1, 1); swirl = np.cos(sg * a + 9.0 * np.arccos(z) / np.pi * 2.2 + ph); d[near_] = smin(d[near_], r - R_ + 0.0016 * step(0.2, 1.0, swirl) * step(-0.3, 0.3, z), 0.0100)
        return d
    h.add(balls); return h.item("curls", 7600, 0.0, h=0.0036)

def drop(h, az, top, w, y_end, out=0.026, curl=0.016, el1=4, mid=40, flat=1.5, wave=0.0, ridge=None, tip=0.22, rise=0.018, inn_=0.0):
    """a long lock: from the parting over the skull, then straight down, the end turned in; inn_: how much nearer to the neck half way down"""
    a = h.at(top[0], top[1], 0.006); b = h.at(top[0] + (az - top[0]) * 0.55, (top[1] + mid) / 2 + 6, rise); c = h.at(az, mid + 2, out * 0.80); e = h.at(az, el1 + 16, out); d = h.at(az, el1 - 6, out * 1.05)
    inn = unit(V(h.H.C[0] - d[0], 0, h.H.C[2] - d[2])); pts = [a, b, c, e, d]; n = max(2, int((d[1] - y_end) / 0.055)); side = unit(np.cross(V(0, 1, 0), inn))
    for k in range(1, n + 1): t = k / n; pts.append(d + V(0, (y_end - d[1]) * t, 0) + inn * (curl * t ** 2.2 + inn_ * np.sin(np.pi * min(t * 1.15, 1.0))) + side * wave * np.sin(t * np.pi * 2 + az * 0.05))
    h.lock(pts, w, (0.40, 0.85, 1.0, 1.0, 0.95, 0.80, tip), flat, ridge)
def fringe(h, p, ends, w=0.034, up=(.030, .031, .021), tip=(.0075, -4, -5)):
    """locks from the parting p over the forehead; they end in a round tip a little over the skin"""
    for k, (az, el) in enumerate(ends): h.way([(p[0], 66 - k * 1.2, .004), (p[0] + (az - p[0]) * .42, 62 - k * 1.5, up[0]), (p[0] + (az - p[0]) * .8, (el + 62) / 2 + 2, up[1]), (az, el + 8, up[2]), (az + tip[2] * np.sign(az - p[0] + 1e-6) * -1, el + tip[1], tip[0])], w, (0.45, 0.95, 1.0, 0.86, 0.30), 1.9)

def bob(B):
    """to the chin, parted on its left, a fringe to the other side"""
    h = Hair(B, 7); h.cap(SOFT, grow(0.008, 0.010), 0.07); p = (28, 74)
    for az in list(range(72, 180, 15)) + list(range(180, 290, 15)):
        a = az if az < 181 else az - 360; e = 1.254 + 0.018 * step(100, 180, abs(a)) + 0.004 * np.sin(az * 0.9); drop(h, a, (p[0] * .5 + 180 if 120 < az < 240 else p[0], 78), 0.040, e, 0.025, 0.040, flat=1.6, tip=0.55)
    fringe(h, (26, 74), ((-68, -24), (-60, -6), (-52, 9), (-42, 20), (-29, 28), (-14, 34), (2, 37)))
    for k, (az, el) in enumerate(((69, -22), (60, -2), (50, 14))): h.way([(p[0] + 2, 64 - k * 1.5, .004), (p[0] + (az - p[0]) * .5, 56, .024), (az - 2, el + 14, .022), (az, el - 2, .009)], 0.034, (0.45, 1.0, 0.9, 0.30), 1.9)
    return h.item("bob", 6000, 0.0090, lo=(-0.32, 1.12, -0.32), h=0.0034)

def pixie(B):
    """short all round, a heavy fringe swept over the forehead to its right, points before the ears and in the neck"""
    h = Hair(B, 41); th = grow(0.0075, 0.020); h.cap(SOFT, grow(0.0075, 0.0285), thin(0.06, 0.12)); p = (40, 70); on = lambda az, el, up: (az, el, float(th(np.radians((az + 180) % 360 - 180), np.radians(el))) + up)
    fringe(h, p, ((-70, -30), (-62, -8), (-55, 6), (-46, 14), (-34, 20), (-20, 24), (-4, 27), (12, 31)), 0.037, (.036, .040, .028), (.0080, -6, -7))
    for k, (az, el) in enumerate(((72, -32), (64, -10), (56, 8), (48, 22))): h.way([(p[0] + 2, 64 - k * 1.5, .004), (p[0] + (az - p[0]) * .5, 54, .026), (az - 2, el + 16, .023), (az + 2, el - 2, .0085)], 0.034, (0.45, 1.0, 0.9, 0.28), 1.9)
    for m in (1, -1):
        for az, e0, e1, up in ((84, 50, -6, .016), (98, 52, 4, .020), (112, 50, -16, .018)): h.way([(m * az, e0 + 10, .012), (m * az, e0 - 8, up + .003), (m * (az + 3), (e0 + e1) / 2 - 6, up + .008), (m * (az + 4), e1, .010)], 0.036, (0.6, 1, 0.9, 0.28), 2.0)
    for e0, e1, n, up, sp in ((84, 28, 5, .0135, 88), (48, -2, 6, .013, 70), (14, -36, 6, .010, 56), (-18, -60, 6, .0065, 46)):
        for az in np.linspace(-sp, sp, n): az += h.r(3); h.way([on(180 + az * .80, e0, -.004 if e0 < 70 else .004), on(180 + az * .92, e0 * .64 + e1 * .36, up * .8), on(180 + az, e0 * .30 + e1 * .70, up * .8), on(180 + az * 1.06, e1 + h.r(4), up * .42)], 0.044, (0.60 if e0 < 70 else 0.85, 1, 0.92, 0.28), 2.6)
    return h.item("pixie", 6200, 0.0070, lo=(-0.30, 1.16, -0.32), h=0.0034)

def long(B):
    """below the shoulders, parted on its right: an inner layer that closes, and over it broad locks with a bend at the jaw that taper to ends of different length"""
    h = Hair(B, 9); h.cap(SOFT, grow(0.008, 0.010), 0.07); p = (-14, 76)
    def inner(q):
        """what closes the hair behind the strands: a curtain round the back of the neck, narrower at the neck than at the ears"""
        y = q[:, 1]; t = np.clip((1.40 - y) / 0.32, 0, 1); rx = 0.150 - 0.030 * np.sin(np.pi * np.clip(t * 1.1, 0, 1)) + 0.010 * t; rz = 0.150 - 0.022 * np.sin(np.pi * np.clip(t * 1.1, 0, 1)) + 0.004 * t; a, z = np.abs(q[:, 0]), -(q[:, 2] + 0.010)
        r = np.sqrt((a / rx) ** 2 + (np.maximum(z, 0) / rz) ** 2 + (np.maximum(-z, 0) / 0.6) ** 2) + 1e-6; d = np.abs((r - 1) * 0.145) - 0.012; return smax(smax(smax(d, y - 1.44, 0.02), 1.046 + 0.006 * np.sin(q[:, 0] * 55) - y, 0.016), -(z + 0.015 + 0.02 * t), 0.02)
    h.add(inner)
    E = (1.034, 1.050, 1.026, 1.046, 1.038)
    for k, az in enumerate((104, 124, 146, 168, 192, 214, 236, 256)):
        a = az if az < 181 else az - 360; drop(h, a, (180, 80) if 130 < az < 230 else p, 0.048, E[k % 5] + 0.010 * step(150, 100, abs(a)), 0.024, 0.006, 2, 40, 1.9, 0.010 * (-1 if k % 2 else 1), None, 0.40, inn_=0.016)
    for m in (1, -1):
        for az, y, w in ((74, 1.120, .032), (90, 1.085, .036)): drop(h, m * az, p, w, y + (0.016 if m > 0 else 0), 0.020, 0.004, 0, 34, 1.8, 0.008, None, 0.34, inn_=0.012)
    for m, az in ((1, (p[0] + 3, 14, 40, 59, 69, 72)), (-1, (p[0] - 1, -32, -50, -62, -70, -73))):       # two curtains on every side: they run from the parting round the forehead and down, no ends on the skin
        h.way([(az[0], 70, .004), (az[1], 57, .024), (az[2], 43, .026), (az[3], 22, .024), (az[4], -5, .021), (az[5], -30, .012)], 0.036, (0.5, 1, 1, 0.95, 0.8, 0.40), 1.9)
        h.way([(az[0] + 2 * m, 66, .004), (az[1] - 8 * m, 51, .021), (az[2] - 10 * m, 40, .021), (az[3] - 7 * m, 23, .018), (az[4] - 5 * m, 2, .014), (az[5] - 4 * m, -20, .0085)], 0.029, (0.5, 1, 1, 0.9, 0.7, 0.32), 1.8)
    return h.item("long", 6400, 0.0090, True, lo=(-0.34, 0.95, -0.36))

def pulled(h, tie, n=13, up=0.020):
    """hair combed back to one point: locks that run from the front line to the tie, with furrows between them"""
    for az in np.linspace(-66, 66, n):
        a = h.at(az, 41 - abs(az) * 0.26, -0.006); m0 = h.at(az * 0.98, 48 - abs(az) * 0.24, up * 0.75); m1 = h.at(az * 0.94, 60 - abs(az) * 0.20, up)
        q = h.at(180 + az * 0.35 if abs(az) < 8 else np.sign(az) * (150 - abs(az) * 0.1), 62 - abs(az) * 0.3, up * 0.9); m2 = (m1 + q) / 2; m2 = m2 + unit(m2 - h.H.C) * 0.012 if tie[1] < 1.62 else (m1 + tie) / 2 + unit((m1 + tie) / 2 - h.H.C) * 0.010
        h.lock([a, m0, m1, m2, q, tie] if tie[1] < 1.62 else [a, m0, m1, m2, tie], 0.0205, (0.70, 1, 1, 0.95, 0.5), 1.35)
    for m in (1, -1):
        for az, el in ((70, 14), (82, 0), (104, 4), (124, -22), (146, -48)):
            t_ = tie[1] > 1.62; a = h.at(m * az, el, -0.006); b = h.at(m * (az + (180 - az) * (0.20 if t_ else 0.45)), el + (40 - el) * 0.5, 0.010); b2 = h.at(m * (az + (180 - az) * (0.35 if t_ else 0.75)), el + ((66 if t_ else 36) - el) * 0.85, 0.013); h.lock([a, b, b2, tie], 0.026, (0.60, 1, 1, 0.45), 1.6)
    a = h.at(180, -54, -0.004); h.lock([a, h.at(180, -20, 0.008), h.at(180, 10, 0.011), tie], 0.028, (0.55, 1, 1, 0.45), 1.7)
def ring(tie, r0, r, axis, slot="extra"): return Piece(lambda p: torus(p, tie, r0, r, axis), slot, "cloth", 320, tie - 0.06, tie + 0.06, 0.0035, head="head")          # slot "extra|under": a tie that goes under a hat with its knot; "extra|out": one that goes with its tail
def tail(B):
    """combed back into a pony tail, two loose strands at the temples"""
    h = Hair(B, 11); h.cap(SOFT, grow(0.006, 0.008), thin(0.05, 0.12)); tie = h.at(180, 34, 0.018); pulled(h, tie, 13, 0.020)
    for k, (x, y, w) in enumerate(((0, 0, 0.038), (0.026, 0.012, 0.028), (-0.026, 0.008, 0.028), (0.014, -0.015, 0.029), (-0.016, -0.012, 0.029))):
        s = tie + V(0, 0.006, -0.012); h.lock([tie, s + V(x * 0.5, 0.012, -0.036), s + V(x, -0.050, -0.070), s + V(x * 1.15, -0.140, -0.076 + y), s + V(x * 0.9, -0.230, -0.046 + y), s + V(x * 0.5, -0.300 - y, -0.012)], w, (0.5, 1.0, 1.1, 1.0, 0.75, 0.12), 1.25)
    for m in (1, -1): h.way([(m * 16, 52, .006), (m * 42, 40, .020), (m * 60, 14, .017), (m * 66, -16, .012), (m * 66, -38, .012)], 0.0170, (0.5, 1, 0.9, 0.7, 0.20), 1.6, None)
    # under a cap the tail stays: it comes out through the opening at the back (leaves()); a hat without one hides it with its tie
    s = tie + V(0, 0.006, -0.012); c = tie + V(0, 0, -0.010); out = leaves(B, c, (0, 0.25, 1), [c, s + V(0, 0.012, -0.036), s + V(0, -0.050, -0.070), s + V(0, -0.140, -0.076), s + V(0, -0.230, -0.046), s + V(0, -0.310, -0.012)], 0.027, 0.075, clear=0.031)
    return h.item("tail", 5600, 0.0034, True, lo=(-0.30, 1.05, -0.42), extra=[ring(c, 0.0220, 0.0100, (0, 0.25, 1), "extra|out")], out=out)
def bun(B):
    """pulled up to a round knot on the crown that is seen from the front"""
    h = Hair(B, 43); h.cap(SOFT, grow(0.006, 0.008), thin(0.05, 0.12)); tie = h.at(180, 72, 0.012); pulled(h, tie, 13, 0.017); up = unit(V(0, 1, -0.22)); c = tie + up * 0.046; x = V(1, 0, 0); z = np.cross(x, up)
    for k, (r, hh, w) in enumerate(((0.040, -0.016, 0.031), (0.043, 0.010, 0.032), (0.022, 0.034, 0.030))):
        h.lock([c + x * r * np.cos(a) + z * r * np.sin(a) + up * (hh + 0.014 * a / 6.28) for a in np.linspace(k * 2.1, k * 2.1 + 5.9, 11)], w, (0.5, 1, 1, 1, 0.4), 1.1)
    h.add(lambda p: ball(p, c, 0.050))
    for m in (1, -1): h.way([(m * 60, 26, .004), (m * 64, 8, .012), (m * 67, -14, .010), (m * 68, -36, .011)], 0.015, (0.4, 1, 0.8, 0.25), 1.6)
    return h.item("bun", 6000, 0.0036, lo=(-0.30, 1.16, -0.30), hi=(0.30, 1.90, 0.30), extra=[ring(tie + up * 0.004, 0.0360, 0.0110, up, "extra|under")])          # under a hat the knot is not there (it is above the hat line, and its tie goes with it)
def puffs(B):
    """parted in the middle, two round puffs behind and over the ears"""
    h = Hair(B, 47); th = grow(0.006, 0.006); h.cap(SOFT, lambda az, el: th(az, el) - 0.0045 * np.exp(-(0.17 * np.cos(el) * np.sin(az) / 0.005) ** 2), thin(0.05, 0.12)); T_ = []
    for m in (1, -1):
        tie = h.at(m * 104, 33, 0.010)
        for az, el in ((6, 41), (18, 39), (32, 35), (46, 26), (58, 10), (70, -8)): h.lock([h.at(m * az, el, -0.006), h.at(m * (az + (104 - az) * 0.25), el + (50 - el) * 0.45 + 4, 0.011), h.at(m * (az + (104 - az) * 0.6), el + (44 - el) * 0.8 + 2, 0.013), tie], 0.0200, (0.65, 1, 1, 0.5), 1.4)
        for az, el in ((8, 62), (60, 80), (172, 64), (176, 36), (176, 8), (176, -22), (172, -50), (156, -62), (138, -54), (122, -38)): h.lock([h.at(m * az, el, -0.005), h.at(m * (az + (104 - az) * 0.45), el + (40 - el) * 0.5, 0.010), tie], 0.0220, (0.65, 1, 0.5), 1.5)
        T_.append((tie, unit(tie - h.H.C)))
    g = np.pi * (3 - np.sqrt(5)); B_ = []
    for tie, o in T_:
        o = unit(o + V(0, 0.35, 0)); c = tie + o * 0.050; B_.append((c, 0.062))
        for i in range(30): e = np.arcsin(1 - 2 * (i + 0.5) / 30); d = V(np.cos(i * g) * np.cos(e), np.sin(e), np.sin(i * g) * np.cos(e)); B_.append((c + d * (0.054 + h.r(0.002)), 0.0235 + h.r(0.0015)))
    def balls(p):
        d = np.full(len(p), FAR, F32)
        for c, r in B_:
            k = np.abs(p - c).max(1) < r + 0.03
            if k.any(): d[k] = smin(d[k], ball(p[k], c, r), 0.009)
        return d
    h.add(balls); return h.item("puffs", 6600, 0.0036, lo=(-0.36, 1.16, -0.30), hi=(0.36, 1.90, 0.30), extra=[ring(tie + o * 0.004, 0.0300, 0.0100, o, "extra|under") for tie, o in T_])          # under a hat the puffs are not there (they are above the hat line, and their ties go with them)
# ---------------------------------------------------------------- a hat on the hair: the finished meshes, cut
def cap_uv(B, p):
    """where a point lies on the picture of strands when it belongs to no lock: the lines run from the crown downwards (as Hair.strand has it for the cap of the hair)"""
    az, _ = polar(np.asarray(p, F32), B.head.C); return np.stack([0.015 + 0.97 * np.abs(az) / np.pi, np.clip(0.95 - 0.9 * (np.asarray(p)[:, 1] - 1.0) / 0.75, 0.02, 0.98)], 1)
HANGS = 0.045          # how far out from a hat's edge a lock may hang free of the head and still be joined to it by the lid
def lid(B, f, bend, A, keys, e, head, over, cols=48):
    """the top of the hair that stays when a hat is worn, where the hair is thicker than a hat's cloth: the cut itself as a surface, from the hat outwards to the hair's own surface, so
    that nobody looks into the hair from above or under a brim. A, keys: the hair's arrays; e: its edges that lie on the cut (pairs of points). Two parts, both on the cut:
    - a collar that begins at those very edges, with the hair's own points (so there is no slit and nothing stands out past the hair), and runs a little way in;
    - rings from the hat (the ring HAT_IN off the skull) out to 2.5 mm inside the hair's surface, as far as the hair goes in one piece (a gap of 4 mm between locks is bridged, and
      the air behind a lock that hangs free: HANGS). They
      lie 0.4 mm lower, under the collar, where the two overlap.
    Without a hat the lid lies inside the hair and is not seen: from every point of it that is not a point of the hair itself, and from the middle of every triangle, no way out
    over the side it faces may be free (seen(); over: all the hair's triangles, as they are drawn without a hat); a triangle that fails is left out (it would bridge the crease
    beside a plait, or a tuft that the shape has and the mesh has lost), and where that is a piece of the collar the edge there is closed over its own middle instead (below).
    It is lit as the hair's own surface beside it is (the shade and tone of the nearest point of the edge), darker towards the hat: the shadow under the hat's edge. Its points move
    with the head at the hat and with the hair at the edge. -> arrays as A, triangles; or None"""
    V_ = A[keys.index("v")]; ids = np.unique(e); az_r, out_r = ring_out(B, V_[ids]); k = out_r > 0.0015
    if k.sum() < 3: return None
    ids, az_r, out_r = ids[k], az_r[k], out_r[k]; on_e = np.isin(e, ids).all(1); e = e[on_e]; P = V_[ids]
    # ---- how far the hair goes on the cut, round the head
    nf = cols * 4; azf = (np.arange(nf) + 0.5) * 360.0 / nf - 180; d = np.arange(0.002, 0.1601, 0.002); val = lambda a, dd: np.asarray(f(cut_at(B, a, dd, bend).reshape(-1, 3).astype(F32))).reshape(np.shape(dd))
    ins = val(azf[:, None], np.broadcast_to(d[None, :], (nf, len(d)))) < 0; kk = np.zeros(nf, int)
    for i in range(nf):
        gap = 0
        for j in range(len(d)):
            if ins[i, j]: kk[i] = j + 1; gap = 0
            elif kk[i] or d[j] > HANGS:          # (before the hair begins there may be air)
                gap += 1
                if gap > 2: break
    lo = np.where(kk > 0, d[np.maximum(kk - 1, 0)], 0.0); hi = lo + 0.002
    for _ in range(8): m = (lo + hi) / 2; q = val(azf, m) < 0; lo = np.where(q & (kk > 0), m, lo); hi = np.where(q, hi, m)
    far = np.minimum.reduce([np.roll(lo, j) for j in (-2, -1, 0, 1, 2)]).reshape(cols, 4)         # no chord between two columns may leave the hair: the least of the neighbourhood
    azc = (np.arange(cols) + 0.5) * 360.0 / cols - 180; far = far.min(1); near = lambda x: np.minimum(x, np.minimum(np.roll(x, 1), np.roll(x, -1)) + 0.004) - 0.0025
    # where the hair ends (its front edge at the temple, a parting) the columns are too wide apart: the last one before the end would be switched off by its neighbour and a hole of a
    # finger's width would stay between the rings and the collar of the front lock. There, columns at every azf
    has = near(far) >= 0.005; ends = has != np.roll(has, -1); ends |= np.roll(ends, 1) | np.roll(ends, -1); k = np.repeat(ends, 4); k = np.roll(k, 2); k &= lo > 0          # (the azf between the columns i and i + 1)
    k4 = k.reshape(cols, 4)[:, 1:3].all(1); far = np.where(k4, lo.reshape(cols, 4).min(1), far); fine = np.concatenate([k4, np.ones(int(k.sum()), bool)])
    azc = np.concatenate([azc, azf[k]]); far = np.concatenate([far, np.minimum.reduce([lo, np.roll(lo, 1), np.roll(lo, -1)])[k]]); o_ = np.argsort(azc, kind="stable"); azc, far, fine = azc[o_], far[o_], fine[o_]; cols = len(azc); lf = near(far)
    # The rings always begin at the hat. Between it and the hair there may be air: a lock that hangs free of the head at the temple (up to HANGS out). Without a hat that lock hides the air;
    # a hat takes the lock's upper end away, and skin was seen there in shards between the locks. What of the bridge would be seen without a hat is left out below, as everywhere
    on = lf >= 0.005; lf = np.where(on, lf, 0.0)
    up = lambda a, o: (lambda n: n / np.linalg.norm(n, axis=-1, keepdims=True) * np.sign(n[..., 1:2]))(np.cross(cut_at(B, a, o + 0.0005, bend) - cut_at(B, a, o - 0.0005, bend), cut_at(B, a + 0.3, o, bend) - cut_at(B, a - 0.3, o, bend)))
    shadow = lambda o: 0.52 + 0.48 * step(0.0, 0.018, o); w_ = A[keys.index("w")]; hd = np.zeros(w_.shape[1]); hd[head] = 1.0
    out = {k_: [] for k_ in keys}; T = []; n = 0
    def add(v, nn, w, ao, op, tn):
        nonlocal n; out["v"].append(v); out["n"].append(nn); out["w"].append(w); out["ao"].append(ao); out["open"].append(op); out["tone"].append(tn); n += len(v)
        if "uv" in out: out["uv"].append(cap_uv(B, v))
        return n - len(v)
    G = lambda k_: A[keys.index(k_)][ids]
    # ---- the collar: the edge's own points, and one point further in for each
    x_ = np.where(lf > 0, lf, 1.0); x_ = np.minimum(np.where(fine, np.minimum(np.roll(x_, 1), np.roll(x_, -1)), 1.0), lf)          # (between narrow columns a piece of the collar spans several: it goes in as far as the least of them)
    tg = np.interp(az_r, np.concatenate([azc - 360, azc, azc + 360]), np.tile(x_, 3)); tg = np.minimum(np.maximum(tg - 0.0015, 0.0), out_r)
    deep = (out_r - tg > 0.006) & (out_r > np.interp(az_r, np.concatenate([azf - 360, azf, azf + 360]), np.tile(np.maximum.reduce([np.roll(lo, j) for j in (-1, 0, 1)]), 3)) + 0.004)          # a lock that stands by itself, beyond a gap: its collar goes 6 mm in, towards its own inside (the thickest of the neighbourhood: at a steep front edge a value between two samples is too small, and its points are no such lock)
    inn = cut_at(B, az_r, tg, bend)
    front = []
    # beyond the last column of the rings (the front edge of the hair) the way straight in runs along the edge itself and closes nothing: there the collar goes round the head, over to that column
    if on.any():
        w180 = lambda x: (x + 180) % 360 - 180; c_ = np.where(on)[0]; gap_ = w180(azc[c_][None] - az_r[:, None]); q = c_[np.argmin(np.abs(gap_), axis=1)]; g_ = w180(azc[q] - az_r)
        r_ = np.searchsorted(azc, az_r) % cols; side = ~(on[r_] & on[(r_ - 1) % cols]) & (np.abs(g_) < 9.0); o2 = np.maximum(np.minimum(out_r, lf[q]) - 0.0015, 0.0)
        inn[side] = cut_at(B, azc[q][side] + np.sign(g_[side]) * 0.5, o2[side], bend); tg = np.where(side, o2, tg); deep &= ~side
        for c0 in np.unique(q[side]): m = np.where(side & (q == c0))[0]; front.append((int(m[np.argmin(out_r[m])]), int(c0)))          # the innermost point of each such edge: its corner at the ring is closed below
    if deep.any():
        g = gradient(f, P[deep].astype(F32), 0.0012)[0].astype(np.float64); nu = up(az_r[deep], out_r[deep]); g = g - nu * (g * nu).sum(1)[:, None]; g /= np.maximum(np.linalg.norm(g, axis=1), 1e-9)[:, None]
        a2, o2 = ring_out(B, P[deep] - g * 0.006); inn[deep] = cut_at(B, a2, np.maximum(o2, 0.0), bend); tg = tg.copy(); tg[deep] = np.maximum(o2, 0.0)
    short = np.zeros(len(ids), bool)
    for far_in in (0.004, 0.002, 0.0):                                                  # a point of the collar that would lie outside the hair, or whose way there from the edge leaves the hair (a thin strand; the crease beside a plait that lies on the hair): nearer to the edge, towards the inside
        k = np.asarray(f(inn.astype(F32))) > -0.0003
        for tau in (0.25, 0.5, 0.75): k |= np.asarray(f((P + (inn - P) * tau).astype(F32))) > 0.0001
        short |= k
        if not k.any(): break
        g = gradient(f, P[k].astype(F32), 0.0012)[0].astype(np.float64); nu = up(az_r[k], out_r[k]); g = g - nu * (g * nu).sum(1)[:, None]; g /= np.maximum(np.linalg.norm(g, axis=1), 1e-9)[:, None]
        a2, o2 = ring_out(B, P[k] - g * far_in); inn[k] = cut_at(B, a2, np.maximum(o2, 0.0), bend) if far_in else P[k]; tg = tg.copy(); tg[k] = np.maximum(o2, 0.0)
    nr = G("n") + up(az_r, out_r); nr /= np.maximum(np.linalg.norm(nr, axis=1), 1e-9)[:, None]
    b0 = add(P, nr, G("w"), G("ao"), G("open"), G("tone")); b1 = add(inn, up(az_r, tg), G("w"), G("ao"), G("open"), G("tone") * shadow(tg)); loc = np.full(len(V_), -1); loc[ids] = np.arange(len(ids))
    def unseen(T_, more=False):
        """the triangles T_ of the lid that cannot be seen on hair without a hat, each turned the way its points face"""
        if not len(T_): return np.zeros((0, 3), np.int64)
        v = np.concatenate(out["v"]); nn = np.concatenate(out["n"]); t = np.array(T_, np.int64); fn = np.cross(v[t[:, 1]] - v[t[:, 0]], v[t[:, 2]] - v[t[:, 0]]); t = t[np.linalg.norm(fn, axis=1) > 1e-12]
        if not len(t): return t
        fn = np.cross(v[t[:, 1]] - v[t[:, 0]], v[t[:, 2]] - v[t[:, 0]]); bad = np.einsum("ij,ij->i", fn, nn[t].sum(1)) < 0; t[bad] = t[bad][:, ::-1]
        inner = np.unique(t[t >= len(P)]); ok = np.ones(len(v), bool); ok[inner] = ~seen(v[inner], nn[inner], *over, head=B.head.skull, more=more); t = t[ok[t].all(1)]
        return t[~seen(v[t].mean(1), np.cross(v[t[:, 1]] - v[t[:, 0]], v[t[:, 2]] - v[t[:, 0]]), *over, head=B.head.skull, more=more)] if len(t) else t          # (a triangle is seen from the side it faces itself)
    E = loc[e].tolist(); tc = unseen([x for i, j in E for x in ((b0 + i, b0 + j, b1 + j), (b0 + i, b1 + j, b1 + i))]); kept = {tuple(sorted(x)) for x in tc.tolist()}
    for i, j in E:          # an edge whose piece of collar is not whole (seen, or no piece at all: the collar is short there)
        if not {tuple(sorted((b0 + i, b0 + j, b1 + j))), tuple(sorted((b0 + i, b1 + j, b1 + i)))} <= kept: short[i] = short[j] = True
    # ---- what stands on the hair on a stem of its own (a plait that lies on the hair, a lock): there the way straight in from the edge leaves the hair and the collar is short
    # (above), or the collar would be seen on hair without a hat and is left out. Between such a stretch of edge and the collar on both sides of it the cut would stay open (a
    # pocket: under a hat, skin is seen through it). It is closed:
    # - a stretch between two points whose collar is whole: the pocket itself, the many-sided figure of the collar's inner ends from the one point to the other (ears());
    # - any other stretch (a loose end): a fan from the edge to the middle of the stretch.
    # Nothing of it may leave the hair (the shape), and what would be seen on hair without a hat is left out, as everywhere
    T = []
    if short.any():
        nb = {}; inside = lambda q: float(np.asarray(f(np.atleast_2d(q).astype(F32)))[0]); within = lambda *q: all(inside(x) < 0.0001 for x in q)
        for i, j in E: nb.setdefault(i, []).append(j); nb.setdefault(j, []).append(i)
        def stretches(k):
            todo = set(np.where(k)[0].tolist())
            while todo:
                comp = []; stack = [min(todo)]; todo.discard(stack[0])
                while stack:
                    i = stack.pop(); comp.append(i)
                    for j in sorted(nb.get(i, [])):
                        if j in todo: todo.discard(j); stack.append(j)
                cs = set(comp); yield sorted(comp), cs, sorted({j for i in comp for j in nb.get(i, []) if j not in cs})
        done = np.zeros(len(ids), bool)
        for comp, cs, ends in stretches(short | deep):          # (a corner whose collar goes its own way in belongs to the pocket of the short stretch beside it)
            if len(ends) != 2 or not short[comp].any() or any(len(nb[i]) != 2 for i in comp): continue
            path = [ends[0]] + [j for j in nb[ends[0]] if j in cs][:1]
            while len(path) > 1 and path[-1] in cs and len(path) <= len(comp) + 1: path.append([j for j in nb[path[-1]] if j != path[-2]][0])
            if len(path) != len(comp) + 2 or path[-1] != ends[1]: continue
            q = inn[path]; pt = [b1 + i if i in ends or np.abs(inn[i] - P[i]).max() > 1e-9 else b0 + i for i in path]          # (a point with no collar at all: the hair's own point)
            T += [(pt[a_], pt[b_], pt[c_]) for a_, b_, c_ in ears(q[:, [0, 2]]) if within((q[a_] + q[b_] + q[c_]) / 3, (q[a_] + q[b_]) / 2, (q[b_] + q[c_]) / 2, (q[c_] + q[a_]) / 2)]; done[comp] = True
        for comp, cs, ends in stretches(short & ~done):
            if len(comp) < 2: continue
            allp = comp + ends; a_ = np.radians(az_r[allp]); azm = float(np.degrees(np.arctan2(np.sin(a_).mean(), np.cos(a_).mean()))); om = float(out_r[allp].mean()); c = cut_at(B, azm, om, bend)
            if inside(c) > -0.001: continue
            okv = {i: within(*(P[i] + (c - P[i]) * tau for tau in (0.25, 0.5, 0.75))) for i in allp}
            ci = add(c[None], up(azm, om)[None], G("w")[comp].mean(0)[None], G("ao")[comp].mean(keepdims=True), G("open")[comp].mean(keepdims=True), G("tone")[comp].mean(keepdims=True) * shadow(om))
            T += [(b0 + i, b0 + j, ci) for i, j in E if (i in cs or j in cs) and okv.get(i) and okv.get(j)]
            if len(ends) == 2 and okv[ends[0]] and okv[ends[1]] and inside((P[ends[0]] + P[ends[1]]) / 2) < 0.0001: l, r = ends; T += [(b0 + l, ci, b0 + r), (b0 + l, b0 + r, b1 + r), (b0 + l, b1 + r, b1 + l)]
    for i, c0 in front:          # the corner between the innermost point of a front edge, the ring and the last column
        a_ = np.array([az_r[i], azc[c0] + np.sign((azc[c0] - az_r[i] + 180) % 360 - 180) * 0.5]); c = cut_at(B, a_, np.zeros(2), bend)
        if np.asarray(f(np.concatenate([c, (c + P[i]) / 2, c.mean(0)[None]]).astype(F32))).max() > -0.0003: continue
        z = np.zeros(2, int) + i; b = add(c, up(a_, np.zeros(2)), np.tile(hd, (2, 1)), G("ao")[z], G("open")[z], G("tone")[z] * shadow(0.0)); T += [(b0 + i, b, b + 1), (b0 + i, b + 1, b1 + i)]
    # ---- the rings
    if on.sum() >= 2:
        R = np.stack([0 * lf, np.minimum(0.010, lf / 3), lf * 0.62, lf], 1); pts = cut_at(B, azc[:, None], R, bend) - np.array([0, 0.0004, 0]); near_ = np.argmin(((pts[:, 3][:, None, :] - P[None]) ** 2).sum(-1), axis=1)
        b = add(pts.reshape(-1, 3), up(azc[:, None], R).reshape(-1, 3), np.stack([np.tile(hd, (cols, 1)), np.tile(hd, (cols, 1)), G("w")[near_], G("w")[near_]], 1).reshape(cols * 4, -1), np.repeat(G("ao")[near_], 4), np.repeat(G("open")[near_], 4), (G("tone")[near_][:, None] * shadow(R)).ravel())
        for i in range(cols):
            j = (i + 1) % cols
            if not (on[i] or on[j]): continue
            q = [x for r in range(3) for x in ((b + i * 4 + r, b + j * 4 + r, b + j * 4 + r + 1), (b + i * 4 + r, b + j * 4 + r + 1, b + i * 4 + r + 1))]
            if not (on[i] and on[j]): m = pts.reshape(-1, 3)[np.array(q) - b]; q = [x for x, k in zip(q, (np.asarray(f(np.stack([m.mean(1), (m[:, 0] + m[:, 1]) / 2, (m[:, 1] + m[:, 2]) / 2, (m[:, 2] + m[:, 0]) / 2], 1).reshape(-1, 3).astype(F32))).reshape(-1, 4) < 0.0001).all(1)) if k]          # beside a column without rings (the front edge of the hair) they run together to a point on the hat's ring, as the collar does there (tg): else a wedge between the two stays open, and skin is seen in it
            T += q
    # ---- the sides of a lock that hangs free: the rings may not rise that fast from one column to the next (near), and beside the lock, between them and its own edge, the cut would
    # stay open. From every outermost edge whose collar ends short of the rings: a strip straight in to the hat, a little lower than the rings
    ej = np.array(E, np.int64); a0 = az_r[ej[:, 0]]; da = (az_r[ej[:, 1]] - a0 + 180) % 360 - 180; am = a0 + da / 2; om = out_r[ej].mean(1); rel = lambda x: (x[:, None] - a0[None] + 180) % 360 - 180
    u = rel(am) / np.where(np.abs(da) > 1e-6, da, 1e-6)[None]; o_at = np.where((u >= 0) & (u <= 1), out_r[ej[:, 0]][None] + u * (out_r[ej[:, 1]] - out_r[ej[:, 0]])[None], 0.0); reach = np.interp((am + 180) % 360 - 180, np.concatenate([azc - 360, azc, azc + 360]), np.tile(np.where(on, lf, 0.0), 3))
    free_ = (np.abs(da) > 0.15) & (np.abs(da) < 20) & (om >= o_at.max(1) - 0.0005) & (om > reach + 0.003) & (tg[ej].mean(1) > reach + 0.0015) & (om < HANGS + 0.03)
    for i, j in ej[free_].tolist():
        z = np.array([i, j]); R_ = out_r[z][:, None] * np.array([[0.5, 0.0]]); a_ = az_r[z][:, None]; w2 = np.stack([G("w")[z], np.tile(hd, (2, 1))], 1).reshape(4, -1); r2 = np.repeat(z, 2)
        b = add((cut_at(B, a_, R_, bend) - np.array([0, 0.0008, 0])).reshape(-1, 3), up(a_, R_).reshape(-1, 3), w2, G("ao")[r2], G("open")[r2], G("tone")[r2] * shadow(R_).ravel()); T += [(b0 + i, b0 + j, b + 2), (b0 + i, b + 2, b), (b, b + 2, b + 3), (b, b + 3, b + 1)]
    kept = [tc, unseen(T, True)]; whole = {tuple(sorted(x)) for x in kept[1].tolist()}; lost = [x for x in T if tuple(sorted(x)) not in whole]
    for _ in range(2):          # a piece that would be seen on hair without a hat (over a crease between two locks) is left out, but only the part of it that would: it is cut in four, twice (not one under 4 mm)
        a_ = {k_: np.concatenate(x) for k_, x in out.items()}; l = np.array(lost, np.int64).reshape(-1, 3); q = a_["v"][l]; l = l[np.linalg.norm(q - q[:, [1, 2, 0]], axis=2).max(1) > 0.004]
        if not len(l): break
        mid = lambda x: np.concatenate([(x[l[:, i]] + x[l[:, j]]) / 2 for i, j in ((0, 1), (1, 2), (2, 0))]); nn = mid(a_["n"]); m = len(l)
        b = add(mid(a_["v"]), nn / np.maximum(np.linalg.norm(nn, axis=1), 1e-9)[:, None], mid(a_["w"]), mid(a_["ao"]), mid(a_["open"]), mid(a_["tone"])); i = np.arange(m); p0, p1, p2 = b + i, b + m + i, b + 2 * m + i
        new = np.concatenate([np.stack(x, 1) for x in ((l[:, 0], p0, p2), (p0, l[:, 1], p1), (p2, p1, l[:, 2]), (p0, p1, p2))]); kept.append(unseen(new, True)); whole = {tuple(sorted(x)) for x in kept[-1].tolist()}; lost = [x for x in new.tolist() if tuple(sorted(x)) not in whole]
    t = np.concatenate(kept); out = {k_: np.concatenate(x) for k_, x in out.items()}
    if not len(t): return None
    # ---- fewer triangles: the hair's edge has a point every 2 to 3 mm, the inner side of the collar does not need as many. Two neighbours there that are closer than 3 mm become one (the
    # one further in, so that the collar reaches the rings as before), where the pieces that change lie as they did, still cannot be seen on hair without a hat, and leave nothing
    # uncovered that they covered (seen from above, the lid lies flat enough for that)
    v = out["v"]; way = lambda x: np.cross(v[x[:, 1]] - v[x[:, 0]], v[x[:, 2]] - v[x[:, 0]]); whole = lambda x: (x[:, 0] != x[:, 1]) & (x[:, 1] != x[:, 2]) & (x[:, 2] != x[:, 0]); no = set(); beside = {}
    t = t[np.linalg.norm(way(t), axis=1) > 1e-10]          # (a piece without area draws nothing, and has no side it faces)
    for i, j in E: beside.setdefault(i, {i}).add(j); beside.setdefault(j, {j}).add(i)
    def bare(x, t_):
        """which of the triangles x are not covered by the triangles t_ (ten points of each)"""
        x2 = lambda a, b: a[..., 0] * b[..., 1] - a[..., 1] * b[..., 0]; c = v[t_][:, :, [0, 2]]; s_ = x2(c[:, 1] - c[:, 0], c[:, 2] - c[:, 0]); c, s_ = c[np.abs(s_) > 1e-10], np.sign(s_[np.abs(s_) > 1e-10]); r = np.zeros(len(x), bool)
        for m_ in ((1, 1, 1), (1, 1, 0), (0, 1, 1), (1, 0, 1), (6, 1, 1), (1, 6, 1), (1, 1, 6), (20, 1, 1), (1, 20, 1), (1, 1, 20)):
            q = np.einsum("j,ijk->ik", np.array(m_) / sum(m_), v[x][:, :, [0, 2]]); d = [x2((c[:, (k + 1) % 3] - c[:, k])[None], q[:, None] - c[None, :, k]) * s_ / np.linalg.norm(c[:, (k + 1) % 3] - c[:, k], axis=1) for k in range(3)]; r |= ~(np.minimum.reduce(d) > -0.0001).any(1)
        return r
    for _ in range(4):
        gap = np.linalg.norm(v[b1 + ej[:, 0]] - v[b1 + ej[:, 1]], axis=1); live = np.isin(b1 + np.arange(len(ids)), t); busy = set(); to = np.arange(len(v))
        for q in np.argsort(gap, kind="stable"):
            i, j = sorted(ej[q].tolist(), key=lambda x: (tg[x], x))
            if gap[q] > 0.003 or not (live[i] and live[j]) or (i, j) in no or {i, j} & busy: continue
            to[b1 + j] = b1 + i; no.add((i, j)); busy |= beside[i] | beside[j]
        if not busy: break
        new = to[t]; ch = (new != t).any(1); k = ch & whole(new); x0, x1 = way(t[k]), way(new[k]); l1 = np.linalg.norm(x1, axis=1); bad = np.zeros(len(t), bool); bad[ch] = bare(t[ch], new[whole(new)])
        bad[k] |= (np.einsum("ij,ij->i", x0, x1) < 0.8 * np.linalg.norm(x0, axis=1) * l1) | (l1 < 1e-9); bad[k] |= seen(v[new[k]].mean(1), x1, *over, head=B.head.skull, more=True)
        back = np.unique(t[bad]); to[back] = back; t = to[t]; t = t[whole(t)]
    used = np.unique(t); m = np.full(len(out["v"]), -1); m[used] = np.arange(len(used)); return {k_: x[used] for k_, x in out.items()}, m[t]
def ears(q):
    """the triangles (places in q) of the flat many-sided figure q (n, 2), by cutting off one ear after the other. A figure that crosses itself, or has points twice, gives what it
    can: a corner that is no ear and cannot become one is dropped"""
    q = np.asarray(q, np.float64); n = len(q); idx = list(range(n)); out = []; area = lambda a, b, c: (q[b, 0] - q[a, 0]) * (q[c, 1] - q[a, 1]) - (q[b, 1] - q[a, 1]) * (q[c, 0] - q[a, 0])
    s = 1.0 if sum(q[i, 0] * q[(i + 1) % n, 1] - q[(i + 1) % n, 0] * q[i, 1] for i in range(n)) >= 0 else -1.0
    while len(idx) >= 3:
        for k in range(len(idx)):
            a, b, c = idx[k - 1], idx[k], idx[(k + 1) % len(idx)]
            if area(a, b, c) * s > 1e-12 and not any(min(area(a, b, p) * s, area(b, c, p) * s, area(c, a, p) * s) > 1e-12 for p in idx if p not in (a, b, c)): out.append((a, b, c)); del idx[k]; break
        else: del idx[min(range(len(idx)), key=lambda k: abs(area(idx[k - 1], idx[k], idx[(k + 1) % len(idx)])))]
    return out


def covered(o, u, A, B, C, far=0.25):
    """does the way from each point o along u meet a triangle A B C"""
    e1, e2 = B - A, C - A; hit = np.zeros(len(o), bool)
    for i in range(len(o)):
        h = np.cross(u[i], e2); a = (e1 * h).sum(1); f = 1 / np.where(np.abs(a) > 1e-12, a, 1e9); q_ = o[i] - A; v = f * (q_ * h).sum(1); q = np.cross(q_, e1); w = f * (q @ u[i]); t = f * (e2 * q).sum(1); hit[i] = ((v >= -1e-4) & (w >= -1e-4) & (v + w <= 1 + 1e-4) & (t > -0.0005) & (t < far)).any()
    return hit
def seen(o, n, A, B, C, head=None, more=False):
    """are points o of a surface that faces along n seen from outside: is one of 13 ways out over the side it faces (straight, six at 40 degrees from that, six at 75) free of the
    triangles A B C (and of the head: a function of points, < 0 inside); more: of 43 ways"""
    o = np.asarray(o, np.float64); n = np.asarray(n, np.float64); n = n / np.maximum(np.linalg.norm(n, axis=1), 1e-12)[:, None]; free = np.zeros(len(o), bool); s = np.arange(0.004, 0.6, 0.008)
    t1 = np.cross(n, np.where(np.abs(n[:, 1:2]) < 0.9, [[0.0, 1.0, 0.0]], [[1.0, 0.0, 0.0]])); t1 /= np.maximum(np.linalg.norm(t1, axis=1), 1e-12)[:, None]; t2 = np.cross(n, t1)          # (a piece without area faces no way: it is seen from none, and its caller drops it)
    for th, phis in ((0.0, (0.0,)), (40.0, np.arange(0, 360, 60.0)), (75.0, np.arange(30, 390, 60.0))) + (((20.0, np.arange(30, 390, 60.0)), (58.0, np.arange(0, 360, 30.0)), (84.0, np.arange(0, 360, 30.0))) if more else ()):
        for ph in phis:
            d = np.cos(np.radians(th)) * n + np.sin(np.radians(th)) * (np.cos(np.radians(ph)) * t1 + np.sin(np.radians(ph)) * t2); hit = covered(o, d, A, B, C, 1.0)
            if head is not None: hit |= (np.asarray(head((o[:, None] + d[:, None] * s[None, :, None]).reshape(-1, 3).astype(F32))).reshape(len(o), -1) < -0.001).any(1)
            free |= ~hit
    return free
KEYS = ("v", "n", "w", "ao", "open", "tone", "uv")
def split(B, D, head):
    """the hair of a finished figure (D: what make.py wrote and post.py has given its weights and its sway; head: the head's joint), cut for hats: see the top of this file.
    It is done last so that hair without a hat stays what it was: the shade, the tone, the weights, the sway and the picture of strands are those of the hair in one piece."""
    subs = []
    for s in D["subs"]:
        name = s["item"][5:]
        if not s["item"].startswith("hair:") or "/" in name or s["slot"] != "hair" or s["kind"] != "hair": subs.append(s); continue
        hat = globals()[name](B).hat; keys = [k for k in KEYS if s.get(k) is not None]; A = [np.asarray(s[k], np.float64) for k in keys]; t = np.asarray(s["t"], np.int64); n0 = len(A[0])
        W = keys.index("w")
        if hat["out"]: A, t, so = slice_(A, t, hat["out"], A[W])          # a tail swings: its cut goes through the hair's own points where they move differently (slice_)
        else: so = np.full(n0, -1.0)
        n1 = len(A[0]); A, t, su = slice_(A + [so], t, under(B, hat["bend"]), A[W] if hat["out"] and hat["whole"] else None, so >= 0); so = A.pop(); over = su[t].mean(1) > 0; cls = np.where((so[t].mean(1) > 0) & (over | hat["whole"]), 2, np.where(over, 1, 0))          # (in a tail that is out as a whole the hat line cuts nothing that is seen: no new point between its points either)
        cut = np.arange(len(A[0])) >= n1          # the points that the hat's cut has made: an edge between two of them lies on the cut
        swings = lambda w: 1.0 - w[:, head] > 1e-6; R = (cls == 0) & swings(A[W])[t].any(1) if hat["out"] and hat["whole"] else np.zeros(len(t), bool)          # what stays and sways with a tail that a hat hides as a whole (see the top of this file)
        def part(item, A_, t_):
            used = np.unique(t_); m = np.full(len(A_[0]), -1); m[used] = np.arange(len(used)); x = dict(s); x["item"] = item; x["t"] = m[t_].astype(np.int32)
            for k, a in zip(keys, A_): x[k] = a[used].astype(F32)
            return x
        rest = t[cls == 0]; e = np.concatenate([rest[:, [0, 1]], rest[:, [1, 2]], rest[:, [2, 0]]]); e = e[cut[e].all(1)]
        L = lid(B, hat["f"], hat["bend"], A, keys, e, head, [A[0][t[:, k]] for k in range(3)]) if len(e) and (cls != 0).any() else None
        LA, lt = ([L[0][k] for k in keys], L[1]) if L is not None else ([a[:0] for a in A], np.zeros((0, 3), np.int64)); lr = swings(LA[W])[lt].any(1) if R.any() else np.zeros(len(lt), bool)          # the lid's piece over that hair goes where the hair goes
        both = [np.concatenate([a, b]) for a, b in zip(A, LA)]; sway = np.concatenate([t[R], lt[lr] + len(A[0])])
        for item, A_, t_ in ((s["item"], A, t[(cls == 0) & ~R]), (s["item"] + "/under", A, t[cls == 1]), (s["item"] + "/out", both, np.concatenate([t[cls == 2], sway])), (s["item"], LA, lt[~lr])):
            if len(t_): subs.append(part(item, A_, t_))
        if len(sway):
            calm = list(both); calm[W] = np.zeros_like(both[W]); calm[W][:, head] = 1.0
            for h, hides_ in D["items"].items():
                if h.startswith("hat:") and HAT_OUT[0] in hides_: subs.append(part(h + "/" + HAT_NAPE, calm, sway))
                if h.startswith("hair:") and h != s["item"] and "hat/" + HAT_NAPE not in hides_: hides_.append("hat/" + HAT_NAPE)
    D["subs"] = subs

ALL_HAIR = ("crop", "messy", "part", "sweep", "buzz", "curls", "pixie", "bob", "long", "tail", "bun", "puffs", "braid", "waves", "afro")

from hair2 import braid, waves, afro          # the newer styles live in hair2.py (this module is complete above it)

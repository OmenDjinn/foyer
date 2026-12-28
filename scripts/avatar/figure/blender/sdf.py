# Small modelling kit: shapes as distance functions over numpy points, and a mesh taken from them (surface nets).
# Own formulas; no imported shapes. Axes of the figure: x = its left, y = up, z = to the front. Metres.
import os, ctypes
import numpy as np

F32 = np.float32
FAR = 1.0
SIDES = (("left", 1), ("right", -1))
def V(*a): return np.array(a, F32)
def unit(v):
    v = np.asarray(v, F32); return v / max(float(np.linalg.norm(v)), 1e-9)
def norm(q): return np.sqrt(np.einsum("ij,ij->i", q, q))

def smin(a, b, k):
    if k <= 0: return np.minimum(a, b)
    h = np.clip(0.5 + 0.5 * (b - a) / k, 0, 1)
    return b + (a - b) * h - k * h * (1 - h)
def smax(a, b, k): return -smin(-a, -b, k)
def step(a, b, x):
    t = np.clip((x - a) / (b - a), 0, 1); return t * t * (3 - 2 * t)
def mix(a, b, k): return a + (b - a) * k
def bump(x, c, w):
    """1 at c, 0 at c +- w, smooth"""
    t = np.clip(1 - np.abs(x - c) / w, 0, 1); return t * t * (3 - 2 * t)

def rot(axis, deg):
    c, s = np.cos(np.radians(deg)), np.sin(np.radians(deg))
    m = {"x": [[1, 0, 0], [0, c, -s], [0, s, c]], "y": [[c, 0, s], [0, 1, 0], [-s, 0, c]], "z": [[c, -s, 0], [s, c, 0], [0, 0, 1]]}[axis]
    return np.array(m, F32)

def mirror(p):
    q = p.copy(); q[:, 0] = np.abs(q[:, 0]); return q
def ball(p, c, r): return norm(p - np.asarray(c, F32)) - r
def ell(p, c, r, R=None):
    q = p - np.asarray(c, F32)
    if R is not None: q = q @ R                      # R: local -> world
    r = np.asarray(r, F32)
    a = norm(q / r); b = norm(q / (r * r))
    return a * (a - 1) / np.maximum(b, 1e-6)
def cone(p, a, b, ra, rb):
    a, b = np.asarray(a, F32), np.asarray(b, F32)
    pa, ba = p - a, b - a
    h = np.clip(pa @ ba / max(float(ba @ ba), 1e-12), 0, 1)
    return norm(pa - h[:, None] * ba) - (ra + (rb - ra) * h)
def box(p, c, half, r, R=None):
    q = p - np.asarray(c, F32)
    if R is not None: q = q @ R
    d = np.abs(q) - (np.asarray(half, F32) - r)
    return norm(np.maximum(d, 0)) + np.minimum(d.max(axis=1), 0) - r
def plane(p, c, n): return (p - np.asarray(c, F32)) @ unit(n)      # negative behind the plane
def torus(p, c, R0, r, axis=(0, 1, 0), sq=1.0):
    q = p - np.asarray(c, F32); ax = unit(axis)
    h = q @ ax; e = norm(q - h[:, None] * ax) - R0
    return np.sqrt(e * e + (h * sq) ** 2) - r

def spline(pts, n):
    """points on a smooth curve through pts, n per span (Catmull-Rom)"""
    P = np.asarray(pts, F32); P = np.vstack([2 * P[0] - P[1], P, 2 * P[-1] - P[-2]])
    out = []
    for i in range(1, len(P) - 2):
        for k in range(n):
            t = k / n
            out.append(0.5 * ((2 * P[i]) + (-P[i - 1] + P[i + 1]) * t + (2 * P[i - 1] - 5 * P[i] + 4 * P[i + 1] - P[i + 2]) * t * t + (-P[i - 1] + 3 * P[i] - 3 * P[i + 1] + P[i + 2]) * t ** 3))
    out.append(P[-2]); return np.array(out, F32)

def near(p, lo, hi, m):
    return np.all((p > np.asarray(lo, F32) - m) & (p < np.asarray(hi, F32) + m), axis=1)

_L = ctypes.CDLL(os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "fast", "libfigfast.so"))
_P = lambda a: a.ctypes.data_as(ctypes.c_void_p)
def _pack(curves):
    """polylines with one number per point -> (offsets, segments, boxes)"""
    off = np.cumsum([0] + [len(c) - 1 for c in curves]).astype(np.uint32)
    seg = np.concatenate([np.concatenate([c[:-1], c[1:]], 1) for c in curves]).astype(F32)
    return off, np.ascontiguousarray(seg)
def tube(p, pts, rad, n=5, far=0.06):
    """a tube along a curve, radius per point; never more than `far`"""
    c = spline(np.column_stack([np.asarray(pts, F32), np.asarray(rad, F32)]), n).astype(F32); off, seg = _pack([c])
    bx = np.concatenate([(c[:, :3] - c[:, 3:]).min(0), (c[:, :3] + c[:, 3:]).max(0)]).astype(F32)
    out = np.full(len(p), far, F32); q = np.ascontiguousarray(p, F32); _L.tubes(ctypes.c_size_t(len(q)), _P(q), _P(out), ctypes.c_size_t(1), _P(off), _P(seg), _P(bx)); return out

class Strands:
    """many flattened locks of hair: tubes, thinner by `flat` along the direction away from `up` (the middle of the head), with grooves
    along them: ridge = (how many, how deep). locks: (points, radii, flat, ridge)"""
    def __init__(s, locks, up, n=4):
        cs = [spline(np.column_stack([np.asarray(p, F32), np.asarray(r, F32)]), n).astype(F32) for p, r, _, _ in locks]; s.n = len(cs)
        s.off, s.seg = _pack(cs); s.bx = np.concatenate([np.concatenate([c[:, :3].min(0) - c[:, 3].max(), c[:, :3].max(0) + c[:, 3].max()]) for c in cs]).astype(F32)
        s.pr = np.array([[f, *(g or (0, 0)), c[:, 3].max()] for (_, _, f, g), c in zip(locks, cs)], F32); s.up = np.ascontiguousarray(up, F32)
    def __call__(s, p, d, k):
        out = np.ascontiguousarray(d, F32).copy(); q = np.ascontiguousarray(p, F32)
        _L.strands(ctypes.c_size_t(len(q)), _P(q), _P(out), ctypes.c_size_t(s.n), _P(s.off), _P(s.seg), _P(s.bx), _P(s.pr), _P(s.up), ctypes.c_float(k)); return out

def curve(x, xs, ys):
    """smooth interpolation of a table (monotone cubic), constant outside"""
    xs, ys = np.asarray(xs, float), np.asarray(ys, float)
    h = np.diff(xs); d = np.diff(ys) / h; m = np.zeros(len(xs))
    m[0], m[-1] = d[0], d[-1]
    for i in range(1, len(xs) - 1): m[i] = 0 if d[i - 1] * d[i] <= 0 else 2 / (1 / d[i - 1] + 1 / d[i])
    x = np.clip(x, xs[0], xs[-1]); i = np.clip(np.searchsorted(xs, x, side="right") - 1, 0, len(xs) - 2)
    t = (x - xs[i]) / h[i]; t2, t3 = t * t, t * t * t
    return ((2 * t3 - 3 * t2 + 1) * ys[i] + (t3 - 2 * t2 + t) * h[i] * m[i] + (-2 * t3 + 3 * t2) * ys[i + 1] + (t3 - t2) * h[i] * m[i + 1]).astype(F32)

class Loft:
    """a body of rounded sections along y: half width, depth to the front and to the back, how square (front, back), middle in z"""
    def __init__(s, y, rx, zf, zb, n=2.3, cz=0.0, nb=None):
        L = lambda v: list(v) if np.ndim(v) else [v] * len(y)
        s.y = list(y); s.rx = L(rx); s.zf = L(zf); s.zb = L(zb); s.n = L(n); s.nb = L(nb) if nb is not None else s.n; s.cz = L(cz)
        g = np.arange(s.y[0], s.y[-1] + 0.001, 0.001); s.y0 = s.y[0]; s.tab = np.stack([curve(g, s.y, v) for v in (s.rx, s.zf, s.zb, s.n, s.nb, s.cz)]).astype(F32)
    def grown(s, drx, dzf=None, dzb=None):
        dzf = drx if dzf is None else dzf; dzb = drx if dzb is None else dzb
        return Loft(s.y, list(np.array(s.rx) + drx), list(np.array(s.zf) + dzf), list(np.array(s.zb) + dzb), s.n, s.cz, s.nb)
    def __call__(s, p, grow=0.0, y0=None, y1=None, k=0.02):
        y = p[:, 1]
        t = np.clip((y - s.y0) * 1000, 0, s.tab.shape[1] - 1.001); i = t.astype(np.int32); t = t - i; u = s.tab
        rx, zf, zb, nf, nb, cz = (u[c, i] + (u[c, i + 1] - u[c, i]) * t for c in range(6))
        rx = rx + grow; z = p[:, 2] - cz; f = z > 0
        n = np.where(f, nf, nb); rz = np.where(f, zf, zb) + grow
        a = np.abs(p[:, 0]) / rx; b = np.abs(z) / rz
        m = np.maximum(a, b) + 1e-9
        q = m * ((a / m) ** n + (b / m) ** n) ** (1 / n)
        # distance along the ray from the axis
        l = np.sqrt(p[:, 0] ** 2 + z ** 2) + 1e-9
        d = (q - 1) * l / np.maximum(q, 1e-6)
        if y0 is not None: d = smax(d, y0 - y, k)
        if y1 is not None: d = smax(d, y - y1, k)
        return d

def gradient(f, p, e=0.0006):
    g = np.empty_like(p)
    for k in range(3):
        o = np.zeros(3, F32); o[k] = e
        g[:, k] = f(p + o) - f(p - o)
    l = norm(g); return g / np.maximum(l, 1e-9)[:, None], l / (2 * e)

def project(f, p, n=3, limit=0.004):
    for _ in range(n):
        g, l = gradient(f, p)
        p = p - g * np.clip(f(p) / np.maximum(l, 0.25), -limit, limit)[:, None]
    return p

def mesh(f, lo, hi, h):
    """surface nets: (vertices, quads); the function is only evaluated in blocks near the surface"""
    lo, hi = np.asarray(lo, F32), np.asarray(hi, F32)
    B = 8
    nb = np.maximum(np.ceil((hi - lo) / (h * B)).astype(int), 1)
    N = nb * B + 1
    F = np.full(N, 1.0, F32)
    c = np.stack(np.meshgrid(*[np.arange(k) for k in nb], indexing="ij"), -1).reshape(-1, 3)
    mid = lo + (c + 0.5).astype(F32) * (h * B)
    d = np.concatenate([f(x) for x in np.array_split(mid, max(1, len(mid) // 60000))])
    act = c[np.abs(d) < h * B * 0.87 * 2.0]
    for q in c[(d < 0) & ~(np.abs(d) < h * B * 0.87 * 2.0)]: F[tuple(slice(a * B, a * B + B + 1) for a in q)] = -1.0
    off = np.stack(np.meshgrid(*[np.arange(B + 1)] * 3, indexing="ij"), -1).reshape(-1, 3)
    for part in np.array_split(act, max(1, len(act) // 120)):
        idx = (part[:, None, :] * B + off[None]).reshape(-1, 3)
        F[idx[:, 0], idx[:, 1], idx[:, 2]] = f(lo + idx.astype(F32) * h)
    ins = F < 0
    X, Y, Z = N
    cnt = sum(ins[a:X - 1 + a, b:Y - 1 + b, e:Z - 1 + e].astype(np.int8) for a in (0, 1) for b in (0, 1) for e in (0, 1))
    cells = np.argwhere((cnt > 0) & (cnt < 8))
    ids = np.full((X - 1, Y - 1, Z - 1), -1, np.int32); ids[tuple(cells.T)] = np.arange(len(cells))
    cor = [(a, b, e) for a in (0, 1) for b in (0, 1) for e in (0, 1)]
    val = np.stack([F[cells[:, 0] + a, cells[:, 1] + b, cells[:, 2] + e] for a, b, e in cor], 1)
    s = np.zeros((len(cells), 3), F32); n = np.zeros(len(cells), F32)
    for i in range(8):
        for j in range(i + 1, 8):
            if sum(abs(x - y) for x, y in zip(cor[i], cor[j])) != 1: continue
            m = (val[:, i] < 0) != (val[:, j] < 0)
            t = np.where(m, val[:, i] / np.where(m, val[:, i] - val[:, j], 1), 0)
            s += np.where(m[:, None], np.array(cor[i], F32) + (np.array(cor[j], F32) - np.array(cor[i], F32)) * t[:, None], 0); n += m
    v = lo + h * (cells + s / n[:, None])
    quads = []
    for ax in range(3):
        u, w = (ax + 1) % 3, (ax + 2) % 3
        sl0 = [slice(None)] * 3; sl1 = [slice(None)] * 3
        sl0[ax], sl1[ax] = slice(0, -1), slice(1, None)
        a, b = ins[tuple(sl0)], ins[tuple(sl1)]
        e = np.argwhere(a != b); e = e[(e[:, u] > 0) & (e[:, w] > 0) & (e[:, u] < N[u] - 1) & (e[:, w] < N[w] - 1)]
        first = a[tuple(e.T)]
        def cell(du, dw):
            q = e.copy(); q[:, u] += du; q[:, w] += dw; return ids[tuple(q.T)]
        q = np.stack([cell(-1, -1), cell(0, -1), cell(0, 0), cell(-1, 0)], 1)
        q[~first] = q[~first][:, ::-1]
        quads.append(q)
    q = np.concatenate(quads); q = q[(q >= 0).all(1)]
    return v.astype(F32), q

class Folds:
    """folds of cloth along smooth lines: how much the surface moves out near them. A crest with a furrow on both sides, gone at its ends.
    amp < 0: a furrow with soft lips. e0, e1: where it has its full height (0..1)"""
    def __init__(s): s.l = []; s.packed = None
    def add(s, pts, amp, width, e0=0.35, e1=0.65, lips=1.25, n=5):
        c = spline(np.asarray(pts, F32), n); l = np.concatenate([[0], np.cumsum(np.linalg.norm(np.diff(c, axis=0), axis=1))]); s.l.append((np.column_stack([c, l / l[-1]]).astype(F32), (amp, width, e0, e1, lips, 0))); s.packed = None
    def __call__(s, p):
        out = np.zeros(len(p), F32)
        if not s.l: return out
        if s.packed is None: s.packed = (*_pack([c for c, _ in s.l]), np.concatenate([np.concatenate([c[:, :3].min(0), c[:, :3].max(0)]) for c, _ in s.l]).astype(F32), np.array([x for _, x in s.l], F32))
        q = np.ascontiguousarray(p, F32); _L.folds(ctypes.c_size_t(len(q)), _P(q), _P(out), ctypes.c_size_t(len(s.l)), *(_P(x) for x in s.packed)); return out

_N = np.random.default_rng(20081119).permutation(256).astype(np.int32)
_G = np.random.default_rng(1119).normal(size=(256, 3)).astype(F32); _G /= np.linalg.norm(_G, axis=1)[:, None]
def noise(p, f, seed=0):
    """smooth noise of about -0.7 .. 0.7, f: waves per metre"""
    q = p * np.asarray(f, F32) + seed * 17.31; i = np.floor(q).astype(np.int32); u = (q - i).astype(F32); w = u * u * u * (u * (u * 6 - 15) + 10)
    out = np.zeros(len(p), F32)
    for a in (0, 1):
        for b in (0, 1):
            for c in (0, 1):
                g = _G[_N[(_N[(_N[(i[:, 0] + a) & 255] + i[:, 1] + b) & 255] + i[:, 2] + c) & 255]]
                o = u - V(a, b, c); k = (w[:, 0] if a else 1 - w[:, 0]) * (w[:, 1] if b else 1 - w[:, 1]) * (w[:, 2] if c else 1 - w[:, 2])
                out += k * np.einsum("ij,ij->i", g, o)
    return out

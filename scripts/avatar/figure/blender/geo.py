# From a distance function to a finished mesh: surface nets, fewer triangles (Blender's Decimate), back onto the exact surface, cuts along
# lines of any function. Needs Blender's Python; everything else of the figure is plain numpy.
import numpy as np
import bpy
from sdf import *

Z = lambda v: np.stack([v[:, 0], -v[:, 2], v[:, 1]], 1)            # figure axes -> Blender axes

def shrink(v, q, tris):
    """fewer triangles (Blender's Decimate)"""
    sc = bpy.context.scene
    me = bpy.data.meshes.new("t"); me.from_pydata(Z(v).tolist(), [], q.tolist()); me.update()
    o = bpy.data.objects.new("t", me); sc.collection.objects.link(o)
    n = 2 * len(q)
    if n > tris:
        md = o.modifiers.new("d", "DECIMATE"); md.ratio = tris / n; md.use_collapse_triangulate = True
    else: o.modifiers.new("t", "TRIANGULATE")
    ev = o.evaluated_get(bpy.context.evaluated_depsgraph_get()).to_mesh()
    w = np.empty(len(ev.vertices) * 3, np.float32); ev.vertices.foreach_get("co", w); w = w.reshape(-1, 3)
    ev.calc_loop_triangles(); t = np.empty(len(ev.loop_triangles) * 3, np.int32); ev.loop_triangles.foreach_get("vertices", t); t = t.reshape(-1, 3)
    bpy.data.objects.remove(o); bpy.data.meshes.remove(me)
    return np.stack([w[:, 0], w[:, 2], -w[:, 1]], 1).astype(F32), t

def compact(v, t):
    used = np.unique(t); m = np.full(len(v), -1); m[used] = np.arange(len(used)); return used, m[t]

def normals(f, v, t, e=0.0012):
    n, _ = gradient(f, v, e)
    # in narrow creases the shape's own normal is not reliable: where it disagrees with the triangles, theirs is used
    fn = np.cross(v[t[:, 1]] - v[t[:, 0]], v[t[:, 2]] - v[t[:, 0]]); g = np.zeros_like(v)
    for k in range(3): np.add.at(g, t[:, k], fn)
    g /= np.maximum(norm(g), 1e-12)[:, None]; k = np.clip((0.75 - np.einsum("ij,ij->i", n, g)) / 0.35, 0, 1)[:, None]
    n = n * (1 - k) + g * k; l = norm(n); n = np.where((l < 0.2)[:, None], g, n); n = np.where((norm(n) < 0.2)[:, None], np.array([0, 1, 0], np.float32), n); return n / np.maximum(norm(n), 1e-9)[:, None]

def islands(v, q, frac):
    """the quads of the pieces that hold at least frac of the biggest piece's (stray specks of a thin shell are dropped, they cannot be decimated away)"""
    lab = np.arange(len(v)); e = np.concatenate([q[:, [0, 1]], q[:, [1, 2]], q[:, [2, 3]], q[:, [3, 0]]])
    while True:                                                   # smallest label over the edges, with pointer jumping
        m = np.minimum(lab[e[:, 0]], lab[e[:, 1]]); new = lab.copy(); np.minimum.at(new, e[:, 0], m); np.minimum.at(new, e[:, 1], m); new = new[new]
        if (new == lab).all(): break
        lab = new
    n = np.bincount(lab[q[:, 0]], minlength=len(v)); return n[lab[q[:, 0]]] >= frac * n.max()

def build(f, lo, hi, h, tris, inside=None, n_proj=3, keep=None, e=0.0012, frac=0.0, lines=None):
    """(vertices, normals, triangles). inside: triangles that lie in it are dropped; keep: only triangles with a corner in it stay; lines: see seams()"""
    v, q = mesh(f, lo, hi, h)
    v = project(f, v, n_proj)
    if frac > 0: q = q[islands(v, q, frac)]; used, q = compact(v, q); v = v[used]
    for g, s in ((inside, False), (keep, True)):
        if g is None: continue
        m = g(v)[q]; q = q[m.any(1)] if s else q[~m.all(1)]; used, q = compact(v, q); v = v[used]
    v, t = shrink(v, q, tris)
    if lines is not None: v, t = seams(project(f, v, 2), t, lines)
    v = project(f, v, 2)
    return v, normals(f, v, t, e), t

def seams(v, t, lines):
    """puts a row of corners on every place where lines(points) is a whole number (-99: no lines there), so that the valley between two quilted channels is one clean line however few triangles there are"""
    s = lines(v).astype(np.float64)
    for lv in range(int(np.ceil(s[s > -50].min())), int(np.floor(s[s > -50].max())) + 1) if (s > -50).any() else ():
        near_ = np.abs(s - lv) < 0.10; s[near_] = lv + 1e-6                          # a corner that is almost on the line counts as on its upper side: no slivers
        V_, S_, seen, out = list(v), list(s), {}, []
        ok = lambda a, b: (s[a] >= lv) != (s[b] >= lv) and abs(s[a] - s[b]) < 0.95 and not (near_[a] or near_[b])
        def mid(a, b):
            k = (min(a, b), max(a, b))
            if k not in seen: w = (lv - s[a]) / (s[b] - s[a]); seen[k] = len(V_); V_.append(v[a] + (v[b] - v[a]) * w); S_.append(lv + 1e-6)
            return seen[k]
        x = s[t] >= lv; cross = x.any(1) & ~x.all(1)
        for a, b, c in t[cross]:
            e = [ok(a, b), ok(b, c), ok(c, a)]; k = sum(e)
            if k == 0: out.append((a, b, c)); continue
            while not (e[0] and (k == 1 or e[2])): a, b, c = b, c, a; e = e[1:] + e[:1]          # the cut edges are a-b, and c-a when there are two
            if k == 1: p = mid(a, b); out += [(a, p, c), (p, b, c)]
            else: p, q = mid(a, b), mid(a, c); out += [(a, p, q), (p, b, c), (p, c, q)]
        v, s, t = np.array(V_, F32), np.array(S_), np.concatenate([t[~cross], np.array(out, t.dtype).reshape(-1, 3)])
    return v, t

def cut(v, n, t, s, level):
    """cuts the triangles along s = level (s: one number per vertex); returns the new mesh"""
    side = s >= level; x = side[t]; cross = x.any(1) & ~x.all(1)
    if not cross.any(): return v, n, t
    V_, N_, T_, seen = list(v), list(n), [], {}
    def mid(a, b):
        k = (min(a, b), max(a, b))
        if k not in seen:
            w = (level - s[a]) / (s[b] - s[a]); seen[k] = len(V_); V_.append(v[a] + (v[b] - v[a]) * w); m = n[a] + (n[b] - n[a]) * w; N_.append(m / max(np.linalg.norm(m), 1e-9))
        return seen[k]
    for a, b, c in t[cross]:
        while side[a] == side[b] or side[a] == side[c]: a, b, c = b, c, a       # a alone on its side
        p, q = mid(a, b), mid(a, c); T_ += [(a, p, q), (p, b, c), (p, c, q)]
    return np.array(V_, F32), np.array(N_, F32), np.concatenate([t[~cross], np.array(T_, t.dtype)])

def painted(slot0, paint, v, n, t):
    """[(slot, v, n, t)]: the piece, cut along its colour borders. paint: (function, from, to, slot[, side]); side: only where it is > 0"""
    names = [slot0]
    for x in paint:
        f, a, b, name = x[:4]
        for lv in (a, b):
            s = f(v); s = np.where(s < -5, lv + 1.0 if lv == b else lv - 1.0, s); v, n, t = cut(v, n, t, s, lv)
    slot = np.zeros(len(t), int)
    for x in paint:
        f, a, b, name = x[:4]
        if name not in names: names.append(name)
        c = f(v[t].mean(1)); slot[(c > a) & (c < b)] = names.index(name)
    out = []
    for i, name in enumerate(names):
        if (slot == i).any(): used, tt = compact(v, t[slot == i]); out.append((name, v[used], n[used], tt))
    return out

def clip_uv(v, n, t, fu, on, more=None):
    """the triangles of a mesh (those where `on` is true), cut exactly along the unit square of fu(p) -> (u, v): (points, normals, triangles, uv); `more` = further columns of the points (their weights), carried along and given back as a fifth"""
    uv = fu(v); c = uv[t]
    k = on & (c[:, :, 0].max(1) > 0) & (c[:, :, 0].min(1) < 1) & (c[:, :, 1].max(1) > 0) & (c[:, :, 1].min(1) < 1)
    P, N_, U, T_, M_, seen = [], [], [], [], [], {}
    def vert(x):
        key = tuple(np.round(x[:8], 7))
        if key not in seen: seen[key] = len(P); P.append(x[:3]); N_.append(x[3:6]); U.append(x[6:8]); M_.append(x[8:])
        return seen[key]
    A = np.concatenate([v, n, uv] + ([] if more is None else [more]), 1)
    for tri in t[k]:
        poly = [A[i] for i in tri]
        for ax, sg, lim in ((6, 1, 1.0), (6, -1, 0.0), (7, 1, 1.0), (7, -1, 0.0)):
            out = []
            for i in range(len(poly)):
                a, b = poly[i], poly[(i + 1) % len(poly)]; da, db = lim - sg * a[ax], lim - sg * b[ax]
                if da >= 0: out.append(a)
                if (da > 0) != (db > 0) and da != db: out.append(a + (b - a) * (da / (da - db)))
            poly = out
            if not poly: break
        if len(poly) < 3: continue
        ids = [vert(x) for x in poly]
        for i in range(1, len(ids) - 1):
            if len({ids[0], ids[i], ids[i + 1]}) == 3: T_.append((ids[0], ids[i], ids[i + 1]))
    if not T_: return None
    P, N_, U = np.array(P, F32), np.array(N_, F32), np.array(U, F32)
    r = P, N_ / norm(N_)[:, None], np.array(T_, np.int32), np.clip(U, 0, 1)
    return r if more is None else r + (np.array(M_, F32),)

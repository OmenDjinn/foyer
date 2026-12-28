# What clothes, shoes and hair have in common. Every item is a list of pieces; a piece is one shape with one main material.
import numpy as np
from sdf import *

class Piece:
    """f: the shape. slot: whose colour it takes; "slot|zone": a part of the item that other items can hide ("shoes/shaft"). kind: what it is made of.
    tris: how many triangles it may keep. lo, hi: where to look for it. h: the grid.
    paint: (function, from, to, slot): where the function lies between the two, the piece takes another colour (cut exactly).
    tone: function(points, normals) -> 0..1, how dark the cloth is there (worn places, seams). head: hair ("long" follows the chest further down).
    foot: may follow the foot. parts: own (trunk, arm, leg) shapes for the weights. weigh: own weights. uv: (points, triangles) -> (which points, triangles, places on the picture of strands). inside: triangles in it are dropped; keep: only those in it stay.
    open: function(points, normals) -> 0..1, how much of the edge light reaches the place (1 where it is not given).
    mesh: () -> (points, normals, triangles): a ready surface instead of a shape (thin things with a clean edge, like a collar).
    inner: lies inside its item's cloth, as the short trousers under a skirt: the item's spring chains (blender/sway.py) take it only away from the body's middle.
    lines: function(points) -> a number that is whole on the seams of a quilting (geo.seams). e: over how wide a place the normals are taken (soft quilting on few corners looks blotchy with sharp ones).
    unseen: function(points) -> True where nobody can ever see the surface because another piece of the same item lies over it. Triangles that lie there whole (every place of them, not the corners alone: make.py, buried()) are taken out by post.py at the very end,
    after the shapes, the weights and the shade are done, so every point that stays is exactly what it would have been without it. Say it only of what is buried by at least 1.5 mm in every pose, not of what happens to face away."""
    def __init__(s, f, slot, kind, tris, lo, hi, h=0.0045, head=None, inside=None, keep=None, foot=True, parts=None, paint=(), weigh=None, tone=None, uv=None, mesh=None, open=None, inner=False, lines=None, e=0.0012, unseen=None):
        s.lines, s.e, s.unseen = lines, e, unseen; s.inner = inner; s.open = open; s.mesh = mesh; s.uv = uv; s.f, s.slot, s.kind, s.tris, s.lo, s.hi, s.h, s.head, s.inside, s.keep, s.foot, s.parts, s.paint, s.weigh, s.tone = f, slot, kind, tris, lo, hi, h, head, inside, keep, foot, parts, paint, weigh, tone

class Item:
    """decals: (picture, middle x, y, width, which piece) printed on the front (z > 0) or, with a 6th entry -1, on the back"""
    def __init__(s, name, pieces, hides=(), decals=()):
        s.name, s.pieces, s.hides, s.decals = name, pieces, list(hides), list(decals)

ALL = (-0.62, -0.02, -0.34), (0.62, 1.30, 0.34)
no_arm = lambda p, sd: np.full(len(p), FAR, F32)
no_trunk = lambda p: np.full(len(p), FAR, F32)
only_arm = (no_trunk, None, no_arm)
only_trunk = (None, no_arm, no_arm)
trunk_legs = (None, no_arm, None)                          # what hangs down to a hem: below the waist it follows a lifted thigh as trousers do

def snap(f, pts, n=10):
    """moves rough points onto the surface of f"""
    return project(f, np.asarray(pts, F32), n, 0.03)
def along(B, sd, t):
    """a point and the direction of the arm: t 0 = shoulder, 1 = elbow, 2 = wrist"""
    S, E, H = B.arm_line(sd); a, b = (S, E) if t <= 1 else (E, H)
    return a + (b - a) * (t if t <= 1 else t - 1), unit(b - a)
def sheet(P, thick):
    """a thin sheet through a grid of points (columns, rows, 3), with a back side and edges: (points, normals, triangles). thick: one number or one per row"""
    P = np.asarray(P, F32); m, k = P.shape[:2]; N = np.cross(np.gradient(P, axis=1), np.gradient(P, axis=0)); N /= np.maximum(np.linalg.norm(N, axis=2), 1e-9)[:, :, None]; th = (np.zeros(k) + thick)[None, :, None] / 2
    O, I = P + N * th, P - N * th; V_, N_, T_ = [], [], []
    def add(a, n, flip):
        b = sum(len(x) for x in V_); h, w = a.shape[:2]; V_.append(a.reshape(-1, 3)); N_.append(n.reshape(-1, 3)); i = np.arange(h * w).reshape(h, w) + b
        q = np.stack([i[:-1, :-1], i[1:, :-1], i[1:, 1:], i[:-1, 1:]], -1).reshape(-1, 4); t = np.concatenate([q[:, [0, 1, 2]], q[:, [0, 2, 3]]]); T_.append(t[:, ::-1] if flip else t)
    add(O, N, False); add(I, -N, True)
    for a, b, e in ((O[:, 0], I[:, 0], P[:, 0] - P[:, 1]), (O[:, -1], I[:, -1], P[:, -1] - P[:, -2]), (O[0], I[0], P[0] - P[1]), (O[-1], I[-1], P[-1] - P[-2])):
        e = e / np.maximum(np.linalg.norm(e, axis=1), 1e-9)[:, None]; add(np.stack([a, b]), np.stack([e, e]), False)
    v, n, t = np.concatenate(V_).astype(F32), np.concatenate(N_).astype(F32), np.concatenate(T_).astype(np.int32)
    fn = np.cross(v[t[:, 1]] - v[t[:, 0]], v[t[:, 2]] - v[t[:, 0]]); bad = np.einsum("ij,ij->i", fn, n[t].sum(1)) < 0; t[bad] = t[bad][:, ::-1]; return v, n, t
def A(B, a, b): return a if B.name == "a" else b
def line(p, pts, n=6, near_=0.05):
    """distance to a smooth line, and how far along it (0..1); only exact near it"""
    c = spline(np.asarray(pts, F32), n); out = np.full(len(p), 9.0, F32); t = np.zeros(len(p), F32); m = near(p, c.min(0), c.max(0), near_)
    if not m.any(): return out, t
    q = p[m]; best = np.full(len(q), 9.0, F32); tt = np.zeros(len(q), F32); n_ = len(c) - 1
    for i, (a, b) in enumerate(zip(c, c[1:])):
        ba = b - a; h = np.clip((q - a) @ ba / max(float(ba @ ba), 1e-12), 0, 1); o = norm(q - a - h[:, None] * ba); k = o < best; best = np.where(k, o, best); tt = np.where(k, (i + h) / n_, tt)
    out[m] = best; t[m] = tt; return out, t
SLEEVES = ["skin:shoulders", "skin:upperarms", "skin:elbows", "skin:forearms"]

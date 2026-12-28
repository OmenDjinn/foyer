# More things of the row "scarf": a striped football scarf (a chunky loop round the neck and one long end with bold bands and a fringe) and a hero's
# cape (a rolled collar from two clasps on the collar bones over the shoulders and round the nape, a cord between the clasps, the cloth over the
# shoulders' back edge down the back to a hand under the knees, lined in the second colour).
# Like gear.py's they are fitted to the body's skin at a distance (the thickest top, a puffer, lies up to 0.03 over it, on the second body's chest more),
# so they sit over any top. Nothing here is a distance shape cut by Decimate: loop, end, cloth, collar and cord are ready meshes on grids of their own
# (plate, hose), so every colour border runs along a row of the grid and is exact, and the cape's two sides have two colours.
# Their sway is here too (kinds, chains, colliders); sway.py only asks for it, so that everything about the two garments stands in this one file.
import numpy as np
from sdf import *
from wear import *
import gear
from gear import OFF, _skin, _out

_un = lambda a: a / np.maximum(np.linalg.norm(a, axis=-1, keepdims=True), 1e-9)
def _weld(v, n, a):
    """points with the same place and the same normal become one: (points, normals, triangles, what else each point carries)"""
    key = np.round(np.concatenate([v, n * 0.02], 1) * 1e5).astype(np.int64); _, first, inv = np.unique(key, axis=0, return_index=True, return_inverse=True)
    t = inv.ravel().reshape(-1, 3).astype(np.int32); t = t[(t[:, 0] != t[:, 1]) & (t[:, 1] != t[:, 2]) & (t[:, 0] != t[:, 2])]; return v[first].astype(F32), n[first].astype(F32), t, a[first].astype(F32)
def _quads(S, slots, pv, pn, pa):
    """adds quads (q, 4, 3) with their corners' normals and what else the corners carry to S: {slot: lists}; the triangles are turned to look along the normals"""
    tv, tn, ta = (x[:, [0, 1, 2, 0, 2, 3]].reshape(len(x) * 2, 3, -1) for x in (pv, pn, pa)); sl = np.repeat(np.asarray(slots, object), 2)
    bad = np.einsum("ij,ij->i", np.cross(tv[:, 1] - tv[:, 0], tv[:, 2] - tv[:, 0]), tn.sum(1)) < 0
    for x in (tv, tn, ta): x[bad] = x[bad][:, ::-1]
    for s in dict.fromkeys(sl.tolist()):
        if s is None: continue                                                # no surface there
        o = S.setdefault(s, ([], [], []))
        for k, x in enumerate((tv, tn, ta)): o[k].append(x[sl == s].reshape(-1, x.shape[2]))
def _done(S): return {s: _weld(*(np.concatenate(x) for x in o)) for s, o in S.items()}
def _per(x, n): return np.broadcast_to(np.asarray(x, object), n).ravel()
def plate(P, th, outer, inner, rim, flip=False, soft=0.0, data=None, normals=None):
    """a sheet through the grid P (columns, rows, 3), th thick (one number or one per grid point), in pieces by colour: {slot: (points, normals, triangles, data)}.
    outer, inner: the slot of its two sides, one name or one per quad (columns - 1, rows - 1); rim: the slot of its edge, one name or four (first column,
    last column, first row, last row), each one name or one per quad along it. flip: the outer side is the other one. soft: how far the normals lean
    out at the edge (0..1): a rounded edge without more triangles. data: (columns, rows, k) numbers that every point of the grid carries along."""
    P = np.asarray(P, np.float64); m, k = P.shape[:2]; D = np.zeros((m, k, 1)) if data is None else np.asarray(data, np.float64)
    N = _un(np.cross(np.gradient(P, axis=1), np.gradient(P, axis=0))) * (-1.0 if flip else 1.0) if normals is None else np.asarray(normals, np.float64)       # normals: towards the outer side, given where pieces share an edge
    h = (np.zeros((m, k)) + th)[:, :, None] / 2; O, I = P + N * h, P - N * h
    E = np.zeros_like(P); E[0] += _un(P[0] - P[1]); E[-1] += _un(P[-1] - P[-2]); E[:, 0] += _un(P[:, 0] - P[:, 1]); E[:, -1] += _un(P[:, -1] - P[:, -2])      # the way out of the sheet at its edge
    E -= N * np.einsum("ijk,ijk->ij", E, N)[:, :, None]; E = np.where(np.linalg.norm(E, axis=2, keepdims=True) > 1e-6, _un(E), 0.0)
    NO, NI = _un(N + E * soft), _un(-N + E * soft); S = {}
    q = lambda G: np.stack([G[:-1, :-1], G[1:, :-1], G[1:, 1:], G[:-1, 1:]], 2).reshape((m - 1) * (k - 1), 4, -1)
    _quads(S, _per(outer, (m - 1, k - 1)), q(O), q(NO), q(D)); _quads(S, _per(inner, (m - 1, k - 1)), q(I), q(NI), q(D))
    r = rim if isinstance(rim, (tuple, list)) else (rim,) * 4; e2 = lambda a, b: np.stack([a[:-1], b[:-1], b[1:], a[1:]], 1)
    for (a, b, na, nb, e, d), s in zip(((O[0], I[0], NO[0], NI[0], E[0], D[0]), (O[-1], I[-1], NO[-1], NI[-1], E[-1], D[-1]), (O[:, 0], I[:, 0], NO[:, 0], NI[:, 0], E[:, 0], D[:, 0]), (O[:, -1], I[:, -1], NO[:, -1], NI[:, -1], E[:, -1], D[:, -1])), r):
        if s is None: continue
        if soft <= 0: na = nb = e
        _quads(S, _per(s, len(a) - 1), e2(a, b), e2(na, nb), e2(d, d))
    return _done(S)
def hose(P, slots, ring=False, data=None):
    """a skin over rings of points P (rings, points round, 3): a tube, open at its two ends (they are hidden in something), or with ring a loop whose last
    ring joins the first. slots: one name, or one per piece between two rings. -> {slot: (points, normals, triangles, data)}"""
    P = np.asarray(P, np.float64); nu, nv = P.shape[:2]; D = np.zeros((nu, nv, 1)) if data is None else np.asarray(data, np.float64)
    du = (np.roll(P, -1, 0) - np.roll(P, 1, 0)) if ring else np.gradient(P, axis=0); N = _un(np.cross(du, np.roll(P, -1, 1) - np.roll(P, 1, 1)))
    N *= np.where(np.einsum("ijk,ijk->ij", N, P - P.mean(1, keepdims=True)) < 0, -1.0, 1.0)[:, :, None]; S = {}
    i = np.arange(nu if ring else nu - 1); i1 = (i + 1) % nu; q = lambda G: np.stack([G[i], G[i1], np.roll(G, -1, 1)[i1], np.roll(G, -1, 1)[i]], 2).reshape(len(i) * nv, 4, -1)
    _quads(S, np.repeat(_per(slots, len(i)), nv), q(P), q(N), q(D)); return _done(S)
def lathe(c, ax, prof, slot, n=12):
    """a turned shape: rings of n points round the axis ax through c, by its outline prof [(radius, height)] from the foot to the middle of the top (radius 0);
    the normals are the outline's own. -> {slot: (points, normals, triangles, data)}"""
    c = np.asarray(c, np.float64); ax = _un(np.asarray(ax, np.float64)); e1 = _un(np.cross(ax, [0.0, 1.0, 0.0] if abs(ax[1]) < 0.9 else [1.0, 0.0, 0.0])); e2 = np.cross(ax, e1); pr = np.asarray(prof, np.float64)
    d = np.gradient(pr, axis=0); nr, nh = d[:, 1], -d[:, 0]; ln = np.maximum(np.hypot(nr, nh), 1e-9); nr, nh = nr / ln, nh / ln; a = np.arange(n) / n * 2 * np.pi
    rad = np.cos(a)[None, :, None] * e1 + np.sin(a)[None, :, None] * e2; P = c + pr[:, 0, None, None] * rad + pr[:, 1, None, None] * ax; N = nr[:, None, None] * rad + nh[:, None, None] * ax; S = {}
    q = lambda G: np.stack([G[:-1], G[1:], np.roll(G, -1, 1)[1:], np.roll(G, -1, 1)[:-1]], 2).reshape((len(pr) - 1) * n, 4, -1)
    _quads(S, _per(slot, (len(pr) - 1) * n), q(P), q(N), q(np.ones(P.shape[:2] + (1,)))); return _done(S)
def _join(*parts):
    """several meshes by colour as one: {slot: (points, normals, triangles, data)}"""
    out = {}
    for d in parts:
        for s, (v, n, t, a) in d.items():
            if s in out: p = out[s]; out[s] = (np.concatenate([p[0], v]), np.concatenate([p[1], n]), np.concatenate([p[2], t + len(p[0])]), np.concatenate([p[3], a]))
            else: out[s] = (v, n, t, a)
    return out
def _one(B, n, bone):
    """all of it on one bone"""
    W = np.zeros((n, len(B.rig.names)), F32); W[:, B.rig.idx[bone]] = 1.0; return W
def _pieces(P, kind="cloth", weigh=None, tone=None, parts=None, bare=False, zone=""):
    """one Piece for every colour of a ready mesh. weigh, tone: functions of (points, data); bare: the default top casts no shade on it (make.py); zone: the part of the item that a top can hide by itself (tops4.poncho hides "scarf/ends" and "scarf/shoulders")"""
    out = []
    for s in sorted(P):
        pc = Piece(None, s + ("|" + zone if zone else ""), kind, 0, *ALL, mesh=(lambda s=s: P[s][:3]), parts=parts, weigh=(lambda v, s=s: weigh(v, P[s][3])) if weigh else None, tone=(lambda v, n, s=s: tone(v, P[s][3])) if tone else None)
        pc.bare = bare; out.append(pc)
    return out
def _march(B, x, y, way, off, r0=0.45):
    """z of the place that lies `off` over the skin at (x, y), seen from the front (way +1) or from behind (-1); far on the other side where the body is not"""
    o = np.stack([x, y, np.zeros_like(x)], 1).astype(F32); return _out(B, o, np.tile(V(0, 0, way), (len(o), 1)), off, r0)[:, 2].astype(np.float64)

# ---------------------------------------------------------------- the striped scarf
S_X, S_W, S_BAND, S_NB, S_PER, S_COLS, S_Y1 = 0.050, 0.094, 0.0485, 8, 4, 11, 0.750    # the end: its middle (the figure's left), its width, the height of a band, how many, rows a band, columns, where it stops (the hip)
S_THIGH = (0.12, 0.40, 0.68, 0.96), 0.092                                             # bars across each thigh for the end to lie on: how far down the thigh, and their radius
S_TOP = 1.100                                                                          # where the end leaves the loop: what is above it stays with the chest, what is below hangs on the chain
S_AZ = 0.42                                                                            # where round the neck that is (radians from the front, to the figure's left): the loop is fuller there, and the end is tucked in under it
# how it hangs: (height, how far in front its middle is on the first and the second body). Its first rows are inside the loop's lower half; then it goes out over a puffer's
# yoke, and hangs plumb in front of all thick tops: a hoodie's chest and pocket and a puffer's quilt reach 0.142 and 0.146 there, the end's inner side is 4 mm clear of them
S_LINE = ((1.140, (0.080, 0.080)), (1.122, (0.103, 0.103)), (1.100, (0.1295, 0.1295)), (1.060, (0.1445, 0.147)), (1.000, (0.1510, 0.1555)), (0.900, (0.154, 0.158)), (0.740, (0.154, 0.158)))
def _tail(B):
    """the scarf's hanging end as a grid (columns, rows, 3), from inside the loop down to the hip: flat across, over the chest and then plumb"""
    rows = S_NB * S_PER + 1; ys = S_Y1 + S_BAND * S_NB * (1 - np.linspace(0, 1, rows)); us = np.linspace(-0.5, 0.5, S_COLS)
    c = spline(np.array([[y, A(B, *z), 0] for y, z in S_LINE], F32), 8); z = np.interp(-ys, -c[:, 0], c[:, 1])
    return np.stack([np.stack([np.full(rows, S_X + u * S_W), ys, z - 0.0030 * (2 * u) ** 2], 1) for u in us])
def stripes(B):
    """a football scarf: one chunky loop round the neck, and one long end down the front to the hip; bold bands across loop and end in the scarf's two colours, a fringe at the end"""
    # the loop: a flat band of knitting, folded double along its length and wound once: 64 rings of 14 points, 16 bands of 4 rings (about 5 cm each on its outside, as on the end)
    NT, NP = 64, 14; c = np.array([0, 1.176, -0.034]); R0 = 0.118; th = np.arange(NT) / NT * 2 * np.pi; ph = np.arange(NP) / NP * 2 * np.pi; L = np.zeros((NT, NP, 3)); rib = np.zeros((NT, NP, 1))
    for i, a in enumerate(th):
        o = np.array([np.sin(a), 0, np.cos(a)]); up = _un(np.array([0, 1, 0.0]) - 0.20 * o * np.cos(a) * 0.0)
        k = bump((a - S_AZ + np.pi) % (2 * np.pi) - np.pi, 0.0, 0.95)                                                               # the place where the end is tucked in
        fat = 0.0045 * np.sin(a) ** 2                                                                                               # thicker outwards over the shoulders (its inside stays): a hood that is up is widest there, and showed through
        mid = c + o * (R0 * (1 + 0.03 * np.cos(2 * a + 0.9) + 0.085 * k) + fat) + np.array([0, -0.20 * R0 * np.cos(a) + 0.004 * np.sin(3 * a + 0.5) - 0.006 * k, 0])       # lower in front, a little uneven
        ha, hb = 0.0275 * (1 + 0.07 * np.cos(3 * a + 2.0) + 0.12 * k) + fat, 0.0455 * (1 + 0.08 * np.cos(2 * a + 0.8) + 0.06 * k)          # half thick, half high
        cx, sy = np.cos(ph), np.sin(ph); e = 2 / 2.2; px = ha * np.sign(cx) * np.abs(cx) ** e; py = hb * np.sign(sy) * np.abs(sy) ** e      # a rounded oblong
        px = px - 0.0050 * bump(ph, 0.20, 0.55) * (cx > 0)                                                                         # the fold along it, on the outside a little over the middle
        L[i] = mid + o * px[:, None] + up * py[:, None]; rib[i, :, 0] = 0.94 + 0.06 * np.cos(np.arange(NP) * np.pi)
    f = lambda p: B.skin(p.astype(F32)) - OFF * 0.60; q = L.reshape(-1, 3).astype(F32)                                             # never inside the body or the collar of a top: such points go out along the skin's slope
    for _ in range(6): d = f(q); g, _l = gradient(f, q); q = q + g * np.clip(-d, 0, 0.01)[:, None]
    L = q.reshape(NT, NP, 3).astype(np.float64); loop = hose(L, ["scarf" if (i * 16 // NT) % 2 == 0 else "scarf2" for i in range(NT)], ring=True, data=rib)
    G = _tail(B); cols, rows = G.shape[:2]; us = np.linspace(-0.5, 0.5, cols)
    band = np.array(["scarf" if (S_NB - 1 - j // S_PER) % 2 == 0 else "scarf2" for j in range(rows - 1)], object)                  # from the hem up: main colour first; equal bands
    th_ = np.tile((0.0165 * (1 - 0.42 * (2 * us) ** 2))[:, None], (1, rows))                                                       # a pillow: thick in the middle, thinner at the edges
    ribs = np.tile((0.935 + 0.065 * np.cos(np.arange(cols) * np.pi))[:, None, None], (1, rows, 1))                                 # knitted ribs along the end: every other column a little darker
    end = plate(G, th_, np.tile(band, (cols - 1, 1)), np.tile(band, (cols - 1, 1)), (band, band, band[0], band[-1]), soft=0.9, data=ribs)
    # the fringe: tassels under the last band, in turn in the two colours, a little apart at their ends
    n = 7; tas = []
    for i in range(n):
        u = (i + 0.5) / n - 0.5; x = S_X + u * S_W; z0 = float(np.interp(u, us, G[:, -1, 2])); w = 0.0112; ln = 0.043 + 0.005 * ((i * 5) % 3); t = np.linspace(0, 1, 4)
        T = np.zeros((2, 4, 3)); dz = 0.0040 * (1 if i % 2 else -1)
        for a, sx in enumerate((-0.5, 0.5)): T[a] = np.stack([x + sx * w * (1 - 0.30 * t) + u * 0.016 * t, S_Y1 + 0.004 - ln * t, z0 + dz * t * t], 1)
        tas.append(plate(T, 0.0100 * (1 - 0.3 * t)[None, :], *(("scarf2" if i % 2 == 0 else "scarf",) * 3), soft=0.9, data=np.ones((2, 4, 1))))
    P = _join(end, *tas); tone = lambda v, a: a[:, 0]
    return Item("scarf:stripes", [Piece(None, s, "cloth", 0, *ALL, mesh=(lambda s=s: loop[s][:3]), head="head", tone=(lambda v, n, s=s: loop[s][3][:, 0])) for s in sorted(loop)]
                + _pieces(P, weigh=lambda v, a: _one(B, len(v), "upperChest"), tone=tone, zone="ends"), hides=["hair/low"])          # (a plait's end is tucked in, as in gear.wrap)

# ---------------------------------------------------------------- the cape
C_OFF, C_TH = 0.041, 0.0075          # the cloth's middle over the skin on the back (its inner side clears a puffer's quilt), and how thick it is
C_SH, C_LIP = 0.037, 0.0225          # the same over the shoulders; and at the cloth's free edge there, which turns down to a tee, so that nobody looks under it
C_YB, C_YH = 1.070, 0.335            # where it leaves the back (the shoulder blades), and its hem (a hand under the knee's back: any longer and a heel that kicks back comes through it)
C_COLS, C_ROWS, C_N, C_NB = 23, 32, 4, 9     # the cloth's grid; so many columns in from each edge go over a shoulder (the others begin at the nape); so many rows lie on the back
C_XH, C_FLARE, C_WAIST = (0.265, 0.255), 2.0, 0.032      # half its width at the hem (first, second body); how late it widens on the way down; and how much narrower it is where the elbows and hands swing
C_LEAN = 0.140                       # how far it hangs backwards per metre down
C_SEAT = (0.0, 0.014)                 # and how much farther back it hangs from the waist down (first, second body): the second body's seat brings a thick top's lower band (the cardigan's) as much nearer to it
C_CHAINS = (-0.80, 0.0, 0.80)        # where across their own width (-1..1) the three spring chains run
C_XT, C_YT = (0.300, 0.288), 0.262   # that width's half at their tips, and the tips' height: the chains hang a little wider and a hand lower than the cloth, so its hem and its edges lie between them and stay calm
C_YS = (C_YB, 0.900, 0.730, 0.495)   # the heights of their joints above the tip: the third is behind the seat, which is what pushes the cape out most
C_AZ = (33.0, 105.0)                 # the neck line by the angle round the neck (degrees from the front): where a clasp is, and where the shoulders end and the back begins
C_EVEN = 30                          # how often the weights on the shoulders are evened out
C_CUT = 0.71                         # what is above it is the zone "shoulders" (a poncho lies over it and hides it), what is below comes out under the poncho's hem (0.678). No higher: in an arrival the folds swing back through the poncho for 0.2 s, and stand over its hem as far as they reach (at 0.74 like teeth). No lower: 3 cm is what a lift and a leave open up
_C, _W = {}, {}
def _seat(B, y): return A(B, *C_SEAT) * step(C_YB, 0.800, y)
def _top(B, x, z, off):
    """the height of the place that lies `off` over the skin at (x, z), seen from above (the shoulders; the body has no head here)"""
    o = np.stack([x, np.zeros_like(x), z], 1).astype(F32); return _out(B, o, np.tile(V(0, 1, 0), (len(o), 1)), off, 1.40)[:, 1].astype(np.float64)
def _lay(B, P, off, only_out=False, n=10):
    """the points moved along the skin's slope until they lie `off` over the skin (only_out: only those that are nearer)"""
    sh = P.shape; q = P.reshape(-1, 3).astype(F32); o = np.broadcast_to(off, sh[:-1]).reshape(-1).astype(F32); f = lambda p: B.skin(p)
    for _ in range(n):
        d = f(q) - o; d = np.minimum(d, 0) if only_out else d; g, _l = gradient(f, q); q = q - g * np.clip(d, -0.02, 0.02)[:, None]
    return q.reshape(sh).astype(np.float64)
def _collar(B):
    """the middle line of the cape's neck line by the angle round the neck (degrees from the front, to the figure's left): a function angle -> point. It goes up
    from the clasp on the collar bone beside the neck to the nape, as the neck line of a cloth that hangs round a neck does"""
    K = [(C_AZ[0], 1.100, 0.034), (47, 1.129, 0.031), (63, 1.157, 0.029), (82, 1.174, 0.029), (105, 1.182, 0.030), (140, 1.186, 0.031), (180, 1.188, 0.032)]; pts = []
    for a, y, off in K:
        d = V(np.sin(np.radians(a)), 0, np.cos(np.radians(a))); pts.append(_out(B, V(0, y, -0.034)[None], d[None], off, 0.40)[0])
    c = spline(np.array(pts, F32), 10).astype(np.float64); az = np.degrees(np.arctan2(c[:, 0], c[:, 2] + 0.034)) % 360
    return lambda a: np.stack([np.interp(a, az, c[:, k]) for k in range(3)], -1)
def _grid_normals(P, flip=False): return _un(np.cross(np.gradient(P, axis=1), np.gradient(P, axis=0))) * (-1.0 if flip else 1.0)
_mir = lambda X: X[::-1] * np.array([-1, 1, 1.0])
def _cape(B):
    """the cape's cloth, one sheet in three grids of points (its middle): the back (columns from the figure's right to its left, rows from the neck to the hem)
    and what goes on from the back's first row over the left and the right shoulder to the front. For each grid (points, normals, data) with what a point carries:
    (how far across -1..1, how much it lies on the body 0..1, tone). The normals of the back look out, away from the body."""
    if B.name in _C: return _C[B.name]
    XT = B.b["sh_x"] + 0.045; XS = B.b["sh_x"] + 0.052; XH = A(B, *C_XH); us = np.linspace(-1, 1, C_COLS); h = C_COLS // 2; col = _collar(B); n = C_N; a = us[h:]; UN = a[h - n]
    # the back's first row, the left half: round the nape, then along the ridge of the shoulder out to its point
    top = np.zeros((h + 1, 3)); top[:h - n + 1] = col(180 - (180 - C_AZ[1]) * a[:h - n + 1] / UN); c0 = top[h - n].copy()
    s = np.array([0.30, 0.58, 0.84, 1.0]); x = c0[0] + (XT - c0[0]) * s; z = c0[2] + (-0.055 - c0[2]) * s; y1 = _top(B, np.array([0.115]), np.array([-0.055]), C_SH)[0]
    y = np.where(x < 0.115, np.interp(x, [c0[0], 0.115], [c0[1], y1]), _top(B, np.maximum(x, 0.115), z, C_SH)); lip = np.array([C_SH, C_SH - 0.001, C_SH - 0.004, C_LIP]); top[h - n + 1:] = _lay(B, np.stack([x, y, z], 1), lip)
    # where the columns leave the back, and how far behind the figure they hang from there on
    zb0 = _march(B, np.minimum(a * XS, 0.165), np.full(h + 1, C_YB), -1, C_OFF); zb0 = np.minimum(zb0, zb0[0] + 0.050)
    for _ in range(3): zb0[1:-1] = 0.25 * zb0[:-2] + 0.5 * zb0[1:-1] + 0.25 * zb0[2:]
    hw = lambda y: XS + (XH - XS) * np.clip((C_YB + 0.02 - y) / (C_YB + 0.02 - C_YH), 0, 1) ** C_FLARE - C_WAIST * bump(y, 0.82, 0.24)                              # half as wide: the shoulders' width down to the blades, then wider to the hem
    G = np.zeros((h + 1, C_ROWS, 3)); D = np.zeros((h + 1, C_ROWS, 3)); tb = np.linspace(0, 1, C_NB); nd = C_ROWS - C_NB; td = np.arange(1, nd + 1) / nd; td = 0.62 * td + 0.38 * td ** 1.7
    for k, u in enumerate(a):
        F = np.cos(3 * np.pi * u); foot = np.array([u * XS, C_YB, zb0[k]]); G[k, :C_NB] = top[k] + (foot - top[k]) * tb[:, None]                   # over the back: a straight way, laid on the skin below
        yh = C_YH + 0.012 * u * u + 0.040 * np.clip((u - 0.8) / 0.2, 0, 1) ** 2 - 0.008 * F; y = C_YB + (yh - C_YB) * td; q = (C_YB - y) / (C_YB - C_YH)      # the hem: its corners rounded, a little lower where a fold stands out
        z = zb0[k] - C_LEAN * (C_YB - y) - _seat(B, y) - 0.033 * q ** 1.15 * F; G[k, C_NB:] = np.stack([u * hw(y), y, z], 1)                                      # free of the body: a little backwards on the way down, three long folds that grow towards the hem
        yy = G[k, :, 1]; q = np.clip((C_YB - yy) / (C_YB - C_YH), 0, 1); D[k] = np.stack([np.full(C_ROWS, u), step(C_YB, C_YB + 0.035, yy), 1 - 0.14 * np.minimum(q * 1.6, 1) * (0.5 - 0.5 * F)], 1)
    off = np.tile(C_SH + (C_OFF - C_SH) * step(0.0, 0.5, tb), (h + 1, 1)); off[:, 0] = 0.030; edge = step(0.86, 1.0, a)[:, None]; off = off * (1 - edge) + edge * (C_LIP + (C_OFF - C_LIP) * step(-0.2, 0.85, tb))
    m = slice(1, C_NB - 1); G[:, m] = _lay(B, G[:, m], off[:, m])
    for _ in range(4):                                                                                                            # its bends rounded: every point goes half way to its neighbours' middle, and out again where that brings it nearer to the skin
        Q = np.concatenate([_mir(G[1:2]), G], 0); av = (Q[:-2, 1:-1] + Q[2:, 1:-1] + Q[1:-1, :-2] + Q[1:-1, 2:]) / 4; r = slice(1, C_NB + 3); e = 0.25 * (G[-1, :-2] + G[-1, 2:] - 2 * G[-1, 1:-1])[:C_NB + 2]; G[:-1, r] += 0.5 * (av - G[:-1, 1:-1])[:, :C_NB + 2]; G[-1, r] += e; G[0, :, 0] = 0
        G[:, r] = _lay(B, G[:, r], np.concatenate([off[:, 1:], np.tile(off[:, -1:], (1, 3))], 1), True, 4)
    # over the left shoulder: from that first row (r 0) forward to the front edge (r 1), between the neck line (s 0) and the shoulder's point (s 1). Its two free edges
    # turn down to the body in the last row, short and steep, as a hem that was rolled in
    rs = np.array([0, 0.16, 0.33, 0.50, 0.66, 0.81, 0.93, 1.0]); NR = len(rs); back = top[h - n:]; ss = np.concatenate([[0], s]); inner = col(C_AZ[1] + (C_AZ[0] - C_AZ[1]) * rs)
    ox, oz = XT - 0.030 * rs ** 3, -0.055 + 0.100 * rs; outer = np.stack([ox, _top(B, ox, oz, C_LIP), oz], 1); outer += (1 - rs[:, None]) ** 2 * (back[-1] - outer[0])
    for _ in range(3): outer[1:-1] = 0.25 * outer[:-2] + 0.5 * outer[1:-1] + 0.25 * outer[2:]
    t = ss[:, None]; front = inner[-1] * (1 - t) + outer[-1] * t + np.array([0, 0, 0.010]) * (4 * t * (1 - t))
    S_, R_ = ss[:, None, None], rs[None, :, None]; P = (1 - S_) * inner[None] + S_ * outer[None] + (1 - R_) * back[:, None] + R_ * front[:, None] - (1 - S_) * (1 - R_) * back[0] - S_ * (1 - R_) * back[-1] - (1 - S_) * R_ * front[0] - S_ * R_ * front[-1]
    o = np.full((len(ss), NR), C_SH) + 0.009 * bump(rs, 0.86, 0.36)[None] * bump(ss, 0.30, 0.75)[:, None]                          # higher where a bag's strap goes in under the front edge
    o[-2] -= 0.004; o[-1] = C_LIP; o[:, -1] = C_LIP; Sh = P.copy(); Sh[1:, 1:] = _lay(B, P[1:, 1:], o[1:, 1:], n=16)
    for _ in range(4):
        av = (Sh[:-2, 1:-1] + Sh[2:, 1:-1] + Sh[1:-1, :-2] + Sh[1:-1, 2:]) / 4; e = 0.25 * (Sh[-1, :-2] + Sh[-1, 2:] - 2 * Sh[-1, 1:-1]); q = 0.25 * (Sh[:-2, -1] + Sh[2:, -1] - 2 * Sh[1:-1, -1]); Sh[1:-1, 1:-1] += 0.5 * (av - Sh[1:-1, 1:-1]); Sh[-1, 1:-1] += e; Sh[1:-1, -1] += q
        Sh[1:, 1:] = _lay(B, Sh[1:, 1:], o[1:, 1:], True, 4)
    Ds = np.stack([np.tile(a[h - n:, None], (1, NR)), np.ones((len(ss), NR)), np.ones((len(ss), NR))], 2)
    # the right half is the left one mirrored; where the grids meet they have the same points and the same normals
    G = np.concatenate([_mir(G[1:]), G]); Dm = D[1:][::-1].copy(); Dm[:, :, 0] *= -1; D = np.concatenate([Dm, D]); Dr = Ds[::-1].copy(); Dr[:, :, 0] *= -1
    NG = _grid_normals(G, True); NS = _grid_normals(Sh); NS *= np.sign(np.einsum("ijk,ijk->ij", NS, gradient(B.skin, Sh.reshape(-1, 3).astype(F32))[0].reshape(Sh.shape).astype(np.float64)))[:, :, None]
    m = _un(NG[C_COLS - n - 1:, 0] + NS[:, 0]); NG[C_COLS - n - 1:, 0] = m; NS[:, 0] = m; NG[:n + 1, 0] = _mir(m)
    _C[B.name] = [(G, NG, D), (Sh, NS, Ds), (_mir(Sh), _mir(NS), Dr)]; return _C[B.name]
def _home(B, v):
    """for points on the cape's cloth (outside, lining or edge) the number of the point of its middle that they belong to: the two sides of a place have the same number"""
    g = np.concatenate([np.concatenate([(P + N * d).reshape(-1, 3) for P, N, _ in _cape(B)]) for d in (C_TH / 2, -C_TH / 2)]); v = np.asarray(v, np.float64)
    return (np.concatenate([((v[j:j + 512, None] - g[None]) ** 2).sum(2).argmin(1) for j in range(0, len(v), 512)]) if len(v) else np.zeros(0, int)) % (len(g) // 2)
def _flat(B, k): return np.concatenate([x[k].reshape(-1, 3) for x in _cape(B)])
def _hang(B, v):
    """weights of the cape's cloth without its sway: as the body under its middle where it lies on it, and on the upper chest where it hangs (the chains take that).
    They are the middle's, so the outside and the lining of a place always move alike and can not come through each other. Between the neck line and the part that
    hangs they are evened out: the skin's own go from the chest to the arm within a finger's breadth, which crumpled the cloth at the shoulders"""
    if B.name not in _W:
        P, D = _flat(B, 0), _flat(B, 2); k = D[:, 1:2]; W = B.weights(P.astype(F32)) * k + _one(B, len(P), "upperChest") * (1 - k); E, j, neck = [], 0, []
        for m, (G, _n, _d) in enumerate(_cape(B)):                                                                                # the threads between neighbours, and the points that stay: the neck line and what hangs free
            i = np.arange(j, j + G.shape[0] * G.shape[1]).reshape(G.shape[:2]); j += i.size; E += [np.stack([i[1:].ravel(), i[:-1].ravel()], 1), np.stack([i[:, 1:].ravel(), i[:, :-1].ravel()], 1)]
            neck.append(i[C_N:-C_N, 0] if m == 0 else i[0] if m == 1 else i[-1])
        h = _home(B, P); E = h[np.concatenate(E)]; E = np.concatenate([E, E[:, ::-1]]); stay = k[:, 0] <= 0; stay[h[np.concatenate(neck)]] = True; free = np.setdiff1d(np.unique(h), np.nonzero(stay)[0]); n = np.maximum(np.bincount(E[:, 0], minlength=len(P)), 1)[:, None]
        for _ in range(C_EVEN):
            q = np.zeros_like(W); np.add.at(q, E[:, 0], W[E[:, 1]]); W[free] = (q / n)[free]
        _W[B.name] = W.astype(F32)
    return _W[B.name][_home(B, v)]
def cape(B):
    """a hero's cape: the cloth lies over both shoulders and hangs from their back edge down the back to a hand under the knees' backs, wider at the hem, in three long folds; outside in
    the scarf's colour, lined in its second colour. Its edge round the neck is rolled into a collar in the lining's colour, that ends in two round clasps on the collar
    bones with a cord between them. It hides the part of a bag's strap that lies under it"""
    (G, NG, D), (Sh, NS, Ds), (Sr, NR_, Dr) = _cape(B); col = _collar(B); n = C_N
    weigh = lambda v, a: _hang(B, v)
    edge = np.array([None] * n + ["scarf"] * (C_COLS - 1 - 2 * n) + [None] * n, object)                                           # no rim where a shoulder goes on
    k = int(np.argmax(G[C_COLS // 2, :, 1] < C_CUT)); lo = plate(G[:, k:], C_TH, "scarf", "scarf2", ("scarf", "scarf", None, "scarf"), data=D[:, k:], normals=NG[:, k:])          # the hanging part by itself; the two parts share a row of points and its normals
    cloth = _join(plate(G[:, :k + 1], C_TH, "scarf", "scarf2", ("scarf", "scarf", edge, None), data=D[:, :k + 1], normals=NG[:, :k + 1]), plate(Sh, C_TH, "scarf", "scarf2", (None, "scarf", None, "scarf"), data=Ds, normals=NS),
                  plate(Sr, C_TH, "scarf", "scarf2", ("scarf", None, None, "scarf"), data=Dr, normals=NR_))
    # the collar: the cloth's edge round the neck rolled outwards, lining out: round and full at the nape, thin at the clasps
    az = np.concatenate([np.linspace(C_AZ[0], 180, 19), np.linspace(180, 360 - C_AZ[0], 19)[1:]]); a2 = np.where(az > 180, 360 - az, az); c = col(a2); c[:, 0] *= np.where(az > 180, -1, 1)
    f = lambda p: B.skin(p.astype(F32)); nrm = gradient(f, c.astype(F32))[0].astype(np.float64); tan = _un(np.gradient(c, axis=0)); side = _un(np.cross(tan, nrm)); nrm = _un(np.cross(side, tan))
    r = 0.0056 + 0.0050 * step(45.0, 150.0, a2); ph = np.arange(6) / 6 * 2 * np.pi
    roll = hose(c[:, None] + nrm[:, None] * (r[:, None, None] * 0.35) + r[:, None, None] * (1.15 * np.cos(ph)[None, :, None] * side[:, None] + np.sin(ph)[None, :, None] * nrm[:, None]), "scarf2")
    # the clasps: two round bosses on the collar bones, turned shapes that face out of the chest; and the cord that sags between them
    cc = col(C_AZ[0]); n0 = gradient(f, cc[None].astype(F32))[0][0].astype(np.float64); n0 = _un(n0 + np.array([0, 0.10, 0.25])); cc = cc + n0 * 0.006
    prof = [(0.0262, -0.0060), (0.0285, 0.0010), (0.0262, 0.0062), (0.0205, 0.0086), (0.0130, 0.0108), (0.0, 0.0120)]
    mx = lambda d: {k: (v * np.array([-1, 1, 1], F32), n_ * np.array([-1, 1, 1], F32), t[:, ::-1], a_) for k, (v, n_, t, a_) in d.items()}
    cl_ = lathe(cc, n0, prof, "scarf2", 16); clasps = _join(cl_, mx(cl_))
    xs = np.linspace(-1, 1, 13); cy = cc[1] - 0.004 - 0.020 * (1 - xs ** 2); cz = _march(B, xs * cc[0], cy, 1, 0.046); cz[0] = cz[-1] = cc[2] + 0.004
    cl = np.stack([xs * cc[0], cy, cz], 1); t_ = _un(np.gradient(cl, axis=0)); s_ = _un(np.cross(t_, np.array([0, 0, 1.0]))); o_ = _un(np.cross(s_, t_)); p6 = np.arange(6) / 6 * 2 * np.pi
    cord = hose(cl[:, None] + 0.0058 * (np.cos(p6)[None, :, None] * s_[:, None] + np.sin(p6)[None, :, None] * o_[:, None]), "scarf2")
    up = dict(bare=True, zone="shoulders")
    return Item("scarf:cape", _pieces(lo, weigh=weigh, tone=lambda v, a: a[:, 2], bare=True) + _pieces(cloth, weigh=weigh, tone=lambda v, a: a[:, 2], **up) + _pieces(roll, weigh=weigh, **up) + _pieces(clasps, "shoe", parts=only_trunk, **up) + _pieces(cord, parts=only_trunk, **up), hides=["bag:satchel/under"])

# ---------------------------------------------------------------- sway (asked for by sway.py)
# kind -> (root value, tip value) of stiffness, drag, gravity power, hit radius, as sway.KIND. The striped end is heavier than the wrap's short ends. The cape is one
# heavy cloth: it hangs down from a body that bends and follows one that leans, but its three chains are held back so much (drag, stiffness) that they stay side by side
KIND = {"stripe": ((0.55, 0.25), (0.40, 0.30), (0.55, 0.85), (0.020, 0.024)), "cape": ((0.55, 0.30), (0.42, 0.34), (0.45, 0.60), (0.035, 0.055))}
GROUPS = {"stripe": ("front", "head", "limbs"), "cape": ("back", "arms", "heels", "floor", "bag", "flare")}
# what sticks out of the back under the cape: the satchel, and the skirt's flare. For each two bars across the whole back, that all the cape's chains lie on (a shape only as wide as the bag
# pushed the middle chain aside instead of out). They hang on a bone of their own (BONES: its parent and its place), at rest hidden inside the body, where they do nothing; the choice that
# wears the thing moves the bone out to where the bars' back lies a finger's breadth behind it (MOVES: rows.json "bones", written by take-figure.py, which reads it here), and the renderer moves
# a choice's bones before the springs go. So the cape lies over the bag or the skirt when there is one and hangs straight when there is none. (A choice that another one hides whole, as a poncho
# does the bag and a trench coat the skirt, moves nothing: figure.rs.)
# The elbows' bars hang on bones too, at the elbows (a place of None: the parent's own joint). Without a poncho they stay there and push the cape out when an arm swings back. A poncho lies over
# the cape and over the arms, so nothing has to keep the elbows in, and pushed out the cape came through the poncho's back in a run: the poncho moves them up to the shoulder and to the front.
# It also pulls the cape itself nearer to the back, where there is only a thin sleeved top under a poncho: the roots of its three chains and the bars behind the chest, the waist and the seat all go
# forward by the same 3 cm. Otherwise its folds came out over the poncho's hem as soon as an arm drew the poncho to the front (an arrival).
BONES = {"chestBar": ("chest", (0.0, 0.955, -0.010)), "spineBar": ("spine", (0.0, 0.850, -0.008)), "hipsBar": ("hips", (0.0, 0.745, -0.020)),
         "bagBall": ("spine", (0.0, 0.850, -0.015)), "skirtBall": ("hips", (0.0, 0.710, 0.0)), "leftElbowBall": ("leftUpperArm", None), "rightElbowBall": ("rightUpperArm", None)}
MOVES = {"bag:satchel": {"bagBall": (0.0, 0.0, -0.125)}, "bottom:skirt": {"skirtBall": (0.0, -0.120, -0.150)},
         "outfit:dress": {"skirtBall": (0.0, -0.120, -0.150)}, "outfit:pirate": {"skirtBall": (0.0, -0.120, -0.150)},      # (merge 3: they hang on the skirt's bones and flare like it)
         "top:poncho": {"leftElbowBall": (-0.200, 0.0, 0.150), "rightElbowBall": (0.200, 0.0, 0.150), "chestBar": (0.0, 0.0, 0.030), "spineBar": (0.0, 0.0, 0.030), "hipsBar": (0.0, 0.0, 0.030),
                        "swCapeR0": (0.0, 0.0, 0.030), "swCapeM0": (0.0, 0.0, 0.030), "swCapeL0": (0.0, 0.0, 0.030)}}
BAG = ((0.055, -0.045), 0.100, 0.19)      # the bars' heights over and under the bone, their radius, half their length
FLARE = ((0.100, -0.100), 0.095, 0.19)
def extend(R):
    """the bones of this file's garments that are no sway joints, at the end of the rig (called by sway.extend)"""
    for n, (p, at) in BONES.items(): R.J[n] = (p, (R.rest[R.idx[p]] + (0.0 if at is None else R.R[p].T @ (np.array(at) - R.M[p]))).astype(F32))
_bar = lambda bone, y, z, r, x0=-0.16, x1=0.16: (bone, "capsule", (x0, y, z), (x1, y, z), r)            # a shape that lies across the figure
# the back as the thickest top makes it, down to the seat, each shape as wide as the cape, so that its side chains lie on it too when the figure bends down
# (the cape's joints at rest are put clear of it by their hit radius, _clear)
# (all but the first hang on bones of their own, so that a poncho can move them: see BONES)
BACK = [_bar("upperChest", 1.085, -0.030, 0.096), _bar("chestBar", 0.955, -0.010, 0.122), _bar("spineBar", 0.850, -0.008, 0.126), _bar("hipsBar", 0.745, -0.020, 0.134), _bar("hipsBar", 0.680, -0.030, 0.128)]
def _back(B): return [(n, k, a, b, r + (A(B, 0.0, 0.009) if n == "hipsBar" else 0.0)) for n, k, a, b, r in BACK]   # (the second body's seat: C_SEAT)
# and one very large shape on the hips, whose back is an almost flat wall behind the whole figure: however fast the figure turns or drops, the cape stays behind it, so
# no elbow, hip or seat comes out through it
WALL = ("hipsBar", "capsule", (-0.30, 0.800, 1.872), (0.30, 0.800, 1.872), 2.0)
S_JOINTS = 4
def _front(B):
    """what the striped end lies on: the front of the thickest tops (puffer, hoodie) at the heights of its joints, so that no top comes through it when it hangs plumb"""
    ys = _stripe_line(B)[1:]; hit = np.linspace(*KIND["stripe"][3], S_JOINTS)[1:]; r = 0.100; L = []
    for (x, y, z), h in zip(ys, hit): L.append(_bar("upperChest" if y > 1.02 else "chest" if y > 0.92 else "spine" if y > 0.82 else "hips", y, z - 0.0025 - h - r, r, -0.03, 0.13))
    a, b = L[1], L[2]; L.append(_bar("spine", (a[2][1] + b[2][1]) / 2, (a[2][2] + b[2][2]) / 2, r, -0.03, 0.13)); return L
def _stripe_line(B):
    """the joints of the striped end's chain, down its middle"""
    G = _tail(B); mid = G[G.shape[0] // 2]; return [[S_X, float(y), float(np.interp(-y, -mid[:, 1], mid[:, 2]))] for y in np.linspace(S_TOP, S_Y1 + 0.004, S_JOINTS)]
def _clear(B, p, hit, slack=0.004):
    """the point moved straight back until it is outside every collider of the back by its hit radius and a little more (the second body's hips reach farther back)"""
    p = np.array(p, np.float64)
    for _ in range(200):
        d = min(np.linalg.norm(p - (np.array(a) + np.clip((p - a) @ (np.array(b) - a) / ((np.array(b) - a) @ (np.array(b) - a)), 0, 1) * (np.array(b) - a))) - r for _n, _k, a, b, r in _back(B))
        if d >= hit + slack: break
        p[2] -= 0.001
    return [float(x) for x in p]
def colliders(R, B):
    """collider lists of this file's garments, as sway.colliders: (bone, shape, a, b, radius) in the modelled pose; a bone None is the figure's root (the floor)"""
    M = {n: np.array(R.M[n], np.float64) for n in R.M}; G = {}
    G["back"] = [*_back(B), WALL]; G["front"] = _front(B)
    # for the striped end: bars across the thighs, as wide as the leg and up to the middle, so that the end lies on a thigh that comes up and cannot slip in between the two
    G["limbs"] = []
    for sd, m in (("left", 1), ("right", -1)):
        h, k = M[sd + "UpperLeg"], M[sd + "LowerLeg"]
        for t in S_THIGH[0]: q = h + t * (k - h); G["limbs"].append(_bar(sd + "UpperLeg", q[1], q[2], S_THIGH[1], *sorted((m * 0.01, q[0] + m * 0.07))))
    # for the cape: thighs, lower legs and shoes as bars across, wider than the leg, so that a heel that kicks back takes the whole width of the cloth there with it
    # and not only the chain that happens to be behind it
    G["heels"] = []
    for sd, m in (("left", 1), ("right", -1)):
        k, f = M[sd + "LowerLeg"], M[sd + "Foot"]
        for bone, p, r in ((sd + "UpperLeg", M[sd + "UpperLeg"] + 0.62 * (k - M[sd + "UpperLeg"]), 0.088), (sd + "LowerLeg", k, 0.074), (sd + "LowerLeg", k + 0.38 * (f - k), 0.074), (sd + "LowerLeg", k + 0.76 * (f - k), 0.074),
                           (sd + "Foot", np.array([f[0], 0.055, -0.040]), 0.060), (sd + "Foot", np.array([f[0], 0.050, 0.040]), 0.056), (sd + "Toes", np.array([f[0], 0.045, 0.115]), 0.050)):
            G["heels"].append(_bar(bone, p[1], p[2], r, *sorted((p[0] - m * 0.10, p[0] + m * 0.10))))
    # the elbows: a bar across at each, that goes with the upper arm, for an arm that swings back under the cape
    G["arms"] = [_bar(sd + "ElbowBall", float(M[sd + "LowerArm"][1]) + 0.01, float(M[sd + "LowerArm"][2]), 0.055, *sorted((float(M[sd + "LowerArm"][0]) + m * 0.02, float(M[sd + "LowerArm"][0]) - m * 0.16))) for sd, m in (("left", 1), ("right", -1))]
    # the floor: the largest capsule a file may hold (radius 2), lying under the figure from front to back; its top is 2 cm under the floor, so that a joint with its hit radius comes to rest one or two centimetres over it
    G["floor"] = [(None, "capsule", (0.0, -2.020, 0.8), (0.0, -2.020, -1.6), 2.0)]
    for g, n, (ys, r, w) in (("bag", "bagBall", BAG), ("flare", "skirtBall", FLARE)): G[g] = [_bar(n, BONES[n][1][1] + y, BONES[n][1][2], r, -w, w) for y in ys]
    return G
def _wide(B, y):
    """half the width that the cape's chains share out among them at a height"""
    a = B.b["sh_x"] + 0.052; return a + (A(B, *C_XT) - a) * np.clip((C_YB + 0.02 - y) / (C_YB + 0.02 - C_YT), 0, 1) ** 1.12
def _own(B, i, arc):
    """the cape's share of chain i, and how far along the chain a point is: both read from the place of the cloth's middle that the point belongs to, so that the outside
    and the lining move alike. Across the width the share goes over smoothly from one chain to the next, over the whole way between them"""
    P, D = _flat(B, 0), _flat(B, 2); y = P[:, 1]; u = np.clip(P[:, 0] / _wide(B, y), C_CHAINS[0], C_CHAINS[-1]); w = np.abs(u - C_CHAINS[i]) / (C_CHAINS[1] - C_CHAINS[0])
    g = step(1.0, 0.0, w) * (D[:, 1] <= 0); al = np.interp(-y, -np.array([*C_YS, C_YT]), arc)
    def f(v): h = _home(B, v); return g[h], al[h]
    return f
def chains(B, D, Chain, have):
    """the spring chains of this file's garments that the build holds"""
    CH = []
    if have("scarf:stripes"): CH.append(Chain("swStripe", "stripe", "scarf:stripes", "upperChest", _stripe_line(B), ramp=(0.0, 0.03)))
    if have("scarf:cape"):
        G, _n, Dg = _cape(B)[0]; us = Dg[:, 0, 0]; hit = np.linspace(*KIND["cape"][3], 5)
        for i, (nm, u) in enumerate(zip(("R", "", "L"), C_CHAINS)):                                              # u < 0 is the figure's right
            z0 = float(np.interp(u, us, G[:, C_NB - 1, 2])); F = np.cos(3 * np.pi * u); pts = []
            for j, y in enumerate((*C_YS, C_YT)): q = (C_YB - y) / (C_YB - C_YT); pts.append(_clear(B, [u * float(_wide(B, y)), y, z0 - C_LEAN * (C_YB - y) - float(_seat(B, y)) - 0.033 * q ** 1.15 * F], hit[j]))
            arc = np.concatenate([[0], np.cumsum(np.linalg.norm(np.diff(np.array(pts), axis=0), axis=1))])
            CH.append(Chain("swCape" + (nm or "M"), "cape", "scarf:cape", "upperChest", pts, ramp=(0.0, 0.08), own=_own(B, i, arc)))
    return CH

# ---------------------------------------------------------------- the satchel, with a cape
def satchel(B):
    """gear.py's satchel, to the point as it is there; only the part of its strap that lies under a cape (over the right shoulder and down the back) is a zone of its own, that the cape hides"""
    it = gear.satchel(B); st = it.pieces.pop(); mesh = st.mesh(); v, n, t = mesh; far = _under(B, v[t].mean(1)); near = np.unique(t[~far])
    for k, slot in ((~far, st.slot), (far, st.slot + "|under")):
        use, inv = np.unique(t[k], return_inverse=True); m = (v[use], n[use], inv.reshape(-1, 3).astype(np.int32)); it.pieces.append(Piece(None, slot, st.kind, 0, *ALL, mesh=(lambda m=m: m), parts=st.parts))
        if k is far: it.pieces[-1].once = (~np.isin(use, near)).astype(np.float64)          # the points on the cut are doubled: they count once in the baked shade, which stays as it is without the cut
    return it
def _under(B, p):
    """whether a place on the satchel's strap lies under the cape's cloth, a finger's breadth in from its front edge"""
    Sr = _cape(B)[2][0]; e = Sr[:, -1].astype(np.float64); q = p.astype(np.float64); d = np.linalg.norm(q[:, None] - e[None], axis=2).min(1)
    return (q[:, 2] < -0.05) & (q[:, 0] < 0.16) | (q[:, 0] < -0.03) & (d > 0.02) & (q[:, 1] > 1.10) & (q[:, 2] < np.interp(q[:, 0], e[:, 0][np.argsort(e[:, 0])], e[:, 2][np.argsort(e[:, 0])]))

# Hats: a cap, a beanie, a bucket hat. One size each. A hat hugs the skull and ends on the hat line (hair.py: one plane round the head, the same for every hat), and the hair
# that would be under it is not drawn: every hair is cut along that line into the part "under", which every hat hides (hair.HAT_HIDES), and the rest. So no hat is blown up
# to hold a hair, and its edge sits level on every hair. A bun and puffs are under the hat (not drawn). A pony tail and the top of a plait are a part of their own, "out"
# (hair.HAT_OUT): the cap has an opening at the back, over its strap, and they come through it; the beanie and the bucket hat have none and hide that part (the tail is then
# not there, the plait comes out from under the hat's edge). A hat that hides a tail also carries the hair of the back of the head at rest, the mesh "hat:<kind>/nape": it is
# not made here but by hair.split(), from the hair itself (the top of hair.py says why).
# The shapes are meshes made column by column round the head, not distance functions: seams, ribs and stitch lines lie on the mesh's own rows and columns, so they stay
# crisp with few triangles. Only what can be seen is made: the outside, and the under side of the edge.
# A worn hat hides the headphones (the hat sits where their band would), the glasses stay.
import numpy as np
from sdf import *
from wear import *
import hair

ZONE = "fit"                                     # every hat's cloth is the mesh "hat:<kind>/fit": one zone (hair.HATZ)
def ray(az, el):
    """unit vectors: az degrees from the face (+ to the figure's left), el degrees over the head's middle"""
    a, e = np.radians(az), np.radians(el); return np.stack(np.broadcast_arrays(np.sin(a) * np.cos(e), np.sin(e), np.cos(a) * np.cos(e)), -1).astype(F32)
class Head:
    """the skull as a hat sees it: distances from the head's middle along rays, and the hat line on a surface that lies `off` outside the skull"""
    def __init__(s, B): s.B, s.C = B, B.head.C
    def far(s, az, el):
        d = ray(az, el); return hair.skull_far(s.B, d.reshape(-1, 3)).reshape(d.shape[:-1])
    def line(s, az, off=0.0, up=0.0):
        """degrees over the middle at which the surface skull + off (a number, or a function of az and el) is `up` metres over the hat line"""
        az = np.asarray(az, float); e = np.full(az.shape, 6.0)
        for _ in range(14):
            r = s.far(az, e) + (off(az, e) if callable(off) else off); e = np.degrees(np.arcsin(np.clip((hair.hat_y(r * np.cos(np.radians(e)) * np.cos(np.radians(az))) + up) / r, -0.9, 0.95)))
        return e
    def at(s, az, el, off=0.0): return s.C + ray(az, el) * np.asarray(s.far(az, el) + off)[..., None]

def grid(P, tone=1.0, closed=True, face=None):
    """a surface through a grid of points P (columns, rows, 3): (points, normals, triangles, tone). closed: the last column joins the first. A row that is one point in every
    column (the top of a dome) becomes one point. face: points -> vectors, the side the surface is seen from. Normals are smooth over the whole grid (a sharp edge is two grids)."""
    P = np.asarray(P, np.float64); m, k = P.shape[:2]; T = np.broadcast_to(np.asarray(tone, np.float64), (m, k)).copy()
    du = (np.roll(P, -1, 0) - np.roll(P, 1, 0)) if closed else np.gradient(P, axis=0); dv = np.gradient(P, axis=1); N = np.cross(du, dv); pole = [j for j in range(k) if np.abs(P[:, j] - P[0, j]).max() < 1e-7]
    for j in pole: N[:, j] = N[:, j + 1 if j == 0 else j - 1].sum(0)
    N /= np.maximum(np.linalg.norm(N, axis=2), 1e-12)[:, :, None]
    if face is not None and np.einsum("ijk,ijk->", N, face(P)) < 0: N = -N
    idx = np.arange(m * k).reshape(m, k)
    for j in pole: idx[:, j] = idx[0, j]
    a = np.concatenate([idx, idx[:1]]) if closed else idx; q = np.stack([a[:-1, :-1], a[1:, :-1], a[1:, 1:], a[:-1, 1:]], -1).reshape(-1, 4); t = np.concatenate([q[:, [0, 1, 2]], q[:, [0, 2, 3]]])
    t = t[(t[:, 0] != t[:, 1]) & (t[:, 1] != t[:, 2]) & (t[:, 0] != t[:, 2])]; v, n = P.reshape(-1, 3), N.reshape(-1, 3)
    fn = np.cross(v[t[:, 1]] - v[t[:, 0]], v[t[:, 2]] - v[t[:, 0]]); bad = np.einsum("ij,ij->i", fn, n[t].sum(1)) < 0; t[bad] = t[bad][:, ::-1]
    used = np.unique(t); mp = np.full(len(v), -1); mp[used] = np.arange(len(used)); return v[used].astype(F32), n[used].astype(F32), mp[t].astype(np.int32), T.reshape(-1)[used].astype(F32)
def join(parts):
    v, n, t, tn, b = [], [], [], [], 0
    for a, c, d, e in parts: v.append(a); n.append(c); t.append(d + b); tn.append(e); b += len(a)
    return np.concatenate(v), np.concatenate(n), np.concatenate(t), np.concatenate(tn)
def piece(slot, parts):
    v, n, t, tn = join(parts); return Piece(None, slot + "|" + ZONE, "cloth", len(t), v.min(0), v.max(0), head="head", mesh=lambda: (v, n, t), tone=lambda p, nn: tn)
def blob(c, r, tall=1.0, cols=12, els=(-55, -15, 25, 60, 90), lump=None, tone=1.0):
    """a small round thing (a button, a pom): columns round its own upright axis, rows from below to its top. lump: (az, el) -> how much further out, in parts of r"""
    az = (np.arange(cols) * 360.0 / cols)[:, None]; el = np.array((-90,) + tuple(els), float)[None, :]; d = ray(az, el).astype(np.float64); k = np.broadcast_to(1 + (lump(az, el) if lump else 0.0), d.shape[:2])
    return grid(np.asarray(c, np.float64) + d * [r, r * tall, r] * k[:, :, None], np.broadcast_to(tone(az, el), d.shape[:2]) if callable(tone) else tone, face=lambda P: P - np.asarray(c, np.float64))
def outward(H): return lambda P: P - H.C
def down(P): return np.broadcast_to(np.array([0.0, -1.0, 0.0]), P.shape)
def hides(opening=False): return ["extra/" + z for z in dict.fromkeys([*hair.PHONES, *hair.BANDS])] + hair.HAT_HIDES + ([] if opening else hair.HAT_OUT)          # opening: at the back, where a tail or a plait comes out (the cap)

# ---------------------------------------------------------------- the cap: six panels, a button, a bill
def cap(B):
    H = Head(B); SEAM = np.arange(-180, 180, 60.0)
    def off(az, el):                             # the crown over the skull: a front that stands up straighter than the forehead, a round top a little over the head
        return 0.0140 + 0.0150 * step(84, 36, np.abs(az)) * bump(el, 37, 35) + 0.0045 * step(40, 90, el)
    az = np.sort(np.concatenate([SEAM + d for d in (-2.5, 0, 2.5, 10, 20, 30, 40, 50)])); seam = np.isin(az, SEAM)
    high = 0.0200 * step(72, 28, np.abs(az)); e0 = H.line(az, off, high)          # over the forehead the edge is higher than the hat line (no hair is there to hide): room for a bill that comes down without covering the brows
    el = e0[:, None] + (90 - e0[:, None]) * np.array([0, 0.06, 0.16, 0.30, 0.45, 0.60, 0.74, 0.86, 0.95, 1.0])[None, :]; A = np.broadcast_to(az[:, None], el.shape)
    fade = step(89, 74, el) * step(0.0, 0.05, (el - e0[:, None]) / 90)          # a seam: a shallow furrow and a darker line, gone at the button and at the edge
    crown = grid(H.at(A, el, off(A, el) - 0.0014 * seam[:, None] * fade), 1 - 0.42 * seam[:, None] * fade, face=outward(H))
    # the opening at the back, over the strap: a half-moon, 104 mm wide (this head is 1.6 times a real one's size; at 66 mm it read as an upright pill), as high as the tie of a tail sits (hair.py: the tail's tie is 34 degrees over the middle, the plait's 30).
    # A tail or a plait comes out through it (hair.leaves()); in it lies hair, a low cushion in the hair's colour that belongs to the cap (the hair that is under a hat is not drawn)
    eb = float(H.line(np.array([180.0]), off)[0]); rb = float(H.far(180.0, 20.0)) + 0.0140; W, Y0 = 0.052, 0.013; Y1 = float(np.radians(34.0 - eb)) * rb + 0.008
    def arch(x, y): ya = Y1 - W; return np.minimum(y - Y0, np.where(y < ya, W - np.abs(x), W - np.hypot(x, y - ya)))          # > 0 in the opening: metres inside its edge. x: to the side, y: up the back of the head from the hat line
    def hole(p): q = np.asarray(p, np.float64) - H.C; r = np.linalg.norm(q, axis=1); return np.where(q[:, 2] < 0, arch(q[:, 0], (np.degrees(np.arcsin(np.clip(q[:, 1] / r, -1, 1))) - eb) * np.pi / 180 * rb), -1.0)
    (cv, cn, ctn), ct, cs = hair.slice_([np.asarray(x, np.float64) for x in (crown[0], crown[1], crown[3])], crown[2].astype(np.int64), hole); n0 = len(crown[0]); ct = ct[cs[ct].mean(1) < 0]; ctn[n0:] *= 0.80
    e = np.concatenate([ct[:, [0, 1]], ct[:, [1, 2]], ct[:, [2, 0]]]); e = e[(e >= n0).all(1)]; rim, ei = np.unique(e, return_inverse=True); ei = ei.reshape(-1, 2); pr = cv[rim]; g = np.stack([hole(pr + d) - hole(pr - d) for d in np.eye(3) * 0.0005], 1); g /= np.maximum(np.linalg.norm(g, axis=1), 1e-12)[:, None]
    used = np.unique(ct); m = np.full(len(cv), -1); m[used] = np.arange(len(used)); crown = (cv[used].astype(F32), cn[used].astype(F32), m[ct].astype(np.int32), ctn[used].astype(F32))
    wv = np.concatenate([pr, pr - (pr - H.C) / np.linalg.norm(pr - H.C, axis=1)[:, None] * 0.0040]); k = len(pr); wt = np.concatenate([np.stack([ei[:, 0], ei[:, 1], ei[:, 1] + k], 1), np.stack([ei[:, 0], ei[:, 1] + k, ei[:, 0] + k], 1)]); wn = np.concatenate([g, g])
    fn = np.cross(wv[wt[:, 1]] - wv[wt[:, 0]], wv[wt[:, 2]] - wv[wt[:, 0]]); bad = np.einsum("ij,ij->i", fn, wn[wt].sum(1)) < 0; wt[bad] = wt[bad][:, ::-1]; wall = (wv.astype(F32), wn.astype(F32), wt.astype(np.int32), np.full(len(wv), 0.60, F32))          # the cloth's thickness round the opening
    px, py = np.meshgrid(np.linspace(-W - 0.008, W + 0.008, 11), np.linspace(Y0 - 0.008, Y1 + 0.008, 11), indexing="ij"); pe = eb + np.degrees(py / rb); pin = arch(px, py); po = 0.0100 + 0.0055 * step(0.0, 0.012, pin)
    pa = 180.0 + np.degrees(np.arcsin(np.clip(px / ((H.far(180.0 + 0 * pe, pe) + po) * np.cos(np.radians(pe))), -1, 1))); cush = grid(H.at(pa, pe, po), 0.60 + 0.40 * step(-0.002, 0.010, pin), closed=False, face=outward(H))
    cushion = Piece(None, "hair|" + ZONE, "hair", len(cush[2]), cush[0].min(0), cush[0].max(0), head="head", mesh=lambda: cush[:3], tone=lambda p, nn: cush[3], uv=lambda v, t: (np.arange(len(v)), t, hair.cap_uv(B, v).astype(F32)))
    edge = grid(np.stack([H.at(az, e0, off(az, e0)), H.at(az, H.line(az, 0.0005, high), 0.0005)], 1), 0.72, face=down)                     # the under side of the edge, in to the skin
    top = H.C + V(0, 1, 0) * (float(H.far(0.0, 90.0)) + float(off(0.0, 90.0))); button = blob(top - V(0, 0.002, 0), 0.0125, 0.62, 10, (-20, 20, 55, 90))
    # the bill: a stiff sheet bent like a piece of a pipe that points forward and a little down. It leaves the crown where the pipe meets it: round the front of the head from
    # temple to temple, so that from the front it is a wide flat crescent under the crown
    ef = float(e0[np.argmin(np.abs(az))]); F = H.at(0.0, ef, float(off(0.0, ef))) - H.C; zF, yF = float(F[2]), float(F[1]) + 0.0040; XA, LONG, DROP, BEND = 0.150, 0.112, np.tan(np.radians(24.0)), 1.68
    def y_(x, z): return yF - DROP * (z - zF) - BEND * x * x
    def gap(x, z):                               # < 0 inside the crown
        q = np.stack([x, y_(x, z), z], -1); r = np.linalg.norm(q, axis=-1); a_, e_ = np.degrees(np.arctan2(q[..., 0], q[..., 2])), np.degrees(np.arcsin(np.clip(q[..., 1] / r, -1, 1))); return r - H.far(a_, e_) - off(a_, e_)
    x = XA * np.sin(np.linspace(-1, 1, 21) * np.pi / 2); lo, hi = np.full(len(x), -0.06), np.full(len(x), zF + 0.03)
    for _ in range(30): mid = (lo + hi) / 2; k = gap(x, mid) < 0; lo = np.where(k, mid, lo); hi = np.where(k, hi, mid)
    zr = (lo + hi) / 2; zb = float(zr[0]) + 0.012
    zf = zb + (zF + LONG - zb) * (1 - np.abs(x / XA) ** 2.5) ** (1 / 2.5)
    z = (zr - 0.004)[:, None] + (zf - zr + 0.004)[:, None] * np.linspace(0, 1, 7)[None, :]; X = np.broadcast_to(x[:, None], z.shape); v, n, t = sheet(H.C + np.stack([X, y_(X, z), z], -1), np.linspace(0.0095, 0.0140, 7))          # thicker towards its front edge: from the front, 160 px high, the bill with its edge is a band of 3 px (it was 2, and in a dark second colour the cap read as a plain dome)
    bill = (v, n, t, np.where(n[:, 1] < -0.3, 0.80, 1.0).astype(F32))
    return Item("hat:cap", [piece("hat", [crown, edge, wall]), piece("hat2", [bill, button]), cushion], hides(True))

# ---------------------------------------------------------------- the beanie: knitted, a wide turned-up cuff, a pom
RIBS = 22                                        # round the head; a rib is four columns of the mesh: its back is wide and flat, the furrow narrow
def beanie(B):
    H = Head(B); P_ = 360.0 / RIBS; ph = np.array((-0.20, 0.20, 0.43, 0.57)); az = (np.arange(RIBS)[:, None] * P_ - 180 + ph[None, :] * P_).ravel(); back = np.tile(ph < 0.3, RIBS)[:, None]          # back: on a rib, else in a furrow
    CUFF, TALL = 0.0105, 0.068                   # how far the cuff stands off the crown, and its height
    def off(a, e): return 0.0120 + 0.0175 * bump(e, 62, 50) + 0.0060 * step(55, 90, e) + 0.0300 * np.maximum(ray(a, e) @ ray(180.0, 52.0), 0) ** 5          # full and round over the head, a little taller than it, and the top leans back
    cu = lambda d: (lambda a, e: off(a, e) + CUFF + d); e0 = H.line(az, cu(0.0))[:, None]; e1 = H.line(az, cu(0.0), TALL)[:, None]; A = az[:, None]; rows, tones = [], []
    def row(el, o, amp, dark, k=1.0): el = np.broadcast_to(el, A.shape); rows.append(H.at(A, el, o(A, el) + amp * (back - 0.5))[:, 0]); tones.append(k * (1 - dark * (1 - back))[:, 0])
    row(H.line(az, 0.0005)[:, None], lambda a, e: 0.0005 + 0 * a, 0.0, 0.0, 0.7)                                                                   # under the cuff, at the skin
    row(e0 - 0.4, cu(-0.0075), 0.0010, 0.20, 0.8); row(e0 + (e1 - e0) * 0.07, cu(-0.0015), 0.0036, 0.36)                                            # the fold below: round
    for k in (0.30, 0.55, 0.80): row(e0 + (e1 - e0) * k, cu(0.0), 0.0040, 0.40)                                                                      # the cuff's wall: chunky ribs
    row(e1 - (e1 - e0) * 0.04, cu(-0.0010), 0.0036, 0.38); row(e1 + (e1 - e0) * 0.03, cu(-0.0085), 0.0016, 0.30, 0.8)                               # its upper edge, and in to the crown
    for k in (0.10, 0.24, 0.40, 0.56, 0.71, 0.84, 0.94): row(e1 + (90 - e1) * k, off, 0.0022 * float(step(1.0, 0.72, k)), 0.26 * float(step(1.0, 0.60, k)))      # the crown: softer ribs that run out at the top
    rows.append(np.broadcast_to(H.at(0.0, 90.0, float(off(0.0, 90.0))), (len(az), 3))); tones.append(np.ones(len(az)))
    knit = grid(np.stack(rows, 1), np.stack(tones, 1), face=outward(H))
    c = H.C + ray(180.0, 76.0) * (float(H.far(180.0, 76.0)) + float(off(180.0, 76.0)) + 0.036)                                                    # the pom: on the top where it leans back, a quarter of the head wide, tufted
    fluff = lambda a, e: (0.62 * np.cos(np.radians(a) * 5 + np.radians(e) * 2) * np.cos(np.radians(e) * 4) + 0.38 * np.cos(np.radians(a) * 9 - np.radians(e) * 3) * np.cos(np.radians(e) * 7)) * np.cos(np.radians(e)) ** 0.5
    pom = blob(c, 0.0490, 1.0, 20, (-66, -44, -22, 0, 22, 44, 66, 90), lump=lambda a, e: 0.11 * fluff(a, e), tone=lambda a, e: 0.87 + 0.13 * fluff(a, e))
    return Item("hat:beanie", [piece("hat", [knit]), piece("hat2", [pom])], hides())

# ---------------------------------------------------------------- the bucket hat: a soft crown, a band, a brim that slopes down all round
def bucket(B):
    H = Head(B); az = np.arange(-180, 180, 7.5); A1 = az[:, None]
    def off(a, e): return 0.0135 + 0.0165 * bump(e, 46, 40)                                          # the crown: sides that stand off the head, round shoulders and a low, nearly flat top (the first pass's look)
    e0 = H.line(az, off)[:, None]; el = e0 + (90 - e0) * np.array([0, 0.05, 0.13, 0.24, 0.38, 0.53, 0.68, 0.82, 0.93, 1.0])[None, :]; A = np.broadcast_to(A1, el.shape); crown = grid(H.at(A, el, off(A, el)), 1.0, face=outward(H))
    # the brim: from the crown at the hat line outwards and down, a centimetre thick, its under side seen from below; it falls in soft waves, and less than the cut of the hair under it does (hair.fall: every hair's cut falls at least as hair.HAT_FALL says), so no hair comes through it
    wide = 0.054 + 0.008 * step(110, 180, np.abs(az)); fall = 0.78 * (1 + 0.12 * np.cos(4 * np.radians(az))); R0 = H.at(az, e0[:, 0], off(az, e0[:, 0])) - H.C; rho0 = np.hypot(R0[:, 0], R0[:, 2]); u = np.stack([np.sin(np.radians(az)), 0 * az, np.cos(np.radians(az))], 1)
    def ring_(d, dy): rho = rho0 + d; return H.C + u * rho[:, None] + np.array([0, 1.0, 0]) * (hair.hat_y(rho * u[:, 2]) + 0.0050 - fall * d + dy)[:, None]
    TOP = (0.14, 0.30, 0.34, 0.38, 0.60, 0.64, 0.68, 0.92); rows = [ring_(-0.004 + 0 * wide, 0.0)] + [ring_(wide * k, 0.0) for k in TOP]                                          # the upper side, with two lines of stitching
    rows += [ring_(wide + 0.0030, -0.0030), ring_(wide + 0.0030, -0.0075), ring_(wide * 0.97, -0.0105), ring_(wide * 0.5, -0.0105), ring_(0 * wide, -0.0105), H.at(az, H.line(az, 0.0005, -0.0050), 0.0005)]          # round the edge, the under side, in to the skin
    shade = np.array([1, 1, 1, 0.78, 1, 1, 0.78, 1, 1, 1, 0.95, 0.85, 0.80, 0.76, 0.70])
    brim = grid(np.stack(rows, 1), shade[None, :], face=lambda P: (np.arange(P.shape[1]) <= len(TOP))[None, :, None] * np.array([0.0, 1.0, 0.0]))
    # the band: a flat ribbon round the foot of the crown, in the second colour
    b0 = H.line(az, off, 0.0065)[:, None]; b1 = H.line(az, off, 0.0290)[:, None]; bo = lambda d: (lambda a, e: off(a, e) + d)
    band = grid(np.stack([H.at(A1, e, bo(d)(A1, e))[:, 0] for e, d in ((b0 - 0.5, 0.0), (b0, 0.0042), (b0 + (b1 - b0) * 0.5, 0.0046), (b1, 0.0042), (b1 + 0.5, 0.0))], 1), np.array([0.85, 1, 1, 1, 0.9])[None, :], face=outward(H))
    return Item("hat:bucket", [piece("hat", [crown, brim]), piece("hat2", [band])], hides())

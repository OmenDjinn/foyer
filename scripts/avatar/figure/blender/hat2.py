# Hats that belong to a costume, and two for a party: a space helmet, a pirate's tricorn, a ninja's hood, a crown, a party hat. Made like the three in hat.py (meshes made column by
# column, one zone "fit", the same hat line, the headphones hidden); what is different about each is said at its function. Colours: "hat" follows the row "Hat color" and "hat2" its second
# colour, as on every hat; three colours that must stay what they are have slots of their own: "hat3" is the gold (a crown, a visor, a badge), "hat4" the white of the space helmet, "hat5" the red of the crown's jewels, which stands off from the gold beside a hat of any colour (post.py COL).
import numpy as np
from sdf import *
from wear import *
import hair
from hat import ZONE, Head, blob, down, grid, hides, join, outward, ray
from body import EYE_Y
from rig import SHAPE, DY

def part(slot, parts, kind="cloth", weigh=None):
    """hat.piece(), but of any material (kind "shoe" is the shiniest there is: the helmet's shell, metal, jewels) and, with weigh, not all on the head's bone"""
    v, n, t, tn = join(parts); return Piece(None, slot + "|" + ZONE, kind, len(t), v.min(0), v.max(0), head="head", weigh=weigh, mesh=lambda: (v, n, t), tone=lambda p, nn: tn)
def bald():
    """what a hat hides that leaves no hair to be seen: every hair with all its parts, by their whole names. (Not the word "hair/out": a hat that says that is given the hair of the back
    of the head, "nape", by hair.split(), and here there must be none.)"""
    return hides(True) + ["hair:" + n for n in hair.ALL_HAIR] + ["hair:tail/out", "hair:braid/out", "hair/low"]
def pipe(pts, r, cols=8, tone=1.0, ends=True):
    """a round bar along points: pts (n, 3), r a number or one per point; ends: closed with a point"""
    P = np.asarray(pts, np.float64); r = np.broadcast_to(np.asarray(r, np.float64), len(P)); T = np.gradient(P, axis=0); T /= np.linalg.norm(T, axis=1)[:, None]
    u = np.cross(T[0], [0.0, 0.0, 1.0] if abs(T[0][2]) < 0.8 else [1.0, 0.0, 0.0]); rows = []
    for p, t, q in zip(P, T, r): u = u - t * (u @ t); u /= np.linalg.norm(u); w = np.cross(t, u); a = np.arange(cols) * 2 * np.pi / cols; rows.append(p + q * (np.cos(a)[:, None] * u + np.sin(a)[:, None] * w))
    if ends: rows = [np.broadcast_to(P[0], (cols, 3))] + rows + [np.broadcast_to(P[-1], (cols, 3))]
    mid = np.concatenate([P[:1], P, P[-1:]]) if ends else P
    return grid(np.stack(rows, 1), tone, face=lambda Q: Q - mid[None])
def disc(c, axis, rings, cols=16, tone=1.0):
    """a flat round thing on an axis: rings = (metres along the axis, radius) from its foot to its top (the last radius 0)"""
    c = np.asarray(c, np.float64); ax = np.asarray(axis, np.float64) / np.linalg.norm(axis); u = np.cross(ax, [0.0, 1.0, 0.0] if abs(ax[1]) < 0.8 else [0.0, 0.0, 1.0]); u /= np.linalg.norm(u); w = np.cross(ax, u); a = np.arange(cols) * 2 * np.pi / cols
    d = np.cos(a)[:, None] * u + np.sin(a)[:, None] * w; P = np.stack([c + ax * h + d * r for h, r in rings], 1); return grid(P, tone, face=lambda Q: (Q - c) + ax * 0.02)

def slim(f):
    """a distance f to the skin, but to the skin that every shape of the face leaves: what is inside the usual face and also inside the "long" one, whose jaw is a centimetre further in and whose
    chin is narrower (its numbers: SHAPES in post.py; that they fit is looked at for every shape in check.py, special_hats)"""
    move = {"shapeChin": ((0.82, 1, 1.04), (0, -0.0120, 0.002)), "shapeJawLeft": ((1, 1, 1), (-0.0110, 0.0020, 0)), "shapeJawRight": ((1, 1, 1), (0.0110, 0.0020, 0)), "shapeCheekLeft": ((1, 1, 1), (-0.0040, 0.0020, 0)), "shapeCheekRight": ((1, 1, 1), (0.0040, 0.0020, 0))}
    def g(q):
        q = np.asarray(q, F32); p = q
        for _ in range(4):                       # from the moved skin back to the usual one
            K = np.stack([step(r1, r0, norm(p - (np.array(c, F32) + V(0, DY, 0)))) for _, c, r0, r1 in SHAPE.values()], 1); K /= np.maximum(K.sum(1), 1.0)[:, None]; d = np.zeros_like(p)
            for i, (k, (place, *_)) in enumerate(SHAPE.items()):
                if k in move: d += K[:, i:i + 1] * ((p - (np.array(place, F32) + V(0, DY, 0))) * (np.array(move[k][0], F32) - 1) + np.array(move[k][1], F32))
            p = (q - d).astype(F32)
        return np.maximum(f(q), f(p))
    return g

# ---------------------------------------------------------------- the space helmet: a white shell with a big opening, a thick rim, a gold visor pushed up over it
def helmet(B):
    """The renderer draws nothing see-through, so there is no glass: the face is in an open front, and the visor is up. The shell is a rounded box round the head (room for the ears, the glasses
    and every beard); a padded lining goes from the opening to the skin, so that no bare scalp and no ear is seen past the face. A collar of its own closes it below: a hard ring that turns
    with the head and lies on the astronaut's neck ring, and a soft sleeve from the ring down the neck, into whatever is worn."""
    M = np.array([0.0, 1.448, -0.006]); RX, RZ, SQ = 0.224, 0.226, 2.45; RY = lambda dy: np.where(dy < 0, 0.2700, 0.262)          # (deeper below the middle than it is high above it: the chin of the "long" face)
    def shell(d, o=0.0):                         # the shell from its middle M along directions d, o metres outside it
        d = np.asarray(d, np.float64); d = d / np.linalg.norm(d, axis=-1, keepdims=True); r = (np.abs(d[..., 0] / RX) ** SQ + np.abs(d[..., 1] / RY(d[..., 1])) ** SQ + np.abs(d[..., 2] / RZ) ** SQ) ** (-1 / SQ); return M + d * (r + o)[..., None]
    # the opening, seen from the front: a rounded box; t = its columns
    m = 44; box = lambda w, h, y, q, t: (w * np.sign(np.sin(t)) * np.abs(np.sin(t)) ** (2 / q), y + h * np.sign(np.cos(t)) * np.abs(np.cos(t)) ** (2 / q))
    def front(x, y): z = np.full(len(x), 0.2); return np.stack([x, y, M[2] + RZ * np.maximum(1 - np.abs(x / RX) ** SQ - np.abs((y - M[1]) / RY(y - M[1])) ** SQ, 0) ** (1 / SQ)], 1)
    W, Y, HH = 0.1500, 1.3845, 0.1480; f = np.linspace(0, 2 * np.pi, 2001); x, y = box(W, HH, Y, 2.9, f); s = np.append(0, np.cumsum(np.hypot(np.diff(x), np.diff(y)))); t = np.interp(np.arange(m) * s[-1] / m, s, f); p0 = front(*box(W, HH, Y, 2.9, t)); d0 = (p0 - M) / np.linalg.norm(p0 - M, axis=1)[:, None]; back = np.array([0.0, 0.10, -1.0]); back /= np.linalg.norm(back)
    ang = np.arccos(np.clip(d0 @ back, -1, 1)); s = np.array([0.0, 0.05, 0.115, 0.19, 0.27, 0.355, 0.44, 0.53, 0.62, 0.71, 0.80, 0.89, 0.95, 1.0])
    slerp = lambda k: (np.sin((1 - k) * ang)[:, None] * d0 + np.sin(k * ang)[:, None] * back) / np.sin(ang)[:, None]
    white = grid(np.stack([shell(slerp(k)) if k < 1 else np.broadcast_to(shell(back), (m, 3)) for k in s], 1), 1.0, face=lambda P: P - M)
    # the rim: a thick round bar on the edge
    n = np.stack([np.sign(p0[:, i] - M[i]) * np.abs((p0[:, i] - M[i]) / r) ** (SQ - 1) / r for i, r in enumerate((RX, RY(p0[:, 1] - M[1]), RZ))], 1); n /= np.linalg.norm(n, axis=1)[:, None]; tg = np.roll(p0, -1, 0) - np.roll(p0, 1, 0); tg /= np.linalg.norm(tg, axis=1)[:, None]
    b = np.cross(tg, n); b *= np.sign(b[0, 1]); R = 0.0165; ph = np.radians(np.array([-62, -25, 12, 50, 90, 130, 168, 205, 240]))          # 0 = away from the opening, along the shell; 90 = straight out; 180 = into the opening
    ring = lambda f, r=R: p0 - n * 0.002 - b * 0.004 + r * (np.cos(f) * b + np.sin(f) * n); rim = grid(np.stack([ring(f) for f in ph], 1), 1.0, face=lambda P: P - (p0 - n * 0.002 - b * 0.004)[:, None])
    # the lining: from the rim to the skin, and in under it as far as the skin of every shape of the face goes back (toe): at the jaw that is further in, where a "long" face still has skin
    x1, y1 = box(0.1330, 0.1440, 1.3710, 2.6, t); q = np.stack([x1, y1, np.full(m, 0.26)], 1).astype(F32); z = np.full(m, 0.26)
    for _ in range(60): q[:, 2] = z; z = np.maximum(z - np.minimum(B.head(q, ears=False), B.neck(q)) * 0.8, -0.03)
    foot = np.stack([x1, y1, z - 0.014], 1); lip = ring(np.radians(215.0), R * 0.7); jaw = step(1.385, 1.330, y1); skin = slim(lambda q: np.minimum(B.head(q, ears=False), B.neck(q))); toe = np.stack([x1 * (1 - 0.30 * jaw), y1 + 0.012 * jaw, np.full(m, 0.26)], 1)
    for _ in range(80): toe[:, 2] = np.maximum(toe[:, 2] - skin(toe) * 0.7, -0.03)
    toe[:, 2] -= 0.012; toe = (foot - np.array([0.0, 0.0, 0.006])) * (1 - jaw[:, None]) + toe * jaw[:, None]
    pad = [lip, lip * 0.40 + foot * 0.60 + b * 0.004, foot, toe]; lining = grid(np.stack(pad, 1), np.array([0.80, 0.64, 0.50, 0.45])[None, :], face=lambda P: np.array([0.0, Y, 0.16]) - P)
    # the visor, up: a thick curved band that runs out in the hinges over the ears
    az = np.linspace(-85, 85, 19); k = np.abs(az) / 85; mid = 36.0 * (1 - k ** 2.6) + 3.0; half = 9.0 * (1 - k ** 3.0) + 5.0 - 1.5 * k ** 6; thin = 1 - 0.80 * step(0.74, 0.96, k)          # it runs out thin: at the hinge it is lower than the disc and ends inside it. Its edges go into the shell, whose flat pieces lie a little lower than its round
    def vis(e, o): return shell(ray(az, mid + e * half), o * thin)
    visor = grid(np.stack([vis(-1.0, -0.006), vis(-1.02, 0.0120), vis(-0.92, 0.0160), vis(-0.45, 0.0190), vis(-0.05, 0.0205), vis(0.22, 0.0205), vis(0.62, 0.0190), vis(0.93, 0.0150), vis(1.0, 0.0100), vis(1.0, -0.006)], 1), np.array([0.6, 0.72, 0.84, 0.80, 0.80, 1.0, 1.0, 0.86, 0.75, 0.7])[None, :], closed=False, face=lambda P: P - M)
    ears = [disc((sg * (RX - 0.010), 1.448, M[2]), (sg, 0, 0), ((0.0, 0.047), (0.018, 0.047), (0.0255, 0.040), (0.0265, 0.030), (0.0225, 0.026), (0.0225, 0.0)), 18, np.array([0.85, 1.0, 1.0, 0.95, 0.70, 0.88])[None, :]) for sg in (1, -1)]
    a0 = np.array([RX + 0.006, 1.486, M[2] - 0.010]); mast = pipe([a0, a0 + (0.010, 0.050, -0.006), a0 + (0.017, 0.118, -0.014)], (0.0085, 0.0066, 0.0050), 7, ends=False); ball = blob(a0 + (0.018, 0.126, -0.015), 0.0175, 1.0, 10, (-60, -20, 20, 60, 90))
    port = disc(shell(back) - back * 0.006, back, ((0.0, 0.043), (0.0120, 0.043), (0.0160, 0.036), (0.0120, 0.029), (0.0120, 0.0)), 14, np.array([0.8, 0.95, 1.0, 0.7, 0.88])[None, :])          # the air's way in, at the back: a round port over the point where the shell's columns meet
    # the collar: a hard ring under the shell (it turns with the head, so it is level and round), and the soft sleeve from it down round the neck
    c = np.array([0.0, 1.2190, -0.0150]); collar = disc(c - (0, 0.030, 0), (0, 1, 0), ((0.002, 0.086), (0.0, 0.098), (0.004, 0.1085), (0.0145, 0.1120), (0.026, 0.1090), (0.034, 0.098), (0.034, 0.0)), 24, np.array([0.55, 0.72, 0.95, 1.0, 0.95, 0.8, 0.6])[None, :])
    u = np.radians(np.arange(24) * 15.0); hem = 1.1760 - np.where(np.cos(u) > 0, 0.0580, 0.0360) * np.cos(u) ** 2; ys = [np.full(24, 1.2040), np.full(24, 1.1935)] + [1.1860 * (1 - k) + (hem + e) * k for k, e in ((0.0, 0), (0.5, 0), (1.0, 0), (1.0, 0.0010))]
    line = lambda y, r: np.stack([r * 1.02 * np.sin(u), y, -0.022 - 0.10 * (1.19 - y) + r * 0.96 * np.cos(u)], 1)
    def near(y, o):                              # how far out the skin is at the height y, and o more: the sleeve lies close on the neck, inside every collar, and goes down behind the edge of the tee
        r = np.full(24, 0.25)
        for _ in range(80): q = line(y, r).astype(F32); r = np.maximum(r - smin(B.trunk(q), B.neck(q), 0.03) * 0.8, 0.04)
        return r + o
    rr = [np.full(24, 0.090)] + [near(y, o) for y, o in zip(ys[1:], (0.0130, 0.0017, 0.0015, 0.0015, -0.0020))]
    soft = grid(np.stack([line(y, r) for y, r in zip(ys, rr)], 1), np.array([0.45, 0.5, 0.62, 0.78, 0.78, 0.5])[None, :], face=lambda P: P - np.array([0, 0, -0.022]) - P * [0, 1, 0])
    def bellows(v):                              # the sleeve's top is in the hard ring and turns with it; the rest is the neck's
        v = v.astype(F32); k = step(1.1900, 1.2025, v[:, 1])[:, None]; return B.rig.top4(k * B.weights(v, "head") + (1 - k) * B.weights(v))
    return Item("hat:helmet", [part("hat4", [white], "shoe"), part("hat", [rim, lining]), part("hat3", [visor], "shoe"), part("hat2", ears + [mast, ball, port, collar], "shoe"), part("hat2", [soft], weigh=bellows)], bald())

# ---------------------------------------------------------------- the tricorn: a low crown, a brim turned up on three sides, light braid along its edge, a gold badge
def tricorn(B):
    """The brim is one sheet that leaves the crown at the hat line, runs out flat and is folded up: into three walls that stand close to the crown, and three corners (front, back left, back right)
    where it runs out in a point. In the plan its edge is the straight line from a corner to the round of the crown, so a corner is a corner at any size."""
    H = Head(B); D = np.array([0, 3, 7, 12, 18, 25, 33, 41, 50]); third = np.concatenate([-D[:0:-1], D]); az = np.sort(np.concatenate([(c + third + 180) % 360 - 180 for c in (0, 120, 240)] + [np.array([60.0, -60.0, -180.0])])); rd = np.where(np.abs(az) < 60, 9.0, 3.0); dl = np.hypot(np.abs((az + 60) % 120 - 60), rd) - rd / 2          # degrees to the nearest corner, the very point of it rounded: the front one, which is looked at, wider
    def off(a, e): return 0.0130 + 0.0150 * bump(e, 44, 40) * 0.5
    A1 = az[:, None]; e0 = H.line(az, off)[:, None]; el = e0 + (90 - e0) * np.array([0, 0.10, 0.26, 0.45, 0.66, 0.86, 1.0])[None, :]; A = np.broadcast_to(A1, el.shape); crown = grid(H.at(A, el, off(A, el)), np.array([0.6, 0.75, 0.9, 1, 1, 1, 1])[None, :], face=outward(H))
    F0 = H.at(az, e0[:, 0], off(az, e0[:, 0])) - H.C; rho0 = np.hypot(F0[:, 0], F0[:, 2]); u = np.stack([np.sin(np.radians(az)), 0 * az, np.cos(np.radians(az))], 1)
    def plan(corner, side):                      # metres from the head's axis: a corner `corner` out, straight from there to where it touches the crown + side
        r = rho0 + side; a = np.degrees(np.arccos(np.clip(r / corner, -1, 1))); return np.where(dl < a, r / np.cos(np.radians(np.maximum(a - dl, 0))), r)
    TIP = np.where(np.abs(az) < 60, 0.300, 0.312); k = step(46, 6, dl); fold, edge = plan(TIP - 0.034, 0.0170), plan(TIP, 0.0340); hi = 0.1360 - 0.0780 * step(48, 0, dl); lo = 0.0140 * k
    def at(rho, y): return H.C + u * rho[:, None] + np.array([0, 1.0, 0]) * (hair.hat_y(np.minimum(rho, 0.20) * u[:, 2]) + y)[:, None]
    T = 0.0070; w = lambda s, o: at(fold + (edge - fold) * s + o, lo + (hi - lo) * s)          # a point of the wall, s from the fold to the edge, o outside its inner side
    rows = [H.at(az, H.line(az, 0.0005, -0.0040), 0.0005), at(rho0 + 0.004, 0 * az - 0.0040), at(rho0 + (fold - rho0) * 0.60, lo * 0.35 - 0.0050), at(fold - 0.002, lo - 0.0045), at(fold + 0.0068, lo + 0.0035), w(0.45, T), w(0.97, T), w(1.0, T * 0.5), w(0.97, 0.0), w(0.60, 0.0), w(0.18, 0.0), at(fold - 0.006, lo + 0.0035), at(rho0 - 0.003, lo * 0.3 + 0.0035)]
    brim = grid(np.stack(rows, 1), np.array([0.6, 0.72, 0.80, 0.88, 0.94, 1, 1, 1, 0.95, 0.85, 0.70, 0.60, 0.55])[None, :], face=lambda P: np.where((np.arange(P.shape[1]) < 4)[None, :, None], np.array([0.0, -1.0, 0.0]), np.where((np.arange(P.shape[1]) < 7)[None, :, None], u[:, None], 0 * u[:, None])))
    q = 0.0165 / np.maximum(hi - lo, 0.02); o = 0.0024; ys = lambda s, d, up=0.0: at(fold + (edge - fold) * s + d, lo + (hi - lo) * s + up)
    trim = grid(np.stack([ys(1 - q, T), ys(1 - q * 0.94, T + o), ys(1 - q * 0.45, T + o * 1.2), ys(1.0, T + o, 0.0004), ys(1.0, T * 0.5, 0.0034), ys(1.0, -o, 0.0004), ys(1 - q * 0.45, -o * 1.2), ys(1 - q * 0.94, -o), ys(1 - q, 0.0)], 1), np.array([0.85, 1, 1, 1, 1, 1, 1, 0.95, 0.8])[None, :], face=lambda P: P - ys(1 - q * 0.5, T * 0.5)[:, None])
    # the badge: a gold button on a pleated rosette, on the wall over the left eye
    i = int(np.argmin(np.abs(az - 41))); c = (w(0.50, T)[i]); ax = np.cross(w(0.5, T)[i + 1] - w(0.5, T)[i - 1], w(0.9, T)[i] - w(0.1, T)[i]); ax *= np.sign(ax @ u[i]); ax /= np.linalg.norm(ax)
    ro = disc(c, ax, ((-0.004, 0.0285), (0.0040, 0.0285), (0.0060, 0.0240), (0.0050, 0.0)), 16, np.where(np.arange(16)[:, None] % 2 == 0, 1.0, 0.80)); bt = disc(c + ax * 0.0045, ax, ((0.0, 0.0165), (0.0045, 0.0150), (0.0080, 0.0095), (0.0092, 0.0)), 12)
    return Item("hat:tricorn", [part("hat", [crown, brim]), part("hat2", [trim, ro]), part("hat3", [bt], "shoe")], hides())

def with_chin(B):
    """the skin's own weights, but what hangs up to 2 cm under the chin and the jaw is wholly the head's, as their skin is: when the head nods (sit, sneeze, doze) the chin takes the cloth along and does not come through it"""
    def w(v):
        v = v.astype(F32); k = 0.018 * step(-0.03, 0.02, v[:, 2]); return B.rig.weights(v, lambda q: smin(B.trunk(q), B.neck(q), 0.03), B.arm_hand, B.leg, None, True, lambda q: B.head.skull(q) - k)
    return w
# ---------------------------------------------------------------- the ninja's hood: cloth round the whole head and the neck, an eye band free, a headband knotted at the back
def ninja(B):
    """Two cloths: one round the skull down to the brows, one round the neck, the mouth and the nose. They meet at the sides, over the ears. The cloth lies close on the head, over the nose too, and has
    the skin's own weights (the bones of the face's shape included), so a long nose or a square jaw is under it and not through it. Beards and mouths are pictures on the skin: under the cloth."""
    H = Head(B); C = H.C.astype(np.float64); D = np.array([0, 9, 18, 27, 36, 44, 51, 57, 62, 68, 78, 90, 103, 117, 131, 145, 158, 170]); az = np.concatenate([-D[:0:-1], D, [180.0]]); m = len(az); a = np.radians(az); u = np.stack([np.sin(a), 0 * a, np.cos(a)], 1)
    AX = lambda y: np.interp(y, [1.10, 1.20, 1.30, 1.42], [-0.036, -0.030, -0.018, -0.010])          # the axis the rows go round: the neck's below, the head's above
    def surf(q): q = q.astype(F32); return np.minimum(B.head(q, ears=True), B.neck(q))
    def out(y, surf=surf):                       # how far the skin is from the axis at the height y (one per column), from outside
        y = np.broadcast_to(np.asarray(y, np.float64), m); r = np.full(m, 0.26)
        for _ in range(70): r = np.maximum(r - surf(np.stack([u[:, 0] * r, y, AX(y) + u[:, 2] * r], 1)) * 0.75, 0.02)
        return r
    def soft(r, n=2):                            # cloth does not follow an ear or a nostril: over the hollows, and rounded
        for _ in range(n): r = np.maximum(r, 0.25 * np.roll(r, 1) + 0.5 * r + 0.25 * np.roll(r, -1))
        return r
    def round_(r):                               # stretched round the head: straight from ear to temple and from ear to nape (the hull of the ring in the plan)
        i, j, k = np.meshgrid(*[np.arange(m)] * 3, indexing="ij"); w = lambda p, q: np.radians((az[q] - az[p]) % 360); A, B_ = w(j, i), w(i, k); ok = (A + B_ < 3.0) & (A > 0) & (B_ > 0)
        return np.maximum(r, np.where(ok, r[j] * r[k] * np.sin(A + B_) / np.maximum(r[j] * np.sin(A) + r[k] * np.sin(B_), 1e-6), 0).max((1, 2)))
    def tight(y, s):                             # stretched up and down: straight from one high point to the next, over the hollows (columns, rows)
        d = np.maximum(y[:, None, :] - y[:, :, None], 1e-6); t = (y[:, None, None, :] - y[:, :, None, None]) / d[..., None]; o = np.arange(y.shape[1]); ok = (o[:, None, None] < o[None, None, :]) & (o[None, None, :] < o[None, :, None])
        return np.maximum(s, np.where(ok, s[:, :, None, None] * (1 - t) + s[:, None, :, None] * t, -1).max((1, 2)))
    at = lambda y, r: np.stack([u[:, 0] * r, np.broadcast_to(y, m), AX(np.broadcast_to(y, m)) + u[:, 2] * r], 1)
    # the eye band: free from the upper side of the nose to the brows, closing towards the ears
    gap = step(66, 40, np.abs(az)) ** 0.75; LOW, TOP, SEAM = EYE_Y - 0.0310, EYE_Y + 0.0640, EYE_Y - 0.0020
    y_lo = SEAM + 0.012 * (1 - gap) + (LOW - SEAM) * gap - 0.004 * step(20, 0, np.abs(az)); y_hi = SEAM - 0.012 * (1 - gap) + (TOP - SEAM) * gap - 0.0120 * step(56, 112, np.abs(az))          # at the sides and the back the upper cloth falls over the lower one
    # the lower cloth, from inside the collar up to the band
    ys = np.array([1.118, 1.136, 1.156, 1.176, 1.196, 1.216, 1.238, 1.262, 1.290, 1.320, 1.350, 1.378]); base = np.stack([soft(out(y)) for y in ys], 1); base[:, 3:7] = np.maximum(base[:, 3:7], base[:, 2:3] + (base[:, 7:8] - base[:, 2:3]) * np.array([0.10, 0.30, 0.56, 0.80])[None, :])          # under the chin it hangs from the chin to the neck
    for j in (3, 4, 5): base[:, j] = np.maximum(base[:, j], np.minimum(soft(out(ys[j], lambda q: B.skin(q.astype(F32))), 1) - 0.0030, 0.0610))          # where the neck widens to the shoulders the cloth lies on it, up to a collar's width
    for j, w in ((3, [0, 1, 0, 1, 4, 7.5, 10.5, 12]), (4, [0, 0, 9, 7, 6.5, 7, 7.5, 8.5]), (5, [0, 0, 4, 5, 5, 5, 5, 5])): base[:, j] = np.maximum(base[:, j], out(ys[j]) + 0.001 * np.interp(np.abs(az), [40, 60, 80, 100, 120, 140, 160, 180], w))          # from the ears to the nape it falls loosely over the neck, and over the stand collar of the ninja's own suit (9 to 15 mm off the skin there), and goes in under that fold (the row at 1.156 lies nearly as high as the fold there: whatever collar stands under it is met squarely, in one clean line)
    fr = step(100, 30, np.abs(az)); rows, tones = [], []
    for j, y in enumerate(ys):
        yy = np.minimum(y, y_lo - 0.016 * (1 + (len(ys) - 1 - j) * 0.35)) if y > 1.30 else np.full(m, y) + 0.014 * (j == 2) * step(60, 100, np.abs(az)); r = base[:, j] if y <= 1.30 else soft(out(yy)); f = np.sin(2 * np.pi * (yy * 21 + np.abs(az) / 100.0)); w = step(1.19, 1.25, y)
        tuck = step(0.066, 0.034, y_lo - yy) * (1 - gap); rows.append(at(yy, r + (0.0060 + 0.0035 * w + 0.0022 * f * (0.4 + 0.6 * w)) * (1 - tuck) + 0.0045 * tuck)); tones.append(0.93 + 0.07 * f)
    r1 = soft(out(y_lo), 3); O = 0.0100
    o = 0.0045 + (O - 0.0045) * gap; rows += [at(y_lo - 0.012, soft(out(y_lo - 0.012), 3) + o), at(y_lo - 0.003, r1 + o + 0.0030 * gap), at(y_lo + 0.0015, r1 + o + 0.0005 * gap), at(y_lo + 0.0005, r1 + 0.0030), at(y_lo - 0.010, r1 - 0.004)]; tones += [np.full(m, k) for k in (0.92, 1.0, 1.0, 0.72, 0.5)]          # its edge: a fold, and in to the skin
    G = np.stack(rows, 1); n = G.shape[1] - 2          # the cloth is made of flat pieces and the nose and the chin are not flat: every piece stays 4 mm off the skin, not only its corners
    for _ in range(14):
        E = np.roll(G, -1, 0); mids = [((G + E) / 2, ((0, 0), (1, 0))), ((G[:, :-1] + G[:, 1:]) / 2, ((0, 0), (0, 1))), ((G[:, :-1] + G[:, 1:] + E[:, :-1] + E[:, 1:]) / 4, ((0, 0), (1, 0), (0, 1), (1, 1)))]; push = np.zeros(G.shape[:2])
        for q, who in mids:
            d = np.maximum(0.0040 + 0.0012 * step(1.262, 1.240, q[..., 1]) * step(0.050, 0.070, q[..., 2]) * step(-0.008, -0.022, q[..., 0]) - surf(q.reshape(-1, 3)).reshape(q.shape[:2]), 0)          # (1.2 mm more at its right under the chin: the beard of a long face, whose chin is 12 mm lower, came 0.6 mm through there)
            for i, j in who: e = np.zeros_like(push); e[:, j:j + d.shape[1]] = np.roll(d, i, 0); push = np.maximum(push, e)
        push[:, n:] = 0; push[:, :3] = 0; G = G + u[:, None] * push[..., None] * 0.8
    y = G[:, 6:15, 1]; ax = AX(y) * u[:, 2:]; r = np.hypot(G[:, 6:15, 0], G[:, 6:15, 2] - AX(y)); r = tight(y, np.stack([r[:, 0]] + [round_(c) for c in r.T[1:]], 1) + ax) - ax; G[:, 6:15] = np.stack([at(y[:, j], r[:, j]) for j in range(9)], 1)          # from the chin to its edge it is stretched: from the tip of the nose straight to the chin and to the cheeks, and flat over the ears
    mask = grid(G, np.stack(tones, 1), face=lambda P: P - (np.array([0, 1.0, 0]) * P + np.array([0, 0, -0.02])))
    # the upper cloth: along rays from the head's middle
    dr = lambda e: ray(az, e)
    def far(e, tightly=True):
        d = dr(e).reshape(-1, 3); t = np.full(len(d), 0.26, F32)
        for _ in range(60): t = t - B.head((H.C + d * t[:, None]).astype(F32), ears=True) * 0.8
        t = soft(t.astype(np.float64), 3); return round_(t * np.cos(np.radians(e))) / np.cos(np.radians(e)) if tightly else t
    e = np.zeros(m)
    for _ in range(12): r = far(e) + O; e = np.degrees(np.arcsin(np.clip((y_hi - C[1]) / r, -0.9, 0.9)))
    P = lambda ee, o: C + dr(ee) * (far(ee) + o)[:, None]; rows = [C + dr(e + 2.5) * (far(e + 2.5, False) - 0.004)[:, None], P(e - 0.2, 0.0030), P(e - 0.5, O + 0.0010 + 0.0020 * (1 - gap)), P(e + 0.9, O + 0.0030)]; tones = [np.full(m, k) for k in (0.5, 0.72, 1.0, 1.0)]
    low = np.stack([np.interp(np.arange(1.30, 1.47, 0.004), g[:-2, 1], np.hypot(g[:-2, 0], g[:-2, 2] - AX(g[:-2, 1]))) for g in G]); low = np.max([np.roll(low, k, 1) for k in (-1, 0, 1)], 0); low = np.maximum(low, np.maximum(np.roll(low, 1, 0), np.roll(low, -1, 0)) - 0.006)          # how far out the lower cloth is (column, height): over the ears it bulges
    def over(p):                                 # where the upper cloth lies over the lower one: outside it
        r = np.array([np.interp(y, np.arange(1.30, 1.47, 0.004), l) for y, l in zip(p[:, 1], low)]); d = np.maximum(r + 0.0040 - np.hypot(p[:, 0], p[:, 2] - AX(p[:, 1])), 0) * step(0.4, 0.2, gap) * step(0.028, 0.008, p[:, 1] - y_lo); return p + u * d[:, None]
    for k in (0.06, 0.15, 0.26, 0.38, 0.50, 0.62, 0.74, 0.85, 0.94): ee = e + (90 - e) * k; f = np.sin(2 * np.pi * (ee / 26.0 - np.abs(az) / 120.0)) * step(1.0, 0.7, k); rows.append(P(ee, O + 0.0040 * step(0.1, 0.6, k) + 0.0018 * f)); tones.append(0.95 + 0.05 * f)
    rows[2:6] = [over(p) for p in rows[2:6]]; g = np.stack(rows[3:7], 1); r = np.hypot(g[..., 0], g[..., 2] - C[2]); g = g + u[:, None] * (tight(g[..., 1], r) - r)[..., None]; rows[3:7] = list(g.transpose(1, 0, 2))          # flat from the headband down over the ears
    rows.append(np.broadcast_to(C + V(0, 1, 0) * (float(H.far(0.0, 90.0)) + O + 0.004), (m, 3))); tones.append(np.ones(m)); hood = grid(np.stack(rows, 1), np.stack(tones, 1), face=outward(H))
    # the headband over it, a little lower at the back, with a knot and two short ends
    yb = lambda up: 1.5070 - 0.034 * step(30, 180, np.abs(az)) + up
    def eb(y):
        g = np.zeros(m)
        for _ in range(12): r = far(g) + O + 0.005; g = np.degrees(np.arcsin(np.clip((y - C[1]) / r, -0.9, 0.9)))
        return g
    g0, g1 = eb(yb(-0.0165)), eb(yb(0.0165)); g = np.stack(rows[3:-1], 1); r = np.hypot(g[..., 0], g[..., 2] - C[2])
    def on(p, o): return p + u * np.maximum(np.array([np.interp(q[1], y[:, 1], x) for q, y, x in zip(p, g, r)]) + o - np.hypot(p[:, 0], p[:, 2] - C[2]), 0)[:, None]          # it lies on the cloth, also where that is stretched over the ears
    band = grid(np.stack([P(g0, O), on(P(g0, O + 0.0062), 0.0055), on(P((g0 + g1) / 2, O + 0.0074), 0.0067), on(P(g1, O + 0.0062), 0.0055), P(g1, O)], 1), np.array([0.8, 1, 0.95, 1, 0.85])[None, :], face=outward(H))
    K = P((g0 + g1) / 2, O + 0.012)[-1]; knot = blob(K, 0.0235, 0.86, 10, (-50, -10, 30, 65, 90), tone=0.92)
    def tail(sg, L, lean, out_):                 # a flat strip that falls from the knot, widening to a slanted end
        s = np.linspace(0, 1, 6); mid = K + np.stack([sg * (0.006 + lean * s), -0.010 - L * s ** 1.15, -0.004 - out_ * np.sin(s * np.pi * 0.62)], 1); wd = 0.0110 + 0.0085 * s; X = np.linspace(-1, 1, 3)
        G = mid[None] + X[:, None, None] * wd[None, :, None] * np.array([0.93, 0.36 * sg, 0.10]); G[:, -1] += np.array([0, 1.0, 0]) * (X * sg * -0.012)[:, None]; v, n, t = sheet(np.ascontiguousarray(G), 0.0060); return v, n, t, np.ones(len(v), F32)
    return Item("hat:ninja", [part("hat", [mask, hood], weigh=with_chin(B)), part("hat2", [band, knot, tail(1, 0.135, 0.050, 0.044), tail(-1, 0.115, 0.034, 0.030)])], bald())

# ---------------------------------------------------------------- the crown: a gold band with eight points, jewels, pearls on the points, a velvet cap inside
def crown(B):
    H = Head(B); N = 8; per = 6; az = np.arange(N * per) * 360.0 / (N * per); ph = np.abs((az * N / 360.0 + 0.5) % 1 - 0.5) * 2          # 0 on a point, 1 between two
    def foot(a, e): return 0.0125 + 0 * a
    e0 = H.line(az, foot); F0 = H.at(az, e0, 0.0125) - H.C; rho0 = np.hypot(F0[:, 0], F0[:, 2]); u = np.stack([np.sin(np.radians(az)), 0 * az, np.cos(np.radians(az))], 1); LEAN = 0.15
    def at(y, o=0.0): y = np.broadcast_to(np.asarray(y, np.float64), az.shape); rho = rho0 + LEAN * np.maximum(y, 0) + o; return H.C + u * rho[:, None] + np.array([0, 1.0, 0]) * (hair.hat_y(rho0 * u[:, 2]) + y)[:, None]
    BAND, LOW, HIGH = 0.0460, 0.0560, 0.1080; top = LOW + (HIGH - LOW) * (1 - ph) ** 1.15; T = 0.0060
    rows = [(H.at(az, H.line(az, 0.0005, -0.0030), 0.0005), 0.6), (at(-0.0060, 0.001), 0.8), (at(-0.0050, T + 0.0020), 1), (at(0.0030, T + 0.0040), 1), (at(0.0090, T + 0.0015), 0.86), (at(0.0110, T), 0.95), (at(BAND - 0.0110, T), 0.95), (at(BAND - 0.0090, T + 0.0015), 0.86), (at(BAND - 0.0035, T + 0.0036), 1), (at(BAND + 0.0015, T + 0.0010), 0.88),
            (at(top - 0.004, T), 1), (at(top + 0.0010, T * 0.5), 1), (at(top - 0.004, 0.0), 0.9), (at(0.0340, 0.0), 0.6)]
    gold = grid(np.stack([r for r, _ in rows], 1), np.array([t for _, t in rows])[None, :] * (0.84 + 0.16 * (1 - ph) ** 0.7)[:, None], face=lambda P: np.where((np.arange(P.shape[1]) < 12)[None, :, None], u[:, None], 0 * u[:, None]))
    pearls = []; tips = np.where(ph < 1e-6)[0]
    for i in tips: pearls.append(blob(at(top + 0.0085, T * 0.5)[i], 0.0125, 1.0, 8, (-45, 0, 45, 90)))
    def gem(i, r, y): n = u[i] * 1.0 + np.array([0, -LEAN, 0]); return disc(at(y, T - 0.001)[i], n, ((0.0, r), (0.0035, r), (0.0085, r * 0.62), (0.0088, 0.0)), 8, np.array([0.8, 0.9, 1.0, 1.0])[None, :])
    mids = np.where(ph > 1 - 1e-6)[0]; ym = BAND * 0.5; jewels = [gem(i, 0.0128, ym) for i in tips]; pearls += [disc(at(ym, T - 0.001)[i], u[i], ((0.0, 0.0070), (0.0040, 0.0062), (0.0062, 0.0)), 7) for i in mids]
    # the velvet: from inside the band, puffed out between the points and drawn together at the top under a gold button
    ea = H.line(az, foot, 0.0320); A = az[:, None]; k = np.array([0, 0.07, 0.17, 0.30, 0.45, 0.60, 0.75, 0.88, 0.96, 1.0]); el = ea[:, None] + (90 - ea[:, None]) * k[None, :]; full = np.sin(np.pi * np.minimum(k * 1.12, 1)) ** 0.8
    fold = 1 - ph[:, None]; o = 0.0110 + 0.0230 * full[None, :] * (1 - 0.30 * fold ** 2); o = np.broadcast_to(o, el.shape).copy(); o[:, -1] = 0.0150; o[:, -2] = 0.0165; velvet = grid(H.at(np.broadcast_to(A, el.shape), el, o), 1 - 0.30 * fold ** 2 * full[None, :], face=outward(H))
    tp = H.C + V(0, 1, 0) * (float(H.far(0.0, 90.0)) + 0.0150); button = blob(tp + V(0, 0.004, 0), 0.0150, 0.8, 10, (-30, 20, 60, 90))
    return Item("hat:crown", [part("hat3", [gold, button], "shoe"), part("hat", [velvet]), part("hat5", jewels, "shoe"), part("hat2", pearls, "shoe")], hides())

# ---------------------------------------------------------------- the party hat: a paper cone with bold stripes and a pom, a thin elastic under the chin
def party(B):
    """It does not sit on the hat line and hides no hair: it stands on the head as such a cone does. Its foot goes down through the hair to the skull all round, so it cannot float; and the hair, which is
    nothing to six centimetres thick there, stands round it, so there is no edge of cut hair and no bald patch. Where the pom is, the picture decides (tests/avatar_figure.rs, avatar_frame_fits): straight up
    it would leave the picture at the top in the cheer, where the head goes back, and straight out to the side it would leave it at the side in the arrival, where the head leans over. Up, to one side and
    back there is the most room (TIP: the direction, and how far from the head's middle the pom's is). The width nothing limits, and a thin cone is only a spike in the hair on a small picture: so it is
    wide (FOOT: the middle of its foot on the skull, a little further forward than the pom so that more of it is seen from the front, and its size, degrees round that: 27 cm across), and it has only two
    stripes of each colour, of which two or three bands are seen. The foot is a ring on the skull, and every line of the cone goes straight from there to the tip."""
    C = Head(B).C.astype(np.float64); TIP, FOOT = (141.0, 53.0, 0.4785), (122.0, 48.0, 47.0); way = lambda az, el: (lambda d: d / np.linalg.norm(d))(ray(az, el).astype(np.float64).ravel()); ax = way(*FOOT[:2]); u = np.cross([0, 0, 1.0], ax); u /= np.linalg.norm(u); w = np.cross(ax, u)
    pom_at = C + way(*TIP[:2]) * TIP[2]; lean = pom_at - (C + ax * 0.13); lean /= np.linalg.norm(lean); top = pom_at + lean * 0.0040          # lean: the cone's own axis, from the middle of its foot
    SEC, IN, ROWS, TURN = 4, 5, 12, 270.0; parts = {0: [], 1: []}
    def skull(p): return B.head.skull(np.asarray(p, F32)).astype(np.float64)
    def foot(a):          # the ring: (..., 3) for angles round the axis
        th = np.radians(FOOT[2]); d = np.cos(th) * ax + np.sin(th) * (np.cos(a)[..., None] * u + np.sin(a)[..., None] * w); return C + d * (hair.skull_far(B, d.reshape(-1, 3)).astype(np.float64).reshape(np.shape(a)) + 0.0026)[..., None]
    for c in range(SEC):          # (it turns the way in which grid() cuts its fields along their shorter diagonal: the other way round the cone is a crumpled one)
        k = np.linspace(0.060, 1.0, ROWS); a = np.radians((c + np.linspace(0, 1, IN + 1)) * 360.0 / SEC)[:, None] + np.radians(TURN) * (1 - k)[None, :]; F = foot(a); P = top + (F - top) * k[None, :, None]
        nn = np.cross(foot(a + 0.02) - foot(a - 0.02), F - top); nn /= np.linalg.norm(nn, axis=-1)[..., None]; nn *= np.sign(((P - top - ((P - top) @ lean)[..., None] * lean) * nn).sum(-1))[..., None]
        v, n, t, tn = grid(P, 1.0, closed=False, face=lambda Q: Q - (top - lean * 0.12)); parts[c % 2].append((v, nn.reshape(-1, 3).astype(F32), t, tn))
    fluff = lambda a, e: np.cos(np.radians(a) * 5 + np.radians(e) * 2) * np.cos(np.radians(e) * 4) * np.cos(np.radians(e)) ** 0.5
    pom = blob(pom_at, 0.0360, 1.0, 14, (-66, -36, -8, 20, 48, 74, 90), lump=lambda a, e: 0.12 * fluff(a, e), tone=lambda a, e: 0.90 + 0.10 * fluff(a, e))
    # the elastic, on the skin (OVER: its middle), and where hair is over it, from the temples up, closer to it (LOW: the hair is 4 mm thick there at the least, and specks came through; the shortest cut is 0.7 mm, on that it is seen all the way): from inside the foot by the shortest way over the skull (as a taut one lies) down in front of the ears and under the chin; on the side the hat leans away from that way goes over the crown
    OVER, LOW = 0.0012, 0.0003; y = np.linspace(1.525, 1.260, 10); z0 = np.interp(y, [1.26, 1.36, 1.47, 1.50, 1.525], [0.040, 0.028, 0.026, 0.023, 0.016]); side = []
    for yy, zz in zip(y, z0):
        x = 0.25
        for _ in range(60): x = x - float(B.head(np.array([[x, yy, zz]], F32), ears=False)[0]) * 0.8
        side.append((x + float(np.interp(yy, [1.450, 1.480], [OVER, LOW])), yy, zz))
    def under(x, z):
        yy = 1.10
        for _ in range(60): yy = yy + float(B.head.skull(np.array([[x, yy, z]], F32))[0]) * 0.8
        return (x, yy - OVER, z)
    xs = side[-1][0]; low = [under(xs * f, 0.040 + 0.010 * (1 - f)) for f in (0.80, 0.55, 0.28, 0.0)]; L = side + low; R = [(-p[0], p[1], p[2]) for p in L[-2::-1]]
    def taut(p, n):          # n points from p (not with it) to 30 degrees from the middle of the hat's foot, which is well inside it
        d = np.asarray(p, np.float64) - C; d /= np.linalg.norm(d); all_ = np.arccos(d @ ax); q = ax - d * (d @ ax); q /= np.linalg.norm(q); g = np.linspace(0, all_ - np.radians(30.0), n + 1)[1:, None]; dd = d * np.cos(g) + q * np.sin(g); k = np.full(n, 0.30)
        for _ in range(60): k = k - skull(C + dd * k[:, None]) * 0.8
        return list(C + dd * (k + LOW)[:, None])
    full = np.array(taut(L[0], 3)[::-1] + L + R + taut(R[-1], 12)); band = pipe(full, 0.0026, 5, 0.9, ends=False)
    el = part("hat2", [band], weigh=with_chin(B))
    return Item("hat:party", [part("hat", parts[0]), part("hat2", parts[1] + [pom]), el], hides(True)[:-len(hair.HAT_HIDES)])

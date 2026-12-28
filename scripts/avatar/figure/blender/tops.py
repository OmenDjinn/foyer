# Tops: T-shirt, long sleeve, hoodie, jacket, shirt. All are offsets of the same body, so they fit both builds without hand work.
import numpy as np
from sdf import *
from wear import *

class Top:
    """body cloth plus sleeves. g: distance from the skin; hem: height of the lower edge; r: sleeve radii at shoulder, elbow, wrist;
    end: how far the sleeve goes (0..2, see along()); neck: (height of the opening's middle, its radius, how far its plane is tilted to the front);
    loose: how straight it falls from the chest; flare: how far it stands off at the hem; hips: the least half width, front and back at the hem, so that trousers stay inside"""
    def __init__(s, B, g, hem, r, end, neck=(1.156, 0.066, 0.36), flare=0.012, loose=0.55, hollow=True, puff=0.0, blouse=None, side=0.0, over=0.0, nape=0.98):
        b = B.b; y = np.array(B.loft.y); rx, zf, zb = (np.array(v) for v in (B.loft.rx, B.loft.zf, B.loft.zb))
        s.B, s.g, s.hem, s.r, s.end, s.hollow, s.puff, s.banded = B, g, hem, r, end, hollow, puff, blouse is not None; s.folds = Folds()
        i = B.loft.y.index(1.00); ch = y <= 0.99
        hang = lambda a, v: np.where(ch, np.maximum(a, a * (1 - loose) + v * loose), a)
        gg = g + flare * step(0.95, 0.70, y)
        if blouse: gg = gg + blouse[2] * bump(y, blouse[0], blouse[1])                       # cloth that hangs over a band
        bz = A(B, 0.0, 0.020); k = step(0.83, 0.76, y)
        hip = lambda a, v: np.maximum(a, (v + over) * k)
        s.L = Loft(B.loft.y, hip(hang(rx, rx[i] * 0.975 + side) + gg, A(B, 0.1635, 0.168)), hip(hang(zf, (zf[i] + bz) * 0.96) + gg, A(B, 0.118, 0.112)), hip(hang(zb, zb[i] * 0.97) + gg, A(B, 0.124, 0.132)),
                   n=[2.3] * 6 + [2.4] * 3 + [2.4, 2.3, 2.1, 2.0], cz=B.loft.cz, nb=[2.2] * 10 + [2.2, 2.1, 2.0])
        s.L.rx[-1], s.L.zf[-1], s.L.zb[-1] = s.L.rx[-1] * 0.55, s.L.zf[-1] * 0.6, s.L.zb[-1] * 0.75; s.L = Loft(s.L.y, s.L.rx, s.L.zf, s.L.zb, s.L.n, s.L.cz, s.L.nb)        # no stump under the neck: the opening has a clean edge
        s.nape = nape; s.ny, s.nr, s.ax = neck[0], neck[1], unit((0, 1, neck[2])); s.nc = V(0, neck[0], -0.034)
        s.front = 0.86; s.calm = None; s.parts = (lambda p: s.trunk(p), lambda p, sd: s.sleeve(p, sd), None) + (() if blouse else (lambda p: smin(B.trunk(p), B.neck(p), 0.03),))          # a loose hem follows a lifted thigh as the trousers under it do; cloth over a band stays with the band
    def trunk(s, p):
        B, b = s.B, s.B.b; d = s.L(p, 0.0, 0.50, 1.22, 0.02); q = mirror(p); r0, r1, h0, h1 = b["trap"]
        d = smin(d, cone(q, (0.026, h0 - 0.004, -0.032), (b["sh_x"] - 0.010, h1, -0.018), r0 + s.g * 0.8, r1 + s.g), 0.040)
        if b["bust"]: d = smin(d, B.bust(p, s.g * 0.7), 0.090)          # cloth: one broad form that bridges the middle
        if b["pec"]: d = smin(d, B.pec(p, s.g * 0.7), 0.060)
        return d
    def radius(s, t): return s.r[0] + (s.r[1] - s.r[0]) * t if t <= 1 else s.r[1] + (s.r[2] - s.r[1]) * (t - 1)
    def sleeve(s, p, sd):
        m = 1 if sd == "left" else -1; B = s.B
        S, E, H = B.arm_line(sd); u = unit(E - S); o = unit(V(m, 0, 0) - u * float(V(m, 0, 0) @ u))
        a = cone(p, S - u * 0.026 + V(-0.004 * m, -0.004, 0), E, s.r[0], s.r[1])
        a = smin(a, ell(p, S + o * 0.004 + u * 0.016, V(0.054, 0.064, 0.056) * (B.b["arm_r"][0] / 0.056) + s.g), 0.03)
        if s.end > 1.001: a = smin(a, cone(p, E, H, s.r[1], s.r[2]), 0.022)
        if s.puff: c, t = along(B, sd, s.end - 0.20); a = smin(a, ball(p, c, s.radius(s.end - 0.20) + s.puff), 0.04)
        c, t = along(B, sd, s.end); return smax(a, plane(p, c, t), 0.006)
    def smooth(s, p):
        d = s.trunk(p)
        for sd, _ in SIDES: d = smin(d, s.sleeve(p, sd), 0.024)
        return d
    def raw(s, p):
        f = s.folds(p)
        if s.calm is not None: f = f * s.calm(p)
        return s.smooth(p) - (f * step(s.hem + 0.034, s.hem + 0.075, p[:, 1]) if s.banded else f)          # nothing pushes through a waist band
    def hole(s, p, grow=0.0):
        """the neck opening: a tilted round hole (its distance, and the height over its plane)"""
        z = p[:, 2] + 0.034; h = (p - s.nc) @ s.ax; return np.sqrt(p[:, 0] ** 2 + (z * np.where(z > 0, s.front, s.nape)) ** 2) - s.nr - grow, h
    def __call__(s, p):
        d = s.raw(p)
        d = smax(d, s.hem_line(p) - p[:, 1], 0.007)
        o, h = s.hole(p); t = s.trunk(p)
        d = smax(d, -smax(o, -0.055 - h, 0.006), 0.006); d = smax(d, -np.maximum(t + 0.0105, -(h + 0.030)), 0.005)
        if s.hollow:                                        # arms and waist come out of a hole, not out of a lid
            for sd, _ in SIDES:
                c, t = along(s.B, sd, s.end); rr = s.radius(s.end) - 0.0085
                d = smax(d, -smax(cone(p, c - t * 0.06, c + t * 0.06, rr, rr), -(plane(p, c, t) + 0.018), 0.006), 0.004)
            d = smax(d, -np.maximum(s.L(p, -0.0095), p[:, 1] - s.hem - 0.016), 0.004)
        return d
    def hem_line(s, p): return s.hem + 0.0035 * np.sin(p[:, 0] * 23 + 0.6) + 0.004 * np.sin(p[:, 0] * 11 + 2.0 + np.where(p[:, 2] > 0, 0, 1.5)) - 0.05 * np.maximum(np.abs(p[:, 2]) - 0.08, 0)
    # ---- folds: rough points, put onto the surface
    def fold(s, pts, amp, w, e0=0.35, e1=0.65, both=False, lips=1.25):
        for m in ((1, -1) if both else (1,)): s.folds.add(snap(s.smooth, [(x * m, y, z) for x, y, z in pts]), amp, w, e0, e1, lips)
    def arm_fold(s, sd, t0, t1, a0, a1, amp, w, e0=0.4, e1=0.6):
        """a fold around the sleeve: from angle a0 to a1 (degrees; 0 = the inside of the elbow, 90 = the outer side), from t0 to t1 along the arm"""
        pts = []
        for k in np.linspace(0, 1, 5):
            c, t = along(s.B, sd, t0 + (t1 - t0) * k); m = 1 if sd == "left" else -1; f = unit(V(0, 0, 1) - t * float(t[2])); o = unit(np.cross(t, f)) * m; a = np.radians(a0 + (a1 - a0) * k); r = s.radius(t0 + (t1 - t0) * k); pts.append(c + (f * np.cos(a) - o * np.sin(a)) * r)
        s.folds.add(snap(s.smooth, pts), amp, w, e0, e1)
    def body_folds(s, k=1.0, waist=True):
        """what every top has: pulls from the armpits, the sag over the waist, folds down the back; not the same on both sides"""
        z = 0.12
        if s.B.b["bust"]:                                   # nothing on the bust or beside it: only low at the outer side
            s.fold([(.150, .962, z * .4), (.126, .930, z * .9), (.108, .892, z)], .0036 * k, .0150); s.fold([(-.150, .948, z * .3), (-.126, .912, z * .9), (-.110, .868, z)], .0036 * k, .0150)
        else:
            s.fold([(.150, .985, z * .5), (.122, .972, z), (.102, .950, z)], .0026 * k, .0150); s.fold([(-.150, .978, z * .5), (-.124, .958, z), (-.104, .928, z)], .0028 * k, .0155)
            s.fold([(.150, .940, z * .4), (.118, .908, z), (.088, .862, z)], .0042 * k, .0150); s.fold([(-.150, .925, z * .3), (-.124, .886, z), (-.104, .830, z)], .0046 * k, .0150)
        if waist:
            s.fold([(-.158, .826, .02), (-.110, .796, z), (-.040, .784, z)], .0076 * k, .0165); s.fold([(.158, .802, .01), (.112, .768, z), (.056, .752, z)], .0074 * k, .0165)
            s.fold([(-.160, .772, .01), (-.118, .744, z), (-.072, .734, z)], .0056 * k, .0150); s.fold([(.156, .846, .01), (.122, .824, z), (.080, .812, z)], .0050 * k, .0150)
            s.fold([(.156, .832, -.05), (.10, .796, -z), (.020, .786, -z)], .0076 * k, .0170); s.fold([(-.156, .818, -.05), (-.10, .776, -z), (-.030, .760, -z)], .0076 * k, .0170)
            s.fold([(.150, .768, -.05), (.095, .742, -z), (.040, .736, -z)], .0056 * k, .0150)
        s.fold([(.132, 1.030, -.09), (.090, .975, -z), (.060, .890, -z)], .0056 * k, .0170); s.fold([(-.132, 1.025, -.09), (-.085, .960, -z), (-.046, .870, -z)], .0056 * k, .0170)
        s.fold([(.145, .965, -.08), (.118, .910, -z), (.092, .846, -z)], .0050 * k, .0150)
    def cap_folds(s, k=1.0):
        """where the sleeve turns at the shoulder"""
        for sd, m in SIDES:
            j = 1.0 if m > 0 else 0.85
            s.arm_fold(sd, 0.38, 0.10, 150, 15, 0.0052 * k * j, 0.0135); s.arm_fold(sd, 0.56, 0.36, 180, 45, 0.0046 * k, 0.0125); s.arm_fold(sd, 0.24, 0.40, -150, -20, 0.0050 * k * j, 0.0135)
    def elbow_folds(s, k=1.0):
        for sd, m in SIDES:
            j = 0.0 if m > 0 else 0.03
            for t0, t1, a0, a1, am, w in ((.84, .78, -80, 70, .0066, .0125), (.97, 1.03, -95, 85, .0082, .0130), (1.13, 1.06, -70, 95, .0068, .0125), (1.30, 1.38, -60, 80, .0046, .0130), (.62, .72, -70, 70, .0046, .0150), (.93, 1.10, 120, 240, .0044, .0160)):
                s.arm_fold(sd, t0 + j, t1 + j, a0, a1, am * k, w)
    def wrist_folds(s, k=1.0):
        for sd, m in SIDES:
            for d, t, am in ((.34, .05, .0050), (.21, -.05, .0064), (.11, .03, .0054)):
                s.arm_fold(sd, s.end - d, s.end - d + t * m, -40, 150, am * k, 0.0105); s.arm_fold(sd, s.end - d + 0.03, s.end - d - t * m, 170, 330, am * k * 0.8, 0.0105)
    # ---- tone: how dark the cloth is: furrows darker, crests a little lighter; seams at the hem and at the sleeves' ends
    def tone(s, seam=0.016, w=0.0030, k=0.80, depth=0.28):
        L = np.linalg.norm(s.B.arm_line("left")[1] - s.B.arm_line("left")[0])
        def f(p, n):
            out = 0.88 + depth * np.clip(s.folds(p) / 0.0055, -1.3, 0.45)
            if seam:
                d = np.abs(p[:, 1] - s.hem_line(p) - seam); out = out * (1 - (1 - k) * np.exp(-(d / w) ** 2) * (p[:, 1] < s.hem + 0.06)); t = s.arm_t(p); out = out * (1 - (1 - k) * np.exp(-((t - s.end) * L + seam) ** 2 / w ** 2))
            return np.clip(out, 0.4, 1.0)
        return f
    # ---- pieces
    def main(s, slot="top", tris=6000, paint=(), tone=None, h=0.0042): return Piece(s, slot, "cloth", tris, ALL[0], ALL[1], h, parts=s.parts, paint=paint, tone=tone or s.tone())
    def on_body(s, y0, y1, slot="top2"):
        """a colour band around the body, not on the sleeves"""
        return (lambda p: np.where(s.trunk(p) - np.minimum(s.sleeve(p, "left"), s.sleeve(p, "right")) < 0.012, p[:, 1], -9.0), y0, y1, slot)
    def arm_t(s, p):
        out = np.full(len(p), -9.0, F32)
        for sd, m in SIDES:
            S, E, H = s.B.arm_line(sd); u, l = E - S, H - E; a = (p - S) @ u / float(u @ u); b = (p - E) @ l / float(l @ l)
            on = (p[:, 0] * m > 0) & (s.trunk(p) - s.sleeve(p, sd) > -0.004); out[on] = np.where(a < 1, a, np.maximum(1 + b, a * 0 + 0.9999))[on]
        return out
    def on_arms(s, t0, t1, slot="top2"):
        """a colour band around both sleeves; t as in along()"""
        return (s.arm_t, t0, t1, slot)
    def raglan(s, slot="top2"):
        """the whole sleeves up to the neck in another colour"""
        def f(p):
            q = mirror(p); S = s.B.rig.M["leftUpperArm"]; a, b = V(0.058, s.ny + 0.01, 0), V(S[0] - 0.024, S[1] - 0.090, 0); d = b - a; nrm = unit(V(-d[1], d[0], 0))
            return np.maximum(-smax(-((q - a) @ nrm), -(q[:, 1] - S[1] + 0.118) * 0.8, 0.030), s.trunk(p) - np.minimum(s.sleeve(p, "left"), s.sleeve(p, "right")) - 0.016)          # it passes under the armpit on the trunk's side, where the cloth does not stretch: all of the fold has the sleeve's colour
        return (f, 0.0, 9.0, slot)
    def ends(s, wide, slot="top2"):
        """the last bit of the sleeves in another colour (cut into the cloth, so its border follows every fold)"""
        def f(p):
            o = np.full(len(p), -FAR, F32)
            for sd, _ in SIDES: c, t = along(s.B, sd, s.end); o = np.maximum(o, np.minimum((p - c) @ t + wide, (s.trunk(p) - s.sleeve(p, sd) - 0.012)))
            return o
        return (f, 0.0, 9.0, slot)
    def rib(s, slot="top", tris=1300, wide=0.0165, thick=0.0040):
        """a knitted band around the neck opening: flat on the cloth, with a round edge that stands 3 to 4 mm over it"""
        def f(p):
            o, h = s.hole(p); return smax(np.sqrt(np.maximum(np.abs(s.raw(p) + 0.0010) - 0.0016, 0) ** 2 + np.maximum(np.abs(o - wide * 0.5 + 0.004) - wide * 0.5 + 0.003, 0) ** 2) - 0.0034, -0.10 - h, 0.004)
        return Piece(f, slot, "cloth", tris, s.nc - 0.15, s.nc + 0.15, 0.0020, parts=only_trunk, tone=lambda p, n: np.where(s.hole(p)[0] > wide - 0.0055, 0.84, 0.97).astype(F32))
    def band(s, half, slot="top2", tris=640, rib=0.0, over=0.0, back=0.0, deep=0.0, thick=0.0040):
        """a band around both sleeve ends; deep: how far it closes inwards"""
        def f(p):
            d = np.full(len(p), FAR, F32)
            for sd, _ in SIDES:
                c, t = along(s.B, sd, s.end); q = p - (c - t * back); h = q @ t; o = norm(q - h[:, None] * t)
                if rib: x = unit(np.cross(t, V(0, 0, 1))); z = np.cross(t, x); o = o - rib * np.cos(np.arctan2(q @ x, q @ z) * 20)
                d = np.minimum(d, np.sqrt(np.maximum(np.abs(o - s.radius(s.end) - over + deep) - thick - deep, 0) ** 2 + np.maximum(np.abs(h) - half * 0.5, 0) ** 2) - 0.0045)
            return d
        return Piece(f, slot, "cloth", tris, (-0.60, 0.50, -0.2), (0.60, 1.2, 0.3), 0.0035, parts=only_arm)
    def waist(s, h, slot="top2", tris=900, over=0.0055, rib=0.0):
        """a knitted band around the hem"""
        def f(p):
            o = s.L(p, over)
            if rib: o = o - rib * np.cos(np.arctan2(p[:, 0], p[:, 2]) * 46)
            d = smax(o, np.abs(p[:, 1] - s.hem - h * 0.5 + 0.004) - h * 0.5, 0.009)
            return smax(d, -s.L(p, over - 0.016), 0.004)
        return Piece(f, slot, "cloth", tris, (-0.3, s.hem - 0.04, -0.26), (0.3, s.hem + h + 0.03, 0.26), 0.0038, parts=only_trunk)

def sc(B, *r): return tuple(x * A(B, 1.0, 0.86) for x in r)

def nk(B, r): return r * A(B, 0.965, 0.90)
def tee(B):
    T = Top(B, 0.0110, 0.704, sc(B, 0.0575, 0.0530, 0), 0.60, (1.164, nk(B, 0.0625), 0.40), flare=A(B, 0.010, 0.006), loose=A(B, 0.70, 0.40))
    T.body_folds(1.35); T.cap_folds(1.2)
    return Item("top:tee", [T.main(tris=5200), T.rib(), T.band(0.014, "top", 360, over=-0.0032, back=0.0050, deep=0.001, thick=0.0020)], ["skin:torso", "skin:shoulders"], [dict(cell="peak", x=A(B, 0.060, 0.054), y=1.004, w=0.088, zone="own")])
def team(B):
    """a sports shirt with a number, bands at the sleeves and at the neck in the second colour"""
    T = Top(B, 0.0120, 0.700, sc(B, 0.0590, 0.0555, 0), 0.66, (1.162, nk(B, 0.0635), 0.40), flare=A(B, 0.012, 0.007), loose=A(B, 0.76, 0.46))
    T.body_folds(1.4); T.cap_folds(1.2)
    return Item("top:team", [T.main(tris=5600, paint=[T.ends(0.030)]), T.rib("top2"), T.band(0.014, "top2", 360, over=-0.0032, back=0.0050, deep=0.001, thick=0.0020)], ["skin:torso", "skin:shoulders"], [dict(cell="seven", y=0.965, w=0.170), dict(cell="seven", y=0.985, w=0.230, back=True)])

def longsleeve(B):
    """a baseball shirt: sleeves and bands in a second colour"""
    T = Top(B, 0.0115, 0.702, sc(B, 0.0560, 0.0500, 0.0375), 1.93, (1.164, nk(B, 0.0625), 0.40), flare=A(B, 0.010, 0.006), loose=A(B, 0.66, 0.38))
    T.body_folds(1.3); T.cap_folds(1.1); T.elbow_folds(1.15); T.wrist_folds(1.0)
    return Item("top:longsleeve", [T.main(tris=5800, paint=[T.raglan()]), T.rib("top2"), T.band(0.022, "top2", 520, over=-0.0020, deep=0.003)], SLEEVES + ["skin:torso"], [dict(cell="stripe", y=0.965, w=A(B, 0.190, 0.168), zone="own")])

def hoodie(B):
    """with a hood, a pocket in front and knitted bands"""
    g = 0.0175; T = Top(B, g, 0.716, sc(B, 0.0620, 0.0575, 0.0425), 1.90, (1.156, 0.0660 * A(B, 1.0, 0.92), 0.42), flare=0.010, loose=A(B, 0.80, 0.55), puff=0.007, blouse=(0.765, 0.055, 0.010))
    T.body_folds(1.45); T.cap_folds(1.4); T.elbow_folds(1.25); T.wrist_folds(1.3)
    T.calm = lambda p: 1 - step(0.135, 0.105, np.abs(p[:, 0])) * step(0.740, 0.765, p[:, 1]) * step(0.915, 0.885, p[:, 1]) * step(0.0, 0.04, p[:, 2])
    c0 = V(0, 1.176, -0.036); ax = unit((0, 1, 0.50)); sz = A(B, 0.97, 0.90)
    def hood(p):
        q = p - c0; h = q @ ax; f = q - h[:, None] * ax; r = norm(f); back = 0.5 - 0.5 * f[:, 2] / np.maximum(r, 1e-6); rr = (0.0165 + 0.0170 * back ** 1.5) * sz; R0 = (0.079 + 0.012 * back) * sz
        d = np.sqrt((r - R0) ** 2 + ((h - 0.012 * back) * 0.62) ** 2) - rr
        bag = smin(ell(p, (0, 1.134, -0.122), V(0.112, 0.056, 0.046) * sz, rot("x", 20)), ell(p, (0, 1.082, -0.140), V(0.084, 0.062, 0.034) * sz, rot("x", 8)), 0.05); bag = smin(bag, ell(p, (0, 1.040, -0.136), V(0.048, 0.050, 0.024) * sz, rot("x", 2)), 0.05)
        d = smin(d, bag, 0.034); d = smax(d, -(np.maximum(r - R0 + 0.004, np.abs(h - 0.03) - 0.03)), 0.010)
        # a hood that lies on the back: drapes that hang from the collar to its tip, and the seam in the middle
        ax_ = np.abs(p[:, 0]); k = step(1.165, 1.135, p[:, 1]) * step(1.000, 1.060, p[:, 1]) * step(-0.075, -0.115, p[:, 2])
        return d + k * (0.0032 * np.cos(np.arctan2(ax_, p[:, 1] - 0.985) * 17.0 - 0.6) - 0.0016 + 0.0036 * np.exp(-(ax_ / 0.0045) ** 2))
    def pocket(p):
        y = p[:, 1]; w = 0.104 - 0.040 * step(0.812, 0.880, y); d = T.raw(p) - 0.0080
        d = smax(smax(d, np.abs(p[:, 0]) - w, 0.005), np.abs(y - 0.820) - 0.062, 0.005); d = smax(d, 0.02 - p[:, 2], 0.004); return smax(d, -(T.raw(p) + 0.006), 0.003)
    def strings(p, ends=(0.975, 0.955)):
        d = np.full(len(p), FAR, F32)
        for m, l in zip((1, -1), ends): d = np.minimum(d, tube(p, snap(T.smooth, [(0.028 * m, 1.118, 0.06), (0.034 * m, 1.080, 0.09), (0.036 * m, max(1.030, l + 0.018), 0.11), (0.033 * m, l, 0.12)]) + V(0, 0, 0.003), (0.0044, 0.0044, 0.0044, 0.0062), 5, 0.04))
        return d
    z = (-0.32, 0.94, -0.32), (0.32, 1.32, 0.2)
    def cords(slot, tris, *ends): return Piece(lambda p: strings(p, *ends), slot, "cloth", tris, (-0.1, 0.9, 0.0), (0.1, 1.2, 0.25), 0.003, parts=only_trunk)
    it = Item("top:hoodie", [T.main(tris=4800), Piece(hood, "top", "cloth", 1200, *z, 0.0042, parts=only_trunk), Piece(pocket, "top", "cloth", 620, (-0.2, 0.7, 0.0), (0.2, 0.93, 0.25), 0.004, parts=only_trunk, tone=lambda p, n: np.where((np.abs(p[:, 0]) > 0.094 - 0.040 * step(0.812, 0.880, p[:, 1])) | (p[:, 1] > 0.872), 0.80, 0.94).astype(F32)),
                        cords("top2|long", 260), T.waist(0.044, "top", 760, 0.0045), T.band(0.044, "top", 620, over=-0.0050, deep=0.004)], SLEEVES + ["skin:torso"])
    it.short = cords("top2", 160, (1.052, 1.042)); return it          # the strings that stop over a print (prints.py)

def jacket(B):
    """an open bomber jacket over a plain shirt"""
    g = 0.0205; T = Top(B, g, 0.724, sc(B, 0.0640, 0.0595, 0.0435), 1.90, (1.164, 0.0690 * A(B, 1.0, 0.92), 0.40), flare=0.010, loose=A(B, 0.80, 0.55), puff=0.008, blouse=(0.775, 0.055, 0.010), nape=1.22)
    T.body_folds(1.35); T.cap_folds(1.3); T.elbow_folds(1.3); T.wrist_folds(1.2)
    T.calm = lambda p: 1 - step(0.062, 0.036, np.abs(np.abs(p[:, 0]) - 0.108)) * step(0.775, 0.805, p[:, 1]) * step(0.945, 0.915, p[:, 1]) * step(0.0, 0.04, p[:, 2])
    I = Top(B, 0.0085, 0.738, sc(B, 0.0500, 0.0500, 0), 0.20, (1.160, 0.0620 * A(B, 1.0, 0.92), 0.42), flare=0.004, loose=A(B, 0.62, 0.36)); I.body_folds(0.7)
    gapw = lambda y: 0.026 + 0.040 * step(1.16, 0.74, y)
    def shell(p):
        gap = np.maximum(np.abs(p[:, 0] - 0.004) - gapw(p[:, 1]), 0.02 - p[:, 2]); d = smax(T(p), -gap, 0.010); return smax(d, -smax(I.smooth(p) + 0.0025, 0.02 - p[:, 2], 0.01), 0.004)
    def inner(p): return smax(smax(I(p), np.abs(p[:, 0] - 0.004) - 0.106 + 0.044 * step(1.02, 1.09, p[:, 1]), 0.01), -0.045 - p[:, 2], 0.01)
    def collar(p):
        c = V(0, 1.172, -0.034); ax = unit((0, 1, 0.38)); q = p - c; h = q @ ax; f = q - h[:, None] * ax; r = np.sqrt(f[:, 0] ** 2 + (f[:, 1] ** 2 + f[:, 2] ** 2) * 0.92); R0 = A(B, 0.0690, 0.0635); h = h + 0.34 * np.maximum(-q[:, 2], 0); lo_ = 0.016 * step(0.02, -0.05, p[:, 2])          # at the nape it sits lower, down to the shell
        d = np.sqrt(np.maximum(np.abs(r - (R0 + 0.10 * np.maximum(h, 0))) - 0.004, 0) ** 2 + np.maximum(np.abs(h - 0.016 + lo_ * 0.5) - 0.016 - lo_ * 0.5, 0) ** 2) - 0.0070
        gap = np.maximum(np.abs(p[:, 0] - 0.004) - 0.030 - 0.30 * np.maximum(h, 0), 0.0 - p[:, 2]); d = smax(d, -gap, 0.008); return smax(d, -np.maximum(T.raw(p) + 0.0035, 0.012 - T.hole(p)[0]), 0.004)          # its foot does not come through the shoulder
    def zips():
        """the zip: a thin strip along both edges of the opening"""
        out, b = [[], [], []], 0
        for m in (1, -1):
            y = np.linspace(T.hem + 0.052, 1.118, 26); P = np.zeros((26, 4, 3), F32)
            for k, o in enumerate((-0.0015, 0.0025, 0.0070, 0.0105)): P[:, k] = np.stack([0.004 + m * (gapw(y) + o), y, np.full(26, 0.20)], 1)
            q = P.reshape(-1, 3).astype(F32)
            for _ in range(60): q[:, 2] -= np.clip(T.raw(q) - 0.0012, -0.02, 0.02) * 0.8
            v, n, t = sheet(q.reshape(26, 4, 3), 0.0030); out[0].append(v); out[1].append(n); out[2].append(t + b); b += len(v)
        return tuple(np.concatenate(x) for x in out)
    def pocket(p):
        d = np.full(len(p), FAR, F32); q = mirror(p); R = rot("z", A(B, 20, 12)); u = (q - V(A(B, 0.108, 0.092), 0.860, 0)) @ R; d = smax(smax(T.raw(p) - 0.0046, np.abs(u[:, 0]) - 0.0090, 0.004), np.abs(u[:, 1]) - 0.046, 0.004); return smax(smax(d, 0.02 - p[:, 2], 0.004), -(T.raw(p) + 0.004), 0.003)
    w = T.waist(0.046, "top2", 900, 0.0040); wf = w.f; w.f = lambda p: smax(wf(p), -np.maximum(np.abs(p[:, 0] - 0.004) - gapw(p[:, 1]), 0.02 - p[:, 2]), 0.006)
    return Item("top:jacket", [Piece(shell, "top", "cloth", 5000, *ALL, 0.0042, parts=T.parts, tone=T.tone(0)), Piece(None, "extra", "cloth", 0, *ALL, parts=only_trunk, mesh=zips), Piece(inner, "extra2", "cloth", 760, *ALL, 0.0045, parts=only_trunk, tone=I.tone(0)), Piece(collar, "top2", "cloth", 720, (-0.2, 1.06, -0.2), (0.2, 1.32, 0.2), 0.0036, parts=only_trunk),
                               Piece(pocket, "top2", "cloth", 440, (-0.2, 0.78, 0.0), (0.2, 0.94, 0.25), 0.0024, parts=only_trunk), w, T.band(0.044, "top2", 620, over=-0.0050, deep=0.004)], SLEEVES + ["skin:torso"])

def shirt(B):
    """a buttoned shirt with a collar, the sleeves rolled up over the elbow"""
    T = Top(B, 0.0130, 0.694, sc(B, 0.0585, 0.0540, 0.0480), 0.92, (1.162, 0.0635 * A(B, 1.0, 0.92), 0.44), flare=A(B, 0.012, 0.008), loose=A(B, 0.66, 0.42), nape=1.12)
    T.body_folds(1.35); T.cap_folds(1.3)
    for sd, m in SIDES: T.arm_fold(sd, .74, .66, -90, 80, .0054, .0125); T.arm_fold(sd, .70, .80, 100, 250, .0050, .0125); T.arm_fold(sd, .56, .66, 40, 180, .0040, .0130)
    T.calm = lambda p: 1 - step(0.0, 0.04, p[:, 2]) * np.maximum(step(0.040, 0.016, np.abs(p[:, 0])), step(0.062, 0.040, np.abs(p[:, 0] - A(B, 0.070, 0.062))) * step(0.900, 0.925, p[:, 1]) * step(1.040, 1.012, p[:, 1]))
    v = lambda p: np.maximum(np.abs(p[:, 0]) - 0.030 * np.clip((p[:, 1] - 1.052) / 0.085, 0, 1), 0.02 - p[:, 2])            # open at the top
    def shell(p): return smax(T(p), -v(p), 0.004)
    def collar():
        """a stand around the neck and a leaf that folds down over the shoulders and ends in two points: columns from its left front edge round the nape to the right one"""
        a0, n = 17.0, 37; u = np.linspace(-1, 1, n); u = np.sign(u) * (1 - (1 - np.abs(u)) ** 1.0); ph = np.radians((180 - a0) * u) + np.pi; end = np.clip((np.abs(u) - 0.60) / 0.40, 0, 1)       # end: 0 at the nape, 1 at the front edges
        x, z = T.nr * np.sin(ph), T.nr * np.cos(ph); z = np.where(z > 0, z / T.front, z / T.nape) - 0.034; y = np.full(n, 1.30)
        for k in range(90): on = T.smooth(np.stack([x, y, z], 1).astype(F32)) > 0.0; y = np.where(on, y - 0.0035, y)
        out = np.stack([x, np.zeros(n), z + 0.034], 1); out /= np.linalg.norm(out, axis=1)[:, None]; base = np.stack([x, y, z], 1); H = 0.037 - 0.012 * end ** 1.2; up = V(0, 1, 0)
        cut_ = (up[None] * (0.030 * np.clip((np.abs(u) - 0.80) / 0.20, 0, 1) ** 1.6)[:, None]); rows = [base - up * 0.010 + cut_ + out * 0.001, base + up * (H * 0.45)[:, None] + cut_ * 0.45 - out * 0.0010, base + up * (H * 0.86)[:, None] - out * 0.0016, base + up * H[:, None] + out * 0.0024]
        # the leaf walks over the cloth, the ends turned out to the sides
        L = 0.046 + 0.032 * end ** 2.0; side = np.stack([np.sign(x), np.zeros(n), np.zeros(n)], 1); d = out + side * (0.62 * end ** 1.5)[:, None] - up * 0.55; d /= np.linalg.norm(d, axis=1)[:, None]; q = project(lambda p: T.smooth(p) - 0.0050, base.astype(F32), 6, 0.02); W = [q]
        for k in range(10): r = project(lambda p: T.smooth(p) - 0.0050, (q + d * (L / 10)[:, None]).astype(F32), 5, 0.02); e = r - q; d = e / np.maximum(np.linalg.norm(e, axis=1), 1e-9)[:, None]; q = r; W.append(q)
        for k in (1, 3, 5, 7, 9, 10): v = k / 10; rows.append(W[k] + (up * (H * (1 - v) ** 1.5 * 0.96)[:, None] + out * (0.0060 * (1 - v) * v * 4 * (1 - 0.6 * end))[:, None]))
        return sheet(np.stack(rows, 1), np.array([.0036, .0036, .0036, .0038, .0042, .0044, .0044, .0044, .0040, .0030]))
    def placket(p): return smax(smax(smax(T.raw(p) - 0.0042, np.abs(p[:, 0]) - 0.0125, 0.003), np.maximum(p[:, 1] - 1.056, T.hem_line(p) + 0.004 - p[:, 1]), 0.003), np.maximum(0.02 - p[:, 2], -(T.raw(p) + 0.004)), 0.003)
    Bt = snap(T.raw, [(0, y, 0.13) for y in (1.030, 0.965, 0.900, 0.835, 0.770)]) + V(0, 0, 0.0040)
    def buttons(p):
        d = np.full(len(p), FAR, F32)
        for c in Bt: q = p - c; d = np.minimum(d, np.sqrt(np.maximum(np.sqrt(q[:, 0] ** 2 + q[:, 1] ** 2) - 0.0048, 0) ** 2 + np.maximum(np.abs(q[:, 2]) - 0.0008, 0) ** 2) - 0.0022)
        return d
    def pocket(p):
        u = np.abs(p[:, 0] - A(B, 0.070, 0.062)); d = smax(smax(T.raw(p) - 0.0046, u - 0.033, 0.003), np.maximum(p[:, 1] - 1.006, 0.930 + 0.20 * np.maximum(0.033 - u, 0) * 0 + 0.24 * np.maximum(u - 0.010, 0) - p[:, 1]), 0.003); return smax(smax(d, 0.02 - p[:, 2], 0.004), -(T.raw(p) + 0.004), 0.003)
    return Item("top:shirt", [Piece(shell, "top", "cloth", 5200, *ALL, 0.0042, parts=T.parts, tone=T.tone(0.012), open=lambda p, n: 1 - 0.85 * ((np.abs(p[:, 0]) < 0.050) & (p[:, 1] > 1.030) & (p[:, 2] > 0) & (np.abs(n[:, 0]) > 0.45))), Piece(None, "top", "cloth", 0, *ALL, parts=only_trunk, mesh=collar, tone=lambda p, n: np.full(len(p), 0.98, F32)), Piece(placket, "top", "cloth", 560, (-0.05, 0.66, 0.0), (0.05, 1.10, 0.26), 0.0032, parts=trunk_legs),
                              Piece(buttons, "top2", "shoe", 300, (-0.02, 0.72, 0.0), (0.02, 1.06, 0.26), 0.0016, parts=trunk_legs), Piece(pocket, "top", "cloth", 260, (0.0, 0.90, 0.0), (0.14, 1.03, 0.25), 0.0034, parts=only_trunk, tone=lambda p, n: np.where(p[:, 1] > 0.992, 0.80, 0.95).astype(F32)), T.band(0.036, "top", 600, over=0.0010, back=0.012, deep=0.004)], ["skin:torso", "skin:shoulders", "skin:upperarms"])

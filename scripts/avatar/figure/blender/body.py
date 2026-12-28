# The naked body as distance functions: head, neck, arms with hands, trunk, legs. Two builds of a grown-up, numbers only.
# Heights in metres over the floor in the modelled pose: crown 1.700, eyes 1.448, chin 1.232, shoulders 1.08, crotch 0.637, knees 0.38.
import numpy as np
from sdf import *
from rig import Rig, FINGERS, DY

BODY = 1.677                         # the crown without hair, measured on the mesh
HEIGHT = round(BODY * 1.024, 3)      # with the usual hair: what the pictures' scale goes by, whatever hair it wears
YS = [0.58, 0.63, 0.68, 0.72, 0.77, 0.83, 0.89, 0.95, 1.00, 1.058, 1.100, 1.142, 1.182]
BUILDS = {
    # a straight waist under shoulders that slope
    "a": dict(head="a", sh_x=0.1335, sh_y=1.083, neck_y=1.160, arm_u=0.238, arm_l=0.209, hand=1.12, leg_x=0.078, down=54, neck_r=0.0490,
              arm_r=(0.0490, 0.0425, 0.0350, 0.0370, 0.0270), leg_r=(0.0745, 0.0680, 0.0545, 0.0545, 0.0345),
              rx=[.082, .118, .134, .137, .132, .124, .118, .122, .127, .119, .102, .072, .050], zf=[.054, .080, .090, .093, .093, .093, .096, .102, .105, .098, .082, .062, .048],
              zb=[.056, .094, .109, .105, .094, .084, .085, .091, .097, .098, .086, .067, .050], cz=[0, -.002, -.004, -.004, -.002, .002, .000, -.006, -.012, -.016, -.022, -.028, -.030],
              trap=(0.034, 0.040, 1.146, 1.097), bust=0.0, pec=0.030),
    # narrower shoulders, a waist, wider hips, finer limbs
    "b": dict(head="b", sh_x=0.1190, sh_y=1.077, neck_y=1.160, arm_u=0.234, arm_l=0.206, hand=1.05, leg_x=0.079, down=54, neck_r=0.0440,
              arm_r=(0.0430, 0.0375, 0.0315, 0.0330, 0.0240), leg_r=(0.0790, 0.0700, 0.0525, 0.0520, 0.0310),
              rx=[.086, .126, .143, .145, .134, .113, .101, .105, .112, .107, .092, .066, .046], zf=[.056, .080, .088, .090, .087, .081, .080, .087, .092, .088, .075, .058, .044],
              zb=[.060, .100, .118, .114, .095, .079, .078, .084, .090, .092, .082, .065, .048], cz=[0, -.002, -.004, -.004, -.001, .004, .002, -.004, -.010, -.014, -.020, -.027, -.030],
              trap=(0.030, 0.034, 1.146, 1.092), bust=1.0, pec=0.0),
}

# ---------------------------------------------------------------- head
EYE_X, EYE0 = 0.0665, 1.4400
EYE_Y, MOUTH_Y, BROW_Y = EYE0 + DY, 1.3090 + DY, 1.4960 + DY
HEADS = {
    # y: heights; rx: half width; zf, zb: front and back of the face block; n: how square its front is; jaw: corner (x, y, z, radius at the chin, at the corner) and where it starts at the chin; chin: (y, z, radii)
    "a": dict(y=[1.222, 1.245, 1.272, 1.300, 1.335, 1.370, 1.410, 1.450, 1.500, 1.540], rx=[.062, .098, .119, .1315, .1415, .1490, .1545, .1575, .1575, .1530],
              zf=[.066, .094, .109, .117, .124, .128, .130, .131, .132, .129], zb=[.034, .052, .068, .088, .112, .134, .150, .161, .166, .164], cz=[.014, .010, .006, .002, 0, 0, 0, 0, -.002, -.004],
              n=[2.2, 2.4, 2.5, 2.4, 2.2, 2.05, 2.0, 2.0, 2.0, 2.0], under=(1.2330, 0.084, 0.28), jaw=(0.104, 1.318, 0.018, 0.020, 0.024), jaw0=(0.040, 1.258, 0.078), chin=(1.2560, 0.0880, (0.048, 0.024, 0.026)),
              cheek=((0.078, 1.386, 0.072), (0.060, 0.048, 0.042)), brow=0.0118, nose=1.0, crown=(0.1625, 0.170, 0.164)),
    "b": dict(y=[1.222, 1.245, 1.272, 1.300, 1.335, 1.370, 1.410, 1.450, 1.500, 1.540], rx=[.050, .082, .106, .123, .1375, .1465, .1520, .1545, .1545, .1500],
              zf=[.064, .091, .106, .115, .122, .127, .129, .130, .131, .128], zb=[.032, .048, .064, .084, .109, .132, .149, .160, .166, .164], cz=[.016, .012, .008, .004, 0, 0, 0, 0, -.002, -.004],
              n=[2.0, 2.1, 2.1, 2.1, 2.05, 2.0, 2.0, 2.0, 2.0, 2.0], under=(1.2350, 0.082, 0.32), jaw=(0.094, 1.334, 0.018, 0.019, 0.024), jaw0=(0.030, 1.262, 0.076), chin=(1.2580, 0.0860, (0.038, 0.023, 0.024)),
              cheek=((0.078, 1.390, 0.073), (0.059, 0.048, 0.042)), brow=0.0100, nose=0.86, crown=(0.1600, 0.170, 0.162)),
}

class Head:
    C = V(0, 1.500 + DY, -0.010)                 # hair is placed by angles around this point
    def __init__(s, shape="a"):
        s.h = h = HEADS[shape]; s.face = Loft(h["y"], h["rx"], h["zf"], h["zb"], n=h["n"], cz=h["cz"], nb=2.1)
    def skull(s, p): return s._skull(p - V(0, DY, 0))
    def _skull(s, p):
        """without ears and nose: what hair lies on"""
        h = s.h; q = mirror(p)
        d = ell(p, (0, 1.530, -0.014), h["crown"])
        f = s.face(p, 0.0, 1.224, 1.560, 0.05)
        uy, uz, ut = h["under"]; f = smax(f, plane(p, (0, uy, uz), (0, -1, -ut)), 0.030)
        d = smin(d, f, 0.040)
        # jaw: a soft bar from the chin to the corner under the ear, and the chin's own block
        jx, jy, jz, r0, r1 = h["jaw"]; d = smin(d, cone(q, h["jaw0"], (jx, jy, jz), r0, r1), 0.036)
        d = smin(d, cone(q, (jx, jy, jz), (0.132, 1.400, -0.012), r1, 0.020), 0.036)
        cy, cz, cr = h["chin"]; return smin(d, ell(p, (0, cy, cz), cr), 0.030)
    def __call__(s, p, ears=True):
        p = p - V(0, DY, 0); h = s.h; d = s._skull(p); q = mirror(p)
        c, r = h["cheek"]; d = smin(d, ell(q, c, r), 0.060)
        # brow ridge, shallow hollows for the eyes that follow the round of the face, the muzzle
        d = smin(d, cone(q, (0.022, 1.486, 0.1180), (0.088, 1.492, 0.0930), h["brow"], h["brow"] * 0.80), 0.026)
        d = smax(d, -ell(q, (EYE_X + 0.006, EYE0 - 0.002, 0.1655), (0.052, 0.030, 0.050), rot("y", 24)), 0.026)
        d = smin(d, ell(p, (0, 1.3115, 0.0850), (0.054, 0.045, 0.0425)), 0.044)
        d = smax(d, -ell(p, (0, 1.2740, 0.1420), (0.044, 0.011, 0.020)), 0.024)                    # under the lower lip
        # the nose: a ridge, a round tip and its two wings, soft into the face
        k = h["nose"]; n = cone(p, (0, 1.466, 0.126), (0, 1.420, 0.138), 0.0120 * k, 0.0155 * k)
        n = smin(n, cone(p, (0, 1.420, 0.138), (0, 1.386, 0.1510 - 0.004 * (1 - k)), 0.0155 * k, 0.0225 * k), 0.018)
        n = smin(n, ell(q, (0.0205 * k, 1.3790, 0.1385), (0.0160 * k, 0.0140 * k, 0.0175)), 0.014)
        d = smin(d, n, 0.024)
        # no nostrils and no crease beside the wings: hollows of 5 to 8 mm are finer than the head's mesh and lit like the skin round them, so they read
        # as light dots and broken specks from 500 px up (M1c had them). The baked shade under the tip and the wings is the whole drawing
        if not ears: return d
        # ears: a tilted shell with a hollow and a lobe
        R = rot("y", 26) @ rot("x", -12) @ rot("z", -6); o = h["crown"][0] - 0.1530
        e = ell(q, (0.1520 + o, 1.4270, -0.022), (0.0150, 0.0460, 0.0320), R)
        e = smin(e, ell(q, (0.1450 + o, 1.3880, -0.012), (0.0120, 0.0155, 0.0140), R), 0.014)
        e = smax(e, -ell(q, (0.1725 + o, 1.4320, -0.010), (0.0155, 0.0300, 0.0190), R), 0.008)
        return smin(d, e, 0.012)

# ---------------------------------------------------------------- trunk and limbs
class Body:
    def __init__(s, name, head=None):
        s.name = name; s.b = b = BUILDS[name]; s.rig = Rig(b); s.head = Head(head or b["head"])
        s.loft = Loft(YS, b["rx"], b["zf"], b["zb"], n=[2.1, 2.2, 2.3, 2.3, 2.4, 2.4, 2.4, 2.5, 2.5, 2.4, 2.3, 2.1, 2.0], cz=b["cz"], nb=[2.1, 2.1, 2.2, 2.2, 2.2, 2.2, 2.2, 2.3, 2.3, 2.3, 2.2, 2.1, 2.0])
    def bust(s, p, grow=0.0):
        k = s.b["bust"]; q = mirror(p)
        return ell(q, (0.050, 0.988, 0.063), (0.052 + grow, 0.054 + grow, 0.045 * k + grow))
    def trunk(s, p, grow=0.0, y0=0.60, y1=1.20):
        b = s.b; d = s.loft(p, grow, y0, y1, 0.03); q = mirror(p); r0, r1, h0, h1 = b["trap"]
        d = smin(d, cone(q, (0.026, h0, -0.032), (b["sh_x"] - 0.012, h1, -0.020), r0 + grow, r1 + grow), 0.040)
        if b["bust"]: d = smin(d, s.bust(p, grow), 0.034)
        if b["pec"]: d = smin(d, s.pec(p, grow), 0.040)
        return d
    def pec(s, p, grow=0.0): return ell(mirror(p), (0.054, 1.030, 0.064), (0.060 + grow, 0.056 + grow, s.b["pec"] + grow))
    def neck(s, p, grow=0.0):
        r = s.b["neck_r"] + grow
        d = cone(p, (0, 1.10, -0.038), (0, 1.205, -0.032), r * 1.30, r * 1.02)
        return smin(d, cone(p, (0, 1.205, -0.032), (0, 1.345, -0.030), r * 1.02, r * 1.10), 0.03)
    def arm_line(s, sd):
        M = s.rig.M; return M[sd + "UpperArm"], M[sd + "LowerArm"], M[sd + "Hand"]
    def arm(s, p, sd, grow=0.0):
        S, E, H = s.arm_line(sd); r = np.array(s.b["arm_r"]) + grow; m = 1 if sd == "left" else -1
        L = lambda a, b, t: a + (b - a) * t
        d = tube(p, [S, L(S, E, 0.42), L(S, E, 0.82), E, L(E, H, 0.28), L(E, H, 0.70), H], [r[0], r[1], r[2] * 1.02, r[2], r[3], (r[3] + r[4]) * 0.5, r[4]], 4, 0.4)
        # the shoulder's cap
        u = unit(E - S); o = unit(V(m, 0, 0) - u * float(V(m, 0, 0) @ u)); return smin(d, ell(p, S + o * 0.005 + u * 0.020, V(0.054, 0.066, 0.056) * (s.b["arm_r"][0] / 0.056) + grow), 0.03)
    def leg_line(s, sd):
        M = s.rig.M; return M[sd + "UpperLeg"], M[sd + "LowerLeg"], M[sd + "Foot"]
    def leg(s, p, sd, grow=0.0):
        S, E, H = s.leg_line(sd); r = np.array(s.b["leg_r"]) + grow; L = lambda a, b, t, z=0.0: a + (b - a) * t + V(0, 0, z)
        d = tube(p, [S, L(S, E, 0.50), L(S, E, 0.86), E, L(E, H, 0.30, -0.012), L(E, H, 0.72, -0.006), H], [r[0], r[1], r[2] * 1.03, r[2] * 0.95, r[3], (r[3] + r[4] * 2) / 3, r[4]], 4, 0.4)
        return smin(d, ell(p, E + V(0, 0.006, 0.032), V(0.034, 0.040, 0.028) + grow), 0.024)
    def hand(s, p, sd):
        M, R, k = s.rig.M, s.rig.R, s.b["hand"]
        m = 1 if sd == "left" else -1
        W, Rw = M[sd + "Hand"], R[sd + "Hand"]
        at = lambda x, y, z: W + Rw @ V(x * k * m, y * k, z * k)
        wr = s.b["arm_r"][4]
        # palm: a flat cushion, wider towards the fingers; the balls of thumb and little finger under it
        d = cone(p, at(-0.012, 0, 0.0), at(0.026, 0.000, 0.0005), wr * 0.96, 0.0235 * k)
        pad = box(p, at(0.048, 0.000, 0.0008), V(0.030, 0.0145, 0.0385) * k, 0.0140 * k, Rw)
        d = smin(d, pad, 0.016)
        d = smin(d, ell(p, at(0.030, -0.009, 0.021), V(0.030, 0.0135, 0.0165) * k, Rw), 0.012)
        d = smin(d, ell(p, at(0.036, -0.007, -0.022), V(0.032, 0.0115, 0.0135) * k, Rw), 0.012)
        ch = s.rig.chains(sd)
        for f, (r0, r1, r2) in zip(FINGERS, ((0.0108, 0.0101, 0.0086), (0.0112, 0.0104, 0.0088), (0.0107, 0.0100, 0.0084), (0.0094, 0.0086, 0.0073))):
            a, b, c, e = ch[f]; e = e - unit(e - c) * r2 * k
            g = np.minimum(cone(p, a - (b - a) * 0.45, b, r0 * 1.02 * k, r1 * k), np.minimum(cone(p, b, c, r1 * k, (r1 + r2) / 2 * 1.02 * k), cone(p, c, e, (r1 + r2) / 2 * k, r2 * k)))
            d = smin(d, g, 0.0040)
        a, b, c, e = ch["Thumb"]; e = e - unit(e - c) * 0.0100 * k
        g = np.minimum(cone(p, a, b, 0.0160 * k, 0.0128 * k), np.minimum(cone(p, b, c, 0.0128 * k, 0.0122 * k), cone(p, c, e, 0.0122 * k, 0.0100 * k)))
        return smin(d, g, 0.010)
    def arm_hand(s, p, sd):
        return smin(s.arm(p, sd), s.hand(p, sd), 0.012)
    def head_neck(s, p):
        d = smin(s.head(p), s.neck(p), 0.016)
        # the top of the chest, so that an open collar shows skin
        c = smax(s.trunk(p, -0.004, 1.02, 1.20), np.sqrt(p[:, 0] ** 2 + (p[:, 2] + 0.01) ** 2) - 0.092, 0.02)
        return smin(d, smax(c, 1.03 - p[:, 1], 0.02), 0.026)
    def skin(s, p):
        d = smin(s.trunk(p), s.neck(p), 0.03)
        for sd in ("left", "right"):
            d = smin(d, s.arm(p, sd), 0.035); d = smin(d, s.leg(p, sd), 0.03)
        return d
    def weights(s, p, head=None, foot=True, parts=None, skull=False):
        """parts: a garment's own trunk, arm and leg shapes, so that a sleeve knows that it is a sleeve"""
        t, a, l, *hip = parts or (None, None, None)
        return s.rig.weights(p, t or (lambda q: smin(s.trunk(q), s.neck(q), 0.03)), a or (lambda q, sd: s.arm_hand(q, sd)), l or (lambda q, sd: s.leg(q, sd)), head, foot, s.head.skull if skull else None, *hip)

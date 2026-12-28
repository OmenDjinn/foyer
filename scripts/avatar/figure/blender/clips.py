# The moves, worked out as bone rotations in the figure's axes (x its left, y up, z front). All bones rest without rotation.
# A clip is a set of control curves (hips, spine, arms by joint angles or by the place of the wrist, feet by place) over time. Legs are
# solved so that the soles stay where they are put. Hand-keyed for this project; nothing is taken from anywhere.
import numpy as np
from sdf import rot, unit, V, F32
from rig import HALF, helper
FPS = 30

def quat(m):
    t = np.trace(m)
    if t > 0:
        s = np.sqrt(t + 1) * 2; q = (s / 4, (m[2, 1] - m[1, 2]) / s, (m[0, 2] - m[2, 0]) / s, (m[1, 0] - m[0, 1]) / s)
    else:
        i = int(np.argmax(np.diag(m))); j, k = (i + 1) % 3, (i + 2) % 3
        s = np.sqrt(max(1 + m[i, i] - m[j, j] - m[k, k], 1e-9)) * 2; v = [0, 0, 0]
        v[i] = s / 4; v[j] = (m[j, i] + m[i, j]) / s; v[k] = (m[k, i] + m[i, k]) / s; q = ((m[k, j] - m[j, k]) / s, *v)
    return np.array(q, np.float32)

def ypr(y=0, p=0, r=0): return rot("y", y) @ rot("x", p) @ rot("z", r)   # yaw to its left, pitch down, roll to its right

class Curve:
    """values over time, joined by smooth curves that stop at every key that is an extreme"""
    def __init__(s, keys, loop=None):
        s.t = np.array([k[0] for k in keys], float); assert (np.diff(s.t) > 0).all() if len(s.t) > 1 else True, "keys out of order: %s" % s.t; s.v = np.array([np.atleast_1d(k[1]) for k in keys], float); s.loop = loop
        t, v = s.t, s.v
        if loop: t = np.concatenate([[t[-1] - loop], t, [t[0] + loop]]); v = np.vstack([v[-1:], v, v[:1]])
        s.tt, s.vv = t, v; m = np.zeros_like(v); h = np.diff(t)[:, None]; d = np.diff(v, axis=0) / h
        for i in range(1, len(t) - 1):
            a, b = d[i - 1], d[i]; w1, w2 = 2 * h[i] + h[i - 1], h[i] + 2 * h[i - 1]
            with np.errstate(divide="ignore", invalid="ignore"): x = (w1 + w2) / (w1 / a + w2 / b)
            m[i] = np.where(a * b > 0, x, 0)
        s.m = m
    def __call__(s, t):
        if s.loop: t = (t - s.t[0]) % s.loop + s.t[0]
        t = np.clip(t, s.tt[0], s.tt[-1]); i = min(max(np.searchsorted(s.tt, t, side="right") - 1, 0), len(s.tt) - 2)
        h = s.tt[i + 1] - s.tt[i]; x = (t - s.tt[i]) / h; x2, x3 = x * x, x * x * x
        r = (2 * x3 - 3 * x2 + 1) * s.vv[i] + (x3 - 2 * x2 + x) * h * s.m[i] + (-2 * x3 + 3 * x2) * s.vv[i + 1] + (x3 - x2) * h * s.m[i + 1]
        return r if len(r) > 1 else float(r[0])

# fingers: curl of the three joints, per finger; thumb: in, then the two joints; how far the fingers stand apart (share of the modelled spread, fan)
HANDS = {"rest": ((9, 15, 9), (14, 19, 11), (18, 22, 13), (22, 24, 14), (-56, 10, 14), (0.25, 0, 0)), "open": ((-4, 4, 4), (-2, 4, 4), (-2, 5, 4), (-4, 4, 4), (4, 0, 2), (1, 1, 0)),
         "fist": ((82, 92, 58), (84, 94, 58), (86, 94, 58), (88, 92, 58), (-44, 26, 46), (0, 0, 0)), "thumb": ((80, 92, 58), (83, 94, 58), (85, 94, 58), (87, 92, 58), (40, -14, -10), (0, 0, 0)),
         "flat": ((4, 8, 6), (6, 8, 6), (8, 10, 6), (10, 10, 6), (-14, 6, 6), (0.5, 0, 0)), "hold": ((20, 34, 22), (24, 38, 24), (28, 40, 26), (32, 42, 26), (-26, 12, 16), (0.5, 0, 0)), "loose": ((14, 26, 15), (19, 30, 17), (24, 33, 18), (28, 34, 19), (-30, 10, 14), (0.4, 0, 0)),
         "cross": ((8, 14, 10), (10, 16, 10), (12, 18, 12), (14, 20, 12), (-46, 8, 10), (0.4, 0, 0)), "brow": ((6, 10, 6), (6, 10, 6), (8, 12, 8), (10, 14, 8), (-26, 10, 10), (0.3, 0, 0)), "grip": ((34, 42, 26), (36, 44, 28), (38, 46, 28), (40, 46, 28), (-6, 10, 12), (0.2, 0, 0)), "onhip": ((10, 22, 14), (12, 24, 15), (14, 26, 16), (16, 26, 16), (42, -4, 2), (0.2, 0, 0)), "chin": ((30, 62, 34), (56, 70, 40), (60, 72, 40), (62, 72, 40), (-8, 6, 10), (0.2, 0, 0))}
HANDS["point"] = (HANDS["flat"][0], *HANDS["fist"][1:4], (-20, 18, 20), (0, 0, 0))      # first finger out, the others curled, the thumb over them
NONE = (0.0, 0.10, 1.0, 0.1, 0.0, -1.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0)

# the hand on the hip, per body: wrist, where the elbow points, where the fingers point, where the back of the hand looks
ONHIP = {"a": (-.223, .839, -.031, -1.0, .058, -.893, .404, -.561, .723, .211, .962, .174), "b": (-.213, .834, -.029, -1.0, .053, -.469, .376, -.624, .685, .393, .864, .314)}

# the standing pose everything starts from and returns to: weight on the left leg, the right foot to the side, a little in front, turned out
STAND = dict(hips=(0.030, -0.013, -0.004), hipr=(-5, 0, 3.6), spine=(2, 0.6, -3.0), chest=(3, -2.0, -2.8), neck=(0, 4, 1.0), head=(1, -2, 2.4),
             shL=(-1, 0), shR=(1, 0), armL=(73.5, 7, 12, 16, 34, 4), armR=(71.5, 6, 18, 22, 34, 5), hL="rest", hR="rest", ikL=NONE, ikR=NONE,
             footL=(0.106, 0, -0.020, 5, 0), footR=(-0.170, 0, 0.034, -20, 0), kneeL=4, kneeR=10)

def stand(b):
    """body b has narrower shoulders over the same hips: its arms hang a little further out"""
    if b == "a": return STAND
    P = dict(STAND)
    for k in ("armL", "armR"): P[k] = (P[k][0] - 1.5, *P[k][1:])
    return P
def slerp(a, b, k):
    if a @ b < 0: b = -b
    c = min(float(a @ b), 1.0)
    if c > 0.9995: q = a + (b - a) * k
    else: t = np.arccos(c); q = (np.sin((1 - k) * t) * a + np.sin(k * t) * b) / np.sin(t)
    return q / np.linalg.norm(q)
def mat(q):
    w, x, y, z = q; return np.array([[1 - 2 * (y * y + z * z), 2 * (x * y - z * w), 2 * (x * z + y * w)], [2 * (x * y + z * w), 1 - 2 * (x * x + z * z), 2 * (y * z - x * w)], [2 * (x * z - y * w), 2 * (y * z + x * w), 1 - 2 * (x * x + y * y)]], np.float32)

def follow(x, period, damp, loop):
    """what hangs on something that moves like x (one value per picture): it comes after, goes past and settles (a damped spring)"""
    x = np.asarray(x, float); n = len(x) - 1; w = 2 * np.pi / period; y, v, out = x[0], 0.0, []; rounds = 4 if loop else 1; h = 1.0 / FPS / 8
    for r in range(rounds):
        out = [y]
        for f in range(n):
            for k in range(8): s = x[f] + (x[f + 1] - x[f]) * (k + 0.5) / 8; v += (w * w * (s - y) - 2 * damp * w * v) * h; y += v * h
            out.append(y)
    return np.array(out)

class Maker:
    def __init__(s, R): s.R = R; s.I = R.idx; s.stand = stand(R.b["head"])
    def pose(s, c):
        """controls -> local rotations and the hips' offset"""
        R, P = s.R, {}
        ch = np.array(c["chest"], float) * 0.5
        P["hips"] = ypr(*c["hipr"]); P["spine"] = ypr(*c["spine"]); P["chest"] = ypr(*ch); P["upperChest"] = ypr(*ch); P["neck"] = ypr(*c["neck"]); P["head"] = ypr(*c["head"])
        for sd, m, S in (("left", 1, "L"), ("right", -1, "R")):
            up, fw = c["sh" + S]; P[sd + "Shoulder"] = rot("y", -fw * m) @ rot("z", (up - 4) * m)
            a, f, tw, e, pr, wr = c["arm" + S]                                    # down, forward, twist, elbow, palm, wrist
            lag = c.get("lag" + S, 0.0)                                           # the hand comes after the forearm
            P[sd + "UpperArm"] = rot("x", -f) @ rot("z", -(a - 4) * m) @ rot("x", tw)
            P[sd + "LowerArm"] = rot("y", -e * m) @ rot("x", pr * 0.45); P[sd + "Hand"] = rot("y", lag * m) @ rot("x", pr * 0.55) @ rot("z", -wr * m)
            h = c["h" + S]; h = h if not isinstance(h, str) else np.array(HANDS[h], float)
            for k, fn in enumerate(("Index", "Middle", "Ring", "Little")):
                spread = (5.0, 1.0, -4.0, -10.0)[k] * h[5][0] - (k - 1.4) * 2.6 * h[5][1]
                for j, jn in enumerate(("Proximal", "Intermediate", "Distal")):
                    q = rot("z", -h[k][j] * m); P[sd + fn + jn] = (rot("y", -spread * m) @ q) if j == 0 else q
            P[sd + "ThumbMetacarpal"] = rot("z", -14 * m) @ rot("x", 12) @ rot("y", -h[4][0] * 0.55 * m); P[sd + "ThumbProximal"] = rot("z", -h[4][1] * m); P[sd + "ThumbDistal"] = rot("z", -h[4][2] * m)
        off = np.array(c["hips"], F32)
        W = R.fk(P, off)
        for sd, m, S in (("left", 1, "L"), ("right", -1, "R")):
            if c["ik" + S][0] > 1e-4: s.arm(P, W, c["ik" + S], sd, m, c.get("at" + S, "upperChest"))
        for sd, m, S in (("left", 1, "L"), ("right", -1, "R")):
            x, y, z, yaw, heel = c["foot" + S]
            ank, ball = R.rest[s.I[sd + "Foot"]], R.rest[s.I[sd + "Toes"]]
            F = rot("y", yaw); Fh = F @ rot("x", heel)
            # heel > 0: the heel lifts and the foot turns over the ball; heel < 0: the toes lift and it turns over the heel
            pv = ball if heel > 0 else V(ank[0], 0, ank[2] - 0.064)
            target = V(x, ank[1] + y, z) if heel == 0 else V(x, ank[1] + y, z) + F @ (pv - ank) - Fh @ (pv - ank)
            hip = W[s.I[sd + "UpperLeg"]][:3, 3]; H = W[s.I["hips"]][:3, :3]
            k0, a0 = R.rest[s.I[sd + "LowerLeg"]] - R.rest[s.I[sd + "UpperLeg"]], ank - R.rest[s.I[sd + "LowerLeg"]]
            l1, l2 = np.linalg.norm(k0), np.linalg.norm(a0); d = target - hip; L = min(np.linalg.norm(d), (l1 + l2) * 0.9992); d = unit(d)
            kn, fc = c["knee" + S], c.get("face", 0.0); pole = unit(rot("y", fc + (yaw - fc) * 0.6 + kn * m * 0.6) @ V(0, 0, 1))
            u = float(np.clip((pole @ d - 0.80) / 0.15, 0, 1)); pole = unit(pole + V(0, 1, 0) * (u * u * (3 - 2 * u))); pole = unit(pole - d * (pole @ d))      # a leg that points forward (sitting) has its knee up. Without this the knee's way was nearly the leg's own axis, and both thighs were turned 95 to 128 degrees outwards about it: no weights can hold a skirt over such a lap (measured)
            ca = np.clip((l1 * l1 + L * L - l2 * l2) / (2 * l1 * L), -1, 1); sa = np.sqrt(1 - ca * ca)
            knee = hip + (d * ca + pole * sa) * l1
            def frame(v, p): v = unit(v); p = unit(p - v * (p @ v)); return np.stack([v, p, np.cross(v, p)], 1)
            U = frame(knee - hip, pole) @ frame(k0, V(0, 0, 1)).T; Lw = frame(hip + d * L - knee, pole) @ frame(a0, V(0, 0, 1)).T
            P[sd + "UpperLeg"] = H.T @ U; P[sd + "LowerLeg"] = U.T @ Lw; P[sd + "Foot"] = Lw.T @ Fh; P[sd + "Toes"] = rot("x", -max(heel, 0) if heel > 0 else 0)
        return P, off
    def arm(s, P, W, ik, sd, m, at="upperChest"):
        """bends the arm so that the wrist is at a place (in the frame of a bone, in the coordinates of the resting figure). ik: how much, wrist x y z,
        where the elbow points, where the fingers point, where the back of the hand looks"""
        w, I = float(ik[0]), s.I; C = W[I[at]]; c0 = s.R.rest[I[at]]; D = lambda v: C[:3, :3] @ np.array(v, F32)
        T = C[:3, :3] @ (np.array(ik[1:4], F32) - c0) + C[:3, 3]; pole, fin, back = D(ik[4:7]), unit(D(ik[7:10])), D(ik[10:13])
        Sh = W[I[sd + "UpperArm"]][:3, 3]; l1 = np.linalg.norm(s.R.rest[I[sd + "LowerArm"]] - s.R.rest[I[sd + "UpperArm"]]); l2 = np.linalg.norm(s.R.rest[I[sd + "Hand"]] - s.R.rest[I[sd + "LowerArm"]])
        d = T - Sh; L = min(float(np.linalg.norm(d)), (l1 + l2) * 0.999); d = unit(d); pole = unit(pole - d * float(pole @ d)); ca = np.clip((l1 * l1 + L * L - l2 * l2) / (2 * l1 * L), -1, 1)
        E = Sh + (d * ca + pole * np.sqrt(1 - ca * ca)) * l1; u, l = unit(E - Sh), unit(Sh + d * L - E)
        X = u * m; Z = l - u * float(l @ u); Z = unit(Z) if np.linalg.norm(Z) > 1e-4 else unit(-pole); U = np.stack([X, np.cross(Z, X), Z], 1); Xf = l * m; F = np.stack([Xf, U[:, 1], np.cross(Xf, U[:, 1])], 1)
        hx = fin * m; hy = unit(back - hx * float(back @ hx)); Hd = np.stack([hx, hy, np.cross(hx, hy)], 1)
        Q = F.T @ Hd; tw = np.degrees(np.arctan2(Q[2, 1] - Q[1, 2], Q[1, 1] + Q[2, 2])); F2 = F @ rot("x", 0.45 * tw)      # the forearm takes a part of the turn of the hand
        par = W[I[sd + "Shoulder"]][:3, :3]
        for n, Mx in ((sd + "UpperArm", par.T @ U), (sd + "LowerArm", U.T @ F2), (sd + "Hand", F2.T @ Hd)): P[n] = mat(slerp(quat(P[n]), quat(Mx), w))
    def soft(s, C, sec, loop, k):
        """one rule for all clips: arms, elbows, wrists and fingers hang on springs, so they come after every turn and step, go past and settle"""
        n = len(C) - 1; t = np.arange(n + 1) / FPS; g = lambda f: np.array([f(c) for c in C], float)
        win = np.ones(n + 1) if loop else np.clip(np.minimum(t / 0.15, (sec - t) / 0.30), 0, 1); win = win * win * (3 - 2 * win) * k
        off = lambda x, p, d: (x - follow(x, p, d, loop)) * win                 # > 0: it has not come along yet
        yaw = off(g(lambda c: c["hipr"][0] + c["spine"][0] + c["chest"][0]), 0.72, 0.30); side = off(g(lambda c: c["hips"][0] - 0.33 * np.sin(np.radians(c["hipr"][2] + c["spine"][2] + c["chest"][2]))), 0.70, 0.32) / 0.45 * 57.3
        fore = off(g(lambda c: c["hips"][2] + 0.33 * np.sin(np.radians(c["hipr"][1] + c["spine"][1] + c["chest"][1]))), 0.70, 0.32) / 0.45 * 57.3; drop = off(g(lambda c: c["hips"][1]), 0.50, 0.30)
        lim = lambda x, a: a * np.tanh(x / a)
        for S, m, ph in (("L", 1, 0.07), ("R", -1, 0.0)):
            fw = lim(0.42 * yaw * m - 0.7 * fore, 16); dn = np.where(side * m > 0, lim(0.45 * side * m, 2.5), lim(0.7 * side * m, 14)) - lim(0.14 * np.abs(yaw), 5); el = lim(0.22 * np.abs(yaw) + 0.4 * fw - 150 * drop, 18)
            for i, c in enumerate(C): c["arm" + S] = c["arm" + S] + np.array((dn[i], fw[i], 0, max(el[i], 2 - c["arm" + S][3]), 0, 0))
            swing = off(g(lambda c: c["arm" + S][1] * np.cos(np.radians(min(c["arm" + S][0], 80) - 80)) + c["arm" + S][3]), 0.34, 0.34); lift = off(g(lambda c: -c["arm" + S][0] + c["sh" + S][0]), 0.34, 0.34)
            lg, wr = lim(0.62 * swing, 15), lim(0.62 * lift, 15); cyc = max(1, round(sec / 3.4)) * 2 * np.pi * t / sec; ph_ = 2 * np.pi * (0.13 if S == "L" else 0.55)
            live = (np.sin(cyc + ph_) - np.sin(ph_)) * k; live2 = (np.sin(cyc + ph_ + 1.9) - np.sin(ph_ + 1.9)) * k; fin = lim(0.45 * (lg + wr), 9) + 4.0 * live
            for i, c in enumerate(C):
                c["lag" + S] = lg[i] + 2.0 * live2[i]; c["arm" + S] = c["arm" + S] + np.array((0, 0, 0, 0, 2.0 * live[i], wr[i] + 2.4 * live[i])); h = np.array(c["h" + S], float); a = np.array([fin[i] + 1.6 * live2[i], fin[i] + 0.7 * live2[i], fin[i] - 0.4 * live2[i], fin[i] - 1.1 * live2[i]])
                h[:4, 0] += 0.5 * a; h[:4, 1] += 0.6 * a; h[:4, 2] += 0.3 * a; h[4, 0] -= 0.25 * fin[i]; c["h" + S] = h
    # how wide the dressed body is (half width, to the front, to the back) at a height, and the thighs: what hanging and swinging arms keep clear of
    GIRTH = {"a": ((.64, .160, .098, .118), (.72, .164, .118, .131), (.80, .153, .118, .118), (.85, .141, .118, .106), (.90, .135, .114, .106), (1.0, .136, .114, .112)),
             "b": ((.64, .165, .092, .124), (.72, .168, .112, .137), (.80, .154, .112, .121), (.85, .129, .114, .096), (.90, .121, .118, .096), (1.0, .124, .124, .104))}
    def clear(s, C, sec, loop):
        """arms that hang or swing into the hips, the trunk or a thigh are moved out of the way, smoothly over time (the resting pose is clear already)"""
        R, I, rest = s.R, s.I, s.R.rest; G = np.array(s.GIRTH[R.b["head"]]); n = len(C); t = np.arange(n) / FPS; D = {"L": np.zeros((n, 2)), "R": np.zeros((n, 2))}; W_ = np.cos(np.arange(-5, 6) / 6.0 * np.pi / 2) ** 2
        for i, c in enumerate(C):
            P, off = s.pose(c); W = R.fk(P, off); zone = [(W[I[b]][:3, :3].T, W[I[b]][:3, 3], rest[I[b]], lo, hi) for b, lo, hi in (("hips", .63, .84), ("spine", .80, .94), ("chest", .90, 1.0))]
            legs = [(W[I[k + "UpperLeg"]][:3, 3], W[I[k + "LowerLeg"]][:3, 3]) for k in ("left", "right")]
            for sd, m, S in (("left", 1, "L"), ("right", -1, "R")):
                free = 1.0 - float(c["ik" + S][0])
                if free < 0.02: continue
                Sh = W[I[sd + "Shoulder"]]; o0, o1, o2 = (rest[I[sd + y]] - rest[I[sd + x]] for x, y in (("Shoulder", "UpperArm"), ("UpperArm", "LowerArm"), ("LowerArm", "Hand"))); p0 = Sh[:3, :3] @ o0 + Sh[:3, 3]; lag = c.get("lag" + S, 0.0)
                def deep(a, f):
                    _, _, tw, e, pr, wr = c["arm" + S]; R0 = Sh[:3, :3] @ rot("x", -f) @ rot("z", -(a - 4) * m) @ rot("x", tw); p1 = p0 + R0 @ o1; R1 = R0 @ rot("y", -e * m) @ rot("x", pr * 0.45); p2 = p1 + R1 @ o2; H = R1 @ rot("y", lag * m) @ rot("x", pr * 0.55) @ rot("z", -wr * m); d = 0.0
                    for q, r in ((p1 + (p2 - p1) * 0.4, .031), (p1 + (p2 - p1) * 0.75, .028), (p2, .026), (p2 + H @ V(.05 * m, 0, 0), .027), (p2 + H @ V(.10 * m, -.016, 0), .022), (p2 + H @ V(.14 * m, -.04, 0), .017)):
                        for Ct, pos, r0, lo, hi in zone:
                            x, y, z = Ct @ (q - pos) + r0
                            if not lo < y < hi: continue
                            ax = np.interp(y, G[:, 0], G[:, 1]); az = np.interp(y, G[:, 0], G[:, 2 if z > -.008 else 3]); z = z + .008; k = np.hypot(x / ax, z / az); d = max(d, r - (k - 1) / max(k, 1e-3) * np.hypot(x, z))
                        for u, v in legs: w = v - u; k = np.clip((q - u) @ w / (w @ w), 0, 1); d = max(d, r + .082 - .012 * k - np.linalg.norm(q - u - w * k))
                    return d
                a, f = c["arm" + S][:2]; x = np.zeros(2)
                for _ in range(5):
                    d = deep(a + x[0], f + x[1])
                    if d < 0.001: break
                    g = np.array([d - deep(a + x[0] - 1.5, f + x[1]), 0.6 * (deep(a + x[0], f + x[1] + 1.5) - d)]) / 1.5; x = x - np.clip(g * d / (g @ g + 4e-6), -7, 7)
                D[S][i] = np.clip(x, -26, 26) * free
        for S, d in D.items():
            if not d.any(): continue
            if loop: d[-1] = d[0]
            o = np.zeros_like(d)
            for i in range(n):
                for k, w in zip(range(-5, 6), W_):
                    j = (i + k) % (n - 1) if loop else min(max(i + k, 0), n - 1); e = d[j] * w
                    for q in (0, 1): o[i, q] = e[q] if abs(e[q]) > abs(o[i, q]) else o[i, q]
            win = np.ones(n) if loop else np.clip(np.minimum(t / 0.12, (sec - t) / 0.16), 0, 1); o = o * (win * win * (3 - 2 * win))[:, None]
            for c, (da, df) in zip(C, o): c["arm" + S] = c["arm" + S] + np.array((da, df, 0, 0, 0, 0))
    def clip(s, sec, tracks, fn=None, loop=False, soft=1.0, at={}, base=None, clear=True):
        base = {k: (np.array(HANDS[v], float) if isinstance(v, str) else (np.array(v, float) if np.ndim(v) else float(v))) for k, v in (base or s.stand).items()}
        cv = {}
        for k, keys in tracks.items():
            ks = []
            for t, v in keys:
                if v is None: v = base[k]
                elif isinstance(v, str): v = np.array(HANDS[v], float)
                ks.append((t, np.array(v, float).ravel()))
            cv[k] = Curve(ks, sec if loop else None)
        n = int(round(sec * FPS)); rots, hips, C = {}, [], []
        for f in range(n + 1):
            t = f / FPS if not (loop and f == n) else 0.0
            c = {k: (np.array(v, float) if np.ndim(v) else v) for k, v in base.items()}; c.update(at)
            for k, q in cv.items(): v = q(t); c[k] = np.reshape(v, np.shape(base[k])) if np.ndim(base[k]) else v
            if fn: fn(c, t, sec)
            C.append(c)
        if soft: s.soft(C, sec, loop, soft)
        if clear: s.clear(C, sec, loop)
        for c in C:
            P, off = s.pose(c); hips.append(off)
            for b, m in P.items(): rots.setdefault(b, []).append(quat(m))
        out = {}
        for b, q in rots.items():
            q = np.stack(q)
            for i in range(1, len(q)):
                if q[i] @ q[i - 1] < 0: q[i] = -q[i]
            out[b] = q
        for h, (p, b, kind) in HALF.items(): out[h] = helper(out[b], kind).astype(np.float32)
        return FPS, out, np.stack(hips)

def mirrored(clip):
    """the same move on the other side: left and right bones change places, every rotation is seen in a mirror, the hips go the other way"""
    fps, rots, hips = clip; o = {}
    for b, q in rots.items(): o["right" + b[4:] if b.startswith("left") else "left" + b[5:] if b.startswith("right") else b] = q * np.array([1, 1, -1, -1], np.float32)
    return fps, o, hips * np.array([-1, 1, 1], np.float32)
def add(c, k, *v): c[k] = c[k] + np.array(v, float)
def S(t, per, ph=0.0): return float(np.sin(2 * np.pi * (t / per + ph)))
def ease(a, b, t): k = np.clip((t - a) / (b - a), 0, 1); return float(k * k * (3 - 2 * k))
def hump(a, b, t, p=1.0): return float(np.sin(np.pi * np.clip((t - a) / (b - a), 0, 1)) ** p)

def breathe(c, t, sec, k=1.0, n=None):
    """a breath that fits the clip's length a whole number of times"""
    n = n or max(1, round(sec / 3.6)); b = S(t * n / sec, 1); b2 = S(t * n / sec, 1, -0.06)
    add(c, "chest", 0, -1.0 * k * b, 0); add(c, "spine", 0, 0.35 * k * b, 0); add(c, "neck", 0, 0.5 * k * b2, 0)
    add(c, "shL", 1.0 * k * b2, 0); add(c, "shR", 1.0 * k * b2, 0); add(c, "hips", 0, 0.0016 * k * b, 0)
    add(c, "armL", -0.7 * k * b2, 0, 0, 0, 0, 0); add(c, "armR", -0.7 * k * b2, 0, 0, 0, 0, 0)
def br(k=1.0): return lambda c, t, sec: breathe(c, t, sec, k)
# what a player must know about a clip:
#   stand: a figure may stand in it (loops, hanging arms)   loop: it repeats   free: False = never chosen by itself (only asked for, or by `then`)
#   set: "m" = it begins and ends on the mirrored feet (a figure that stands in a clip of one set plays only clips of that set)
#   faces: [from, expression, seconds] what the face does, on top of the resting expression
#   speed: metres a second over the ground   side: the viewer's side it comes from or goes to   turn: degrees the loop of `then` is turned by (the loops look to the front; leave itself ends looking to the side)
#   way: [time, metres] how far the figure still has to go (arrive) or has gone (leave) while the clip stays on the spot; + = to its left
#   then, at: which loop comes after without a fade and the time in it; needs: the same for what came before   hold: [from, to] the part that may repeat
EXTRA = {}

# ---- walking on the spot: the ground moves back under the figure with SPEED
CYCLE, SPEED, DUTY, WIDE = 0.80, 1.16, 0.60, 0.072
def foot_path(p, m):
    """place (x, y, z, yaw, heel) of a foot in the walk; p: its own phase, 0 = the heel touches the ground"""
    L = SPEED * CYCLE * DUTY; zf = 0.46 * L; zb = zf - L
    if p < DUTY:
        k = p / DUTY; return (WIDE * m, 0.0, zf - L * k, 7 * m, -17 * (1 - ease(0, 0.22, k)) + 30 * ease(0.62, 1.0, k) ** 1.3)
    k = (p - DUTY) / (1 - DUTY); T = CYCLE * (1 - DUTY); h00, h10, h01, h11 = 2 * k**3 - 3 * k * k + 1, k**3 - 2 * k * k + k, -2 * k**3 + 3 * k * k, k**3 - k * k
    z = h00 * zb + h01 * zf + (h10 + h11) * T * -SPEED; return (WIDE * m * (1 - 0.15 * np.sin(np.pi * k)), 0.054 * np.sin(np.pi * k) ** 0.9, z, 7 * m, 30 * (1 - ease(0.10, 0.70, k)) - 17 * ease(0.55, 1.0, k))
def stride(c, t, k=1.0):
    """the whole body in the walk, t from the moment the left heel touches; k: how strongly the upper body swings"""
    p = (t / CYCLE) % 1.0; w = 2 * np.pi * p
    c["footL"] = np.array(foot_path(p, 1), float); c["footR"] = np.array(foot_path((p + 0.5) % 1.0, -1), float)
    c["hips"] = np.array((0.026 * np.sin(w - 0.2), -0.0205 - 0.0180 * np.cos(2 * w - 0.6), 0.004), float); c["hipr"] = np.array((-9 * np.cos(w) * k, 4, 4.5 * np.sin(w - 0.1) * k), float)
    c["spine"] = np.array((4 * np.cos(w) * k, 1.5 + 0.8 * np.cos(2 * w - 0.6), -3.4 * np.sin(w - 0.2) * k), float); c["chest"] = np.array((15 * np.cos(w - 0.25) * k, -2.0 + 1.2 * np.cos(2 * w - 0.9), -2.6 * np.sin(w - 0.3) * k), float)
    c["neck"] = np.array((-3 * np.cos(w - 0.2) * k, 3, 0), float); c["head"] = np.array((-3 * np.cos(w - 0.35) * k, -3 + 2.2 * np.cos(2 * w - 1.2), 1.6 * np.sin(w - 0.5)), float)
    for s_, g in (("L", -1), ("R", 1)): q = g * np.cos(w - 0.25); ql = g * np.cos(w - 1.0); c["arm" + s_] = np.array((73 - 3 * q, 3 + 28 * q * k, 8, 26 + 20 * q * k, 22 + 6 * ql, 2 - 4 * ql), float); c["lag" + s_] = -13 * g * np.sin(w - 0.25) * k; c["sh" + s_] = np.array((0.0, 3 * q * k), float); h = np.array(HANDS["loose"], float); h[:4, :2] += 3.0 * ql; c["h" + s_] = h; c["knee" + s_] = 2.0

# ---- running: 14 pictures a cycle, 2.45 heights a second (the theme measured 2.46 on the original); ways in and out begin and end at 1.8
RCYCLE, RSPEED, RDUTY = 14 / 30, 4.20, 0.30
def run_path(p, m):
    L = RSPEED * RCYCLE * RDUTY; zf = 0.40 * L; zb = zf - L
    if p < RDUTY: k = p / RDUTY; return (0.050 * m, 0.0, zf - L * k, 5 * m, -8 * (1 - ease(0, 0.20, k)) + 38 * ease(0.45, 1.0, k) ** 1.2)
    k = (p - RDUTY) / (1 - RDUTY); T = RCYCLE * (1 - RDUTY); h00, h10, h01, h11 = 2 * k**3 - 3 * k * k + 1, k**3 - 2 * k * k + k, -2 * k**3 + 3 * k * k, k**3 - k * k
    z = h00 * zb + h01 * zf + (h10 * 0.75 + h11 * 0.75) * T * -RSPEED; return (0.050 * m * (1 - 0.2 * np.sin(np.pi * k)), 0.215 * np.sin(np.pi * k ** 0.72) ** 1.15, z, 5 * m, 38 + 52 * ease(0, 0.30, k) - 98 * ease(0.34, 0.97, k))
def jog(c, t, k=1.0):
    p = (t / RCYCLE) % 1.0; w = 2 * np.pi * p; b = np.cos(2 * w - 1.95)
    c["footL"] = np.array(run_path(p, 1), float); c["footR"] = np.array(run_path((p + 0.5) % 1.0, -1), float)
    c["hips"] = np.array((0.012 * np.sin(w), -0.046 - 0.024 * b, 0.010), float); c["hipr"] = np.array((-11 * np.cos(w - 0.2) * k, 9, 4.0 * np.sin(w) * k), float)
    c["spine"] = np.array((5 * np.cos(w - 0.2) * k, 5 + 1.5 * b, -2.5 * np.sin(w - 0.2) * k), float); c["chest"] = np.array((20 * np.cos(w - 0.35) * k, 3 + 2 * np.cos(2 * w - 2.6), -2.5 * np.sin(w - 0.3) * k), float)
    c["neck"] = np.array((-7 * np.cos(w - 0.35) * k, -2, 0), float); c["head"] = np.array((-6 * np.cos(w - 0.4) * k, -11 + 2.5 * np.cos(2 * w - 2.9), 2.0 * np.sin(w - 0.4)), float)
    for s_, g in (("L", -1), ("R", 1)): q = g * np.cos(w - 0.30); ql = g * np.cos(w - 0.9); c["arm" + s_] = np.array((62 - 3 * q, 3 + 40 * q * k, 2 + 14 * q * k, 104 + 14 * q * k, 10 + 8 * ql, 2 - 8 * ql), float); c["lag" + s_] = 0.0; c["sh" + s_] = np.array((2.0, 5 * q * k), float); c["h" + s_] = np.array(HANDS["hold"], float); c["knee" + s_] = 2.0
Z0 = -0.004      # where the hips' bone rests (it lies a little behind the middle the figure is turned around)
def turned(c, deg):
    """the whole figure turned around its own axis"""
    a = np.radians(deg); co, si = np.cos(a), np.sin(a)
    for k in ("footL", "footR"): x, y, z, yaw, heel = c[k]; c[k] = np.array((x * co + z * si, y, -x * si + z * co, yaw + deg, heel), float)
    x, y, z = c["hips"]; c["hips"] = np.array((x * co + z * si + Z0 * si, y, -x * si + z * co + Z0 * (co - 1)), float); c["hipr"] = c["hipr"] + np.array((deg, 0, 0), float); c["face"] = float(deg)

def other(P):
    """a pose of controls seen in a mirror"""
    o, w = dict(P), {"L": "R", "R": "L"}; f = lambda v, *sg: tuple(np.array(v, float) * np.array(sg))
    o["hips"] = f(P["hips"], -1, 1, 1)
    for k in ("hipr", "spine", "chest", "neck", "head"): o[k] = f(P[k], -1, 1, -1)
    for a, b in w.items():
        for k in ("arm", "sh", "h", "knee"): o[k + a] = P[k + b]
        o["foot" + a] = f(P["foot" + b], -1, 1, 1, -1, 1)
    return o

SWAP = {"lookLeft": "lookRight", "lookRight": "lookLeft", "blinkLeft": "blinkRight", "blinkRight": "blinkLeft"}
def make(R, only=None):
    M = Maker(R); C = {}; EXTRA.clear(); ST = M.stand; AL, AR = ST["armL"], ST["armR"]; FL, FR = ST["footL"], ST["footR"]; A = lambda a, b: a if R.b["head"] == "a" else b
    def go(name, sec, tracks, fn=None, loop=False, soft=1.0, at={}, twin=False, clear=True, **extra):
        if only and name not in only: return
        extra = {("at" if k == "at_" else k): v for k, v in extra.items()}; C[name] = M.clip(sec, tracks, fn, loop, soft, at, None, clear); EXTRA[name] = dict(loop=loop, **extra)
        if twin:
            C[name + "-m"] = mirrored(C[name]); e = dict(EXTRA[name], set="m"); e.update({k: -v for k, v in extra.items() if k == "turn"})
            if "way" in e: e["way"] = [[t, -x] for t, x in e["way"]]
            if "faces" in e: e["faces"] = [[t, SWAP.get(x, x), d] for t, x, d in e["faces"]]
            EXTRA[name + "-m"] = e
    def foot(b, dx=0.0, dy=0.0, dz=0.0, yaw=0.0, heel=0.0): return (b[0] + dx, b[1] + dy, b[2] + dz, b[3] + yaw, heel)
    def pivot(f, sd, yaw, at, heel=0.0):
        """a foot that stays where it is and turns over its ball or its heel"""
        f = np.array(f, float); r = (R.rest[R.idx[sd + "Toes"]] - R.rest[R.idx[sd + "Foot"]] if at == "ball" else V(0, 0, -0.064)) * V(1, 0, 1); d = rot("y", f[3]) @ r - rot("y", yaw) @ r; f[0] += d[0]; f[2] += d[2]; f[3] = yaw; f[4] = heel; return f
    def step_(t, a, b, up=0.034):
        """a small step from a to b, from t on: the heel lifts, the foot goes over, it lands"""
        a, b = np.array(a, float), np.array(b, float); m = lambda k, y, h: tuple(np.concatenate([(a + (b - a) * k)[:4], [h]]) + np.array((0, y, 0, 0, 0))); return [(0, None), (t - 0.04, tuple(a)), (t + 0.15, m(0.0, 0.0, 14)), (t + 0.21, m(0.04, 0.012, 16)), (t + 0.34, m(0.55, up, 12)), (t + 0.48, m(0.97, 0.010, 3)), (t + 0.56, tuple(b))]
    def arm(b, a=0.0, f=0.0, tw=0.0, e=0.0, pr=0.0, wr=0.0): return tuple(x + y for x, y in zip(b, (a, f, tw, e, pr, wr)))
    def keys(T, *kv): return [(0, None)] + [(t, v) for t, v in kv] + [(T, None)]
    # ---------------------------------------------------------------- standing: three ways, all on the same feet, arms hanging
    def sway(g0, yaw):
        def f(c, t, sec):
            breathe(c, t, sec); x = S(t, sec); y = S(t, sec, .21); g = hump(g0, g0 + 1.5, t, 0.7)
            add(c, "hips", 0.0065 * x, -0.0008 * abs(x), 0.0028 * y); add(c, "hipr", 1.1 * y, 0, 0.60 * x); add(c, "spine", 0.4 * y, 0, -0.75 * x); add(c, "chest", 0.9 * y, 0, -0.30 * x)
            add(c, "head", 1.6 * S(t, sec, .34) + 0.8 * S(t, sec / 2, .1) + yaw * g, 1.0 * S(t, sec / 2, .55) - 0.8 * g, 0.6 * x + 0.12 * yaw * g); add(c, "neck", 0.45 * yaw * g, 0, 0); add(c, "chest", 0.25 * yaw * g, 0, 0); add(c, "armL", 0.6 * x, 1.1 * S(t, sec, .1), 0, 1.4 * y, 0, 0); add(c, "armR", -0.6 * x, 1.1 * S(t, sec, .3), 0, 1.4 * x, 0, 0)
        return f
    go("idle", 7.2, {}, sway(3.2, 7), True, twin=True, stand=True, faces=[[3.15, "lookLeft", 1.1]])
    go("idle-2", 7.8, {"hipr": [(0, (-1, 0, 3.2))], "spine": [(0, (-3, 0.8, -2.2))], "chest": [(0, (-8, -1.5, -2.4))], "neck": [(0, (3, 4, -0.5))], "head": [(0, (6, -1, -2.6))], "armL": [(0, arm(AL, -1, 5, 0, 7, -4, 2))], "armR": [(0, arm(AR, 1, -6, 0, -5, 6, 0))]}, sway(4.4, -8), True, twin=True, stand=True, faces=[[4.35, "lookRight", 1.1]])
    go("idle-3", 6.8, {"hipr": [(0, (-9, 0, 4.6))], "spine": [(0, (4, 0.2, -3.8))], "chest": [(0, (9, -3.2, -3.4))], "neck": [(0, (-3, 5, 1.6))], "head": [(0, (-6, -3, 4.6))], "armL": [(0, arm(AL, 0, -5, 0, -3, 4, 0))], "armR": [(0, arm(AR, -1, 7, 2, 16, -4, 4))], "hR": [(0, "loose")]}, sway(2.6, 8), True, twin=True, stand=True, faces=[[2.55, "lookLeft", 1.0]])

    # ---------------------------------------------------------------- long moves of its own choice
    # a short look to its left, a longer one to its right with the weight going along, up, and back
    T = 5.4
    go("look", T, {
        "head": keys(T, (.10, (-4, 1, 2.6)), (.42, (25, -3, 5)), (.68, (19, -1, 4)), (1.20, (21, -3, 5)), (1.48, (15, 7, 2)), (2.02, (-27, -2, -5)), (2.36, (-20, 0, -2)), (3.00, (-23, -1, -4)), (3.35, (-19, -2, -3)), (3.62, (-12, 4, 0)), (4.02, (-4, -12, 4)), (4.40, (-6, -10, 3)), (4.78, (3, 1, 3)), (5.08, None)),
        "neck": keys(T, (.14, (-2, 5, 1)), (.52, (14, 2, 0)), (.80, (11, 4, 0)), (1.30, (12, 4, 0)), (2.16, (-16, 4, -1)), (2.50, (-12, 4, -1)), (3.40, (-14, 3, 0)), (4.12, (-4, -1, 1)), (4.50, (-2, 1, 1)), (5.00, None)),
        "chest": keys(T, (.18, (1, -1, -2.6)), (.70, (15, -3, -4.4)), (1.00, (11, -2, -3.4)), (1.45, (12, -1, -3)), (2.40, (-19, -3, -1.0)), (2.75, (-14, -2, -1.8)), (3.45, (-15, -2, -2)), (4.10, (-2, -5, -3.4)), (4.70, (5, -2, -3.2)), (5.05, None)),
        "spine": keys(T, (.75, (5, .6, -3.6)), (1.40, (4, .6, -3)), (2.40, (-8, 1, 0)), (3.40, (-6, 1, 0)), (4.60, (3, .4, -3.4)), (5.05, None)),
        "hipr": keys(T, (.20, (-7, 0, 4)), (.85, (2, 0, 3.6)), (1.45, (0, 0, 3.2)), (2.50, (-18, 1, -1.0)), (2.85, (-14, 1, -.2)), (3.50, (-14, 1, -.2)), (4.50, (-3, 0, 4.4)), (5.05, None)),
        "hips": keys(T, (.20, (.024, -.018, -.004)), (.85, (.044, -.011, 0)), (1.50, (.036, -.020, 0)), (2.55, (-.030, -.019, .006)), (2.85, (-.022, -.018, .006)), (3.50, (-.024, -.018, .006)), (3.85, (-.004, -.026, .002)), (4.60, (.037, -.010, -.004)), (5.05, None)),
        "footL": keys(T, (1.75, None), (2.50, foot(FL, heel=10)), (3.45, foot(FL, heel=9)), (3.95, None)), "kneeL": keys(T, (1.8, 4), (2.5, 14), (3.5, 14), (4.1, 4)), "kneeR": keys(T, (.8, 15), (1.5, 13), (2.4, 8), (5.0, 10)),
        "shL": keys(T, (.8, (0, -4)), (2.5, (1, 7)), (3.5, (1, 6)), (4.9, None)), "shR": keys(T, (.8, (1, 5)), (2.5, (1, -5)), (3.5, (1, -4)), (4.9, None)),
        "armL": keys(T, (2.60, arm(AL, -9, -2, 0, 9, 0, 0)), (3.50, arm(AL, -8, -2, 0, 8, 0, 0)), (4.60, None)), "armR": keys(T, (.90, arm(AR, -4, 6, 0, 14, 0, 0)), (1.50, arm(AR, -3, 5, 0, 12, 0, 0)), (2.50, arm(AR, -2, -5, 0, 2, 0, 0)), (4.60, None))},
        br(), twin=True, faces=[[.04, "lookLeft", 1.36], [.20, "blink", .12], [1.48, "blink", .13], [1.60, "lookRight", 1.95], [3.60, "blink", .13], [4.0, "soft", .75], [4.72, "blink", .12]])
    # weight from the left leg to the right one with a small step, a look, and back
    R2 = dict(hips=(-0.070, -0.016, 0.010), hipr=(5, 0, -3.8), spine=(-2, 0.8, 3.2), chest=(-3, -2, 2.8)); T = 6.2; FL2 = (0.146, 0, 0.022, 22, 0)
    go("shift", T, {
        "hips": keys(T, (.32, (.037, -.019, -.004)), (1.05, (-.078, -.013, .012)), (1.45, (-.064, -.017, .009)), (1.9, R2["hips"]), (3.9, (-.067, -.017, .010)), (4.65, (.040, -.010, -.004)), (5.05, (.026, -.015, -.004)), (5.5, None)),
        "hipr": keys(T, (.35, (-7, 0, 4.2)), (1.15, (8.5, 0, -5.2)), (1.65, (4, 0, -3.2)), (2.6, (8, 0, -4.0)), (3.5, (9, 0, -3.8)), (4.85, (-8, 0, 4.8)), (5.25, (-4, 0, 3.2)), (5.6, None)),
        "spine": keys(T, (1.2, (-3, 1.2, 4.2)), (1.75, (-1, .8, 2.8)), (2.6, (4, .8, 3.2)), (3.6, (4, .8, 3.0)), (4.95, (1, .8, -3.8)), (5.7, None)),
        "chest": keys(T, (.35, (6, -1, -3.4)), (1.25, (-7, -3, 4.2)), (1.8, (-2, -2, 2.6)), (2.55, (15, -3, 2.4)), (2.95, (11, -2, 2.6)), (3.6, (12, -2, 2.4)), (5.0, (0, -1, -3.8)), (5.4, (5, -2, -2.4)), (5.8, None)),
        "neck": keys(T, (.35, (-3, 5, 1)), (1.4, (-3, 3, -1)), (2.35, (14, 3, 0)), (2.75, (11, 4, 0)), (3.6, (12, 4, 0)), (4.6, (-2, 5, 1)), (5.6, None)),
        "head": keys(T, (.30, (-9, 4, 3)), (.95, (-13, 2, 0)), (1.5, (-5, -3, -3)), (2.0, (2, 3, -2)), (2.35, (24, -3, 4)), (2.70, (18, -2, 2)), (3.4, (21, -4, 4)), (3.8, (8, 6, 0)), (4.6, (-8, 0, 2)), (5.1, (4, -3, 3)), (5.6, None)),
        "footL": step_(.98, FL, FL2) + step_(4.10, FL2, FL)[1:] + [(T, None)],
        "kneeL": keys(T, (1.5, 12), (4.2, 12), (5.2, 4)), "kneeR": keys(T, (1.5, 4), (4.2, 4), (5.2, 10)),
        "armL": keys(T, (1.15, arm(AL, -6, 4, 0, 10)), (1.9, arm(AL, -4, 5, 2, 7)), (4.0, arm(AL, -4, 5, 2, 7)), (5.4, None)), "armR": keys(T, (1.1, arm(AR, 0, -2, 0, 0)), (1.9, arm(AR, 0, 1, -2, -4)), (4.0, arm(AR, 0, 1, -2, -4)), (5.4, None))},
        br(), twin=True, faces=[[.25, "lookRight", .75], [1.9, "blink", .12], [2.0, "lookLeft", 1.7], [3.72, "blink", .13], [4.95, "blink", .12]])
    # a quick look to its left that the shoulders catch; a pause; then the big slow one to its right, the weight goes over, the arms come after; a second glance; back and past
    T = 5.6
    go("look-round", T, {
        "hipr": keys(T, (0.22, (-9, 0, 4.2)), (0.85, (12, 1, 2.6)), (1.05, (9, 1, 3.0)), (1.60, (10, 1, 3.0)), (1.85, (14, 1, 2.0)), (2.85, (-31, 1, -3.0)), (3.10, (-27, 1, -2.4)), (4.20, (-29, 1, -2.6)), (4.95, (-2, 0, 4.4)), (5.25, None)),
        "spine": keys(T, (0.75, (9, 1, -2)), (1.0, (7, 1, -2)), (1.65, (8, 1, -2)), (2.75, (-15, 1, 2.0)), (3.05, (-12, 1, 1.6)), (4.20, (-13, 1, 1.6)), (4.95, (4, 0.5, -3)), (5.25, None)),
        "chest": keys(T, (0.12, (-3, -1, -2.8)), (0.65, (22, -3, -4)), (0.95, (17, -2, -3)), (1.65, (19, -2, -3)), (1.85, (22, 1, -3)), (2.65, (-31, -3, 1)), (3.0, (-25, -2, 0)), (3.55, (-28, -3, 0)), (4.15, (-25, -2, 0)), (4.85, (3, -1, -4)), (5.25, None)),
        "neck": keys(T, (0.10, (-3, 5, 1)), (0.52, (18, 2, 1)), (0.8, (15, 4, 1)), (1.60, (16, 4, 1)), (2.40, (-20, 3, -1)), (2.8, (-16, 4, -1)), (4.05, (-18, 3, -1)), (4.7, (2, 4, 1)), (5.1, None)),
        "head": keys(T, (0.12, (-7, 3, 3)), (0.46, (27, -3, 5)), (0.72, (21, -1, 4)), (1.10, (23, -4, 5)), (1.5, (22, -2, 5)), (1.80, (14, 9, 2)), (2.30, (-28, -2, -5)), (2.62, (-21, 1, -3)), (3.25, (-22, 1, -3)), (3.48, (-29, -5, -5)), (4.0, (-27, -3, -5)), (4.28, (-12, 8, -1)), (4.62, (9, -3, 3)), (5.0, (0, -3, 3)), (5.3, None)),
        "hips": keys(T, (0.24, (0.022, -0.020, -0.004)), (0.85, (0.052, -0.012, 0.002)), (1.70, (0.046, -0.013, 0.002)), (2.0, (0.030, -0.028, 0.0)), (2.95, (-0.062, -0.016, 0.006)), (3.2, (-0.052, -0.017, 0.006)), (4.15, (-0.056, -0.017, 0.006)), (4.45, (-0.030, -0.030, 0.002)), (5.05, (0.038, -0.011, -0.004)), (5.35, None)),
        "shL": keys(T, (0.8, (1, -7)), (1.7, (1, -6)), (2.8, (3, 12)), (4.2, (3, 11)), (5.2, None)), "shR": keys(T, (0.8, (2, 10)), (1.7, (1, 9)), (2.9, (1, -8)), (4.2, (1, -8)), (5.2, None)),
        "armL": keys(T, (0.80, arm(AL, -6, -8, 0, 4)), (1.75, arm(AL, -4, -6, 0, 5)), (2.75, arm(AL, -9, 6, 0, 30, 4)), (3.55, arm(AL, -7, 5, 0, 26, 4)), (4.15, arm(AL, -7, 4, 0, 26, 4)), (4.70, arm(AL, -5, 0, 0, 10, 2)), (5.25, None)),
        "armR": keys(T, (0.75, arm(AR, -7, 14, 0, 28, 4)), (1.75, arm(AR, -5, 12, 0, 24, 4)), (2.35, arm(AR, -3, 2, 0, 8)), (2.90, arm(AR, -8, -10, 0, 6)), (4.15, arm(AR, -6, -9, 0, 8)), (5.25, None)),
        "footL": keys(T, (2.15, None), (2.85, foot(FL, heel=15)), (4.2, foot(FL, heel=13)), (4.85, None)), "kneeL": keys(T, (2.1, 4), (2.9, 20), (4.2, 20), (4.9, None)),
        "footR": keys(T, (0.30, None), (0.80, foot(FR, heel=9)), (1.75, foot(FR, heel=8)), (2.10, None)), "kneeR": keys(T, (0.9, 18), (1.7, 18), (2.2, 8), (5.2, None))},
        br(0.8), twin=True, faces=[[.02, "lookLeft", 1.60], [.24, "blink", .13], [1.72, "blink", .14], [1.90, "lookRight", 2.30], [3.28, "wow", .80], [4.22, "blink", .14], [4.75, "soft", .6]])
    # something in the air: the right hand over the eyes (25 mm in front of the brow, and it stays there when the head moves), the hand comes down before the look changes sides
    T = 5.2; vis = lambda w, d=0.0: (w, A(-.166, -.166) - .02 * d, A(1.494, 1.490), A(.172, .184) + .02 * d, -1.0, -0.50, A(0.34, 0.50), 0.88, 0.14, 0.44, -0.16, 0.95, 0.26)
    go("look-up", T, {
        "ikR": [(0, vis(0)), (.20, vis(0)), (.78, vis(1)), (1.75, vis(1)), (2.35, vis(0, 1)), (T, vis(0, 1))],
        "armR": keys(T, (.12, arm(AR, 2, -5)), (.45, (60, 46, -26, 104, 10, 0)), (1.85, (60, 46, -26, 104, 10, 0)), (2.40, arm(AR, -8, 20, -6, 38, 6, -4)), (2.90, arm(AR, -5, 4, 0, 12, 4)), (3.85, arm(AR, -5, 6, 0, 14, 4)), (4.55, None)),
        "hR": keys(T, (.3, None), (.75, "brow"), (1.75, "brow"), (2.4, "loose"), (4.0, "loose"), (4.6, None)), "shR": keys(T, (.80, (13, 6)), (1.7, (13, 6)), (2.5, (4, 4)), (3.75, (4, 4)), (4.5, None)),
        "hipr": keys(T, (.16, (-2, 0, 3.6)), (.85, (-24, -1, 2.0)), (1.10, (-20, -1, 2.4)), (1.6, (-22, -1, 2.4)), (2.95, (13, 0, 3.6)), (3.25, (9, 0, 3.6)), (3.85, (10, 0, 3.6)), (4.55, (-7, 0, 3.8)), (4.9, None)),
        "spine": keys(T, (.80, (-9, -2, -1.4)), (1.6, (-8, -2, -2)), (2.85, (9, -1, -3)), (3.2, (7, -1, -3)), (3.85, (8, -1, -3)), (4.6, None)),
        "chest": keys(T, (.16, (7, 0, -2.8)), (.82, (-22, -7, -1.6)), (1.10, (-18, -6, -2)), (1.6, (-20, -6, -2)), (2.75, (21, -6, -3)), (3.1, (16, -5, -3)), (3.85, (18, -5, -3)), (4.6, (1, -2, -3)), (4.95, None)),
        "neck": keys(T, (.10, (4, 5, 1)), (.70, (-10, -2, 0)), (1.0, (-8, -2, 0)), (1.6, (-9, -3, 0)), (2.6, (12, -2, 1)), (2.95, (9, -2, 1)), (3.85, (10, -2, 1)), (4.6, None)),
        "head": keys(T, (.12, (6, 2, 2)), (.62, (-12, -9, -3)), (.95, (-8, -6, -1)), (1.6, (-10, -8, -2)), (1.95, (3, 4, 0)), (2.45, (18, -10, 5)), (2.8, (13, -8, 3)), (3.3, (16, -10, 4)), (3.75, (15, -9, 4)), (4.1, (6, 5, 2)), (4.55, (-2, -3, 3)), (4.9, None)),
        "hips": keys(T, (.18, (.036, -.019, -.004)), (.9, (.004, -.016, .010)), (1.6, (.008, -.016, .010)), (2.0, (.014, -.024, .004)), (3.0, (.052, -.011, .006)), (3.85, (.046, -.012, .006)), (4.6, (.028, -.016, -.002)), (5.0, None)),
        "footR": keys(T, (2.1, None), (2.8, foot(FR, heel=10)), (3.8, foot(FR, heel=9)), (4.3, None)), "kneeR": keys(T, (2.1, 10), (2.9, 18), (3.8, 18), (4.5, None)),
        "armL": keys(T, (.9, arm(AL, -6, 6, 0, 12)), (1.5, arm(AL, -5, 6, 0, 10)), (2.9, arm(AL, -7, -8, 0, 6)), (3.8, arm(AL, -7, -8, 0, 8)), (4.8, None)), "shL": keys(T, (.9, (0, 4)), (3.0, (2, -5)), (3.8, (2, -5)), (4.8, None))},
        br(0.8), at=dict(atR="head"), twin=True, faces=[[.04, "lookRight", .60], [.22, "blink", .12], [.80, "think", .95], [1.82, "blink", .13], [1.98, "lookLeft", .55], [2.5, "wow", 1.35], [3.95, "blink", .13]])
    # a long stretch: the right arm first and highest, the left one after it and bent; a lean, a slow drift, the arms fall one after the other, a roll of the shoulders
    T = 4.8; sR = lambda w, y=0.0, x=0.0: (w, A(-.262, -.250) + x, A(1.492, 1.476) + y, .052, -1.0, 0.15, -0.35, 0.10, 0.96, 0.10, -0.30, 0.05, -0.95); sL = lambda w, y=0.0, x=0.0: (w, A(.318, .302) + x, A(1.330, 1.318) + y, .060, 1.0, -0.35, -0.25, -0.30, 0.92, 0.06, 0.30, 0.10, -0.94)
    go("stretch", T, {
        "ikR": [(0, sR(0, -.50)), (.35, sR(0, -.40)), (1.15, sR(.85, -.06)), (1.50, sR(1)), (2.15, sR(1, .012, .006)), (2.70, sR(1, .006, -.012)), (3.45, sR(0, -.30, .0)), (T, sR(0, -.30, .0))], "ikL": [(0, sL(0, -.40)), (.60, sL(0, -.30)), (1.40, sL(.85, -.05)), (1.75, sL(1)), (2.30, sL(1, .010, .010)), (2.55, sL(1, .004, 0)), (3.15, sL(0, -.25, .0)), (T, sL(0, -.25, .0))],
        "armR": keys(T, (.20, arm(AR, 1, 6, 0, 8)), (.70, (58, 40, -20, 112, 6, 0)), (1.5, (10, 6, -60, 60, 0, 0)), (2.75, (10, 6, -60, 60, 0, 0)), (3.08, (40, 34, -34, 84, 4, -4)), (3.34, (64, 16, -14, 46, 8, -6)), (3.75, arm(AR, -3, -5, 0, 6)), (4.4, None)), "armL": keys(T, (.35, arm(AL, 1, 6, 0, 8)), (.90, (58, 38, -20, 116, 6, 0)), (1.7, (20, 4, -60, 96, 0, 0)), (2.55, (20, 4, -60, 96, 0, 0)), (2.82, (44, 30, -34, 88, 4, -4)), (3.06, (64, 14, -14, 46, 8, -6)), (3.50, arm(AL, -3, -5, 0, 6)), (4.3, None)),
        "shR": keys(T, (.5, (3, 8)), (1.5, (22, 0)), (2.7, (24, -2)), (3.3, (4, -8)), (3.65, (-4, -4)), (4.0, (4, 5)), (4.4, None)), "shL": keys(T, (.7, (3, 8)), (1.75, (17, 0)), (2.5, (18, -2)), (3.1, (3, -8)), (3.5, (-4, -5)), (3.9, (4, 4)), (4.4, None)),
        "hR": keys(T, (.35, "hold"), (.9, "fist"), (2.0, "fist"), (2.55, "open"), (3.0, "loose"), (4.2, None)), "hL": keys(T, (.5, "hold"), (1.0, "fist"), (2.55, "fist"), (3.0, "loose"), (4.2, None)),
        "hips": keys(T, (.55, (.012, -.036, -.004)), (1.5, (-.004, -.002, .010)), (2.0, (-.010, .004, .012)), (2.65, (-.012, .006, .014)), (3.2, (.016, -.030, 0)), (3.6, (.038, -.010, -.004)), (4.2, None)),
        "hipr": keys(T, (.5, (-3, 3, 2)), (1.5, (-6, -3, 1)), (2.65, (-8, -4, -1)), (3.25, (-3, 3, 4)), (3.7, (-6, -1, 4.4)), (4.3, None)),
        "spine": keys(T, (.5, (2, 6, -2)), (1.5, (-2, -5, 2)), (2.1, (-4, -7, 5)), (2.65, (-5, -7, 6)), (3.3, (2, 5, -4)), (3.8, (2, -1, -3.4)), (4.4, None)),
        "chest": keys(T, (.5, (3, 5, -2)), (1.5, (-3, -8, 2)), (2.1, (-6, -11, 5)), (2.65, (-7, -11, 6)), (3.3, (4, 4, -4)), (3.8, (5, -4, -3)), (4.4, None)),
        "neck": keys(T, (.55, (0, 6, 0)), (1.6, (2, 0, 3)), (2.65, (4, -1, 4)), (3.35, (0, 8, -1)), (3.9, (-2, 3, 1)), (4.5, None)), "head": keys(T, (.55, (2, 2, 0)), (1.5, (4, -4, 4)), (2.2, (6, -7, 6)), (2.65, (7, -7, 6)), (3.30, (0, 8, 0)), (3.65, (-6, 2, 2)), (4.0, (4, -4, 3)), (4.5, None)),
        "footL": keys(T, (1.0, None), (1.6, foot(FL, heel=14)), (2.1, foot(FL, heel=19)), (2.65, foot(FL, heel=20)), (3.10, None)), "footR": keys(T, (1.0, None), (1.6, foot(FR, heel=14)), (2.1, foot(FR, heel=19)), (2.65, foot(FR, heel=20)), (3.10, None))},
        br(0.5), twin=True, faces=[[.95, "soft", .45], [1.40, "yawn", 1.50], [2.90, "blink", .20], [3.55, "smile", 1.0]])

    # ---------------------------------------------------------------- arms folded: one forearm over the other (solved per body so that no arm, hand or sleeve lies in another one, see check.py)
    fL = A((.004, .941, .180, .550, -.695, .462, -.962, 0.250, -.110, .0, -.16, 0.98), (.004, .961, .186, .004, -.684, .729, -.972, 0.150, -.170, .08, -.26, 0.96))
    fR = A((-.008, .812, .175, -.828, -.485, .282, .994, -.018, .106, -.810, -.321, .491), (-.005, .822, .169, -.849, -.436, .297, .997, -.007, -.073, -.879, -.362, .311))
    def foldL(w, dy=0.0, dz=0.0): return (w, fL[0], fL[1] + dy, fL[2] + dz, *fL[3:])
    def foldR(w, dy=0.0, dz=0.0): return (w, fR[0], fR[1] + dy, fR[2] + dz, *fR[3:])
    T = 7.0
    go("fold", T, {
        "ikL": [(0, foldL(0, -.05, .10)), (.30, foldL(0, -.05, .10)), (.80, foldL(.8, .02, .07)), (1.05, foldL(1)), (5.60, foldL(1)), (5.80, foldL(.9, .02, .05)), (6.30, foldL(0, -.05, .10)), (T, foldL(0, -.05, .10))],
        "ikR": [(0, foldR(0, -.05, .06)), (.20, foldR(0, -.05, .06)), (.66, foldR(.85, -.01, .02)), (.90, foldR(1)), (5.72, foldR(1)), (5.92, foldR(.9, -.01, .04)), (6.40, foldR(0, -.05, .06)), (T, foldR(0, -.05, .06))],
        "shL": keys(T, (.15, (-2, -2)), (1.05, (2, 12)), (5.6, (2, 12)), (6.4, None)), "shR": keys(T, (.15, (2, -2)), (.95, (2, 12)), (5.7, (2, 12)), (6.5, None)), "hL": keys(T, (.35, None), (.95, "cross"), (5.6, "cross"), (6.4, None)), "hR": keys(T, (.25, None), (.85, "cross"), (5.7, "cross"), (6.4, None)),
        "armL": keys(T, (.20, arm(AL, -5, 8, 0, 16)), (.60, (58, 40, 10, 72, 20, 0)), (5.95, (58, 38, 10, 70, 20, 0)), (6.45, arm(AL, -2, 3, 0, 4)), (6.8, None)), "armR": keys(T, (.15, arm(AR, -5, 8, 0, 16)), (.50, (58, 38, 10, 66, 20, 0)), (6.05, (58, 36, 10, 66, 20, 0)), (6.55, arm(AR, -2, 3, 0, 4)), (6.85, None)),
        "hips": keys(T, (.30, (.034, -.018, -.004)), (1.1, (.026, -.012, -.004)), (2.1, (.032, -.014, -.003)), (2.7, (-.026, -.018, .004)), (4.3, (-.030, -.018, .004)), (5.2, (.034, -.012, -.004)), (6.0, (.026, -.018, -.004)), (6.6, None)),
        "hipr": keys(T, (1.1, (-3, -1, 3.4)), (2.1, (-4, -1, 3.8)), (2.9, (8, -1, 0)), (4.3, (9, -1, -.4)), (5.3, (-5, -1, 4.0)), (6.6, None)), "spine": keys(T, (1.1, (2, 0, -2.4)), (2.1, (1, 0, -3)), (2.9, (6, 0, .4)), (4.3, (6, 0, .6)), (5.3, (2, 0, -3)), (6.6, None)),
        "chest": keys(T, (.35, (3, 1, -2.6)), (1.1, (2, -5, -2.4)), (2.1, (1, -4, -2.8)), (2.8, (14, -5, .4)), (3.2, (11, -4, .2)), (4.3, (12, -4, .4)), (5.2, (0, -4, -2.8)), (5.9, (3, -1, -2.8)), (6.6, None)),
        "neck": keys(T, (.4, (0, 6, 1)), (1.2, (0, 3, 0)), (2.5, (11, 3, 0)), (4.2, (12, 3, 0)), (5.1, (-1, 4, 0)), (6.5, None)),
        "head": keys(T, (.35, (0, 5, 2)), (1.15, (2, -4, 3)), (2.0, (-3, -2, 3)), (2.4, (22, -3, 3)), (2.8, (17, -2, 2)), (3.5, (20, -4, 4)), (4.2, (17, -2, 3)), (4.55, (2, 5, 0)), (4.85, (-3, -4, -1)), (5.1, (-2, 4, 0)), (5.35, (-2, -3, 1)), (5.9, (1, 1, 2)), (6.6, None)),
        "footL": keys(T, (2.2, None), (2.8, foot(FL, heel=8)), (4.4, foot(FL, heel=7)), (4.9, None)), "kneeL": keys(T, (2.2, 4), (2.9, 14), (4.4, 14), (5.0, 4))},
        br(0.8), twin=True, hold=[1.2, 5.5], faces=[[1.3, "smirk", 1.0], [2.28, "lookLeft", 1.95], [2.45, "blink", .12], [4.4, "blink", .13], [4.8, "soft", .9]])
    # the right hand on the hip, the weight sinks into the left leg
    T = 6.0; hb = ONHIP[R.b["head"]]; hp = lambda w, dz=0.0, dx=0.0: (w, hb[0] + dx, hb[1], hb[2] + dz, *hb[3:])
    go("hip", T, {
        "ikR": [(0, hp(0, .04, -.05)), (.18, hp(0, .04, -.05)), (.62, hp(.9, .01, -.02)), (.82, hp(1)), (5.0, hp(1)), (5.20, hp(.9, .02, -.03)), (5.6, hp(0, .04, -.05)), (T, hp(0, .04, -.05))],
        "armR": keys(T, (.15, arm(AR, -6, 4, 0, 10)), (.45, (58, 6, 20, 62, 20, 0)), (5.25, (58, 6, 20, 60, 20, 0)), (5.65, arm(AR, -2, 2, 0, 3)), (5.9, None)), "shR": keys(T, (.8, (4, -3)), (5.0, (4, -3)), (5.6, None)), "hR": keys(T, (.2, None), (.7, "onhip"), (5.1, "onhip"), (5.6, None)),
        "hips": keys(T, (.20, (.022, -.018, -.004)), (.85, (.052, -.011, -.004)), (1.1, (.046, -.012, -.004)), (2.6, (.049, -.011, -.003)), (4.8, (.046, -.012, -.004)), (5.2, (.034, -.018, -.004)), (5.7, None)),
        "hipr": keys(T, (.2, (-4, 0, 3)), (.85, (-10, 0, 6.2)), (1.15, (-8, 0, 5.4)), (4.8, (-8, 0, 5.4)), (5.6, None)), "spine": keys(T, (.9, (3, .6, -5)), (1.2, (3, .6, -4.2)), (4.8, (3, .6, -4.2)), (5.6, None)),
        "chest": keys(T, (.25, (0, -1, -2.6)), (.95, (9, -3.4, -4.2)), (1.25, (7, -2.6, -3.6)), (2.3, (-4, -3, -3.0)), (2.6, (-2, -2.6, -3.2)), (3.6, (-2, -2.6, -3.2)), (4.3, (8, -2.6, -3.8)), (4.9, (6, -2, -3.4)), (5.6, None)),
        "neck": keys(T, (.9, (0, 4, 2)), (2.0, (-11, 4, 0)), (3.5, (-11, 4, 0)), (4.2, (3, 4, 2)), (5.5, None)), "head": keys(T, (.2, (4, 1, 2)), (.85, (-3, -5, 5)), (1.2, (0, -3, 4)), (1.65, (4, 3, 3)), (1.98, (-21, -2, -3)), (2.35, (-16, -1, -1)), (3.3, (-18, -3, -3)), (3.65, (-10, 5, 0)), (4.1, (8, -4, 5)), (4.5, (4, -3, 4)), (5.5, None)),
        "armL": keys(T, (.9, arm(AL, 1, -3, 2, -3)), (2.5, arm(AL, -1, 6, 0, 8)), (3.6, arm(AL, -1, 5, 0, 7)), (4.4, arm(AL, 1, -3, 2, -2)), (5.5, None)), "footR": keys(T, (.3, None), (.9, foot(FR, heel=8)), (4.8, foot(FR, heel=7)), (5.3, None)), "kneeR": keys(T, (.9, 17), (4.8, 16), (5.4, 10))},
        br(0.9), twin=True, hold=[1.3, 4.8], faces=[[.9, "grin", .9], [1.82, "lookRight", 1.75], [2.0, "blink", .12], [3.62, "blink", .13], [4.0, "smile", .9]])
    # the right hand at the chin, a look up, a thought
    T = 2.8; cn = lambda w, dy=0.0, dz=0.0: (w, A(-.062, -.058), A(1.147, 1.148) + dy, A(.203, .197) + dz, -.75, -1.0, -.10, .30, .86, -.20, -.40, .30, .86)
    go("ponder", T, {
        "ikR": [(0, cn(0, -.16, .04)), (.12, cn(0, -.16, .04)), (.52, cn(.85, -.03, .03)), (.70, cn(1)), (1.90, cn(1)), (2.05, cn(.9, -.02, .03)), (2.45, cn(0, -.16, .04)), (T, cn(0, -.16, .04))], "armR": keys(T, (.10, arm(AR, 2, -4)), (.40, (60, 40, 0, 110, 10, 0)), (2.1, (60, 36, 0, 100, 10, 0)), (2.5, arm(AR, -2, 3, 0, 3)), (2.75, None)),
        "hR": keys(T, (.2, None), (.6, "chin"), (1.95, "chin"), (2.4, None)), "shR": keys(T, (.6, (4, 8)), (1.9, (4, 8)), (2.4, None)), "chest": keys(T, (.15, (5, -1, -3)), (.62, (-3, -3, -1)), (.9, (0, -2, -1.6)), (1.9, (-1, -2, -1.6)), (2.45, None)), "hips": keys(T, (.6, (.036, -.012, -.004)), (1.9, (.036, -.013, -.004)), (2.5, None)),
        "neck": keys(T, (.6, (3, 3, 2)), (1.9, (3, 2, 3)), (2.4, None)), "head": keys(T, (.12, (0, 3, 2)), (.55, (8, -6, 7)), (.85, (6, -4, 5)), (1.5, (10, -8, 8)), (1.9, (8, -5, 6)), (2.15, (3, 5, 2)), (2.45, None)), "armL": keys(T, (.6, arm(AL, 0, 5, 0, 10)), (1.9, arm(AL, 0, 5, 0, 10)), (2.5, None))},
        br(0.6), at=dict(atR="head"), twin=True, faces=[[.45, "think", 1.55], [.62, "lookLeft", 1.25], [2.02, "blink", .13]])

    # ---------------------------------------------------------------- asked for: a wave, a leap, a thumb
    def wv(c, t, sec):
        breathe(c, t, sec, 0.8, 1); k = ease(0.40, 0.62, t) * (1 - ease(1.80, 2.10, t)); w_ = S(t - 0.46, 0.50); l_ = S(t - 0.46, 0.50, -.14)
        add(c, "hips", 0.007 * k * S(t - 0.46, 0.50, -.10), 0, 0); add(c, "chest", 1.5 * k * l_, 0, -2.4 * k * w_); add(c, "shR", 2.5 * k * w_, 0); add(c, "armL", 0, 2.5 * k * l_, 0, 3 * k * l_, 0, 0); add(c, "armR", 0, 0, -12 * k * w_, -22 * k * w_, 0, 13 * k * l_); add(c, "head", -1.5 * k * l_, 0, -3.0 * k * l_)
    T = 2.9
    go("wave", T, {
        "armR": keys(T, (0.13, arm(AR, -1, -10, 0, 6, 0, -8)), (0.32, (60, 34, -40, 104, 0, -10)), (0.50, (42, 24, -82, 100, -10, 6)), (0.66, (50, 24, -78, 104, -10, 0)), (1.90, (50, 24, -78, 104, -10, 0)), (2.10, (52, 34, -60, 88, 0, 6)), (2.36, (65, 24, -18, 46, 8, -6)), (2.66, arm(AR, 1, -4, -2, -2)), (2.8, None)),
        "shR": keys(T, (0.12, (-2, -2)), (0.42, (16, 2)), (2.0, (15, 2)), (2.6, None)), "hR": keys(T, (0.15, None), (0.45, "open"), (2.0, "open"), (2.6, None)),
        "chest": keys(T, (0.14, (-3, 1, -1.0)), (0.52, (7, -5, -9)), (0.75, (5, -4, -7)), (1.95, (5, -4, -7)), (2.6, None)), "head": keys(T, (0.16, (2, 5, 0)), (0.50, (-3, -9, 9)), (0.75, (-2, -6, 6)), (1.9, (-2, -6, 6)), (2.25, (0, 2, 3)), (2.6, None)),
        "hips": keys(T, (0.15, (0.026, -0.022, -0.004)), (0.50, (0.044, -0.013, -0.002)), (0.75, (0.040, -0.014, -0.003)), (1.95, (0.040, -0.014, -0.003)), (2.6, None)), "armL": keys(T, (0.6, arm(AL, -6, 0, 0, 4)), (1.95, arm(AL, -6, 0, 0, 4)), (2.6, None))},
        wv, twin=True, free=False, soft=0.6, faces=[[.28, "grin", 1.75], [1.2, "blink", .12], [2.15, "smile", .7]])
    # crouch, leap (a real flight: the height comes from the push), land wide, arms thrown out, two dying bounces, steps back one foot at a time
    G, RISE = 9.81, 0.20; V0 = (2 * G * RISE) ** 0.5; AIR = 2 * V0 / G; T0, YB, YT = 0.36, -0.125, 0.050; PUSH = 2 * (YT - YB) / V0; T1 = T0 + PUSH; T2 = T1 + AIR; DOWN = 2 * (YT + 0.095) / V0; T3 = T2 + DOWN
    WL, WR = foot(FL, 0.058, 0, 0.010, 10), foot(FR, -0.030, 0, -0.010, -4)
    def ch(c, t, sec):
        y = c["hips"].copy(); u = t - T1
        if T0 <= t < T1: y[1] = YB + (YT - YB) * ((t - T0) / PUSH) ** 2
        elif T1 <= t < T2: y[1] = YT + V0 * u - G * u * u / 2
        elif T2 <= t < T3: w = t - T2; y[1] = YT - V0 * w + V0 / DOWN * w * w / 2
        elif T3 <= t < T3 + 0.8: w = t - T3; y[1] = -0.095 + (0.095 - 0.028) * (1 - np.exp(-w / 0.16) * np.cos(2 * np.pi * w / 0.40)); k = ease(0.55, 0.8, w); y[1] = y[1] * (1 - k) - 0.028 * k
        c["hips"] = y
        if T1 <= t < T2:
            q = V0 * u - G * u * u / 2; k = ease(0, AIR, u); tuck = 0.055 * np.sin(np.pi * u / AIR) ** 1.6
            for n_, a_, b_ in (("footL", FL, WL), ("footR", FR, WR)): f = np.array(a_, float) + (np.array(b_, float) - np.array(a_, float)) * k; f[1] = max(0.0, q + tuck); f[4] = 36 * (1 - ease(0.1, AIR, u)) + 24 * ease(0.1, AIR, u); c[n_] = f
        elif T2 <= t < T2 + 0.09:
            for n_, b_ in (("footL", WL), ("footR", WR)): f = np.array(b_, float); f[4] = 24 * (1 - ease(0, 0.09, t - T2)); c[n_] = f
        if t >= T3:
            w = t - T3; k = np.exp(-w / 0.55) * (1 - ease(0.95, 1.2, w)); x = np.sin(2 * np.pi * (w - 0.06) / 0.40); x2 = np.sin(2 * np.pi * (w - 0.12) / 0.40)
            add(c, "armL", 9 * k * x, 0, 0, 11 * k * x2, 0, 0); add(c, "armR", 9 * k * x2, 0, 0, 11 * k * np.sin(2 * np.pi * (w - 0.17) / 0.40), 0, 0); add(c, "head", 0, 3 * k * x2, 0); add(c, "chest", 0, 2 * k * x, 0)
        breathe(c, t, sec, 0.8, 1)
    out = (30, 12, -62, 102, -34, -14); back = (62, -30, 0, 34, 24, 10); T = 2.9
    go("cheer", T, {
        "hips": keys(T, (T0, (-0.004, YB, -0.020)), (T1, (-0.010, YT, 0.006)), (T2, (-0.004, YT, 0.004)), (T3, (0.004, -0.095, -0.012)), (T3 + 0.8, (0.004, -0.028, -0.004)), (1.98, (0.030, -0.024, -0.004)), (2.25, (0.034, -0.020, -0.004)), (2.45, (-0.018, -0.022, -0.004)), (2.72, None)),
        "footL": keys(T, (T0 + 0.02, None), (T1, foot(FL, heel=36)), (T2, foot(WL, heel=24)), (T2 + 0.09, WL), (2.26, WL), (2.36, foot(WL, heel=14)), (2.41, foot(WL, -0.002, 0.016, 0, 0, 17)), (2.49, foot(FL, 0.020, 0.028, 0.004, 3, 12)), (2.58, foot(FL, 0.001, 0.004, 0, 0, 2)), (2.63, None)),
        "footR": keys(T, (T0 + 0.02, None), (T1, foot(FR, heel=36)), (T2, foot(WR, heel=24)), (T2 + 0.09, WR), (1.82, WR), (1.94, foot(WR, heel=14)), (1.99, foot(WR, 0.001, 0.016, 0, 0, 17)), (2.08, foot(FR, -0.012, 0.028, -0.004, -2, 12)), (2.18, foot(FR, -0.001, 0.004, 0, 0, 2)), (2.23, None)),
        "armL": keys(T, (0.14, arm(AL, -9, 8, 0, 10)), (T0 - 0.02, back), (T1 + 0.02, (54, 40, -30, 84, 0, 8)), (T1 + 0.22, (6, 16, -66, 70, -34, -14)), (T2 + 0.06, (20, 12, -62, 92, -34, 4)), (T3 + 0.06, (46, 16, -50, 110, -28, 10)), (T3 + 0.28, out), (1.92, out), (2.14, (44, 22, -40, 92, -10, 6)), (2.40, (62, 18, -16, 54, 10, 6)), (2.66, arm(AL, 1, -3, 0, -2)), (2.8, None)),
        "armR": keys(T, (0.16, arm(AR, -9, 8, 0, 10)), (T0, back), (T1 + 0.05, (54, 40, -30, 84, 0, 8)), (T1 + 0.26, (4, 16, -66, 72, -34, -14)), (T2 + 0.09, (18, 12, -62, 94, -34, 4)), (T3 + 0.10, (44, 16, -50, 112, -28, 10)), (T3 + 0.33, out), (1.98, out), (2.20, (44, 22, -40, 92, -10, 6)), (2.46, (62, 18, -16, 54, 10, 6)), (2.70, arm(AR, 1, -3, 0, -2)), (2.82, None)),
        "shL": keys(T, (T0, (-5, -4)), (T1 + 0.2, (14, 0)), (T3, (3, 0)), (T3 + 0.28, (12, 0)), (1.95, (10, 0)), (2.5, None)), "shR": keys(T, (T0, (-5, -4)), (T1 + 0.2, (14, 0)), (T3, (3, 0)), (T3 + 0.3, (12, 0)), (2.0, (10, 0)), (2.5, None)),
        "hL": keys(T, (T0, "hold"), (T1 + 0.15, "open"), (2.0, "open"), (2.5, None)), "hR": keys(T, (T0, "hold"), (T1 + 0.15, "open"), (2.0, "open"), (2.5, None)),
        "hipr": keys(T, (T0, (-2, 14, 0)), (T1 + 0.04, (-2, -3, 0)), (T2, (-2, 2, 0)), (T3, (0, 10, 0)), (T3 + 0.32, (0, 0, 0)), (2.1, (-1, 1, 2)), (2.7, None)),
        "spine": keys(T, (T0, (0, 14, 0)), (T1 + 0.10, (0, -9, 0)), (T2, (0, 3, 0)), (T3 + 0.03, (0, 11, 0)), (T3 + 0.36, (0, -4, 0)), (T3 + 0.62, (0, 0, 0)), (2.1, (0, -1, -1)), (2.7, None)),
        "chest": keys(T, (T0, (0, 8, 0)), (T1 + 0.14, (0, -13, 0)), (T2, (0, -2, 0)), (T3 + 0.05, (0, 8, 0)), (T3 + 0.40, (0, -8, 0)), (T3 + 0.66, (0, -4, 0)), (2.1, (0, -5, -1)), (2.7, None)),
        "neck": keys(T, (T0, (0, -8, 0)), (T1 + .15, (0, 2, 0)), (T3, (0, -2, 0)), (2.1, (0, 2, 0)), (2.7, None)), "head": keys(T, (T0, (0, -17, 0)), (T1 + 0.18, (0, -9, 3)), (T2, (0, -4, 2)), (T3 + 0.07, (0, -13, 0)), (T3 + 0.42, (0, -5, 5)), (T3 + 0.70, (0, -8, 4)), (2.1, (0, -6, 4)), (2.7, None)),
        "kneeL": keys(T, (T0, 14), (T1, 4), (T3, 14), (2.3, 8), (2.7, None)), "kneeR": keys(T, (T0, 14), (T1, 6), (T3, 14), (2.3, 10), (2.7, None))},
        ch, twin=True, free=False, soft=0.35, faces=[[.20, "wow", .34], [.54, "laugh", 1.60], [2.20, "grin", .55]])
    # nod, thumb up: the forearm goes forward and up, the fist beside the shoulder, clear of the chest
    T = 2.6; th = lambda w, y=0.0, z=0.0: (w, A(-.286, -.268), A(1.060, 1.052) + y, A(.226, .214) + z, -0.60, -1.0, -0.40, 0.22, 0.16, 0.96, -0.97, 0.12, 0.10)
    go("thumb", T, {
        "armR": keys(T, (0.12, arm(AR, -1, -6)), (0.40, (62, 30, -10, 98, 0, 0)), (1.75, (62, 30, -10, 94, 0, 0)), (2.3, arm(AR, -1, 4, 0, 4)), (2.5, None)), "ikR": [(0, th(0, -.16)), (0.10, th(0, -.16)), (0.40, th(.9, .02)), (0.52, th(1, .034, .010)), (0.70, th(1)), (1.10, th(1, .004)), (1.75, th(1, -.002)), (1.95, th(.85, .0, -.01)), (2.30, th(0, -.14)), (T, th(0, -.14))],
        "hR": keys(T, (0.12, None), (0.36, "thumb"), (1.85, "thumb"), (2.3, None)), "shR": keys(T, (0.12, (-2, -2)), (0.5, (5, 4)), (1.8, (4, 4)), (2.3, None)), "hips": keys(T, (.14, (.026, -.022, -.004)), (.50, (.038, -.011, .002)), (1.8, (.035, -.013, 0)), (2.3, None)),
        "head": keys(T, (0.14, (0, 5, 1)), (0.42, (-2, -10, 4)), (0.66, (-3, 8, 4)), (0.90, (-3, -5, 4)), (1.16, (-3, 5, 4)), (1.5, (-3, -4, 4)), (2.2, None)), "neck": keys(T, (.5, (-1, 2, 1)), (1.8, (-1, 2, 1)), (2.3, None)), "chest": keys(T, (0.14, (-2, 1, -2.4)), (0.5, (9, -5, -4.6)), (0.8, (7, -3, -4)), (1.75, (7, -3, -4)), (2.3, None)), "armL": keys(T, (.6, arm(AL, -1, -3, 0, 2)), (1.8, arm(AL, -1, -3, 0, 2)), (2.4, None))},
        br(0.8), twin=True, free=False, soft=0.7, faces=[[.36, "grin", 1.55], [.58, "wink", .42]])
    # ---------------------------------------------------------------- small moves (0.9 to 1.6 s)
    T = 1.4
    go("shrug", T, {"shL": keys(T, (.12, (-3, 0)), (.40, (13, 5)), (.80, (11, 5)), (1.10, (-2, 0)), (1.3, None)), "shR": keys(T, (.12, (-3, 0)), (.42, (13, 5)), (.82, (11, 5)), (1.12, (-2, 0)), (1.32, None)),
        "armL": keys(T, (.12, arm(AL, -1, -1)), (.42, arm(AL, -9, 8, -22, 48, -44, -14)), (.80, arm(AL, -8, 8, -20, 44, -42, -12)), (1.2, None)), "armR": keys(T, (.12, arm(AR, -1, -1)), (.45, arm(AR, -7, 6, -22, 44, -44, -14)), (.82, arm(AR, -6, 6, -20, 40, -42, -12)), (1.2, None)), "hL": keys(T, (.4, "flat"), (.85, "flat"), (1.2, None)), "hR": keys(T, (.4, "flat"), (.85, "flat"), (1.2, None)),
        "head": keys(T, (.12, (0, 3, 1)), (.42, (2, -2, 9)), (.80, (1, -1, 8)), (1.1, (1, 1, 1)), (1.3, None)), "neck": keys(T, (.42, (0, 1, 3)), (.80, (0, 2, 3)), (1.2, None)), "chest": keys(T, (.40, (3, -5, -2)), (.80, (3, -4, -2)), (1.2, None)), "hips": keys(T, (.14, (.030, -.020, -.004)), (.45, (.030, -.010, 0)), (.85, (.030, -.012, 0)), (1.2, None))}, br(0.4), twin=True, faces=[[.26, "flat", .75], [.40, "wow", .30], [1.0, "blink", .12]])
    T = 1.5
    go("roll", T, {"shR": keys(T, (.22, (5, 10)), (.46, (14, 2)), (.72, (7, -12)), (.98, (-3, -5)), (1.22, (2, 2)), (1.4, None)), "shL": keys(T, (.46, (3, 0)), (.98, (-2, 1)), (1.4, None)), "armR": keys(T, (.25, arm(AR, 0, 6, 0, 8)), (.50, arm(AR, -6, 2, 0, 14)), (.80, arm(AR, -3, -8, 0, 4)), (1.1, arm(AR, 1, 2)), (1.4, None)), "chest": keys(T, (.25, (-1, -1, -3.4)), (.70, (6, -3, -1.6)), (1.1, (3, -1, -3)), (1.4, None)),
        "head": keys(T, (.25, (2, 2, 4)), (.55, (6, 1, 8)), (.90, (-2, -2, -2)), (1.2, (2, -2, 3)), (1.4, None)), "neck": keys(T, (.5, (2, 4, 3)), (.95, (-1, 3, -1)), (1.4, None)), "hips": keys(T, (.5, (.034, -.012, -.004)), (1.0, (.026, -.016, -.004)), (1.4, None))}, br(0.5), twin=True, faces=[[.45, "blink", .42]])
    T = 1.5
    go("shoes", T, {"head": keys(T, (.10, (1, -5, 2)), (.36, (-9, 20, 0)), (.62, (-7, 16, 1)), (.95, (-8, 18, 0)), (1.18, (0, -6, 3)), (1.38, None)), "neck": keys(T, (.12, (0, 3, 1)), (.45, (-3, 13, 0)), (.95, (-3, 12, 0)), (1.25, (0, 3, 1)), (1.42, None)), "chest": keys(T, (.45, (0, 4, -2)), (.95, (0, 4, -2)), (1.3, None)), "spine": keys(T, (.45, (1, 4, -2.6)), (.95, (1, 4, -2.6)), (1.3, None)),
        "footR": keys(T, (.30, None), (.42, foot(FR, heel=-13)), (.54, pivot(FR, "right", -29, "heel", -14)), (.66, pivot(FR, "right", -29, "heel", -11)), (.80, pivot(FR, "right", -18, "heel", -14)), (.96, pivot(FR, "right", -18, "heel", -12)), (1.06, foot(FR, heel=-12)), (1.18, None)), "hips": keys(T, (.4, (.042, -.018, -.010)), (1.0, (.042, -.018, -.010)), (1.35, None)), "kneeR": keys(T, (.5, 6), (.8, 14), (1.2, 10)), "armL": keys(T, (.45, arm(AL, -2, 5, 0, 6)), (1.0, arm(AL, -2, 5, 0, 6)), (1.35, None)), "armR": keys(T, (.45, arm(AR, -2, 4, 0, 6)), (1.0, arm(AR, -2, 4, 0, 6)), (1.35, None))}, br(0.4), twin=True, faces=[[.12, "blink", .11], [1.06, "blink", .12]])
    T = 1.1
    go("tilt", T, {"head": keys(T, (.10, (-1, 1, 1)), (.34, (4, -2, 13)), (.52, (3, -1, 10)), (.72, (3, -2, 10.5)), (.92, (0, -2, .6)), (1.05, None)), "neck": keys(T, (.36, (2, 3, 5)), (.72, (2, 3, 4)), (1.0, None)), "chest": keys(T, (.40, (4, -2, -1.6)), (.72, (4, -2, -1.8)), (1.0, None)), "shL": keys(T, (.4, (-3, 0)), (.75, (-3, 0)), (1.0, None)), "shR": keys(T, (.4, (4, 0)), (.75, (4, 0)), (1.0, None)), "hips": keys(T, (.4, (.036, -.013, -.004)), (.75, (.035, -.013, -.004)), (1.0, None))}, br(0.4), twin=True, faces=[[.26, "soft", .6]])
    T = 1.6
    go("settle", T, {"hips": keys(T, (.18, (.022, -.008, -.004)), (.52, (.052, -.014, -.002)), (.80, (.044, -.016, -.003)), (1.15, (.027, -.015, -.004)), (1.4, None)), "hipr": keys(T, (.18, (-4, 0, 2.4)), (.55, (-7, 0, 6.4)), (.85, (-6, 0, 5)), (1.2, (-5, 0, 3.2)), (1.45, None)), "spine": keys(T, (.58, (2, .6, -5.4)), (.9, (2, .6, -4.2)), (1.45, None)), "chest": keys(T, (.2, (2, -4, -2)), (.6, (4, 0, -4.2)), (1.0, (3, -2, -3.2)), (1.45, None)), "shL": keys(T, (.2, (4, 1)), (.6, (-4, 0)), (1.0, (0, 0)), (1.4, None)), "shR": keys(T, (.22, (5, 1)), (.62, (-3, 0)), (1.0, (2, 0)), (1.4, None)),
        "head": keys(T, (.22, (-4, -2, 2)), (.60, (-9, 2, 5)), (1.0, (-5, -1, 3)), (1.45, None)), "neck": keys(T, (.6, (-3, 5, 2)), (1.4, None)), "kneeR": keys(T, (.55, 17), (1.0, 13), (1.4, 10))}, br(0.3), twin=True, faces=[[.55, "blink", .14]])
    T = 1.5
    go("swing", T, {"hips": keys(T, (.20, (.020, -.016, -.016)), (.48, (.012, .000, .020)), (.80, (.018, -.012, -.014)), (1.12, (.026, -.015, .000)), (1.4, None)), "hipr": keys(T, (.2, (-4, 3, 2)), (.5, (-3, -3, 1)), (.85, (-4, 2, 2.6)), (1.4, None)), "footL": keys(T, (.28, None), (.50, foot(FL, heel=14)), (.72, None)), "footR": keys(T, (.28, None), (.50, foot(FR, heel=14)), (.72, None)),
        "armL": keys(T, (.20, arm(AL, -4, -15, 0, 0)), (.50, arm(AL, -5, 24, 0, 16)), (.84, arm(AL, -3, -12, 0, 2)), (1.14, arm(AL, 0, 6, 0, 4)), (1.4, None)), "armR": keys(T, (.20, arm(AR, -4, -15, 0, 0)), (.52, arm(AR, -5, 24, 0, 16)), (.86, arm(AR, -3, -12, 0, 2)), (1.16, arm(AR, 0, 6, 0, 4)), (1.4, None)), "chest": keys(T, (.22, (2, 2, -2)), (.52, (2, -5, -1)), (.86, (3, 0, -2.6)), (1.4, None)), "head": keys(T, (.22, (0, 3, 2)), (.52, (4, -8, 4)), (.9, (1, 1, 2)), (1.4, None))}, br(0.3), twin=True, faces=[[.36, "grin", .7]])
    T = 1.3
    def bo(c, t, sec): breathe(c, t, sec, 0.3)
    up = lambda h: (foot(FL, heel=h), foot(FR, heel=h))
    go("bounce", T, {"hips": keys(T, (.14, (.014, -.028, 0)), (.34, (.004, .016, .016)), (.54, (.006, -.022, .010)), (.74, (.004, .014, .016)), (.96, (.022, -.024, 0)), (1.15, (.030, -.011, -.004)), (1.25, None)), "footL": keys(T, (.16, None), (.34, up(20)[0]), (.53, up(4)[0]), (.74, up(19)[0]), (.95, None)), "footR": keys(T, (.16, None), (.34, up(20)[1]), (.53, up(4)[1]), (.74, up(19)[1]), (.95, None)), "chest": keys(T, (.14, (2, 2, -2)), (.36, (1, -5, -1)), (.56, (1, 0, -1)), (.76, (1, -5, -1)), (1.0, (3, 1, -2.6)), (1.25, None)), "shL": keys(T, (.36, (4, 0)), (.56, (-1, 0)), (.76, (4, 0)), (1.0, (-2, 0)), (1.25, None)), "shR": keys(T, (.36, (5, 0)), (.56, (0, 0)), (.76, (5, 0)), (1.0, (-1, 0)), (1.25, None)),
        "head": keys(T, (.14, (0, 3, 2)), (.36, (2, -6, 3)), (.56, (3, 1, 3)), (.76, (4, -6, 3)), (1.02, (1, 3, 2)), (1.25, None)), "armL": keys(T, (.34, arm(AL, -5, 4, 0, 12)), (.74, arm(AL, -5, 4, 0, 12)), (1.2, None)), "armR": keys(T, (.34, arm(AR, -5, 4, 0, 12)), (.74, arm(AR, -5, 4, 0, 12)), (1.2, None))}, bo, twin=True, faces=[[.24, "grin", .85]])
    T = 1.2
    go("glance", T, {"head": keys(T, (.08, (-4, 1, 3)), (.32, (31, -4, 5)), (.50, (25, -2, 4)), (.72, (27, -3, 4)), (.90, (9, 7, 2)), (1.10, None)), "neck": keys(T, (.10, (-2, 4, 1)), (.38, (19, 3, 1)), (.56, (16, 4, 1)), (.74, (16, 4, 1)), (1.10, None)), "chest": keys(T, (.12, (1, -2, -2.8)), (.46, (17, -3, -4)), (.64, (13, -2, -3.4)), (.78, (13, -2, -3.2)), (1.12, None)), "spine": keys(T, (.46, (5, .6, -3.4)), (.78, (4, .6, -3)), (1.12, None)), "hips": keys(T, (.12, (.026, -.018, -.004)), (.46, (.038, -.012, 0)), (.80, (.034, -.016, -.002)), (1.1, None)), "hipr": keys(T, (.48, (-1, 0, 3.8)), (.8, (-2, 0, 3.6)), (1.12, None)), "shL": keys(T, (.46, (0, -5)), (.8, (0, -4)), (1.1, None)), "shR": keys(T, (.46, (1, 6)), (.8, (1, 5)), (1.1, None))}, br(0.3), twin=True, faces=[[.02, "lookLeft", .78], [.14, "blink", .12], [.80, "blink", .12]])
    # a short hop on the spot
    T = 1.2; HR = 0.085; HV = (2 * G * HR) ** 0.5; HA = 2 * HV / G; H0, H1 = .20, .20 + 2 * (.03 + .075) / HV; H2 = H1 + HA; HD = 2 * (.03 + .062) / HV
    def ho(c, t, sec):
        breathe(c, t, sec, 0.3); y = c["hips"].copy(); u = t - H1
        if H0 <= t < H1: y[1] = -.075 + .105 * ((t - H0) / (H1 - H0)) ** 2
        elif H1 <= t < H2:
            y[1] = .03 + HV * u - G * u * u / 2
            for n_, a_ in (("footL", FL), ("footR", FR)): f = np.array(a_, float); f[1] = max(0.0, HV * u - G * u * u / 2 + 0.022 * np.sin(np.pi * u / HA)); f[4] = 30 * (1 - ease(.05, HA, u)) + 12 * ease(.05, HA, u); c[n_] = f
        elif H2 <= t < H2 + HD: w = t - H2; y[1] = .03 - HV * w + HV / HD * w * w / 2
        if H2 <= t < H2 + .07:
            for n_, a_ in (("footL", FL), ("footR", FR)): f = np.array(a_, float); f[4] = 12 * (1 - ease(0, .07, t - H2)); c[n_] = f
        c["hips"] = y
    go("hop", T, {"hips": keys(T, (H0, (.006, -.075, -.010)), (H1, (.004, .03, .004)), (H2, (.004, .03, .004)), (H2 + HD, (.012, -.062, -.008)), (H2 + HD + .18, (.028, -.004, -.002)), (1.12, None)), "footL": keys(T, (H0 + .02, None), (H1, foot(FL, heel=30)), (H2, foot(FL, heel=12)), (H2 + .07, None)), "footR": keys(T, (H0 + .02, None), (H1, foot(FR, heel=30)), (H2, foot(FR, heel=12)), (H2 + .07, None)), "armL": keys(T, (H0, arm(AL, -4, -18, 0, 14)), (H1 + .06, arm(AL, -24, 14, 0, 36)), (H2 + .08, arm(AL, -8, 4, 0, 26)), (H2 + .34, arm(AL, 1, -2)), (1.15, None)), "armR": keys(T, (H0, arm(AR, -4, -18, 0, 14)), (H1 + .08, arm(AR, -24, 14, 0, 36)), (H2 + .10, arm(AR, -8, 4, 0, 26)), (H2 + .36, arm(AR, 1, -2)), (1.15, None)),
        "hipr": keys(T, (H0, (-4, 8, 2)), (H1, (-3, -2, 1)), (H2 + HD, (-4, 6, 2)), (1.1, None)), "spine": keys(T, (H0, (1, 8, -1)), (H1 + .04, (1, -5, 0)), (H2 + HD, (1, 6, -1)), (1.1, None)), "chest": keys(T, (H0, (2, 4, -2)), (H1 + .06, (2, -7, -1)), (H2 + HD, (2, 4, -2)), (1.12, None)), "head": keys(T, (H0, (0, -9, 1)), (H1 + .10, (2, -6, 4)), (H2 + HD, (1, -7, 2)), (1.12, None)), "shL": keys(T, (H0, (-3, -2)), (H1 + .08, (8, 0)), (H2 + HD, (0, 0)), (1.1, None)), "shR": keys(T, (H0, (-3, -2)), (H1 + .08, (9, 0)), (H2 + HD, (1, 0)), (1.1, None))}, ho, twin=True, soft=0.5, faces=[[.22, "grin", .75]])
    # ---------------------------------------------------------------- moves with a face of their own (asked for, except sneeze and stumble, which the planner may pick)
    # two hands that meet in front of the chest: d = half the gap between the wrists
    def cl(sd, w, d, y=0.0, z=0.0): m = 1 if sd == "L" else -1; return (w, m * d, 1.02 + y, .28 + z, m * .60, -.80, -.10, -m * .10, .45, .88, m * 1.0, 0.0, 0.0)
    T = 2.4; CT = (.62, .88, 1.14, 1.40, 1.66)                                    # five claps a quarter of a second apart
    def clp(c, t, sec):
        breathe(c, t, sec, 0.5); k = ease(.35, .6, t) * (1 - ease(1.85, 2.15, t)); b = S(t - .62, .26, .25) * k              # b: +1 at every clap
        add(c, "chest", 0, -0.9 * b, 0); add(c, "head", 0, -1.2 * b - 2 * k, 0); add(c, "hips", 0, 0.004 * b, 0)
    cK = lambda sd: [(0, cl(sd, 0, .17)), (.20, cl(sd, 0, .17)), (.40, cl(sd, 1, .17))] + [x for t in CT for x in ((t - .13, cl(sd, 1, .16)), (t, cl(sd, 1, .062)))] + [(1.92, cl(sd, 1, .17)), (2.2, cl(sd, 0, .17)), (T, cl(sd, 0, .17))]
    go("clap", T, {"ikL": cK("L"), "ikR": cK("R"), "armL": keys(T, (.2, arm(AL, -6, 6, 0, 12)), (.45, (62, 40, 0, 96, 0, 0)), (1.9, (62, 40, 0, 96, 0, 0)), (2.25, None)), "armR": keys(T, (.2, arm(AR, -6, 6, 0, 12)), (.45, (62, 40, 0, 96, 0, 0)), (1.9, (62, 40, 0, 96, 0, 0)), (2.25, None)),
        "hL": keys(T, (.3, None), (.55, "flat"), (1.9, "flat"), (2.2, None)), "hR": keys(T, (.3, None), (.55, "flat"), (1.9, "flat"), (2.2, None)), "shL": keys(T, (.5, (3, 2)), (1.9, (3, 2)), (2.2, None)), "shR": keys(T, (.5, (3, 2)), (1.9, (3, 2)), (2.2, None)),
        "hips": keys(T, (.3, (.030, -.016, -.004)), (1.9, (.030, -.016, -.004)), (2.25, None))}, clp, twin=True, free=False, soft=0.5, faces=[[.25, "grin", 1.9], [1.05, "blink", .12], [2.15, "smile", .4]])
    # an arm straight out ahead and a little to its left, the first finger along it; the head and the eyes go there first
    T = 2.8; pt = lambda w, y=0.0, z=0.0: (w, .05, 1.115 + y, .40 + z, -.50, -1.0, -.20, .36, .03, .93, 0.0, 1.0, 0.0)
    go("point", T, {"ikR": [(0, pt(0, -.10, -.14)), (.12, pt(0, -.10, -.14)), (.62, pt(1)), (.74, pt(1, .01, .01)), (1.75, pt(1, .01, .01)), (2.05, pt(.8, -.04, -.04)), (2.4, pt(0, -.10, -.14)), (T, pt(0, -.10, -.14))],
        "armR": keys(T, (.12, arm(AR, -2, 6)), (.5, (50, 56, 0, 30, 0, 0)), (1.8, (50, 56, 0, 30, 0, 0)), (2.5, arm(AR, -2, 3, 0, 3)), (2.75, None)), "hR": keys(T, (.25, None), (.55, "point"), (1.9, "point"), (2.3, None)), "shR": keys(T, (.5, (6, 10)), (1.8, (6, 10)), (2.4, None)),
        "head": keys(T, (.10, (4, 3, 2)), (.40, (11, 0, 1)), (.70, (9, 1, 2)), (1.75, (9, 1, 2)), (2.1, (3, 0, 2)), (2.55, None)), "neck": keys(T, (.4, (4, 1, 0)), (1.75, (4, 1, 0)), (2.4, None)), "chest": keys(T, (.12, (-1, 0, -2.6)), (.55, (12, -1, -3.4)), (1.8, (12, -1, -3.4)), (2.4, None)), "spine": keys(T, (.55, (4, .6, -3)), (1.8, (4, .6, -3)), (2.4, None)),
        "hips": keys(T, (.2, (.026, -.018, -.004)), (.62, (.040, -.012, .004)), (1.8, (.040, -.012, .004)), (2.5, None)), "armL": keys(T, (.5, arm(AL, 0, 4, 0, 6)), (1.8, arm(AL, 0, 4, 0, 6)), (2.5, None))},
        br(0.6), at=dict(atR="chest"), twin=True, free=False, soft=0.6, faces=[[.02, "lookLeft", 1.9], [.20, "blink", .12], [2.0, "smile", .6]])
    # a small polite bow from the hips, hands slid forward, the eyes lowered
    T = 3.0
    go("bow", T, {"hipr": keys(T, (.30, (-5, -2, 3.6)), (1.0, (-4, 15, 2.6)), (1.6, (-4, 15, 2.6)), (2.4, None)), "spine": keys(T, (.30, (2, 0, -3.0)), (1.0, (1, 12, -2)), (1.6, (1, 12, -2)), (2.4, None)), "chest": keys(T, (.30, (3, 0, -2.8)), (1.0, (2, 9, -2)), (1.6, (2, 9, -2)), (2.4, None)),
        "neck": keys(T, (1.0, (0, 6, 1)), (1.6, (0, 6, 1)), (2.4, None)), "head": keys(T, (.30, (1, -1, 2.4)), (1.0, (0, 8, 1)), (1.6, (0, 8, 1)), (2.4, None)), "hips": keys(T, (.30, (.030, -.013, -.004)), (1.0, (.026, -.018, -.058)), (1.6, (.026, -.018, -.058)), (2.4, None)), "kneeL": keys(T, (1.0, 8), (1.6, 8), (2.4, None)), "kneeR": keys(T, (1.0, 14), (1.6, 14), (2.4, None)),
        "armL": keys(T, (.35, arm(AL, 0, 4, 0, 8)), (1.0, arm(AL, 3, 20, 4, 12)), (1.6, arm(AL, 3, 20, 4, 12)), (2.4, None)), "armR": keys(T, (.35, arm(AR, 0, 4, 0, 8)), (1.0, arm(AR, 3, 20, 4, 12)), (1.6, arm(AR, 3, 20, 4, 12)), (2.4, None)),
        "shL": keys(T, (1.0, (-3, 3)), (1.6, (-3, 3)), (2.4, None)), "shR": keys(T, (1.0, (-3, 3)), (1.6, (-3, 3)), (2.4, None))}, br(0.3), twin=True, free=False, soft=0.8, faces=[[.15, "smile", 2.4], [.55, "low", 1.3]])
    # yes, twice
    T = 1.7
    go("nod", T, {"head": keys(T, (.10, (0, -2, 2)), (.28, (0, 11, 2)), (.46, (0, -1, 2.4)), (.64, (0, 11, 2)), (.84, (0, -1, 2.4)), (1.1, (0, 2, 2)), (1.5, None)), "neck": keys(T, (.28, (0, 5, 1)), (.46, (0, 1, 1)), (.64, (0, 5, 1)), (.84, (0, 1, 1)), (1.4, None)), "chest": keys(T, (.28, (3, 2, -2.8)), (.64, (3, 2, -2.8)), (1.4, None))}, br(0.4), twin=True, free=False, soft=0.8, faces=[[.05, "smile", 1.2], [1.2, "blink", .12]])
    # no, twice: a flat face, the shoulders follow a little
    T = 1.9
    go("shake", T, {"head": keys(T, (.12, (9, 1, 3)), (.34, (-13, 1, 2)), (.56, (12, 1, 3)), (.78, (-11, 1, 2)), (1.0, (6, 1, 3)), (1.3, None)), "neck": keys(T, (.12, (4, 3, 1)), (.34, (-6, 3, 1)), (.56, (5, 3, 1)), (.78, (-5, 3, 1)), (1.0, (2, 3, 1)), (1.5, None)), "chest": keys(T, (.12, (2, -2, -2.8)), (.34, (-4, -2, -2.8)), (.56, (3, -2, -2.8)), (.78, (-3, -2, -2.8)), (1.5, None)),
        "shL": keys(T, (.2, (-2, 0)), (.9, (-2, 0)), (1.4, None)), "shR": keys(T, (.2, (2, 0)), (.9, (2, 0)), (1.4, None))}, br(0.4), twin=True, free=False, soft=0.8, faces=[[.04, "flat", 1.5], [.9, "blink", .12]])
    # a belly laugh: the whole body bounces with it, the head goes back
    T = 2.6
    def lau(c, t, sec):
        k = ease(.12, .5, t) * (1 - ease(1.9, 2.4, t)); b = S(t - .2, .27, .25); h = abs(S(t - .2, .27, .25)); add(c, "chest", 0, -4.5 * k * b - 2.5 * k, 0); add(c, "spine", 0, -1.5 * k * b, 0); add(c, "head", 0, -4 * k * b - 5 * k, 1.5 * k * S(t, .54)); add(c, "neck", 0, -2 * k * b, 0)
        add(c, "hips", 0, .006 * k * h - .004 * k, -.004 * k * b); add(c, "shL", 3.5 * k * h, 0); add(c, "shR", 3.5 * k * h, 0); add(c, "armL", 0, 3.5 * k * b, 0, 5 * k * b, 0, 0); add(c, "armR", 0, 3.5 * k * b, 0, 5 * k * b, 0, 0); breathe(c, t, sec, 0.3)
    go("laugh", T, {"armL": keys(T, (.3, arm(AL, -3, 8, 0, 14)), (1.9, arm(AL, -3, 8, 0, 14)), (2.4, None)), "armR": keys(T, (.3, arm(AR, -3, 8, 0, 14)), (1.9, arm(AR, -3, 8, 0, 14)), (2.4, None))}, lau, twin=True, free=False, soft=0.5, faces=[[.04, "laugh", 1.95], [2.0, "smile", .5]])
    # two bars of a step on the spot at 120 beats a minute, a loop: knees on every beat, the weight to one side and the other, one foot out and in, the arms pumping
    T = 4.0; BE = .5
    def dnc(c, t, sec):
        bt = S(t, BE); u = (1 - S(t, BE, .25)) / 2                                            # u: 0 on a beat, 1 half a beat after
        add(c, "hips", .018 * S(t, 2 * BE), -.012 * (1 - S(t, BE, .25)) / 2 * 1.0, 0); add(c, "hipr", 0, 0, 4 * S(t, 2 * BE)); add(c, "chest", 0, 0, -3 * S(t, 2 * BE)); add(c, "head", 2 * S(t, 4 * BE), 3 * u - 1, 3 * S(t, 2 * BE, .5))
        add(c, "shL", 2 * S(t, 2 * BE), 0); add(c, "shR", -2 * S(t, 2 * BE), 0)
        add(c, "armL", 0, 7 * bt, 0, 16 * bt, 0, 0); add(c, "armR", 0, -7 * bt, 0, -16 * bt, 0, 0)  # the arms pump on the beat, one up as the other goes down: 7 deg forward and 16 deg of elbow each way, so they move on every beat, not once a second
    go("dance", T, {"footR": step_(.4, FR, foot(FR, -.09, 0, .02, -4)) + step_(1.3, foot(FR, -.09, 0, .02, -4), FR)[1:], "footL": step_(2.4, FL, foot(FL, .09, 0, .02, 4)) + step_(3.3, foot(FL, .09, 0, .02, 4), FL)[1:],
        "armL": keys(T, (.25, arm(AL, -14, 22, 0, 46)), (1.0, arm(AL, -14, 22, 0, 46)), (1.5, arm(AL, -14, 6, 0, 30)), (2.0, arm(AL, -14, 26, 0, 52)), (2.5, arm(AL, -14, 26, 0, 52)), (3.0, arm(AL, -14, 8, 0, 34)), (3.6, arm(AL, -14, 22, 0, 46))),
        "armR": keys(T, (.25, arm(AR, -14, 6, 0, 30)), (.75, arm(AR, -14, 26, 0, 52)), (1.5, arm(AR, -14, 26, 0, 52)), (2.0, arm(AR, -14, 8, 0, 34)), (2.5, arm(AR, -14, 22, 0, 46)), (3.25, arm(AR, -14, 8, 0, 34)), (3.6, arm(AR, -14, 22, 0, 46))),
        "hL": keys(T, (.3, "loose"), (3.6, "loose")), "hR": keys(T, (.3, "loose"), (3.6, "loose")), "kneeL": keys(T, (.25, 10), (3.6, 10)), "kneeR": keys(T, (.25, 16), (3.6, 16))}, dnc, True, twin=True, free=False, soft=0.7, faces=[[.0, "grin", 4.0]])   # the grin runs the whole 4 s loop: a 3.9 s one let go at the seam and popped back
    # standing asleep: the head sinks slowly, the lids with it, then a small jerk awake, a look round, and it begins again
    T = 7.0
    def doz(c, t, sec): breathe(c, t, sec, 0.7)
    go("doze", T, {"head": keys(T, (.4, (0, 0, 2.4)), (4.8, (-3, 27, 6)), (4.92, (0, -8, 1)), (5.25, (3, -4, 1)), (5.9, (-2, 2, 2)), (6.6, (-3, 7, 4))),
        "neck": keys(T, (.4, None), (4.8, (2, 9, 2)), (4.92, (0, -3, 1)), (5.6, (0, 3, 1)), (6.6, (1, 4, 2))), "chest": keys(T, (.4, None), (4.8, (5, 5, -2.8)), (4.95, (3, -1, -3)), (5.8, (3, 2, -3)), (6.6, (4, 3, -3))), "spine": keys(T, (4.8, (3, 4, -3)), (5.0, (2, 1, -3)), (6.6, (3, 3, -3))),
        "hips": keys(T, (.4, None), (4.8, (.030, -.024, -.012)), (4.95, (.030, -.012, -.004)), (6.6, (.030, -.018, -.008))), "shL": keys(T, (4.8, (-3, 1)), (4.95, (4, 0)), (5.8, (0, 0))), "shR": keys(T, (4.8, (-2, 1)), (4.95, (5, 0)), (5.8, (0, 0))),
        "kneeL": keys(T, (4.8, 9), (5.0, 4), (6.6, 7)), "kneeR": keys(T, (4.8, 14), (5.0, 10), (6.6, 12)),
        "armL": keys(T, (4.8, arm(AL, 1, 2, 0, 3)), (4.95, arm(AL, -4, 6, 0, 8)), (5.8, None), (6.6, arm(AL, 1, 2, 0, 2))), "armR": keys(T, (4.8, arm(AR, 1, 2, 0, 3)), (4.95, arm(AR, -4, 6, 0, 8)), (5.8, None), (6.6, arm(AR, 1, 2, 0, 2)))},
        doz, True, twin=True, free=False, soft=0.9, faces=[[.0, "sleepy", 4.88], [4.88, "surprised", .26], [5.14, "half", .5], [5.64, "lookLeft", .5], [6.14, "sleepy", .86]])
    # a quick jump back: the shoulders up, the head back, the hands up in front, then it laughs at itself
    T = 2.0
    def sta(c, t, sec):
        add(c, "hips", 0, .018 * hump(.04, .26, t), -.040 * ease(.04, .16, t) * (1 - ease(.5, 1.5, t))); breathe(c, t, sec, 0.3)
    go("startle", T, {"head": keys(T, (.05, None), (.15, (-3, -11, 3)), (.5, (-4, -9, 3)), (1.3, (0, -1, 3)), (1.7, None)), "neck": keys(T, (.15, (0, -4, 1)), (.5, (0, -3, 1)), (1.3, None)), "chest": keys(T, (.15, (1, -6, -3)), (.5, (1, -5, -3)), (1.4, None)), "shL": keys(T, (.15, (14, 2)), (.55, (11, 2)), (1.4, None)), "shR": keys(T, (.15, (14, 2)), (.55, (11, 2)), (1.4, None)),
        "armL": keys(T, (.15, (58, 28, 0, 70, 0, 0)), (.55, (60, 24, 0, 66, 0, 0)), (1.3, arm(AL, 0, 2)), (1.6, None)), "armR": keys(T, (.15, (58, 28, 0, 70, 0, 0)), (.55, (60, 24, 0, 66, 0, 0)), (1.3, arm(AR, 0, 2)), (1.6, None)), "hL": keys(T, (.15, "open"), (.6, "open"), (1.3, None)), "hR": keys(T, (.15, "open"), (.6, "open"), (1.3, None)),
        "footL": keys(T, (.04, None), (.14, foot(FL, 0, .020, -.030, 0, 16)), (.30, foot(FL, 0, 0, -.030, 0, 4)), (.9, foot(FL, 0, 0, -.030, 0, 0)))[:-1] + step_(.95, foot(FL, 0, 0, -.030, 0, 0), FL)[1:] + [(T, None)], "footR": keys(T, (.04, None), (.14, foot(FR, 0, .020, -.030, 0, 16)), (.30, foot(FR, 0, 0, -.030, 0, 4)), (.9, foot(FR, 0, 0, -.030, 0, 0)))[:-1] + step_(.95, foot(FR, 0, 0, -.030, 0, 0), FR)[1:] + [(T, None)]},
        sta, twin=True, free=False, soft=0.4, faces=[[.04, "wow", .8], [.9, "blink", .12], [1.15, "grin", .7]])

    # a sneeze: the head goes back and the chest fills, a second of it, then it comes forward with the eyes shut, a sniff, a rub of the nose
    T = 3.0
    go("sneeze", T, {"head": keys(T, (.30, (0, -3, 2.4)), (.95, (0, -12, 3)), (1.12, (0, 17, 1)), (1.35, (0, 14, 1)), (1.75, (0, 3, 2)), (1.9, (0, -3, 2)), (2.05, (0, 2, 2)), (2.6, None)), "neck": keys(T, (.95, (0, -4, 1)), (1.12, (0, 6, 1)), (1.4, (0, 5, 1)), (1.9, None)),
        "chest": keys(T, (.3, (3, -1, -2.8)), (.95, (3, -6, -2.8)), (1.12, (3, 8, -2.8)), (1.4, (3, 6, -2.8)), (2.0, None)), "spine": keys(T, (.95, (2, -2, -3)), (1.12, (2, 6, -3)), (1.4, (2, 4, -3)), (2.0, None)), "hips": keys(T, (.95, (.030, -.011, -.012)), (1.12, (.030, -.016, .016)), (1.5, (.030, -.014, .008)), (2.1, None)),
        "shL": keys(T, (.95, (6, 0)), (1.12, (-2, 3)), (1.5, (0, 2)), (2.0, None)), "shR": keys(T, (.95, (6, 0)), (1.12, (-2, 3)), (1.5, (0, 2)), (2.0, None)),
        "armL": keys(T, (.95, arm(AL, -4, 4, 0, 6)), (1.12, arm(AL, -5, 6, 0, 8)), (1.9, None)), "armR": keys(T, (.95, arm(AR, -4, 4, 0, 6)), (1.12, arm(AR, -5, 6, 0, 8)), (1.9, None)), "kneeL": keys(T, (1.12, 9), (1.5, 6), (2.0, None)), "kneeR": keys(T, (1.12, 14), (1.5, 12), (2.0, None))},
        br(0.4), twin=True, soft=0.6, faces=[[.35, "yawn", .6], [.95, "sleep", .75], [1.7, "blink", .12], [1.95, "flat", .5]])
    # a toe catches: the foot comes ahead to save the fall, the arms fly out, then it straightens up and laughs it off
    T = 2.6
    def stm(c, t, sec): breathe(c, t, sec, 0.3)
    fF = foot(FR, 0, 0, .21, 0, 0)
    go("stumble", T, {"footR": step_(.14, FR, fF, .06) + step_(1.55, fF, FR, .04)[1:], "hips": keys(T, (.14, (.030, -.012, .004)), (.4, (.030, -.036, .090)), (.8, (.030, -.030, .070)), (1.5, (.030, -.030, .070)), (2.1, None)),   # held low and forward until the stepped foot lifts: hips coming back first stretched the leg past its reach and pulled the ankle up 2 cm
        "chest": keys(T, (.14, (3, 6, -2.8)), (.4, (3, 15, -2.8)), (.9, (3, 12, -2.8)), (1.9, None)), "spine": keys(T, (.14, (2, 4, -3)), (.4, (2, 11, -3)), (.9, (2, 8, -3)), (1.9, None)), "hipr": keys(T, (.14, (-5, 2, 3.6)), (.4, (-5, 8, 3.6)), (.9, (-5, 5, 3.6)), (1.9, None)),
        "head": keys(T, (.14, (0, 2, 2)), (.4, (0, -8, 2)), (.9, (0, -5, 2)), (1.9, None)), "kneeR": keys(T, (.4, 22), (.9, 20), (1.8, None)),
        "armL": keys(T, (.14, arm(AL, -4, 10, 0, 10)), (.36, (62, 42, 0, 24, 0, 0)), (.9, (64, 34, 0, 20, 0, 0)), (1.7, arm(AL, 0, 4, 0, 4)), (2.1, None)), "armR": keys(T, (.14, arm(AR, -4, 10, 0, 10)), (.36, (62, 50, 0, 24, 0, 0)), (.9, (64, 38, 0, 20, 0, 0)), (1.7, arm(AR, 0, 4, 0, 4)), (2.1, None)),
        "hL": keys(T, (.3, "open"), (1.0, "open"), (1.7, None)), "hR": keys(T, (.3, "open"), (1.0, "open"), (1.7, None)), "shL": keys(T, (.36, (8, 4)), (1.0, (6, 3)), (1.8, None)), "shR": keys(T, (.36, (8, 4)), (1.0, (6, 3)), (1.8, None))},
        stm, twin=True, soft=0.4, faces=[[.12, "wow", .85], [1.2, "blink", .12], [1.5, "grin", .8]])
    # dizzy: the body sways in a small circle, the head wobbles on it, the arms drift out for balance, the eyes half shut
    T = 3.6
    def diz(c, t, sec):
        k = ease(.2, .8, t) * (1 - ease(2.6, 3.4, t)); w = S(t, 1.2); v = S(t, 1.2, .25)
        add(c, "hips", .030 * k * w, 0, .026 * k * v); add(c, "chest", 3 * k * w, 1 * k * v, -3 * k * w); add(c, "spine", 2 * k * w, 0, -2 * k * w); add(c, "head", 5 * k * S(t, 1.2, .5), 4 * k * v - 2 * k, 8 * k * S(t, 1.2, .1)); add(c, "neck", 2 * k * w, 2 * k * v, 3 * k * w)
        add(c, "armL", 4 * k * v, 3 * k * w, 0, 0, 0, 0); add(c, "armR", -4 * k * v, 3 * k * w, 0, 0, 0, 0); breathe(c, t, sec, 0.3)
    go("dizzy", T, {"armL": keys(T, (.5, arm(AL, -12, 14, 0, 20)), (3.0, arm(AL, -12, 14, 0, 20)), (3.4, None)), "armR": keys(T, (.5, arm(AR, -12, 14, 0, 20)), (3.0, arm(AR, -12, 14, 0, 20)), (3.4, None)),
        "kneeL": keys(T, (.5, 8), (3.0, 8), (3.4, None)), "kneeR": keys(T, (.5, 13), (3.0, 13), (3.4, None))}, diz, twin=True, free=False, soft=0.9, faces=[[.15, "dizzy", 2.9], [3.1, "blink", .15], [3.35, "smile", .2]])

    # ---------------------------------------------------------------- the line-up: walk, run, run in and stop, off again
    go("walk", CYCLE, {}, lambda c, t, sec: stride(c, t), True, soft=0, clear=False, free=False, speed=SPEED)
    go("run", RCYCLE, {}, lambda c, t, sec: jog(c, t), True, soft=0, clear=False, free=False, speed=RSPEED)
    def put(name, sec, tracks, fn, base, side, **extra):
        """a way in or out, for both feet and both sides: from or to the viewer's right, and in the mirror"""
        a, b = name
        if only and a not in only and b not in only: return
        e = dict(loop=False, free=False, **extra); C[a] = M.clip(sec, tracks, fn, False, 0.0, {}, base); C[b] = mirrored(C[a]); neg = {k: -v if k == "turn" else round((v + RCYCLE / 2) % RCYCLE, 4) for k, v in e.items() if k in ("turn", "at")}
        for n, x, sg in ((a, {}, 1), (b, neg, -1)): EXTRA[n] = {**e, **x, "way": [[t, sg * w] for t, w in extra["way"]], "side": side if sg > 0 else {"right": "left", "left": "right"}[side], **({"set": "m"} if n.endswith("-m") else {})}
        EXTRA[b]["faces"] = [[t, SWAP.get(x, x), d] for t, x, d in e["faces"]]
    MST = other(ST)
    WAY = 0.775; STOP = 0.50; left = lambda t: WAY * max(0.0, 1 - t / STOP) ** 2                                 # the way that is left, from 3.1 m/s to 0
    def arrive(name, B):
        FLs, FRs = np.array(B["footL"], float), np.array(B["footR"], float); aL, aR = B["armL"], B["armR"]; hx = B["hips"][0]; T = 1.2; L0, R0 = np.array(run_path(0.0, 1)), np.array(run_path(0.5, -1))
        seen = lambda f: np.array((WAY - f[2], f[1], f[0], f[3] - 90, f[4]), float)                              # a foot of the run, seen from the place where it will stand
        HX = Curve([(0, -0.010 - Z0), (STOP, -0.080), (STOP + .06, -0.068), (.92, hx + 0.014), (T, hx)])
        P0 = FRs + np.array((0.020, 0, -0.004, -30, 0))
        def fn(c, t, sec):
            q = {}; jog(q, t * (1 - 0.35 * ease(0, 0.30, t)), 1.0); k = ease(0.06, 0.44, t)
            for n in ("spine", "chest", "neck", "head", "armL", "armR", "shL", "shR"): kk = ease(0.0, 0.30, t) if n in ("neck", "head") else k; c[n] = q[n] * (1 - kk) + c[n] * kk
            for n in ("hL", "hR"): c[n] = np.array(q[n]) * (1 - k) + c[n] * k
            c["hipr"] = (q["hipr"] + np.array((-90, 0, 0))) * (1 - ease(0.0, 0.16, t)) + c["hipr"] * ease(0.0, 0.16, t); y = c["hips"]; ky = ease(0, 0.14, t); c["hips"] = np.array((HX(t), q["hips"][1] * (1 - ky) + y[1] * ky, (q["hips"][0] - Z0) * (1 - ky) + y[2] * ky), float); p = left(t); c["face"] = -90.0 * (1 - ease(0.10, 0.58, t))
            A = seen(L0)
            if t < 0.22: f = A.copy(); f[4] = -8 * (1 - ease(0, 0.05, t)) + 38 * ease(0.08, 0.22, t) ** 1.2
            else: e = ease(0.22, 0.56, t); f = A + (FLs - A) * e; f[1] = 0.085 * np.sin(np.pi * e) ** 0.8; f[4] = 38 * (1 - ease(0.22, 0.42, t)) + 10 * hump(0.40, 0.60, t); f[3] = A[3] + (FLs[3] - A[3]) * ease(0.28, 0.54, t)
            f[0] -= p; c["footL"] = f; Bk = seen(R0)
            if t < 0.27: e = t / 0.27; e = min(1.0, 1.42 * e - 0.42 * e * e * e); g = Bk + (P0 - Bk) * e; w = t / 0.27; g[1] = Bk[1] * (1 - w) ** 1.5 + 0.05 * np.sin(np.pi * w); g[4] = Bk[4] * (1 - ease(0, 0.17, t)) - 18 * ease(0.10, 0.25, t)
            elif t < 0.60: g = P0.copy(); g[4] = -18 * (1 - ease(0.27, 0.35, t))
            else: e = ease(0.62, 0.84, t); g = P0 + (FRs - P0) * e; g[1] = 0.022 * np.sin(np.pi * e); g[4] = 14 * ease(0.60, 0.68, t) * (1 - ease(0.70, 0.84, t))
            g[0] -= p; c["footR"] = g; c["kneeL"] = 2 + (B["kneeL"] - 2) * k; c["kneeR"] = 2 + (B["kneeR"] - 2) * k; breathe(c, t, sec, 0.8 * ease(0.6, 1.0, t), 1)
        put(name, T, {
            "hips": keys(T, (.12, (0, -.074, 0)), (.30, (0, -.088, .004)), (.46, (0, -.060, .006)), (.72, (0, -.006, 0)), (.94, (0, -.019, -.004))),
            "hipr": [(0, (-92, 4, 0)), (.12, (-88, -8, 0)), (.26, (-70, -13, -3)), (.44, (-34, -6, -7)), (.60, (-8, 1, -1)), (.74, (B["hipr"][0] + 10, 2, B["hipr"][2] + 3.5)), (.96, (B["hipr"][0] - 3, 0, B["hipr"][2] - 1)), (T, None)],
            "spine": keys(T, (.20, (6, -7, -3)), (.40, (10, -5, -6)), (.60, (4, 6, 1)), (.80, (2, -2, B["spine"][2])), (1.0, None)), "chest": keys(T, (.22, (16, -8, -4)), (.40, (16, -7, -8)), (.62, (2, 7, 2)), (.84, (-3, -6, B["chest"][2])), (1.04, None)),
            "neck": keys(T, (.18, (26, 2, 0)), (.36, (20, 4, 0)), (.62, (2, 2, 0)), (.90, (0, 5, 0)), (1.1, None)), "head": keys(T, (.20, (34, -4, 2)), (.34, (26, 0, 3)), (.56, (4, -8, 4)), (.78, (-4, 6, 1)), (.98, (2, -4, 2)), (1.14, None)),
            "armL": keys(T, (.26, (58, 26, -12, 60, 10, -10)), (.46, (54, 8, -22, 72, 2, -8)), (.62, (58, 18, -8, 42, 10, 4)), (.82, arm(aL, -3, -8, 0, 2)), (1.02, arm(aL, 0, 4, 0, 5)), (1.16, None)),
            "armR": keys(T, (.24, (62, -2, -10, 58, 10, -8)), (.44, (57, 18, -20, 74, 2, -8)), (.60, (57, 20, -8, 46, 10, 2)), (.80, arm(aR, -4, -8, 0, 4)), (1.00, arm(aR, 0, 4, 0, 5)), (1.14, None)),
            "shL": keys(T, (.40, (7, 0)), (.70, (-3, 0)), (1.0, None)), "shR": keys(T, (.40, (7, 0)), (.70, (-3, 0)), (1.0, None)), "hL": keys(T, (.40, "flat"), (.62, "loose"), (.95, None)), "hR": keys(T, (.40, "flat"), (.62, "loose"), (.95, None))},
            fn, B, "right", way=[[round(i / FPS, 4), round(left(i / FPS), 4)] for i in range(16)], needs="run", at=0.0, faces=[[.0, "lookLeft", .30], [.30, "blink", .12], [.46, "grin", .70]])
    arrive(("arrive", "arrive-m"), ST); arrive(("arrive-2-m", "arrive-2"), MST)
    GO, ACC = 0.08, 10.8; gone = lambda t: 0.5 * ACC * max(0.0, t - GO) ** 2; TL = 11 / FPS; PH = 2 / FPS; LND = TL - PH      # 3.1 m/s after 0.367 s; the left foot lands at LND
    def leave(name, B):
        FLs, FRs = np.array(B["footL"], float), np.array(B["footR"], float); hx = B["hips"][0]
        seen = lambda f: np.array((f[2], f[1], -f[0], f[3] + 90, f[4]), float); E = {}; jog(E, PH, 1.0); LE, RE = seen(E["footL"]), seen(E["footR"]); LE0 = LE.copy(); LE0[0] += gone(TL); LE0[4] = 0
        def fn(c, t, sec):
            q = {}; jog(q, PH - (TL - t) * 0.6, 1.0); k = ease(0.06, TL, t); w = gone(t)
            for n in ("spine", "chest", "armL", "armR", "shL", "shR"): c[n] = c[n] + (q[n] - c[n]) * k
            for n in ("hL", "hR"): c[n] = c[n] + (np.array(q[n]) - c[n]) * k
            add(c, "armL", -7 * hump(0.0, 0.24, t), 5 * hump(0.0, 0.24, t), 0, 0, 0, 0); kh = ease(0.0, 0.20, t); lead = ease(0.0, 0.14, t) * (1 - ease(0.14, TL, t)); c["neck"] = c["neck"] + (q["neck"] - c["neck"]) * kh + np.array((20 * lead - 5 * ease(.12, TL, t) * (1 - ease(.26, TL, t)), 0, 0)); c["head"] = c["head"] + (q["head"] - c["head"]) * kh + np.array((22 * lead - 14 * hump(.10, TL, t), -2 * lead, -3 * lead)); c["chest"] = c["chest"] + np.array((8 * lead, 2 * lead, 0))
            ky = ease(0.05, LND, t); hp = B["hipr"]; c["hipr"] = np.array((hp[0] + (q["hipr"][0] + 90 - hp[0]) * ky, hp[1] + (q["hipr"][1] - hp[1]) * k, hp[2] * (1 - k) + q["hipr"][2] * k - 9 * hump(0, LND, t)), float); kx = ease(0.0, TL, t)
            c["hips"] = np.array((hx * (1 - kx) + (q["hips"][2] + Z0) * kx + 0.045 * hump(0.0, TL, t), B["hips"][1] * (1 - k) + q["hips"][1] * k - 0.030 * hump(0.0, 0.26, t), B["hips"][2] * (1 - k) - (q["hips"][0] + Z0) * k), float); c["face"] = 90.0 * ease(0.04, LND, t)
            if t < LND: e = ease(0.07, LND, t); f = FLs + (LE0 - FLs) * e; f[1] = 0.050 * hump(0.0, LND, t, 1.3); f[3] = FLs[3] + (LE0[3] - FLs[3]) * ease(0.05, 0.25, t); f[4] = 14 * hump(0.0, 0.20, t) - 8 * ease(0.16, LND, t)
            else: f = LE0.copy(); f[4] = -8 + (LE[4] + 8) * ease(LND, TL, t)
            f[0] -= w; c["footL"] = f; TO = 0.195; RT = FRs.copy()
            if t < TO: g = pivot(RT, "right", RT[3] + 6 * ease(0.04, TO, t), "ball", 40 * ease(0.05, TO, t) ** 1.3)
            else: e = (t - TO) / (TL - TO); e = e * e * (3 - 2 * e) * 0.6 + 0.4 * e; R1 = RE.copy(); R1[0] += gone(TL); g0 = pivot(RT, "right", RT[3] + 6, "ball", 40); g = g0 + (R1 - g0) * e
            g[0] -= w; c["footR"] = g; c["kneeL"] = B["kneeL"] + (2 - B["kneeL"]) * k; c["kneeR"] = B["kneeR"] + (2 - B["kneeR"]) * k
        put(name, TL, {}, fn, B, "right", way=[[round(i / FPS, 4), round(gone(i / FPS), 4)] for i in range(12)], then="run", at=round(PH, 4), turn=90, faces=[[.0, "lookLeft", .30]])
    leave(("leave", "leave-m"), ST); leave(("leave-2-m", "leave-2"), MST)
    # ---------------------------------------------------------------- on an edge (a panel's), .37 m over the floor: hands flat on it, the shins swing one after the other
    KX = A(.100, -.060); HIP = R.rest[R.idx["leftUpperLeg"]] - R.rest[0]; SHIN = float(np.linalg.norm(R.rest[R.idx["leftFoot"]] - R.rest[R.idx["leftLowerLeg"]])); THIGH = float(np.linalg.norm(R.rest[R.idx["leftLowerLeg"]] - R.rest[R.idx["leftUpperLeg"]]))
    SIT = dict(hips=(0, R.rest[R.idx["leftFoot"]][1] - R.rest[0][1] - float((ypr(0, -8, 0) @ HIP)[1]), -0.050), hipr=(0, -8, 0),                         # the hip joint as high as the ankle, so that a leg lies level on the floor
                spine=(0, 5, 0), chest=(0, 3, 0), neck=(0, 4, 0), head=(0, 0, 0), shL=(9, 0), shR=(9, 0))
    def hang(c, sd, phi):
        """a leg that hangs over the edge: phi = how far the shin has swung to the front"""
        m, S_ = (1, "L") if sd == "left" else (-1, "R"); ank, ball = R.rest[R.idx[sd + "Foot"]], R.rest[R.idx[sd + "Toes"]]; j = V(0, 0, 0) + R.rest[0] + np.array(c["hips"]) + ypr(*c["hipr"]) @ (HIP * V(m, 1, 1)); K = j + THIGH * unit(V(KX * m, -0.05, 1)); a = np.radians(phi); P = K + SHIN * V(0.02 * m, -np.cos(a), np.sin(a))
        yaw, heel = A(7, 2) * m, 13 - 0.75 * phi; F_ = rot("y", yaw); pv = ball if heel > 0 else V(ank[0], 0, ank[2] - 0.064); b = P - (F_ - F_ @ rot("x", heel)) @ (pv - ank); c["foot" + S_] = np.array((b[0], b[1] - ank[1], b[2], yaw, heel), float); c["knee" + S_] = np.degrees(np.arctan(KX)) / 0.6 - yaw * m
    def flat(c, sd, dz):
        """a leg that lies on the floor in front, level at ankle height, the foot flat (so that every shoe's sole is on the floor as it is when standing); dz = how far the foot slides (cm)"""
        m, S_ = (1, "L") if sd == "left" else (-1, "R"); ank = R.rest[R.idx[sd + "Foot"]]; j = V(0, 0, 0) + R.rest[0] + np.array(c["hips"]) + ypr(*c["hipr"]) @ (HIP * V(m, 1, 1))
        K = j + THIGH * unit(V(0.16 * m, 0.0, 1)); P = K + SHIN * unit(V(0.10 * m, 0.0, 1)) + V(0, 0, 0.01 * dz); yaw = 12 * m
        c["foot" + S_] = np.array((P[0], 0.0, P[2], yaw, 0.0), float); c["knee" + S_] = np.degrees(np.arctan(0.16)) / 0.6 - yaw * m
    def edge(m, w=1.0): return (w, A(.232, .218) * m, .652, .060, .55 * m, .05, -1.0, .42 * m, -.10, .90, 0, 1.0, .06)
    def seat(c, t, T=6.4):
        """sitting on the floor (M1c: it sat on nothing, 0.37 m up, for a panel's edge that is not drawn): the legs lie out in front, a little apart, the feet fall outwards, the hands rest by the hips"""
        for k, v in SIT.items(): c[k] = np.array(v, float)
        w = 2 * np.pi * t / 1.6; e = 2 * np.pi * t / T; l, r = (1.2 + 0.8 * np.sin(e)) * np.sin(w), (1.2 - 0.8 * np.sin(e)) * np.sin(w + np.pi * 0.96)
        add(c, "hipr", 0.8 * np.sin(e), 0.7 * np.sin(2 * w + .5), 0.0); add(c, "spine", 0, -0.5 * np.sin(2 * w + .5), -1.2 * np.sin(w + .2)); add(c, "chest", 2.5 * np.sin(e + .3), -0.5 * np.sin(2 * w), -0.8 * np.sin(w)); add(c, "shL", 1.2 * np.sin(w), 0); add(c, "shR", -1.2 * np.sin(w), 0)
        look = HEAD(t); c["head"] = c["head"] + look[:3]; c["neck"] = c["neck"] + look[3:]; flat(c, "left", l); flat(c, "right", r)
        c["ikL"], c["ikR"] = np.array(edge(1, 0.0), float), np.array(edge(-1, 0.0), float); c["hL"], c["hR"] = np.array(HANDS["flat"], float), np.array(HANDS["flat"], float)
    HEAD = Curve([(0, (0, 0, 2, 0, 0, 0)), (.75, (-4, 15, 1, -3, 9, 0)), (1.55, (2, 13, -2, 2, 9, 0)), (2.1, (24, -4, 4, 12, -1, 0)), (2.5, (19, -2, 3, 10, 0, 0)), (3.5, (22, -5, 4, 11, -2, 0)), (4.15, (-22, -2, -4, -10, 0, 0)), (4.6, (-17, 0, -3, -8, 0, 0)), (5.5, (-19, -4, -3, -9, -1, 0))], 6.4)
    sit_at = dict(atL="hips", atR="hips")
    go("sit", 6.4, {}, lambda c, t, sec: (seat(c, t), breathe(c, t, sec, 0.8))[0], True, soft=0, at=sit_at, free=False, faces=[[.55, "blink", .12], [1.75, "blink", .12], [1.95, "lookLeft", 1.65], [3.80, "blink", .13], [3.95, "lookRight", 1.7], [5.9, "blink", .12]])
    def way_down(c, k_hips, k_up, lean, lift, hands, end):
        q = {k: (np.array(v, float) if np.ndim(v) else v) for k, v in c.items()}; seat(q, end)
        for n in ("hips",): c[n] = c[n] + (q[n] - c[n]) * k_hips
        for n in ("hipr", "spine", "chest", "neck", "head", "shL", "shR"): c[n] = c[n] + (q[n] - c[n]) * k_up
        c["hipr"] = c["hipr"] + np.array((0, 12 * lean, 0)); c["spine"] = c["spine"] + np.array((0, 12 * lean, 0)); c["chest"] = c["chest"] + np.array((0, 6 * lean, 0)); c["neck"] = c["neck"] + np.array((0, -8 * lean, 0)); c["head"] = c["head"] + np.array((0, -8 * lean, 0))
        for n, S_ in (("footL", "L"), ("footR", "R")):
            a = c[n].copy(); k = lift[S_]; f = a + (q[n] - a) * k; f[1] = a[1] + (q[n][1] - a[1]) * k ** 6 + 0.060 * np.sqrt(np.sin(np.pi * k)); f[4] = a[4] + (q[n][4] - a[4]) * k; c[n] = f; c["knee" + S_] = c["knee" + S_] + (q["knee" + S_] - c["knee" + S_]) * k
        for S_, m in (("L", 1), ("R", -1)): c["ik" + S_] = q["ik" + S_] * np.array([hands] + [1.0] * 12) + np.array([0, 0.022 * m * lean] + [0.0] * 11); c["h" + S_] = c["h" + S_] + (q["h" + S_] - c["h" + S_]) * hands
    # M1c: on the floor the feet go out first (a sole must not slide on it, so they travel through the air), then the hips come down between them; a squat with the feet under the hips folded the legs into the floor
    def down(c, t, sec): way_down(c, ease(.08, .50, t), ease(.22, .70, t), 0.3 * hump(.18, .70, t), {"L": ease(.14, .46, t), "R": ease(.18, .50, t)}, ease(.34, .64, t), 0.0); c["hips"] = c["hips"] + np.array((0, -0.010 * hump(.50, .70, t), 0))
    go("sit-down", 0.8, {"armL": keys(.8, (.24, arm(AL, -8, -20, 0, 16)), (.5, arm(AL, -8, -20, 0, 16))), "armR": keys(.8, (.24, arm(AR, -8, -20, 0, 16)), (.5, arm(AR, -8, -20, 0, 16)))}, down, soft=0, at=sit_at, free=False, then="sit", **{"at_": 0.0})
    def rise(c, t, sec): u = sec - t; way_down(c, ease(.08, .50, u), ease(.22, .70, u), 0.3 * hump(.18, .70, u), {"L": ease(.14, .46, u), "R": ease(.18, .50, u)}, ease(.34, .64, u), 0.0); c["hips"] = c["hips"] + np.array((0, 0.012 * hump(.30, .60, u), 0.012 * hump(.2, .7, u)))
    go("get-up", 0.8, {"armL": keys(.8, (.20, arm(AL, -8, -18, 0, 16)), (.5, arm(AL, -4, 8, 0, 12)), (.7, None)), "armR": keys(.8, (.20, arm(AR, -8, -18, 0, 16)), (.5, arm(AR, -4, 8, 0, 12)), (.7, None))}, rise, soft=0, at=sit_at, free=False, needs="sit", **{"at_": 0.0})
    P = R.model_pose(); C["model"] = (FPS, {n: np.stack([quat(P[n])] * 2) for n in P}, np.stack([R.drop] * 2))
    I_ = np.eye(3, dtype=np.float32)
    for h, (p, b, kind) in HALF.items(): C["model"][1][h] = np.stack([helper(quat(P.get(b, I_)), kind)] * 2).astype(np.float32)
    return C

# The skeleton (VRM 1.0 bone names, T-pose, no rest rotations), the pose the meshes are modelled in, and the skin weights.
# The meshes are modelled in a standing pose (arms hanging at an angle, legs a little apart, feet turned out), because that is how the
# figure stands 95 % of the time; the T-pose that the file needs is worked out backwards (unpose), so that the modelled pose comes
# back exactly when it is played.
import numpy as np
from sdf import *

FINGERS = ("Index", "Middle", "Ring", "Little")
# finger: where it starts on the hand (along, up, across), the lengths of its three bones
FINGER = {"Index": ((0.0740, 0.0010, 0.0310), (0.0330, 0.0225, 0.0190)), "Middle": ((0.0780, 0.0030, 0.0105), (0.0370, 0.0250, 0.0205)),
          "Ring": ((0.0740, 0.0020, -0.0100), (0.0335, 0.0230, 0.0195)), "Little": ((0.0650, -0.0020, -0.0295), (0.0260, 0.0180, 0.0165))}
FAN = {"Index": 5.0, "Middle": 1.0, "Ring": -4.0, "Little": -10.0}          # how the fingers spread on the resting hand, degrees
# bones that only carry the shape of a face: (place, middle of what follows it, reach with full and with no effect), in the head's own numbers of
# body.py; a look may scale and move them (rows `face` and `nose` in LCO_avatar)
SHAPE = {"shapeNose": ((0, 1.4250, 0.118), (0, 1.3920, 0.1540), 0.026, 0.054), "shapeChin": ((0, 1.2560, 0.070), (0, 1.2500, 0.0850), 0.020, 0.078)}
for _n, _m in (("Left", 1), ("Right", -1)):
    SHAPE["shapeJaw" + _n] = ((0.108 * _m, 1.3000, 0.020), (0.112 * _m, 1.2980, 0.020), 0.022, 0.092); SHAPE["shapeCheek" + _n] = ((0.098 * _m, 1.3850, 0.062), (0.104 * _m, 1.3820, 0.064), 0.012, 0.068)
    SHAPE["shapeEar" + _n] = ((0.150 * _m, 1.4150, -0.018), (0.166 * _m, 1.4150, -0.018), 0.026, 0.056)
DY = -0.014                          # the head is drawn around its own numbers and then set down on the neck by this much
# helper bones that follow a joint by a rule (every clip has their tracks): `half` turns half as far, so the skin over an elbow or a knee runs over three
# bones and keeps its thickness; `swing` follows the upper arm without its turn about its own axis, `halfswing` half of that, so a turned arm does not
# wring the cloth at the shoulder: the turn comes in little by little on the way to the elbow
HALF = {sd + n: (sd + p, sd + of, kind) for sd in ("left", "right") for n, p, of, kind in (("ShoulderHalf", "Shoulder", "UpperArm", "halfswing"), ("UpperArmSwing", "Shoulder", "UpperArm", "swing"), ("ElbowHalf", "UpperArm", "LowerArm", "half"), ("KneeHalf", "UpperLeg", "LowerLeg", "half"))}
THUMB = ((0.0200, -0.0060, 0.0250), (0.0470, -0.0150, 0.0490), (0.0720, -0.0190, 0.0625), (0.0930, -0.0220, 0.0700))

def mq(m):
    """rotation matrix -> quaternion (w x y z)"""
    t = m[0, 0] + m[1, 1] + m[2, 2]
    if t > 0: k = np.sqrt(t + 1) * 2; return np.array([k / 4, (m[2, 1] - m[1, 2]) / k, (m[0, 2] - m[2, 0]) / k, (m[1, 0] - m[0, 1]) / k])
    i = int(np.argmax(np.diag(m))); j, l = (i + 1) % 3, (i + 2) % 3; k = np.sqrt(max(1 + m[i, i] - m[j, j] - m[l, l], 1e-9)) * 2; v = [0, 0, 0]; v[i] = k / 4; v[j] = (m[j, i] + m[i, j]) / k; v[l] = (m[l, i] + m[i, l]) / k; return np.array([(m[l, j] - m[j, l]) / k, *v])
def qm(q): w, x, y, z = q; return np.array([[1 - 2 * (y * y + z * z), 2 * (x * y - z * w), 2 * (x * z + y * w)], [2 * (x * y + z * w), 1 - 2 * (x * x + z * z), 2 * (y * z - x * w)], [2 * (x * z - y * w), 2 * (y * z + x * w), 1 - 2 * (x * x + y * y)]], F32)
def helper(q, kind):
    """the turn of a helper bone from its joint's turn (one quaternion w x y z, or rows of them)"""
    q = np.asarray(q, float); q = q * np.where(q[..., :1] < 0, -1, 1)
    if kind != "half":                                                         # q = swing * turn about x  ->  swing
        t = q * np.array([1.0, 1, 0, 0]); n = np.linalg.norm(t, axis=-1, keepdims=True); t = np.where(n > 1e-6, t / np.maximum(n, 1e-6), np.array([1.0, 0, 0, 0])); a, b, c, d = (q[..., k] for k in range(4)); e, f = t[..., 0], -t[..., 1]
        q = np.stack([a * e - b * f, a * f + b * e, c * e + d * f, d * e - c * f], -1)
    if kind != "swing": q = q * np.where(q[..., :1] < 0, -1, 1) + np.array([1.0, 0, 0, 0])
    return q / np.linalg.norm(q, axis=-1, keepdims=True)

def three(k):
    """a share that runs from one bone to the next, led over the bone between them"""
    return np.maximum(1 - 2 * k, 0), 1 - np.abs(2 * k - 1), np.maximum(2 * k - 1, 0)

class Rig:
    def __init__(s, b):
        """b: numbers of one build (see BUILDS in body.py)"""
        s.b = b; J = {}
        def j(n, p, x, y, z): J[n] = (p, V(x, y, z))
        sy, sx, lx = b["sh_y"], b["sh_x"], b["leg_x"]
        j("hips", None, 0, 0.750, -0.004); j("spine", "hips", 0, 0.842, -0.010); j("chest", "spine", 0, 0.940, -0.014); j("upperChest", "chest", 0, 1.042, -0.016)
        j("neck", "upperChest", 0, b["neck_y"], -0.030); j("head", "neck", 0, 1.260, -0.020)
        for n, (q, *_) in SHAPE.items(): j(n, "head", q[0], q[1] + DY, q[2])
        for sd, m in SIDES:
            j(sd + "Shoulder", "upperChest", 0.034 * m, sy + 0.020, -0.014)
            j(sd + "ShoulderHalf", sd + "Shoulder", sx * m, sy, -0.014)
            j(sd + "UpperArmSwing", sd + "Shoulder", sx * m, sy, -0.014)
            j(sd + "UpperArm", sd + "Shoulder", sx * m, sy, -0.014)
            ex, hx = sx + b["arm_u"], sx + b["arm_u"] + b["arm_l"]
            j(sd + "ElbowHalf", sd + "UpperArm", ex * m, sy, -0.016)
            j(sd + "LowerArm", sd + "UpperArm", ex * m, sy, -0.016)
            j(sd + "Hand", sd + "LowerArm", hx * m, sy, -0.012)
            k = b["hand"]
            for f in FINGERS:
                (x, y, z), L = FINGER[f]; q = V(hx + x * k, sy + y * k, -0.012 + z * k)
                j(sd + f + "Proximal", sd + "Hand", q[0] * m, q[1], q[2])
                j(sd + f + "Intermediate", sd + f + "Proximal", (q[0] + L[0] * k) * m, q[1], q[2])
                j(sd + f + "Distal", sd + f + "Intermediate", (q[0] + (L[0] + L[1]) * k) * m, q[1], q[2])
            for n, p, q in zip(("Metacarpal", "Proximal", "Distal"), ("Hand", "ThumbMetacarpal", "ThumbProximal"), THUMB):
                j(sd + "Thumb" + n, sd + p, (hx + q[0] * k) * m, sy + q[1] * k, -0.012 + q[2] * k)
            j(sd + "UpperLeg", "hips", lx * m, 0.705, -0.004)
            j(sd + "KneeHalf", sd + "UpperLeg", lx * m, 0.385, 0.004)
            j(sd + "LowerLeg", sd + "UpperLeg", lx * m, 0.385, 0.004)
            j(sd + "Foot", sd + "LowerLeg", lx * m, 0.086, -0.020)
            j(sd + "Toes", sd + "Foot", lx * m, 0.028, 0.098)
        s.J = J; s.names = list(J); s.idx = {n: i for i, n in enumerate(s.names)}
        s.parent = [s.idx[J[n][0]] if J[n][0] else -1 for n in s.names]
        s.rest = np.stack([J[n][1] for n in s.names])
        P = s.model_pose(); W = s.fk(P)
        s.drop = V(0, s.rest[s.idx["leftFoot"]][1] - W[s.idx["leftFoot"]][1, 3], 0)     # spread legs are lower: the soles stay on the floor
        s.model = s.fk(P, s.drop)
        s.M = {n: s.model[i][:3, 3] for n, i in s.idx.items()}        # joint places in the modelled pose
        s.R = {n: s.model[i][:3, :3] for n, i in s.idx.items()}

    def fk(s, loc, hips=None):
        W = np.zeros((len(s.names), 4, 4), F32)
        for i, n in enumerate(s.names):
            L = np.eye(4, dtype=F32); L[:3, :3] = loc.get(n, np.eye(3, dtype=F32))
            if n in HALF and n not in loc and HALF[n][1] in loc: L[:3, :3] = qm(helper(mq(loc[HALF[n][1]]), HALF[n][2]))
            p = s.parent[i]
            L[:3, 3] = s.rest[i] - (s.rest[p] if p >= 0 else 0)
            if p < 0 and hips is not None: L[:3, 3] = L[:3, 3] + hips
            W[i] = W[p] @ L if p >= 0 else L
        return W

    SPREAD, YAW, TOE = 7.5, 6.0, 8.0
    CURL = {"Index": (12, 20, 12), "Middle": (17, 24, 14), "Ring": (22, 26, 16), "Little": (26, 28, 16)}
    def model_pose(s):
        P = {}
        for sd, m in SIDES:
            P[sd + "Shoulder"] = rot("z", -4 * m)
            P[sd + "UpperArm"] = rot("x", -2) @ rot("z", -(s.b["down"] - 4) * m)
            P[sd + "LowerArm"] = rot("y", -14 * m)
            P[sd + "Hand"] = rot("x", 0)
            for f in FINGERS:
                for k, a in zip(("Proximal", "Intermediate", "Distal"), s.CURL[f]): P[sd + f + k] = (rot("y", -FAN[f] * m) @ rot("z", -a * m)) if k == "Proximal" else rot("z", -a * m)
            P[sd + "ThumbMetacarpal"] = rot("z", -14 * m) @ rot("x", 12); P[sd + "ThumbProximal"] = rot("z", -8 * m); P[sd + "ThumbDistal"] = rot("z", -12 * m)
            U = rot("z", s.SPREAD * m) @ rot("y", s.YAW * m); P[sd + "UpperLeg"] = U; P[sd + "Foot"] = U.T @ rot("y", (s.YAW + s.TOE) * m)
        return P

    # ------------------------------------------------------------ weights
    def weights(s, p, d_torso, d_arm, d_leg, head=None, foot=True, skull=None, d_hip=None):
        """p: points in the modelled pose; the d_* are distance functions of the naked body's parts, also used for clothes, so that
        skin and cloth move together. Gives (n, bones). head: "head" = all of it follows the head; "long" = long hair, its lower part
        follows the chest. skull: distance to the head, so that the jaw does not bend with the neck."""
        n = len(p); W = np.zeros((n, len(s.names)), F32); I = s.idx
        if head:
            k = step(1.02, 1.235, p[:, 1]) if head == "long" else np.ones(n, F32)
            W[:, I["head"]] = k; W[:, I["upperChest"]] = 1 - k; return W
        y = p[:, 1]; dt = d_torso(p); dh = d_hip(p) if d_hip else dt; wa, wh, wl = {}, {}, {}          # d_hip: the trunk where the legs are concerned: a top's hem follows a lifted thigh as the trousers under it do
        for sd, m in SIDES:
            w = 0.0008 + 0.044 * step(0.596, 0.672, y); side = step(-1, 1, p[:, 0] * m / w)     # apart below the crotch, blended at it
            da, dl = d_arm(p, sd), d_leg(p, sd)
            # wide and soft over the shoulder, narrow in the armpit, whose first centimetres stay with the chest, so that a lifted arm does not pull the side of the chest along
            S, E = s.M[sd + "UpperArm"], s.M[sd + "LowerArm"]; u = unit(E - S); up = unit(V(m, 0, 0) - u * (V(m, 0, 0) @ u))
            k = step(-0.060, 0.030, (p - S) @ up); h = mix(0.020, 0.052, k); o = mix(0.012, 0.0, k)
            _, wh[sd], wa[sd] = three(step(0, 1, (dt - da - o + h) / (2 * h)) * step(0.05, 0.115, p[:, 0] * m) * step(0.40, 0.48, y))        # chest > half of the shoulder > arm
            wl[sd] = step(-0.038, 0.052, dh - dl) * step(0.775, 0.685, y) * side * step(-0.010, 0.020, da - dl)
        rest = np.clip(1 - wa["left"] - wa["right"] - wh["left"] - wh["right"], 0, 1); legs = np.clip(wl["left"] + wl["right"], 0, 1)
        rest *= 1 - legs
        # trunk along y
        k1, k2, k3 = step(0.765, 0.870, y), step(0.870, 0.985, y), step(0.975, 1.080, y)
        ny = s.b["neck_y"]
        k4 = step(ny - 0.030, ny + 0.045, y) * np.maximum(step(0.125, 0.060, np.abs(p[:, 0])), step(ny + 0.020, ny + 0.060, y)); k5 = step(1.196, 1.278, y)
        if skull is not None: k5 = np.maximum(k5, step(0.022, 0.002, skull(p))); k4 = np.maximum(k4, k5)
        W[:, I["hips"]] += rest * (1 - k1); W[:, I["spine"]] += rest * k1 * (1 - k2); W[:, I["chest"]] += rest * k2 * (1 - k3)
        W[:, I["upperChest"]] += rest * k3 * (1 - k4); W[:, I["neck"]] += rest * k4 * (1 - k5); W[:, I["head"]] += rest * k4 * k5
        for sd, m in SIDES:
            w, hs = wa[sd] * (1 - legs), wh[sd] * (1 - legs)
            cl = 0.75 * step(0.035, 0.130, p[:, 0] * m) * step(0.985, 1.105, y) * W[:, I["upperChest"]]
            W[:, I["upperChest"]] -= cl; W[:, I[sd + "Shoulder"]] += cl
            S, E, H = s.M[sd + "UpperArm"], s.M[sd + "LowerArm"], s.M[sd + "Hand"]
            u, l = unit(E - S), unit(H - E)
            a, b = (p - E) @ unit(u + l), (p - H) @ l
            up_, he, lo_ = three(step(-0.044, 0.044, a)); kh = step(-0.038, 0.026, b)
            tw = step(0.04, 0.86, ((p - S) @ u) / np.linalg.norm(E - S)); W[:, I[sd + "ShoulderHalf"]] += hs; W[:, I[sd + "UpperArmSwing"]] += w * up_ * (1 - tw); W[:, I[sd + "UpperArm"]] += w * up_ * tw; W[:, I[sd + "ElbowHalf"]] += w * he; W[:, I[sd + "LowerArm"]] += w * lo_ * (1 - kh)
            s._fingers(W, p, w * lo_ * kh, sd, m)
            w = wl[sd]
            S, E, H = s.M[sd + "UpperLeg"], s.M[sd + "LowerLeg"], s.M[sd + "Foot"]
            a = (p - E) @ unit(E - S); r = 0.060 if foot else 0.078
            up_, he, lo_ = three(step(-r, r, a)); kf = step(0.030, -0.030, y - H[1] - 0.014)
            if not foot: kf = kf * 0
            t, F = s.M[sd + "Toes"], s.R[sd + "Foot"]; kt = step(-0.030, 0.034, (p - t) @ F[:, 2])
            W[:, I[sd + "UpperLeg"]] += w * up_; W[:, I[sd + "KneeHalf"]] += w * he; W[:, I[sd + "LowerLeg"]] += w * lo_ * (1 - kf)
            W[:, I[sd + "Foot"]] += w * lo_ * kf * (1 - kt); W[:, I[sd + "Toes"]] += w * lo_ * kf * kt
        if skull is not None: s._shape(W, p)
        return s.top4(W)

    def _shape(s, W, p):
        """the head's share goes over to the bones of the face's shape where they reach"""
        K = np.stack([step(r1, r0, norm(p - (np.array(c, F32) + V(0, DY, 0)))) for _, c, r0, r1 in SHAPE.values()], 1)
        K /= np.maximum(K.sum(1), 1.0)[:, None]; h = W[:, s.idx["head"]].copy(); W[:, s.idx["head"]] = h * (1 - K.sum(1))
        for i, n in enumerate(SHAPE): W[:, s.idx[n]] += h * K[:, i]

    def chains(s, sd):
        """the fingers' joints in the modelled pose, with the tip"""
        k = s.b["hand"]; out = {}
        for f in FINGERS:
            c = [s.M[sd + f + q] for q in ("Proximal", "Intermediate", "Distal")]; m = 1 if sd == "left" else -1
            out[f] = c + [c[2] + s.R[sd + f + "Distal"] @ V(FINGER[f][1][2] * k * m, 0, 0)]
        c = [s.M[sd + "Thumb" + q] for q in ("Metacarpal", "Proximal", "Distal")]; m = 1 if sd == "left" else -1
        d = np.array(THUMB[3], F32) - np.array(THUMB[2], F32); out["Thumb"] = c + [c[2] + s.R[sd + "ThumbDistal"] @ (d * V(m, 1, 1) * k)]
        return out

    def _fingers(s, W, p, w, sd, m):
        I = s.idx
        on = w > 1e-3
        if not on.any(): return
        q = p[on]; ww = w[on]; ch = s.chains(sd); d, sg = [], []
        for f, (a, b, c, e) in ch.items():
            r = 0.0105 if f != "Thumb" else 0.0125
            d.append(np.minimum(np.minimum(cone(q, a, b, r, r), cone(q, b, c, r, r)), cone(q, c, e, r, r * 0.9)))
            sg.append((q - a) @ unit(b - a))                    # how far along the finger: negative on the palm
        d = np.stack(d, 1); k = np.exp(-np.clip(d, 0, None) / 0.0036); k /= k.sum(1, keepdims=True)
        left = np.ones(len(q), F32)
        out = np.zeros((len(q), len(s.names)), F32)
        for i, (f, (a, b, c, e)) in enumerate(ch.items()):
            g = k[:, i] * step(-0.014 if f != "Thumb" else -0.018, 0.010, sg[i])
            n = ("Metacarpal", "Proximal", "Distal") if f == "Thumb" else ("Proximal", "Intermediate", "Distal")
            r = 0.0085
            k1 = step(-r, r, (q - b) @ unit(unit(b - a) + unit(c - b))); k2 = step(-r, r, (q - c) @ unit(unit(c - b) + unit(e - c)))
            out[:, I[sd + f + n[0]]] += g * (1 - k1); out[:, I[sd + f + n[1]]] += g * k1 * (1 - k2); out[:, I[sd + f + n[2]]] += g * k1 * k2
            left -= g
        out[:, I[sd + "Hand"]] += np.clip(left, 0, 1)
        out *= (ww / np.maximum(out.sum(1), 1e-6))[:, None]
        W[on] += out

    @staticmethod
    def top4(W):
        """the four strongest, and nothing under 0.4 %"""
        W = np.where(W < 0.004, 0, W)
        if W.shape[1] > 4:
            cut = np.partition(W, -4, axis=1)[:, -4][:, None]
            W = np.where(W >= np.maximum(cut, 1e-9), W, 0)
        return W / np.maximum(W.sum(1), 1e-6)[:, None]

    def skin_matrices(s, W, world):
        inv = np.tile(np.eye(4, dtype=F32), (len(s.names), 1, 1)); inv[:, :3, 3] = -s.rest
        return np.einsum("vb,bij->vij", W, world @ inv)

    def unpose(s, p, n, W):
        """positions and normals in the T-pose that come back as p and n in the modelled pose"""
        M = s.skin_matrices(W, s.model); L = np.linalg.inv(M[:, :3, :3])
        q = np.einsum("vij,vj->vi", L, p - M[:, :3, 3]); m = np.einsum("vij,vj->vi", L, n)
        return q.astype(F32), (m / np.maximum(norm(m), 1e-9)[:, None]).astype(F32)

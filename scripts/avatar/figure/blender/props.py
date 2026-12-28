"""What the figure has in its hand: a game controller, a mug and a plush toy, own shapes only, a little larger than life so that they still read at 160 pixels.

A prop hangs from the right hand. A hanging arm with a mug at the thigh looks wrong, so every prop comes with a pose of the arm: `Hold`. It is worked out once,
in the coordinates of the resting figure with a straight trunk (x its left, y up, z to the front, metres; "hold space"), and the prop is modelled right there,
upright, where the hand has it. From there it goes back to the modelled figure's hanging hand, as every other piece. The figure's file says in
LCO_avatar.parts[...].hold which turns the arm's bones take and how much in which clip (post.py writes it with `data`); the app lays them over the clip
(crates/lco-avatar/src/hold.rs), the same on the card and on the CPU, because only the bones know about it.

One bone is added, "prop", the child of the right hand in the middle of the grip: as a clip that needs both hands free starts, it shrinks to nothing."""
import numpy as np
from sdf import *
from wear import Piece, Item
from rig import HALF, helper
import clips

BONE, HAND = "prop", "rightHand"
FINGERS = ("Index", "Middle", "Ring", "Little")
ARM = ("Shoulder", "UpperArm", "LowerArm", "Hand")
HIGH = 26                                                # degrees the arm goes up where the knees need the room (`UP` below): it lifts the thing by about 0.11
PALM = 0.0145                                            # from the middle of the hand to the palm (body.py: the cushion)
TIP = {"Index": (0.0110, 0.0104, 0.0090), "Middle": (0.0114, 0.0107, 0.0092), "Ring": (0.0109, 0.0103, 0.0088), "Little": (0.0096, 0.0089, 0.0076)}

def wrap(R, r, u):
    """how far the fingers close round a bar of radius r that lies across the palm, u before the wrist (for a hand of size 1): each joint turns until its finger touches"""
    k = R.b["hand"]; I = R.idx; h = R.rest[I[HAND]]; c = np.array((u, -(PALM + r))); out = []
    for f in FINGERS:
        js = [(R.rest[I["right" + f + j]] - h) / k for j in ("Proximal", "Intermediate", "Distal")]; L = [np.linalg.norm(js[1] - js[0]), np.linalg.norm(js[2] - js[1]), 0.019]
        p, a, tab = np.array((-js[0][0], js[0][1])), 0.0, []
        for j, (l, top) in enumerate(zip(L, (86, 104, 74))):
            x = 0.0
            while x < top:
                d = np.array((np.cos(np.radians(a + x + 1)), -np.sin(np.radians(a + x + 1)))); t = np.clip((c - p) @ d, 0, l)
                if np.linalg.norm(c - p - d * t) < r + TIP[f][j] - 0.0015: break
                x += 1
            a += x; p = p + l * np.array((np.cos(np.radians(a)), -np.sin(np.radians(a)))); tab.append(x)
        out.append(tuple(tab))
    return out

class Hold:
    """one arm's pose. back: where the back of the hand looks, thumb: where its thumb side points; bar: a point of the thing that lies in the fist; r, u: how thick it is
    there and how far before the wrist; elbow: where the elbow points; fingers: a table like clips.HANDS, or None: closed round the bar; shoulder: up, forward"""
    def __init__(s, B, bar, back, thumb, elbow, r=0.0095, u=0.060, fingers=None, thumb_=(-24, 24, 38), shoulder=(1.0, 2.0)):
        R = B.rig; M = clips.Maker(R); k = R.b["hand"]; K = unit(V(*back)); U = V(*thumb); U = unit(U - K * float(U @ K)); s.R = R
        H = np.stack([np.cross(K, U), K, U], 1); w = V(*bar) - H @ V(-u * k, -(PALM * k + r), 0.0); s.wrist = w
        c = {q: (np.array(v, float) if np.ndim(v) else v) for q, v in M.stand.items()}
        for q in ("hips", "hipr", "spine", "chest", "neck", "head"): c[q] = np.zeros(3)
        c["hR"] = np.array(fingers or (*wrap(R, r / k, u), thumb_, (0, 0, 0)), float); c["shR"] = np.array(shoulder, float); c["ikR"] = np.array((1.0, *w, *elbow, *-H[:, 0], *K), float)
        P, off = M.pose(c); W = R.fk(P, np.zeros(3, F32)); I = R.idx
        s.H, s.h, s.elbow = W[I[HAND]][:3, :3], W[I[HAND]][:3, 3], W[I["rightLowerArm"]][:3, 3]; s.bar = V(*bar)
        if np.linalg.norm(s.h - w) > 0.008: print("PROP: the arm is too short by %.1f mm" % (1000 * np.linalg.norm(s.h - w)))      # up to 6 mm is the resting arm: its bones lie 2 and 4 mm beside the straight line `Maker.arm` counts with; the thing goes where the wrist is (s.h)
        s.arm = {n: P[n] for n in ["right" + a for a in ARM]}; s.grip = {n: P[n] for n in P if n.startswith("right") and any(f in n for f in FINGERS + ("Thumb",))}
        up = dict(s.arm); G = lambda n: W[I[n]][:3, :3]; k = "rightShoulder"; up["rightUpperArm"] = G(k).T @ rot("x", -HIGH) @ G(k) @ s.arm["rightUpperArm"]; s.high = up      # the same arm raised as a whole: both arms turn round the line through both shoulders, so a thing held in two hands stays in both
        s.out = R.R[HAND] @ s.H.T
    def place(s, v): return (s.R.M[HAND] + (np.asarray(v, F32) - s.h) @ s.out.T).astype(F32)               # hold space -> the modelled figure
    def turn(s, n): return (np.asarray(n, F32) @ s.out.T).astype(F32)
    def back(s, v): return (s.h + (np.asarray(v, F32) - s.R.M[HAND]) @ s.out).astype(F32)

class Kit:
    """collects the pieces of a prop. A piece is modelled around the prop's own middle: `at` + `turn` @ point is its place in hold space."""
    def __init__(s, B, name, hold, at, turn=None, size=1.0):
        s.B, s.hold, s.at, s.R, s.P, s.name, s.size = B, hold, V(*at), np.eye(3, dtype=F32) if turn is None else np.asarray(turn, F32), [], name, size
    def lay(s, v, n): return s.hold.place(s.at + s.size * v @ s.R.T), s.hold.turn(n @ s.R.T)
    def weigh(s, v):
        w = np.zeros((len(v), len(s.B.rig.names)), F32); w[:, s.B.rig.idx[HAND]] = 1; return w
    def add(s, slot, kind, tris=0, lo=None, hi=None, h=0.0032, f=None, mesh=None, paint=(), tone=None, rgb=None, mat=None, keep=None):
        def make():
            from geo import build                                          # only inside Blender (the finishing step reads this file too)
            v, n, t = mesh() if mesh else build(f, lo, hi, h, tris, keep=keep); s.last = v; v, n = s.lay(v, n); return v, n, t
        local = lambda g: (lambda p, *a: g((s.hold.back(p) - s.at) @ s.R / s.size, *a))
        pc = Piece(None, slot, kind, 0, lo, hi, mesh=make, weigh=s.weigh, paint=[(local(x[0]), *x[1:]) for x in paint], tone=(lambda p, n: local(tone)(p)) if tone else None)
        pc.rgb, pc.mat = rgb, mat or ""; s.P.append(pc)
    def item(s): return Item("prop:" + s.name, s.P, [])

DARK, INK = (0.165, 0.170, 0.185), (0.085, 0.070, 0.080)            # fixed colours, as on a screen (sRGB)

def lathe(prof, n, up=1.0):
    """a ready surface: the profile (radius, height, normal's radius part, normal's height part) turned round the y axis"""
    prof = np.asarray(prof, float); a = np.arange(n) * 2 * np.pi / n; v, nn, t = [], [], []
    for r, y, nr, ny in prof: v += [(r * np.sin(x), y, r * np.cos(x)) for x in a]; nn += [(nr * np.sin(x), ny, nr * np.cos(x)) for x in a]
    for i in range(len(prof) - 1):
        for j in range(n): a0, a1, b0, b1 = i * n + j, i * n + (j + 1) % n, (i + 1) * n + j, (i + 1) * n + (j + 1) % n; t += [(a0, a1, b1), (a0, b1, b0)]
    v, nn, t = np.array(v, F32), np.array(nn, F32), np.array(t, np.int64)
    c = v[t]; good = np.linalg.norm(np.cross(c[:, 1] - c[:, 0], c[:, 2] - c[:, 0]), axis=1) > 1e-10
    return v, nn / np.maximum(norm(nn), 1e-9)[:, None], t[good]

# ---------------------------------------------------------------- the mug
HEART = ("0110110", "1111111", "1111111", "0111110", "0011100", "0001000")
MUG = dict(r=0.056, half=0.062, wall=0.0085, gap=0.037)

def hold_mug(B):
    K = unit(V(-1.0, 0.0, 0.30)); z = 0.012 * (B.b["head"] == "b"); at = V(-0.098, 0.965, 0.228 + z)
    return Hold(B, at + K * (MUG["r"] + MUG["gap"]), K, (0, 1, 0), (-0.75, -0.75, -0.35)), at

def mug(B):
    hold, at = hold_mug(B); K = Kit(B, "mug", hold, at); r, hh, w = MUG["r"], MUG["half"], MUG["wall"]; o = unit(V(*(hold.bar - at))); up = V(0, 1, 0); n = 36
    # the cup is turned, not carved: a clean round rim
    ro = lambda y: r * (1.0 + 0.030 * y / hh)                              # a little wider at the top
    prof = [(0.0, -hh, 0, -1), (r * 0.74, -hh, 0, -1), (r * 0.86, -hh + 0.0010, 0.40, -0.92), (r * 0.945, -hh + 0.0075, 0.86, -0.50), (ro(-hh + 0.018), -hh + 0.018, 1, -0.06), (ro(-0.008), -0.008, 1, -0.03), (ro(hh - 0.014), hh - 0.014, 1, -0.03),
            (ro(hh) , hh - 0.0042, 1, 0.05), (ro(hh) - 0.0014, hh - 0.0012, 0.70, 0.71), (ro(hh) - w * 0.5, hh, 0, 1), (ro(hh) - w + 0.0014, hh - 0.0012, -0.70, 0.71), (ro(hh) - w, hh - 0.0042, -1, 0.05), (ro(hh) - w, hh - 0.026, -1, 0.03)]
    K.add("prop", "shoe", mesh=lambda: lathe(prof, n))
    d = hh - 0.0195; ri = ro(hh) - w + 0.0004
    K.add("", "shoe", mesh=lambda: lathe([(ri, d + 0.0010, -0.35, 0.94), (ri - 0.006, d, -0.08, 1), (0.0, d, 0, 1)], n), rgb=(0.250, 0.140, 0.085), mat="drink")
    pts = [o * a + up * b for a, b in ((r - 0.006, 0.049), (r + 0.018, 0.0525), (r + 0.034, 0.040), (r + 0.0375, 0.014), (r + 0.0375, -0.014), (r + 0.034, -0.040), (r + 0.018, -0.0525), (r - 0.006, -0.049))]
    cup = lambda p: np.hypot(p[:, 0], p[:, 2]) - r * 0.97
    K.add("prop", "shoe", 460, np.minimum(*(np.array(pts)[[0, 3]])) - 0.075, np.maximum(*(np.array(pts)[[0, 3]])) + 0.075, 0.0030, f=lambda p: smax(tube(p, pts, [0.0125, 0.0105, 0.0098, 0.0095, 0.0095, 0.0098, 0.0105, 0.0125], 6), -cup(p), 0.002))
    def heart():
        s = 0.0092; W, H = len(HEART[0]), len(HEART); on = lambda i, j: 0 <= i < W and 0 <= j < H and HEART[j][i] == "1"; v, nn, t = [], [], []; side = 0.06
        def at_(i, j, lift): y = (H / 2 - j) * s + 0.001; a = side + (i - W / 2) * s / r; R0 = ro(y) + lift; return V(R0 * np.sin(a), y, R0 * np.cos(a)), V(np.sin(a), 0, np.cos(a))
        def quad(q, m=None):
            b = len(v)
            for p, x in q: v.append(p); nn.append(x if m is None else m)
            t.extend([(b, b + 1, b + 2), (b, b + 2, b + 3)])
        for j in range(H):
            for i in range(W):
                if not on(i, j): continue
                quad([at_(i, j + 1, 0.0013), at_(i + 1, j + 1, 0.0013), at_(i + 1, j, 0.0013), at_(i, j, 0.0013)])
                for (di, dj), (a, b) in (((0, -1), ((i + 1, j), (i, j))), ((0, 1), ((i, j + 1), (i + 1, j + 1))), ((-1, 0), ((i, j), (i, j + 1))), ((1, 0), ((i + 1, j + 1), (i + 1, j)))):
                    if on(i + di, j + dj): continue
                    A, B_, C, D = at_(*a, 0.0013)[0], at_(*b, 0.0013)[0], at_(*b, -0.001)[0], at_(*a, -0.001)[0]; quad([(A, 0), (B_, 0), (C, 0), (D, 0)], unit(np.cross(B_ - A, D - A)))
        return np.array(v, F32), np.array(nn, F32), np.array(t, np.int64)
    K.add("prop2", "shoe", mesh=heart)
    return K.item()

# ---------------------------------------------------------------- the plush toy: a round thing with two stubby horns
def hold_plush(B):
    z = 0.010 * (B.b["head"] == "b"); at = V(-0.127, 0.930, 0.228 + z); R_ = rot("y", -12) @ rot("z", 5)
    return Hold(B, at + V(0.020, -0.002, 0.030), (0.0, -1.0, 0.06), (-0.93, 0.0, 0.36), (-0.88, -0.50, -0.10), r=0.010, u=0.080, fingers=((2, 8, 6), (2, 8, 6), (3, 8, 6), (5, 10, 8), (14, 0, 2), (0.9, 0, 0))), at, R_

def plush(B):
    hold, at, R_ = hold_plush(B); K = Kit(B, "plush", hold, at, R_); m = lambda p: mirror(p)
    head = lambda p: ell(p, (0, 0.148, 0.002), (0.069, 0.058, 0.060)); trunk = lambda p: ell(p, (0, 0.066, 0), (0.066, 0.068, 0.058))
    def fur(p):
        q = m(p); d = smin(head(p), trunk(p), 0.022); d = smin(d, ell(q, (0.034, 0.012, 0.042), (0.024, 0.021, 0.033)), 0.007)               # feet
        d = smin(d, cone(q, V(0.052, 0.092, 0.020), V(0.074, 0.064, 0.040), 0.0165, 0.0150), 0.007)                                        # arms
        ear = ell(q, (0.076, 0.172, -0.004), (0.028, 0.018, 0.011), rot("z", 22)); d = smin(d, smax(ear, -ell(q, (0.079, 0.172, 0.010), (0.018, 0.010, 0.009), rot("z", 22)), 0.004), 0.006)
        return smin(d, ball(p, (0, 0.030, -0.056), 0.017), 0.008)                                                                          # a stub of a tail
    belly = lambda p: np.where(p[:, 2] > 0, np.hypot(p[:, 0] / 0.043, (p[:, 1] - 0.064) / 0.050), 9.0)
    K.add("prop", "cloth", 1300, (-0.125, -0.02, -0.09), (0.125, 0.225, 0.09), 0.0036, f=fur, paint=((belly, -1.0, 1.0, "prop2"),), tone=lambda p: 1 - 0.30 * np.exp(-((belly(p) - 1.0) / 0.06) ** 2))
    K.add("prop2", "cloth", 190, (-0.06, 0.18, -0.03), (0.06, 0.26, 0.03), 0.0030, f=lambda p: cone(m(p), V(0.033, 0.192, 0.002), V(0.043, 0.226, 0.000), 0.0145, 0.0070))
    on = lambda x, y: project(head, np.array([(x, y, 0.05)], F32), 8, 0.03)[0]; e = on(0.027, 0.150)
    K.add("", "shoe", 150, (-0.045, 0.125, 0.03), (0.045, 0.175, 0.075), 0.0024, f=lambda p: ell(m(p), e, (0.0088, 0.0112, 0.0060)), rgb=INK, mat="eye")
    g = e + V(0.0028, 0.0046, 0.0050); K.add("", "shoe", 36, (-0.045, 0.125, 0.03), (0.045, 0.175, 0.075), 0.0016, f=lambda p: np.minimum(ball(p, g, 0.0030), ball(p, V(-g[0] + 0.0056, g[1], g[2]), 0.0030)), rgb=(0.96, 0.96, 0.96), mat="gleam")
    s_ = on(0.0, 0.133); K.add("prop2", "cloth", 80, (-0.03, 0.11, 0.03), (0.03, 0.155, 0.085), 0.0024, f=lambda p: ell(p, s_ - V(0, 0, 0.002), (0.0165, 0.0115, 0.0085)))
    K.add("", "shoe", 36, (-0.012, 0.125, 0.05), (0.012, 0.150, 0.085), 0.0016, f=lambda p: ell(p, s_ + V(0, 0.0045, 0.0060), (0.0058, 0.0042, 0.0035)), rgb=INK, mat="eye")
    return K.item()

# ---------------------------------------------------------------- the game controller: two grips, two sticks, a d-pad, four coloured buttons (nobody's shape)
PAD_GRIP = V(0.0790, -0.0640, -0.004), V(0.0560, -0.0040, 0.0)            # the axis of a grip, from its end up to the body
PAD = 1.12

def hold_controller(B):
    """held in both hands in front of the belly, as in play: its face looks up at the figure, its back and the keys on its upper edge at the viewer"""
    z = 0.010 * (B.b["head"] == "b"); R_ = rot("y", 180) @ rot("x", -30); at = V(0.0, 0.965, 0.262 + z)
    a, b = (at + PAD * (R_ @ g) for g in PAD_GRIP); out = R_ @ V(1.0, 0.0, 0.10)
    return Hold(B, a + (b - a) * 0.42, out, b - a, (-0.80, -0.60, -0.30), r=0.0225, u=0.060, thumb_=(-34, 14, 20)), at, R_

def controller(B):
    hold, at, R_ = hold_controller(B); K = Kit(B, "controller", hold, at, R_, PAD); m = lambda p: mirror(p)
    face = 0.0165
    def shell(p):
        q = m(p); d = box(q, (0, 0.012, 0), (0.074, 0.037, face), 0.0160); d = smin(d, ell(q, (0.054, 0.012, 0), (0.040, 0.038, 0.0185)), 0.010)
        d = smin(d, cone(q, PAD_GRIP[1], PAD_GRIP[0], 0.0235, 0.0185), 0.018); return d
    K.add("prop", "shoe", 900, (-0.12, -0.10, -0.04), (0.12, 0.07, 0.04), 0.0034, f=shell)
    K.add("prop2", "shoe", 150, (-0.10, 0.03, -0.03), (0.10, 0.07, 0.03), 0.0030, f=lambda p: box(m(p), (0.053, 0.0475, -0.002), (0.024, 0.0095, 0.0120), 0.0080))                                     # the two keys on the upper edge
    K.add("prop2", "shoe", 130, (-0.10, -0.01, -0.05), (0.10, 0.05, 0.0), 0.0030, f=lambda p: smax(ell(m(p), (0.053, 0.0300, -0.0120), (0.0185, 0.0200, 0.0165), rot("x", 18)), -box(p, (0, 0.060, 0.0), (0.2, 0.0145, 0.2), 0.001), 0.003))    # the two triggers on its back
    top = lambda x, y: float(project(shell, np.array([(x, y, 0.03)], F32), 8, 0.03)[0][2])
    X, Y = 0.0250, -0.0085; z0 = top(X, Y)
    K.add("", "shoe", 150, (-0.05, -0.04, 0.0), (0.05, 0.03, 0.04), 0.0028, f=lambda p: smin(cone(m(p), V(X, Y, z0 - 0.004), V(X, Y, z0 + 0.0005), 0.0150, 0.0135), cone(m(p), V(X, Y, z0), V(X, Y, z0 + 0.0060), 0.0070, 0.0060), 0.002), rgb=DARK, mat="dark")
    K.add("prop2", "shoe", 150, (-0.05, -0.04, 0.0), (0.05, 0.03, 0.05), 0.0026, f=lambda p: ell(m(p), (X, Y, z0 + 0.0105), (0.0122, 0.0122, 0.0056)))
    Dx, Dy = -0.0560, 0.0230; zd = top(Dx, Dy)
    K.add("", "shoe", 110, (Dx - 0.03, Dy - 0.03, 0.0), (Dx + 0.03, Dy + 0.03, 0.04), 0.0022, f=lambda p: np.minimum(box(p, (Dx, Dy, zd), (0.0160, 0.0056, 0.0050), 0.0016), box(p, (Dx, Dy, zd), (0.0056, 0.0160, 0.0050), 0.0016)), rgb=DARK, mat="dark")
    for (dx, dy), rgb, name in (((0, 1), (0.20, 0.56, 0.82), "blue"), ((1, 0), (0.95, 0.70, 0.16), "yellow"), ((0, -1), (0.83, 0.22, 0.24), "red"), ((-1, 0), (0.30, 0.68, 0.36), "green")):
        c = V(-Dx + 0.0118 * dx, Dy + 0.0118 * dy, 0); c[2] = top(c[0], c[1])
        K.add("", "shoe", 44, c - 0.012, c + 0.012, 0.0020, f=lambda p, c=c: ell(p, c, (0.0072, 0.0072, 0.0062)), rgb=rgb, mat=name)
    return K.item()

# ---------------------------------------------------------------- what the finished file needs (post.py): the bone, its weights, and the hold
HOLDS = {"controller": hold_controller, "mug": hold_mug, "plush": hold_plush}
BOTH = ("controller",)                                    # held with the left hand too: its arm is the right one's mirror image
# how much of the hold a clip keeps: the holding arm, the other arm (only a thing held with both hands has a say there), the thing itself (0: put away, the hand is
# free), and how far the arm is raised (1: by HIGH degrees)
KEEP, ONE, AWAY, UP = (1.0, 1.0, 1.0, 0.0), (1.0, 0.0, 1.0, 0.0), (0.0, 0.0, 0.0, 0.0), (1.0, 1.0, 1.0, 1.0)
ALL = {"sit-down": UP, "get-up": UP, "clap-m": AWAY}      # the knees come up to the belly on the way down and up again; nobody claps with one hand
CLIPS = {"controller": {**ALL, **dict.fromkeys(("wave-m", "thumb-m", "look-up-m", "hip-m", "cheer-m", "stretch-m", "shrug-m"), ONE), "point-m": AWAY}, "mug": ALL, "plush": ALL}      # the arm that points goes through the place in front of the belly
FEET = "m"                                                # the set of clips (clips.py, "set") in which the left hand waves, points and thinks: a figure with a prop stands on those feet
def worn(D): return [n for n in D["items"] if n.startswith("prop:")]
def extend(R, B, D):
    """the bone at the very end of the rig; the props' pieces follow it instead of the hand"""
    if not worn(D): return
    k = B.b["hand"]; R.J[BONE] = (HAND, (R.rest[R.idx[HAND]] + V(-0.060, -0.030, 0.0) * k).astype(F32))
    R.names = list(R.J); R.idx = {n: i for i, n in enumerate(R.names)}; R.parent = [R.idx[R.J[n][0]] if R.J[n][0] else -1 for n in R.names]; R.rest = np.stack([R.J[n][1] for n in R.names])
    R.model = R.fk(R.model_pose(), R.drop); R.M = {n: R.model[i][:3, 3] for n, i in R.idx.items()}; R.R = {n: R.model[i][:3, :3] for n, i in R.idx.items()}
    for s in D["subs"]:
        w = np.pad(s["w"], ((0, 0), (0, len(R.names) - s["w"].shape[1])))
        if s["item"].startswith("prop:"): w[:, R.idx[BONE]] = w[:, R.idx[HAND]]; w[:, R.idx[HAND]] = 0
        s["w"] = w
def data(R, B, name):
    """LCO_avatar.parts[name].hold: for every bone of the arm, its helper bones and the closed fingers: node, x, y, z, w, and x, y, z, w of the raised arm where that is another turn"""
    n = name.split(":")[1]; H = HOLDS[n](B)[0]
    def turns(P):
        q = {b: clips.quat(np.asarray(m, float)) for b, m in P.items()}
        q.update({h: helper(q[of], kind) for h, (_, of, kind) in HALF.items() if of in q})
        return q
    nums = lambda v: [round(float(x), 5) for x in (v[1], v[2], v[3], v[0])]; say = lambda q, high={}: [[R.idx[b] + 1] + nums(v) + (nums(high[b]) if b in high else []) for b, v in q.items()]
    arm, grip, high = turns(H.arm), turns(H.grip), turns(H.high); high = {b: q for b, q in high.items() if abs(float(q @ arm[b])) < 0.99999}
    out = {"bone": R.idx[BONE] + 1, "arm": say(arm, high), "grip": say(grip), "feet": FEET, "usual": list(KEEP), "clips": {c: list(w) for c, w in CLIPS.get(n, {}).items()}}
    left = lambda d: {"left" + b[5:]: q * np.array((1, 1, -1, -1)) for b, q in d.items()}
    if n in BOTH: out["other"] = say(left({**arm, **grip}), left(high))
    return out

# Newer tops (the older ones are in tops.py, which stays as it was): the puffer jacket.
import numpy as np
from sdf import *
from wear import *
from tops import Top, sc, nk

def puffer(B):
    """a quilted jacket, zipped to a funnel collar, knitted band at the hem and at the cuffs in the second colour; the quilting is horizontal channels (a bulge between two seams)"""
    g = 0.0215; T = Top(B, g, 0.708, sc(B, 0.0680, 0.0640, 0.0490), 1.92, (1.164, 0.0700 * A(B, 1.0, 0.92), 0.40), flare=0.006, loose=A(B, 0.90, 0.66), puff=0.004, blouse=(0.770, 0.055, 0.008), nape=1.22)
    T.cap_folds(0.6); T.elbow_folds(0.7); T.wrist_folds(0.5)                    # a stuffed jacket has fewer and softer folds than cloth does; none on the body at all (M1c: they made the quilted rings wave like abs; only the quilting shapes the trunk)
    PITCH, DEEP = 0.056, 0.0058                                                                    # distance between two seams along the body and along the arm; how far a channel bulges between them
    Lu = float(np.linalg.norm(B.arm_line("left")[1] - B.arm_line("left")[0])); Ll = float(np.linalg.norm(B.arm_line("left")[2] - B.arm_line("left")[1]))
    def rings(p):
        """(how many channels up from the hem, or along the arm from the shoulder; how far from the arm hole, where trunk and sleeve meet)"""
        t = T.arm_t(p); s = np.where(t <= 1, t * Lu, Lu + (t - 1) * Ll); return np.where(t > -8, s, p[:, 1] - T.hem) / PITCH, np.abs(T.trunk(p) - np.minimum(T.sleeve(p, "left"), T.sleeve(p, "right"))), t > -8, s
    def lines(p): u, gap, arm, s = rings(p); return np.where((gap > 0.006) & (u > 0.5) & (p[:, 1] < 1.150) & (T.raw(p) > -0.008), 2 * u, -99.0)          # the mesh gets a row of corners on every seam and on every crest: not on the collar, not on the inner side
    def chan(p):
        """0 at a seam .. 1 in the middle of a channel: rings round the body and round the sleeves. They fade out towards the arm hole, where the two counts meet (it had torn specks)"""
        u, gap, arm, s = rings(p); k = step(0.004, 0.024, gap) * np.where(arm, step(0.0, 0.05, s), 1.0) * step(1.160, 1.130, p[:, 1])
        return (0.6 + (np.abs(np.sin(np.pi * u)) ** 0.75 - 0.6) * k) * np.where(arm, 1.0, step(0.012, 0.055, p[:, 1] - T.hem))
    def quilt(p): return T(p) - DEEP * chan(p)
    def tone(p, n): return np.clip(0.52 + 0.48 * chan(p), 0.4, 1.0).astype(F32) * T.tone(0.012)(p, n)
    def collar(p):
        c = V(0, 1.150, -0.034); ax = unit((0, 1, 0.30)); q = p - c; h = q @ ax; f = q - h[:, None] * ax; r = np.sqrt(f[:, 0] ** 2 + (f[:, 1] ** 2 + f[:, 2] ** 2) * 0.92); R0 = A(B, 0.0745, 0.0690); h = h + 0.30 * np.maximum(-q[:, 2], 0)
        d = np.sqrt(np.maximum(np.abs(r - (R0 + 0.05 * np.clip(h, 0, 0.07) + 0.0030 * np.cos(np.arctan2(p[:, 0], p[:, 2]) * 14))) - 0.0060, 0) ** 2 + np.maximum(np.abs(h - 0.040) - 0.044, 0) ** 2) - 0.0085          # a funnel that opens a little towards the chin, with a few soft vertical creases
        return smax(d, -np.maximum(T.raw(p) + 0.003, 0.0 - T.hole(p)[0] - 0.002), 0.004)
    def zip_():
        y = np.linspace(T.hem + 0.020, 1.130, 40); P = np.zeros((40, 3, 3), F32)
        for k, o in enumerate((-0.0042, 0.0, 0.0042)): P[:, k] = np.stack([np.full(40, o), y, np.full(40, 0.22)], 1)
        q = P.reshape(-1, 3).astype(F32)
        for _ in range(60): q[:, 2] -= np.clip(quilt(q) - 0.0012, -0.02, 0.02) * 0.8
        v, n, t = sheet(q.reshape(40, 3, 3), 0.0036); return v, n, t
    pk = lambda p: smax(smax(smax(quilt(p) - 0.0050, np.abs(p[:, 0] - A(B, 0.092, 0.080)) - 0.040, 0.006) * 1.0, np.abs(p[:, 1] - 0.830) - 0.034, 0.006), 0.02 - p[:, 2], 0.004)
    # the hem band gets 2400 triangles (was 600: that budget decimated the thin dark band into ragged specks at the lower back and sides)
    return Item("top:puffer", [Piece(quilt, "top", "cloth", 3000, *ALL, 0.0040, parts=T.parts, paint=[T.ends(0.034)], tone=tone, lines=lines, e=0.0028), Piece(collar, "top", "cloth", 1000, (-0.2, 1.06, -0.2), (0.2, 1.32, 0.2), 0.0034, parts=only_trunk),
                               Piece(None, "top2", "cloth", 0, *ALL, parts=only_trunk, mesh=zip_), T.waist(0.040, "top2", 2400, 0.0075)], SLEEVES + ["skin:torso"])

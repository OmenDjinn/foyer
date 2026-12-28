# Tops, fifth batch: tops of two broad colours. The fan T-shirt (its two colours come from a game's cover: the program sets the slots `top` and `top2`), the block hoodie and the
# panel jacket. The shapes are those of the older tops (tops.py, tops3.py); what is new is where the cloth changes its colour, and a sewn seam wherever it does.
import numpy as np
from sdf import *
from wear import *
from tops import Top, sc, nk, hoodie

def seams(T, tone, *lines):
    """the tone of a cloth with a sewn seam along every border: lines are the functions of its paint with the values where they cut. So two blocks still part where both have nearly the same colour"""
    def f(p, n):
        out = tone(p, n)
        for g, *at in lines:
            s = g(p)
            for a in at: out = out * (1 - 0.34 * np.exp(-((s - a) / 0.0042) ** 2) * (s > -5))
        return np.clip(out, 0.4, 1.0).astype(F32)
    return f

def sleeve_block(T, top=(-0.004, 0.080), low=(-0.024, -0.090)):
    """the sleeves from a seam that goes from the shoulder's top down to the armpit (as Top.raglan does from the neck): over 0 on the sleeve's side"""
    def f(p):
        q = mirror(p); S = T.B.rig.M["leftUpperArm"]; a, b = V(S[0] + top[0], S[1] + top[1], 0), V(S[0] + low[0], S[1] + low[1], 0); d = b - a; nrm = unit(V(-d[1], d[0], 0))
        return np.maximum(-smax(-((q - a) @ nrm), -(q[:, 1] - S[1] + 0.118) * 0.8, 0.030), T.trunk(p) - np.minimum(T.sleeve(p, "left"), T.sleeve(p, "right")) - 0.016)
    return f

def poly2(p, pts):
    """distance to a flat outline in the picture plane, seen from the front"""
    q = p[:, :2]; pts = np.array(pts, F32); d = np.full(len(q), FAR, F32); inside = np.zeros(len(q), bool)
    for a, b in zip(pts, np.roll(pts, -1, 0)):
        e = b - a; w = q - a; t = np.clip(w @ e / float(e @ e), 0, 1); d = np.minimum(d, np.hypot(*(w - t[:, None] * e).T))
        inside ^= ((a[1] > q[:, 1]) != (b[1] > q[:, 1])) & (q[:, 0] < (b[0] - a[0]) * (q[:, 1] - a[1]) / (b[1] - a[1] if b[1] != a[1] else 1e-9) + a[0])
    return np.where(inside, -d, d).astype(F32)

def fan(B):
    """a T-shirt in the two colours of a game: sleeves, collar and a wide band round the chest in the second one, a star on the band and the sleeves' hems in the first"""
    T = Top(B, 0.0112, 0.704, sc(B, 0.0580, 0.0540, 0), 0.62, (1.164, nk(B, 0.0625), 0.40), flare=A(B, 0.010, 0.006), loose=A(B, 0.70, 0.40))
    T.body_folds(1.25); T.cap_folds(1.2)
    lo, hi = 0.884, 0.996; arm = sleeve_block(T); belt = T.on_body(lo, hi)
    cx, cy, R = 0.0, (lo + hi) / 2 - 0.002, 0.047
    star = [(cx + np.sin(k * np.pi / 5) * (R if k % 2 == 0 else R * 0.46), cy + np.cos(k * np.pi / 5) * (R if k % 2 == 0 else R * 0.46)) for k in range(10)]
    def badge(p): return smax(smax(T.raw(p) - 0.0032, poly2(p, star) - 0.0012, 0.0022), np.maximum(0.02 - p[:, 2], -(T.raw(p) + 0.004)), 0.003)
    return Item("top:fan", [T.main(tris=5400, paint=[(lambda p: p[:, 1], lo, hi, "top2"), (arm, 0.0, 9.0, "top2")], tone=seams(T, T.tone(), (belt[0], lo, hi), (arm, 0.0))), T.rib("top2"),
                            T.band(0.022, "top", 520, over=-0.0020, deep=0.003), Piece(badge, "top", "cloth", 560, (-0.08, 0.86, 0.0), (0.08, 1.02, 0.25), 0.0026, parts=only_trunk)], ["skin:torso", "skin:shoulders"])

def blockhoodie(B):
    """the hoodie in two halves: hood, shoulders and chest in the first colour; from a seam under the chest down, with the pocket and the waist, and the lower sleeves in the second"""
    it = hoodie(B); main, hood, pocket, _, waist, cuffs = it.pieces; T = main.f; cut, arm = 0.876, 0.80
    main.paint = [T.on_body(-1.0, cut), T.on_arms(arm, 9.0)]; main.tone = seams(T, T.tone(), (T.on_body(0, 0)[0], cut), (lambda p: (T.arm_t(p) - arm) * 0.20, 0.0))
    pocket.slot = waist.slot = cuffs.slot = "top2"
    it.name = "top:blockhoodie"; return it

def paneljacket(B):
    """a light sports jacket, zipped up to a stand collar: a yoke over the shoulders that comes down to a point at the zip, and the upper sleeves, in the second colour; a stripe of it under the point"""
    g = 0.0195; T = Top(B, g, 0.716, sc(B, 0.0640, 0.0600, 0.0450), 1.92, (1.164, 0.0635 * A(B, 1.0, 0.92), 0.40), flare=0.006, loose=A(B, 0.88, 0.62), puff=0.007, blouse=(0.770, 0.055, 0.009), nape=1.22)
    T.body_folds(1.0); T.cap_folds(1.2); T.elbow_folds(1.3); T.wrist_folds(1.3)
    arm = 0.92; on = lambda p: T.trunk(p) - np.minimum(T.sleeve(p, "left"), T.sleeve(p, "right")) < 0.012
    def point(p): return (p[:, 1] - 0.62 * np.abs(p[:, 0])).astype(F32)                    # its height over the zip: the borders fall towards the middle
    y0, y1, y2 = 0.940, 0.914, 0.890                                                      # the yoke's edge, and the stripe under it (the cloth is first cut along its middle, so that their tips are sharp)
    block = sleeve_block(T); low = T.on_arms(arm, 9.0, "top")
    def collar(p):
        c = V(0, 1.150, -0.034); ax = unit((0, 1, 0.30)); q = p - c; h = q @ ax; f = q - h[:, None] * ax; r = np.sqrt(f[:, 0] ** 2 + (f[:, 1] ** 2 + f[:, 2] ** 2) * 0.92); R0 = A(B, 0.0735, 0.0682); h = h + 0.30 * np.maximum(-q[:, 2], 0)
        d = np.sqrt(np.maximum(np.abs(r - (R0 + 0.06 * np.clip(h, 0, 0.07))) - 0.0046, 0) ** 2 + np.maximum(np.abs(h - 0.028) - 0.044, 0) ** 2) - 0.0070
        return smax(d, -np.maximum(T.raw(p) + 0.011, 0.0 - T.hole(p)[0] - 0.002), 0.004)
    def zip_():
        """a thin strip from the waist band up to the collar's edge"""
        m = 56; y = np.linspace(T.hem + 0.012, A(B, 1.189, 1.187), m); P = np.zeros((m, 3, 3), F32)
        for k, o in enumerate((-0.0046, 0.0, 0.0046)): P[:, k] = np.stack([np.full(m, o), y, np.full(m, 0.22)], 1)
        q = P.reshape(-1, 3).astype(F32)
        for _ in range(60): q[:, 2] -= np.clip(smin(T.raw(q), collar(q), 0.006) - 0.0014, -0.02, 0.02) * 0.8
        return sheet(q.reshape(m, 3, 3), 0.0038)
    def pocket(p):
        q = mirror(p); R = rot("z", A(B, 24, 16)); u = (q - V(A(B, 0.106, 0.092), 0.815, 0)) @ R; d = smax(smax(T.raw(p) - 0.0046, np.abs(u[:, 0]) - 0.0085, 0.004), np.abs(u[:, 1]) - 0.042, 0.004)
        return smax(smax(d, 0.02 - p[:, 2], 0.004), -(T.raw(p) + 0.004), 0.003)
    def calm(p):          # no folds under the zip and the pockets
        x = np.abs(p[:, 0]); return 1 - np.maximum(step(0.040, 0.014, x), step(0.062, 0.036, np.abs(x - 0.106)) * step(0.745, 0.768, p[:, 1]) * step(0.890, 0.862, p[:, 1])) * step(0.0, 0.04, p[:, 2])
    T.calm = calm
    tone = seams(T, T.tone(0.0), (lambda p: np.where(on(p), point(p), -9.0), y0, y1, y2), (block, 0.0), (lambda p: np.where(T.arm_t(p) > -8, (T.arm_t(p) - arm) * 0.20, -9.0), 0.0))
    return Item("top:paneljacket", [T.main(tris=5400, paint=[(lambda p: p[:, 0], 0.0, 1e-6, "top"), (point, y0, 9.0, "top2"), (point, y2, y1, "top2"), (block, 0.0, 9.0, "top2"), low], tone=tone), Piece(collar, "top", "cloth", 900, (-0.2, 1.06, -0.2), (0.2, 1.32, 0.2), 0.0034, parts=only_trunk),
                                    Piece(None, "extra2", "cloth", 0, *ALL, parts=only_trunk, mesh=zip_), Piece(pocket, "top2", "cloth", 400, (-0.2, 0.74, 0.0), (0.2, 0.90, 0.25), 0.0024, parts=only_trunk),
                                    T.waist(0.040, "top2", 1200, 0.0045), T.band(0.040, "top2", 620, over=-0.0050, deep=0.004)], SLEEVES + ["skin:torso"])

# Tops of the wardrobe build (task M2a): a hoodie with the hood up, a poncho, a trench coat. The older tops are in tops.py and tops2.py, which stay as they were.
import numpy as np
from sdf import *
from wear import *
from tops import Top, sc, nk, hoodie, tee
import hair
from rig import three

HAIRS = ["hair:" + n for z in hair.HATZ.values() for n in z]                    # every hair: a hood that is up lies over all of them (and over the hats and the headphones, see hair.hides)


def relaxed(v, w, t):
    """the weights of a cloth mesh after make.py's own relax (armpits, shoulder tops, crotch): for a piece that has weights of its own, which make.py leaves as they are"""
    import __main__ as M
    if not hasattr(M, "relax"): return w                                 # looked at outside the pipeline: no difference to the shape
    class S: pass
    s = S(); s.kind, s.uv, s.v, s.w, s.t = "cloth", None, v, w, t; M.relax([s]); return s.w


def hood(B):
    """the hoodie with its hood up: a round shell of thick cloth that hugs the skull at the top and at the back, a face opening with a rolled hem that closes under
    the chin, and from the back of the head and the jaw down a taut neck that runs out into the hoodie's shoulders and upper back (no free lower edge: hood and
    body are ONE surface, so nothing can part where they meet when an arm goes up). Hair, hats and headphones are hidden under it; glasses stay on the face, their
    arms go into the hood. Pocket, waist and cuffs are the hoodie's own, and its body cloth (a Top, with its folds) is what the hood grows out of"""
    base = hoodie(B); T = base.pieces[0].f
    H = B.head; C = np.asarray(H.C, F32); cr = H.h["crown"]; t0 = 0.0130; K = 0.060
    yc = C[1] - 0.070; OA, OU, OD, RIM = 0.1340, 0.1560, 0.2080, 0.0140       # the face opening seen from the front: half width, up and down from its middle; the hem's roll
    def oval(p):
        """distance to the opening's outline in the front view (an egg: longer below, where it closes under the chin)"""
        x, y = p[:, 0], p[:, 1] - yc; b = np.where(y > 0, OU, OD).astype(F32); u = np.sqrt((x / OA) ** 2 + (y / b) ** 2); v = np.sqrt((x / OA ** 2) ** 2 + (y / b ** 2) ** 2)
        return np.where(v < 1e-6, -OA, u * (u - 1) / np.maximum(v, 1e-6)).astype(F32)
    def roll(p):
        """the cloth that gathers where the hood sits on the shoulders: one soft fold round the back and the sides and a fainter one over it, not the same all round (+ out, - in)"""
        a = np.arctan2(p[:, 0], -(p[:, 2] + 0.030)); k = step(-0.60, 0.30, np.cos(a)) * (0.82 + 0.18 * np.cos(a * 2 - 0.9)); y = p[:, 1] + 0.016 * np.cos(a) + 0.007 * np.sin(a * 2 + 0.7)
        return k * (0.0072 * bump(y, 1.222, 0.046) + 0.0036 * bump(y, 1.304, 0.040) - 0.0026 * bump(y, 1.266, 0.030))
    def seam(p): return np.exp(-(p[:, 0] / 0.0075) ** 2) * step(0.05, -0.02, p[:, 2]) * step(1.30, 1.38, p[:, 1])       # the seam down the middle of the hood's back
    def outer(p):
        """the outside of the hood alone"""
        d = H.skull(p) - (0.0190 + 0.0070 * step(0.02, 0.10, p[:, 2]))                                       # thick cloth on the skull; in front it stands a little further off the face
        d = smin(d, ell(p, (0, C[1] - 0.034, -0.018), V(cr[0] + 0.0260, 0.150, 0.150)), 0.030)               # over the ears
        d = smin(d, ell(p, (0, C[1] + 0.100, -0.150), V(0.060, 0.046, 0.052), rot("x", -40)), 0.070)         # a little slack at the back of the crown
        d = smin(d, ell(mirror(p), (0.127, 1.438, 0.024), V(0.038, 0.062, 0.106)), 0.050)                    # the whole side a little wider (1 to 3 mm): the arms of a pair of glasses run inside it
        col = cone(p, (0, C[1] - 0.036, -0.022), (0, 1.112, -0.030), cr[0] + 0.0110, 0.1200) - roll(p)       # taut from the back of the head and the jaw to the shoulders
        return smin(d, col, 0.036)
    def f(p):
        o = outer(p); d = smin(o, T.raw(p), K) + 0.0030 * seam(p)                                            # hood and hoodie as one solid, a soft valley between them
        d = smax(d, T.hem_line(p) - p[:, 1], 0.007)
        d = smax(d, -(o + t0), 0.003)                                                                        # room for the head and the neck
        d = smax(d, -smax(oval(p), 0.0 - p[:, 2], 0.012), 0.004)                                             # the face opening, cut from the front
        for sd, _ in SIDES:                                                                                  # the sleeves' ends and the waist are hollow, as Top has them
            c, t = along(B, sd, T.end); rr = T.radius(T.end) - 0.0085
            d = smax(d, -smax(cone(p, c - t * 0.06, c + t * 0.06, rr, rr), -(plane(p, c, t) + 0.018), 0.006), 0.004)
        return smax(d, -np.maximum(T.L(p, -0.0095), p[:, 1] - T.hem - 0.016), 0.004)
    def mid(p): return np.sqrt(oval(p) ** 2 + (outer(p) + t0 * 0.5) ** 2)                                      # distance to the opening's edge (the middle of the cloth there)
    def hem(p): return smax(mid(p) - RIM, 0.020 - p[:, 2], 0.010)                                              # the opening's rolled hem: a piece of its own, so that its darker tone has a clean border
    def hidden(v):
        """what nobody sees: the hood's inside away from the opening"""
        return (outer(v) < -0.55 * t0) & ((oval(v) > 0.060) | (v[:, 2] < -0.045))
    body_tone = T.tone()
    def tone(p, n):
        o = outer(p); out = body_tone(p, n) + 0.26 * np.clip(roll(p) / 0.0055, -1.0, 0.45) * step(0.03, 0.0, o) - 0.10 * seam(p)
        return np.clip(out * (1 - 0.36 * step(-0.30 * t0, -0.80 * t0, o)), 0.4, 1.0).astype(F32)             # the inside darker
    def hem_tone(p, n): return (0.60 - 0.16 * step(-0.35 * t0, -0.85 * t0, outer(p))).astype(F32)             # the hem a little darker than the cloth, its inner side darker still
    made = {}
    def surface():
        import geo
        v, n, t = geo.build(f, ALL[0], (0.62, 1.76, 0.34), 0.0042, 9300, hidden); made["n"], made["t"] = len(v), t; return v, n, t
    def weigh(p, parts=T.parts):
        """the body as the hoodie's cloth (with make.py's relax, which a piece with weights of its own does not get). The hood itself has no share in the arms:
        over a shoulder the plain rule gave its wall to the arm, and a raised arm pushed it through the skin of the neck (which is one piece with the head and
        cannot be hidden). What lies on the head goes with the head as the skin under it does (with the bones of the face's shape too: wide ears or a square
        jaw push the hood out), so a turned or bent head takes its hood along"""
        W = B.weights(p, None, True, only_trunk)
        if parts is T.parts:
            Wb = B.weights(p, None, True, parts)
            if made.get("n") == len(p): Wb = relaxed(p, Wb, made["t"])
            k = step(0.050, 0.012, outer(p))[:, None]; W = Wb * (1 - k) + W * k
        k = step(0.055, 0.020, H.skull(p)); W *= (1 - k)[:, None]; W[:, B.rig.idx["head"]] += k; B.rig._shape(W, p); return B.rig.top4(W)
    def strings(p, ends=(0.990, 0.968), lift=0.0):
        d = np.full(len(p), FAR, F32); g = lambda q: smin(outer(q), T.smooth(q), 0.030)
        for m, l in zip((1, -1), ends):
            pts = snap(g, [(0.030 * m, 1.208, 0.10), (0.036 * m, 1.160, 0.10), (0.041 * m, max(1.095, l + 0.036), 0.11), (0.041 * m, max(1.035, l + 0.018), 0.12), (0.038 * m, l, 0.125)]) + V(0, 0, 0.0035) + np.outer((0, 0.4, 1, 1, 0.8), (0, 0, lift)).astype(F32)
            d = np.minimum(d, tube(p, pts, (0.0054, 0.0054, 0.0054, 0.0054, 0.0074), 5, 0.04))
        return d
    main = Piece(f, "top", "cloth", 9300, ALL[0], (0.62, 1.76, 0.34), 0.0042, inside=hidden, parts=T.parts, weigh=weigh, tone=tone, mesh=surface)
    hm = Piece(hem, "top", "cloth", 900, (-0.20, 1.16, 0.0), (0.20, 1.62, 0.22), 0.0036, weigh=lambda p: weigh(p, only_trunk), tone=hem_tone)
    def cords(slot, tris, *ends): return Piece(lambda p: strings(p, *ends), slot, "cloth", tris, (-0.1, 0.92, 0.0), (0.1, 1.24, 0.25), 0.003, weigh=lambda p: weigh(p, only_trunk))
    main.outer = outer
    it = Item("top:hood", [main, hm, base.pieces[2], cords("top2|long", 340), base.pieces[4], base.pieces[5]], SLEEVES + ["skin:torso"] + HAIRS + ["hair/low", *hair.HAT_HIDES, *hair.HAT_OUT, "hat/" + hair.HAT_NAPE, "hat/collar"] + hair.hides("none"))          # every hair with its zones (hair.split), every hat with its own
    it.short = cords("top2", 220, (A(B, 1.062, 1.088), A(B, 1.052, 1.078)), A(B, 0.0, 0.0035)); return it          # the strings that stop over a print (prints.py)



def surf_z(fn, x, y):
    """how far in front the solid `fn` (a distance) reaches at (x, y): where the ray from z = 0 to the front leaves it"""
    zs = np.linspace(0.0, 0.36, 721, dtype=F32); q = np.stack([np.full(721, x, F32), np.full(721, y, F32), zs], 1); d = fn(q)
    i = int(np.argmax(d > 0)) if (d > 0).any() else 720
    return float(zs[i])


def poncho(B):
    """a cape over the shoulders and arms down to the hips: a neck hole, a bold hem band in the second colour; the arms come out of its sides; under it a
    long-sleeved shirt in the second colour (so nobody sees the bare body through it)"""
    y = [0.60, 0.66, 0.72, 0.80, 0.88, 0.96, 1.03, 1.08, 1.11, 1.14, 1.17]
    rx = [0.440, 0.430, 0.420, 0.405, 0.365, 0.320, 0.288, 0.262, 0.228, 0.172, 0.118]
    zf = [0.215, 0.212, 0.205, 0.197, 0.188, 0.178, 0.168, 0.158, 0.142, 0.120, 0.100]
    zb = [0.205, 0.203, 0.198, 0.192, 0.184, 0.172, 0.160, 0.150, 0.134, 0.112, 0.094]
    sk = A(B, 1.0, 0.94)
    L = Loft(y, [v * sk for v in rx], zf, zb, n=2.1, cz=-0.012)
    def hem(p):
        """low in front and behind, lifted over the arms: in front as high as the elbow, so that a bent forearm comes out under it (it was 0.14 all round, a hand's
        breadth below the elbow, where a bent arm tore it); behind as it was, a cape's cut (gear2.C_CUT) lies there"""
        x, k = np.abs(p[:, 0]), step(-0.07, 0.05, p[:, 2]); return 0.678 + mix(0.140, 0.215, np.maximum(k, step(0.26, 0.33, x))) * step(mix(0.15, 0.10, k), mix(0.36, 0.27, k), x)
    t0 = 0.0145
    def ripple(p):
        a = np.arctan2(p[:, 0], p[:, 2] + 0.012); return 0.0030 * np.cos(a * 9.0 + 0.4) * step(1.10, 0.90, p[:, 1])
    def f(p):
        yy = p[:, 1]; o = L(p, 0.0); i = L(p, -t0)
        d = smax(o, -i, 0.003)
        d = smax(d, hem(p) - yy, 0.006); d = smax(d, yy - 1.178, 0.008)
        # the neck hole: round, longer to the front (the cloth lies open there)
        q = p - V(0, 0, -0.026); z = q[:, 2]; e = (np.sqrt((q[:, 0] / 0.072) ** 2 + (z / np.where(z > 0, 0.098, 0.070)) ** 2) - 1.0) * 0.072
        d = smax(d, -np.maximum(e, 1.05 - yy), 0.006)
        slit = smax(smax(np.abs(p[:, 0]) - 0.020, 0.985 - yy, 0.004), 0.030 - p[:, 2], 0.004)      # a slit down the front from the neck hole: the shirt under it shows
        return smax(d, -slit, 0.004)
    def tone(p, n):
        v = V(0, 0.95, -0.012) - p; inward = np.einsum("ij,ij->i", n, v) / np.maximum(np.linalg.norm(v, axis=1), 1e-6)
        return (0.97 - 0.30 * step(0.05, 0.40, inward)).astype(F32)
    band = lambda p: p[:, 1] - hem(p)
    def weigh(p):
        """it hangs on the trunk and, over the sides, on the upper arms, with a wide soft change from one to the other, so a lifted arm takes its cloth along. The forearm
        and the arm's twist have no share: cloth near the forearm followed it, and a bent elbow (wave, cheer, stretch) turned it inside out (merge 2). Nor have the legs"""
        W = B.weights(p, None, True, only_trunk); I = B.rig.idx
        for sd, m in (("left", 1), ("right", -1)):
            _, h, a = three(step(0.085, 0.285, p[:, 0] * m)); W *= (1 - h - a)[:, None]; W[:, I[sd + "ShoulderHalf"]] += h; W[:, I[sd + "UpperArmSwing"]] += a
        return B.rig.top4(W)
    P = Piece(f, "top", "cloth", 3600, (-0.50, 0.64, -0.26), (0.50, 1.19, 0.26), 0.0042, weigh=weigh,
              paint=[(band, -1.0, 0.045, "top2")], tone=tone)
    P.outer = lambda p: L(p, 0.0)
    T = Top(B, 0.0115, 0.702, sc(B, 0.0560, 0.0500, 0.0375), 1.93, (1.164, nk(B, 0.0625), 0.40), flare=A(B, 0.010, 0.006), loose=A(B, 0.66, 0.38))
    T.body_folds(0.9); T.cap_folds(0.8); T.elbow_folds(1.0); T.wrist_folds(0.9)
    m = T.main(tris=3000); m.slot = "top2"
    return Item("top:poncho", [P, m, T.rib("top2", tris=620), T.band(0.022, "top2", 380, over=-0.0020, deep=0.003)],
                SLEEVES + ["skin:torso", "scarf/ends", "scarf/shoulders", "bag:satchel", "bag:satchel/under"])          # merge 2: it is pulled on over a scarf's ends, a cape's shoulders and a bag on the back (it stands 2 to 4 cm off what they lie on): the loop lies on its neck, the cape comes out under its hem, the bag is wholly under it


HEM = 0.300           # the trench coat's hem: just below the knee (the knee joint is at 0.385). A longer coat has to bend with the shin too, and tore in a run
LEGS = 0.312          # under such a coat no trouser leg is drawn above this: 12 mm over its hem, where its dark bottom closes it
CALF = 0.160          # wide trousers under such a coat: from here up their leg gets slimmer, down to
SLIM = {"bottom:cargo": 0.78, "bottom:overalls": 0.78}          # this share of its width at 0.25 (merge 3: 1 is as built; their calf came out through the coat in walk, run and cheer)


def split_legs(D, R):
    """every pair of trousers in the finished figure (D: what make.py wrote, with its sway) cut in two level parts: "bottom:jeans" keeps what is under LEGS, and
    "bottom:jeans/upper" is the rest; the same for the skin of the shins. Together they are what they were; a long coat hides "bottom/upper" and "skin/upper", so a
    lifted thigh has nothing to push through it, and in a wide step nothing cut off shows. What ends above LEGS (shorts, skirts) stays in one piece: such a coat hides it by name.
    A waistband, a belt, a pocket of trousers that are cut belongs to "/upper" as a whole (left behind, the jeans' back pockets came through the coat's seat in a sit on the floor).
    The long skirt is wider than any coat and is not cut: a long coat hides it by name, and only the legs it brings ("/legs") are cut like trousers.
    Wide trousers (SLIM) have the piece from CALF to LEGS twice, "/calf" as built and "/calf-slim" drawn in towards the leg's bone: a long coat hides the first, every other top the
    second (a part cannot ask to be shown, so whoever does not want it hides it; what hides all of a bottom by name must name both). R: the rig, for the places of the bones; the
    parts still stand as they were modelled, legs apart, so it is R.M and not R.rest"""
    subs = []; mine = lambda s: (s["item"].startswith("bottom:") and s["item"] != "bottom:longskirt" or s["item"] == "skin:shins") and ("/" not in s["item"] or s["item"].endswith("/legs")); high = lambda s: s["v"][:, 1].min() > LEGS - 0.03
    cut = {s["item"] for s in D["subs"] if mine(s) and not high(s)}
    for s in D["subs"]:
        y = s["v"][:, 1]
        if not mine(s) or high(s): subs.append(dict(s, item=s["item"] + "/upper") if mine(s) and s["item"] in cut else s); continue
        keys = [k for k in ("v", "n", "w", "ao", "open", "tone", "uv") if s.get(k) is not None]; A = [np.asarray(s[k], np.float64) for k in keys]; t = np.asarray(s["t"], np.int64)
        d = y.astype(np.float64) - LEGS; d[np.abs(d) < 1e-5] = 1e-5; up = d[t] > 0; n = up.sum(1); T_ = [[t[n == 0]], [t[n == 3]]]; x = t[(n == 1) | (n == 2)]; ux = up[(n == 1) | (n == 2)]
        one = np.where(ux.sum(1) == 1, ux.argmax(1), (~ux).argmax(1)); i = np.arange(len(x)); a, b, c = x[i, one], x[i, (one + 1) % 3], x[i, (one + 2) % 3]; alone = (ux[i, one]).astype(int)          # a: the corner that is alone on its side
        e = np.concatenate([np.stack([a, b], 1), np.stack([a, c], 1)]); e = np.sort(e, 1); eu, inv = np.unique(e, axis=0, return_inverse=True); inv = inv.ravel(); f = d[eu[:, 0]] / (d[eu[:, 0]] - d[eu[:, 1]]); n0 = len(y)
        A = [np.concatenate([q, q[eu[:, 0]] + (q[eu[:, 1]] - q[eu[:, 0]]) * (f[:, None] if q.ndim > 1 else f)]) for q in A]; ab, ac = n0 + inv[:len(x)], n0 + inv[len(x):]
        for side in (0, 1):
            m = alone == side; T_[side].append(np.stack([a, ab, ac], 1)[m]); m = ~m; T_[side] += [np.stack([ab, b, c], 1)[m], np.stack([ab, c, ac], 1)[m]]
        for name, ts in ((s["item"], T_[0]), (s["item"].split("/")[0] + "/upper", T_[1])):
            ts = np.concatenate(ts); used = np.unique(ts); m = np.full(len(A[0]), -1); m[used] = np.arange(len(used)); q = dict(s); q["item"] = name; q["t"] = m[ts].astype(np.int32)
            for k, z in zip(keys, A): q[k] = z[used].astype(np.float32)
            if len(ts): subs.append(q)
    from hair import slice_; at = lambda n: np.asarray(R.M[n], np.float64); left = np.array([n.startswith("left") for n in R.names]); right = np.array([n.startswith("right") for n in R.names]); D["subs"] = []
    for s in subs:
        if s["item"] not in SLIM: D["subs"].append(s); continue
        keys = [k for k in ("v", "n", "w", "ao", "open", "tone", "uv") if s.get(k) is not None]; A, t, _ = slice_([np.asarray(s[k], np.float64) for k in keys], np.asarray(s["t"], np.int64), lambda p: np.asarray(p, np.float64)[:, 1] - CALF); A = dict(zip(keys, A)); up = A["v"][t].mean(1)[:, 1] > CALF
        for name, m in ((s["item"], ~up), (s["item"] + "/calf", up), (s["item"] + "/calf-slim", up)):
            if not m.any(): continue
            k = np.unique(t[m]); to = np.zeros(len(A["v"]), np.int64); to[k] = np.arange(len(k)); q = dict(s, item=name, t=to[t[m]].astype(np.int32), **{a: x[k].astype(np.float32) for a, x in A.items()})
            if name.endswith("-slim"):
                v = q["v"].astype(np.float64); a, b = at("leftLowerLeg"), at("leftFoot"); c = a + (b - a) * ((a[1] - v[:, 1]) / (a[1] - b[1]))[:, None]; g = q["w"][:, left].sum(1) - q["w"][:, right].sum(1); c[:, 0] *= np.where(np.where(np.abs(g) > 0.02, g, v[:, 0]) > 0, 1, -1); c[:, 1] = v[:, 1]
                g = np.clip((v[:, 1] - CALF) / (0.25 - CALF), 0, 1); q["v"] = (c + (v - c) * (1 - (1 - SLIM[s["item"]]) * g * g * (3 - 2 * g))[:, None]).astype(np.float32)
            D["subs"].append(q)
    for n, h in D["items"].items():
        if n.startswith("top:"): h.append("bottom/calf" if n == "top:trench" else "bottom/calf-slim")
    for h in D["items"].values():
        if "skin:shins" in h and "skin:shins/upper" not in h: h.append("skin:shins/upper")          # what hid the shins still hides all of them

def zones(D):
    """two more parts that only some neighbours hide, taken out of finished pieces. "top:vest/tail": the shirt where it hangs out under the vest; over the
    overalls their roomy waist would come through it, so they hide it (the waist is under the vest then). "hat:ninja/collar": the mask where it falls round the back of the neck, a fold
    made for the stand collar of the ninja's own suit; the trench's collar is thicker, and the fold came through it: under such a collar the mask ends 3 mm under the collar's
    edge (which climbs from 1.216 at the side to 1.234 behind; measured on both bodies), at the sides, where the mask lies inside the collar's wall, 1 cm under it"""
    edge = lambda c: np.interp(np.abs(np.degrees(np.arctan2(c[:, 0], c[:, 2] + 0.034))), (103, 117, 131, 145, 159, 180), (1.203, 1.208, 1.216, 1.2205, 1.224, 1.2255), left=-1.0)
    pick = {("top:vest", "top2"): ("top:vest/tail", lambda c: (c[:, 1] < 0.776) & (np.abs(c[:, 0]) < 0.21)), ("hat:ninja/fit", "hat"): ("hat:ninja/collar", lambda c: c[:, 1] < edge(c))}
    from hair import slice_; subs = []
    for s in D["subs"]:
        name, f = pick.get((s["item"], s["slot"]), (None, None))
        if not name: subs.append(s); continue
        if s["item"] == "hat:ninja/fit":          # along the line itself: by whole triangles the edge was 4 mm up and down, and skin looked out in teeth between mask and collar
            keys = [a for a in ("v", "n", "w", "uv", "ao", "open", "tone") if s.get(a) is not None]; A, t, _ = slice_([np.asarray(s[a], np.float64) for a in keys], np.asarray(s["t"], np.int64), lambda p: edge(np.asarray(p, np.float64)) - np.asarray(p, np.float64)[:, 1])
            s = dict(s, t=t, **{a: x.astype(np.float32) for a, x in zip(keys, A)})
        on = f(s["v"][s["t"]].mean(1))
        for n, m in ((s["item"], ~on), (name, on)):
            k = np.unique(s["t"][m]); to = np.zeros(len(s["v"]), np.int64); to[k] = np.arange(len(k))
            if len(k): subs.append(dict(s, item=n, t=to[s["t"][m]].astype(np.int32), **{a: s[a][k] for a in ("v", "n", "w", "uv", "ao", "open", "tone") if s.get(a) is not None}))
    D["subs"] = subs

def trench(B):
    """a double-breasted coat to just below the knee, cut straight: wide notched lapels over a deep V in which the shirt shows (the second colour), a turned-down
    collar with points, two columns of three buttons, a belt of the coat's own cloth (a tone darker) with a frame buckle and a loose end, the left front closed
    over the right. The part under the belt is ONE closed shell (shell) that lies on the thighs like the short skirt; the overlap and the vent are lines in it, not
    layers, and its hem swings on six spring chains (sway.py). Buttons, buckle and the belt's stitching are brass, a colour of their own ("brass", post.py's
    USUAL), so they read on black as well as on sand. A skirt or shorts are not drawn under it, nor is a trouser leg above LEGS (split_legs)"""
    g = 0.0195; T = Top(B, g, 0.835, sc(B, 0.0630, 0.0585, 0.0430), 1.90, (1.164, 0.0680 * A(B, 1.0, 0.92), 0.40), flare=0.004, loose=A(B, 0.80, 0.55), puff=0.008, nape=1.22)
    sx = A(B, 1.0, 0.90); BY = 0.850; TL = T.L; BELT = 0.44                                 # tones are factors of the light, not of what the eye sees: 0.44 is one tone darker
    def cinch(p): return 0.0070 * bump(p[:, 1], BY, 0.055) * step(0.215, 0.185, np.abs(p[:, 0]))                  # the belt pulls the waist in a little
    sm0 = T.smooth; T.smooth = lambda p: sm0(p) + cinch(p)
    T.body_folds(1.1, waist=False); T.cap_folds(1.2); T.elbow_folds(1.25); T.wrist_folds(1.1)
    T.hem_line = lambda p: np.where(np.abs(p[:, 0]) < 0.19, T.hem, -9.0).astype(F32)           # the cut is for the trunk only: a sleeve goes on below it
    # ---- the part under the belt: sections of its own (half width, front, back), over every pair of trousers with 14 mm to spare, straight from above the knee
    tl = lambda c, yy: float(TL.tab[c, int(round((yy - TL.y0) * 1000))]); cz = -0.004
    ly = [0.20, 0.26, 0.34, 0.42, 0.50, 0.58, 0.66, 0.72, 0.78, 0.84, 0.90]
    lx = [0.230, 0.230, 0.229, 0.227, 0.223, 0.209, 0.193, 0.182, 0.166] + [tl(0, yy) + 0.0015 for yy in (0.84, 0.90)]
    lf = [0.134, 0.134, 0.133, 0.132, 0.131, 0.130, 0.129, 0.128, 0.127] + [tl(1, yy) + tl(5, yy) - cz + 0.0015 for yy in (0.84, 0.90)]
    lb = [0.146, 0.146, 0.146, 0.145, 0.145, 0.144, 0.143, 0.141, 0.124] + [tl(2, yy) - tl(5, yy) + cz + 0.0015 for yy in (0.84, 0.90)]
    L1 = Loft(ly, lx, lf, lb, n=2.5, cz=cz, nb=2.4)
    def wave(p): a = np.arctan2(p[:, 0], p[:, 2] + 0.01); return np.cos(a * 5 + 0.6) * 0.6 + np.cos(a * 8 + 2.0) * 0.4                    # a few long folds that open towards the hem
    def low(p): return L1(p, 0.0) - 0.0055 * wave(p) * step(0.74, 0.34, p[:, 1]) + cinch(p)
    def outer(p): return smax(smax(low(p), HEM + 0.004 * wave(p) - p[:, 1], 0.006), p[:, 1] - 0.872, 0.008)
    def weigh(p):
        """as the skirt down to the knee: the front lies on the nearer thigh, the back on the hips and (more and more towards the knee) on the thighs. Left and
        right cross over in the middle, in front and behind alike, so the cloth between the legs of a running figure is one fold from thigh to thigh"""
        if "lay" in made and len(p) == len(made["lay"]): p = made["lay"]                       # the inside goes with the cloth it is the inside of
        W = B.weights(p, None, False, (None, None, lambda q, sd: np.full(len(q), FAR, F32))); I = B.rig.idx; yy = p[:, 1]; r = np.hypot(p[:, 0], p[:, 2] + 0.01) + 1e-6; c = (p[:, 2] + 0.01) / r
        bk = mix(0.58, 0.86, step(0.62, 0.50, yy)); k = bk + (0.97 - bk) * np.interp(c, (-1, -0.6, 0.0, 0.55, 1.0), (0.0, 0.31, 0.975, 1.0, 1.0)); k = (step(0.800, 0.580, yy) * mix(k, 1.0, step(0.52, 0.47, yy))).astype(F32)
        w = np.interp(yy, (0.24, 0.40, 0.52, 0.66), (0.070, 0.070, 0.085, 0.10)).astype(F32); l = step(-1, 1, p[:, 0] / w); W *= (1 - k)[:, None]
        W[:, I["leftUpperLeg"]] += k * l; W[:, I["rightUpperLeg"]] += k * (1 - l); up_ = step(0.750, 0.840, yy)[:, None]; W = W * (1 - up_) + B.weights(p, None, False) * up_
        # round the knee and below it: first on the bone that follows half the knee's bend, then (in front more than behind) on the shin. Never more than four
        # bones at a point (a fifth would be cut off, and the cloth torn): the hips have let go above (0.47), the thighs by the knee (0.385)
        f_ = np.interp(c, (-1, -0.4, 0.3, 0.75, 1.0), (0.35, 0.45, 0.70, 1.0, 1.0)).astype(F32); k1 = step(0.455, 0.385, yy); W *= (1 - k1)[:, None]; k2 = step(0.385, 0.290, yy) * f_
        W[:, I["leftKneeHalf"]] += k1 * (1 - k2) * l; W[:, I["rightKneeHalf"]] += k1 * (1 - k2) * (1 - l); W[:, I["leftLowerLeg"]] += k1 * k2 * l; W[:, I["rightLowerLeg"]] += k1 * k2 * (1 - l)
        return B.rig.top4(W)
    made = {}; LX = -0.083 * sx                                                                 # the edge of the left front: a straight line just outside the right buttons
    def shell():
        """the part under the belt as ONE closed regular surface (rings round the body, columns down it): nothing overlaps, so nothing can part. The left
        front's edge and the vent behind are a step of 3 mm in the cloth with a dark line under it. The hem is 9 mm thick, and a dark lid across it closes
        the coat from below: nobody looks into an empty drum, whatever is worn under it. The rings lie close round the knee, the columns close where
        left and right cross over"""
        side = np.array([4.0, 8.5, 13.5, 19.0, 25.0, 31.0, 38.0, 46.0, 55.0, 65.0, 77.0, 90.0, 103.0, 115.0, 125.0, 134.0, 142.0, 149.0, 155.0, 161.0, 166.0, 171.0, 175.5])
        el = 360 + np.degrees(np.arctan2(LX, 0.139)); az = np.concatenate([[0.0], side, [179.6, 181.4], 360 - side[::-1]]); az = az[np.abs(az - el) > 2.5]; az = np.sort(np.concatenate([az, [el, el - 1.3]])); n = len(az)
        i0, i1 = int(np.argmin(np.abs(az - el))), int(np.argmin(np.abs(az - 179.6))); sink, dark = np.zeros(n), np.ones(n)
        for i, q, t_ in ((i0 - 1, 0.0032, 0.42), (i0 - 2, 0.0020, 0.86), (i1 + 1, 0.0032, 0.42), (i1 + 2, 0.0020, 0.86)): sink[i], dark[i] = q, t_
        ys = [HEM, HEM + 0.022] + list(np.arange(HEM + 0.046, 0.455, 0.0195)) + [0.468, 0.497, 0.530, 0.566, 0.605, 0.648, 0.692, 0.738, 0.785, 0.820, 0.846]; NI = int(np.argmin(np.abs(np.array(ys) - (LEGS - 0.010)))); INS = list(range(NI + 1))
        def ray(a, yy, r): return np.stack([r * np.sin(a), np.broadcast_to(yy, a.shape), r * np.cos(a) - 0.01], 1).astype(F32)
        def ring(yy, off):
            a = np.radians(az).copy(); vent = 1.0 - step(0.560, 0.600, yy)
            for turn in range(3):
                lo_, hi_ = np.full(n, 0.03), np.full(n, 0.42); of = off + sink * np.where(np.arange(n) > n * 0.7, 1.0, vent)
                for _ in range(22): r = (lo_ + hi_) / 2; d = low(ray(a, yy, r)) + of; hi_ = np.where(d > 0, r, hi_); lo_ = np.where(d > 0, lo_, r)
                q = ray(a, yy, (lo_ + hi_) / 2); a[[i0, i0 - 1, i0 - 2]] = np.arctan2(LX - np.array([0.0, 0.0030, 0.0130]), q[[i0, i0 - 1, i0 - 2], 2] + 0.01) + 2 * np.pi      # the edge is straight: always at the same x
            return q
        def grad(p): e = 0.002; g = np.stack([low(p + V(*d)) - low(p - V(*d)) for d in ((e, 0, 0), (0, e, 0), (0, 0, e))], 1); return (g / np.maximum(np.linalg.norm(g, axis=1), 1e-9)[:, None]).astype(F32)
        vs, ns, ts, tn = [], [], [], []; n0 = 0
        def strip(rings, tone):
            nonlocal n0
            m = len(rings); vs.append(np.concatenate([r[0] for r in rings])); ns.append(np.concatenate([r[1] for r in rings])); tn.append(np.concatenate([np.broadcast_to(t_, n) for t_ in tone]).astype(F32))
            for i in range(m - 1): j = np.arange(n); a_ = n0 + i * n + j; b_ = n0 + i * n + (j + 1) % n; ts.append(np.concatenate([np.stack([a_, b_, a_ + n], 1), np.stack([b_, b_ + n, a_ + n], 1)]))
            n0 += m * n
        # the top ring lies 8 mm deeper, behind the belt, so the cloth never shows through it
        O = [ring(yy, 0.008 * (yy > 0.83)) for yy in ys]; vl = lambda yy: np.where(np.arange(n) > n * 0.7, dark, 1 + (dark - 1) * (1.0 - step(0.560, 0.600, yy)))
        strip([(p, grad(p)) for p in O], [vl(yy) * np.clip(0.90 + 0.10 * wave(p) * step(0.74, 0.34, p[:, 1]), 0.5, 1.0) for p, yy in zip(O, ys)])
        I_ = [ring(ys[i], 0.0090) for i in INS]; strip([(p, -grad(p)) for p in I_], [0.36] * len(I_)); dn = np.tile(V(0, -1, 0), (n, 1)); strip([(O[0], dn), (I_[0], dn)], [0.62, 0.50]); lay = O + [O[i] for i in INS] + [O[0], O[0], O[NI]];
        # the lid: strips from the front to the back at the same x, not a fan to the middle: both ends lie on the same leg, so it never comes through the fold between the legs
        lx_ = I_[-1][:, 0]; fr = np.nonzero(np.cos(np.radians(az)) >= 0)[0]; bk_ = np.nonzero(np.cos(np.radians(az)) < 0)[0]; fr, bk_ = fr[np.argsort(lx_[fr])], bk_[np.argsort(lx_[bk_])]; vs.append(I_[-1]); ns.append(dn); tn.append(np.full(n, 0.36, F32)); i = j = 0; lid = []
        while i < len(fr) - 1 or j < len(bk_) - 1:
            if j == len(bk_) - 1 or (i < len(fr) - 1 and lx_[fr[i + 1]] <= lx_[bk_[j + 1]]): lid.append((fr[i], fr[i + 1], bk_[j])); i += 1
            else: lid.append((fr[i], bk_[j + 1], bk_[j])); j += 1
        ts.append(np.array(lid) + n0)
        v, n_, t = np.concatenate(vs), np.concatenate(ns), np.concatenate(ts); fn_ = np.cross(v[t[:, 1]] - v[t[:, 0]], v[t[:, 2]] - v[t[:, 0]]); bad = np.einsum("ij,ij->i", fn_, n_[t].sum(1)) < 0
        t[bad] = t[bad][:, ::-1]; ok = np.linalg.norm(fn_, axis=1) > 1e-12; made["v"], made["lay"], made["tone"], made["n"], made["rings"] = v, np.concatenate(lay), np.concatenate(tn), n, len(ys); return v, n_, t[ok].astype(np.int32)
    def cs(p): return np.minimum(np.maximum(T.raw(p), 0.836 - p[:, 1]), outer(p))                    # the coat's surface, both parts: what lies on it is measured from here
    def on(p, h, lo, hi): return np.maximum(h - hi, lo - h)                                         # a layer on a surface: from `lo` to `hi` over it
    # ---- the V of the fronts, seen from the front: from the sides of the neck down to a point over the belt
    VT, VQ = (0.048 * sx, 1.168), (0.0, 0.893)
    def ev(p): yy = p[:, 1]; return (np.abs(p[:, 0]) - VT[0] * (yy - VQ[1]) / (VT[1] - VQ[1])) * 0.985             # outside the V: > 0
    shirt = (lambda p: np.where(p[:, 2] > 0.0, ev(p) - 0.005, -9.0), -4.0, 0.0, "top2")          # (cut down the middle first: there the V has a corner)
    PK, QL = (0.116 * sx, 1.090), (0.004 * sx, 0.884); m1 = (PK[1] - VT[1]) / (PK[0] - VT[0]); GP = (VT[0] + 0.52 * (PK[0] - VT[0]), VT[1] + 0.52 * (PK[1] - VT[1])); m2 = -0.19
    def lapel(p):
        """the front turned back: its fold is the V's edge, its upper edge runs out to a peak, its outer edge back down to the belt"""
        q = mirror(p); x, yy = q[:, 0], q[:, 1]; ax_, ay_ = PK[0] - QL[0], PK[1] - QL[1]
        e = smax(smax(-ev(p) - 0.0015, (yy - (VT[1] + m1 * (x - VT[0]))) / np.sqrt(1 + m1 * m1), 0.004), ((x - QL[0]) * ay_ - (yy - QL[1]) * ax_) / np.hypot(ax_, ay_), 0.004)
        return smax(smax(on(p, T.raw(p), -0.0030, 0.0100), e, 0.004), 0.02 - p[:, 2], 0.003)
    def collar(p):
        """a leaf that lies on the shoulders round the neck, wider towards its points in front (a notch between each point and the lapel's peak), and a low
        stand behind the neck out of which it turns"""
        o, h = T.hole(p); q = mirror(p); x, yy, z = q[:, 0], q[:, 1], p[:, 2]; a = np.degrees(np.arctan2(x, z + 0.034))
        W = 0.048 + 0.034 * np.exp(-((a - 52.0) / 24.0) ** 2) + 0.010 * step(110, 165, a)
        fr = np.maximum(np.maximum((VT[1] + m1 * (x - VT[0]) - yy) / np.sqrt(1 + m1 * m1), (GP[1] + m2 * (x - GP[0]) - yy) / np.sqrt(1 + m2 * m2)), -ev(p) - 0.0015); fr = np.where(z > 0.0, fr, -1.0)
        leaf = smax(smax(on(p, T.raw(p), -0.0030, 0.0120), o - W, 0.005), -(o + 0.0030), 0.003); leaf = smax(leaf, -(h + 0.046), 0.005)          # not down the back, which is steep: 5 cm under the neck at most
        st = smax(smax(np.abs(o - 0.0040) - 0.0075, h - 0.004 - 0.032 * step(0.030, -0.050, z), 0.006), -(h + 0.020), 0.004)
        return smax(smin(leaf, st, 0.010), fr, 0.004)
    # ---- belt, buckle, loose end
    def belt():
        """the belt and its loose end (out of the buckle to the side, then hanging) as clean bands with a stitched line along each edge: (the cloth, the
        stitching), each (points, normals, triangles). All of it is cut out of one row of rings, so the two meet exactly"""
        out = ([], []); count = [0, 0]
        def band(P_, N_, close):
            """P_: rows of points along the band x points across it; the strips between the 3rd and 4th and the 5th and 6th are the stitching"""
            m, k = P_.shape[:2]; i = np.arange(m if close else m - 1)
            for s_ in range(k - 1):
                w = int(s_ in (2, 4)); a, b = P_[:, s_], P_[:, s_ + 1]; n0 = count[w]; count[w] += 2 * m
                q = i + n0; q1 = (i + 1) % m + n0; t = np.concatenate([np.stack([q, q1, q1 + m], 1), np.stack([q, q1 + m, q + m], 1)]); v = np.concatenate([a, b]); n = np.concatenate([N_[:, s_], N_[:, s_ + 1]])
                f_ = np.cross(v[t[:, 1] - n0] - v[t[:, 0] - n0], v[t[:, 2] - n0] - v[t[:, 0] - n0]); bad = np.einsum("ij,ij->i", f_, n[t - n0].sum(1)) < 0; t[bad] = t[bad][:, ::-1]; out[w].append((v, n, t))
        across = [(-0.0150, -0.0080, -0.9), (-0.0165, -0.0008, -0.6), (-0.0136, 0.0, -0.1), (-0.0108, 0.0, 0.0), (0.0108, 0.0, 0.0), (0.0136, 0.0, 0.1), (0.0165, -0.0008, 0.6), (0.0150, -0.0080, 0.9)]
        a = np.radians(np.arange(0, 360, 10.0)); R_ = []; N_ = []
        for dy, off, lean in across:
            ray = lambda r: np.stack([r * np.sin(a), np.full(len(a), BY + dy), r * np.cos(a) - 0.01], 1).astype(F32); lo_, hi_ = np.full(len(a), 0.03), np.full(len(a), 0.42)
            for _ in range(22): r = (lo_ + hi_) / 2; d = TL(ray(r), 0.0030 + off); hi_ = np.where(d > 0, r, hi_); lo_ = np.where(d > 0, lo_, r)
            p = ray(r); e = 0.002; g = np.stack([TL(p + V(*d), 0.003) - TL(p - V(*d), 0.003) for d in ((e, 0, 0), (0, 0, e))], 1); g /= np.linalg.norm(g, axis=1)[:, None]; R_.append(p); n = np.stack([g[:, 0] * (1 - abs(lean)), np.full(len(a), lean), g[:, 1] * (1 - abs(lean))], 1); N_.append(n / np.linalg.norm(n, axis=1)[:, None])
        band(np.stack(R_, 1), np.stack(N_, 1), True)
        C_ = np.array([(0.016, BY), (0.036, BY), (0.058, BY - 0.001), (0.084, BY - 0.004), (0.089, BY - 0.026), (0.0945, BY - 0.050), (0.0995, BY - 0.072), (0.1015, BY - 0.081)]) * (sx, 1) + ((1 - sx) * 0.016, 0); wide = np.array([1, 1, 1, 1, 1, 1, 0.94, 0.45]) * 0.82
        d = np.diff(C_, axis=0); d /= np.linalg.norm(d, axis=1)[:, None]; nn = np.stack([-d[:, 1], d[:, 0]], 1); m = np.concatenate([nn[:1], nn[:-1] + nn[1:], nn[-1:]]); m /= np.linalg.norm(m, axis=1)[:, None]; m *= (1 / np.maximum(np.einsum("ij,ij->i", m, np.concatenate([nn[:1], nn])), 0.5))[:, None]
        P_ = np.zeros((len(C_), len(across), 3), F32); N_ = np.zeros_like(P_)
        for k, (dy, off, lean) in enumerate(across):
            for i in range(len(C_)):
                x, y = C_[i] + m[i] * dy * wide[i]; P_[i, k] = (x, y, surf_z(cs, x, y) + 0.0088 + off * 1.1)
                g = cs(np.array([(x + 0.003, y, P_[i, k, 2]), (x - 0.003, y, P_[i, k, 2]), (x, y, P_[i, k, 2] + 0.003), (x, y, P_[i, k, 2] - 0.003)], F32)); g = np.array([g[0] - g[1], 0, g[2] - g[3]]); g /= np.linalg.norm(g); q = g * (1 - abs(lean)) + np.array([m[i, 0], m[i, 1], 0]) * lean; N_[i, k] = q / np.linalg.norm(q)
        P_[-1, :, 2] -= 0.002; band(P_, N_, False)
        def one(L_): b = np.cumsum([0] + [len(v) for v, _, _ in L_]); return np.concatenate([v for v, _, _ in L_]).astype(F32), np.concatenate([n for _, n, _ in L_]).astype(F32), np.concatenate([t for _, _, t in L_]).astype(np.int32)
        return one(out[0]), one(out[1])
    def studs():
        """the buckle (a frame with a pin, the belt runs through it) and the buttons, two columns of three, one row of them under the belt: turned by hand, each a
        light face in a dark ring, so it stands out from light cloth by the ring and from dark cloth by the face. The belt's stitching too"""
        v, n, t = belt()[1]; vs, ns, ts, tn = [v], [n], [t], [np.full(len(v), 0.62)]
        def put(c, ax, prof, shape):
            """rings of `shape` (points round, a scale each way) on the axes ax round c. prof: (width, height, how far the normal leans out, tone) from outside in, None: a hard edge"""
            for a, b in zip(prof[:-1], prof[1:]):
                if a is None or b is None: continue
                k = len(shape(a[0])); n0 = sum(map(len, vs)); j = np.arange(k)
                for q in (a, b):
                    o = shape(q[0]); d = np.stack([np.cos(2 * np.pi * (j + 0.5 * (k == 8)) / k), np.sin(2 * np.pi * (j + 0.5 * (k == 8)) / k)], 1) * q[2]
                    vs.append(c + o[:, :1] * ax[0] + o[:, 1:] * ax[1] + q[1] * ax[2]); m = d[:, :1] * ax[0] + d[:, 1:] * ax[1] + (1 - abs(q[2])) * ax[2]; ns.append(m / np.linalg.norm(m, axis=1)[:, None]); tn.append(np.full(k, q[3]))
                a_, b_ = n0 + j, n0 + (j + 1) % k; ts.append(np.concatenate([np.stack([a_, b_, b_ + k], 1), np.stack([a_, b_ + k, a_ + k], 1)][:2 if b[0] else 1]))
        def disc(r, k=12): a = 2 * np.pi * np.arange(k) / k; return np.stack([r * np.cos(a), r * np.sin(a)], 1)
        def frame(r): w, h, c = 0.0230 - r, 0.0260 - r, 0.0050 - 0.3 * r; return np.array([(w, h - c), (w - c, h), (c - w, h), (-w, h - c), (-w, c - h), (c - w, -h), (w - c, -h), (w, c - h)])
        for m in (1, -1):
            for yb, xb in ((0.947, 0.060), (0.901, 0.060), (0.797, 0.063)):
                x = xb * sx * m; c = V(x, yb, surf_z(cs, x, yb)); e = 0.004; q = np.stack([c + V(*d) for d in ((e, 0, 0), (-e, 0, 0), (0, e, 0), (0, -e, 0), (0, 0, e), (0, 0, -e))]).astype(F32); d = cs(q)
                z = np.array([d[0] - d[1], d[2] - d[3], d[4] - d[5]]); z /= np.linalg.norm(z); u = np.cross((0, 1, 0), z); u /= np.linalg.norm(u)
                put(c, (u, np.cross(z, u), z), [(0.0132, -0.0040, 0.95, 0.10), (0.0132, 0.0034, 0.60, 0.14), None, (0.0132, 0.0034, 0.45, 0.14), (0.0086, 0.0046, 0.0, 0.10), None, (0.0086, 0.0046, 0.35, 0.92), (0.0, 0.0062, 0.0, 1.0)], disc)
        c = V(0, BY, surf_z(lambda q: TL(q, 0.0030), 0.0, BY) + 0.0010); ax = (V(1, 0, 0), V(0, 1, 0), V(0, 0, 1))
        put(c, ax, [(0.0, -0.0050, 0.95, 0.10), (0.0, 0.0050, 0.60, 0.14), None, (0.0, 0.0050, 0.40, 0.14), (0.0022, 0.0062, 0.20, 0.14), None, (0.0022, 0.0062, 0.25, 0.95), (0.0085, 0.0062, -0.25, 0.85), None, (0.0085, 0.0062, -0.60, 0.16), (0.0100, -0.0020, -0.95, 0.10)], frame)
        n0 = sum(map(len, vs)); vs.append(c + np.array([(-0.0150, -0.0022, 0.0066), (0.0135, -0.0022, 0.0050), (0.0135, 0.0022, 0.0050), (-0.0150, 0.0022, 0.0066)])); ns.append(np.array([(0, -0.5, 1.0), (0, -0.5, 1.0), (0, 0.5, 1.0), (0, 0.5, 1.0)]) / 1.118); tn.append(np.full(4, 0.80)); ts.append(np.array([(0, 1, 2), (0, 2, 3)]) + n0)
        made["studs"] = np.concatenate(tn).astype(F32); return np.concatenate(vs).astype(F32), np.concatenate(ns).astype(F32), np.concatenate(ts).astype(np.int32)
    flat = lambda k: (lambda p, n: np.full(len(p), k, F32))
    main = T.main(tris=3900, paint=[(lambda p: p[:, 0], 0.0, 9.0, "top"), shirt], tone=T.tone(0))
    def lo_tone(p, n): return made["tone"] if made["tone"].shape[0] == len(p) else np.full(len(p), 0.9, F32)
    lw = Piece(outer, "top", "cloth", 3000, (-0.36, 0.20, -0.34), (0.36, 0.89, 0.34), 0.0042, weigh=weigh, foot=False, tone=lo_tone, mesh=shell, open=lambda p, n: np.where(np.arange(len(p)) < made["n"] * made["rings"], 1.0, 0.0)); lw.outer = outer          # no edge light on the underside
    bd = T.band(0.030, "top", 520, over=-0.0040, deep=0.004); bd.tone = flat(BELT)                                   # cuff straps: of the belt's cloth
    PS = [main, lw,
                               Piece(None, "top", "cloth", 0, None, None, parts=only_trunk, tone=flat(BELT), mesh=lambda: belt()[0]),
                               Piece(None, "brass", "cloth", 0, None, None, parts=only_trunk, tone=lambda p, n: made["studs"], mesh=studs),
                               Piece(lapel, "top", "cloth", 700, (-0.2, 0.86, 0.0), (0.2, 1.19, 0.25), 0.0030, parts=only_trunk, tone=flat(0.76)),
                               Piece(collar, "top", "cloth", 780, (-0.2, 1.06, -0.2), (0.2, 1.30, 0.2), 0.0030, parts=only_trunk, tone=flat(0.80)),
                               bd]
    for q in PS: q.frac = 0.02                                                                 # no loose specks
    return Item("top:trench", PS, SLEEVES + ["skin:torso", "skin:hips", "skin:upperthighs", "skin:thighs", "skin/upper", "bottom:skirt", "bottom:shorts", "bottom:longskirt", "bottom/upper", "hat/collar"])

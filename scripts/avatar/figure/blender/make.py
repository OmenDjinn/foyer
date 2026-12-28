# Shapes -> meshes -> baked shade, in Blender's Python (for Decimate and the ray test). Writes one pickle of plain arrays; post.py makes the GLB.
# run.sh make.py -- <out.pkl> [build=a] [items=hair:crop,top:tee,...] [default=...] [rays=72] [mannequin=1] [fresh=1]
import sys, os, time, pickle, hashlib
HERE = os.path.dirname(os.path.abspath(__file__)); sys.path.insert(0, HERE); sys.dont_write_bytecode = True
import numpy as np
import bpy
from mathutils import Vector
from mathutils.bvhtree import BVHTree
from sdf import *
from geo import *
from body import *
import face, wear, tops, bottoms, shoes, hair, extra, tops2, gear, hat, tops3, props, gear2, tops4, bottoms2, shoes2, hat2, prints, tops5, outfits
from wear import A
T0 = time.time()
argv = sys.argv[sys.argv.index("--") + 1:]
OUT = argv[0]; OPT = dict(a.split("=", 1) for a in argv[1:])
B = Body(OPT.get("build", "a")); R = B.rig
bpy.ops.wm.read_factory_settings(use_empty=True)
CACHE = os.path.join(HERE, "cache"); os.makedirs(CACHE, exist_ok=True)

class Sub:
    """one finished piece in the modelled pose: points, normals, triangles, weights; slot = whose colour, kind = what it is made of"""
    def __init__(s, item, slot, kind, v, n, t, w, uv=None, tex=None, mat=None, tone=None, rgb=None):
        s.item, s.slot, s.kind, s.v, s.n, s.t, s.w, s.uv, s.tex, s.rgb = item, slot, kind, v, n, t, w, uv, tex, rgb
        s.mat = mat or "%s.%s" % (slot, kind); s.ao = np.ones(len(v), F32); s.open = np.ones(len(v), F32); s.tone = tone if tone is not None else np.ones(len(v), F32); s.inner = False

def key(*mods):
    h = hashlib.sha1()
    for m in ("sdf.py", "rig.py", "body.py", "geo.py", "../fast/src/lib.rs") + mods: h.update(open(os.path.join(HERE, m), "rb").read())
    return h.hexdigest()[:16]
def cached(name, mods, fn):
    """the pieces of an item, from the cache when none of the files they are made of has changed"""
    f = os.path.join(CACHE, "%s-%s.pkl" % (B.name, name.replace(":", "_"))); k = key(*mods)
    if os.path.exists(f) and "fresh" not in OPT:
        x = pickle.load(open(f, "rb"))
        if x[0] == k: return x[1]
    t = time.time(); r = fn(); pickle.dump((k, r), open(f, "wb")); print("MADE %s %.1f s, %d triangles" % (name, time.time() - t, sum(len(s.t) for s in (r[0] if isinstance(r, tuple) else r)))); return r

def relax(subs):
    """averages the weights with the neighbours' in the armpits, on top of the shoulders and at the crotch, where arm and trunk (left leg and right leg) lie close together: no torn spikes when they part"""
    subs = [s for s in subs if s.kind in ("cloth", "skin") and s.uv is None and len(s.v)]
    if not subs: return
    v = np.concatenate([s.v for s in subs]); w = np.concatenate([s.w for s in subs]); t, b = [], 0
    for s in subs: t.append(s.t + b); b += len(s.v)
    t = np.concatenate(t); _, idx = np.unique(np.round(v, 5), axis=0, return_inverse=True); idx = idx.ravel(); m = idx.max() + 1; cnt = np.bincount(idx, minlength=m)
    q = np.stack([np.bincount(idx, v[:, k], m) / cnt for k in range(3)], 1).astype(F32); x = np.stack([np.bincount(idx, w[:, k], m) / cnt for k in range(w.shape[1])], 1)
    low = step(0.095, 0.030, np.sqrt(q[:, 0] ** 2 + (q[:, 1] - 0.645) ** 2)); top = np.zeros(m, F32); ring = np.zeros(m, F32)
    for sd, sg in SIDES:
        S, E, H = B.arm_line(sd); L = np.linalg.norm(E - S); u = (E - S) / L; up = unit(V(sg, 0, 0) - u * (V(sg, 0, 0) @ u)); a = S + u * 0.03 - up * 0.050; end = step(0.56, 0.42, (q - S) @ u / L)          # not where a sleeve ends: its band follows the arm alone
        low = np.maximum(low, end * step(0.085, 0.035, cone(q, a, a + u * 0.13, 0.0, 0.0)))
        top = np.maximum(top, end * step(0.066, 0.092, np.abs(q[:, 0])) * step(0.085, 0.045, cone(q, V(sg * 0.062, B.b["sh_y"] + 0.050, -0.020), S + up * 0.045 + u * 0.020, 0.0, 0.0)))
        ring = np.maximum(ring, end * step(0.125, 0.060, norm(q - (S + u * 0.020 - up * 0.020))))                                                # all round the joint, front and back of the armpit too
    e = idx[np.concatenate([t[:, [0, 1]], t[:, [1, 2]], t[:, [2, 0]]])]; e = np.unique(np.sort(e, 1), axis=0); e = e[e[:, 0] != e[:, 1]]; deg = np.maximum(np.bincount(e[:, 0], minlength=m) + np.bincount(e[:, 1], minlength=m), 1)
    for k, n in ((ring, 14), (low, 6), (top, 16)):
        for _ in range(n):
            y = np.stack([(np.bincount(e[:, 0], x[e[:, 1], c], m) + np.bincount(e[:, 1], x[e[:, 0], c], m)) / deg for c in range(x.shape[1])], 1); x = x + (y - x) * (0.6 * k)[:, None]
    k = np.maximum(np.maximum(low, top), ring); x = R.top4(x.astype(F32)); x = x[idx]; b = 0
    for s in subs: on = k[idx[b:b + len(s.v)]] > 0; s.w = np.where(on[:, None], x[b:b + len(s.v)], s.w).astype(F32); b += len(s.v)

def skin():
    S = []
    v, n, t = build(B.head_neck, (-0.22, 1.02, -0.22), (0.22, 1.74, 0.24), 0.0040, 5200)
    m = (np.abs(v[:, 0]) > A(B, 0.077, 0.072)) & (v[:, 1] < 1.150); used, t = compact(v, t[~m[t].any(1)]); v, n = v[used], n[used]          # under every top: nothing that could push through when the shoulders rise
    S.append(Sub("skin:head", "skin", "skin", v, n, t, B.weights(v, skull=True)))
    # how much of the bright edges' light reaches a place: little inside the face (nose, mouth, eyes), all of it at the cheeks' edge
    x, y, z = np.abs(v[:, 0]), v[:, 1] - DY, v[:, 2]; S[0].open = (1 - (0.94 - 0.40 * step(1.47, 1.54, y)) * step(0.128, 0.080, x) * step(0.030, 0.085, z) * step(1.205, 1.235, y) * step(1.640, 1.560, y)).astype(F32)
    f = lambda p: np.minimum(B.arm_hand(p, "left"), B.arm_hand(p, "right"))
    v, n, t = build(f, (-0.56, 0.42, -0.16), (0.56, 1.22, 0.22), 0.0026, 6400)
    # the body's zones, cut exactly, so that no saw teeth show where a sleeve ends
    side = lambda p, g: np.where(p[:, 0] > 0, g(p, "left"), g(p, "right"))
    def e1(p, sd): S_, E, H = B.arm_line(sd); return (p - S_) @ unit(E - S_) - 0.42 * np.linalg.norm(E - S_)
    def e4(p, sd): S_, E, H = B.arm_line(sd); return (p - S_) @ unit(E - S_) - 0.72 * np.linalg.norm(E - S_)
    def e2(p, sd): S_, E, H = B.arm_line(sd); return (p - E) @ unit(H - S_)
    def e3(p, sd): S_, E, H = B.arm_line(sd); return (p - H) @ unit(H - E) + 0.026
    for e in (e1, e4, e2, e3): v, n, t = cut(v, n, t, side(v, e), 0.0)
    c = v[t].mean(1); zone = np.zeros(len(t), int)
    zone[side(c, e4) > 0] = 4; zone[side(c, e1) < 0] = 3; zone[side(c, e2) > 0] = 1; zone[side(c, e3) > 0] = 2
    w = B.weights(v)
    for k, name in enumerate(("skin:upperarms", "skin:forearms", "skin:hands", "skin:shoulders", "skin:elbows")):
        used, tt = compact(v, t[zone == k]); S.append(Sub(name, "skin", "skin", v[used], n[used], tt, w[used]))
    f = lambda p: smin(np.minimum(B.leg(p, "left"), B.leg(p, "right")), B.trunk(p, 0.0, 0.655, 0.80), 0.026)
    v, n, t = build(f, (-0.30, 0.05, -0.2), (0.30, 0.84, 0.2), 0.0045, 3600)
    for y in (0.60, 0.50, 0.40, 0.259, 0.161, 0.1010): v, n, t = cut(v, n, t, v[:, 1], y)               # the last three: 9 mm under the upper edges of the socks (shoes.py: boots 0.268, sneakers 0.170, loafers 0.110). The boots' was still 0.205, from when their sock ended at 0.214: the skin of the calf came through the sock
    c = v[t].mean(1)[:, 1]; w = B.weights(v)
    for name, m in (("skin:hips", c > 0.60), ("skin:upperthighs", (c > 0.50) & (c <= 0.60)), ("skin:thighs", (c > 0.40) & (c <= 0.50)), ("skin:shins", (c <= 0.40) & (c > 0.259)), ("skin:calves", (c <= 0.259) & (c > 0.161)), ("skin:ankles", (c <= 0.161) & (c > 0.1010)), ("skin:heels", c <= 0.1010)):
        used, tt = compact(v, t[m]); S.append(Sub(name, "skin", "skin", v[used], n[used], tt, w[used]))
    relax(S[1:]); return S
def mannequin():
    """the trunk and simple feet, only to look at the body without clothes (never shipped)"""
    f = lambda p: smax(smax(B.skin(p), p[:, 1] - 1.19, 0.004), 0.70 - p[:, 1], 0.004)
    def feet(p):
        d = np.full(len(p), FAR, F32)
        for sd, m in SIDES:
            H, F = R.M[sd + "Foot"], R.R[sd + "Foot"]; q = (p - V(H[0], 0, H[2])) @ F
            e = smin(ell(q, (0.004 * m, 0.030, 0.095), (0.046, 0.036, 0.085)), ell(q, (0, 0.045, 0.0), (0.040, 0.050, 0.058)), 0.04); d = np.minimum(d, smax(e, -q[:, 1], 0.01))
        return d
    S = []
    for g, lo, hi, n_ in ((f, (-0.3, 0.68, -0.2), (0.3, 1.22, 0.22), 5000), (feet, (-0.3, -0.01, -0.15), (0.3, 0.15, 0.25), 1600)):
        v, n, t = build(g, lo, hi, 0.005, n_); S.append(Sub("skin:torso" if g is f else "skin:feet", "skin", "skin", v, n, t, B.weights(v)))
    return S

def faces(head):
    """the drawn pieces of the face: the head's own triangles, cut along the picture's border and lifted a little"""
    S = []; c = head.v[head.t]
    fn = np.cross(c[:, 1] - c[:, 0], c[:, 2] - c[:, 0]); fn /= np.maximum(norm(fn), 1e-12)[:, None]
    front = (fn[:, 2] > 0.15) & (c[:, :, 2].min(1) > 0.02); onhead = (np.abs(B.head(head.v, False)) < 0.0025)[head.t].all(1)
    def add(item, name, cell, slot, layer, fu, on, rgb=None):
        r = clip_uv(head.v, head.n, head.t, fu, on)
        if r is None: return
        p, n, t, uv = r; uv = np.stack([uv[:, 0], 1 - uv[:, 1]], 1); S.append(Sub(item, slot, "face", p + n * (0.0005 + 0.00022 * layer), n, t, B.weights(p, skull=True), uv, cell, "face." + name, None, rgb))
    def flat(cx, cy, hw, hh, m): return lambda p: np.stack([(p[:, 0] - cx) * m / (2 * hw) + 0.5, (p[:, 1] - cy) / (2 * hh) + 0.5], 1)
    xs = lambda p: np.arctan2(p[:, 0], p[:, 2] + 0.02) * 0.135
    for k in face.MARKS[:-1]:
        x0, x1, y0, y1 = {"stubble": (-.212, .212, -.12, .15), "beard": (-.212, .212, -.12, .15), "goatee": (-.06, .06, -.12, .04), "moustache": (-.06, .06, -.005, .035), "lines": (-.13, .13, .01, .14), "wrinkles": (-.13, .13, -.08, .25), "freckles": (-.12, .12, .02, .14)}[k]
        y = head.v[:, 1] - MOUTH_Y; x = xs(head.v); box_ = ((x > x0 - .02) & (x < x1 + .02) & (y > y0 - .02) & (y < y1 + .02))[head.t].all(1)
        add("mark:" + k, "mark." + k, face.mark_cell(k), "brows" if k in ("beard", "goatee", "moustache") else "lines", 0 if k in ("lines", "wrinkles", "freckles") else 1,
            lambda p: np.stack([xs(p) * 1000 / (2 * face.MARK_W) + 0.5, ((p[:, 1] - MOUTH_Y) * 1000 - 70) / (2 * face.MARK_H) + 0.5], 1), onhead & box_, (0.10, 0.07, 0.055) if k == "stubble" else (1, 1, 1) if k in ("lines", "wrinkles", "freckles") else None)
    for k in face.MOUTH: add("mouth:" + k, "mouth." + k, face.mouth_cell(k, "smile"), "", 2, flat(0, MOUTH_Y, face.MOUTH_W * face.MOUTH_S / 1000, face.MOUTH_H * face.MOUTH_S / 1000, 1), front, (1, 1, 1))
    for k in face.SHAPES:
        for sd, m in (("L", 1), ("R", -1)):
            for layer, (ln, slot) in enumerate((("W", ""), ("I", "eyes"), ("L", ""))):
                add("eyes:" + k, "eye%s%s.%s" % (ln, sd, k), face.eye_cell(k, layer, "open"), slot, 2 + layer, flat(EYE_X * m, EYE_Y, face.EYE_W * face.EYE_S / 1000, face.EYE_H * face.EYE_S / 1000, m), front, None if slot else (1, 1, 1))
    for k in face.BROW:
        for sd, m in (("L", 1), ("R", -1)): add("brows:" + k, "brow%s.%s" % (sd, k), face.brow_cell(k, "calm"), "brows", 3, flat((EYE_X + 0.001) * m, BROW_Y, face.EYE_W * face.BROW_S / 1000, face.EYE_H * face.BROW_S / 1000, m), front)
    return S

SUBS, ITEMS = list(cached("skin", ("make.py",), skin)), {}
SUBS += cached("face", ("make.py", "face.py"), lambda: faces(SUBS[0]))
if "mannequin" in OPT: SUBS += cached("mannequin", ("make.py",), mannequin)
class Both:
    """two modules as one: what the first has, else the second (the newer items live in their own files, so the older files stay as they were)"""
    def __init__(s, *m): s.m = m; s.__name__ = "+".join(x.__name__ for x in m)
    def __getattr__(s, n):
        for x in s.__dict__["m"]:
            if hasattr(x, n): return getattr(x, n)
        raise AttributeError(n)
MODS = {"top": Both(tops, tops2, tops3, tops4, tops5), "bottom": Both(bottoms, bottoms2), "shoes": Both(shoes, shoes2), "hair": hair, "extra": extra, "hat": Both(hat, hat2), "scarf": Both(gear, gear2), "bag": Both(gear2, gear), "prop": props, "print": prints, "outfit": outfits}
FILES = {"top": ("tops.py", "tops2.py", "tops3.py", "tops4.py", "tops5.py"), "bottom": ("bottoms.py", "bottoms2.py", "tops.py", "tops2.py", "tops3.py", "tops4.py", "tops5.py"), "shoes": ("shoes.py", "shoes2.py"), "hair": ("hair.py", "hair2.py"), "hat": ("hat.py", "hat2.py", "hair.py", "hair2.py"), "scarf": ("gear.py", "gear2.py", "tops.py", "tops2.py", "tops3.py", "tops4.py", "tops5.py"), "bag": ("gear.py", "gear2.py", "tops.py", "tops2.py", "tops3.py", "tops4.py", "tops5.py"), "prop": ("props.py", "clips.py"), "print": ("prints.py", "tops.py", "tops2.py", "tops3.py", "tops4.py", "tops5.py"), "outfit": ("outfits.py", "tops.py", "tops2.py", "bottoms.py")}   # the scarf's ends, the satchel and the overalls' bib lie over the tops' cloth (gear.UNDER, bottoms2.BIB)
# the file may hold 200,000 triangles (limits.rs); the figure with the new hats, hair, top, scarf and bag would not fit at the old sizes, so the old hair keeps TS of its triangles (top, bottom and shoes stay whole: their fit is checked to the millimetre)
TS = 0.42; NEW = ("braid", "waves", "afro", "puffer", "skirt")
def buried(f, v, t, n=6):
    """which triangles nobody can see: f holds at every place of them (n steps along an edge: 28 places). The corners alone are not enough: a triangle with a corner under each of
    two straps of the sandals crosses the gap between them, and the foot had a hole there"""
    g = f(v)[t].all(1); c = v[t[g]].astype(np.float64)
    if g.any(): g[g] = np.all([f(((c[:, 0] * i + c[:, 1] * j + c[:, 2] * (n - i - j)) / n).astype(F32)) for i in range(n + 1) for j in range(n + 1 - i)], 0)
    return g
def item(name):
    """the finished pieces of one item"""
    kind, n = name.split(":")
    if name == "hair:buzz":                                      # no shape of its own: painted on the head's skin
        from hair import polar
        hd = SUBS[0]; r = clip_uv(hd.v, hd.n, hd.t, scalp_uv, (np.abs(B.head(hd.v, False)) < 0.0025)[hd.t].all(1) & (hd.v[hd.t][:, :, 1].min(1) > 1.28)); p, nn, t, uv = r
        return [Sub(name, "hair", "cloth", p + nn * 0.0007, nn, t, B.weights(p, skull=True), np.stack([uv[:, 0], 1 - uv[:, 1]], 1), face.SCALP, "hair.scalp")], hair.hides("buzz")
    it = prints.of(B, n, MODS["top"]) if kind == "print" else getattr(MODS[kind], n)(B); S = []
    for pc in it.pieces:
        v, n_, t = pc.mesh() if pc.mesh else build(pc.f, pc.lo, pc.hi, pc.h, int(pc.tris * (TS if name.split(":")[0] in ("hair",) and name.split(":")[1] not in NEW else 1.0)), pc.inside, keep=pc.keep, frac=getattr(pc, "frac", 0.0), lines=pc.lines, e=pc.e); first = len(S)
        for slot, v, n_, t in (painted(pc.slot, pc.paint, v, n_, t) if pc.paint else [(pc.slot, v, n_, t)]):
            s, _, zone = slot.partition("|"); uv = None
            if pc.uv: k, t, uv = pc.uv(v, t); v, n_ = v[k], n_[k]
            S.append(Sub(it.name + ("/" + zone if zone else ""), s, pc.kind, v, n_, t, pc.weigh(v) if pc.weigh else B.weights(v, pc.head, pc.foot, pc.parts), uv, face.HAIR if pc.uv else None, mat="%s.%s.%s" % (s or getattr(pc, "mat", ""), pc.kind, n) if kind in ("shoes", "prop", "outfit") else "metal.%s" % n if getattr(pc, "rgb", None) else None, tone=pc.tone(v, n_).astype(F32) if pc.tone else None, rgb=getattr(pc, "rgb", None)))          # a piece with a colour of its own (rgb, no slot): what a hand holds, the metal of the overalls
            if pc.open: S[-1].open = pc.open(v, n_).astype(F32)
            S[-1].inner = pc.inner; S[-1].bare = getattr(pc, "bare", False); S[-1].once = getattr(pc, "once", None); S[-1].gone = buried(pc.unseen, v, t) if pc.unseen else None
        if pc is it.pieces[0]:
            N0 = len(S)
            if kind in ("top", "bottom") and not pc.weigh: relax(S)
            for s in S: s.first = True
        if getattr(pc, "relax", False): relax(S[first:])            # a costume says itself which of its pieces lie over armpits and crotch
    for d in it.decals:                                          # a picture on the cloth: cell, x, y, w(idth), h(eight), piece, back (seen from behind), slot or rgb
        cx, cy, w_, h_, pc, back = d.get("x", 0.0), d["y"], d["w"], d.get("h", d["w"]), it.pieces[d.get("piece", 0)], -1 if d.get("back") else 1
        for s in [s for s in S[:N0]]:
            c = s.v[s.t]; fn = np.cross(c[:, 1] - c[:, 0], c[:, 2] - c[:, 0]); r = clip_uv(s.v, s.n, s.t, lambda p: np.stack([(p[:, 0] - cx) * back / w_ + 0.5, (p[:, 1] - cy) / h_ + 0.5], 1), fn[:, 2] * back > 0)
            if r is None: continue
            p, nn, t, uv = r; w = B.weights(p, None, pc.foot, pc.parts); S.append(Sub(it.name + ("/" + d["zone"] if "zone" in d else ""), "" if "rgb" in d else d.get("slot", "top2"), "cloth", p + nn * 0.0009, nn, t, w, np.stack([uv[:, 0], 1 - uv[:, 1]], 1), face.print_cell(d["cell"]), "print." + d["cell"] + ("." + n if kind == "outfit" else ""), None, d.get("rgb")))          # a costume's print has its own material: the shirts' print takes the slot top2
    if kind == "print" and n in prints.CHEST:                    # the patch on the chest of the top n, cut out of that top's own finished cloth
        for p, nn, t, uv, w in prints.patch(B, n, [s for s in made("top:" + n)[0] if getattr(s, "first", False)]): S.append(Sub(it.name, "top2", "cloth", p, nn, t, w, uv, prints.cell(), "print.chest"))
    return S, it.hides
def scalp_uv(p):
    q = p - B.head.C; r = np.arccos(np.clip(q[:, 1] / np.maximum(norm(q), 1e-6), -1, 1)) * 180 / np.pi / face.SCALP_R; l = np.maximum(np.hypot(q[:, 0], q[:, 2]), 1e-6); return np.stack([0.5 + 0.5 * r * q[:, 0] / l, 0.5 + 0.5 * r * q[:, 2] / l], 1)
class It: pass
def made(n):
    return cached(n, ("make.py", "wear.py", "geo.py") + FILES.get(n.split(":")[0], (MODS[n.split(":")[0]].__name__ + ".py",)) + (("hair.py", "hair2.py") if n == "extra:headphones" else ()) + (("face.py",) if n.split(":")[0] in ("top", "print") or n == "hair:buzz" else ()), lambda: item(n))
for n in [x for x in OPT.get("items", "").split(",") if x]: S, hides = made(n); SUBS += S; ITEMS[n] = It(); ITEMS[n].hides = hides
for n, it in ITEMS.items(): it.hides = list(it.hides) + bottoms2.top_hides(n)          # what a top hides of the overalls' bib: the table BIB in bottoms2.py (not in the cached pieces: a new line there rebuilds nothing)
T1 = time.time()

# ---------------------------------------------------------------- baked shade: rays against everything that is worn by default
DEFAULT = OPT["default"].split(",") if "default" in OPT else list(ITEMS)
def shade(rays, far=0.30):
    rng = np.random.default_rng(11)
    d = rng.normal(size=(rays, 3)); d /= np.linalg.norm(d, axis=1)[:, None]; dirs = [Vector(x) for x in Z(d.astype(F32))]
    trees = {}; hidden = {z for n in DEFAULT for z in ITEMS[n].hides}
    def tree(names, apart=()):                               # apart: pieces that are never worn with this one (the other bodices of the overalls)
        k = tuple(sorted(names)) + tuple(sorted(apart))
        if k not in trees:
            vv, tt, b = [], [], 0
            for s in SUBS:
                if s.item.split("/")[0] in names and s.item not in apart and not s.item.startswith("face") and (not s.item.endswith("/pack") or "pack" in names): vv += Z(s.v).tolist(); tt += (s.t + b).tolist(); b += len(s.v)
            trees[k] = BVHTree.FromPolygons(vv, tt)
        return trees[k]
    for s in SUBS:
        if s.kind == "face": continue
        slot = s.item.split(":")[0]
        names = {x.item for x in SUBS if x.item.startswith("skin:") and (x.item not in hidden or x.item == s.item)} | {n for n in DEFAULT if n.split(":")[0] != slot} | {s.item.split("/")[0]}
        if slot == "outfit": names = {x.item for x in SUBS if x.item.startswith("skin:") and x.item not in ITEMS[s.item.split("/")[0]].hides} | {n for n in DEFAULT if n.split(":")[0] not in ("top", "bottom", "outfit")} | {s.item.split("/")[0]} | ({"pack"} if s.item.endswith("/pack") else set())          # a costume is worn without top and bottom; its pack may be off (the bag), so it leaves no shade on the back
        if s.item in hidden: names -= {n for n in DEFAULT if s.item in ITEMS[n].hides}
        if s.item.split("/")[0] in ITEMS: names -= {n for n in ITEMS[s.item.split("/")[0]].hides if n.startswith("hair:")}          # M2a: hair that an item hides (a hood that is up) casts no shade on it
        if s.item == "skin:head": names -= {n for n in DEFAULT if n.startswith("hair")}
        if slot == "hat": names -= {n for n in DEFAULT if n.startswith("hair")}          # a hat hugs the head, inside thick hair (whose part under it is hidden when it is worn): the default figure's hair must not darken it
        z = s.item.split(":")[1]                             # bare skin keeps no shade of a sleeve or a trouser leg that may not be worn
        if getattr(s, "bare", False): names -= {n for n in DEFAULT if n.startswith("bottom" if slot == "shoes" else "top")}          # a piece that says so keeps no shade of what may not be worn with it: a cape none of the top (it lies in the default hoodie's hood, gear2.py), the bare foot of a sandal and a shaft with white laces none of a trouser leg (shoes2.py)
        if slot == "skin" and z in ("hands", "forearms", "elbows", "upperarms"): names -= {n for n in DEFAULT if n.startswith(("top", "outfit"))}
        if slot == "skin" and z in ("shins", "calves", "ankles", "heels", "thighs", "upperthighs"): names -= {n for n in DEFAULT if n.startswith(("bottom", "shoes", "outfit"))}
        if slot == "print": names = {x for x in names if x.startswith("skin:")} | {"top:" + z, s.item}          # on its own top, whatever top is the default
        if slot == "prop": names = {s.item}                  # modelled where the hanging hand is, worn where the arm holds it: only its own shade is right
        apart = {s.item.split("/")[0] + "/" + z for z in bottoms2.ZONE.values()} - {s.item} if s.item.startswith("bottom:overalls") else ()
        if apart and "/" in s.item: names -= {n for n in DEFAULT if n.startswith("top")}                        # a bodice lies on the top, whichever it is
        bvh = tree(names, apart); P, Nn = Z(s.v), Z(s.n)
        for i in range(len(P)):
            n = Vector(Nn[i]); p = Vector(P[i]) + n * 0.0035; hit = tot = 0.0
            for q in dirs:
                c = q.dot(n)
                if c <= 0.02: continue
                k = c * (0.65 + 0.35 * q.z); tot += k                                  # light comes mostly from above
                h = bvh.ray_cast(p, q, far)
                if h[0] is not None: hit += k * (1 - (h[3] / far) ** 0.8)
            s.ao[i] = 1 - hit / max(tot, 1e-6)
    # the shade is taken at the corners only; two rounds of averaging with the neighbours take the streaks out of long triangles
    groups = {}
    for s in SUBS:
        z = s.item.split(":")[1]
        groups.setdefault("arms" if z in ("shoulders", "upperarms", "elbows", "forearms", "hands") else "legs" if z in ("hips", "upperthighs", "thighs", "shins", "calves", "ankles", "heels") else s.item.split("/")[0], []).append(s)
    for ss in groups.values():
        v = np.concatenate([s.v for s in ss]); a = np.concatenate([s.ao for s in ss]); t, b = [], 0
        for s in ss: t.append(s.t + b); b += len(s.v)
        t = np.concatenate(t); _, idx = np.unique(np.round(v, 5), axis=0, return_inverse=True); idx = idx.ravel(); m = idx.max() + 1
        c = np.concatenate([np.ones(len(s.v)) if getattr(s, "once", None) is None else s.once for s in ss])                     # points that a cut has doubled count once
        cnt = np.bincount(idx, c, m); x = np.bincount(idx, a * c, m) / cnt; e = idx[np.concatenate([t[:, [0, 1]], t[:, [1, 2]], t[:, [2, 0]]])]
        for _ in range(5 if ss[0].item == "skin:head" else 2):
            w = np.maximum(np.bincount(e[:, 0], minlength=m) + np.bincount(e[:, 1], minlength=m), 1); near_ = (np.bincount(e[:, 0], x[e[:, 1]], m) + np.bincount(e[:, 1], x[e[:, 0]], m)) / w
            x = 0.5 * x + 0.5 * near_
        a = x[idx]; b = 0
        for s in ss: s.ao = a[b:b + len(s.v)].astype(F32); b += len(s.v)
    for s in SUBS:
        if s.item == "skin:head": k = 0.55 * step(0.060, 0.100, s.v[:, 2]) * step(1.226, 1.256, s.v[:, 1]); s.ao = s.ao + (1 - s.ao) * k          # the face keeps its painted look: little shade under the nose and brows
        s.ao = np.clip(0.16 + 0.84 * np.clip(s.ao, 0, 1) ** 0.95, 0, 1).astype(F32)
        if s.kind == "hair": s.open = (s.open * step(0.60, 0.86, s.ao)).astype(F32)          # no edge light in the furrows between locks and curls
shade(int(OPT.get("rays", 72))); T3 = time.time()

os.makedirs(os.path.dirname(OUT), exist_ok=True)
pickle.dump(dict(build=B.name, subs=[dict(item=s.item, slot=s.slot, kind=s.kind, mat=s.mat, v=s.v, n=s.n, t=np.asarray(s.t, np.int32), w=s.w, uv=s.uv, tex=s.tex, ao=s.ao, open=s.open, tone=s.tone, rgb=s.rgb, inner=getattr(s, "inner", False), gone=getattr(s, "gone", None)) for s in SUBS],
                 items={n: list(i.hides) for n, i in ITEMS.items()}, default=DEFAULT), open(OUT, "wb"))
print("MADE", OUT, "triangles", sum(len(s.t) for s in SUBS), "| seconds: shapes %.1f, shade %.1f, all %.1f" % (T1 - T0, T3 - T1, time.time() - T0))

# Things worn over the clothes: a scarf (a thick double loop round the neck, two ends hanging down the chest) and a satchel (a bag at the hip on a strap that crosses the chest).
# Both are fitted to the body's skin at a distance (the thickest top, a puffer, is 0.03 over it), and the scarf's ends to the cloth of the tops themselves (UNDER below), so they
# sit over any top. Plain shapes; the ends' sway is in sway.py.
import numpy as np
from sdf import *
from wear import *

OFF = 0.036                                                          # how far over the skin the middle of a scarf end or of the strap lies (the puffer's quilt reaches 0.030)
# OFF over the skin is not enough on body b: there a top bridges the chest and hangs from it, so its cloth is up to 0.05 over the skin under the chest (puffer 0.050, vest 0.047,
# cardigan 0.046, varsity 0.041, jacket 0.039, hoodie 0.038), and a scarf end lay inside it. So the scarf's ends also lie over the cloth of every top named here, CLEAR off it.
# A NEW TOP MUST BE ADDED HERE (check.py counts the points of an end that are under a top); one that hangs far off the body (a poncho, a cape) should hide the scarf's ends
# instead, or every end would hang that far out over a T-shirt too.
UNDER = ("tee", "team", "longsleeve", "hoodie", "jacket", "shirt", "puffer", "vest", "varsity", "cardigan", "tank", "hood", "trench", "fan", "blockhoodie", "paneljacket")
CLEAR = 0.002
# A raised hood lies in a thick roll round the neck and a trench coat has a high collar. Both are inside the scarf's loop there, so above BEHIND (the loop covers the ends from here up, on both
# bodies) they do not count: they pushed the ends' first rows up to 4 cm out, level with the loop's front, and the scarf over every other top came out ragged.
BEHIND = 1.095; NECK = ("hood", "trench")
OVER = 0.003                                                         # how far the satchel's outer face stands out of every top's cloth, at least
def _tops(B):
    """the cloth of every top of UNDER as one shape: the outermost of them at a point (made once for a body)"""
    if getattr(B, "tops_under", None) is not None: return B.tops_under
    import tops, tops2, tops3, tops4, tops5
    fs = []
    for n in UNDER:
        mk = next(getattr(m, n) for m in (tops, tops2, tops3, tops4, tops5) if hasattr(m, n))
        fs += [(lambda p, f=pc.f: np.where(p[:, 1] > BEHIND, 1.0, f(p)).astype(F32)) if n in NECK else pc.f for pc in mk(B).pieces if pc.f is not None and pc.slot.split("|")[0] in ("top", "top2")]
    B.tops_under = lambda p: np.min([f(p.astype(F32)) for f in fs], 0); return B.tops_under
def _cat(parts):
    v, n, t = [], [], []; b = 0
    for a, c, d in parts: v.append(a); n.append(c); t.append(d + b); b += len(a)
    return np.concatenate(v), np.concatenate(n), np.concatenate(t)
def _skin(B, off): return lambda p: B.skin(p.astype(F32)) - off
def _out(B, o, d, off, r0=0.40, f=None):
    """the point on the ray o + d r that lies off over the skin (or on the shape f), marched in from outside"""
    f = f or _skin(B, off); r = np.full(len(o), r0, F32)
    for _ in range(80): r -= np.clip(f(o + d * r[:, None]), -0.02, 0.02) * 0.9
    return (o + d * r[:, None]).astype(F32)

def wrap(B):
    """a muffler: two stacked loops round the neck (the front one lower), and a long and a short end hanging in front, a stripe near each tip"""
    c = V(0, 1.172, -0.034); ax = (0, 1, 0.20)
    def loop(p):
        a = torus(p, c, 0.122, 0.032, ax, 1.12); b = torus(p, c + V(0, -0.038, 0.004), 0.126, 0.030, ax, 1.12)
        d = smin(a, b, 0.016); d = smax(d, -(B.skin(p) - OFF * 0.60), 0.004)          # never inside the body or the collar of a top
        return d + 0.0012 * np.cos(np.arctan2(p[:, 0], p[:, 2]) * 17) * step(0.0, 0.02, 0.2 - np.abs(p[:, 1] - 1.15))
    def tone(p, n): return (0.90 + 0.10 * np.cos(np.arctan2(p[:, 0], p[:, 2]) * 17 + p[:, 1] * 90)).astype(F32)
    ends = ((0.058, 0.915, 0.0, 1.0), (-0.034, 1.000, 0.004, 1.0))                              # x of the end's middle, where it stops, spare, which side of the body (+1 chest; a back end would sit inside the sway colliders' clearance, so both lie on the chest)
    ROWS, COLS, W = 16, 5, 0.074; TH = 0.0110; U = _tops(B); made = {}
    def grid(x0, y1, dz, sg):
        """the middle of an end: OFF and a little over the skin, and nowhere nearer to a top's cloth than half its own thickness and CLEAR"""
        if (x0, y1, dz, sg) in made: return made[(x0, y1, dz, sg)]
        s = np.linspace(0, 1, ROWS); ys = np.linspace(1.150, y1, ROWS); lie = lambda p: np.minimum(B.skin(p.astype(F32)) - (OFF + 0.0035 + dz), U(p) - (TH / 2 + CLEAR + dz))
        o = np.concatenate([np.stack([x0 + u * W * (0.84 + 0.16 * s), ys, np.zeros(ROWS)], 1) for u in np.linspace(-0.5, 0.5, COLS)]).astype(F32); d = np.tile(V(0, 0, sg), (COLS * ROWS, 1))
        G = _out(B, o, d, 0.0, f=lie).reshape(COLS, ROWS, 3); made[(x0, y1, dz, sg)] = G; return G
    def hang(): return _cat([sheet(grid(x, y, dz, sg), TH) for x, y, dz, sg in ends])
    def stripes():
        out = []
        for x, y, dz, sg in ends:
            G = grid(x, y, dz, sg)
            for a, b in ((0.66, 0.74), (0.82, 0.90)): out.append(sheet(G[:, int(a * ROWS):int(b * ROWS) + 1], 0.0136))
        return _cat(out)
    lo, hi = (-0.20, 1.04, -0.20), (0.20, 1.26, 0.20)
    return Item("scarf:wrap", [Piece(loop, "scarf", "cloth", 1300, lo, hi, 0.0040, head="head", tone=tone, parts=only_trunk),
                               Piece(None, "scarf|ends", "cloth", 0, *ALL, mesh=hang, parts=only_trunk), Piece(None, "scarf2|ends", "cloth", 0, *ALL, mesh=stripes, parts=only_trunk)], ["hair/low"])          # (hair/low: a plait's end, hair2.py.) Merge 2: the ends are a zone of their own ("scarf/ends"), so that a top which stands far off the chest (the poncho) can hide them and leave the loop

def satchel(B):
    """a flat bag at the back of the left hip, on a strap that runs from its front corner up across the chest over the right shoulder and down the back to its rear corner"""
    a0 = 145.0; d = V(np.sin(np.radians(a0)), 0, np.cos(np.radians(a0)))
    o = _out(B, V(0, 0.825, -0.020)[None], d[None], 0.012)[0]; c = o + d * 0.032; R = rot("y", a0 - 90)         # the bag's thin side faces out along d; centre 0.825 high (was 0.800) and 0.032 out (was 0.044): 2.5 cm up and 1.2 cm in, it stuck out of the outline in sit
    hx, hy, hz = 0.040, 0.090, 0.112; zt = R @ V(0, 0, 1)                                                      # half thickness, height, width; along the width
    # ... and as far out as its outer face needs to lie OVER over the cloth of every top (UNDER): on body b the bands of cardigan, jacket and hoodie stood out through its lower edge
    F_ = (c + d * hx + V(0, 1, 0) * np.linspace(-hy + 0.008, 0.0, 9)[:, None, None] + zt * np.linspace(-hz + 0.008, hz - 0.008, 15)[None, :, None]).reshape(-1, 3); U = _tops(B); more = 0.0
    while more < 0.016 and U(F_ + d * more).min() < OVER: more += 0.001
    c = c + d * more
    def body(p): return smax(box(p, c, (hx, hy, hz), 0.016, R), -(B.skin(p) - 0.010), 0.004)
    up = V(0, 1, 0)
    def flap(p):
        """a flap that lies over the top of the outer face and over the lip, rounded at its lower corners (M1c: it was a thick slab that made the bag read as a two-tone box)"""
        face_ = box(p, c + up * (hy - 0.066) + d * (hx + 0.0020), (0.0070, 0.068, hz + 0.003), 0.012, R); lip = box(p, c + up * (hy + 0.0015), (hx + 0.0075, 0.0085, hz + 0.003), 0.006, R)
        return smax(smin(face_, lip, 0.006), -(B.skin(p) - 0.010), 0.004)
    def buckle(p):
        """a small rectangular frame with a bar across it, on the flap's lower edge"""
        cb = c + up * (hy - 0.132) + d * (hx + 0.0075); fr = box(p, cb, (0.0040, 0.0210, 0.0165), 0.003, R); hole = box(p, cb, (0.02, 0.0125, 0.0085), 0.002, R)
        return smin(smax(fr, -hole, 0.0015), box(p, cb + up * 0.0005, (0.0045, 0.0030, 0.0150), 0.0015, R), 0.0015)
    top = c + V(0, hy - 0.010, 0)
    # the strap: one ribbon from the bag's front corner over the right shoulder to its rear corner, by (degrees round the body from the front, height)
    K = [(112, 0.885), (80, 0.930), (40, 1.000), (0, 1.080), (-40, 1.150), (-72, 1.195), (-90, 1.205), (-108, 1.185), (-135, 1.120), (-165, 1.020), (-182, 0.900)]
    # (the strap stays OFF over the skin only. Laid over the tops' cloth on the chest as the scarf's ends are, it kinked where that stops beside the chest: tried and taken out.
    # So on body b it still sinks into the puffer under the chest, and a little into the vest)
    pts = np.array([[0.15 * np.sin(np.radians(a)), y, -0.03 + 0.15 * np.cos(np.radians(a))] for a, y in K], F32); f = _skin(B, OFF)
    cl = project(f, spline(pts, 8), 24, 0.02)
    zf = 1.0 if zt[2] > 0 else -1.0; cl[0] = top + zt * 0.070 * zf; cl[-1] = top - zt * 0.070 * zf               # the ends go to the bag's top corners
    def strap():
        n = len(cl); T_ = np.gradient(cl, axis=0); T_ /= np.maximum(np.linalg.norm(T_, axis=1), 1e-9)[:, None]
        N_ = gradient(f, cl)[0]; Bn = np.cross(T_, N_); Bn /= np.maximum(np.linalg.norm(Bn, axis=1), 1e-9)[:, None]; G = np.zeros((3, n, 3), F32)
        for k, u in enumerate((-0.5, 0.0, 0.5)): G[k] = project(f, cl + Bn * u * 0.036, 8, 0.01)
        return sheet(G, 0.0090)
    box_ = ((c[0] - 0.16, c[1] - 0.14, c[2] - 0.16), (c[0] + 0.16, c[1] + 0.14, c[2] + 0.16))
    back = lambda p: (B.skin(p) < 0.0130) & (box(p, c, (1.0, hy - 0.012, hz - 0.012), 0.0, R) < 0)          # merge 3: its side to the body, 12 mm in from the edges: lies on the clothes, in no picture (46 moments x 60 views, five tops, both bodies)
    return Item("bag:satchel", [Piece(body, "bag", "cloth", 1100, *box_, 0.0040, parts=trunk_legs, unseen=lambda p: (flap(p) < -0.0025) | back(p)), Piece(flap, "bag2", "cloth", 800, *box_, 0.0040, parts=trunk_legs, unseen=lambda p: body(p) < -0.0025), Piece(buckle, "bag", "cloth", 420, *box_, 0.0022, parts=trunk_legs, unseen=lambda p: flap(p) < -0.0015),
                                Piece(None, "bag2", "cloth", 0, *ALL, mesh=strap, parts=only_trunk)])

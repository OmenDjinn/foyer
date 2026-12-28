# Hair, skirt and string sway: spring chains as joints of the one skeleton, the weights that carry the cloth and the hair along them, and the data
# (VRMC_springBone 1.0 + the map from part to springs) that the engine's solver reads. Plain numpy, no Blender: post.py runs it on the arrays that
# make.py wrote, so the cached shapes do not change. The solver is not here; with every chain bone at rest the figure is exactly what it was.
#
# The rule that keeps every clip as it was: a chain takes its share ONLY from its parent bone, never from another bone. A chain bone that is not
# turned has the very matrix of its parent, so default pose, walk, sit and the rest come out the same. A chain that hangs from the head can move the hair that
# the head carried, one that hangs from an upper leg what a leg carried (the skirt's hem is mostly on the legs, so that it does not poke through).
import numpy as np
from sdf import *

ROOT_LONG = 1.235                       # where the long hair leaves the nape (above it the head's share stays as it was)
# kind -> (root value, tip value) of: stiffness, drag, gravity power, hit radius; the values run linearly from the first joint to the tip. Hair is light
# and lively (low drag, soft at the ends), the skirt heavy and damped, the strings floppy.
KIND = {"long": ((1.10, 0.60), (0.30, 0.22), (0.30, 0.40), (0.020, 0.026)), "tail": ((0.90, 0.35), (0.28, 0.16), (0.35, 0.50), (0.026, 0.032)),
        "bun": ((2.00, 2.00), (0.50, 0.50), (0.10, 0.10), (0.040, 0.040)), "puff": ((1.30, 0.90), (0.35, 0.30), (0.15, 0.20), (0.045, 0.050)),
        "bob": ((1.60, 1.00), (0.45, 0.35), (0.12, 0.18), (0.024, 0.030)), "skirt": ((6.00, 4.50), (0.68, 0.55), (0.45, 0.60), (0.020, 0.025)),
        "braid": ((1.00, 0.45), (0.30, 0.18), (0.30, 0.45), (0.020, 0.026)), "waves": ((1.60, 1.00), (0.45, 0.35), (0.12, 0.18), (0.024, 0.030)), "scarf": ((0.90, 0.40), (0.34, 0.24), (0.35, 0.55), (0.018, 0.022)),
        "string": ((0.50, 0.25), (0.35, 0.25), (0.55, 0.75), (0.006, 0.006)),
        # M2a: the poncho is a short, softer skirt (it hangs on the trunk, so its hit radius is small), the trench coat's skirt part as heavy as the skirt
        "poncho": ((2.20, 1.40), (0.60, 0.50), (0.40, 0.55), (0.020, 0.024)), "trench": ((3.20, 2.40), (0.68, 0.55), (0.45, 0.60), (0.026, 0.026)),   # wider hit radius at the top than the skirt: a hard shake does not hold the hem deep in a thigh
        # the long skirt's four panels under the knee (M2b): soft and heavy, so a panel hangs from a lifted knee and lies on a kicked-up shin; one joint stands
        # for a quarter of the hem, so its hit radius is big
        "maxi": ((4.00, 4.00), (0.70, 0.70), (0.50, 0.50), (0.040, 0.040)),
        "robe": ((1.70, 1.50), (0.60, 0.52), (0.22, 0.30), (0.016, 0.020)),
        # the dress and the pirate's coat: the short skirt's bones with springs of their own (GOWNS)
        "gown": ((3.20, 2.20), (0.68, 0.55), (0.45, 0.60), (0.020, 0.025))}
GRAVITY = [0.0, -1.0, 0.0]
import gear2                            # the striped scarf and the cape bring their own kinds, chains and colliders (blender/gear2.py)
KIND.update(gear2.KIND)
# metres the skirt's thigh capsules reach past the skin (colliders()). Too little and a thigh comes through the hem in a run (40 mm did); too much and the
# capsules push two neighbouring chains to different sides of a kicked thigh, which folds the skirt open in leave and arrive and spreads it when it only
# stands (90 mm did). What keeps the thigh in is the stiffness: chains that follow the leg they hang from need little pushing. Filmed 2026-12-22.
THIGH_PAD = 0.055
GOWN_PAD = 0.090                        # the same for the dress and the pirate's coat, which are knee-long: on their softer chains it takes this much to keep a thigh in
MAXI_PAD = 0.008                        # the long skirt's thigh capsules (its hem is under the knee: at rest its joints are clear of them)
MAXI_FLOOR = 0.10                       # its floor is this high: a joint stands for a quarter of the hem, and the cloth round it reaches this far under it when the legs lie on the floor
KNEE_R = 0.062
COAT_PAD = 0.040                        # the same for the coat and the poncho (colliders(), group "coat")
# the same for a robe, which is wide and hangs from the lower legs
WIDE_PAD = 0.060
# an inner piece (the short trousers under the skirt) is on its chains only this far from the body's middle (m, from nothing to all): between the legs it
# keeps to them. On the chains by its azimuth alone, the part between the legs swung out through the skirt (dark specks in a lunge, a pale patch under a
# sitting skirt); off the chains altogether, the skirt lagging behind a thigh showed the shorts on it.
INNER = (0.05, 0.10)
# the short skirt and the costumes that hang like it: only one of them is ever worn (a costume takes the place of top and bottom), so they share the skirt's
# eight chains of bones. The joints lie where the first of them that is in the build puts them.
SKIRTS = ("bottom:skirt", "outfit:dress", "outfit:pirate")

# Parts whose points keep four bones by taking the fifth weight off all of them, not by giving the smallest chain bones back to the parent: that jumps from one
# point to the next where two sectors and two bones meet, and on a wide skirt that its thigh pads push out (4 cm at the sides) the jumps stood out in shards.
EVEN = ("outfit:dress", "outfit:robe", "outfit:pirate")

# Of those, the ones that hang on the upper legs all round, the back too: they have no use for the two chains of the hips.
LEGGED = ("outfit:dress", "outfit:pirate")
# And they have springs of their own on the skirt's bones (data(): kind "gown", after all other springs): the skirt was made stiff to keep the thighs under a
# short hem (merge 2), and with its values a dress hardly moved. The app's reader takes a second spring if it names exactly the joints of an earlier one, and
# steps only the springs of what is worn. (VRM 1.0 wants a joint in one spring only: another program may use either set, both hold the same bones.)
GOWNS = LEGGED
# How much of a part's weight the chains may take from the leg (default all of it). The skirt's thigh pads push its chains out at rest: a short skirt flares by
# that, the knee-long dress and the coat stood out in a lump at the hip, and a coat's skirts flew up to the belt in a jump. What is left on the leg halves both.
# The robe: its hem swung on past the leg and went through the floor in a jump and a run.
HOLD = {"outfit:dress": 0.40, "outfit:pirate": 0.45, "outfit:robe": 0.30}

# Costumes with chains of their own that need the wide legs (colliders()).
ROBES = ("outfit:robe",)

class Chain:
    """a spring chain: nb bones hang from `parent`, pts = their places in the modelled pose (nb + 1: the last is the tip, a rigid joint without weights).
    The cloth/hair of `part` (the `slot` of it, if given) that is in the chain's reach follows it: sect = (centre of the turn, azimuth deg, half width deg,
    soft deg) the part of the round it holds; near = (all, none) metres from the line; side = +1/-1 only that side of the middle; out = (none, all)
    metres outside the skull; ramp = (none, all) metres along the chain where it takes hold (default: from the first joint to 0.8 of the first bone);
    also = other bones whose weight in that reach goes to the parent first (a plait that hangs onto the upper back is half on the chest, and the part left there stretches)."""
    def __init__(s, name, kind, part, parent, pts, slot=None, sect=None, near=None, side=0, out=None, ramp=None, also=(), own=None, parts=None):
        s.name, s.kind, s.part, s.parent, s.slot, s.sect, s.near, s.side, s.out, s.also = name, kind, part, parent, slot, sect, near, side, out, also
        s.own = own                     # own: function(points) -> (0..1, metres), the chain's share and the way along the chain by a rule of the garment's own (the cape: read from the middle of its cloth, so that outside and lining move alike)
        s.parts = parts or (part,)                                                # every part that hangs on this chain (one at a time)
        s.pts = np.asarray(pts, np.float64); s.nb = len(s.pts) - 1
        s.seg = np.linalg.norm(np.diff(s.pts, axis=0), axis=1); s.arc = np.concatenate([[0], np.cumsum(s.seg)])
        s.ramp = ramp or (0.0, 0.8 * float(s.seg[0]))
        s.bones = [name + str(i) for i in range(s.nb)]; s.joints = s.bones + [name + "Tip"]

def azim(v, c): return np.degrees(np.arctan2(v[:, 0] - c[0], v[:, 2] - c[2])) % 360
def dazim(a, c): return (a - c + 180) % 360 - 180

def verts(D, part, slot=None):
    """the points the chains are laid on: an inner piece (the shorts under the skirt) is none of the cloth that swings (with them, the skirt's middle joints
    lay 3.5-4 cm inside the cloth in front and behind, and moved whenever the shorts changed)"""
    ss = [s for s in D["subs"] if s["item"].split("/")[0] == part and (slot is None or s["slot"] == slot) and not s.get("inner")]
    return np.concatenate([s["v"] for s in ss]).astype(np.float64)

def ring(v, C, a0, hw, y, tol=0.03):
    """the middle of the hair (or cloth) round the axis C at height y in the sector: mean radius at the mean azimuth"""
    a = azim(v, C)
    for k in (1, 2, 4):
        m = (np.abs(dazim(a, a0)) <= hw) & (np.abs(v[:, 1] - y) <= tol * k)
        if m.sum() >= 4: break
    r = np.hypot(v[m, 0] - C[0], v[m, 2] - C[2]).mean(); am = np.radians(a0 + dazim(a[m], a0).mean())
    return np.array([C[0] + r * np.sin(am), y, C[2] + r * np.cos(am)])

def plan(B, D):
    """every chain of this build, found from the shapes (so it fits whatever the build made)"""
    C = np.array(B.head.C, np.float64); CH = []
    have = lambda n: any(s["item"].split("/")[0] == n for s in D["subs"])            # a chain is made only for what the build holds: the bare figure has no chains
    # ---- long hair: five strands from the nape down the back and the sides, hanging from the upper chest (the lower hair is carried by it)
    if have("hair:long"):
        v = verts(D, "hair:long"); a = azim(v, C); low = v[:, 1] < ROOT_LONG
        for nm, a0 in (("Back", 180), ("BackL", 136), ("BackR", 224), ("SideL", 92), ("SideR", 268)):
            sec = low & (np.abs(dazim(a, a0)) < 22); yt = float(np.percentile(v[sec, 1], 2))
            CH.append(Chain("swLong" + nm, "long", "hair:long", "upperChest", [ring(v, C, a0, 22, y) for y in np.linspace(ROOT_LONG, yt, 4)], sect=(C, a0, 22, 9)))
    # ---- ponytail: from the tie down; only what is clear of the skull
    if have("hair:tail"):
        v = verts(D, "hair:tail", "hair"); e = verts(D, "hair:tail", "extra"); tie = e.mean(0); out = np.asarray(B.head.skull(v.astype(np.float32))); m = (out > 0.03) & (v[:, 1] < tie[1]) & (v[:, 2] < -0.225)
        yt = float(np.percentile(v[m, 1], 1)); pts = [tie]
        for y in np.linspace(tie[1], yt, 5)[1:]:
            q = v[m & (np.abs(v[:, 1] - y) < 0.03)]; pts.append(np.array([q[:, 0].mean(), y, q[:, 2].mean()]) if len(q) else pts[-1] + np.array([0, -0.01, 0]))
        CH.append(Chain("swTail", "tail", "hair:tail", "head", pts, slot="hair", near=(0.06, 0.10), out=(0.012, 0.035)))
    # ---- plait: from the tie down the plait to its end, like the ponytail (the part that is clear of the skull). The chain must reach the plait's true end (z < -0.10: the end hangs at z -0.15, a -0.18 cut left the lower third beyond the last joint, stuck to the chest, so a bent chain stretched it to a thread) and carries the tie rings too (no slot)
    if have("hair:braid"):
        v = verts(D, "hair:braid", "hair"); e = verts(D, "hair:braid", "extra"); tie = e.mean(0); out = np.asarray(B.head.skull(v.astype(np.float32))); m = (out > 0.03) & (v[:, 1] < tie[1]) & (v[:, 2] < -0.10)
        yt = float(np.percentile(v[m, 1], 1)); pts = [tie]
        for y in np.linspace(tie[1], yt, 6)[1:]:
            q = v[m & (np.abs(v[:, 1] - y) < 0.03)]; pts.append(np.array([q[:, 0].mean(), y, q[:, 2].mean()]) if len(q) else pts[-1] + np.array([0, -0.01, 0]))
        CH.append(Chain("swBraid", "braid", "hair:braid", "head", pts, near=(0.05, 0.09), out=(0.010, 0.030), also=("upperChest",)))
    # ---- waves: the ends, four strands from about the ears down to the shoulders
    if have("hair:waves"):
        v = verts(D, "hair:waves"); yt = float(v[:, 1].min())
        for nm, a0 in (("L", 99), ("BackL", 153), ("BackR", 207), ("R", 261)):
            CH.append(Chain("swWaves" + nm, "waves", "hair:waves", "head", [ring(v, C, a0, 27, y) for y in np.linspace(1.42, yt, 4)], sect=(C, a0, 27, 10)))
    # ---- scarf: the two hanging ends, from the loop down the chest, hanging from the chest
    if have("scarf:wrap"):
        v = verts(D, "scarf:wrap", "scarf"); w = v[v[:, 1] < 1.12]
        for nm, m_ in (("L", 1), ("R", -1)):
            q = w[w[:, 0] * m_ > 0]; yb = float(q[:, 1].min()); ys = np.linspace(1.112, yb + 0.010, 4)
            CH.append(Chain("swScarf" + nm, "scarf", "scarf:wrap", "upperChest", [q[np.abs(q[:, 1] - y) < 0.016].mean(0) for y in ys], slot="scarf", near=(0.05, 0.075), side=m_, ramp=(0.0, 0.03)))
    # ---- bun: one short bone from the tie to the top of the knot
    if have("hair:bun"):
        v = verts(D, "hair:bun", "hair"); tie = verts(D, "hair:bun", "extra").mean(0); k = v[(v[:, 1] > tie[1] + 0.015) & (np.linalg.norm(v - tie, axis=1) < 0.10)]
        top = k.mean(0) + unit(k.mean(0) - tie).astype(np.float64) * 0.045
        CH.append(Chain("swBun", "bun", "hair:bun", "head", [tie, top], slot="hair", near=(0.075, 0.105), ramp=(-0.004, 0.020)))
    # ---- puffs: from the tie out to the middle of the ball and its far side
    if have("hair:puffs"):
        for nm, m_ in (("L", 1), ("R", -1)):
            v = verts(D, "hair:puffs", "hair"); e = verts(D, "hair:puffs", "extra"); tie = e[e[:, 0] * m_ > 0].mean(0)
            o = unit(unit((tie - C).astype(np.float32)) + V(0, 0.35, 0)).astype(np.float64); c = tie + o * 0.05
            CH.append(Chain("swPuff" + nm, "puff", "hair:puffs", "head", [tie, c, c + o * 0.065], slot="hair", near=(0.095, 0.125), side=m_, ramp=(-0.004, 0.025)))
    # ---- bob: the ends, four strands from about the ears down to the chin
    if have("hair:bob"):
        v = verts(D, "hair:bob"); yt = float(v[:, 1].min())
        for nm, a0 in (("L", 99), ("BackL", 153), ("BackR", 207), ("R", 261)):
            CH.append(Chain("swBob" + nm, "bob", "hair:bob", "head", [ring(v, C, a0, 27, y) for y in np.linspace(1.42, yt, 3)], sect=(C, a0, 27, 10)))
    # ---- skirt: round the waist, from the waistband to the hem. Its hem is mostly on the upper legs (front and sides) and shared with the hips at the back, so
    sk = tuple(n for n in SKIRTS if have(n))
    if sk:
        # chains hang from the leg that carries the place, and two more from the hips for the back, where the hips keep a share
        v = verts(D, sk[0]); Cs = np.array([0.0, 0.0, -0.009]); ys = (0.785, 0.62, 0.465)
        for nm, a0, par in (("FL", 30, "leftUpperLeg"), ("SL", 90, "leftUpperLeg"), ("BL", 150, "leftUpperLeg"), ("BR", 210, "rightUpperLeg"), ("SR", 270, "rightUpperLeg"), ("FR", 330, "rightUpperLeg"),
                            ("HL", 150, "hips"), ("HR", 210, "hips")):
            hw = 30
            CH.append(Chain("swSkirt" + nm, "skirt", sk[0], par, [ring(v, Cs, a0, hw, y, 0.04) for y in ys], sect=(Cs, a0, hw, 22), ramp=(0.0, 0.16), parts=sk if par != "hips" else tuple(n for n in sk if n not in LEGGED)))   # soft 22 deg (was 12): the chains are 60 deg apart, so the weights cross over in a 44 deg band, not a 24 deg one, and a bent hem has no step at the borders
    # ---- hoodie strings: a left and a right one from the neckline, hanging from the chest
    if have("top:hoodie"):
        v = verts(D, "top:hoodie", "top2")
        for nm, m_ in (("L", 1), ("R", -1)):
            q = v[v[:, 0] * m_ > 0]; ys = (1.118, 1.050, float(q[:, 1].min()))
            CH.append(Chain("swString" + nm, "string", "top:hoodie", "chest", [q[np.abs(q[:, 1] - y) < 0.016].mean(0) for y in ys], slot="top2", side=m_, ramp=(0.0, 0.03)))
    CH += gear2.chains(B, D, Chain, have)                                           # scarf:stripes, scarf:cape
    # ---- poncho (M2a): two wide chains from the chest, the front and the back (the sides ride on the arms). The skeleton may have 192 bones (check.py), so the
    # new garments take 18 of them between them: two 3-point chains here, six 2-point ones for the trench coat
    if have("top:poncho"):
        v = verts(D, "top:poncho", "top"); Cp = np.array([0.0, 0.0, -0.012]); ys = (1.00, 0.84, 0.70)
        for nm, a0 in (("F", 0), ("B", 180)):
            CH.append(Chain("swPoncho" + nm, "poncho", "top:poncho", "chest", [ring(v, Cp, a0, 55, y, 0.04) for y in ys], slot="top", sect=(Cp, a0, 55, 30), ramp=(0.0, 0.12)))
    # ---- trench coat (M2a): the coat lies on the thighs down to the knee by its own weights (tops4.py); what hangs below the knee joint, to the hem a hand's
    # breadth under it, is on six chains of one bone each: the hem swings a little and lags behind a shin. A chain takes its share of its parent's weight only: in
    # front that is the shin's, behind the one of the bone that follows half the knee's bend (tops4.py)
    if have("top:trench"):
        v = verts(D, "top:trench", "top"); Ct = np.array([0.0, 0.0, -0.009]); ys = (0.400, 0.303)
        for nm, a0, par in (("FL", 30, "leftLowerLeg"), ("SL", 90, "leftLowerLeg"), ("HL", 150, "leftKneeHalf"), ("HR", 210, "rightKneeHalf"), ("SR", 270, "rightLowerLeg"), ("FR", 330, "rightLowerLeg")):
            CH.append(Chain("swTrench" + nm, "trench", "top:trench", par, [ring(v, Ct, a0, 30, y, 0.03) for y in ys], slot="top", sect=(Ct, a0, 30, 22), ramp=(0.0, 0.08)))
    # ---- long skirt (M2b): under the knee its cloth belongs to the shins (bottoms2.longskirt). Four chains of one piece each, in front of and behind each shin, hanging
    # from that shin at knee height: at rest a panel runs along its own shin, so the shin cannot come through it (the tip is kept off the shin's capsule), a lifted
    # knee carries the front panels and a kicked-up shin the back ones. They come LAST, so every joint and spring that was there keeps its number. Each chain
    # holds a wide part of the round (the left ones meet at the left side and reach past the middle in front and behind, as far as the left shin has a share).
    if have("bottom:longskirt"):
        import bottoms2
        v = verts(D, "bottom:longskirt", "bottom"); Cs = np.array([0.0, 0.0, -0.009])
        for nm, a0, s0, par in (("FL", 42, 25, "leftLowerLeg"), ("BL", 145, 162, "leftLowerLeg"), ("BR", 215, 198, "rightLowerLeg"), ("FR", 318, 335, "rightLowerLeg")):
            CH.append(Chain("swMaxi" + nm, "maxi", "bottom:longskirt", par, [ring(v, Cs, a0, 20, y, 0.03) for y in bottoms2.MAXI_Y], slot=("bottom", "bottom2"), sect=(Cs, s0, 68.5, 42), ramp=(0.0, 0.035)))
    # ---- robe: six short ones from the knee to the hem, each from the lower leg that carries the place (one bone each: the cloth below the knee swings as a flap).
    # After the long skirt's: no joint or spring of before changes its number
    if have("outfit:robe"):
        v = verts(D, "outfit:robe", "outfit"); v = v[v[:, 1] < 0.70]; Cs = np.array([0.0, 0.0, 0.004])
        for nm, a0, par in (("FL", 30, "left"), ("SL", 90, "left"), ("BL", 150, "left"), ("BR", 210, "right"), ("SR", 270, "right"), ("FR", 330, "right")):
            CH.append(Chain("swRobe" + nm, "robe", "outfit:robe", par + "LowerLeg", [ring(v, Cs, a0, 30, y, 0.04) for y in (0.375, 0.110)], sect=(Cs, a0, 30, 22), ramp=(0.0, 0.18)))
    return CH

def extend(R, CH):
    """the chain joints go to the END of the rig (so every index and every clip track stays what it was), identity turn, at the place that the modelled pose says"""
    from rig import Rig
    for c in CH:
        p = c.parent; Rp = R.R[p]; Mp = R.M[p]; prev = p
        for j, n in enumerate(c.joints):
            R.J[n] = (prev, (R.rest[R.idx[p]] + Rp.T @ (c.pts[j] - Mp)).astype(F32)); prev = n
    gear2.extend(R)                                                                 # the satchel's ball for the cape (no sway joint)
    R.names = list(R.J); R.idx = {n: i for i, n in enumerate(R.names)}
    R.parent = [R.idx[R.J[n][0]] if R.J[n][0] else -1 for n in R.names]; R.rest = np.stack([R.J[n][1] for n in R.names])
    P = R.model_pose(); R.model = R.fk(P, R.drop); R.M = {n: R.model[i][:3, 3] for n, i in R.idx.items()}; R.R = {n: R.model[i][:3, :3] for n, i in R.idx.items()}

def near_line(p, pts, arc):
    """distance of points to the polyline and how far along it (the first piece reaches back past the start, the last one is cut at the end)"""
    best = np.full(len(p), np.inf); al = np.zeros(len(p))
    for j in range(len(pts) - 1):
        d = pts[j + 1] - pts[j]; L = np.linalg.norm(d); t = (p - pts[j]) @ d / (L * L)
        tc = np.clip(t, 0 if j else -1e9, 1); dist = np.linalg.norm(p - (pts[j] + tc[:, None] * d), axis=1); k = dist < best
        best = np.where(k, dist, best); al = np.where(k, arc[j] + tc * L, al)
    return best, al

def share(c, v, head):
    """(n,) how much of the parent's weight goes to the chain, (n, bones) how it is divided between the chain's bones"""
    n = len(v); g = np.ones(n)
    if c.sect: C, a0, hw, f = c.sect; g = g * step(hw + f, hw - f, np.abs(dazim(azim(v, C), a0)))
    d, al = near_line(v, c.pts, c.arc)
    if c.near: g = g * step(c.near[1], c.near[0], d)
    if c.side: g = g * step(0.0, 0.02, v[:, 0] * c.side)
    if c.out: g = g * step(c.out[0], c.out[1], head.skull(v.astype(np.float32)))
    if c.own is not None: k, al = c.own(v); g = g * k
    g = g * step(c.ramp[0], c.ramp[1], al)
    a = np.minimum(al, c.arc[-1]); C_ = [np.ones(n)]
    for i in range(1, c.nb):
        h = 0.42 * min(c.seg[i - 1], c.seg[i]); C_.append(step(c.arc[i] - h, c.arc[i] + h, a))
    C_.append(np.zeros(n)); return g, np.stack([C_[i] - C_[i + 1] for i in range(c.nb)], 1)

def three(L):
    """the shares of chains of two bones that lie side by side, on three bones where two of them meet, not on four: the square (which chain, which bone) is
    cut into two triangles, so the shares stay as even from point to point and nothing has to be dropped later"""
    G = np.stack([g for _, g, _ in L], 1); n = np.arange(len(G)); low = (G * np.stack([k[:, 1] for _, _, k in L], 1)).sum(1) / np.maximum(G.sum(1), 1e-9)
    i = (G > 0).argmax(1); j = np.minimum(i + 1, G.shape[1] - 1); a, b = G[n, i], np.where(j > i, G[n, j], 0.0); t = b / np.maximum(a + b, 1e-9); up = t + low <= 1
    X = np.zeros(G.shape + (2,)); X[n, j, 0] = np.where(up, t, 1 - low); X[n, j, 1] = np.where(up, 0, t + low - 1); X[n, i, 0] += np.where(up, 1 - t - low, 0); X[n, i, 1] += np.where(up, low, 1 - t)
    X *= G.sum(1)[:, None, None]; return [(c, X[:, q].sum(1), X[:, q] / np.maximum(X[:, q].sum(1), 1e-9)[:, None]) for q, (c, _, _) in enumerate(L)]

def apply(R, B, D, CH):
    """the weights: every chain takes its share of the parent's weight. Rows with more than four influences give the smallest chain bones back to the parent."""
    n = len(R.names)
    for s in D["subs"]:
        part = s["item"].split("/")[0]; mine = [c for c in CH if part in c.parts and (c.slot is None or c.slot == s["slot"] or isinstance(c.slot, tuple) and s["slot"] in c.slot)]      # M2b: a chain may name several slots (the long skirt's cloth, not the shins it brings)
        if part.startswith("outfit:") and s["item"].endswith("/legs"): mine = []          # a costume's zone "legs" (breeches under a coat) stays with the legs
        w = s["w"]
        if w.shape[1] < n: w = np.pad(w, ((0, 0), (0, n - w.shape[1])))
        s["w"] = w
        if not mine: continue
        w0 = w.copy(); v = s["v"].astype(np.float64); G = {}
        for c in mine:
            g, k = share(c, v, B.head)
            if s.get("inner") and c.sect: g = g * step(INNER[0], INNER[1], np.hypot(v[:, 0] - c.sect[0][0], v[:, 2] - c.sect[0][2]))
            G.setdefault(c.parent, []).append((c, g, k))
            for a in c.also: mv = (g * w0[:, R.idx[a]]).astype(F32); w0[:, R.idx[c.parent]] += mv; w0[:, R.idx[a]] -= mv; w[:, R.idx[c.parent]] += mv; w[:, R.idx[a]] -= mv
        for par, L in G.items():
            tot = np.maximum(sum(g for _, g, _ in L), 1.0); p = R.idx[par]
            if part in HOLD and L[0][0].nb == 2: L = three(L)
            for c, g, k in L:
                sh = (g / tot * w0[:, p] * HOLD.get(part, 1.0)).astype(F32); w[:, p] -= sh
                for i, b in enumerate(c.bones): w[:, R.idx[b]] += sh * k[:, i].astype(F32)
        if part in EVEN:                                                           # (a costume's wide cloth) the fifth weight off all of them: the four that stay change evenly from point to point
            f = np.sort(w, 1)[:, -5]; w[:] = np.maximum(w - f[:, None], 0.0); w /= w.sum(1, keepdims=True)
        cols = [R.idx[b] for c in mine for b in c.bones]; pcol = np.array([R.idx[c.parent] for c in mine for b in c.bones]); cols = np.array(cols)
        if any(c.own is not None for c in mine): w[w < 1e-5] = 0                        # a cape's chains take the parent's whole weight: what rounding leaves of it is no fifth influence (it cost a point beside a joint up to a quarter of its chain, given back to the chest: the cloth tore there)
        for _ in range(8):
            rows = np.nonzero((w > 0).sum(1) > 4)[0]
            if not len(rows): break
            sub = np.where(w[np.ix_(rows, cols)] > 0, w[np.ix_(rows, cols)], np.inf); j = sub.argmin(1)
            w[rows, pcol[j]] += w[rows, cols[j]]; w[rows, cols[j]] = 0
        w[w < 1e-6] = 0

# ---------------------------------------------------------------- the data for the solver
# colliders (node, shape, a, b, radius) in the modelled pose, metres; capsules run a -> b. They are the figure's core, a little inside its skin, so that
# a joint at rest (a hair strand lies a little off the skin) is outside every collider of its spring by more than its hit radius (checked in verify).
BIB = 0.0015
def bib(CH, M):
    """what the scarf's two ends lie on: behind each end a capsule of its own, as wide as half the chest, fitted so that every joint of the end lies BIB to about 4 mm in front of it as it is
    modelled. An end is modelled just over the cloth of the thickest top, so there is no way back for it: two level capsules a little over the skin, the same for both bodies, left 13 to 39 (a)
    and 25 to 45 mm (b) of it. Gravity took all of that in a figure that stands still, and on body b both ends hung inside a puffer, a vest, a cardigan, a jacket and a hoodie (m2; check.py
    over_tops, now with the springs settled). One upright pair in the middle of the chest was not enough: the ends slid off its round sides and still sank up to 24 mm."""
    r = 0.080; out = []; dist = lambda p, a, b: np.linalg.norm(p - a - np.clip(((p - a) * (b - a)).sum(-1) / ((b - a) ** 2).sum(-1), 0, 1)[..., None] * (b - a), axis=-1); Z = np.arange(-20, 120) / 1000.0
    for c in (c for c in CH if c.kind == "scarf"):
        J = [(np.array(M(n), np.float64), h + r + BIB) for n, h in list(zip(c.joints, values("scarf", len(c.joints))[3]))[1:]]; x = np.mean([p[0] for p, _ in J]); best = None
        za, zb = np.meshgrid(Z, Z, indexing="ij"); at = lambda y, z: np.stack([np.full_like(z, x), np.full_like(z, y), z], -1)
        for i in range(98, 107):                              # the capsule's upper and lower end, every centimetre, and how far forward each lies, every millimetre
            for k in range(90, i - 2):
                a, b = at(i / 100.0, za), at(k / 100.0, zb); g = np.stack([dist(p, a, b) - h for p, h in J], -1); w = np.where(g.min(-1) >= 0, g.max(-1), 9.0); m = np.unravel_index(w.argmin(), w.shape)
                if best is None or w[m] < best[0] - 1e-9: best = (w[m], a[m], b[m])
        out.append(("chest", "capsule", best[1], best[2], r))
    return out or [("chest", "capsule", (m * 0.045, 1.02, 0.03), (m * 0.045, 0.94, 0.03), r) for m in (1, -1)]
PADS = {"legs": THIGH_PAD, "gown": GOWN_PAD, "coat": COAT_PAD, "legs-wide": WIDE_PAD}       # by group: how far its thigh capsules reach past the skin on purpose
def colliders(R, B, CH=()):
    C = np.array(B.head.C, np.float64); M = {n: np.array(R.M[n], np.float64) for n in ("leftUpperLeg", "leftLowerLeg", "leftFoot", "rightUpperLeg", "rightLowerLeg", "rightFoot")}
    G = {"head": [("head", "sphere", C, None, 0.165), ("head", "sphere", (0, 1.345, 0.0), None, 0.110), ("neck", "capsule", (0, 1.16, -0.04), (0, 1.25, -0.035), 0.050)],
         "torso": [("upperChest", "capsule", (-0.07, 1.08, -0.025), (0.07, 1.08, -0.025), 0.075), ("chest", "capsule", (-0.02, 0.94, 0.0), (0.02, 0.94, 0.0), 0.085),
                   ("hips", "capsule", (-0.04, 0.74, -0.015), (0.04, 0.74, -0.015), 0.100)],
         # the scarf only: the chest its ends lie on, fitted to the ends as they are modelled (bib)
         "puffer": bib(CH, lambda n: R.M[n]),
         # the skirt's own (no other chain has the legs): the thighs are THIGH_PAD fatter than the skin, because the skirt is modelled tight on them at the
         # sides and only the chains' joints collide, not the cloth between them (a run's lifted thigh comes through a hem that is pushed less)
         "legs": [(sd + "UpperLeg", "capsule", M[sd + "UpperLeg"], M[sd + "LowerLeg"], 0.045 + THIGH_PAD) for sd in ("left", "right")] + [(sd + "LowerLeg", "capsule", M[sd + "LowerLeg"], M[sd + "Foot"], 0.040) for sd in ("left", "right")] \
                 + [(sd + "LowerLeg", "capsule", M[sd + "LowerLeg"], M[sd + "LowerLeg"] + 0.25 * (M[sd + "Foot"] - M[sd + "LowerLeg"]), KNEE_R) for sd in ("left", "right")]}   # M1c: the knee a ball of its own (a raised knee came through the hem in the leave/arrive kicks and in a stumble)
    # merge 2: the coat and the poncho keep the legs they were made with (lane C: COAT_PAD past the skin, no fat knee). They hang clear of the knee or lie on
    # it by their own weights; on the skirt's fat legs the coat's hem chains began inside the knee (body b) and its skirt part was held off the thighs
    G["coat"] = [(n, k, a, b, 0.045 + COAT_PAD if n.endswith("UpperLeg") else r) for n, k, a, b, r in G["legs"][:4]]
    G.update(gear2.colliders(R, B))
    # the long skirt's own (M2b): thighs MAXI_PAD over the skin, shins, knees; and the floor, two long capsules of the greatest radius the engine reads (2 m) that
    # lie under it along and across the figure, on the rig's root (None: it does not move with the hips), so that a sitting figure's skirt lies on the floor.
    # LAST, as its chains are: no collider of before changes its number
    G["maxi"] = [(sd + "UpperLeg", "capsule", M[sd + "UpperLeg"], M[sd + "LowerLeg"], 0.045 + MAXI_PAD) for sd in ("left", "right")] + [(sd + "LowerLeg", "capsule", M[sd + "LowerLeg"], M[sd + "Foot"], 0.048) for sd in ("left", "right")] \
              + [(sd + "LowerLeg", "capsule", M[sd + "LowerLeg"], M[sd + "LowerLeg"] + 0.25 * (M[sd + "Foot"] - M[sd + "LowerLeg"]), KNEE_R) for sd in ("left", "right")] \
              + [(None, "capsule", (0, MAXI_FLOOR - 2.0, -1.2), (0, MAXI_FLOOR - 2.0, 1.2), 2.0), (None, "capsule", (-1.2, MAXI_FLOOR - 2.0, 0), (1.2, MAXI_FLOOR - 2.0, 0), 2.0)]
    # a robe's own (ROBES): the skirt's legs with wider thighs; in the file only when such a costume is
    if any(n in ROBES for c in CH for n in c.parts):
        G["legs-wide"] = [(n, k, a, b, 0.045 + WIDE_PAD if n.endswith("UpperLeg") else r) for n, k, a, b, r in G["legs"]]
    # the dress' and the coat's thighs (GOWNS), beside the skirt's legs, whose shins and knees they keep: the thinner thighs of those lie inside them
    if any(n in GOWNS for c in CH for n in c.parts):
        G["gown"] = [(n, k, a, b, 0.045 + GOWN_PAD) for n, k, a, b, r in G["legs"][:2]]
    return {g: [(n, k, np.asarray(a, np.float64), None if b is None else np.asarray(b, np.float64), r) for n, k, a, b, r in L] for g, L in G.items()}
# A hat is not a collider here: the bun and the puffs (group "head" only) are collided with the head spheres, which a hat is bigger than. The engine should
# turn the springs of swBun* and swPuff* off (rest pose) while a hat:* item is worn, or they swing through the hat; the tail and the braid hang below the hat's rim and need nothing.
GROUPS = {"long": ("head", "torso"), "tail": ("head", "torso"), "bun": ("head",), "puff": ("head",), "bob": ("head", "torso"), "braid": ("head", "torso"), "waves": ("head", "torso"), "scarf": ("torso", "puffer", "head"), "skirt": ("torso", "legs"), "string": ("torso",), "poncho": ("torso", "coat"), "trench": ("torso", "coat"), "maxi": ("maxi",), "robe": ("legs-wide",), "gown": ("torso", "legs", "gown")}

GROUPS.update(gear2.GROUPS)

def seg_dist(p, a, b):
    if b is None: return float(np.linalg.norm(p - a))
    d = b - a; t = np.clip((p - a) @ d / (d @ d), 0, 1); return float(np.linalg.norm(p - (a + t * d)))
def values(kind, n):
    return [[float(np.interp(i / max(n - 1, 1), np.linspace(0, 1, len(k)), k)) for i in range(n)] for k in KIND[kind]]          # two values: root and tip; more: spread evenly along the chain

def data(R, B, CH, check=True):
    """(VRMC_springBone, part -> spring indices). Node of joint j = its rig index + 1 (node 0 is the rig). Joint values run from the root to the tip."""
    CO = colliders(R, B, CH); cols, groups, gi = [], [], {}
    for g, L in CO.items():
        ids = []
        for n, k, a, b, r in L:
            Rn, Mn = (np.eye(3), np.zeros(3)) if n is None else (np.array(R.R[n], np.float64), np.array(R.M[n], np.float64)); la = Rn.T @ (a - Mn)      # a bone None: the figure's root, node 0 (gear2.py's floor)
            shape = {"sphere": {"offset": [round(float(x), 4) for x in la], "radius": r}} if k == "sphere" else {"capsule": {"offset": [round(float(x), 4) for x in la], "radius": r, "tail": [round(float(x), 4) for x in Rn.T @ (b - Mn)]}}
            cols.append({"node": 0 if n is None else R.idx[n] + 1, "shape": shape}); ids.append(len(cols) - 1)
        groups.append({"name": g, "colliders": ids}); gi[g] = len(groups) - 1
    springs, part = [], {}
    # (chain, kind, name, the parts that hang on it): the costumes on the skirt's bones last, as springs of their own
    own = [(c, c.kind, c.name, [n for n in c.parts if n not in GOWNS]) for c in CH] + [(c, "gown", c.name.replace("Skirt", "Gown"), [n for n in c.parts if n in GOWNS]) for c in CH]
    for c, kind, name, parts in own:
        if not parts: continue
        st, dr, gr, hit = values(kind, len(c.joints))
        if check:                                                               # a joint at rest must lie clear of its colliders by its hit radius
            for j, n in enumerate(c.joints[1:], 1):                           # (the first joint is the pivot and does not move)
                p = np.array(R.M[n], np.float64)
                for g in GROUPS[kind]:
                    for cn, k, a, b, r in CO[g]:
                        # the skirt's thighs are THIGH_PAD fatter than the skin on purpose (PADS: the coat's and the robe's too): at rest they are taken at the skin
                        slack = seg_dist(p, a, b) - (r - (PADS.get(g, 0.0) if (cn or "").endswith("UpperLeg") else 0.0)) - hit[j]
                        if slack < 0: raise SystemExit("sway: %s joint %d is %.4f inside a collider of %s (%s)" % (name, j, -slack, g, cn))
        springs.append({"name": name, "joints": [{"node": R.idx[n] + 1, "hitRadius": round(hit[j], 4), "stiffness": round(st[j], 3), "gravityPower": round(gr[j], 3), "gravityDir": GRAVITY, "dragForce": round(dr[j], 3)}
                                                    for j, n in enumerate(c.joints)], "colliderGroups": [gi[g] for g in GROUPS[kind]]})
        for n in parts: part.setdefault(n, []).append(len(springs) - 1)
    return {"specVersion": "1.0", "colliders": cols, "colliderGroups": groups, "springs": springs}, part

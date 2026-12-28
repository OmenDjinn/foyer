# Numbers about the finished files: structure, weights, proportions on the mesh, triangles of every outfit, every clip against floor, slide, ends,
# picture and other parts of the body, the outline of the chest, trousers against the tops' lower edges, socks, the long coat over moving legs; and of every costume: can
# one look into it (holes), does its cloth stay above the floor (floor), is its shape the one that was looked at (shape, costumes.json). (measure.py looks at pictures: light, eyes, heads.)
# python3 check.py [directory [fig avatar-a avatar-b]] [only=clips,frames,through,...] [clips=names, for through, holes and floor] [write=shape: costumes.json anew]      (plain Python + numpy; no Blender, no renderer)
import sys, json, struct, os, io, itertools, contextlib, multiprocessing, numpy as np
import presets
sys.dont_write_bytecode = True; sys.path.append(os.path.join(presets.H, "blender"))
from sway import PADS   # by group of colliders: how much fatter than the skin its thigh capsules are (the skirt's; the coat's and the poncho's; the robe's); blender/sway.py says why
ARG = [a for a in sys.argv[1:] if "=" not in a]; ONLY, CLIPS = (([a[6 if k == "clips=" else 5:].split(",") for a in sys.argv[1:] if a.startswith(k)] + [None])[0] for k in ("only=", "clips="))
WRITE = "write=shape" in sys.argv; ONLY = ["shape"] if WRITE else ONLY; D_ = ARG[0] if ARG else os.path.join(presets.H, "out"); NAMES = ARG[1:] or ["fig", "avatar-a", "avatar-b"]; BAD = []
T = {5121: np.uint8, 5122: np.int16, 5123: np.uint16, 5125: np.uint32, 5126: np.float32}; K = {"SCALAR": 1, "VEC2": 2, "VEC3": 3, "VEC4": 4, "MAT4": 16}
def qm(q):
    x, y, z, w = q; return np.array([[1 - 2 * (y * y + z * z), 2 * (x * y - z * w), 2 * (x * z + y * w)], [2 * (x * y + z * w), 1 - 2 * (x * x + z * z), 2 * (y * z - x * w)], [2 * (x * z - y * w), 2 * (y * z + x * w), 1 - 2 * (x * x + y * y)]])
def say(ok, text):
    print("  %s %s" % ("ok " if ok else "BAD", text))
    if not ok: BAD.append(text)
JOBS = []; HANDS = max(2, min(6, (os.cpu_count() or 4) // 2))      # what each() has to do, and in how many processes
def job(i):
    BAD.clear(); o = io.StringIO()
    with contextlib.redirect_stdout(o): JOBS[i][0](*JOBS[i][1], **JOBS[i][2])
    return o.getvalue(), list(BAD)
def each(calls):
    """many slow calls (function, what it is given, and by name) side by side; what they say comes out in the order of the calls, as if they had run one after the other"""
    JOBS[:] = calls
    with multiprocessing.get_context("fork").Pool(HANDS) as p:
        for text, bad in p.imap(job, range(len(JOBS))): print(text, end="", flush=True); BAD.extend(bad)
class File:
    def __init__(s, path):
        s.path = path; d = open(path, "rb").read(); s.size = len(d); n = struct.unpack_from("<I", d, 12)[0]; s.J = json.loads(d[20:20 + n]); s.B = d[20 + n + 8:]; J = s.J; s.N = J["nodes"]
        s.par = {c: i for i, x in enumerate(s.N) for c in x.get("children", [])}; s.name = [x["name"] for x in s.N]; s.lco = J["extensions"]["LCO_avatar"]; s.jo = J["skins"][0]["joints"]
        s.ibm = s.acc(J["skins"][0]["inverseBindMatrices"]).reshape(-1, 4, 4).transpose(0, 2, 1); s.A = {a["name"]: a for a in J["animations"]}; s.ACC = {}
        for a in J["animations"]:
            for x in a["samplers"]:
                for k in (x["input"], x["output"]): s.ACC[k] = s.acc(k)
        s.M = {}
        for x in s.N:
            if "mesh" in x:
                for p in J["meshes"][x["mesh"]]["primitives"]: a = p["attributes"]; mt = J["materials"][p["material"]]; s.M.setdefault(x["name"], []).append(dict(v=s.acc(a["POSITION"]), n=s.acc(a["NORMAL"]), w=s.acc(a["WEIGHTS_0"]), j=s.acc(a["JOINTS_0"]).astype(int), t=s.acc(p["indices"]).astype(int).reshape(-1, 3), slot=mt.get("extras", {}).get("slot", ""), mat=mt["name"], a=a))
    def acc(s, i):
        a = s.J["accessors"][i]; v = s.J["bufferViews"][a["bufferView"]]; t, k = T[a["componentType"]], K[a["type"]]; x = np.frombuffer(s.B, t, a["count"] * k, v.get("byteOffset", 0) + a.get("byteOffset", 0)).reshape(a["count"], k); return x.astype(np.float64) / np.iinfo(t).max if a.get("normalized") else x.astype(np.float64)
    def length(s, c): return max(s.ACC[x["input"]].max() for x in s.A[c]["samplers"])
    def pose(s, c, t, hold=None):
        L = {i: [np.array(x.get("translation", (0, 0, 0)), float), np.array(x.get("rotation", (0, 0, 0, 1)), float)] for i, x in enumerate(s.N)}; A = s.A[c]
        for ch in A["channels"]:
            x = A["samplers"][ch["sampler"]]; ti, v = s.ACC[x["input"]].ravel(), s.ACC[x["output"]]; k = min(max(np.searchsorted(ti, t, side="right") - 1, 0), len(ti) - 1); m = min(k + 1, len(ti) - 1); f = 0 if m == k else np.clip((t - ti[k]) / (ti[m] - ti[k]), 0, 1); q = v[k] + (v[m] - v[k]) * f
            if ch["target"]["path"] == "rotation": L[ch["target"]["node"]][1] = q / np.linalg.norm(q)
            else: L[ch["target"]["node"]][0] = q
        if hold: a, o, g, up = hold["clips"].get(c, hold["usual"]); k = np.clip(min(t, s.length(c) - t) / 0.25, 0, 1); s.held(L, hold, (a, o, g, up * k * k * (3 - 2 * k)))      # the arm goes up after the clip began and is down again when it ends (hold.rs, LIFT)
        return L
    def held(s, L, hold, share):
        """what a thing in the hand does with the arms, over the clip: as crates/lco-avatar/src/hold.rs"""
        for k, w in (("arm", share[0]), ("other", share[1]), ("grip", share[2])):
            for i, *q in hold.get(k, []) if w > 0 else []: r = L[i][1]; q = np.array(q[:4]) + ((np.array(q[4:]) - np.array(q[:4])) * share[3] if len(q) > 4 else 0); q = q / np.linalg.norm(q); q = q * (1 if r @ np.array(q) >= 0 else -1); r = r + (q - r) * w; L[i][1] = r / np.linalg.norm(r)
    def world(s, L):
        W = {}
        def g(i):
            if i not in W: m = np.eye(4); m[:3, :3] = qm(L[i][1]); m[:3, 3] = L[i][0]; W[i] = g(s.par[i]) @ m if i in s.par else m
            return W[i]
        return [g(i) for i in range(len(s.N))]
    def palette(s, c, t, hold=None): W = s.world(s.pose(c, t, hold)); return np.stack([W[j] @ s.ibm[k] for k, j in enumerate(s.jo)])
    def settled(s, c, t, part, steps=60):
        """the palette of a pose (clip and second; clip None: as the figure is modelled) after the part's spring chains have hung by themselves for a second: what a still shows, and the first picture of a
        figure that moves. The same step as crates/lco-avatar/src/spring.rs, Springs::pass: stiffness towards the pose, gravity, drag, out of the colliders, the length kept"""
        L = {i: [np.array(x.get("translation", (0, 0, 0)), float), np.array(x.get("rotation", (0, 0, 0, 1)), float)] for i, x in enumerate(s.N)} if c is None else s.pose(c, t); W = s.world(L); S = s.J["extensions"]["VRMC_springBone"]; dt = 1 / 60; at = lambda m, x: m[:3, :3] @ np.array(x) + m[:3, 3]
        unit = lambda v: v / max(np.linalg.norm(v), 1e-9); out = {}
        for sp in (S["springs"][i] for i in s.lco["springs"].get(part, ())):
            jt = sp["joints"]; no = [j["node"] for j in jt]; hits = []
            for g in sp["colliderGroups"]:
                for ci in S["colliderGroups"][g]["colliders"]: C = S["colliders"][ci]; k, d = next(iter(C["shape"].items())); a = at(W[C["node"]], d["offset"]); hits.append((a, at(W[C["node"]], d["tail"]) - a if k == "capsule" else np.zeros(3), d["radius"]))
            cur = [W[n][:3, 3].copy() for n in no[1:]]; prev = [x.copy() for x in cur]
            for _ in range(steps):
                M = W[s.par[no[0]]]
                for i in range(len(no) - 1):
                    t_, r_ = L[no[i]]; m = np.eye(4); m[:3, :3] = qm(r_); m[:3, 3] = t_; m = M @ m; pos = m[:3, 3]; rest = at(m, L[no[i + 1]][0]); n = np.linalg.norm(rest - pos); d0 = (rest - pos) / n
                    x = cur[i] + (cur[i] - prev[i]) * (1 - jt[i]["dragForce"]) + d0 * jt[i]["stiffness"] * dt + np.array(jt[i]["gravityDir"]) * jt[i]["gravityPower"] * dt; x = pos + unit(x - pos) * n
                    for a, ab, r in hits:
                        q = a + ab * (np.clip((x - a) @ ab / (ab @ ab), 0, 1) if ab @ ab > 1e-12 else 0); v = x - q; reach = r + jt[i]["hitRadius"]
                        if v @ v < reach * reach: x = pos + unit(q + unit(v) * reach - pos) * n
                    prev[i], cur[i] = cur[i], x; e = (x - pos) / n; ax = np.cross(d0, e); si, co = np.linalg.norm(ax), d0 @ e; X = np.array([[0, -ax[2], ax[1]], [ax[2], 0, -ax[0]], [-ax[1], ax[0], 0]]); T_ = np.eye(3) + X + X @ X * ((1 - co) / si ** 2 if si > 1e-9 else 0.5); M = m.copy(); M[:3, :3] = T_ @ m[:3, :3]; out[no[i]] = M
                tip = np.eye(4); tip[:3, :3] = qm(L[no[-1]][1]); tip[:3, 3] = L[no[-1]][0]; out[no[-1]] = M @ tip
        W = [out.get(i, m) for i, m in enumerate(W)]; return np.stack([W[j] @ s.ibm[k] for k, j in enumerate(s.jo)])
    def skin(s, p, P, on=None):
        v, w, j = (p[k] if on is None else p[k][on] for k in ("v", "w", "j")); m = np.einsum("vk,vkij->vij", w, P[j]); return np.einsum("vij,vj->vi", m[:, :3, :3], v) + m[:, :3, 3]
    def worn(s, outfit):
        """names of the meshes that are drawn with an outfit, as the renderer does it"""
        pa = s.lco["parts"]; hides = {z for o in outfit for z in pa[o]["hides"]}; out = []
        for n in s.M:
            item, _, piece = n.partition("/"); kind = item.split(":")[0]
            if n in hides or (piece and kind + "/" + piece in hides) or (item in pa and item not in outfit): continue
            out.append(n)
        return out
# bones: the pin is the renderer's own limit (limits.rs JOINTS, 256: what a file may hold at most). It was a number a little over what the file held, raised with every garment (192, 200); all lanes together (the striped scarf, the cape, the prop in the hand, the poncho and the trench coat) hold about 213
def structure(f):
    J = f.J; tri = sum(len(p["t"]) for ps in f.M.values() for p in ps); ver = sum(len(p["v"]) for ps in f.M.values() for p in ps); vrm = J["extensions"]["VRMC_vrm"]; hb = vrm["humanoid"]["humanBones"]
    need = "hips spine head leftUpperArm leftLowerArm leftHand rightUpperArm rightLowerArm rightHand leftUpperLeg leftLowerLeg leftFoot rightUpperLeg rightLowerLeg rightFoot".split()
    print("%s: %d bytes, %d meshes, %d materials, %d pictures, %d vertices, %d triangles in all, %d bones, %d expressions, build %s" % (os.path.basename(f.path), f.size, len(J["meshes"]), len(J["materials"]), len(J["images"]), ver, tri, len(f.jo), sum(len(x) for x in vrm["expressions"].values()), f.lco["build"]))
    say(len(f.jo) <= 256, "bones %d <= 256" % len(f.jo)); say(not [b for b in need if b not in hb], "all bones VRM needs")
    ww = max(np.abs(p["w"].sum(1) - 1).max() for ps in f.M.values() for p in ps); nn = max(np.abs(np.linalg.norm(p["n"], axis=1) - 1).max() for ps in f.M.values() for p in ps); bad = sum(int((p["t"] >= len(p["v"])).sum() + (p["j"] >= len(f.jo)).sum() + (~np.isfinite(p["v"])).sum()) for ps in f.M.values() for p in ps)
    say(ww < 0.005 and nn < 0.005 and bad == 0, "weights sum to 1 within %.4f, normals to 1 within %.4f, bad numbers %d" % (ww, nn, bad))
    sz = []
    for im in J["images"]: v = J["bufferViews"][im["bufferView"]]; b = f.B[v.get("byteOffset", 0):]; sz.append(struct.unpack(">II", b[16:24]))
    say(max(max(x) for x in sz) <= 1024, "pictures at most 1024: %s" % sz)
    if "VRMC_springBone" in J["extensions"]: springs(f)

def settled(f, L, part, steps=60):
    """the pose L with the spring chains of one part where they come to rest, as the engine does it (crates/lco-avatar/src/spring.rs: the same step, the same order, 60 steps from
    the pose). A check of a hanging part against what is under it means nothing in the modelled pose: the scarf's ends come in by up to 2 cm once they hang"""
    S = f.J["extensions"]["VRMC_springBone"]; W = f.world(L); L = {i: [x[0].copy(), x[1].copy()] for i, x in L.items()}; dt = 1 / 60; CO = []
    un = lambda v: v / max(np.linalg.norm(v), 1e-12)
    for c in S["colliders"]: k, d = next(iter(c["shape"].items())); m = W[c["node"]]; a = m[:3, :3] @ np.array(d["offset"]) + m[:3, 3]; CO.append((a, (m[:3, :3] @ np.array(d["tail"]) + m[:3, 3] if k == "capsule" else a) - a, d["radius"]))
    def arc(a, b): q = np.append(np.cross(a, b), 1 + a @ b); return q / np.linalg.norm(q)
    for i in f.lco["springs"].get(part, []):
        sp = S["springs"][i]; J = sp["joints"]; hit = [CO[c] for g in sp["colliderGroups"] for c in S["colliderGroups"][g]["colliders"]]; cur = [W[j["node"]][:3, 3] for j in J[1:]]; prev = [x.copy() for x in cur]
        up = f.par[J[0]["node"]]; rot = [L[j["node"]][1] for j in J]
        for _ in range(steps):
            m = W[up]
            for k, j in enumerate(J[:-1]):
                b = np.eye(4); b[:3, :3] = qm(rot[k]); b[:3, 3] = L[j["node"]][0]; w = m @ b; pos = w[:3, 3]; d = w[:3, :3] @ L[J[k + 1]["node"]][0]; n = np.linalg.norm(d); d = d / n
                x = cur[k] + (cur[k] - prev[k]) * (1 - j["dragForce"]) + d * j["stiffness"] * dt + np.array(j["gravityDir"]) * j["gravityPower"] * dt; x = pos + un(x - pos) * n
                for a, ab, r in hit:
                    v = x - a - ab * np.clip((x - a) @ ab / max(ab @ ab, 1e-12), 0, 1); r += j["hitRadius"]
                    if np.linalg.norm(v) < r: x = pos + un(x - v + un(v) * r - pos) * n
                prev[k], cur[k] = cur[k], x; e = w[:3, :3].T @ un(x - pos); u = un(L[J[k + 1]["node"]][0]); b[:3, :3] = qm(rot[k]) @ qm(arc(u, e)); m = m @ b
                if _ == steps - 1: Q = b[:3, :3]; t = np.trace(Q); w_ = np.sqrt(max(1 + t, 1e-9)) / 2; L[j["node"]][1] = np.array([(Q[2, 1] - Q[1, 2]) / (4 * w_), (Q[0, 2] - Q[2, 0]) / (4 * w_), (Q[1, 0] - Q[0, 1]) / (4 * w_), w_])
    return L
def springs(f):
    """sway: the spring chains and colliders (VRMC_springBone 1.0), the part map, and what the weights and the clips do with them"""
    J = f.J; S = J["extensions"]["VRMC_springBone"]; M = f.lco["springs"]; sw = [i for i, n in enumerate(f.name) if n.startswith("sw")]; ns = len(S["springs"])
    say("VRMC_springBone" in J["extensionsUsed"] and S["specVersion"] == "1.0", "spring bone extension 1.0 listed in extensionsUsed")
    apart = lambda a, b: a == b or a.split(":")[0] == b.split(":")[0] or ("outfit" in (a.split(":")[0], b.split(":")[0]) and {a.split(":")[0], b.split(":")[0]} <= {"top", "bottom", "outfit"})      # never worn together: two of a kind, or a costume and the top or bottom whose place it takes
    hold = [[k for k, v in M.items() if i in v] for i in range(ns)]
    say(all(hold) and all(len(set(v)) == len(v) and set(v) <= set(range(ns)) for v in M.values()) and all(apart(a, b) for h in hold for a, b in itertools.combinations(h, 2)) and all(k in f.lco["parts"] for k in M), "part map: %d parts hold the %d springs, a spring belongs to one part or to parts of which only one is ever worn: %s" % (len(M), ns, {k: len(v) for k, v in M.items()}))
    turns = {k: {j["node"] for i in v for j in S["springs"][i]["joints"]} for k, v in M.items()}; clash = [(a, b) for a, b in itertools.combinations(M, 2) if turns[a] & turns[b] and not apart(a, b)]
    say(not clash, "no two parts that can be worn together turn the same sway joint (a costume takes the place of top and bottom): %s" % (clash or "none"))
    ok = all(all(f.par[j["node"]] == S["springs"][k]["joints"][i - 1]["node"] for i, j in enumerate(S["springs"][k]["joints"]) if i) for k in range(ns)) and {j["node"] for sp in S["springs"] for j in sp["joints"]} == set(sw)
    say(ok, "every spring is a chain of nodes, each hanging from the one before; together they are the %d sway joints" % len(sw))
    JN = [tuple(j["node"] for j in sp["joints"]) for sp in S["springs"]]; again = [i for i in range(ns) if any(set(JN[i]) & set(o) for o in JN[:i])]
    say(all(JN[i] in JN[:i] for i in again), "a spring on joints that an earlier one turns names all of that one's joints and no other (the app's reader takes only such a one): %d (%s)" % (len(again), ", ".join(S["springs"][i]["name"] for i in again) or "none"))
    say(not [a["name"] for a in J["animations"] for c in a["channels"] if c["target"]["node"] in sw], "no clip turns a sway joint")
    say(all(x not in J["extensions"]["VRMC_vrm"]["humanoid"]["humanBones"] for x in f.name if x.startswith("sw")), "sway joints are not humanoid bones")
    L = {i: [np.array(x.get("translation", (0, 0, 0)), float), np.array(x.get("rotation", (0, 0, 0, 1)), float)] for i, x in enumerate(f.N)}; W = f.world(L); worst = 9.0
    CO = []
    for c in S["colliders"]:
        sh = c["shape"]; k, d = next(iter(sh.items())); m = W[c["node"]]; a = m[:3, :3] @ np.array(d["offset"]) + m[:3, 3]; b = m[:3, :3] @ np.array(d["tail"]) + m[:3, 3] if k == "capsule" else None; CO.append((a, b, d["radius"]))
    for sp in S["springs"]:
        for jt in sp["joints"][1:]:
            p = W[jt["node"]][:3, 3]
            for g in sp["colliderGroups"]:
                fat = PADS.get(S["colliderGroups"][g].get("name"), 0.0)
                for ci in S["colliderGroups"][g]["colliders"]:
                    a, b, r = CO[ci]; q = a if b is None else a + np.clip((p - a) @ (b - a) / ((b - a) @ (b - a)), 0, 1) * (b - a)
                    # the thighs of the skirt, the coat and the robe are fatter than the skin on purpose (PADS, blender/sway.py): measured at the skin, the settle step does the rest
                    pad = fat if f.name[S["colliders"][ci]["node"]].endswith("UpperLeg") else 0.0
                    worst = min(worst, np.linalg.norm(p - q) - (r - pad) - jt["hitRadius"])
    say(worst > 0, "at rest every spring joint is outside its colliders by its hit radius, the skirt's thighs taken at the skin (least slack %.4f m)" % worst)
    # a small Verlet run of one chain each of the skirt, the dress, the hair, the long skirt and the robe: the pivot stays put, the lengths hold, the end settles back to rest
    for nm in ("swSkirtSL", "swGownSL", "swLongBack", "swMaxiFL", "swRobeSL"):
        k = [sp["name"] for sp in S["springs"]].index(nm) if nm in [sp["name"] for sp in S["springs"]] else None
        if k is None: continue
        sp = S["springs"][k]; P = np.array([W[j["node"]][:3, 3] for j in sp["joints"]]); rest = P.copy(); Ln = np.linalg.norm(np.diff(P, axis=0), axis=1); prev = P.copy(); dt = 1 / 60; far = 0.0; err = 0.0
        for t in range(240):
            pivot = rest[0] + (np.array([0.0, 0.0, 0.05]) * np.sin(t / 8.0) if t < 40 else 0)
            cur = P.copy()
            for i in range(1, len(P)):
                jt = sp["joints"][i]; v = (P[i] - prev[i]) * (1 - jt["dragForce"]); st = (rest[i] - rest[i - 1]); st = st / np.linalg.norm(st)
                nxt = P[i] + v + np.array(jt["gravityDir"]) * jt["gravityPower"] * 9.8 * dt * dt * 0.3 + (P[i - 1] + st * Ln[i - 1] - P[i]) * jt["stiffness"] * dt * 3
                P[i] = nxt
            P[0] = pivot
            for i in range(1, len(P)): d = P[i] - P[i - 1]; P[i] = P[i - 1] + d / np.linalg.norm(d) * Ln[i - 1]
            prev = cur; far = max(far, np.linalg.norm(P[-1] - rest[-1])); err = max(err, abs(np.linalg.norm(P[-1] - P[-2]) - Ln[-1]))
        say(far > 0.002 and err < 1e-9 and np.linalg.norm(P[-1] - rest[-1]) < 0.5 * far + 1e-6, "Verlet of %s: tip swings %.3f m when its pivot is shaken, lengths hold, settles back to %.4f m" % (nm, far, np.linalg.norm(P[-1] - rest[-1])))
def proportions(f, outfit, what):
    P = f.palette("idle", 0.0); V = {n: np.concatenate([f.skin(p, P) for p in f.M[n]]) for n in f.worn(outfit)}; top = max(v[:, 1].max() for v in V.values()); H = f.lco["height"]; hd = V["skin:head"]; face_ = hd[hd[:, 1] > 1.19]; chin = face_[(face_[:, 2] > 0.06) & (np.abs(face_[:, 0] - face_[:, 0].mean()) < 0.03), 1].min()
    crown = hd[:, 1].max(); tips = [V["skin:hands"][V["skin:hands"][:, 0] * m > 0][:, 1].min() for m in (1, -1)]; low = min(v[:, 1].min() for v in V.values())
    # the crotch: seen from the front, the highest place between the legs where nothing is
    lg = np.concatenate([f.skin(p, P)[p["t"]] for n in V if n.startswith("bottom") for p in f.M[n]]); best = 0.0
    for x in np.linspace(-0.06, 0.06, 61):
        a = lg[(lg[:, :, 0].min(1) <= x) & (lg[:, :, 0].max(1) >= x)]; ys = []
        for k in range(3):
            u, v = a[:, k], a[:, (k + 1) % 3]; m = (u[:, 0] - x) * (v[:, 0] - x) <= 0; q = np.clip((x - u[m, 0]) / np.where(np.abs(v[m, 0] - u[m, 0]) < 1e-9, 1, v[m, 0] - u[m, 0]), 0, 1); ys.append(u[m, 1] + (v[m, 1] - u[m, 1]) * q)
        ys = np.concatenate(ys)
        if len(ys) and ys.min() > 0.3: best = max(best, ys.min())
    ears = hd[(hd[:, 1] > 1.2), 0]; print("  %s: figure with hair %.3f m, crown %.3f, chin %.3f, crotch %.3f, fingertips %.3f and %.3f, lowest point %.4f, head %.3f wide, shoulders (sleeves over 1.0 m) %.3f" % (what, top, crown, chin, best, *tips, low, ears.max() - ears.min(), np.ptp(np.concatenate([v[(v[:, 1] > 1.0) & (v[:, 1] < 1.2), 0] for n, v in V.items() if n.startswith(("top", "skin:sh"))]))))
    fr = lambda y: (top - y) / top; c, t, h = fr(best), np.mean([fr(y) for y in tips]), (top - chin) / top
    say(abs(c - .63) <= .02, "crotch at %.3f of the height from the top (.63 +- .02)" % c); say(abs(t - .71) <= .02, "fingertips at %.3f (.71 +- .02)" % t); say(.27 <= h <= .3005, "head with hair %.4f of the height, without hair %.3f (.27 to .30)" % (h, (crown - chin) / crown))
ang = lambda a, b: 2 * np.degrees(np.arccos(min(1.0, abs(float(a @ b)))))
def ground(ex, t0, t1):
    """how far the figure gets over the ground between two moments of a clip that stays on the spot"""
    if "way" in ex: w = np.array(ex["way"]); return np.array([np.interp(t1, w[:, 0], w[:, 1]) - np.interp(t0, w[:, 0], w[:, 1]), 0, 0])
    return np.array([0, 0, ex.get("speed", 0.0) * (t1 - t0)])
def clips(f, outfit, pr=True):
    """every frame: nothing under the floor; a point of a sole that touches the floor in two frames does not move along it"""
    names = [n for n in f.worn(outfit) if n.startswith("shoes")]; sl = {}
    for c in f.A:
        if c == "model": continue
        L = f.length(c); fr = int(round(L * 30)); ex = f.A[c].get("extras", {}); prev = None; low = 9.0; worst = worst_turn = at = 0.0; pp = None
        for i in range(fr + 1):
            t = min(i / 30, L); po = f.pose(c, t); W = f.world(po); P = np.stack([W[j] @ f.ibm[k] for k, j in enumerate(f.jo)]); x = np.concatenate([f.skin(p, P) for n in names for p in f.M[n]]); low = min(low, x[:, 1].min())
            if pp is not None: worst_turn = max(worst_turn, max(ang(po[k][1], pp[k][1]) for k in po))
            pp = po
            if prev is not None:
                m = (x[:, 1] < 0.004) & (prev[:, 1] < 0.004)
                if m.any():
                    d = x[m] - prev[m] + ground(ex, (i - 1) / 30, i / 30); q = float(np.quantile(np.hypot(d[:, 0], d[:, 2]), 0.98))
                    if q > worst: worst, at = q, t
            prev = x
        sl[c] = (low, worst); moving = "way" in ex or "speed" in ex; lim = max(0.0055, 0.045 * ex.get("speed", 0.0) / 30) if moving else 0.0040; ok = low > -0.004 and worst < lim
        if pr and not (c.endswith("-m") and "way" not in ex): say(ok, "%-12s %.2f s: lowest point %+.1f mm, a sole on the floor moves at most %.1f mm a frame%s (at %.2f s), biggest turn of a bone in a frame %.0f deg" % (c, L, low * 1000, worst * 1000, " against the moving ground" if moving else "", at, worst_turn))
    return sl
def ends(f):
    """what a player relies on: a move begins and ends in the standing pose of its set, a loop closes, run > arrive and leave > run fit without a fade, names and times exist"""
    EX = {c: f.A[c].get("extras", {}) for c in f.A if c != "model"}; st = {"": f.pose("settle", 0.0), "m": f.pose("settle-m", 0.0)}; far = lambda a, b: (max(ang(a[k][1], b[k][1]) for k in a), 1000 * max(np.abs(a[k][0] - b[k][0]).max() for k in a))
    ex_names = {n for g in f.J["extensions"]["VRMC_vrm"]["expressions"].values() for n in g}; worst = {}
    def near(c, what, d, deg=0.35, mm=0.6):
        worst[what] = max(worst.get(what, (0, 0, "")), (d[0], d[1], c))
        if not (d[0] <= deg and d[1] <= mm): say(False, "%s: %s is %.2f deg and %.1f mm away" % (c, what, *d))
    def turned(po, deg): W = f.world(po); R = np.eye(4); a = np.radians(deg); R[0, 0] = R[2, 2] = np.cos(a); R[0, 2] = np.sin(a); R[2, 0] = -np.sin(a); return [R @ w for w in W]
    def same(c, what, A, B): A, B = [A[j] for j in f.jo], [B[j] for j in f.jo]; d = max(np.abs(a[:3, 3] - b[:3, 3]).max() for a, b in zip(A, B)) * 1000; g = max(np.degrees(np.arccos(np.clip((np.trace(a[:3, :3].T @ b[:3, :3]) - 1) / 2, -1, 1))) for a, b in zip(A, B)); near(c, what, (g, d), 1.2, 3.0)
    NEWC = ("clap", "point", "bow", "nod", "shake", "laugh", "dance", "doze", "startle", "sneeze", "stumble", "dizzy")      # moves with a face track and a mirrored twin
    say(all(c in EX and c + "-m" in EX and EX[c].get("faces") and EX[c + "-m"].get("set") == "m" for c in NEWC) and all(n in ex_names for n in ("half", "low", "sleepy", "dizzy")), "the %d moves with faces and the lid steps half / low / sleepy / dizzy are in, each move with its twin" % len(NEWC))
    say(EX["dance"]["loop"] and EX["doze"]["loop"] and not EX["clap"]["loop"] and all(EX[c].get("free", True) is False for c in ("clap", "point", "bow", "nod", "shake", "laugh", "dance", "doze", "startle", "dizzy")) and all("free" not in EX[c] for c in ("sneeze", "stumble")), "dance and doze loop; asked-for only: clap point bow nod shake laugh dance doze startle dizzy; the planner may pick sneeze and stumble")
    for c, ex in EX.items():
        L = f.length(c); s = ex.get("set", ""); a, b = f.pose(c, 0.0), f.pose(c, L)
        for t, n, d in ex.get("faces", []):
            if n not in ex_names or t + d > L + 0.35: say(False, "%s: face %s at %.2f for %.2f s" % (c, n, t, d))
        if ex.get("loop"): near(c, "end of a loop > its start", far(b, a), 0.2, 0.2)
        if ex.get("stand"): near(c, "a stand > the standing pose", far(a, st[s]), 17, 10)
        if c.startswith("arrive"): g = 90 * np.sign(ex["way"][0][1]); same(c, "run > arrive", f.world(a), turned(f.pose(ex["needs"], ex["at"]), -g)); near(c, "arrive > standing pose", far(b, st[s]))
        elif c.startswith("leave"): same(c, "leave > run", f.world(b), turned(f.pose(ex["then"], ex["at"]), ex["turn"])); near(c, "standing pose > leave", far(a, st[s]))
        elif c == "sit-down": near(c, "standing pose > sit-down", far(a, st[s])); near(c, "sit-down > sit", far(b, f.pose("sit", 0.0)))
        elif c == "get-up": near(c, "get-up > standing pose", far(b, st[s])); near(c, "sit > get-up", far(a, f.pose("sit", 0.0)))
        elif not ex.get("loop"): near(c, "standing pose > move", far(a, st[s])); near(c, "move > standing pose", far(b, st[s]))
        if "hold" in ex and not 0 < ex["hold"][0] < ex["hold"][1] < L: say(False, "%s: hold %s" % (c, ex["hold"]))
    for w, (g, d, c) in sorted(worst.items()): say(True, "%s: at most %.2f degrees, %.1f mm (%s)" % (w, g, d, c))
    free = [c for c, ex in EX.items() if not ex.get("stand") and ex.get("free", True) is not False and not c.endswith("-m")]; short = [c for c in free if f.length(c) < 4]
    say(all(c + "-m" in EX for c in free) and len(short) >= 8, "%d clips; free moves %d (%d short ones of %.1f to %.1f s, %d long ones of %.1f to %.1f s), each with its mirrored twin; stands %s" % (len(EX), len(free), len(short), min(map(f.length, short)), max(map(f.length, short)), len(free) - len(short), min(f.length(c) for c in free if c not in short), max(f.length(c) for c in free), " ".join(c for c, e in EX.items() if e.get("stand"))))
FILL, FEET, DIST, ASPECT = 0.68, 0.21, 1 / 0.68 / 2 / np.tan(np.radians(12.0)), 0.44
def frames(f, outfit, what, limit=ASPECT):
    """does every clip stay inside the theme's picture (0.44 as wide as tall)? the aspect it needs and the highest point, seen by the theme's camera"""
    H = f.lco["height"]; names = f.worn(outfit)
    for c in f.A:
        if c == "model" or (c.endswith("-m") and "way" not in f.A[c].get("extras", {})): continue
        L = f.length(c); side = top = 0.0; at = 0.0
        for i in range(int(round(L * 15)) + 1):
            P = f.palette(c, i / 15); x = np.concatenate([f.skin(p, P)[::3] for n in names for p in f.M[n]]); k = DIST * H / (DIST * H - x[:, 2]); u = np.abs(x[:, 0] * k).max() / H * FILL; v = (0.63 + (x[:, 1] / H - 0.63) * k).max() * FILL + FEET
            if u > side: side, at = u, i / 15
            top = max(top, v)
        wide = limit + (0.10 if c.startswith(("arrive", "leave", "run")) else 0); say(side * 2 <= wide and top <= 0.995, "%-12s needs a picture %.3f as wide as tall (at %.1f s), highest point at %.3f of it" % (c, side * 2, at, top))
def winding(p, A, B, C):
    """how often a surface goes round each point (1 = inside)"""
    o = np.zeros(len(p))
    for i in range(0, len(p), 24):
        q = p[i:i + 24, None]; a, b, c = A[None] - q, B[None] - q, C[None] - q; la, lb, lc = (np.sqrt((x * x).sum(2)) for x in (a, b, c))
        num = (a * np.cross(b, c)).sum(2); den = la * lb * lc + (a * b).sum(2) * lc + (b * c).sum(2) * la + (c * a).sum(2) * lb; o[i:i + 24] = np.arctan2(num, den).sum(1) / (2 * np.pi)
    return o
def to_triangles(p, A, B, C):
    """distance of every point to the nearest triangle"""
    o = np.full(len(p), 9.0)
    for i, q in enumerate(p):
        m = (np.minimum(np.minimum(A, B), C) < q + 0.08).all(1) & (np.maximum(np.maximum(A, B), C) > q - 0.08).all(1); a, b, c = A[m], B[m], C[m]
        if not len(a): o[i] = 0.08; continue
        n = np.cross(b - a, c - a); n /= np.maximum(np.linalg.norm(n, axis=1), 1e-12)[:, None]; d = ((q - a) * n).sum(1); f = q - n * d[:, None]; in_ = np.ones(len(a), bool); e = np.full(len(a), 9.0)
        for u, v in ((a, b), (b, c), (c, a)):
            in_ &= (np.cross(v - u, f - u) * n).sum(1) >= 0; w = v - u; t = np.clip(((q - u) * w).sum(1) / np.maximum((w * w).sum(1), 1e-12), 0, 1); e = np.minimum(e, np.linalg.norm(q - u - w * t[:, None], axis=1))
        o[i] = np.where(in_, np.abs(d), e).min()
    return o
class Parts:
    """a dressed figure in pieces, for what goes through what. Of cloth only the triangles that look outwards count (it has an inner side too)"""
    def __init__(s, f, outfit, off=()):
        s.f = f; s.hold = ([f.lco["parts"][o]["hold"] for o in outfit if "hold" in f.lco["parts"][o]] + [None])[0]; V, W, J, N, G, T = [], [], [], [], [], []; jn = [f.name[j] for j in f.jo]; k0 = 0
        for m in f.worn(outfit):
            if m.split(":")[0] in ("mark", "mouth", "eyes", "brows"): continue
            for p in f.M[m]:
                if p["mat"].startswith(tuple(off)): continue
                V.append(p["v"]); W.append(p["w"]); J.append(p["j"]); N.append(p["n"]); T.append(p["t"] + k0); G += [m.split("/")[0]] * len(p["v"]); k0 += len(p["v"])
        s.v, s.w, s.j, s.n, s.t = map(np.concatenate, (V, W, J, N, T)); s.g = np.array(G); dom = np.array(jn)[s.j[np.arange(len(s.v)), s.w.argmax(1)]]; k = lambda *x: np.array([g.startswith(x) for g in s.g]); hand = lambda sd: np.array([d.startswith(sd) and any(q in d for q in ("Hand", "Index", "Middle", "Ring", "Little", "Thumb")) for d in dom])
        arm = lambda sd: np.isin(dom, [sd + "LowerArm", sd + "ElbowHalf", sd + "UpperArm", sd + "UpperArmSwing"]) & ~k("skin:head", "hair"); fore = lambda sd: np.isin(dom, [sd + "LowerArm"]) & ~k("skin:head", "hair")
        trunk = np.isin(dom, ["hips", "spine", "chest", "upperChest"]); low = np.array([d.endswith(("UpperLeg", "LowerLeg")) or d.startswith(("swSkirt", "swRobe")) or d == "hips" for d in dom]); torso = k("top", "outfit") & trunk; s.p = {"handL": hand("left"), "handR": hand("right"), "foreL": fore("left"), "foreR": fore("right"), "armL": arm("left"), "armR": arm("right"), "head": (k("skin:head") & (s.v[:, 1] > 1.19)) | k("extra:glasses"), "hair": k("hair"), "torso": torso, "legs": k("bottom") | (k("outfit") & low) | (k("skin:legs") & np.isin(dom, ["leftUpperLeg", "rightUpperLeg"])), "upper": (k("top") & ~np.isin(dom, ["leftLowerArm", "rightLowerArm"])) | (k("outfit") & (trunk | np.isin(dom, [a + b for a in ("left", "right") for b in ("Shoulder", "UpperArm", "UpperArmSwing", "ElbowHalf")]))), "prop": k("prop"), "scarf": k("scarf"), "bag": k("bag")}
        c = s.v[s.t].mean(1); n = np.cross(s.v[s.t[:, 1]] - s.v[s.t[:, 0]], s.v[s.t[:, 2]] - s.v[s.t[:, 0]]); rest = {f.name[j]: np.linalg.inv(f.ibm[q])[:3, 3] for q, j in enumerate(f.jo)}; shy = rest["leftUpperArm"]; leg = rest["leftUpperLeg"]
        out = c - np.array([0, 0, -0.008]); out[:, 1] = 0; armpart = np.abs(c[:, 0]) > shy[0] + 0.03; up = c[:, 1] > 0.9; out = np.where((armpart & up)[:, None], c * [0, 1, 1] - [0, shy[1], shy[2]], out); lo = c[:, 1] < leg[1] - 0.03; out = np.where(lo[:, None], np.stack([c[:, 0] - np.sign(c[:, 0]) * leg[0], 0 * c[:, 0], c[:, 2] - leg[2]], 1), out); s.out = (n * out).sum(1) > 0
        s.tri = {q: s.t[m[s.t].all(1) & (s.out | (q in ("head", "hair", "prop", "scarf", "bag")) | (q == "upper"))] for q, m in s.p.items()}
        suit = k("outfit") & (torso | low); whole = suit[s.t].all(1) & s.out; s.rest = {q: s.t[whole & ~s.p[q][s.t].all(1)] for q in ("torso", "legs")}      # a costume is one cloth from the neck to the hem: what is left of it below the trunk's part closes that part's hole, and the other way round
        s.tri["upper"] = s.t[s.p["upper"][s.t].all(1) & (s.out | ((n[:, 1] > 0) & (c[:, 1] > shy[1])))]
    def skin(s, c, t): P = s.f.palette(c, t, s.hold); m = np.einsum("vk,vkij->vij", s.w, P[s.j]); return np.einsum("vij,vj->vi", m[:, :3, :3], s.v) + m[:, :3, 3]
    def deep(s, x, a, t):
        """how deep (metres) points of part a are inside part t"""
        T = s.tri[t]; p = x[s.p[a]][:: 4 if a.startswith("hand") else 2 if a.startswith("fore") else 5]; other = {"torso": "arm" + ("R" if a.endswith("L") else "L"), "armL": "torso", "armR": "torso"}.get(t)      # trunk and sleeve close each other's hole
        R = [q for q in (s.tri[other] if other else [], s.rest.get(t, [])) if len(q)]; R = np.vstack(R) if R else None
        if not len(T) or not len(p): return 0.0
        tv = x[np.unique(T)]; p = p[((p > tv.min(0)) & (p < tv.max(0))).all(1)]
        if not len(p): return 0.0
        far = lambda T: (x[T[:, 0]], x[T[:, 1]], x[T[:, 2]]); p = p[winding(p, *far(T if R is None else np.vstack([T, R]))) > 0.55]
        if not len(p): return 0.0
        d = to_triangles(p, *far(T)); return float(d.max() if R is None else np.where(d <= to_triangles(p, *far(R)), d, 0).max())
PAIRS = [("handL", "head", 8), ("handR", "head", 8), ("foreL", "head", 8), ("foreR", "head", 8), ("handL", "torso", 8), ("handR", "torso", 8), ("foreL", "torso", 14), ("foreR", "torso", 14), ("handL", "legs", 8), ("handR", "legs", 8), ("handL", "armR", 8), ("handR", "armL", 8), ("foreL", "armR", 8), ("handL", "handR", 8)]
LONG = [("foreL", "legs", 14), ("foreR", "legs", 14)]      # and for costumes, whose skirts reach up to the elbows
# thick or wide cloth gives way: so many mm more may an arm or a hand press into it (part, what it presses into, mm)
# (the trench coat, second pass of M2a: cut straight, it needs 34 for a forearm that swings past the hip (measured 40 and 46 mm deep) where the bell-shaped first version needed 66; a hand in the trunk 19, in the legs 13, in the other arm 12, a forearm in the head 14 mm)
SOFT = {"jacket": (("fore", "torso", 15), ("hand", "arm", 8), ("hand", "torso", 10)), "hoodie": (("fore", "torso", 12), ("hand", "arm", 8), ("hand", "torso", 8), ("fore", "head", 6)), "shirt": (("fore", "torso", 12),), "trench": (("fore", "torso", 34), ("hand", "torso", 13), ("hand", "legs", 7), ("fore", "head", 7), ("hand", "arm", 6)), "skirt": (("hand", "legs", 12),), "shorts": (("hand", "legs", 6),)}
# M2b (bottoms2.py), each looked at in pictures of the hip and doze clips: a hand on the hip or beside the leg meets cloth that stands further out than the trousers the moves were
# made with. Cargo: the bellows pocket stands 26 to 31 mm off the leg. Overalls: the bodice lies over the top, 10 to 15 mm further out where the hand rests. Long skirt: soft cloth
# round both legs, the same give as the short skirt's
SOFT.update({"cargo": (("hand", "legs", 8),), "overalls": (("hand", "legs", 8),), "longskirt": (("hand", "legs", 12),)})
# the costumes: wide and thick cloth lies in cloth already when the arms hang (the tee's arm 9 mm, the jumpsuit's 22, the astronaut's 39: sleeve and trunk are that thick), and the arm goes on through the same place
# in walk, settle, bow and doze. Looked at in the picture at every worst moment of both bodies: the hands and the face stay in sight, only cloth sinks into cloth. Each number is the deepest place seen, less the usual limit, and 1 to 3 mm
SOFT.update({
    "dress": (("hand", "legs", 36),),                                                                                       # bow: the hands lie on the flared skirt
    "jumpsuit": (("fore", "torso", 14), ("fore", "legs", 14), ("fore", "head", 5), ("hair", "upper", 2)),                   # long hair lies on the stand collar
    "ninja": (("fore", "torso", 14), ("fore", "legs", 14), ("fore", "head", 6)),
    "pirate": (("fore", "torso", 25), ("fore", "legs", 25), ("fore", "head", 25), ("hand", "legs", 8), ("hand", "torso", 4), ("hand", "head", 9), ("hand", "arm", 4)),       # the frills of the cuffs count as hands
    "astronaut": (("fore", "torso", 40), ("fore", "legs", 40), ("fore", "head", 19), ("hand", "arm", 20), ("hand", "legs", 17), ("hand", "torso", 17), ("hand", "head", 3), ("handL", "handR", 9), ("hair", "upper", 6)),   # gloves 2.7 mm thicker than the fingers, 7 mm at the palm and the wrist; long hair lies on the pack
    "robe": (("fore", "torso", 50), ("fore", "legs", 61), ("fore", "head", 43), ("fore", "arm", 29), ("hand", "arm", 25), ("hand", "legs", 18), ("hand", "torso", 11), ("hair", "upper", 3))})       # the bells of the sleeves, 6 cm wider than the arm; stretch: the raised wide sleeve lifts long hair
SOFT_A = {"dress": (("hand", "legs", 4),)}      # more for body a: the form offers it no dress, only an old saved look can wear one there; bow 46 mm (body b: 42)
RAISED = ("stretch", "look-up", "cheer")     # arms over the head: the shoulder lifts long hair from below (hidden behind its locks, looked at; with every point of the hair: at most 54 mm, 29 in the other clips)
def through(f, outfit, what, only=None, pairs=PAIRS, rate=10):
    """hands and forearms against head, trunk, legs and the other arm, ten times a second: how deep they go in"""
    B = Parts(f, outfit); n_ = 0; W = {}; bad = []; soft = [x for o in outfit for T in ([SOFT, SOFT_A] if f.lco["build"] == "a" else [SOFT]) for x in T.get(o.split(":")[-1], ())]
    for c in f.A:
        if c == "model" or (c.endswith("-m") and c not in ("arrive-2-m", "leave-2-m")) or c in ("arrive-2", "leave-2") or (only and c not in only): continue
        L = f.length(c); worst = {}
        for i in range(int(L * rate) + 1):
            x = B.skin(c, min(i / rate, L)); n_ += 1
            for a, t, lim in pairs:
                lim += sum(m for p_, q_, m in soft if a.startswith(p_) and t.startswith(q_)) + (26 if a == "hair" and c in RAISED else 0); d = 1000 * B.deep(x, a, t); k = a + " in " + t
                if d > worst.get(k, (0,))[0]: worst[k] = (d, i / rate, lim)
        o = ["%s %.0f (%.1f s)" % (k, d, t) for k, (d, t, lim) in worst.items() if d > lim]
        if o: bad.append("%s: %s" % (c, ", ".join(o)))
        for k, (d, t, lim) in worst.items():
            if d > W.get(k, (0,))[0]: W[k] = (d, c, t)
    for x in bad: say(False, "%s, mm: %s" % (what, x))
    say(not bad, "%s: %d moments of all clips; deepest (mm): %s" % (what, n_, ", ".join("%s %.0f (%s %.1f s)" % (k, d, c, t) for k, (d, c, t) in sorted(W.items(), key=lambda kv: -kv[1][0])[:9])))
# a thing in the hand (blender/props.py): what of it, or of the arms that hold it, may go how deep into what (mm). The hand that holds it is round it on purpose.
PUFFER = (("fore", "torso", 15), ("hand", "torso", 8), ("prop", "arm", 4))      # only for `props`, never for `through`: a quilted sleeve bent in front of the body lies against its own quilted side; as much as the jacket's cloth gives there (looked at: stumble-m, bow-m, sneeze-m from the side)
PROP = [("prop", "torso", 1), ("prop", "head", 1), ("prop", "legs", 1), ("prop", "armL", 2), ("prop", "armR", 4), ("prop", "hair", 6), ("prop", "scarf", 4), ("prop", "bag", 1), ("handL", "prop", 3), ("handR", "torso", 8), ("foreR", "torso", 14), ("handL", "torso", 8), ("foreL", "torso", 14), ("handR", "legs", 8), ("handL", "legs", 8), ("handR", "bag", 8), ("handL", "bag", 8), ("handL", "handR", 8)]
UPRIGHT = 20                                 # degrees a mug may lean while its owner stands or walks
def props(f, outfits, rate_=5):
    """what a figure holds against body and clothes, in every clip it plays with it (it stands on the feet of the "-m" clips); how far the mug leans"""
    for name in sorted(x for x in f.lco["parts"] if x.startswith("prop:")):
        hold = f.lco["parts"][name]["hold"]; two = "other" in hold; W = {}; bad = []; n_ = 0; own = {}
        for o in outfits:
            B = Parts(f, [name] + o); soft = [x for q in o for x in (PUFFER if q == "top:puffer" else SOFT.get(q.split(":")[-1], ()))]
            for c in f.A:
                if c == "model" or (CLIPS and c not in CLIPS) or c + "-m" in f.A or any(c in f.lco["parts"][q].get("not", []) for q in [name] + o): continue
                L = f.length(c); share = hold["clips"].get(c, hold["usual"]); worst = {}; rate = 20 if share[3] else rate_      # an arm on its way up and down is looked at more often
                for i in range(int(L * rate) + 1):
                    x = B.skin(c, min(i / rate, L)); n_ += 1
                    for a, t, lim in PROP:
                        if "prop" in (a, t) and share[2] == 0 or (a in ("handR", "foreR") and share[0] == 0) or (a == "handL" and t in ("prop", "handR") and two and share[1] == 1) or (a in ("handL", "foreL") and t in ("torso", "legs") and not (two and share[1])): continue      # an arm that is free plays the clip as without a prop: `through` measures that one
                        lim += sum(m for p_, q_, m in soft if a.startswith(p_) and t.startswith(q_)); d = 1000 * B.deep(x, a, t); k = a + " in " + t
                        if d > lim and (a, t) == ("handL", "bag") and not (two and share[1]):                      # a free hand that meets the satchel: is it the clip that does this, also with empty hands?
                            h = B.hold; B.hold = None; d_ = 1000 * B.deep(B.skin(c, min(i / rate, L)), a, t); B.hold = h
                            if abs(d - d_) < 0.5: own[c] = max(own.get(c, 0), d); continue
                        if d - lim > worst.get(k, (0, 0, -99))[2]: worst[k] = (d, i / rate, d - lim)
                        if d > W.get(k, (0,))[0]: W[k] = (d, c, i / rate)
                v = ["%s %.0f (%.1f s)" % (k, d, t) for k, (d, t, over) in worst.items() if over > 0]
                if v: bad.append("%s, %s: %s" % (" ".join(q.split(":")[1] for q in o if q.split(":")[0] in ("top", "bottom", "bag", "scarf", "hair")), c, ", ".join(v)))
        for b in bad: say(False, "%s with %s" % (name, b))
        say(not bad, "%s: %d moments of all clips with %d outfits; deepest (mm): %s" % (name, n_, len(outfits), ", ".join("%s %.0f (%s %.1f s)" % (k, d, c, t) for k, (d, c, t) in sorted(W.items(), key=lambda kv: -kv[1][0])[:8])) + ("; the clip's own, the same with empty hands: handL in bag " + ", ".join("%s %.0f" % x for x in own.items()) if own else ""))
    if "prop:mug" in f.lco["parts"]:
        hold = f.lco["parts"]["prop:mug"]["hold"]; L = {i: [np.array(x.get("translation", (0, 0, 0)), float), np.array((0, 0, 0, 1.0))] for i, x in enumerate(f.N)}; f.held(L, hold, (1, 1, 1, 0)); up = f.world(L)[hold["bone"]][:3, :3].T @ np.array([0, 1.0, 0]); lean = {}
        for c in f.A:
            if c == "model" or c + "-m" in f.A: continue
            lean[c] = max(np.degrees(np.arccos(np.clip((f.world(f.pose(c, i / 10, hold))[hold["bone"]][:3, :3] @ up)[1], -1, 1))) for i in range(int(f.length(c) * 10) + 1))
        calm = {c: a for c, a in lean.items() if c == "walk" or f.A[c].get("extras", {}).get("stand")}; say(max(calm.values()) <= UPRIGHT, "the mug leans by at most %d degrees while its owner stands or walks: %s; most in the other clips: %s" % (UPRIGHT, ", ".join("%s %.0f" % x for x in calm.items()), ", ".join("%s %.0f" % x for x in sorted(((c, a) for c, a in lean.items() if c not in calm), key=lambda x: -x[1])[:9])))
# pieces that stand out from the chest because they are made that way (the pirate's lapels with their braid and buttons, the astronaut's control box with its lamps, hose and ring): they come off before the CLOTH is judged by bumps() with the usual 4 mm; with them on, the outline has its own limit (mm)
ON_TOP = {"outfit:pirate": ("lapels", 5, ("outfit2.cloth.pirate", "outfit3.")), "outfit:astronaut": ("control box, hose and ring", 16, ("outfit2.shoe.", "outfit3.", "outfit4.", "outfit5."))}
def bumps(f, top, outfit, lim=4, off=None):
    """the outline of the trunk (without the sleeves) seen from 30, 45 and 60 degrees on both sides: places that stand out from the outline smoothed over 50 mm"""
    if off is None and top in ON_TOP: what, most, q = ON_TOP[top]; bumps(f, "%s with its %s" % (top, what), outfit, most, ()); return bumps(f, "%s without its %s" % (top, what), outfit, lim, q)
    B = Parts(f, outfit, off or ()); x = B.skin("settle", 0.0); T = x[B.tri["torso"]]; ys = np.arange(0.89, 1.06, 0.001); worst = (0, 0, 0)
    for yaw in (-60, -45, -30, 30, 45, 60):
        a = np.radians(yaw); sg = 1 if yaw > 0 else -1; u = sg * (T[:, :, 0] * np.cos(a) + T[:, :, 2] * np.sin(a)); o = np.full(len(ys), -9.0)
        for k in range(3):
            y0, y1, u0, u1 = T[:, k, 1], T[:, (k + 1) % 3, 1], u[:, k], u[:, (k + 1) % 3]
            for q, y in enumerate(ys):
                m = ((y0 - y) * (y1 - y) <= 0) & (np.abs(y1 - y0) > 1e-7)
                if m.any(): w = (y - y0[m]) / (y1[m] - y0[m]); o[q] = max(o[q], (u0[m] + (u1[m] - u0[m]) * w).max())
        for i in range(27, len(ys) - 28):
            s = np.r_[i - 27:i - 11, i + 12:i + 28]; e = o[i] - np.polyval(np.polyfit(ys[s] - ys[i], o[s], 2), 0)
            if e > worst[0]: worst = (e, yaw, ys[i])
    # a poncho is a cape: it stands off the chest by design (it hangs from the shoulders), so the chest-outline limit is 14 mm for it; the trench coat has lapels and buttons on the chest (5 mm; measured 3.2 and 4.4). The hood needs no limit of its own since it hugs the head and runs into the shoulders (M2a, second pass: 3.0 and 1.8 mm; as a cowl it had 28)
    lim = {"top:poncho": 14, "top:trench": 5}.get(top, lim)
    say(worst[0] < lim / 1000, "%s: the outline of the chest stands out by at most %.1f mm (seen from %d degrees, height %.3f), limit %d" % (top, worst[0] * 1000, worst[1], worst[2], lim)); return worst
# ---- the costumes' cloth: nothing to look through, nothing under the floor, no dent
PX, ACROSS, HIGH = 0.003, 600, 700       # a picture for holes(): 3 mm a pixel, straight on
def drawn(q, t):
    """the pixels that triangles cover: which pixel, how near, which triangle; and which triangles are seen from behind (q: right, down, towards the eye)"""
    a, b, c = (q[t[:, k]] for k in range(3)); area = (b[:, 0] - a[:, 0]) * (c[:, 1] - a[:, 1]) - (b[:, 1] - a[:, 1]) * (c[:, 0] - a[:, 0])
    lo = np.ceil(np.minimum(np.minimum(a, b), c)[:, :2]).clip(0).astype(int); hi = np.minimum(np.floor(np.maximum(np.maximum(a, b), c)[:, :2]), (ACROSS - 1, HIGH - 1)).astype(int); n = (hi - lo + 1).clip(0)
    k = np.nonzero((np.abs(area) > 1e-6) & (n.prod(1) > 0))[0]; m = n[k].prod(1); i = np.repeat(k, m); o = np.arange(m.sum()) - np.repeat(np.cumsum(m) - m, m); x, y = lo[i, 0] + o % n[i, 0], lo[i, 1] + o // n[i, 0]
    u = ((b[i, 0] - x) * (c[i, 1] - y) - (b[i, 1] - y) * (c[i, 0] - x)) / area[i]; v = ((c[i, 0] - x) * (a[i, 1] - y) - (c[i, 1] - y) * (a[i, 0] - x)) / area[i]; w = 1 - u - v; s = (u > -1e-4) & (v > -1e-4) & (w > -1e-4)
    return (y * ACROSS + x)[s], (u * a[i, 2] + v * b[i, 2] + w * c[i, 2])[s], i[s], area > 0
def patch(p):
    """the largest group of pixels that hang together"""
    left = set(p.tolist()); best = []
    while left:
        todo = [left.pop()]; got = []
        while todo:
            i = todo.pop(); got.append(i)
            for j in (i - 1, i + 1, i - ACROSS, i + ACROSS):
                if j in left: left.remove(j); todo.append(j)
        best = max(best, got, key=len)
    return best
FAST = ("walk", "run", "arrive", "leave", "stumble", "hop", "cheer", "dance", "sit", "get-up")      # clips (by how the name begins) in which hems, vents and wide cuffs open to the eye for a moment
SEEN = {"outfit:robe": (2.5, 16.0), "outfit:pirate": (7.0, 11.0), "outfit:dress": (2.5, 14.0)}; SHUT = (2.5, 3.0)      # cm2 of a costume's inside that may be seen in one place: in the quiet clips, in the fast ones (hems that swing up; the wide cuffs of the pirate, from behind; the others are shut: SHUT)
def holes(f, o, shoes, what, only):
    """can one look into a costume? Drawn from eight sides as the renderer does it (faces seen from behind are left out): a place where such a face of the costume is the nearest thing, and more than 12 mm in front of what is seen instead, is a way in: a hole, or the open edge of a hem, a cuff, a collar"""
    look = {m["name"]: m for m in f.J["materials"]}; W = f.worn([o, "hair:crop", "shoes:" + shoes, "eyes:calm", "brows:straight", "mouth:plain"]); ps = [(n, p) for n in W for p in f.M[n] if look[p["mat"]].get("alphaMode") != "BLEND"]; t, own, both, k = [], [], [], 0
    for n, p in ps: t.append(p["t"] + k); k += len(p["v"]); own.append(np.full(len(p["t"]), n.split("/")[0] == o)); both.append(np.full(len(p["t"]), bool(look[p["mat"]].get("doubleSided"))))
    t, own, both = map(np.concatenate, (t, own, both)); worst = {}; n_ = 0
    for c in only:
        if c == "model" or c.endswith("-m"): continue
        L = f.length(c); n = max(4, int(np.ceil(L))); fast = c.startswith(FAST)
        for i in range(n):
            at = (i + 0.5) / n * L; P = f.palette(c, at); x = np.concatenate([f.skin(p, P) for _, p in ps]); n_ += 1
            for yaw in range(0, 360, 45):
                a = np.radians(yaw); q = np.stack([(np.cos(a) * x[:, 0] + np.sin(a) * x[:, 2]) / PX + ACROSS / 2, (1.95 - x[:, 1]) / PX, np.cos(a) * x[:, 2] - np.sin(a) * x[:, 0]], 1)
                px, z, k, back = drawn(q, t); cull = (back & ~both)[k]; z0 = np.full(ACROSS * HIGH, -9.0); z1 = z0.copy(); np.maximum.at(z0, px, z); np.maximum.at(z1, px[~cull], z[~cull])
                g = patch(np.unique(px[(z == z0[px]) & cull & own[k] & (z0[px] - z1[px] > 0.012)])); e = len(g) * PX * PX * 1e4
                if e > worst.get(fast, (0,))[0]: worst[fast] = (e, c, at, yaw, 1.95 - np.mean(np.array(g) // ACROSS) * PX)
    for fast, q in ((False, "quiet"), (True, "fast")):
        w = worst.get(fast, (0.0, "none", 0.0, 0, 0.0)); m = SEEN.get(o, SHUT)[fast]; say(w[0] <= m, "%s: %d moments from 8 sides, %s clips: at most %.1f cm2 of its inside seen in one place (%s %.2f s, from %d degrees, height %.2f), limit %.1f" % (what, n_, q, *w, m))
def floor(f, o, only):
    """the lowest point of a costume's cloth in every clip it plays, thirty times a second (without the springs, which let a hem swing lower still). Gloves are left out (a hand on the floor is the clip's), and a seated thigh lies up to 20 mm in the floor whatever it wears (the shorts 26)"""
    hand = np.array([any(q in f.name[j] for q in ("Hand", "Index", "Middle", "Ring", "Little", "Thumb")) for j in f.jo]); ps = [dict(p, v=p["v"][k], n=p["n"][k], w=p["w"][k], j=p["j"][k]) for n in f.M if n.split("/")[0] == o for p in f.M[n] for k in [~hand[p["j"][np.arange(len(p["v"])), p["w"].argmax(1)]]] if k.any()]; low = {}
    for c in only:
        if c == "model" or (c.endswith("-m") and "way" not in f.A[c].get("extras", {})): continue
        L = f.length(c); low[c] = min((min(f.skin(p, P)[:, 1].min() for p in ps), t) for t in np.minimum(np.arange(int(round(L * 30)) + 1) / 30, L) for P in [f.palette(c, t)])
    bad = [c for c in low if low[c][0] < (-0.022 if c in ("sit", "sit-down", "get-up") else -0.015)]; k = sorted(low, key=lambda c: low[c][0]); say(not bad, "%s: lowest cloth against the floor in %d clips, mm (no lower than -15, seated -22): %s" % (o, len(low), ", ".join("%s %+.0f (%.2f s)" % (c, 1000 * low[c][0], low[c][1]) for c in (bad or k[:4]))))
SHAPE = os.path.join(presets.H, "costumes.json")
def shape(f, o):
    """how far a costume's cloth stands from the middle (over the crotch) and from the middle of each leg (under it), in mm: by height, every 40 mm, and direction, every 30 degrees; none where there is no cloth, or where a step up, down or aside changes it much (an edge). The arms are left out"""
    jn = np.array([f.name[j] for j in f.jo]); arm = np.array([any(q in d for q in ("Arm", "Hand", "Elbow", "Shoulder", "Index", "Middle", "Ring", "Little", "Thumb")) for d in jn]); v, t, k = [], [], 0
    for n in f.M:
        if n.split("/")[0] == o:
            for p in f.M[n]: on_ = ~arm[p["j"][np.arange(len(p["v"])), p["w"].argmax(1)]]; v.append(p["v"]); t.append(p["t"][on_[p["t"]].all(1)] + k); k += len(p["v"])
    v, t = np.concatenate(v), np.concatenate(t); c = v[t]; leg = np.linalg.inv(f.ibm[f.jo.index(f.name.index("leftUpperLeg"))])[:3, 3]; out = {}
    def far(y, x0, turn=0.0):
        a = np.radians(np.arange(0, 360, 30) + turn); u = np.stack([np.sin(a), np.cos(a)], 1)
        d = c[:, :, 1] - y; m = (d.min(1) < 0) & (d.max(1) > 0); q, d = c[m], d[m]; P = np.stack([q[:, i] + (q[:, j] - q[:, i]) * (d[:, i] / np.where(d[:, i] == d[:, j], 1, d[:, i] - d[:, j]))[:, None] for i, j in ((0, 1), (1, 2), (2, 0))], 1)[:, :, [0, 2]] - [x0, -0.008]; on_ = np.stack([d[:, i] * d[:, j] < 0 for i, j in ((0, 1), (1, 2), (2, 0))], 1); on_ &= (on_.sum(1) == 2)[:, None]
        P = P[on_].reshape(-1, 2, 2); r = np.zeros(len(u))
        for i, w in enumerate(u): s = P @ [w[1], -w[0]]; h = s[:, 0] * s[:, 1] < 0; e = P[h] @ w; s = s[h]; r[i] = max((e[:, 0] + (e[:, 1] - e[:, 0]) * s[:, 0] / (s[:, 0] - s[:, 1])).max(initial=0.0), 0.0)
        return r
    for y in np.arange(0.14, 1.12, 0.04):
        for nm, x0 in ((("middle", 0.0),) if y > leg[1] - 0.05 else (("left", leg[0]), ("right", -leg[0]))):
            r = np.stack([far(y + e, x0, g) for e, g in ((0, 0), (0.006, 0), (-0.006, 0), (0, 2), (0, -2))]); r = np.where((r.min(0) > 0) & (np.ptp(r, axis=0) < 0.008), r[0] * 1000, 0); out["%s %.2f" % (nm, y)] = [int(round(x)) or None for x in r]
    return out
def dents(f, o, most=6):
    """is a costume's cloth where it was made to be? against costumes.json, the shape() of the figures that were looked at. After a change of a costume that was meant: look at the pictures, then python3 check.py out write=shape"""
    want = json.load(open(SHAPE)).get(f.lco["build"], {}).get(o); got = shape(f, o); d = []; gone = 0
    if want is None: return say(False, "%s: no shape in costumes.json (python3 check.py out write=shape, after a look at the pictures)" % o)
    for k, w in want.items():
        for i, x in enumerate(w):
            if x is None: continue
            if got[k][i] is None: gone += 1
            else: d.append((abs(got[k][i] - x), got[k][i] - x, k, i * 30))
    n = len(d) + gone; w = max(d); say(w[0] <= most and gone <= 0.03 * n, "%s: its cloth in %d places against costumes.json: at most %d mm off (%+d at %s, direction %d), limit %d; no cloth in %d" % (o, n, w[0], *w[1:], most, gone))
def outfits(f, what, limit):
    """triangles that are drawn with every outfit the crate's form offers: hair, top and bottom or a costume, shoes, hat or none, scarf or none, bag or none, no extra, one or both, and the face with the most
    (beard and lines together). Every hat is tried with every hair, and none too: a hat hides the hair under it and the headphones and may bring hair of its own (hat/nape), so neither the
    hat with the most triangles nor any hat at all need be the worst case"""
    n = {m: sum(len(p["t"]) for p in ps) for m, ps in f.M.items()}; items = sorted(f.lco["parts"]); kind = lambda k: [m for m in items if m.startswith(k + ":")]; own = lambda i: sum(x for m, x in n.items() if m.split("/")[0] == i)
    face_ = [max(kind(k), key=own) for k in ("eyes", "brows", "mouth")] + ["mark:beard", "mark:lines"] + ([max(kind("prop"), key=own)] if kind("prop") else []); N = []; can = lambda k: [[]] + [[x] for x in kind(k)]   # (the heaviest thing in the hand always: it hides nothing)
    for o in itertools.product(kind("hair"), [list(c) for c in itertools.product(kind("top"), kind("bottom"))] + [[c] for c in kind("outfit")], kind("shoes"), can("hat"), can("scarf"), can("bag"), ([], ["extra:glasses"], ["extra:headphones"], ["extra:glasses", "extra:headphones"])):
        w = [o[0]] + o[1] + [o[2]] + sum(o[3:], []) + face_; N.append((sum(n[m] for m in f.worn(w)), w))
    N.sort(key=lambda a: -a[0]); over = sum(a[0] > limit for a in N); hat = lambda w: [e for e in w if e.startswith("hat")]; capped = next((a for a in N if hat(a[1])), None)
    say(over == 0, "%s: %d outfits, %d to %d triangles, middle %d; more than %d: %d; the most: %s%s" % (what, len(N), N[-1][0], N[0][0], N[len(N) // 2][0], limit, over, " ".join(e for e in N[0][1] if e not in face_), "; the most with a hat: %d, %s" % (capped[0], " ".join(e for e in capped[1] if e not in face_)) if capped else ""))
def covered(o, u, A, B, C, far=0.08, back=0.0005):
    """does the way from each point o along u meet a triangle (one that lies up to `back` behind the point counts too). A triangle that has collapsed to a line covers nothing"""
    e1, e2 = B - A, C - A; hit = np.zeros(len(o), bool)
    for i in range(len(o)):
        h = np.cross(u[i], e2); a = (e1 * h).sum(1); f = 1 / np.where(np.abs(a) > 1e-12, a, 1e9); q_ = o[i] - A; v = f * (q_ * h).sum(1); q = np.cross(q_, e1); w = f * (q @ u[i]); t = f * (e2 * q).sum(1); hit[i] = ((np.abs(a) > 1e-12) & (v >= -1e-4) & (w >= -1e-4) & (v + w <= 1 + 1e-4) & (t > -back) & (t < far)).any()
    return hit
def shaped(f, bones):
    """the palette of the pose the points are given in, with the bones of a shape of the face as a row's choice has them ("bones": scaled, and moved in the bone's parent; figure.rs, Dress::shape)"""
    B = np.linalg.inv(f.ibm); at = {j: k for k, j in enumerate(f.jo)}; P = np.broadcast_to(np.eye(4), (len(f.jo), 4, 4)).copy()
    for name, v in bones.items(): j = f.name.index(name); up, b = B[at[f.par[j]]], B[at[j]]; L = np.linalg.inv(up) @ b; L[:3, 3] += v.get("move", (0, 0, 0)); L[:3, :3] = L[:3, :3] * np.array(v.get("scale", (1, 1, 1)), float); P[at[j]] = up @ L @ f.ibm[at[j]]
    return P
def bent(f, ps, P):
    """parts with a palette: the same parts, their points and normals where it puts them"""
    out = []
    for p in ps: m = np.einsum("vk,vkij->vij", p["w"], P[p["j"]])[:, :3, :3]; n = np.einsum("vij,vj->vi", np.linalg.inv(m).transpose(0, 2, 1), p["n"]); out.append({**p, "v": f.skin(p, P), "n": n / np.maximum(np.linalg.norm(n, axis=1), 1e-9)[:, None]})
    return out
def see_through(hat, rest, yaw, pitch=0.0, low=1.20, step=0.0015):
    """from one side (degrees), how many places (cells of `step`, over the height low) show the background through a hat: the renderer draws no triangle from behind, so it is where the picture has a triangle of the hat seen
    from behind and nothing at all, neither of the hat nor of what is under it (rest), seen from the front. hat, rest: triangles (n, 3, 3). Gives the number and one such place (sideways, height)"""
    a, b = np.radians([yaw, pitch]); d = np.array([np.sin(a) * np.cos(b), np.sin(b), np.cos(a) * np.cos(b)]); r = np.array([np.cos(a), 0, -np.sin(a)]); up = np.cross(d, r); n = int(0.64 / step); front, back = np.zeros((n, n), bool), np.zeros((n, n), bool); O = np.array([0.32, 0.32 - 1.45 * up[1]])
    for W, k in ((hat, 0), (rest, 1)):
        q = (np.stack([W @ r, W @ up], -1) + O) / step; e, g = q[:, 1] - q[:, 0], q[:, 2] - q[:, 0]; c = e[:, 0] * g[:, 1] - e[:, 1] * g[:, 0]; lo, hi = np.floor(q.min(1)).astype(int), np.ceil(q.max(1)).astype(int); ok = (lo.min(1) >= 0) & (hi.max(1) < n) & (np.abs(c) > 1e-9) & ((c > 0) | (k == 0))
        for i in np.where(ok)[0]:
            (x0, y0), (x1, y1) = lo[i], hi[i]; X, Y = np.meshgrid(np.arange(x0, x1 + 1) + 0.5, np.arange(y0, y1 + 1) + 0.5, indexing="ij"); s = np.sign(c[i]); e = [s * ((q[i, (j + 1) % 3, 0] - q[i, j, 0]) * (Y - q[i, j, 1]) - (q[i, (j + 1) % 3, 1] - q[i, j, 1]) * (X - q[i, j, 0])) for j in range(3)]
            t = -1e-6 if s > 0 else 1e-6; m = (e[0] > t) & (e[1] > t) & (e[2] > t); (front if s > 0 else back)[x0:x1 + 1, y0:y1 + 1] |= m
    o = back & ~front; o[:, :int((low * up[1] + O[1]) / step)] = False; i = np.argwhere(o); return len(i), (tuple(((i[0] + 0.5) * step - O) / [1, up[1]]) if len(i) else None)
def meshes(f, names, P):
    v, t, k = [], [], 0
    for n in names:
        for p in f.M[n]: x = f.skin(p, P); v.append(x); t.append(p["t"] + k); k += len(x)
    return np.concatenate(v), np.concatenate(t)
OPEN_FRONT = ("cardigan",)    # open in front (its T-shirt shows there, the T-shirt's own hem is what covers the trousers): the opening is not looked at, as with the jacket
def hems(f, tops=("tee", "team", "longsleeve", "shirt", "hoodie", "cardigan", "vest", "varsity", "hood", "trench", "fan", "blockhoodie", "paneljacket"), when=(("idle", 0.0), ("idle-2", 2.0), ("idle-3", 1.0), ("look", 2.4), ("shift", 2.8))):
    """how far trousers and skirt come out over the lower edge of a top while a figure stands (the jacket is open in front and not looked at)"""
    worst = []
    for top, bot in itertools.product(tops, ("jeans", "joggers", "shorts", "skirt", "cargo", "longskirt")):      # the overalls are worn over a top: bodice()
        if "bottom:" + bot in f.lco["parts"]["top:" + top]["hides"]: continue          # M2a: not drawn under this top (the trench coat is longer than the skirt and closed: the skirt's flare is hidden, not worn over)
        n_ = 0; hi = 0.0
        for c, t in when:
            P = f.palette(c, t); own = lambda k: [n for n in f.worn(["top:" + top, "bottom:" + bot]) if n.split("/")[0] == k]; (tv, tt), (bv, _) = meshes(f, own("top:" + top), P), meshes(f, own("bottom:" + bot), P)
            W = f.world(f.pose(c, t))[f.name.index("hips")]; tv, bv = ((x - W[:3, 3]) @ W[:3, :3] for x in (tv, bv)); side = lambda x: (np.degrees(np.arctan2(x[:, 0], x[:, 2])) // 5).astype(int) % 72; far = lambda x: np.hypot(x[:, 0], x[:, 2])
            rest = np.concatenate([p["v"][:, 1] for n in own("top:" + top) for p in f.M[n]]); low = (rest < 0.86) & (far(tv) > 0.06); s_ = side(tv); hem = np.array([tv[low & (s_ == i), 1].min() if (low & (s_ == i)).any() else np.nan for i in range(72)]); hem = np.where(np.isnan(hem), np.nanmedian(hem), hem)[side(bv)]
            z = (bv[:, 1] > hem + 0.002) & (far(bv) > 0.05) & ~((top in OPEN_FRONT) & (bv[:, 2] > 0) & (np.abs(bv[:, 0]) < 0.08)); u = bv[z] * [1, 0, 1]; u /= np.maximum(np.linalg.norm(u, axis=1), 1e-9)[:, None]; near_ = tt[(tv[:, 1] < 0.16)[tt].any(1)]; out = ~covered(bv[z], u, *(tv[near_[:, k]] for k in range(3)), 0.30)
            n_ += int(out.sum()); hi = max(hi, float((bv[z, 1] - hem[z])[out].max()) if out.any() else 0.0)
        worst.append((n_, hi, top + " over " + bot))
    n_, hi = max(w[0] for w in worst), max(w[1] for w in worst); say(n_ <= 6 and hi <= 0.006, "hems: at most %d points of trousers or skirt outside a top over its lower edge (%d moments), at most %.1f mm over it (%s)" % (n_, len(when), 1000 * hi, max(worst, key=lambda w: (w[0], w[1]))[2] if n_ else "none"))
def bodice(f, when=(("idle", 0.0), ("look", 2.4), ("shift", 2.8), ("walk", 0.4), ("run", 0.1), ("run", 0.4), ("bow", 1.0), ("cheer", 0.8), ("sit", 1.6), ("dance", 1.0))):
    """the overalls (M2b) are worn OVER a top, so hems() does not fit them; the honest question is the other way round: does the top come out through the bib, the back or the
    straps? A point of the top's outer side (trunk only) has come out when the way INTO the body meets the overalls within 25 mm and the way OUT does not (the top's lower part
    lies between the bodice and the trousers and meets them both ways). Not looked at: a top over the overalls (no zone of them is drawn) and an open jacket (its zone is only
    what is seen in the opening): looked at in pictures, as the jacket in hems(). A print on the chest is part of the top: worn wherever the top takes one"""
    ON = {"top:shirt": (1.11, 1.11), "top:hoodie": (1.16, 1.16), "top:blockhoodie": (1.16, 1.16), "top:hood": (1.085, 1.02)}   # above this height (in front, behind) the shirt's collar and the hoodie's hood lie ON the straps, as they should; a hood that is up is one cloth with the shoulders: it falls over the straps in front from 1.09 up (its lowest two points, 2 mm outside the straps of body b, are at 1.088) and behind, where it hangs lowest, from 1.03 up (measured on both bodies, looked at in pictures)
    jn = [f.name[j] for j in f.jo]; trunk = ("hips", "spine", "chest", "upperChest"); out = []; over = []
    for top in sorted(x for x in f.lco["parts"] if x.startswith("top:")):
        w = f.worn([top, "bottom:overalls"] + ["print:" + top[4:]] * ("print:" + top[4:] in f.lco["parts"])); mine = [n for n in w if n.startswith("bottom:overalls")]
        if not {"bottom:overalls/bib", "bottom:overalls/bib-wide"} & set(mine): over.append(top[4:]); continue
        bad = tot = 0; at = ""
        for c, t in when:
            P = f.palette(c, t); bv, bt = meshes(f, mine, P); A, B, C = (bv[bt[:, k]] for k in range(3))
            for n in (n for n in w if n.split("/")[0] in (top, "print:" + top[4:]) and not n.endswith("/long")):          # a hoodie's strings hang free, over the bib's edge: the long ones, and the short ones that come with a print
                for p in (p for p in f.M[n] if not (n[:6] == "print:" and p["mat"].startswith("top2."))):
                    dom = np.array(jn)[p["j"][np.arange(len(p["v"])), p["w"].argmax(1)]]; r = p["v"] - np.stack([0 * p["v"][:, 0], np.minimum(p["v"][:, 1], 1.10), 0 * p["v"][:, 0] - 0.01], 1)
                    k = np.nonzero(np.isin(dom, trunk) & ((p["n"] * r).sum(1) > 0.5 * np.linalg.norm(r, axis=1)) & (p["v"][:, 1] < np.where(p["v"][:, 2] > 0, *ON.get(top, (9.0, 9.0)))))[0][::3]
                    if not len(k): continue
                    x = f.skin(p, P, k); u = f.skin(dict(v=p["v"] - 0.01 * p["n"], w=p["w"], j=p["j"]), P, k) - x; u /= np.maximum(np.linalg.norm(u, axis=1), 1e-9)[:, None]
                    h = covered(x + 0.0015 * u, u, A, B, C, 0.025); tot += len(k); h[h] = ~covered(x[h], -u[h], A, B, C, 0.15); bad += int(h.sum())
                    if h.any(): at += " %s %.1f s: %d at %s;" % (c, t, h.sum(), np.round(x[h].mean(0), 2))
        out.append((bad, tot, top[4:], at))
    say(all(b <= 0.002 * n for b, n, *_ in out), "overalls over a top: of the top's points at most 2 in 1000 outside the bodice (%d moments): %s; worn over them: %s" % (len(when), ", ".join("%s %d of %d%s" % (t, b, n, " (" + a.strip() + ")" if b > 0.002 * n else "") for b, n, t, a in out), ", ".join(over) or "none"))
def reach(o, u, A, B, C, far, last=False):
    """how far each point o along u is from the first (last) triangle that it meets, up to far; nan: none"""
    e1, e2 = B - A, C - A; out = np.full(len(o), np.nan)
    for i in range(len(o)):
        h = np.cross(u[i], e2); a = (e1 * h).sum(1); f = 1 / np.where(np.abs(a) > 1e-12, a, 1e9); q_ = o[i] - A; v = f * (q_ * h).sum(1); q = np.cross(q_, e1); w = f * (q @ u[i]); t = f * (e2 * q).sum(1); k = (np.abs(a) > 1e-12) & (v >= -1e-4) & (w >= -1e-4) & (v + w <= 1 + 1e-4) & (t >= 0) & (t < far)      # a triangle without an area meets nothing
        if k.any(): out[i] = t[k].max() if last else t[k].min()
    return out
def scarf(f, when=(("stand", 0.0), ("idle", 1.5), ("walk", 0.3))):
    """what lies on the chest stays under the ends of a scarf once they hang (settled(), not the modelled pose): the bib, the straps and the brass of the overalls over every top.
    From each point in front of the chest straight forward to the scarf's outermost cloth: that way must exist wherever the scarf is in front or behind. The tops themselves are
    told, not judged: they and the scarf belong to other files"""
    rest = {i: [np.array(x.get("translation", (0, 0, 0)), float), np.array(x.get("rotation", (0, 0, 0, 1)), float)] for i, x in enumerate(f.N)}
    for sc in sorted(x for x in f.lco["parts"] if x.startswith("scarf:")):
        low, mine = {}, {}; g = -1 if sc == "scarf:cape" else 1          # a cape is open in front and lies on the back: the same question, straight backwards
        for c, t in when:
            L = settled(f, rest if c == "stand" else f.pose(c, t), sc); W = f.world(L); P = np.stack([W[j] @ f.ibm[k] for k, j in enumerate(f.jo)])
            for top in sorted(x for x in f.lco["parts"] if x.startswith("top:")):
                w = f.worn([top, "bottom:overalls", sc]); sv, st = meshes(f, [n for n in w if n.split("/")[0] == sc], P); T = [sv[st[:, i]] for i in range(3)]
                for n in (n for n in w if n.split("/")[0] in ("bottom:overalls", top)):
                    for p in f.M[n]:
                        v = p["v"]; k = (v[:, 1] > 0.89) & (v[:, 1] < 1.07) & (v[:, 2] * g > 0.03) & (np.abs(v[:, 0]) < 0.13) & (p["n"][:, 2] * g > -0.2)
                        if not k.any(): continue
                        x = f.skin(p, P, k); b = reach(x - [0, 0, 0.06 * g], np.tile([0, 0, 1.0 * g], (len(x), 1)), *T, 0.12, True) - 0.06; own = n.startswith("bottom"); d = mine if own else low; e = "%s%s" % (top[4:], " " + p["mat"].split(".")[0] if own else "")
                        if np.isfinite(b).any(): d[e] = min(d.get(e, (9.0,)), (float(np.nanmin(b)), int((b < 0).sum()), "%s %.1f s" % (c, t)))
        bad = {k: v for k, v in mine.items() if v[0] < 0}; far_ = min(mine.items(), key=lambda a: a[1][0]) if mine else ("none", (0, 0, ""))
        say(bool(mine) and not bad, "%s over the overalls (%d moments, hanging): %s; the tops themselves (told, not judged): least %s" % (sc, len(when), "; ".join("%s comes out %.1f mm, %d points, %s" % (k, -1000 * v[0], v[1], v[2]) for k, v in bad.items()) or "least room %.1f mm (%s)" % (1000 * far_[1][0], far_[0]), ", ".join("%s %+.1f" % (k, 1000 * v[0]) for k, v in sorted(low.items(), key=lambda a: a[1][0])[:3])))
def bibend(f, when=(("idle", 0.0), ("idle-2", 2.0), ("look", 2.4), ("shift", 2.8), ("walk", 0.1), ("walk", 0.4), ("bow", 1.0), ("cheer", 0.8), ("dance", 1.0))):
    """the lower end of the narrow bib that is seen in the opening of a jacket: it dives into the trousers in one clean line. Over that line the bib lies on them, never in them.
    Not measured: a run, where the thigh that swings back folds the trousers' front by more than this whole strip is high (the same cloth and colour on both sides of the fold: looked at in pictures)"""
    ps = [p for p in f.M["bottom:overalls/bib-open"] if p["mat"].startswith("bottom.")]; out = []
    for c, t in when:
        P = f.palette(c, t); tv, tt = meshes(f, [n for n in ("bottom:overalls", "bottom:overalls/upper") if n in f.M], P); tt = tt[(np.linalg.norm(tv - f.world(f.pose(c, t))[f.name.index("hips")][:3, 3], axis=1) < 0.30)[tt].any(1)]; A, B, C = (tv[tt[:, k]] for k in range(3)); ys, inn, tot = [], 0, 0
        for p in ps:
            k = np.nonzero((p["v"][:, 1] < 0.750) & (p["v"][:, 2] > 0))[0]
            if len(k) < 8: continue
            x = f.skin(p, P, k); u = f.skin(dict(v=p["v"] - 0.01 * p["n"], w=p["w"], j=p["j"]), P, k) - x; u /= np.maximum(np.linalg.norm(u, axis=1), 1e-9)[:, None]
            g = np.full(len(p["v"]), np.nan); g[k] = reach(x - 0.02 * u, u, A, B, C, 0.04) - 0.02                 # how far it is outside the trousers
            e = np.concatenate([p["t"][:, [0, 1]], p["t"][:, [1, 2]], p["t"][:, [2, 0]]]); a, b = g[e[:, 0]], g[e[:, 1]]; s = (a < 0) != (b < 0); s &= np.isfinite(a) & np.isfinite(b); y = p["v"][:, 1]; ys.append((y[e[:, 0]] + (y[e[:, 1]] - y[e[:, 0]]) * a / np.where(a == b, 1, a - b))[s]); m = np.isfinite(g) & (y > 0.7205); inn += int((g[m] < 0.0003).sum()); tot += int(m.sum())
        ys = np.concatenate(ys); out.append((np.ptp(ys) if len(ys) else 1.0, inn, tot, "%s %.1f s" % (c, t)))
    w = max(out); n = max(out, key=lambda a: a[1]); say(w[0] < 0.004 and n[1] == 0, "overalls under a jacket: the bib goes into the trousers in a line that is %.1f mm high at most (%s); over it %d of %d points in the trousers (%s)" % (1000 * w[0], w[3], n[1], n[2], n[3]))
def lap(f, when=(("sit-down", 0.55), ("sit-down", 0.60), ("sit-down", 0.65), ("sit", 1.6), ("get-up", 0.3), ("get-up", 0.5))):
    """the long skirt covers the lap: of the points of the thighs' skin under it how many look out of the cloth. (They did in the middle of sitting down: a leg whose shin was
    turned about its own axis by 90 degrees took the cloth of the lap to its outer side.) Only the points that look up: those that look level or down see out through the open hem"""
    out = []; ps = [p for n in f.M if n.split("/")[0] == "bottom:longskirt" for p in f.M[n]]
    for c, t in when:
        P = f.palette(c, t); sv, st = [], []; k = 0
        for p in (p for p in ps if not p["mat"].startswith("skin")): v = f.skin(p, P); sv.append(v); st.append(p["t"] + k); k += len(v)
        sv, st = np.concatenate(sv), np.concatenate(st); T = [sv[st[:, i]] for i in range(3)]; hit = []
        for p in (p for p in ps if p["mat"].startswith("skin")):
            k = np.nonzero(p["v"][:, 1] > 0.40)[0]
            if len(k): x = f.skin(p, P, k); u = f.skin(dict(v=p["v"] + 0.01 * p["n"], w=p["w"], j=p["j"]), P, k) - x; u /= np.linalg.norm(u, axis=1)[:, None]; k = u[:, 1] > 0.2; hit.append(np.isfinite(reach(x[k], u[k], *T, 0.30)))
        out.append((1 - np.concatenate(hit).mean(), "%s %.2f s" % (c, t)))
    say(max(out)[0] < 0.06, "long skirt: of the thighs' upper side under it at most %.1f %% looks out (%s; %s)" % (100 * max(out)[0], max(out)[1], ", ".join("%.1f" % (100 * a) for a, _ in out)))
def socks(f, clothes=("top:tee", "bottom:shorts"), when=(("idle", 0.0), ("run", 0.1), ("run", 0.3), ("walk", 0.4), ("sit", 1.6), ("arrive", 0.3), ("leave", 0.2), ("cheer", 0.8), ("hop", 0.25))):
    """the edge where the bare leg's skin ends lies behind the sock or the shoe, all round, also in movement; and so does all the skin that is drawn inside the sock (28 points to a
    triangle, those that lie more than 10 mm under the sock's upper edge on their side of the leg, as the figure is modelled; nearer to it lies the rolled edge, and in sit the loafers'
    instep slides up to 9 mm out of it): not one may lie outside the cloth, not even by a hair's breadth. (At m2 the skin went on 6 cm down inside the boots' sock and came through it in
    shards, 1,077 of 75,681 places on body b)"""
    BC = np.array([(i, j, 6 - i - j) for i in range(7) for j in range(7 - i)], float) / 6; many = lambda v, t: np.einsum("bk,tkc->tbc", BC, v[t]).reshape(-1, 3)
    for sh in ("sneakers", "boots", "loafers", "hightops"):                    # (sandals have no sock and a bare heel: sandal() looks at them)
        n_ = all_ = in_ = all2 = 0; skin_ = [n for n in f.worn(["hair:crop", *clothes, "shoes:" + sh]) if n.startswith("skin:")]; leg = min((n for n in skin_ if n in ("skin:heels", "skin:ankles", "skin:calves", "skin:shins")), key=lambda n: min(p["v"][:, 1].min() for p in f.M[n])); lo = min(p["v"][:, 1].min() for p in f.M[leg])
        legs = [p for n in skin_ if n in ("skin:heels", "skin:ankles", "skin:calves", "skin:shins") for p in f.M[n]]; r2 = np.concatenate([many(p["v"], p["t"]) for p in legs]); shoe = np.concatenate([many(p["v"], p["t"]) for n in f.M if n.split("/")[0] == "shoes:" + sh for p in f.M[n]]); in_sock = {}
        for m in (1, -1):          # the sock's upper edge all round the leg, every 10 degrees, and which points of the skin lie under it
            s_ = shoe[shoe[:, 0] * m > 0]; mid = s_[s_[:, 1] > s_[:, 1].max() - 0.02].mean(0); turn = lambda x: (np.degrees(np.arctan2(x[:, 0] - mid[0], x[:, 2] - mid[2])) // 10).astype(int) + 18; b = turn(s_); up = np.array([s_[b == i, 1].max() if (b == i).any() else 0.0 for i in range(37)]); up[36] = up[0]
            in_sock[m] = (r2[:, 0] * m > 0) & (r2[:, 1] < up[turn(r2)] - 0.010)
        for c, t in when:
            P = f.palette(c, t); W = f.world(f.pose(c, t)); sv, st = meshes(f, [n for n in f.M if n.split("/")[0] == "shoes:" + sh], P); rest = np.concatenate([p["v"] for p in f.M[leg]]); x = np.concatenate([f.skin(p, P) for p in f.M[leg]])
            for sd, m in (("left", 1), ("right", -1)):
                A, B = (W[f.name.index(sd + k)][:3, 3] for k in ("LowerLeg", "Foot")); d = (B - A) / np.linalg.norm(B - A); o = x[(rest[:, 1] < lo + 0.0015) & (rest[:, 0] * m > 0)]; u = o - A; u -= (u @ d)[:, None] * d; u /= np.linalg.norm(u, axis=1)[:, None]; near_ = st[(np.linalg.norm(sv - B, axis=1) < 0.22)[st].any(1)]; n_ += int((~covered(o, u, *(sv[near_[:, k]] for k in range(3)))).sum()); all_ += len(o)
                o = np.concatenate([many(f.skin(p, P), p["t"]) for p in legs])[in_sock[m]]; u = o - A; u -= (u @ d)[:, None] * d; u /= np.linalg.norm(u, axis=1)[:, None]; near_ = st[(np.linalg.norm(sv - B, axis=1) < 0.34)[st].any(1)]; in_ += int((~covered(o, u, *(sv[near_[:, k]] for k in range(3)), back=0.0)).sum()); all2 += len(o)
        say(n_ == 0 and in_ == 0, "%s, shoes:%s: %d of %d points of the skin's lower edge and %d of %d places of the skin inside the sock are not behind it (%d moments)" % (clothes[-1], sh, n_, all_, in_, all2, len(when)))
def cells(x, k=0.05):
    """an order in which neighbours in space come one after the other"""
    c = np.floor(x / k).astype(int); return np.lexsort((c[:, 0], c[:, 2], c[:, 1]))
def pierce(o, e, x, T, ends=None, k=48):
    """every meeting of a way o -> e with a triangle T of the points x: (which way, which triangle, at which part of the way). With `ends` (the two points of x a way
    runs between) the triangles that touch the way are left out"""
    A, B, C = (x[T[:, i]] for i in range(3)); lo, hi = np.minimum(np.minimum(A, B), C), np.maximum(np.maximum(A, B), C); e1, e2 = B - A, C - A; order = cells((o + e) / 2); r = [np.zeros((0, 3))]
    for i in range(0, len(order), k):
        w = order[i:i + k]; a, b = np.minimum(o[w], e[w]), np.maximum(o[w], e[w]); near = np.nonzero(((a.min(0) <= hi) & (b.max(0) >= lo)).all(1))[0]
        I, K_ = np.nonzero(((a[:, None] <= hi[near][None]) & (b[:, None] >= lo[near][None])).all(2)); I, K_ = w[I], near[K_]
        if ends is not None: m = (ends[I][:, :, None] != T[K_][:, None, :]).all((1, 2)); I, K_ = I[m], K_[m]
        q, u = o[I], (e - o)[I]; h = np.cross(u, e2[K_]); d = (e1[K_] * h).sum(1); g = 1 / np.where(np.abs(d) > 1e-14, d, 1e14); s = q - A[K_]; v = g * (s * h).sum(1); c = np.cross(s, e1[K_]); z = g * (u * c).sum(1); t = g * (e2[K_] * c).sum(1)
        m = (v >= 0) & (z >= 0) & (v + z <= 1) & (t > 0) & (t < 1); r.append(np.stack([I[m], K_[m], t[m]], 1))
    return np.concatenate(r)
def coat(f, top="top:trench", rate=20, clips=("walk", "run", "sit", "sit-down", "get-up", "stumble", "cheer", "hop", "arrive", "leave", "arrive-2", "leave-2")):
    """a coat that reaches the knee, over every pair of trousers, in the clips that bend the legs. (1) Tears: a drawn point of a leg with the coat's cloth between itself
    and the leg's own bone is outside the coat; of those that come through more than 25 mm over the coat's hem and are seen: how much of the leg's skin or cloth they
    are (cm2, the most from one of twelve directions round the figure). (2) Folds: edges of the cloth under the belt that go through that same cloth.
    (3) Stumps: points of a leg's cut end (under the coat no upper leg is drawn) that are not inside the closed cloth"""
    V, W, J, T, k0 = [], [], [], [], 0
    for p in f.M[top]: V.append(p["v"]); W.append(p["w"]); J.append(p["j"]); T.append(p["t"] + k0); k0 += len(p["v"])
    V, W, J, T = map(np.concatenate, (V, W, J, T)); _, first, same = np.unique(np.round(V, 5), axis=0, return_index=True, return_inverse=True); T = same.ravel()[T]; V, W, J = V[first], W[first], J[first]; root = np.arange(len(V))
    while True:                                                          # what hangs together, and of that what reaches under the thighs: the coat's lower part
        m = root[T].min(1); r = root.copy()
        for k in range(3): np.minimum.at(r, T[:, k], m)
        if (r == root).all(): break
        root = r
    low = np.full(len(V), 9.0); np.minimum.at(low, root, V[:, 1]); T = T[low[root[T[:, 0]]] < 0.60]; T = T[(V[T][:, :, 1] < 0.86).all(1) & (np.abs(V[T][:, :, 0]) < 0.30).all(1) & (T[:, 0] != T[:, 1]) & (T[:, 1] != T[:, 2]) & (T[:, 0] != T[:, 2])]
    n = np.cross(V[T[:, 1]] - V[T[:, 0]], V[T[:, 2]] - V[T[:, 0]]); n /= np.maximum(np.linalg.norm(n, axis=1), 1e-12)[:, None]; hem = V[T, 1].min(); mid = V[T].mean(1)[:, 1]; under = (n[:, 1] < -0.7) & (mid < hem + 0.03); wall, up = T[~under], mid[~under] - hem; E = np.unique(np.sort(np.concatenate([T[:, [0, 1]], T[:, [1, 2]], T[:, [2, 0]]]), 1), axis=0)
    way = np.array([1.0 if f.name[n].startswith("left") else -1.0 if f.name[n].startswith("right") else 0.0 for n in f.jo])
    shell = dict(v=V, w=W, j=J); res, seen, legs = {}, {}, {}; yaws = np.radians(np.arange(0, 360, 30)); views = np.stack([np.sin(yaws), 0 * yaws, np.cos(yaws)], 1)
    for bt in (x for x in ("jeans", "joggers", "shorts", "skirt", "cargo", "overalls", "longskirt") if "bottom:" + x in f.lco["parts"]):
        drawn = tuple(sorted(m for m in f.worn(["hair:crop", top, "bottom:" + bt, "shoes:sneakers"]) if m.startswith("bottom:") or m in ("skin:upperthighs", "skin:thighs", "skin:shins", "skin:calves"))); seen.setdefault(drawn, []).append(bt)
    for drawn, bt in seen.items():
        # on: which leg a point belongs to, asked from its joints: a wide leg reaches over the middle at rest, and that bit was measured from the other leg's bone
        ps = [p for m in drawn for p in f.M[m]]; v, w, j = (np.concatenate([p[k] for p in ps]) for k in "vwj"); t = np.concatenate([p["t"] + c for p, c in zip(ps, np.cumsum([0] + [len(p["v"]) for p in ps]))])
        _, fi, sa = np.unique(np.round(v, 5), axis=0, return_index=True, return_inverse=True); sa = sa.ravel()[t]; e, c = np.unique(np.sort(np.concatenate([sa[:, [0, 1]], sa[:, [1, 2]], sa[:, [2, 0]]]), 1), axis=0, return_counts=True); rim = fi[np.unique(e[c == 1])]; k = (w * way[j]).sum(1); legs["/".join(bt)] = dict(v=v, w=w, j=j, on=np.where(np.abs(k) > 0.02, k, v[:, 0])), t, rim[(v[rim, 1] > hem) & (v[rim, 1] < 0.70)], np.bincount(t.ravel(), np.repeat(np.linalg.norm(np.cross(v[t[:, 1]] - v[t[:, 0]], v[t[:, 2]] - v[t[:, 0]]), axis=1) / 6, 3), len(v)) * 1e4
    jr = {k: np.linalg.inv(f.ibm[f.jo.index(f.name.index("left" + k))])[1, 3] for k in ("UpperLeg", "LowerLeg", "Foot")}; more = lambda a, *b: max(a, b)
    for c in clips:
        if c not in f.A or (CLIPS and c not in CLIPS): continue
        L = f.length(c); fast = rate * (2 if L < 1 else 1 if L < 3.5 else 0.5); r = res[c] = dict(tear=(0.0, 0, 0, "", 0.0), wide=(0.0, 0, 0, "", 0.0), fold=(0, 0.0), stump=(0, 0.0, ""), n=0)
        for i in range(int(L * fast) + 1):
            tm = min(i / fast, L); P = f.palette(c, tm); Wd = f.world(f.pose(c, tm)); x = f.skin(shell, P); r["n"] += 1; r["fold"] = more(r["fold"], len(np.unique(pierce(x[E[:, 0]], x[E[:, 1]], x, T, E)[:, 0])), tm)
            for bt, (p, t, rim, area) in legs.items():
                q = f.skin(p, P); y = p["v"][:, 1]; o = np.zeros_like(q)
                for sd, m in (("left", 1), ("right", -1)):
                    a, b, d = (Wd[f.name.index(sd + k)][:3, 3] for k in ("UpperLeg", "LowerLeg", "Foot")); on = p["on"] * m > 0; u = np.clip((jr["UpperLeg"] - y) / (jr["UpperLeg"] - jr["LowerLeg"]), 0, 1)[:, None]; w = np.clip((jr["LowerLeg"] - y) / (jr["LowerLeg"] - jr["Foot"]), 0, 1)[:, None]; z = np.where(y[:, None] > jr["LowerLeg"], a + (b - a) * u, b + (d - b) * w); o[on] = z[on]
                on = np.nonzero((y > 0.10) & (y < 0.66))[0]; h = pierce(o[on], q[on], x, wall)
                if len(h):
                    high = np.zeros(len(on)); np.maximum.at(high, h[:, 0].astype(int), up[h[:, 1].astype(int)]); out = on[high > 0.025]; xx = np.concatenate([x, q]); TT = np.concatenate([T, t + len(x)])
                    for u, yaw in zip(views, range(0, 360, 30)):
                        seen_ = np.ones(len(out), bool); seen_[pierce(q[out] + 0.002 * u, q[out] + 1.2 * u, xx, TT)[:, 0].astype(int)] = False; k = "wide" if bt in WIDE else "tear"; r[k] = more(r[k], float(area[out[seen_]].sum()), yaw, len(np.unique(h[:, 0])), bt, tm)
                if len(rim): r["stump"] = more(r["stump"], int((winding(q[rim], *(x[T[:, k]] for k in range(3))) < 0.5).sum()), tm, bt)
    return res, len(T)
# How far coat() may go: (edges folded through the cloth, cm2 of torn leg seen, points of a cut end outside). Not zero, because it is not zero: when the shin swings up
# behind the figure (run, arrive, leave) its calf comes through the cloth beside the vent for two or three frames, and in the floor sit the cloth between the thighs
# lies on itself, turned away from the viewer. The limits stand a little over what was measured on 2026-12-22 (run 205-229 edges, 69-73 cm2; sit 209-452, 10; arrive
# 189-217, 96-112, 26 points of the cut end in the one moment the figure lands; walk 58-83, 0) and far under the coat of two loose fronts that tore open and was
# replaced (walk 564 edges, 189 cm2, 136 points; run 979, 204, 136; sit-down 1729 edges; arrive 916, 213, 136). The poses are the clips' own, WITHOUT the springs.
# Sitting down has 20 points of a cut end, not 0: lane C measured 0 against the old clip; since the figure sits down ON the floor the bare clip lets 16 (a) and 9 (b) of
# about 100 points at the knee's outer side out by at most 9 mm between 0.47 and 0.65 s. With the springs, Full and Light, the coat lies over them: none is seen from
# eight directions (merge2, 2026-12-22).
COAT = {"walk": (130, 5, 0), "stumble": (130, 5, 0), "cheer": (130, 5, 0), "hop": (130, 5, 0), "sit": (520, 20, 0), "sit-down": (520, 20, 20), "get-up": (520, 20, 0),
        "run": (300, 90, 0), "leave": (300, 90, 0), "leave-2": (300, 90, 0), "arrive": (300, 130, 35), "arrive-2": (300, 130, 35)}
# The wide trousers (merge 3: cargo, overalls) have a slim calf of their own under such a coat (tops4.py, split_legs). With it they keep every limit above but one, the
# run: the calf that swings up behind the figure comes through beside the vent in two or three frames, as the jeans' does, and there is more of it: 101 cm2 for the
# jeans' 73 (body a; b 78). The calf is drawn in to 0.78 of its width; without that it was 182 there and 38 when the figure gets up (limit 20,
# now 16). Slimmer does not help: 0.75 gave 103 in the run. No other clip and no other trousers are allowed more
WIDE = {"cargo": {"run": 115}, "overalls": {"run": 115}}
def coats(f):
    r, n = coat(f); say(n > 500, "top:trench: %d triangles of cloth under the belt" % n)
    for c, x in r.items():
        a, b, d = COAT[c]; w = x["wide"]; m = WIDE.get(w[3], {}).get(c, b)
        if w[3]: say(w[0] <= m, "trench, %-8s %5.1f cm2 of a wide leg through it (%s at %.2f s from %d degrees, limit %d)" % (c, w[0], w[3], w[4], w[1], m))
        say(x["fold"][0] <= a and x["tear"][0] <= b and x["stump"][0] <= d, "trench, %-8s %3d edges folded through the cloth (at %.2f s, limit %d), %5.1f cm2 of leg through it (%s at %.2f s from %d degrees, limit %d), %d points of a cut end outside (limit %d); %d moments" % (c, *x["fold"], a, x["tear"][0], x["tear"][3] or "-", x["tear"][4], x["tear"][1], b, x["stump"][0], d, x["n"]))
def meet(f, names, P, is_):
    """points, triangles, outward directions and places in the file of the pieces of these meshes whose material's name is_ right (the foot of a sandal is a piece of the sandal, of skin)"""
    v, t, u, r, k = [], [], [], [], 0
    for n in names:
        for p in f.M[n]:
            if is_(p["mat"]): x = f.skin(p, P); v.append(x); u.append(f.skin({**p, "v": p["v"] + 0.001 * p["n"]}, P) - x); r.append(p["v"]); t.append(p["t"] + k); k += len(x)
    return np.concatenate(v), np.concatenate(t), np.concatenate(u), np.concatenate(r)
SIT = (("sit", 0.0), ("sit", 1.6), ("sit", 3.0), ("sit-down", 1.0), ("sit-down", 1.6), ("get-up", 0.4)); GO = (("idle", 0.0), ("run", 0.1), ("run", 0.3), ("walk", 0.2), ("walk", 0.4), ("arrive", 0.3), ("leave", 0.2), ("cheer", 0.8), ("hop", 0.25), ("stumble", 0.6), ("dance", 1.0))
def sandal(f, when=GO + SIT, edge=0.003):
    """a sandal has no sock: its bare foot is a piece of its own that ends under the ankle strap, where the body's skin begins. Both ends lie behind the strap all round, and no skin that is behind the strap in the file (and
    3 mm from its round edges) comes out through it in movement, also where the ankle bends most (sitting on the floor). Looked at along the skin's own outward direction (the leg's axis says nothing about a folded ankle). In
    the fold between calf and heel the leg's skin and the foot's may meet each other instead of the strap; up to 4 points of about 200 deep in that fold look into the open there (skin beside skin, seen in pictures from all
    sides), so a moment is allowed 4 on body a (a strap 2 mm tighter gives 7 there) and 2 on body b, whose rounder ankle shows fewer: with a's number a tight strap on b went through unseen"""
    may = {"a": 4, "b": 2}[f.lco["build"]]
    w = f.worn(["hair:crop", "top:tee", "bottom:shorts", "shoes:sandals"]); own = [n for n in w if n.startswith("shoes:")]; body = [n for n in w if n.startswith("skin:")]; skin_, cloth = (lambda m: m.startswith("skin.")), (lambda m: not m.startswith("skin.")); all_ = 0; at = ""
    def behind(x, u, m, over, near=0.03):
        out = np.zeros(len(x), bool)
        for v, tr, _, q in over: z = tr[((q[:, 0] * m > 0) & (q[:, 1] < 0.4))[tr].all(1)]; out |= covered(x, u / np.linalg.norm(u, axis=1)[:, None], *(v[z[:, j]] for j in range(3)), near)
        return out
    still = np.stack([np.eye(4)] * len(f.jo)); strap, foot, leg = meet(f, [n for n in own if n.endswith("/strap")], still, cloth), meet(f, own, still, skin_), meet(f, body, still, skin_); top, low = foot[3][:, 1].max(), leg[3][:, 1].min(); pick = []; ends_ = 0
    for i, (x, _, u, r) in enumerate((foot, leg)):
        for m in (1, -1):
            s = np.nonzero((r[:, 1] > 0.08) & (r[:, 1] < 0.13) & (r[:, 0] * m > 0) & (np.abs(r[:, 0]) < 0.3))[0]; up = np.array([0, edge, 0]); ok = behind(x[s], u[s], m, (strap,)); pick.append((i, m, s[ok & behind(x[s] + up, u[s], m, (strap,)) & behind(x[s] - up, u[s], m, (strap,))]))
            ends_ += int((~ok & ((r[s, 1] > top - 0.0015) if i == 0 else (r[s, 1] < low + 0.0015))).sum())
    say(ends_ == 0 and low < top + 0.002, "shoes:sandals: %d points of the foot's upper edge (y %.4f) and the leg's lower edge (y %.4f) are not behind the ankle strap" % (ends_, top, low)); worst = 0
    for c, t in when:
        P = f.palette(c, t); shoe, a, b = meet(f, own, P, cloth), meet(f, own, P, skin_), meet(f, body, P, skin_); k = 0
        for i, m, s in pick: x, _, u, _ = (a, b)[i]; k += int((~behind(x[s], u[s], m, (shoe, (b, a)[i]))).sum()); all_ += len(s)
        worst = max(worst, k); at += " %s %.1f (%d)" % (c, t, k) if k else ""
    say(worst <= may and all_ > 100 * len(when), "shoes:sandals: at most %d of %d points of skin behind the ankle strap come out through it in a moment (allowed %d; %d moments)%s" % (worst, all_ // len(when), may, len(when), at))
def under(f, when=(("idle", 0.0), ("walk", 0.2), ("walk", 0.4), ("walk", 0.62), ("run", 0.12), ("run", 0.36), ("cheer", 0.5), ("hop", 0.4), ("stumble", 0.8), ("dance", 1.0)), may={"boots": 26}):
    """long trousers hide the shaft of a shoe (the parts shoes:<id>/shaft): the edge where the rest of the shoe is cut off there lies behind the trouser leg or its cuff, or behind the shoe itself, from all sides, also in
    movement. An edge that is seen is an empty shell with a straight cut on top (high-tops with one flat cut at y 0.094 showed 55 to 82 of about 200 points). Looked at from 12 directions round the
    figure, level and 25 degrees from above; what counts is the direction with the most points. The boots are allowed 26 of about 145: their own cut was made lower and is seen up to there inside a wide cuff (a now at most 24, b 20: merge 3);
    the number keeps them from getting worse. Sandals: the open end of the bare foot, which their ankle strap covers (16 and 28 points
    were seen under joggers while trousers hid the strap). NOT looked at: sitting on the floor (sit, sit-down, get-up). There the clip folds the foot down in line with the leg and one looks into the trouser leg from the
    front, so the edge of every shoe that is cut off under trousers is seen (high-tops under jeans up to 119 of 146 points, boots look the same); that needs another clip or other hide lists, not another shoe.
    Nor are the moments between these ten: a scan of walk, run and the standing clips, 3 to 12 moments a second, found single moments under jeans where part of the edge touches the hem from inside (high-tops 12 points at run 0.05, 17 at
    arrive 0.25; sandals 40 at arrive 0.25); pictures from five to eight sides show no opening there"""
    def rim(p):
        """points on the open edge of a surface: on a side that only one triangle has"""
        _, same = np.unique(np.round(p["v"] * 1e5).astype(int), axis=0, return_inverse=True); same = same.ravel(); e = np.sort(np.concatenate([same[p["t"]][:, list(i)] for i in ((0, 1), (1, 2), (2, 0))]), 1); u, n = np.unique(e, axis=0, return_counts=True); return np.isin(same, u[n == 1]) & (p["v"][:, 1] > 0.08)
    views = [np.array([np.sin(a) * np.cos(e), np.sin(e), np.cos(a) * np.cos(e)]) for e in np.radians((0, 25)) for a in np.arange(12) * np.pi / 6]; place = lambda v: [tuple(r) for r in np.round(v * 1e5).astype(int)]
    way = np.array([1.0 if f.name[n].startswith("left") else -1.0 if f.name[n].startswith("right") else 0.0 for n in f.jo]); mine = lambda p: (p["w"] * way[p["j"]]).sum(1) > 0           # which leg a point belongs to, by its joints: the wide legs of the cargo trousers and the overalls cross the middle at rest (2 and 12 mm), and by their place those bits fell to the other foot (21 and 33 points "seen" that were covered)
    for sh in sorted({n.split("/")[0] for n in f.M if n.startswith("shoes:")}):
        for bot in ("jeans", "joggers", "cargo", "overalls"):
            w = f.worn(["hair:crop", "top:tee", "bottom:" + bot, sh]); own = [n for n in w if n.startswith("shoes:")]; leg = [n for n in w if n.startswith("bottom:")]; gone = {r for n in f.M if n.split("/")[0] == sh and n not in own for p in f.M[n] for r in place(p["v"])}
            low = lambda p: p["v"][:, 1] < 0.45; E = [(p, np.nonzero([r in gone for r in place(p["v"])])[0]) for n in own for p in f.M[n]]; E = [(p, k) for p, k in E if len(k)]
            if not E and any(p["mat"].startswith("skin.") for n in own for p in f.M[n]): E = [(p, np.nonzero(rim(p))[0]) for n in own for p in f.M[n]]; E = [(p, k) for p, k in E if len(k)]           # a bare foot in open shoes ends in an open edge itself
            if not E:
                if bot == "jeans": print("      %s: what long trousers hide of it is a whole piece (a sock); no edge is cut" % sh)
                continue
            all_ = sum(len(k) for _, k in E); side = np.concatenate([mine(p)[k] for p, k in E]); worst = []
            tr = [(p, p["t"][low(p)[p["t"]].all(1)]) for n in leg + own for p in f.M[n]]; part = [[(p, t[(mine(p)[t].sum(1) > 1) == m]) for p, t in tr] for m in (True, False)]           # each foot against its own trouser leg and shoe
            for c, t in when:
                P = f.palette(c, t); X = {id(p): f.skin(p, P) for p, _ in tr}; x = np.concatenate([X[id(p)][k] for p, k in E]); T = [np.concatenate([X[id(p)][q] for p, q in h]) for h in part]
                worst.append((max(sum(int((~covered(x[side == m] + u * 0.0015, np.repeat(u[None], int((side == m).sum()), 0), *(T[h][:, j] for j in range(3)), 0.8)).sum()) for h, m in enumerate((True, False))) for u in views), "%s %.2f" % (c, t)))
            most = max(worst); lim = may.get(sh[6:], 0); say(all_ > 50 and most[0] <= lim, "%s under %s: of %d points of the open edge at the ankle, at most %d are seen from any side (allowed %d; %d moments%s)" % (sh, bot, all_, most[0], lim, len(when), "; the most: " + most[1] if most[0] else ""))
def cut(f, names, z):
    """where the surface of these meshes crosses the plane across at z, as the model stands in the file: many points"""
    v, t, k = [], [], 0
    for n in names:
        for p in f.M[n]: v.append(p["v"]); t.append(p["t"] + k); k += len(p["v"])
    v, t = np.concatenate(v), np.concatenate(t); c = v[t]; d = c[:, :, 2] - z; k = (d.min(1) < 0) & (d.max(1) > 0); c, d = c[k], d[k]; e = [(0, 1), (1, 2), (2, 0)]
    P = np.stack([c[:, i] + (c[:, j] - c[:, i]) * (d[:, i] / np.where(d[:, i] == d[:, j], 1, d[:, i] - d[:, j]))[:, None] for i, j in e], 1); on_ = np.stack([d[:, i] * d[:, j] < 0 for i, j in e], 1); k = on_.sum(1) == 2; P, on_ = P[k], on_[k]
    q = P[on_].reshape(-1, 2, 3); return np.concatenate([q[:, 0] + (q[:, 1] - q[:, 0]) * x for x in np.linspace(0, 1, 9)])
def phones(f, y=1.486, z=-0.016, a=np.arange(-60, 61, 10)):
    """the headphones on every hair: one pair of cups and one band are seen, the band is a smooth arc over the hair and near it. By angle from the crown, around the middle of the head; tufts, the knot and the puffs may stand out over it.
    One pair and one band by their triangles: a set is 982 to 1,121 (1,278 before what is buried in the cups was taken out, blender/extra.py unseen=); without its band it would be 676 at most, with a second one 1,400 at least"""
    out = []
    for h in sorted(x for x in f.lco["parts"] if x.startswith("hair:")):
        w = f.worn([h, "extra:headphones"]); ph = [n for n in w if n.startswith("extra:headphones")]; hv = cut(f, [n for n in w if n.startswith(("hair:", "skin:head"))], z); bv = cut(f, ph, z); bv = bv[bv[:, 1] > 1.49]
        at = lambda v, k: np.hypot(v[:, 0], v[:, 1] - y)[np.abs(np.degrees(np.arctan2(v[:, 0], v[:, 1] - y)) - k) < 4]; B_, R_ = [at(bv, k) for k in a], [at(hv, k) for k in a]
        if min(map(len, B_)) == 0: out.append((h[5:], 0, 0, 1.0, 1.0)); continue
        mid = [(b.min() + b.max()) / 2 for b in B_]; seen = sum(b.max() > r.max() + 0.002 for b, r in zip(B_, R_)); gap = max(b.min() - r.max() for b, r, k in zip(B_, R_, a) if abs(k) <= 40)
        out.append((h[5:], sum(len(p["t"]) for n in ph for p in f.M[n]), seen, gap, max(abs(mid[i] - (mid[i - 1] + mid[i + 1]) / 2) for i in range(1, len(mid) - 1))))
    bad = [o for o in out if not (960 <= o[1] <= 1180 and o[2] >= {"messy": 5, "puffs": 7, "bun": 12}.get(o[0], 13) and o[3] < 0.022 and o[4] < 0.006)]
    say(not bad, "headphones on %d hairs: %s" % (len(out), ", ".join("%s seen %d of %d, gap %.0f mm, bend %.0f mm" % (o[0], o[2], len(a), 1000 * o[3], 1000 * o[4]) for o in (bad or out))))
def spread(v, t, step=0.0025):
    """points all over a surface, about one every 2.5 mm, always the same ones"""
    c = v[t]; n = np.clip(np.ceil(np.maximum.reduce([np.linalg.norm(c[:, i] - c[:, j], axis=1) for i, j in ((0, 1), (1, 2), (2, 0))]) / step).astype(int), 1, 40); out = []
    for k in np.unique(n):
        i, j = np.meshgrid(np.arange(k + 1), np.arange(k + 1), indexing="ij"); m = i + j <= k; w = np.stack([i[m], j[m], k - i[m] - j[m]], 1) / k; out.append(np.einsum("pk,tkx->tpx", w, c[n == k]).reshape(-1, 3))
    return np.concatenate(out)
def crossings(P, Q, A, B, C):
    """how many of the straight pieces P-Q go through a triangle A B C"""
    e1, e2 = B - A, C - A; d = Q - P; n = 0
    for i in range(len(A)):
        h = np.cross(d, e2[i]); a = h @ e1[i]; f = 1 / np.where(np.abs(a) > 1e-14, a, 1e9); q_ = P - A[i]; u = f * (q_ * h).sum(1); q = np.cross(q_, e1[i]); v = f * (d * q).sum(1); t = f * (q @ e2[i]); n += int(((u > 0) & (v > 0) & (u + v < 1) & (t > 0) & (t < 1) & (np.abs(a) > 1e-14)).sum())
    return n
def gear(f, C=np.array([0, 1.486, -0.016]), deg=3.0):
    """hats on every hair. A hat is ONE shape that hugs the head, and every hair is cut into parts for it (blender/hair.py): hair:<name>/under, which every hat hides; hair:<name>/out,
    a tail or a plait from its tie on, which a hat without an opening hides (beanie, bucket hat) and which comes out through the cap's opening at the back; and the rest, which stays.
    So: a hat hides the headphones; one zone of the hat is drawn; the under part is not drawn and the rest is; the out part is drawn with the cap only; the hat hugs. And nothing of the
    hair goes through a hat:
    - the rest, by direction from the head's middle in cells of 3 degrees: a hair point that is farther out than the hat's cloth in its cell pokes through, where the cell and the cell
      under it are covered by the cloth (so the hair that hangs out under the edge, which is meant to, is not counted, and neither are the lowest 3 degrees of the hat). The cloth is
      sampled every 2.5 mm (the hats are a few large triangles: counting their corner points per cell, as this check once did, would find nearly no cell covered and pass without
      looking). None may poke, on any hair. (The first form of this check let the tail and the plait have 400 such points, fitted to what was there: a slab of hair round the tie.)
    - the out part with the cap: it is outside the cap on purpose, so the count above says nothing about it. It must leave through the opening: none of its edges may pass through the
      cap's cloth (the cloth is the cap's own colours; the hair-coloured cushion in the opening is not cloth).
    - the out part under a hat without an opening is not drawn, but its joints still move (the tail's chain swings whatever is worn). So nothing that IS drawn then may be moved
      by a joint that moves the hidden part, the head's own joints apart: the hair of the head beside a tail sways with the tail, and under a beanie it tore open in a bow.
      That hair is hidden with the tail, and the hat brings the same triangles, moved by the head alone, as a mesh of its own, hat:<name>/nape (blender/hair.py). So such a mesh
      is hair only (the hat's cloth stays one zone), is drawn only when the hat hides the worn hair's out part, every triangle of it is a triangle of that out part, and it is
      counted with the hair in the two rules above. With the cap that hair is drawn as part of the out part: there too it is hair of the head at the hat's edge (counted with
      the points that may not poke through), not what must leave through the opening.
    Hug: seen from the front, over the ears (35 to 75 mm above the head's middle), the hat is at most 15 % wider than the bare head there (the brief's number). HUG names the hats that
    may be wider and says why. The hats that work in another way (BALD: no hair is seen; CONES: on the hair) are looked at in special_hats(), not here."""
    out = []; na, ne = int(360 / deg), int(180 / deg); bare = f.M["skin:head"][0]["v"]; band = lambda v: v[(v[:, 1] > C[1] + 0.035) & (v[:, 1] < C[1] + 0.075), 0]; hw = np.ptp(band(bare)); wide = {}
    def cell(v): d = v - C; return np.clip(np.floor((np.degrees(np.arctan2(d[:, 0], d[:, 2])) + 180) / deg).astype(int), 0, na - 1), np.clip(np.floor((np.degrees(np.arcsin(np.clip(d[:, 1] / np.maximum(np.linalg.norm(d, axis=1), 1e-6), -1, 1))) + 90) / deg).astype(int), 0, ne - 1)
    def edges(p, t): e = np.concatenate([t[:, [0, 1]], t[:, [1, 2]], t[:, [2, 0]]]); e = np.unique(np.sort(e, 1), axis=0); return p["v"][e[:, 0]], p["v"][e[:, 1]]
    def tri(p, V):
        """the triangles of p as the places of their corners among the points V (to 2 thousandths of a mm: the same point moved by other joints is not the same number to the last
        bit); None for one with a corner that is not there"""
        c = np.full(len(p["v"]), -1)
        for i in range(0, len(c), 400): d = np.linalg.norm(p["v"][i:i + 400, None] - V[None], axis=2) < 2e-6; c[i:i + 400] = np.where(d.any(1), np.argmax(d, axis=1), -1)
        return [tuple(sorted(c[t_].tolist())) if (c[t_] >= 0).all() else None for t_ in p["t"]]
    napes_ = [p for n in f.M if n.startswith("hat:") and n.endswith("/nape") for p in f.M[n]]; known = {}
    def parts_(tail):
        """of a hair's out part: its points, every primitive's triangles as places, and those of them that hats bring at rest (the hair of the head in it)"""
        if tail not in known: V = np.concatenate([p["v"] for p in f.M[tail]]); known[tail] = (V, {id(p): tri(p, V) for p in f.M[tail]}, {k for q in napes_ for k in tri(q, V)} - {None})
        return known[tail]
    def moved(p):
        """how much of every point every joint moves"""
        m = np.zeros((len(p["v"]), len(f.jo)))
        for k in range(p["j"].shape[1]): np.add.at(m, (np.arange(len(m)), p["j"][:, k]), p["w"][:, k])
        return m
    own = np.zeros(len(f.jo), bool); napes = [0]
    for p in f.M["skin:head"]: own |= moved(p).max(0) > 1e-6
    for hat in sorted(x for x in f.lco["parts"] if x.startswith("hat:") and x not in BALD + CONES):
        for h in sorted(x for x in f.lco["parts"] if x.startswith("hair:")):
            w = f.worn([h, hat, "extra:headphones"]); ht = [n for n in w if n.startswith("hat:")]; hp = [n for n in w if n.startswith("extra:")]; cloth = [p for n in ht for p in f.M[n] if p["slot"].startswith("hat")]
            nape = [n for n in ht if not any(p["slot"].startswith("hat") for p in f.M[n])]; ht = [n for n in ht if n not in nape]; more = [p for n in nape for p in f.M[n]]          # the hat's meshes without cloth: hair that belongs to the hat
            tv = np.concatenate([spread(p["v"], p["t"]) for p in cloth]); a, e = cell(tv); top = np.zeros((na, ne)); np.maximum.at(top, (a, e), np.linalg.norm(tv - C, axis=1)); cov = top > 0; cov[:, 1:] &= cov[:, :-1].copy()
            under, tail = h + "/under", h + "/out"; head_ = {id(p): np.array([k in parts_(tail)[2] for k in parts_(tail)[1][id(p)]], bool) for p in f.M[tail]} if tail in w else {}          # which triangles of a drawn out part are hair of the head
            hv = np.concatenate([p["v"] for p in f.M[h] + more] + [p["v"][np.unique(p["t"][head_[id(p)]])] for p in f.M.get(tail, []) if id(p) in head_]) if h in w else np.zeros((0, 3)); ha, he = cell(hv); pokes = int((cov[ha, he] & (np.linalg.norm(hv - C, axis=1) > top[ha, he] - 0.001)).sum())
            split = h in w and under not in w and (under in f.M or h == "hair:buzz")          # the buzz cut is stubble on the scalp: nothing of it is in a hat's way, it has no under part
            opening = hat == "hat:cap"; goes = tail not in f.M or (tail in w) == opening; through = 0
            if tail in w:
                A_, B_, C_ = (np.concatenate([p["v"][p["t"][:, k]] for p in cloth]) for k in range(3))
                for p in f.M[tail]: P_, Q_ = edges(p, p["t"][~head_[id(p)]]); near_ = (np.minimum(P_, Q_) < np.maximum.reduce([A_, B_, C_]).max(0) + 0.002).all(1) & (np.maximum(P_, Q_) > np.minimum.reduce([A_, B_, C_]).min(0) - 0.002).all(1); through += crossings(P_[near_], Q_[near_], A_, B_, C_)
            drag = 0; hidden = tail in f.M and tail not in w and h in w
            if hidden: J = ~own & np.logical_or.reduce([moved(p).max(0) > 1e-6 for p in f.M[tail]]); drag = sum(int((moved(p)[:, J].sum(1) > 1e-6).sum()) for p in f.M[h] + more)
            strange = 0          # triangles of a nape that are not hair, or are there without a hidden out part, or are not triangles of that part
            if more:
                there = set().union(*parts_(tail)[1].values()) if hidden else set()
                strange = sum(len(p["t"]) if p["slot"] != "hair" or not hidden else sum(k not in there for k in tri(p, parts_(tail)[0])) for p in more); napes[0] += sum(len(p["t"]) for p in more)
            out.append((hat[4:], h[5:], len(hp), len({n.split("/")[1] for n in ht if "/" in n}), pokes, split, goes, through, drag, strange)); wide[hat[4:]] = np.ptp(band(np.concatenate([p["v"] for p in cloth]))) / hw
    bad = [o for o in out if o[2] or o[3] != 1 or o[4] or not o[5] or not o[6] or o[7] or o[8] or o[9]]; tails = sorted({o[1] for o in out if "hair:" + o[1] + "/out" in f.M})
    say(not bad, "hats on %d hat x hair pairs: no headphones, one zone of cloth, the hair under the hat is a hidden part, no hair point through the hat on any hair (the most %d); %s leave through the cap's opening (edges through its cloth: %d) and are hidden by the hats without one, where nothing that is drawn is moved by a joint of the hidden part (points: %d) and the hair behind the tail is the hat's own, at rest (%d triangles, not of the hidden part: %d); pairs that fail: %s" %
        (len(out), max(o[4] for o in out), " and ".join(tails) or "no hair", sum(o[7] for o in out), sum(o[8] for o in out), napes[0], sum(o[9] for o in out), ", ".join("%s/%s phones %d zones %d pokes %d split %s out %s through %d dragged %d strange %d" % o for o in bad[:12]) or "none"))
    say(all(x <= HUG.get("hat:" + k, 1.15) for k, x in wide.items()), "hats hug: over the ears the bare head is %.0f mm wide, the hats %s of that (at most 115 %%%s)" % (1000 * hw, ", ".join("%s %.1f %%" % (k, 100 * x) for k, x in sorted(wide.items())), "".join("; %s %.0f %%" % (k[4:], 100 * x) for k, x in sorted(HUG.items()) if k[4:] in wide)))
def loose(ps, keep):
    """of the primitives ps only the pieces (triangles that hang together by the places of their points) whose points keep() wants"""
    out = []
    for p in ps:
        v = p["v"].astype(np.float64); at = np.unique(np.round(v, 5), axis=0, return_inverse=True)[1].ravel(); t = at[p["t"]]; g = np.arange(at.max() + 1)
        while True:
            low = g[t].min(1); h = g.copy(); np.minimum.at(h, t, low[:, None]); h = h[h]
            if (h == g).all(): break
            g = h
        k = np.isin(g[at], [x for x in np.unique(g[at]) if keep(v[g[at] == x])]); new = np.cumsum(k) - 1; tk = p["t"][k[p["t"]].all(1)]; out.append({"v": p["v"][k], "t": new[tk]})
    return [p for p in out if len(p["t"])]
def special_hats(f, C=np.array([0, 1.486, -0.016])):
    """the hats that gear() does not look at, and the triangles of all of them.
    BALD, the space helmet and the ninja's hood: with them nothing of any hair is drawn at all, not even a buzz cut or the hair a hat brings for a tail (nape), and no headphones. So nothing but
      cloth may be seen there: from every point of the skin of the head and the neck (1.15 m up: below that is a collar) that is not in the opening for the face, the way straight out must meet
      the hat's cloth, within the room the hat has (hood 8 cm: under the jaw it hangs from the chin to the shoulders; helmet 20: that is from an ear forward to the front of the shell). That finds a hole, and skin that comes through the cloth. The underside of the chin looks at the neck, and the
      shoulders' first centimetre is the tee's (the widest neck hole there is): there the way may meet those instead. The same for a beard, the stubble and the mouth under the hood.
      All of that once for every shape of the face (for the hood also every nose and every pair of ears; a jaw that is moved 11 mm out takes the cloth along, so the room under it is 1 cm more there). And two things a point of the skin does not tell: looked at from the front and from both sides,
      up to 60 degrees and from a little above and below, the background is nowhere seen through the hat (between the face and the edge of the opening, under the visor's end); and the chin stays 4 mm behind the helmet's front.
      The hood is also looked at in every clip, a picture each 0.3 s: the chin nods, and must not come out of the cloth under it.
    CONES, the party hat: it hides the headphones and nothing of the hair. Its foot must be at the skull all round (from 4 mm off to 6 mm in: hair or no hair, it cannot float), and on every hair
      (the elastic, the piece that goes under the chin, is not looked at there; its two ends must be inside the foot) at least half of the cone must be seen (a point of it is not seen when hair is farther out than it, in cells of 3 degrees seen from the head's middle, or right over it)."""
    hats = sorted(x for x in f.lco["parts"] if x.startswith("hat:")); hairs = sorted(x for x in f.lco["parts"] if x.startswith("hair:")); cloth = lambda hat: [p for m in (hat + "/fit", hat + "/collar") if m in f.M for p in f.M[m]]; tris = lambda ps: [np.concatenate([p["v"][p["t"][:, k]] for p in ps]) for k in range(3)]
    n = {h[4:]: sum(len(p["t"]) for m in f.M if m.split("/")[0] == h for p in f.M[m] if p["slot"].startswith("hat")) for h in hats}; say(all(k <= (4500 if h == "helmet" else 3000) for h, k in n.items()), "triangles of the hats: %s (at most 3000, the helmet 4500)" % ", ".join("%s %d" % x for x in sorted(n.items())))
    for hat in (h for h in BALD if h in hats):
        seen = sorted({m for h in hairs for m in f.worn([h, hat, "extra:headphones"]) if m.startswith(("hair:", "extra:", hat + "/nape")) or any(p["slot"] == "hair" for p in f.M[m])}); say(not seen, "%s: on %d hairs nothing of the hair and no headphones are drawn%s" % (hat, len(hairs), ": " + " ".join(seen) if seen else ""))
        room, away = (0.08, lambda v: (v[:, 1] > 1.386) & (v[:, 1] < 1.506) & (v[:, 2] > 0.02)) if hat == "hat:ninja" else (0.20, lambda v: (np.abs(v[:, 0]) < 0.166) & (v[:, 1] > 1.22) & (v[:, 1] < 1.545) & (v[:, 2] > -0.02))
        LOOKS = [("%s %s" % (r, c["id"]), c.get("bones", {})) for r in (("face-shape",) if hat == "hat:helmet" else ("face-shape", "nose", "ears")) for c in f.lco["rows"][r]["choices"]]; hidden_ = [m for m in f.worn([hat, "top:tee"]) if m.startswith(("skin:", "top:"))]
        for look, bones in LOOKS:                # each shape of the face: its bones move the skin by up to 11 mm, the hood goes along and the helmet does not
            P = shaped(f, bones); T_ = tris(bent(f, cloth(hat), P)); BODY = tris(bent(f, f.M["skin:head"] + [p for m in f.worn(["top:tee"]) if m.startswith("top:") for p in f.M[m]], P))
            for what, names in (("the skin", ["skin:head"]),) + ((("beards and mouths", [m for m in f.M if m in ("mark:beard", "mark:stubble", "mark:goatee", "mark:moustache") or m.startswith("mouth:")]),) if hat == "hat:ninja" else ()):
                ps = bent(f, [p for m in names for p in f.M[m]], P); v, u = (np.concatenate([p[k] for p in ps]) for k in "vn"); k = (v[:, 1] > 1.15) & ~away(v); v, u = v[k], u[k]; o = ~covered(v, u, *T_, room + (0.01 if bones and hat == "hat:ninja" else 0)); i = np.where(o)[0]; o[i] = ~covered(v[i] + 0.001 * u[i], u[i], *BODY, 0.14); say(o.sum() == 0, "%s, %s: %d of %d points of %s outside the opening are not behind the cloth%s" % (hat, look, o.sum(), len(v), what, "" if not o.any() else " (at %s)" % ", ".join("%.3f %.3f %.3f" % tuple(x) for x in v[o][:4])))
            if not look.startswith("face-shape"): continue
            if hat == "hat:helmet":              # the chin: whatever lies lower than the opening's edge is behind the shell's front or the ring under it, with 4 mm to spare
                v, u = (np.concatenate([p[k] for p in bent(f, f.M["skin:head"], P)]) for k in "vn"); k = (v[:, 1] > 1.19) & (v[:, 1] < 1.236) & (v[:, 2] > 0.04) & (np.abs(v[:, 0]) < 0.10); v, u = v[k], u[k]; z = np.zeros_like(v) + [0, 0, 1.0]; o = [int((~covered(v + mm * 0.001 * u, z, *T_, 0.20)).sum()) for mm in (0, 4)]
                say(o[1] == 0, "%s, %s: of %d points of the chin %d are in front of the helmet, %d less than 4 mm behind it" % (hat, look, len(v), o[0], o[1] - o[0]))
            W, R_ = (np.stack(tris(bent(f, ps, P)), 1) for ps in (cloth(hat), [p for m in hidden_ if not m.startswith("hat:") for p in f.M[m]])); at = [(y, p) for p in (0, -10, 10) for y in range(-60, 61, 10 if p == 0 else 20)]; n_ = {k: see_through(W, R_, *k) for k in at}; k = max(n_, key=lambda k: n_[k][0])
            say(n_[k][0] == 0, "%s, %s: from %d sides nothing of what is behind the figure is seen through the opening%s" % (hat, look, len(at), "" if not n_[k][0] else ": seen from %d; the most, %d places of 1.5 mm, from %d degrees, %d up (at %.3f, %.3f)" % ((sum(x[0] > 0 for x in n_.values()), n_[k][0]) + k + n_[k][1])))
        if hat == "hat:ninja":
            # and when it moves: a chin that nods must not come out of the cloth under it (a point is out when the cloth is more than 1 mm behind it and none is before it). At the shoulder (under 1.18 m) the hood goes in: not looked at
            c = max(cloth(hat), key=lambda p: len(p["t"])); t = c["t"][(c["v"][c["t"], 1].min(1) < 1.34)]; on = [(p, np.where((p["v"][:, 1] > 1.18) & (p["v"][:, 1] < 1.325) & (p["v"][:, 2] > -0.07))[0]) for p in f.M["skin:head"]]; worst = (0, "", 0.0); n_ = 0
            for k in (k for k in f.A if k != "model" and not k.endswith("-m")):
                for x in np.arange(0, f.length(k), 0.3):
                    M_ = f.palette(k, x); T = f.skin(c, M_)[t]; v = np.concatenate([f.skin(p, M_, i) for p, i in on]); u = np.concatenate([np.einsum("vij,vj->vi", np.einsum("vk,vkij->vij", p["w"][i], M_[p["j"][i]])[:, :3, :3], p["n"][i]) for p, i in on]); u /= np.linalg.norm(u, axis=1)[:, None]
                    q = covered(v - 0.001 * u, -u, T[:, 0], T[:, 1], T[:, 2], 0.03); q[q] = ~covered(v[q], u[q], T[:, 0], T[:, 1], T[:, 2], 0.08); worst = max(worst, (int(q.sum()), k, float(x))); n_ += 1
            say(worst[0] == 0, "%s: in %d moments of all clips no point of the chin and the neck comes out of the cloth%s" % (hat, n_, "" if not worst[0] else " (%d in %s at %.1f s)" % worst))
    for hat in (h for h in CONES if h in hats):
        cone = loose(cloth(hat), lambda v: v[:, 1].min() > 1.45); V = np.concatenate([p["v"] for p in cone]); wrong = [h for h in hairs if set(f.worn([h, hat, "extra:headphones"])) != set(f.worn([h])) | {hat + "/fit"}]; say(not wrong, "%s: on %d hairs the whole hair is drawn, and no headphones%s" % (hat, len(hairs), ": " + " ".join(wrong) if wrong else ""))
        S_ = tris(f.M["skin:head"]); d = (V - C) / np.linalg.norm(V - C, axis=1)[:, None]; low = np.where(covered(V + 0.004 * d, -d, *S_, 0.010))[0]; gap = 9.0
        if len(low) > 2: q = V[low] - V[low].mean(0); up = V[np.linalg.norm(V - V[low].mean(0), axis=1).argmax()] - V[low].mean(0); up /= np.linalg.norm(up); u = np.cross([0, 0, 1.0], up); u /= np.linalg.norm(u); ax = np.arctan2(q @ u, q @ np.cross(up, u)); gap = np.diff(np.sort(np.append(ax, ax.min() + 2 * np.pi))).max()   # round the cone's own axis (it leans); it has a line each 18 degrees
        say(np.degrees(gap) < 20, "%s: its foot is at the skull all round (%d points at it, the widest gap between two %.0f degrees)" % (hat, len(low), np.degrees(gap)))
        ends = []; up = V[low].mean(0) - V[np.linalg.norm(V - V[low].mean(0), axis=1).argmax()]; up /= -np.linalg.norm(up)          # the elastic's two ends: its edges with one triangle only. Along the cone's axis each must meet the cone over it, or the elastic ends in the open
        for p in loose(cloth(hat), lambda v: v[:, 1].min() <= 1.45):
            _, w = np.unique(np.round(p["v"], 6), axis=0, return_inverse=True); w = w.ravel()[p["t"]]; w = w[(w[:, 0] != w[:, 1]) & (w[:, 1] != w[:, 2]) & (w[:, 2] != w[:, 0])]; e, k = np.unique(np.sort(np.concatenate([w[:, [0, 1]], w[:, [1, 2]], w[:, [2, 0]]]), axis=1), axis=0, return_counts=True); ends.append(_[np.unique(e[k == 1])])
        ends = np.concatenate(ends) if ends else np.zeros((0, 3)); inside = covered(ends, np.broadcast_to(up, ends.shape), *tris(cone), 0.30); say(len(ends) >= 6 and inside.all(), "%s: both ends of the elastic are inside the cone's foot (%d of %d points at its ends)" % (hat, inside.sum(), len(ends)))
        P = np.concatenate([spread(p["v"], p["t"]) for p in cone]); P = P[::max(len(P) // 4000, 1)]; share = {}
        cell = lambda q: (np.floor((np.degrees(np.arctan2(q[:, 0], q[:, 2])) + 180) / 3).astype(int) % 120) * 60 + np.clip(np.floor((np.degrees(np.arcsin(np.clip(q[:, 1] / np.linalg.norm(q, axis=1), -1, 1))) + 90) / 3).astype(int), 0, 59)
        for h in hairs:
            far = np.zeros(7200); H = np.concatenate([spread(p["v"], p["t"], 0.006) for m in f.worn([h]) if m.startswith("hair:") for p in f.M[m]]) - C; np.maximum.at(far, cell(H), np.linalg.norm(H, axis=1)); share[h[5:]] = float((np.linalg.norm(P - C, axis=1) > far[cell(P - C)]).mean())
        k = min(share, key=share.get); say(share[k] >= 0.50, "%s: at least %.0f %% of the cone stand out of the hair (%s; at least 50; %s)" % (hat, 100 * share[k], k, ", ".join("%s %.0f" % (a, 100 * x) for a, x in sorted(share.items()))))
def bare_hair(f):
    """hair without a hat is the hair in one piece. Every hair is cut into parts for hats (gear() above), and where it stays thick under a hat a lid closes it; none of that may be
    seen when no hat is worn (the first cut drew a line round the bare hair: its lid stood 0.8 mm out of the hair, and it took its own shade). So:
    - at every place where the part that a hat hides and another part of the hair both have a point, they have a point that is the same in everything that is drawn: normal, shade
      and tone, weights, place on the picture of strands. Then the cut cannot show, standing or moving. (The cut makes such points by construction; a hair has hundreds. Where the
      hair in one piece already had two points at one place, a seam of its picture of strands, it is enough that one of them is on both sides.) And those points are on the cut.
    - the lid is not seen. Its triangles lie on the cut (blender/hair.py: under() is 0 there) and face as the cut does. From each of its points that is not a point of the hair's
      own surface, and from the middle of each of its triangles, every way out over the side it faces must be stopped by what is drawn without a hat: the hair's other triangles
      or the head. 13 ways each: straight, six at 40 degrees from that and six at 75 (blender/hair.py: seen()). (A lid can only be seen from the side it faces.)"""
    sys.path.insert(0, os.path.join(presets.H, "blender")); sys.dont_write_bytecode = True
    import hair; from body import Body
    B = Body(f.lco["build"]); R = B.rig; out = []; key = lambda v: [x.tobytes() for x in np.ascontiguousarray(v, np.float32)]
    def joint(n):                                # the file's points are in the T-pose, the cut is made in the pose the figure is modelled in: there (a spring joint has its parent's matrix)
        while f.name[n] not in R.idx: n = f.par[n]
        i = R.idx[f.name[n]]; inv = np.eye(4); inv[:3, 3] = -R.rest[i]; return R.model[i] @ inv
    P = np.stack([joint(n) for n in f.jo])
    def model(p):
        if "vm" not in p: m = np.einsum("vk,vkij->vij", p["w"], P[p["j"]]); p["vm"] = np.einsum("vij,vj->vi", m[:, :3, :3], p["v"]) + m[:, :3, 3]; n = np.einsum("vij,vj->vi", m[:, :3, :3], p["n"]); p["nm"] = n / np.maximum(np.linalg.norm(n, axis=1), 1e-12)[:, None]
        return p
    HEAD = [model(p) for p in f.M["skin:head"]]
    def rows(p):
        a = p["a"]; x = [p["n"], p["w"], p["j"]] + [f.acc(a[k]) for k in ("COLOR_0", "TEXCOORD_0") if k in a]; return [tuple(np.round(np.concatenate([y[i].ravel() for y in x]), 5)) for i in range(len(p["v"]))]
    for h in sorted(x for x in f.lco["parts"] if x.startswith("hair:")):
        if h + "/under" not in f.M: continue
        cutf = hair.under(B, hair.HAT_CUT.get(h[5:], hair.HAT_CUT[""])); U = [model(p) for p in f.M[h + "/under"] if p["slot"] == "hair"]; T_ = [model(p) for p in f.M.get(h + "/out", []) if p["slot"] == "hair"]; O = [model(p) for p in f.M[h] if p["slot"] == "hair"] + T_
        there = {}
        for p in O:
            for k, r in zip(key(p["v"]), rows(p)): there.setdefault(k, set()).add(r)
        mine = {}
        for p in U:
            for k, r in zip(key(p["v"]), rows(p)):
                if k in there: mine.setdefault(k, set()).add(r)
        shared = len(mine); same = sum(bool(r & there[k]) for k, r in mine.items())
        uk = {k for p in U for k in key(p["v"])}; lid = out_ = 0; off = 0.0; R_ = [p for p in f.M[h] if p["slot"] == "hair"]; X = []; O_ = []
        for p in R_ + T_:          # (the lid's piece over hair that sways with a tail is in the out part, with that hair)
            v = p["vm"]; u = cutf(v); g = np.stack([cutf(v + d) - cutf(v - d) for d in np.eye(3) * 0.0005], 1); g /= np.linalg.norm(g, axis=1)[:, None]; sh = np.array([k in uk for k in key(p["v"])]); mine_ = not any(p is q for q in T_); off = max(off, float(np.abs(u[sh]).max()) if sh.any() and mine_ else 0.0)          # (the out part meets the under part along its own cut too, which is not the hat's)
            on = (np.abs(u) < 6e-4) & ((g * p["nm"]).sum(1) > 0.9995) & ~sh          # a point of the lid: on the cut (its rings lie 0.4 mm under it) and facing as the cut does; the hair's own points face as the hair does
            tl = (np.abs(u) < 6e-4)[p["t"]].all(1) & on[p["t"]].any(1); T_l = p["t"][tl]; c = v[T_l].mean(1); gc = np.cross(v[T_l[:, 1]] - v[T_l[:, 0]], v[T_l[:, 2]] - v[T_l[:, 0]])          # a triangle of the lid: all of it on the cut, one of its corners such a point. It faces the way its corners go round
            if not mine_: on &= np.isin(np.arange(len(v)), T_l)          # (a tail passes through the cut uncut: a point of its own surface may lie on the cut and face as it does; only what is in a lid's triangle is a lid's point there)
            X.append((np.concatenate([v[on], c]), np.concatenate([p["nm"][on], gc]))); O_.append(v[p["t"][~tl]]); lid += int(tl.sum())
        A_, B_, C_ = (np.concatenate([p["vm"][p["t"][:, k]] for p in U + HEAD] + [x[:, k] for x in O_]) for k in range(3))
        for o_, n_ in X:
            if len(o_): out_ += int(hair.seen(o_, n_, A_, B_, C_).sum())
        out.append((h[5:], shared, shared - same, lid, out_, off))
    bad = [o for o in out if o[1] < 40 or o[2] or o[4] or o[5] > 5e-5]
    say(not bad and len(out) >= 14, "bare hair is the hair in one piece on %d hairs: where the part under a hat meets the rest (%d to %d places a hair) both have the same point (places where they differ: %d); the lids (%d triangles in all) are not seen from any side (points and triangles with a free way out: %d)%s" %
        (len(out), min(o[1] for o in out), max(o[1] for o in out), sum(o[2] for o in out), sum(o[3] for o in out), sum(o[4] for o in out), "" if not bad else ": " + ", ".join("%s shared %d differing %d lid %d seen %d, off the cut %.2f mm" % (o[:5] + (1000 * o[5],)) for o in bad)))
BALD, CONES = ("hat:helmet", "hat:ninja"), ("hat:party",)          # special_hats()
HUG = {"hat:crown": 1.22, "hat:tricorn": 1.66}          # wider over the ears than a cap's 115 %: a crown's band stands off the head, for its velvet cap is inside it, and leans out to its points; a tricorn's brim goes round there
def meets(o, u, A, B, C, far=0.08):
    """does the way from each point o along u meet a triangle further on (as covered, but slivers and triangles seen edge-on are left out: their numbers are noise, and a hit at the point itself does not count)"""
    e1, e2 = B - A, C - A; big = np.linalg.norm(e1, axis=1) * np.linalg.norm(e2, axis=1); keep = np.linalg.norm(np.cross(e1, e2), axis=1) > 1e-3 * big; A, e1, e2, big = A[keep], e1[keep], e2[keep], big[keep]; hit = np.zeros(len(o), bool)
    for i in range(len(o)):
        h = np.cross(u[i], e2); a = (e1 * h).sum(1); ok = np.abs(a) > 1e-4 * big; f = 1 / np.where(ok, a, 1.0); q_ = o[i] - A; v = f * (q_ * h).sum(1); q = np.cross(q_, e1); w = f * (q @ u[i]); t = f * (e2 * q).sum(1); hit[i] = (ok & (v >= -1e-4) & (w >= -1e-4) & (v + w <= 1 + 1e-4) & (t > 0.0005) & (t < far)).any()
    return hit
STANDS = ((None, 0.0), ("idle", 0.0), ("idle-2", 2.0), ("look", 2.4), ("shift", 2.8), ("walk", 0.5))          # (None: as the figure is modelled)
def over_tops(f, most=4, when=STANDS):
    """the scarf's two hanging ends lie over every top (blender/gear.py: UNDER): points of their outer side, seven to a triangle, from which the level way out (the side's own direction, without its up or down) meets a top's cloth, as the figure is modelled and in five moments of standing and walking, each after the ends' springs have settled (File.settled). (m2 was only looked at as it is modelled, where the springs do nothing: 0 points under any top. Settled, gravity drew body b's ends into its chest: MEASURED.) A new top that is thicker than the others on the chest shows here; one that hides the ends (the poncho) is not asked. The loop round the neck is not looked at (it is pressed into a thick top's chest: all above 1.08), nor is the bag's strap (it lies over the skin only and sinks into the puffer and the vest under body b's chest: 66 and 34 points of it at the merge of the tops of M2a)"""
    own = lambda k: [n for n in f.M if n.split("/")[0] == k]; mid = lambda p: (lambda N: N / np.maximum(np.linalg.norm(N, axis=1), 1e-9)[:, None])(p["n"][p["t"]].mean(1)); tops = sorted(x for x in f.lco["parts"] if x.startswith("top:") and "scarf/ends" not in f.lco["parts"][x]["hides"]); res = {t: [] for t in tops}
    ends = [(p, p["t"][(mid(p)[:, 2] > 0.3) & (p["v"][p["t"]].mean(1)[:, 1] < 1.080) & (p["v"][p["t"]].mean(1)[:, 2] > 0.03)]) for n in own("scarf:wrap") for p in f.M[n]]
    for c, at in when:
        W = f.settled(c, at, "scarf:wrap"); put = lambda p: f.skin(p, W); P, U = [], []
        for p, tri in ends:
            T = put(p)[tri]; N = np.cross(T[:, 1] - T[:, 0], T[:, 2] - T[:, 0]); N /= np.maximum(np.linalg.norm(N, axis=1), 1e-9)[:, None]
            for a, b_, c_ in ((1, 0, 0), (0, 1, 0), (0, 0, 1), (.5, .5, 0), (.5, 0, .5), (0, .5, .5), (1 / 3, 1 / 3, 1 / 3)): P.append(T[:, 0] * a + T[:, 1] * b_ + T[:, 2] * c_); U.append(N * [1, 0, 1])
        P, U = np.concatenate(P), np.concatenate(U); U /= np.maximum(np.linalg.norm(U, axis=1), 1e-9)[:, None]
        for t in tops:
            tri = []
            for n in own(t):
                for p in f.M[n]: v = p["v"][p["t"]]; tri.append(put(p)[p["t"]][(v[:, :, 2].max(1) > 0.0) & (v[:, :, 1].max(1) > 0.85) & (np.abs(v[:, :, 0]).min(1) < 0.25)])
            tri = np.concatenate(tri); res[t].append((int(meets(P, U, *(tri[:, k] for k in range(3))).sum()), c or "as modelled"))
    worst = [(t[4:],) + max(r) for t, r in res.items()]; bad = [r for r in worst if r[1] > most]
    say(not bad, "scarf ends (%d points) over %d tops in %d moments: at most %d points under a top's cloth (%s)" % (len(P), len(tops), len(when), most, ", ".join("%s %d in %s" % r for r in (bad or [r for r in worst if r[1]])) or "none under any"))
def low_tops(f, least=0.680):
    """no top's body cloth hangs lower than this over the hips. The skirt hangs out over the thighs' padded colliders once it has settled (the engine does that, a still too; nothing here can), and below about 0.69 it stands further out than a top's lower edge: the first cardigan, with its edge at 0.655, had the skirt up to 61 mm outside its band in every standing picture (edge at 0.685: 16 mm, 0.695: 2 mm, 0.700: none, and that is where it is now). Those numbers are from the time when the thighs' pad for the skirt was 90 mm; it is 55 now (sway.py THIGH_PAD), the skirt stands out less and the bound is on the safe side. A top that is meant to be longer has to hide the skirt or to get a rule of its own in the engine.
    The trench coat hides the skirt, so it is not asked. The poncho (0.678) hangs 2 to 4 cm off the body on chains of its own that keep clear of the thighs: 0.675 for it,
    judged from pictures (merge 2, sheets d-poncho: no skirt outside the hem on either body)"""
    own = {"top:poncho": 0.675}
    legs = [k for k, j in enumerate(f.jo) if f.name[j] in ("hips", "leftUpperLeg", "rightUpperLeg")]; res = []
    for t in sorted(x for x in f.lco["parts"] if x.startswith("top:") and "bottom:skirt" not in f.lco["parts"][x]["hides"]):
        ys = [p["v"][(p["w"] * np.isin(p["j"], legs)).sum(1) > 0.5][:, 1] for n in f.M if n.split("/")[0] == t for p in f.M[n]]; res.append((t[4:], min(float(y.min()) for y in ys if len(y))))
    bad = [r for r in res if r[1] < own.get("top:" + r[0], least)]
    say(not bad, "lower edges of %d tops over the hips: none under %.3f, where the settled skirt stands out (%s)" % (len(res), least, ", ".join("%s %.3f" % r for r in (bad or sorted(res, key=lambda r: r[1])[:3]))))
def scarves(f):
    """the long scarves (blender/gear2.py), at rest. The striped scarf: its hanging end shows at least 5 bands of the two colours, ends at the hip, and no top stands
    out in front of it. The cape: three chains of five sway joints (16 bones at most), a hem a hand under the knees, wider there than at the shoulders, and no top
    stands out behind it below the shoulder blades (a hoodie's hood and a collar lie over its upper edge by design, so that is counted below y 1.00 only).
    With the springs stepped, in clips, the same is judged by the test crates/lco-avatar/tests/avatar_sprung.rs"""
    S = f.J["extensions"]["VRMC_springBone"]["springs"]; own_ = lambda k: [q for n in f.M if n.split("/")[0] == k for q in f.M[n]]; cell = lambda v: (np.round(v[:, 0] / 0.012).astype(int), np.round(v[:, 1] / 0.012).astype(int))
    def far(V, z):      # per 12 mm cell (x, y) the farthest point in direction z (+1 front, -1 back)
        o = {}
        for k, d in zip(zip(*cell(V)), V[:, 2] * z): o[k] = max(o.get(k, -9), d)
        return o
    def over(V, z, y0, y1, zone):     # (tops that hide the garment's zone are left out: a poncho lies over a scarf's end and a cape's shoulders) how many millimetres the worst top stands out of the garment's own far side in its cells between two heights
        m = (V[:, 1] > y0) & (V[:, 1] < y1) & (V[:, 2] * z > 0.02); own = far(V[m], z); worst = (0.0, "")
        for t in sorted(x for x in f.lco["parts"] if x.startswith("top:") and "scarf/" + zone not in f.lco["parts"][x]["hides"]):
            tv = np.concatenate([q["v"] for n in f.worn([t]) if n.startswith("top:") for q in f.M[n]]); tv = tv[(tv[:, 1] > y0) & (tv[:, 1] < y1) & (tv[:, 2] * z > 0.02)]
            for k, d in far(tv, z).items():
                if k in own and 1000 * (d - own[k]) > worst[0]: worst = (1000 * (d - own[k]), t[4:])
        return worst
    ps = f.M["scarf:stripes/ends"]; tail = []
    for i, q in enumerate(ps):
        c = q["v"][q["t"]].mean(1); nz = q["n"][q["t"]].mean(1)[:, 2]; m = (c[:, 1] < 1.03) & (c[:, 1] > 0.80) & (nz > 0.7); tail += [(y, i) for y in c[m, 1]]
    tail.sort(); runs = [k for j, (y, k) in enumerate(tail) if j == 0 or tail[j - 1][1] != k]; V = np.concatenate([q["v"] for q in ps]); lo = V[:, 1].min(); w = over(V, 1, 0.80, 1.02, "ends")
    say(len(ps) == 2 and len(runs) >= 5 and 0.70 < lo < 0.80 and w[0] <= 0, "striped scarf: %d bands of two colours on the hanging end, it ends at %.3f m (the hip), no top stands out in front of it (worst %+.1f mm %s)" % (len(runs), lo, w[0], w[1]))
    ch = [x for x in S if x["name"].startswith("swCape")]; V = np.concatenate([q["v"] for q in own_("scarf:cape")]); lo = V[:, 1].min(); wd = lambda y: np.ptp(V[np.abs(V[:, 1] - y) < 0.02, 0]); w = over(V, -1, lo + 0.02, 1.00, "shoulders")
    say(len(ch) in (3, 4, 5) and sum(len(x["joints"]) for x in ch) <= 16 and 0.28 < lo < 0.40 and wd(lo + 0.03) > wd(1.05) + 0.05 and w[0] <= 0,
        "cape: %d chains, %d sway bones (16 at most), hem at %.3f m (a hand under the knees), %.2f m wide there and %.2f m at the blades, no top stands out behind it (worst %+.1f mm %s)" % (len(ch), sum(len(x["joints"]) for x in ch), lo, wd(lo + 0.03), wd(1.05), w[0], w[1]))
# triangles of a dressed figure in any combination the form offers (the hair under a hat is not drawn and not counted). A number we chose, not a limit of the engine; it was 48000 before the heaviest hat, scarf and bag
# were counted too. MEASURED on an RTX 5070 Ti at its full clock (crates/lco-avatar/tests/avatar_gpu.rs: avatar_dressed_cost), effects Full, pictures sent one after the other without waiting for each: one figure
# 1000 high costs 0.094 ms a picture with 33,000 triangles and 0.114 ms with 53,800, the heaviest outfit of merge 2; the line-up of ten on a screen of 1440 costs 0.82 and 1.00 ms (quiet machine; 1.03 is the median of twelve
# rounds with other jobs running). That is 0.9 millionths of a second for 1,000 triangles: at 64,000 the line-up would come to about 1.1 ms, past the 1 ms that it may cost, which is why the number stays
# (the cape, the striped scarf and the thing in the hand had brought the worst figure to 57,498; it fits again because what is never seen was taken out of the clothes, not because anything on view got coarser)
# Merge 3 raised it from 54,000 to 56,000 for the panel jacket and the costumes (decided by the coordinator, not by the merge): the heaviest set, braid, panel jacket, skirt, sandals, cape, satchel, glasses and
# headphones, came to 54,862 on body a and 54,909 on body b. Ten figures that all wear it cost 1.09 ms in the line-up (one near-quiet round, README.md), a little over the 1 ms
LIMIT = 56000
if __name__ == "__main__":
    F = {n: File(os.path.join(D_, n + ".glb")) for n in NAMES if os.path.exists(os.path.join(D_, n + ".glb"))}; on = lambda k: ONLY is None or k in ONLY
    if on("structure"):
        for n, f in F.items(): structure(f)
    ex = ["eyes:calm", "brows:straight", "mouth:plain"]
    for n, f in F.items():
        if n.startswith("fig"): continue
        b = f.lco["build"]; costumes = sorted(x for x in f.lco["parts"] if x.startswith("outfit:")); has = lambda o: all(x in f.lco["parts"] for x in o); tee = ["hair:crop", "top:tee", "bottom:jeans", "shoes:sneakers"] + ex
        offered = lambda o: [c for c in (CLIPS or f.A) if c not in f.lco["parts"][o].get("not", ())]      # (the dress, the coat and the robe are never seated: the form does not offer them those clips)
        print("body", b)
        if on("proportions"): proportions(f, ["hair:" + ("crop" if b == "a" else "tail"), "top:tee", "bottom:jeans", "shoes:sneakers"] + ex, "tee, jeans, sneakers")
        if on("clips"):
            clips(f, tee)
            for sh in ("boots", "loafers", "hightops", "sandals"): r = clips(f, ["hair:crop", "top:tee", "bottom:shorts", "shoes:" + sh] + ex, False); say(min(x[0] for x in r.values()) > -0.004, "%s: lowest point of all clips %+.1f mm" % (sh, 1000 * min(x[0] for x in r.values())))
        if on("ends"): ends(f)
        if on("frames"): print("body %s in the theme's picture, jacket and boots" % b); frames(f, ["hair:crop", "top:jacket", "bottom:jeans", "shoes:boots"] + ex, b)
        if on("frames") and costumes: print("body %s in the theme's picture, all costumes at once, and boots" % b); frames(f, ["hair:crop", *costumes, "shoes:boots"] + ex, b)
        if on("through"):
            print("body %s: what goes through what" % b)
            todo = [(through, (f, list(o) + ex, "%s, %s" % (o[0][4:], o[1][7:])), dict(only=CLIPS)) for o in ((("top:tee", "bottom:jeans", "hair:crop", "shoes:sneakers"), ("top:jacket", "bottom:shorts", "hair:crop", "shoes:boots", "extra:glasses")) if b == "a" else (("top:hoodie", "bottom:jeans", "hair:crop", "shoes:sneakers"), ("top:shirt", "bottom:skirt", "hair:crop", "shoes:loafers", "extra:glasses")))]
            # M2a: the coat over a skirt and over shorts (the first version tore open there)
            todo += [(through, (f, ["top:trench", "bottom:" + bt, "hair:crop", "shoes:boots"] + ex, "trench, " + bt), dict(only=CLIPS)) for bt in ("skirt", "shorts")]
            # M2b: the hoodie is measured on body b, as above: on body a its fore arm goes 36 mm into the trunk with the jeans already (settle, 0.6 s), which is the hoodie's own matter
            todo += [(through, (f, list(o) + ex, "%s, %s" % (o[0][4:], o[1][7:])), dict(only=CLIPS)) for o in ((("top:tee", "bottom:cargo", "hair:crop", "shoes:boots"), ("top:shirt", "bottom:overalls", "hair:crop", "shoes:sneakers")) if b == "a" else (("top:shirt", "bottom:longskirt", "hair:crop", "shoes:loafers"), ("top:hoodie", "bottom:overalls", "hair:crop", "shoes:boots"))) if has(o)]
            hair = lambda w, what, only: [(through, (f, w + ["hair:long", "shoes:sneakers"] + ex, what), dict(only=only, pairs=[("hair", "upper", 30)], rate=5))] if has(["hair:long"]) else []
            todo += hair(["top:tee", "bottom:jeans"], "long hair on the shoulders", CLIPS)
            for o in costumes: todo.append((through, (f, [o, "hair:crop", "shoes:sneakers"] + ex, o), dict(only=offered(o), pairs=PAIRS + LONG)))
            for o in costumes: todo += hair([o], "long hair on " + o, offered(o))
            each(todo)
        if on("props"):
            print("body %s: what it has in its hand" % b)
            props(f, [o + ex for o in (["hair:crop", "top:tee", "bottom:jeans", "shoes:sneakers"], ["hair:long", "top:puffer", "bottom:skirt", "shoes:sneakers"], ["hair:crop", "top:jacket", "bottom:joggers", "shoes:sneakers", "bag:satchel", "scarf:wrap"], ["hair:crop", "top:hoodie", "bottom:jeans", "shoes:sneakers", "bag:satchel"]) if has(o)])
        if on("bumps"):
            for t in sorted(x for x in f.lco["parts"] if x.startswith("top:")): bumps(f, t, ["hair:crop", t, "bottom:jeans", "shoes:sneakers"] + ex)
            for o in costumes: bumps(f, o, ["hair:crop", o, "shoes:sneakers"] + ex)
        if on("holes") and costumes:
            print("body %s: can one look into a costume" % b); each([(holes, (f, o, sh, "%s, %s" % (o, sh), offered(o) if sh == "sneakers" else [c for c in ("idle", "walk", "run", "arrive", "leave", "stretch") if c in offered(o)]), {}) for o in costumes for sh in ("sneakers", "boots", "loafers")])
        if on("floor") and costumes: each([(floor, (f, o, offered(o)), {}) for o in costumes])
        if on("shape"):
            if WRITE: ALL = json.load(open(SHAPE)) if os.path.exists(SHAPE) else {}; ALL[b] = {o: shape(f, o) for o in costumes}; open(SHAPE, "w").write("{\n" + ",\n".join('"%s": {\n' % k + ",\n".join('  "%s": {\n' % o + ",\n".join("    %s: %s" % (json.dumps(y), json.dumps(r, separators=(",", ":"))) for y, r in q.items() if any(r)) + "}" for o, q in z.items()) + "}" for k, z in sorted(ALL.items())) + "}\n"); print("  written: %s, body %s" % (SHAPE, b))
            else:
                for o in costumes: dents(f, o)
        if on("hems") and has(["top:tee", "top:team", "top:longsleeve", "top:shirt", "top:hoodie", "bottom:skirt", "bottom:joggers", "bottom:shorts"]): hems(f)
        if on("bodice") and has(["bottom:overalls"]): bodice(f)
        if on("bibend") and has(["bottom:overalls"]): bibend(f)
        if on("scarf") and has(["bottom:overalls"]): scarf(f)
        if on("lap") and has(["bottom:longskirt"]): lap(f)
        if on("socks") and has(["shoes:sneakers", "shoes:boots", "shoes:loafers", "shoes:hightops", "bottom:shorts"]): socks(f)
        if on("socks") and has(["outfit:dress"]): socks(f, ("outfit:dress",))      # (the only costume with bare legs)
        if on("socks") and has(["shoes:sandals", "bottom:shorts"]): sandal(f)
        if on("socks") and has(["bottom:jeans", "bottom:joggers", "bottom:cargo", "bottom:overalls"]): under(f)
        if on("coat") and has(["top:trench", "bottom:jeans", "bottom:joggers", "bottom:shorts", "bottom:skirt"]): coats(f)
        if on("phones") and has(["extra:headphones", "hair:curls"]): phones(f)
        if on("gear") and has(["hat:cap", "hat:beanie"]): gear(f); special_hats(f); bare_hair(f)
        if on("over") and has(["scarf:wrap"]): over_tops(f)
        if on("low") and has(["bottom:skirt"]): low_tops(f)
        if on("gear") and has(["scarf:stripes", "scarf:cape"]): scarves(f)
        if on("outfits"): outfits(f, "body " + b, LIMIT)
    if on("presets") and "avatar-a" in F:
        print("presets")
        for p in presets.P: f = F["avatar-" + p["body"]]; n = sum(len(q["t"]) for m in f.worn(p["outfit"]) for q in f.M[m]); say(n <= LIMIT, "%-7s %s %6d triangles" % (p["name"], p["body"], n))
        if "fig" in F: f = F["fig"]; n = sum(len(q["t"]) for m in f.worn(f.lco["default"].split(",")) for q in f.M[m]); say(n <= LIMIT, "fig.glb, default outfit: %d triangles" % n)
    print("%d things are not as they should be%s" % (len(BAD), "" if not BAD else ":\n  " + "\n  ".join(BAD)))
    sys.exit(1 if BAD and not ONLY else 0)

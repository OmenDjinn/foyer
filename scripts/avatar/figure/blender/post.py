# Arrays -> the shipped file: VRM 1.0 bones and expressions, part list, draw order, only the tracks that move, small number types, shared
# pictures. Plain Python with numpy, no Blender. post.py in.pkl out.glb [name]
import sys, os, json, struct, pickle
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__))); sys.dont_write_bytecode = True
import numpy as np
class Sub: pass
from sdf import *
from body import Body, HEIGHT, BODY
from rig import SHAPE, HALF
import clips, face, sway, props, prints
src, dst = sys.argv[1], sys.argv[2]; NAME = sys.argv[3] if len(sys.argv) > 3 else "lco figure"
D = pickle.load(open(src, "rb")); B = Body(D["build"]); R = B.rig
# spring chains for hair, skirt and strings: joints at the end of the rig, weights taken from their parent bones only (sway.py)
SW = sway.plan(B, D); sway.extend(R, SW); sway.apply(R, B, D, SW); SPRING, SPRINGS = sway.data(R, B, SW); SWAY = {j for c in SW for j in c.joints}
props.extend(R, B, D)                                                      # what it has in its hand: one bone in the right hand, the last of the rig (props.py)
def drop(s):
    """takes out the triangles that nobody can ever see (wear.Piece, unseen): after the shade and after the sway chains, whose places are read from the points, so that nothing that stays is moved, shaded or weighed differently"""
    go = s.get("gone"); n = len(s["t"])
    if go is None or not go.any(): return 0
    assert len(go) == n, s["item"]
    t = s["t"][~go]; k = np.unique(t); m = np.zeros(len(s["v"]), np.int64); m[k] = np.arange(len(k)); s["t"] = m[t].astype(np.int32)
    for a in ("v", "n", "w", "uv", "ao", "open", "tone"):
        if s.get(a) is not None: s[a] = s[a][k]
    print("DROPPED", s["item"], s["mat"], n - len(t), "of", n); return n - len(t)
# trousers and skirts under a top: every top reaches at least 5 cm further down than these heights, and what lies above them no picture shows (measured: 60 directions, two moments of every clip, under the six shortest and
# most open tops: tank, vest, cardigan, jacket, shirt, varsity). The overalls are left out, their bib goes on upwards; cargo trousers and long skirt say it themselves (bottoms2.py)
UNDER_TOP = {"bottom:jeans": 0.776, "bottom:joggers": 0.776, "bottom:shorts": 0.776, "bottom:skirt": 0.784}
for s in D["subs"]:
    if s["item"] in UNDER_TOP: g = (s["v"][:, 1] > UNDER_TOP[s["item"]])[s["t"]].all(1); s["gone"] = g if s.get("gone") is None else s["gone"] | g
if os.environ.get("LCO_WHOLE") != "1": print("DROPPED in all", sum(drop(s) for s in D["subs"]), "triangles that nobody can see")          # LCO_WHOLE=1: with them, to compare the pictures
import tops4; tops4.split_legs(D, R); tops4.zones(D)                                          # trousers in two parts, so that a long coat can hide the upper one (tops4.py)
import hair          # hair under a hat: every hair is cut into the part a hat hides and the rest. Last of all, so that hair without a hat is what it was (LCO_HAT_CUT=0 leaves the cut out: to compare pictures of bare hair with and without it)
if os.environ.get("LCO_HAT_CUT") != "0": hair.split(B, D, R.idx["head"])
COL = dict(skin=(.860, .640, .500), hair=(.416, .290, .173), top=(.722, .529, .227), top2=(.255, .205, .165), bottom=(.450, .530, .610), bottom2=(.330, .390, .460),
           shoe=(.353, .227, .149), shoe2=(.560, .430, .290), shoe3=(.141, .102, .082), extra=(.900, .700, .240), extra2=(.130, .135, .150), hat=(.250, .330, .420), hat2=(.870, .850, .800), hat3=(.950, .720, .250), hat4=(.925, .925, .915), hat5=(.640, .070, .120), scarf=(.690, .230, .200), scarf2=(.900, .880, .830), bag=(.470, .320, .200), bag2=(.220, .170, .130), prop=(.780, .240, .200), prop2=(.960, .930, .860), outfit=(.660, .130, .180), outfit2=(.930, .870, .760), outfit3=(.760, .775, .790), outfit4=(.130, .135, .150), outfit5=(.900, .885, .850), eyes=(.330, .210, .120), brows=(.140, .085, .055))
# usual colours of one part, where they are not the slot's (every kind of shoe has its own materials for this)
USUAL = {"shoes:boots": dict(shoe=(.353, .227, .149), shoe2=(.560, .430, .290), shoe3=(.141, .102, .082)), "shoes:loafers": dict(shoe=(.330, .105, .095), shoe2=(.420, .170, .140), shoe3=(.095, .070, .062)),
         "shoes:sneakers": dict(shoe=(.275, .370, .420), shoe2=(.900, .885, .850), shoe3=(.780, .520, .180)),
         "shoes:hightops": dict(shoe=(.660, .085, .085), shoe2=(.930, .910, .870), shoe3=(.110, .110, .130)), "shoes:sandals": dict(shoe=(.360, .220, .130), shoe2=(.600, .460, .300), shoe3=(.130, .100, .080)),
         "top:trench": dict(brass=(.780, .620, .340)),          # buttons and buckle; no look changes this colour
         "prop:controller": dict(prop=(.900, .895, .880), prop2=(.290, .580, .760)), "prop:mug": dict(prop=(.780, .240, .200), prop2=(.960, .930, .860)), "prop:plush": dict(prop=(.430, .690, .640), prop2=(.960, .900, .790)),
         "outfit:dress": dict(outfit=(.660, .130, .180), outfit2=(.930, .870, .760)),
         "outfit:jumpsuit": dict(outfit=(.075, .215, .480), outfit2=(.960, .700, .130), outfit3=(.760, .775, .790)),
         "outfit:robe": dict(outfit=(.250, .110, .430), outfit2=(.930, .720, .290), outfit3=(.800, .665, .430)),
         "outfit:astronaut": dict(outfit=(.925, .925, .915), outfit2=(.780, .085, .095), outfit3=(.600, .630, .670), outfit4=(.110, .720, .280), outfit5=(.980, .690, .090)),
         "outfit:pirate": dict(outfit=(.520, .060, .085), outfit2=(.085, .095, .160), outfit3=(.880, .640, .190), outfit4=(.300, .185, .115), outfit5=(.930, .905, .840)),
         "outfit:ninja": dict(outfit=(.150, .165, .225), outfit2=(.700, .085, .105), outfit3=(.560, .570, .600), outfit4=(.075, .080, .105))}
WORN = ("top:trench",)                                                     # clothes whose pattern is counted from where they are worn (pattern.rs, COAT)
def lin(c): return tuple(x / 12.92 if x <= .04045 else ((x + .055) / 1.055) ** 2.4 for x in c)
T = {5120: np.int8, 5121: np.uint8, 5122: np.int16, 5123: np.uint16, 5125: np.uint32, 5126: np.float32}
out = bytearray(); views, accs = [], []
def view(b, target=None):
    while len(out) % 4: out.append(0)
    views.append({"buffer": 0, "byteOffset": len(out), "byteLength": len(b), **({"target": target} if target else {})}); out.extend(b); return len(views) - 1
def put(x, typ, norm=False, target=None, mm=False):
    x = np.ascontiguousarray(x); ct = {v: k for k, v in T.items()}[x.dtype.type]
    a = {"bufferView": view(x.tobytes(), target), "componentType": ct, "count": len(x), "type": typ}
    if norm: a["normalized"] = True
    if mm: y = x.reshape(len(x), -1); a["min"] = [float(v) for v in y.min(0)]; a["max"] = [float(v) for v in y.max(0)]
    accs.append(a); return len(accs) - 1
# ---- nodes: skeleton first, parts in the order they must be drawn
nodes = [{"name": "rig", "children": []}]
for i, n in enumerate(R.names):
    p = R.parent[i]; t = R.rest[i] - (R.rest[p] if p >= 0 else 0)
    nodes.append({"name": n, "translation": [float(round(float(x), 6)) for x in t]}); nodes[p + 1].setdefault("children", []).append(i + 1)
ibm = np.tile(np.eye(4, dtype=np.float32), (len(R.names), 1, 1)); ibm[:, :3, 3] = -np.round(R.rest, 6)
KINDS = ["skin", "bottom", "shoes", "top", "print", "outfit", "scarf", "bag", "prop", "extra", "hair", "hat", "mark", "mouth", "eyes", "brows"]
names = []
for s in D["subs"]:
    if s["item"] not in names: names.append(s["item"])
names.sort(key=lambda n: KINDS.index(n.split(":")[0]))                     # stable: otherwise in the order they were made
mats, mat_of, meshes, tri, texs = [], {}, [], 0, []
for name in names:
    prims = []
    for m in dict.fromkeys(s["mat"] for s in D["subs"] if s["item"] == name):
        ss = [s for s in D["subs"] if s["item"] == name and s["mat"] == m]; s0 = ss[0]
        if m not in mat_of:
            mat_of[m] = len(mats); c = lin(s0["rgb"] or USUAL.get(name.split("/")[0], {}).get(s0["slot"]) or COL.get(s0["slot"], (1, 1, 1)))
            mats.append({"name": m, "pbrMetallicRoughness": {"baseColorFactor": [float(x) for x in c] + [1.0], "metallicFactor": 0.0, "roughnessFactor": {"hair": .55, "shoe": .6, "skin": .65}.get(s0["kind"], .9)},
                         "extras": {"slot": s0["slot"], "kind": s0["kind"], "ao": 0 if s0["kind"] == "face" else 1}})
            if s0["tex"]:
                pic, cols, rows, col, row = s0["tex"]
                if pic not in texs: texs.append(pic)
                mats[-1]["pbrMetallicRoughness"]["baseColorTexture"] = {"index": texs.index(pic), "extensions": {"KHR_texture_transform": {"offset": [col / cols, row / rows], "scale": [1 / cols, 1 / rows]}}}
                if s0["kind"] != "hair": mats[-1]["alphaMode"] = "BLEND"; mats[-1]["extras"]["ao"] = 0
        p, n_, w, t, ao, op, tone, uv, b = [], [], [], [], [], [], [], [], 0
        for s in ss:
            a, c = R.unpose(s["v"], s["n"], s["w"]); p.append(a); n_.append(c); w.append(s["w"]); t.append(s["t"] + b); ao.append(s["ao"]); op.append(s["open"]); tone.append(s["tone"]); uv.append(s["uv"] if s["uv"] is not None else np.zeros((len(a), 2), F32)); b += len(a)
        p, n_, w, t, ao, op, tone, uv = (np.concatenate(x) for x in (p, n_, w, t, ao, op, tone, uv)); tri += len(t)
        o = np.argsort(-w, axis=1, kind="stable")[:, :4]; ww = np.take_along_axis(w, o, 1).astype(np.float64); ww /= ww.sum(1, keepdims=True)
        w8 = np.floor(ww * 255).astype(int); w8[:, 0] += 255 - w8.sum(1)
        q = {"POSITION": put(p.astype(np.float32), "VEC3", target=34962, mm=True), "NORMAL": put(n_.astype(np.float32), "VEC3", target=34962),
             "JOINTS_0": put(np.where(w8 > 0, o, 0).astype(np.uint8), "VEC4", target=34962), "WEIGHTS_0": put(w8.astype(np.uint8), "VEC4", True, 34962)}
        if name.startswith(WORN) and s0["slot"] == "top" and s0["kind"] == "cloth":
            # how far (x, z) each point is worn from its place in the rest pose, below the belt: a pattern is counted from there (pattern.rs, COAT)
            far = (np.concatenate([s["v"] for s in ss]) - p)[:, [0, 2]] * step(0.800, 0.738, p[:, 1])[:, None]; q["TEXCOORD_0"] = put(far.astype(np.float32), "VEC2", target=34962)
        if s0["tex"]: q["TEXCOORD_0"] = put((np.clip(uv, 0, 1) * 65535 + 0.5).astype(np.uint16), "VEC2", True, 34962)
        if not s0["tex"] or s0["kind"] == "hair": q["COLOR_0"] = put((np.clip(np.stack([ao, ao, ao * op, tone], 1), 0, 1) * 255 + 0.5).astype(np.uint8), "VEC4", True, 34962)
        prims.append({"attributes": q, "indices": put(t.ravel().astype(np.uint16 if len(p) < 65536 else np.uint32), "SCALAR", target=34963), "material": mat_of[m]})
    meshes.append({"name": name, "primitives": prims}); nodes[0]["children"].append(len(nodes)); nodes.append({"name": name, "mesh": len(meshes) - 1, "skin": 0})
skin = {"joints": list(range(1, len(R.names) + 1)), "inverseBindMatrices": put(np.transpose(ibm, (0, 2, 1)).astype(np.float32).reshape(-1, 16), "MAT4"), "name": "rig", "skeleton": 1}
# ---- clips: rotations that move, and the hips' place
anims = []
for name, (fps, rots, hips) in clips.make(R).items():
    if name == "model" and os.environ.get("LCO_MODEL_CLIP") != "1": continue                  # the pose the meshes are modelled in: only for looking and for checks
    ch, sm, times = [], [], {}; t0 = (np.arange(len(hips)) / fps).astype(np.float32)
    for bone, path, v, rest in [(b, "rotation", np.roll(q, -1, 1), np.array([0, 0, 0, 1], np.float32)) for b, q in rots.items()] + [("hips", "translation", hips + R.rest[0], R.rest[0])]:
        v = np.asarray(v, np.float32); t = t0
        if np.abs(v - v[0]).max() < 1e-5:
            if np.abs(v[0] - rest).max() < 1e-5: continue
            v, t = v[:1], t[:1]
        else:
            tol = 0.00026 if path == "rotation" else 0.00005; keep = [0]; i = 0        # drop keys that a straight line hits anyway (0.03 degrees, 0.05 mm)
            while i < len(t) - 1:
                j = i + 1
                while j + 1 < len(t) and j - i < 8:
                    k = (t[i + 1:j + 1] - t[i]) / (t[j + 1] - t[i]); li = v[i] + (v[j + 1] - v[i]) * k[:, None]
                    if path == "rotation": li /= np.linalg.norm(li, axis=1, keepdims=True)
                    if np.abs(li - v[i + 1:j + 1]).max() > tol: break
                    j += 1
                keep.append(j); i = j
            v, t = v[keep], t[keep]
        k = t.tobytes()
        if k not in times: times[k] = put(t, "SCALAR", mm=True)
        o = put(np.round(np.clip(v, -1, 1) * 32767).astype(np.int16), "VEC4", True) if path == "rotation" else put(v, "VEC3")
        sm.append({"input": times[k], "output": o, "interpolation": "LINEAR"}); ch.append({"sampler": len(sm) - 1, "target": {"node": R.idx[bone] + 1, "path": path}})
    anims.append({"name": name, "channels": ch, "samplers": sm, **({"extras": clips.EXTRA[name]} if name in clips.EXTRA else {})})
# ---- pictures, drawn again when face.py or prints.py has changed
import hashlib
TEX = os.path.join(os.path.dirname(os.path.abspath(__file__)), "cache", "tex"); os.makedirs(TEX, exist_ok=True); h = hashlib.sha1(open(face.__file__, "rb").read() + open(prints.__file__, "rb").read()).hexdigest(); st = os.path.join(TEX, "key")
if not os.path.exists(st) or open(st).read() != h: face.draw(TEX); prints.draw(TEX); open(st, "w").write(h)
images = [{"bufferView": view(open(os.path.join(TEX, n + ".png"), "rb").read()), "mimeType": "image/png", "name": n} for n in texs]
# ---- expressions: which cell every picture of the face shows
def tr(cell): _, cols, rows, col, row = cell; return {"offset": [col / cols, row / rows], "scale": [1 / cols, 1 / rows]}
def ex(eyes=None, brows=None, mouth=None, eyeL=None, eyeR=None, browL=None, browR=None):
    b = []
    for sd, e in (("L", eyeL or eyes), ("R", eyeR or eyes)):
        for k in face.SHAPES:
            for layer, ln in enumerate("WIL"):
                m = "face.eye%s%s.%s" % (ln, sd, k)
                if e and m in mat_of: b.append({"material": mat_of[m], **tr(face.eye_cell(k, layer, e))})
    for sd, e in (("L", browL or brows), ("R", browR or brows)):
        for k in face.BROW:
            m = "face.brow%s.%s" % (sd, k)
            if e and m in mat_of: b.append({"material": mat_of[m], **tr(face.brow_cell(k, e))})
    for k in face.MOUTH:
        m = "face.mouth." + k
        if mouth and m in mat_of: b.append({"material": mat_of[m], **tr(face.mouth_cell(k, mouth))})
    return {"isBinary": True, "textureTransformBinds": b, "overrideBlink": "none", "overrideLookAt": "none", "overrideMouth": "none"}
preset = {"happy": ex("joy", "up", "laugh"), "angry": ex("half", "angry", "sad"), "sad": ex("sad", "worry", "sad"), "relaxed": ex("half", "calm", "soft"), "surprised": ex("wide", "up", "oh"),
          "blink": ex("shut"), "blinkLeft": ex(eyeL="shut"), "blinkRight": ex(eyeR="shut"), "lookLeft": ex(eyeL="out", eyeR="in"), "lookRight": ex(eyeL="in", eyeR="out"),
          "aa": ex(mouth="aa"), "ih": ex(mouth="ih"), "ou": ex(mouth="ou"), "ee": ex(mouth="ee"), "oh": ex(mouth="oh")}
custom = {"smile": ex(mouth="smile"), "soft": ex(mouth="soft"), "grin": ex(None, None, "grin"), "teeth": ex(None, None, "teeth"), "laugh": ex("joy", "up", "laugh"), "smirk": ex(mouth="smirk", browL="up"), "cool": ex("half", "angry", "smirk"), "wink": ex(eyeL="shut", mouth="grin", browR="up"),
          "think": ex("half", "worry", "flat"), "sleep": ex("shut", "calm", "soft"), "yawn": ex("shut", "up", "yawn"), "wow": ex("wide", "up", "ooh"), "flat": ex(mouth="flat"),
          "half": ex("half"), "low": ex("low"), "sleepy": ex("low", "calm", "soft"), "dizzy": ex("half", "worry", "oh")}      # lids half shut (half 0.52 of the way, low 0.27), and a drowsy face
vrm = {"specVersion": "1.0", "meta": {"name": NAME, "version": "1", "authors": ["the lutris-console project"], "licenseUrl": "https://vrm.dev/licenses/1.0/", "avatarPermission": "everyone", "allowExcessivelyViolentUsage": False,
       "allowExcessivelySexualUsage": False, "commercialUsage": "corporation", "allowPoliticalOrReligiousUsage": False, "allowAntisocialOrHateUsage": False, "creditNotation": "unnecessary", "allowRedistribution": True,
       "modification": "allowModificationRedistribution", "copyrightInformation": "made by script for this project"},
       "humanoid": {"humanBones": {n: {"node": i + 1} for i, n in enumerate(R.names) if n not in SHAPE and n not in HALF and n not in SWAY and n != props.BONE}}, "expressions": {"preset": preset, "custom": custom}}
def row(i, label, kind, names, none=False, **more): return {"id": i, "label": label, "choices": ([{"id": "none", "label": "None"}] if none else []) + [{"id": n, "label": n.capitalize(), "parts": [kind + ":" + n]} for n in names], **more}
# shapes of the face that no part of its own is needed for: bones scaled and moved (in the bone's parent, metres); every hair, beard and pair of
# glasses fits all of them
def both(n, scale=None, move=None): return {"shape" + n + sd: {**({"scale": list(scale)} if scale else {}), **({"move": [move[0] * m, move[1], move[2]]} if move else {})} for sd, m in (("Left", 1), ("Right", -1))}
def one(n, scale=None, move=None): return {"shape" + n: {**({"scale": list(scale)} if scale else {}), **({"move": list(move)} if move else {})}}
SHAPES = {"face-shape": ("Face", (("soft", {}), ("square", {**both("Jaw", move=(.0110, -.0060, 0)), **one("Chin", (1.34, 1, 1)), **both("Cheek", move=(-.0030, 0, 0))}), ("long", {**both("Jaw", move=(-.0110, .0020, 0)), **one("Chin", (.82, 1, 1.04), (0, -.0120, .002)), **both("Cheek", move=(-.0040, .002, 0))}),
                                 ("round", {**both("Cheek", move=(.0085, -.0040, .002)), **both("Jaw", move=(.0030, .0070, .002)), **one("Chin", (1.10, 1, .96), (0, .0060, 0))}))),
          "nose": ("Nose", (("usual", {}), ("small", one("Nose", (.88, .90, .84))), ("long", one("Nose", (.92, 1.17, 1.08), (0, -.0020, .0010))), ("broad", one("Nose", (1.36, .98, .98))))),
          "ears": ("Ears", (("usual", {}), ("small", both("Ear", (.84, .84, .84))), ("large", both("Ear", (1.18, 1.18, 1.14)))))}
EYES = [("Brown", "#54361f"), ("Dark brown", "#2f1d12"), ("Amber", "#8a5c22"), ("Green", "#4f6b3a"), ("Teal", "#3f7f7a"), ("Blue", "#3f6ea8"), ("Light blue", "#6f8fae"), ("Grey", "#6b6f76")]
rows = {"eyes": row("eyes", "Eyes", "eyes", face.SHAPES), "brows": row("brows", "Brows", "brows", face.BROW), "mouth": row("mouth", "Mouth", "mouth", face.MOUTH), "marks": row("marks", "Marks", "mark", face.MARKS[:-1], True, usual="none"),
        "eye-color": {"id": "eye-color", "label": "Eye colour", "slot": "eyes", "choices": [{"id": n.lower().replace(" ", "-"), "label": n, "colors": {"eyes": h}} for n, h in EYES]}}
rows.update({k: {"id": k, "label": l, "usual": c[0][0], "choices": [{"id": i, "label": i.capitalize(), **({"bones": b} if b else {})} for i, b in c]} for k, (l, c) in SHAPES.items()})
FACE = ["eyes:calm", "brows:straight", "mouth:plain"] if D["build"] == "a" else ["eyes:bright", "brows:arched", "mouth:full"]
NOT = {k: ["sit", "sit-down", "get-up"] for k in ("bottom:skirt", "bottom:longskirt", "outfit:dress", "outfit:pirate", "outfit:robe")}                      # clips that are not offered with a part (the seated skirt)
MORE = {"bag:satchel": ["outfit/pack"], "scarf:cape": ["outfit/pack"],                       # a costume's pieces that make room for a part: the astronaut's pack for the bag, and for the cape, which hangs down the back where the pack is
        "bottom:overalls": ["print:tee", "print:longsleeve"]}                                # the bib covers a chosen print but for the tips of the tall ones (bolt, d-pad, smile ..), which look like specks at its edge; on the other tops they do not reach that high
lco = {"version": 1, "build": D["build"], **({"springs": SPRINGS} if SW else {}), "height": HEIGHT, "body_height": BODY, "rows": rows, "default": ",".join(D["default"] + FACE), "parts": {**{n: {"hides": []} for n in names if n.split(":")[0] in ("mark", "mouth", "eyes", "brows")}, **{n: {"hides": h + MORE.get(n, []), **({"not": NOT[n]} if n in NOT else {}), **({"hold": props.data(R, B, n)} if n.startswith("prop:") else {})} for n, h in D["items"].items()}}, "colors": {k: list(lin(v)) for k, v in COL.items()}}
G = {"asset": {"version": "2.0", "generator": "lco figure scripts", "copyright": "lutris-console project, original work made by script"}, "scene": 0, "scenes": [{"nodes": [0]}], "nodes": nodes, "meshes": meshes, "skins": [skin], "materials": mats,
     "textures": [{"source": i, "sampler": 0} for i in range(len(texs))], "images": images, "samplers": [{"magFilter": 9729, "minFilter": 9987, "wrapS": 33071, "wrapT": 33071}],
     "animations": anims, "accessors": accs, "bufferViews": views, "buffers": [{"byteLength": 0}], "extensionsUsed": ["KHR_texture_transform", "VRMC_vrm"] + (["VRMC_springBone"] if SW else []) + ["LCO_avatar"], "extensions": {"VRMC_vrm": vrm, **({"VRMC_springBone": SPRING} if SW else {}), "LCO_avatar": lco}}
while len(out) % 4: out.append(0)
G["buffers"][0]["byteLength"] = len(out)
j = json.dumps(G, separators=(",", ":")).encode(); j += b" " * (-len(j) % 4)
blob = struct.pack("<4sII", b"glTF", 2, 12 + 8 + len(j) + 8 + len(out)) + struct.pack("<I4s", len(j), b"JSON") + j + struct.pack("<I4s", len(out), b"BIN\0") + bytes(out)
open(dst, "wb").write(blob); print("POST", dst, len(blob), "bytes,", tri, "triangles, clips", [a["name"] for a in anims], "json", len(j))

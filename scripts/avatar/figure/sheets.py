# The contact sheets from the finished files in out/: python3 sheets.py [contact] [lineup] [film] [presets_film] [ways] [clothes] [hair] [faces] [shapes] [sizes]
import os, sys, look, grid, strip, presets
from PIL import Image, ImageDraw, ImageFont
H = presets.H; D = H + "/out"; S = H + "/sheets"; os.makedirs(S, exist_ok=True); P = {p["name"]: p for p in presets.P}
DEF = {"a": "hair:part,top:hoodie,bottom:jeans,shoes:boots", "b": "hair:bob,top:longsleeve,bottom:jeans,shoes:sneakers"}; SNEAK = "bottom:jeans,shoes:sneakers"
HAIR = ("crop", "messy", "part", "sweep", "buzz", "curls", "pixie", "bob", "long", "tail", "bun", "puffs")
ALLC = (("idle", "idle-2", "idle-3", "walk", "run", "arrive", "leave", "sit", "sit-down", "get-up"), ("look", "shift", "look-round", "look-up", "stretch", "fold", "hip", "ponder"), ("shrug", "roll", "shoes", "tilt", "settle", "swing", "bounce", "glance", "hop", "wave", "cheer", "thumb"), ("clap", "clap-m", "point", "point-m", "bow", "bow-m", "nod", "shake", "laugh", "laugh-m"), ("dance", "dance-m", "doze", "doze-m", "startle", "startle-m", "sneeze", "sneeze-m", "stumble", "stumble-m", "dizzy", "dizzy-m"))
def path(b): return "%s/avatar-%s.glb" % (D, b)
def at(name, ex=""):
    """a preset, standing at its place in its own clip, or in another clip (then not turned)"""
    p = P[name]; return (presets.job(p, path(p["body"])) if "clip=" in ex else presets.stands(p, path(p["body"])) if "yaw=" not in ex else "%s clip=%s@%.2f" % (presets.job(p, path(p["body"])), p["idle"], p["phase"])) + " faces=1 fill=.80 feet=.09 dist=3.46 eye=.63 " + ex
def gj(spec, ex=""): return grid.job(spec, ex).replace(H + "/out/build/", D + "/")
def paste(cv, jobs, x, y, w, h, cols):
    ims = look.render([j.split("##", 1)[0] + " size=%dx%d" % (w, h) for j in jobs]); st = look.stage(w, h); d = ImageDraw.Draw(cv); f = ImageFont.load_default(size=13)
    for k, im in enumerate(ims):
        t = st.copy(); t.paste(im, (0, 0), im); a, b = x + k % cols * w, y + k // cols * h; cv.paste(t, (a, b))
        if "##" in jobs[k]: d.text((a + 5, b + 3), jobs[k].split("##", 1)[1], fill=(16, 26, 18), font=f)
def tall(n): return presets.SIZE["height"][P[n]["size"]["height"]]
def contact():
    """1920 x 1080: two figures from four sides, the ten faces, one moment of ten clips and the outline"""
    cv = Image.new("RGB", (1920, 1080)); paste(cv, [at(n, "yaw=%d" % y) for n in ("jonas", "nia") for y in (0, 40, 90, 180)], 0, 0, 240, 520, 8)
    paste(cv, [at(n, "zoom=0,%.3f,0,%.3f" % (1.44 * tall(n), .62 * tall(n))) for n in P], 0, 520, 192, 210, 10)
    M = [("jonas", "wave@1.0"), ("ines", "look-round@2.4"), ("tomas", "fold@3.0"), ("ama", "cheer@0.8"), ("leo", "thumb@0.9"), ("yuki", "look-up@1.3"), ("omar", "stretch@2.2"), ("nia", "run@0.1"), ("viktor", "hip@2.0"), ("ruth", "sit@1.0")]
    paste(cv, [at(n, "clip=" + c).replace("fill=.80 feet=.09", "fill=.72 feet=.09") + (" yaw=50" if c.startswith("run") else "") for n, c in M] + ["model=%s outfit=%s,eyes:calm,brows:straight,mouth:plain clip=idle@0 flat=#061a22 fill=.72 feet=.09 dist=3.46" % (path("a"), DEF["a"])], 0, 730, 174, 350, 11); cv.paste(look.stage(6, 350), (1914, 730))
    cv.save(S + "/contact.png"); print("contact.png")
def lineup():
    import subprocess; subprocess.run([sys.executable, H + "/lineup_show.py", S + "/lineup.png", D], check=True)
def film():
    for b in "ab":
        for k, names in enumerate(ALLC): look.sheet("%s/film-%s-%d.png" % (S, b, k + 1), 12, (150, 240), [j.replace(H + "/out/build/", D + "/") for j in strip.jobs(b, DEF[b], 12, names, "fill=.74 feet=.10", path(b))]); print("film-%s-%d.png" % (b, k + 1))
def presets_film():
    """1920 x 1080: four presets, each in another clip"""
    J = []
    for n, c in (("jonas", "wave"), ("ama", "cheer"), ("ines", "look-round"), ("viktor", "fold")):
        p = P[n]; L = strip.lengths(path(p["body"]))[c]
        for k in range(12): J.append(presets.job(p, path(p["body"])) + " faces=1 fill=.74 feet=.10 dist=3.46 clip=%s@%.3f" % (c, min(L * k / 11, L - 0.001)))
    look.sheet(S + "/film-presets.png", 12, (160, 270), J); print("film-presets.png")
def ways():
    """running in and stopping, running off: a picture every 1/15 s over a floor with a mark every quarter of a metre; normal feet to the viewer's right, mirrored feet to the left"""
    import json, struct; W, HH, cols = 240, 270, 8; st = look.stage(W, HH, .6); f = ImageFont.load_default(size=13); fig = 1.75; px = .74 * HH / fig; rows = []
    for n, names in (("tomas", ("arrive", "leave")), ("ines", ("arrive-m", "leave-m"))):
        p = P[n]; raw = open(path(p["body"]), "rb").read(); g = json.loads(raw[20:20 + struct.unpack_from("<I", raw, 12)[0]]); X = {a["name"]: a.get("extras", {}) for a in g["animations"]}; L = strip.lengths(path(p["body"])); J, off, lab = [], [], []
        for name in names:
            e = X[name]; w = e["way"]; sg = 1 if (w[0][1] or w[-1][1]) > 0 else -1; far = lambda t: next((x + (y - x) * (t - a) / (c - a) for (a, x), (c, y) in zip(w, w[1:]) if t <= c), w[-1][1])
            for k in range(2 * cols if name.startswith("arrive") else cols):
                t = (k - 3) / 15 if name.startswith("arrive") else k / 15 - 0.067
                if name.startswith("arrive"): d, c, yaw = (w[0][1] - sg * 3.1 * t, "run@%.4f" % ((e["at"] + t) % L["run"]), -90 * sg) if t < 0 else (far(t), "%s@%.4f" % (name, min(t, L[name] - 1e-4)), 0)
                else: d, c, yaw = (w[-1][1] + sg * 3.1 * (t - L[name]), "run@%.4f" % ((e["at"] + t - L[name]) % L["run"]), 90 * sg) if t > L[name] else (0, "%s@0" % ("settle-m" if e.get("set") else "settle"), 0) if t < 0 else (far(t), "%s@%.4f" % (name, t), 0)
                J.append(presets.job(p, path(p["body"])) + " faces=1 clip=%s yaw=%.1f fill=.74 feet=.10 dist=6 size=%dx%d" % (c, yaw, W, HH)); off.append(d * px); lab.append("%s %+.2f" % (name, t))
        for k, im in enumerate(look.render(J)):
            t = st.copy(); d = ImageDraw.Draw(t)
            for i in range(-12, 13): x = W / 2 + i * .25 * px; d.line((x, HH * .9 - 6, x, HH * .9 + 14), fill=(200, 60, 60) if i == 0 else (90, 90, 96), width=1)
            o = Image.new("RGBA", (W, HH)); o.paste(im, (int(round(off[k])), 0)); t.paste(o, (0, 0), o); ImageDraw.Draw(t).text((5, 3), lab[k], fill=(10, 20, 10), font=f); rows.append(t)
    sh = Image.new("RGB", (W * cols, HH * (len(rows) // cols)))
    for k, t in enumerate(rows): sh.paste(t, (k % cols * W, k // cols * HH))
    sh.save(S + "/ways.png"); print("ways.png")
def clothes():
    J = []; T = ("tee", "team", "longsleeve", "hoodie", "jacket", "shirt"); C = ["#4f8a3c", "#e6a726", "#f3e4cf", "#b8873a", "#5b6238", "#94b0c8"]; B = (("jeans", "sneakers"), ("shorts", "sneakers"), ("joggers", "sneakers"), ("joggers", "boots"), ("jeans", "boots"), ("jeans", "loafers"))
    for b in "ab":
        for y in (0, 180):
            for t, c, (bt, sh) in zip(T, C, B): J.append(gj("%s hair:%s,top:%s,bottom:%s,shoes:%s" % (b, "crop" if b == "a" else "tail", t, bt, sh), "yaw=%d color.top=%s" % (y, c)) + "##" + (t if y == 0 else ""))
            for bt, sh in (("skirt", "loafers"), ("shorts", "boots"), ("joggers", "sneakers")): J.append(gj("%s hair:%s,top:tee,bottom:%s,shoes:%s" % (b, "part" if b == "a" else "bob", bt, sh), "yaw=%d" % y) + "##" + (bt + ", " + sh if y == 0 else ""))
    look.sheet(S + "/clothes.png", 9, (212, 390), J); print("clothes.png")
def hair():
    C = ("#4a2e1c", "#b8843f", "#6e3a1e", "#8d8a86"); z = "zoom=0.03,1.45,0,0.68 color.brows=#2e1c12 color.hair=%s yaw=%d"
    J = [gj("%s hair:%s,top:tee,%s" % (b, h, SNEAK), z % (C[k % 4], y)) + "##" + ("%s %s" % (b, h) if y == 0 else "") for b in "ab" for y in (0, -50, 180) for k, h in enumerate(HAIR)]
    J += [gj("a hair:%s,top:tee,extra:headphones,%s" % (h, SNEAK), z % (C[k % 4], 20)) for k, h in enumerate(HAIR)]
    look.sheet(S + "/hair.png", 12, (160, 168), J)
    cv = Image.new("RGB", (12 * 90, 2 * 180)); paste(cv, [gj("%s hair:%s,top:tee,%s" % (b, h, SNEAK)) for b in "ab" for h in HAIR], 0, 0, 90, 180, 12); cv.save(S + "/hair-150px.png"); print("hair.png hair-150px.png")
def faces():
    J = []
    for b in "ab":
        base = "eyes:calm,brows:straight,mouth:plain" if b == "a" else "eyes:bright,brows:arched,mouth:full"; j = lambda o, e, l: J.append(gj("%s hair:%s,top:tee,%s,%s" % (b, "crop" if b == "a" else "tail", SNEAK, o), "zoom=0.0,1.425,0,0.54 color.brows=#2e1c12 color.hair=#4a2e1c expr=%s" % e) + "##" + l)
        for e in ("smile", "soft", "grin", "teeth", "laugh", "smirk", "cool", "wink", "think", "sleep", "yawn", "wow", "flat", "happy", "angry", "sad", "relaxed", "surprised", "blink", "aa", "oh", "half", "low", "sleepy", "dizzy"): j(base, e, e)
        for k in ("calm", "bright", "narrow", "soft"):
            for e in ("half", "low"): j("eyes:%s,brows:straight,mouth:plain" % k, e, "%s %s" % (k, e))
        for k in ("calm", "bright", "narrow", "soft"): j("eyes:%s,brows:straight,mouth:plain" % k, "smile", "eyes " + k)
        for k in ("straight", "arched", "bushy", "slim"): j("eyes:calm,brows:%s,mouth:plain" % k, "smile", "brows " + k)
        for k in ("plain", "full", "wide"): j("eyes:calm,brows:straight,mouth:%s" % k, "grin", "mouth " + k)
        for k in ("stubble", "beard", "goatee", "moustache", "lines", "wrinkles", "freckles"): j(base + ",mark:" + k, "smile", "mark " + k)
    look.sheet(S + "/faces.png", 13, (146, 160), J); print("faces.png")
def shapes():
    """the face's shape, nose and ears (bones, no parts) on both heads, from the front, half and full side"""
    J = [gj("%s hair:%s,top:tee,%s" % (b, "crop" if b == "a" else "bun", SNEAK), "zoom=0.03,1.42,0,0.56 color.hair=#4a2e1c color.brows=#2e1c12 yaw=%d shape=%s" % (y, s)) + "##" + ("%s %s" % (b, s.replace(":", " ")) if y == 0 else "") for b in "ab" for s in ("face-shape:soft", "face-shape:square", "face-shape:long", "face-shape:round", "nose:small", "nose:long", "nose:broad", "ears:small", "ears:large") for y in (0, -35, -80)]
    look.sheet(S + "/shapes.png", 9, (200, 210), J); print("shapes.png")
def sizes():
    """four figures as tall as the stage draws them: 398, 597 and 796 px"""
    cv = Image.new("RGB", (1900, 1171)); x = 0
    for n, h in (("tomas", 1171), ("ines", 1171), ("jonas", 878), ("yuki", 585)): w = round(h * .44); p = P[n]; im = look.render([presets.stands(p, path(p["body"])) + " fill=.68 feet=.21 dist=3.459 eye=.63 size=%dx%d" % (w, h)])[0]; t = look.stage(w, 1171, .62); t.paste(im, (0, 1171 - h), im); cv.paste(t, (x, 0)); x += w
    cv.crop((0, 0, x, 1171)).save(S + "/sizes.png"); print("sizes.png")
if __name__ == "__main__":
    for n in sys.argv[1:] or ["contact", "lineup", "film", "presets_film", "ways", "clothes", "hair", "faces", "shapes", "sizes"]: globals()[n]()

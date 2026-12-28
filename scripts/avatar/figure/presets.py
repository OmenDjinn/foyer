# The thirty ready-made looks: P the ten of the line-up, P2 four more, P3 sixteen that show the wardrobe. python3 presets.py writes presets.json. Colours are sRGB, as in the editor; every name here is made up.
import json, os
E = lambda eyes, brows, mouth, *more: ["eyes:" + eyes, "brows:" + brows, "mouth:" + mouth, *more]
# sizes: the crate's three rows (height, width, head). shape: rows face-shape, nose, ears of the file (no two neighbours the same). turn: how far it stands
# turned (degrees, + = to its left); phase: where in its standing clip it begins (seconds). Nobody stands with folded arms or a hand on the hip.
SIZE = {"height": {"small": .94, "usual": 1.0, "tall": 1.05}, "width": {"slim": .95, "usual": 1.0, "broad": 1.06}, "head": {"small": .95, "usual": 1.0, "large": 1.05}}
Z = lambda height="usual", width="usual", head="usual": dict(height=height, width=width, head=head)
F = lambda face="soft", nose="usual", ears="usual": {"face-shape": face, "nose": nose, "ears": ears}
P = [
 # row 1: the five in front
 dict(name="jonas", body="a", idle="idle", turn=0, phase=0.0, size=Z(), shape=F(), outfit=["hair:part", "top:hoodie", "bottom:jeans", "shoes:boots"] + E("calm", "straight", "plain"), expr="smile",
      colors=dict(skin="#dba27c", hair="#7a5532", brows="#4a3018", eyes="#4a6a80", top="#b8873a", top2="#f0e6d0", bottom="#7d8794", bottom2="#5d6672", shoe="#5a3b26", shoe2="#a8835a", shoe3="#241a15")),
 dict(name="nia", body="b", idle="idle-2-m", turn=7, phase=1.7, size=Z("small", "usual", "large"), shape=F("round", "broad", "small"), outfit=["hair:puffs", "top:longsleeve", "bottom:joggers", "shoes:sneakers"] + E("bright", "bushy", "full"), expr="grin",
      colors=dict(skin="#8a583a", hair="#1c1412", brows="#140d0a", eyes="#3a2416", top="#f3e4cf", top2="#d9552f", extra="#d9552f", bottom="#3a3d45", bottom2="#d9552f", shoe="#d9552f", shoe2="#f6f1e6", shoe3="#8a2f1a")),
 dict(name="tomas", body="a", idle="idle-3", turn=-8, phase=3.1, size=Z("tall", "broad", "usual"), shape=F("long", "long", "large"), outfit=["hair:sweep", "top:jacket", "bottom:jeans", "shoes:boots", "mark:beard", "mark:lines"] + E("narrow", "bushy", "plain"), expr="smirk",
      colors=dict(skin="#cf9468", hair="#8d8a86", brows="#6b6762", eyes="#4a5a4a", top="#5b6238", top2="#2e3226", extra="#c9a24a", extra2="#d8d0bc", bottom="#4a3c30", bottom2="#6a5a48", shoe="#6e4428", shoe2="#c8a878", shoe3="#2a211c")),
 dict(name="yuki", body="b", idle="idle-m", turn=10, phase=0.9, size=Z("small", "slim", "usual"), shape=F("soft", "small", "small"), outfit=["hair:bob", "top:shirt", "bottom:skirt", "shoes:loafers"] + E("narrow", "slim", "full"), expr="soft",
      colors=dict(skin="#efc6a4", hair="#17161c", brows="#1c181c", eyes="#2c1c16", top="#e4dccb", top2="#b9ad98", bottom="#6c2f55", bottom2="#8f4f78", shoe="#3a2430", shoe2="#5a3646", shoe3="#1f1518")),
 dict(name="omar", body="a", idle="idle-2", turn=-11, phase=4.4, size=Z("usual", "broad", "small"), shape=F("square", "broad", "usual"), outfit=["hair:buzz", "top:team", "bottom:joggers", "shoes:sneakers", "mark:stubble"] + E("calm", "bushy", "wide"), expr="smile",
      colors=dict(skin="#a06a44", hair="#1a1310", brows="#17110e", eyes="#33200f", top="#a3322c", top2="#efe6d8", bottom="#2c2e35", bottom2="#a3322c", shoe="#3a3f48", shoe2="#d8d2c4", shoe3="#a3322c")),
 # row 2: the five behind
 dict(name="ines", body="b", idle="idle-3-m", turn=-6, phase=2.2, size=Z("tall", "slim", "small"), shape=F("long", "usual", "usual"), outfit=["hair:long", "top:jacket", "bottom:jeans", "shoes:boots", "mark:freckles"] + E("bright", "arched", "plain"), expr="grin",
      colors=dict(skin="#f0c4a0", hair="#8f3f1e", brows="#70331c", eyes="#3f6a4a", top="#1f7d78", top2="#133f40", extra="#e0c070", extra2="#e6dcc8", bottom="#6a7c9c", bottom2="#a8b4c8", shoe="#4a3226", shoe2="#d8c09a", shoe3="#221a16")),
 dict(name="viktor", body="a", idle="idle-m", turn=8, phase=5.0, size=Z("small", "broad", "usual"), shape=F("round", "long", "large"), outfit=["hair:part", "top:shirt", "bottom:jeans", "shoes:loafers", "extra:glasses", "mark:wrinkles"] + E("soft", "bushy", "plain"), expr="soft",
      colors=dict(skin="#e8b896", hair="#b9b4ac", brows="#8a857e", eyes="#4a6a8a", top="#94b0c8", top2="#e4e0d6", extra2="#23262c", bottom="#a08a66", bottom2="#7c6a4c", shoe="#5a3420", shoe2="#6e4228", shoe3="#20150f")),
 dict(name="ama", body="b", idle="idle-2", turn=12, phase=0.4, size=Z("tall", "usual", "small"), shape=F("soft", "broad", "usual"), outfit=["hair:bun", "top:team", "bottom:shorts", "shoes:sneakers"] + E("bright", "arched", "full"), expr="teeth",
      colors=dict(skin="#74492f", hair="#16100e", brows="#140e0c", eyes="#2a180e", top="#e6a726", top2="#2b2f6b", bottom="#2b2f6b", bottom2="#e6a726", shoe="#2b2f6b", shoe2="#f0ece0", shoe3="#e6a726", extra="#e6a726")),
 dict(name="leo", body="a", idle="idle-3-m", turn=-9, phase=3.7, size=Z("small", "slim", "large"), shape=F("round", "small", "large"), outfit=["hair:curls", "top:tee", "bottom:shorts", "shoes:sneakers", "extra:headphones"] + E("calm", "straight", "wide"), expr="grin",
      colors=dict(skin="#c08a5c", hair="#6a4422", brows="#3c2614", eyes="#5a4a22", top="#4f8a3c", top2="#f0ead8", bottom="#b8a582", bottom2="#8d7c5c", shoe="#e0d8c4", shoe2="#f4efe2", shoe3="#c8842c", extra="#f0a030", extra2="#26282e")),
 dict(name="ruth", body="b", idle="idle", turn=-4, phase=6.0, size=Z("usual", "broad", "usual"), shape=F("square", "small", "usual"), outfit=["hair:pixie", "top:longsleeve", "bottom:jeans", "shoes:loafers", "extra:glasses", "mark:wrinkles"] + E("soft", "arched", "full"), expr="smile",
      colors=dict(skin="#e6b494", hair="#d2cec6", brows="#a09a92", eyes="#5a7a96", top="#7a4a8c", top2="#d9c8dc", extra2="#8c2a3a", bottom="#4a4c56", bottom2="#6a7486", shoe="#33262c", shoe2="#5a4450", shoe3="#1c1518")),
]
# four more, for the things of the second wave (puffer, scarf, bag, hats, plait, waves, afro); the ten above stay as they are and the line-up uses only those
P2 = [
 dict(name="kai", body="a", idle="idle-2", turn=-6, phase=1.3, size=Z("tall", "usual", "usual"), shape=F("long", "usual", "small"), outfit=["hair:messy", "hat:beanie", "top:puffer", "scarf:wrap", "bottom:jeans", "shoes:boots"] + E("calm", "straight", "plain"), expr="smile",
      colors=dict(skin="#cf9468", hair="#3a2616", brows="#2a1a0e", eyes="#4a5a4a", top="#3d6a43", top2="#2a4a30", hat="#d9ac35", hat2="#3a3226", scarf="#b0382f", scarf2="#e6e0d0", bottom="#2a3449", bottom2="#3f4b64", shoe="#5a3b26", shoe2="#a8835a", shoe3="#241a15")),
 dict(name="sana", body="b", idle="idle-3", turn=8, phase=2.6, size=Z("usual", "slim", "usual"), shape=F("soft", "small", "usual"), outfit=["hair:waves", "top:puffer", "bag:satchel", "scarf:wrap", "bottom:joggers", "shoes:sneakers"] + E("bright", "arched", "full"), expr="grin",
      colors=dict(skin="#e6b494", hair="#8f3f1e", brows="#70331c", eyes="#3f6a4a", top="#26365a", top2="#18233c", scarf="#d9ac35", scarf2="#3a3226", bag="#78512f", bag2="#382a1e", bottom="#26282c", bottom2="#4a4c52", shoe="#efece6", shoe2="#b9bcc0", shoe3="#b0382f")),
 dict(name="dara", body="a", idle="idle", turn=10, phase=4.0, size=Z("usual", "broad", "large"), shape=F("round", "broad", "usual"), outfit=["hair:afro", "hat:cap", "top:hoodie", "bag:satchel", "bottom:shorts", "shoes:sneakers"] + E("calm", "bushy", "wide"), expr="smirk",
      colors=dict(skin="#74492f", hair="#16100e", brows="#140e0c", eyes="#2a180e", top="#e6dcc4", top2="#c7ad82", hat="#b0382f", hat2="#e0d8c8", bag="#26282c", bag2="#4a4c52", bottom="#6a6a3b", bottom2="#8a8a55", shoe="#26282c", shoe2="#e4e2dc", shoe3="#b0382f")),
 dict(name="elin", body="b", idle="idle-m", turn=-9, phase=0.7, size=Z("small", "usual", "small"), shape=F("round", "usual", "small"), outfit=["hair:braid", "hat:cap", "top:jacket", "bag:satchel", "bottom:jeans", "shoes:loafers"] + E("narrow", "slim", "plain"), expr="soft",
      colors=dict(skin="#f0c4a0", hair="#d2a85a", brows="#a07a38", eyes="#34537f", top="#6a6a3b", top2="#3a3a20", extra="#c9a24a", hat="#2f4a6b", hat2="#e0d8c8", bag="#c7ad82", bag2="#7a5a38", bottom="#5f7899", bottom2="#8298b3", shoe="#4a3226", shoe2="#d8c09a", shoe3="#221a16")),
]
# sixteen more, for the clothes of the third wave. They are written in the words of the crate's form (W: every row that is not at its usual choice), so the
# editor shows the tile of each choice; only the eyes, which have no row, have a free colour. Two main colours and one accent each. Nothing here has to be
# earned (crown, party hat, fan shirt, gold), nothing hides another thing that is worn. Bodies in turn, as above; a costume never beside a costume.
def W(name, body, idle, turn, phase, expr, eyes, words, size=Z(), shape=F()):
    w = dict(x.split(":") for x in words.split())
    kind = {"glasses": "extra", "marks": "mark"}
    on = ["%s:%s" % (kind.get(k, k), v) for k, v in w.items() if k in PARTS and v not in ("none", "usual")]
    return dict(name=name, body=body, idle=idle, turn=turn, phase=phase, size=size, shape=shape, outfit=on, expr=expr, colors=dict(eyes=eyes), words=w)
PARTS = ("hair", "eyes", "brows", "mouth", "marks", "hat", "top", "print", "bottom", "outfit", "shoes", "scarf", "bag", "prop", "glasses")
P3 = [
 W("theo", "a", "idle-2-m", 6, 1.1, "grin", "#4f6b3a", "skin:2 hair:crop hair-color:copper eyes:bright brows:straight mouth:wide marks:freckles top:blockhoodie top-color:black top-trim:red print:none bottom:cargo bottom-color:sand shoes:hightops shoe-color:red glasses:headphones prop:controller prop-color:white",
   Z("usual", "slim", "large"), F("long", "small", "large")),
 W("signe", "b", "idle", -7, 2.9, "smile", "#4a6a8a", "skin:1 hair:long hair-color:light-blond eyes:soft brows:straight mouth:plain hat:beanie hat-color:cream top:puffer top-color:blue top-trim:white scarf:stripes scarf-color:red scarf-trim:white bottom:joggers bottom-color:black shoes:boots shoe-color:tan",
   Z("usual", "usual", "usual"), F("round", "small", "usual")),
 W("hugo", "a", "idle-m", 9, 4.6, "soft", "#2a180e", "skin:8 hair:buzz hair-color:white eyes:calm brows:bushy mouth:full marks:goatee top:cardigan top-color:yellow top-trim:cream bottom:jeans bottom-color:navy shoes:loafers shoe-color:brown glasses:glasses prop:mug prop-color:teal",
   Z("tall", "usual", "usual"), F("square", "broad", "usual")),
 W("zuri", "b", "idle-3", -10, 0.6, "teeth", "#33200f", "skin:9 hair:curls hair-color:blond eyes:bright brows:arched mouth:full top:tank top-color:black top-trim:red print:flame bottom:shorts bottom-color:red bottom-trim:white shoes:sneakers shoe-color:white",
   Z("tall", "slim", "small"), F("soft", "broad", "small")),
 W("bram", "a", "idle-3-m", 5, 5.2, "smirk", "#6b6f76", "skin:4 hair:waves hair-color:dark-brown eyes:narrow brows:bushy mouth:plain marks:beard hat:tricorn hat-color:black outfit:pirate shoes:boots",
   Z("usual", "broad", "large"), F("square", "long", "large")),
 W("remi", "b", "idle-2", -8, 3.4, "smirk", "#3a2416", "skin:7 hair:waves hair-color:black eyes:narrow brows:slim mouth:full hat:cap hat-color:black hat-trim:yellow top:varsity top-color:purple top-trim:cream bottom:joggers bottom-color:black shoes:hightops shoe-color:white",
   Z("small", "usual", "usual"), F("square", "usual", "small")),
 W("arlo", "a", "idle", 8, 1.9, "smile", "#4f6b3a", "skin:3 hair:curls hair-color:light-brown eyes:soft brows:bushy mouth:wide marks:moustache hat:bucket hat-color:mustard top:tee top-color:white top-trim:green top-pattern:hoops print:none bottom:overalls bottom-color:light-denim shoes:boots shoe-color:brown",
   Z("small", "broad", "usual"), F("round", "broad", "usual")),
 W("vera", "b", "idle-m", -5, 5.6, "grin", "#3f7f7a", "skin:5 hair:pixie hair-color:black eyes:calm brows:arched mouth:plain outfit:astronaut hat:helmet shoes:boots shoe-color:white",
   Z("usual", "usual", "small"), F("soft", "long", "usual")),
 W("tariq", "a", "idle-2", -9, 0.8, "soft", "#54361f", "skin:6 hair:messy hair-color:black eyes:narrow brows:bushy mouth:full marks:stubble top:poncho top-color:teal top-trim:cream top-pattern:stripes bottom:joggers bottom-color:brown shoes:boots shoe-color:brown",
   Z("tall", "slim", "small"), F("long", "long", "small")),
 W("orla", "b", "idle-3-m", 7, 4.1, "smile", "#6f8fae", "skin:2 hair:long hair-color:white eyes:soft brows:slim mouth:plain marks:lines outfit:robe outfit-color:purple shoes:loafers shoe-color:black",
   Z("tall", "usual", "usual"), F("long", "small", "usual")),
 W("nico", "a", "idle-m", -6, 2.3, "teeth", "#5a4a22", "skin:7 hair:part hair-color:black eyes:bright brows:straight mouth:wide outfit:jumpsuit shoes:sneakers shoe-color:white",
   Z("usual", "usual", "small"), F("soft", "broad", "large")),
 W("mara", "b", "idle-2-m", 10, 3.8, "soft", "#4f6b3a", "skin:5 hair:waves hair-color:dark-brown eyes:bright brows:bushy mouth:full outfit:dress outfit-color:white outfit-trim:yellow shoes:sandals shoe-color:tan",
   Z("usual", "broad", "usual"), F("round", "usual", "usual")),
 W("haru", "a", "idle-3", 4, 0.3, "smile", "#2c1c16", "skin:3 hair:crop hair-color:black eyes:narrow brows:straight mouth:plain outfit:ninja hat:ninja hat-color:black shoes:boots shoe-color:black",
   Z("small", "slim", "usual"), F("soft", "small", "small")),
 W("clara", "b", "idle-m", -11, 1.5, "smile", "#2a180e", "skin:10 hair:bob hair-color:red eyes:calm brows:arched mouth:full top:trench top-color:sand bottom:jeans bottom-color:denim shoes:boots shoe-color:brown bag:satchel bag-color:red",
   Z("tall", "slim", "usual"), F("long", "broad", "small")),
 W("otto", "a", "idle-2-m", 12, 4.9, "grin", "#4a6a80", "skin:1 hair:sweep hair-color:sandy eyes:bright brows:bushy mouth:wide top:longsleeve top-color:white top-trim:green print:bolt scarf:cape scarf-color:forest bottom:joggers bottom-color:navy shoes:boots shoe-color:brown",
   Z("small", "usual", "large"), F("round", "usual", "large")),
 W("lotte", "b", "idle-m", -4, 6.2, "grin", "#5a7a96", "skin:3 hair:bob hair-color:brown eyes:soft brows:straight mouth:plain marks:freckles top:hood top-color:pink print:cat bottom:shorts bottom-color:white shoes:sneakers shoe-color:white prop:plush",
   Z("small", "broad", "large"), F("round", "small", "small")),
]
H = os.path.dirname(os.path.abspath(__file__))
def all_(): return json.loads(json.dumps(P))
def job(p, path=None):
    """renderer arguments of a preset (without its turn: `yaw=` is the caller's, see yaw())"""
    z = {k: SIZE[k][v] for k, v in p["size"].items()}
    return "model=%s outfit=%s expr=%s tall=%.2f wide=%.2f head=%.2f shape=%s %s" % (path or "%s/out/avatar-%s.glb" % (H, p["body"]), ",".join(p["outfit"]), p["expr"], z["height"], z["width"], z["head"], ",".join("%s:%s" % kv for kv in p["shape"].items()), " ".join("color.%s=%s" % kv for kv in p["colors"].items()))
def stands(p, path=None, t=0.0): return "%s clip=%s@%.3f yaw=%d" % (job(p, path), p["idle"], p["phase"] + t, p["turn"])
# the same figures in the words of the crate's form (its rows and its named colours; the nearest one is taken, so the second colours differ a little)
FORM = {"hair-color": "black #1c1613 dark-brown #331f13 brown #5a3a22 light-brown #7d5230 sandy #a8743e blond #cfa45e light-blond #e6cd95 red #8c3b1e copper #b5622c grey #8f8b85 white #e4e1da blue #34537f",
        "top-color": "white #efece6 light-grey #b9bcc0 grey #70757c black #26282c red #b0382f orange #cf6f2a yellow #d9ac35 green #4d7f45 teal #2f7f80 blue #2e66a3 navy #26365a purple #62468c pink #c9718f brown #6f4a30 sand #c7ad82 olive #6a6a3b",
        "bottom-color": "denim #2a3449 light-denim #5f7899 black #232428 grey #63676d light-grey #a6a9ad navy #26324d brown #5c4330 sand #b79c72 olive #55572f red #8a2f2a white #e6e3dc"}
def ycc(h): r, g, b = (int(h[i:i + 2], 16) for i in (1, 3, 5)); y = .3 * r + .59 * g + .11 * b; return y, 1.6 * (r - y), 1.6 * (b - y)
def near(row, h): w = FORM[row].split(); return min(zip(w[0::2], w[1::2]), key=lambda nh: sum((x - y) ** 2 for x, y in zip(ycc(nh[1]), ycc(h))))[0]
def look(p):
    if "words" in p: return {"body": p["body"], "marks": "none", "glasses": "none", **p["words"], **p["size"]}
    on = dict(o.split(":") for o in p["outfit"]); ex = [o.split(":")[1] for o in p["outfit"] if o.startswith("extra:")]; mk = [o.split(":")[1] for o in p["outfit"] if o.startswith("mark:")]; c = p["colors"]
    return {"body": p["body"], "skin": c["skin"], "hair": on["hair"], "hair-color": near("hair-color", c["hair"]), "eyes": on["eyes"], "brows": on["brows"], "mouth": on["mouth"], "marks": mk[0] if mk else "none", "top": on["top"], "top-color": near("top-color", c["top"]),
            "bottom": on["bottom"], "bottom-color": near("bottom-color", c["bottom"]), "shoes": on["shoes"], "glasses": ex[0] if ex else "none", **{k: on[k] for k in ("hat", "scarf", "bag") if k in on}, **p["size"]}
NOTE = "thirty ready-made looks: 1 to 10 are the figures of the line-up (the first five stand in front), 11 to 14 show the first accessories, 15 to 30 the wardrobe. outfit: parts of avatar-<body>.glb (one hair, top, bottom, shoes, eyes, brows, mouth; any mark and extra); colors: the file's colour slots, sRGB; expr: the expression at rest; idle: the clip it stands with (extras.stand; -m: the mirrored feet); phase: seconds into that clip; turn: degrees it stands turned, + to its left; size: height, width and head of the crate's form; shape: choices of the file's rows face-shape, nose and ears (bones, no parts); look: the same in the words of lco-avatar's form, with its nearest named colours"
def write():
    s = json.dumps({"version": 1, "note": NOTE, "presets": [dict(id=p["name"], label=p["name"].capitalize(), **p, look=look(p)) for p in P + P2 + P3]}, indent=1) + "\n"
    for f in ("out/presets.json", "presets.json"): open(os.path.join(H, f), "w").write(s)
if __name__ == "__main__": write(); print("presets.json", len(P + P2 + P3))

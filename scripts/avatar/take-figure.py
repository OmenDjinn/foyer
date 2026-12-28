#!/usr/bin/env python3
"""Fills crates/lco-avatar/assets/ with the built-in figure: its two bodies (GLB), the rows of its form, its ready-made looks, and the
SHA-256 of all of them (which the test avatar_default_files compares).

    scripts/avatar/take-figure.py [folder]     takes avatar-a.glb and avatar-b.glb (and presets.json) from there; without a folder from FIGURE
    scripts/avatar/take-figure.py --check      compares assets/ with its SHA256SUMS (the test avatar_default_files compares the rows with the files)

The rows come out of the files themselves: parts from the extension LCO_avatar, faces from there too (or, in the proof's files, from the
materials' places in their pictures). What a choice is called and which colours there are stands in this script. Beside the rows a look can
hold a face, a standing clip and colours of slots that no row has: what there is of them comes from the files and from presets.json.
Same files in, same bytes out.
"""
import ast
import hashlib
import json
import os
import struct
import sys

HERE = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
OUT = os.path.join(HERE, "crates", "lco-avatar", "assets")
# where the figure's files are made (figure/rebuild.sh models)
FIGURE = os.path.join(HERE, "scripts", "avatar", "figure", "out")
GLBS = ["avatar-a.glb", "avatar-b.glb"]

SKIN = ["#f2cdb4", "#e8b898", "#dba380", "#cc8f6a", "#b97b55", "#a16642", "#885233", "#6f4028", "#553020", "#3d2218"]
HAIR = [("Black", "#1c1613"), ("Dark brown", "#331f13"), ("Brown", "#5a3a22"), ("Light brown", "#7d5230"), ("Sandy", "#a8743e"), ("Blond", "#cfa45e"),
        ("Light blond", "#e6cd95"), ("Red", "#8c3b1e"), ("Copper", "#b5622c"), ("Grey", "#8f8b85"), ("White", "#e4e1da"), ("Blue", "#34537f")]
EYES = [("Brown", "#54361f"), ("Dark brown", "#2f1d12"), ("Amber", "#8a5c22"), ("Green", "#4f6b3a"), ("Teal", "#3f7f7a"), ("Blue", "#3f6ea8"), ("Light blue", "#6f8fae"), ("Grey", "#6b6f76")]
# name, main colour, the colour of prints, cuffs and seams
CLOTH = [("White", "#efece6", "#3a4657"), ("Light grey", "#b9bcc0", "#43484f"), ("Grey", "#70757c", "#e4e2dc"), ("Black", "#26282c", "#d9d7d1"),
         ("Red", "#b0382f", "#f0ece3"), ("Orange", "#cf6f2a", "#f3eadb"), ("Yellow", "#d9ac35", "#4a3a22"), ("Green", "#4d7f45", "#eee9dc"),
         ("Teal", "#2f7f80", "#e9ece4"), ("Blue", "#2e66a3", "#efece6"), ("Navy", "#26365a", "#d8d4c8"), ("Purple", "#62468c", "#e8e2ea"),
         ("Pink", "#c9718f", "#f6ecee"), ("Brown", "#6f4a30", "#e6d9c4"), ("Sand", "#c7ad82", "#57452d"), ("Olive", "#6a6a3b", "#e6e2cc")]
TROUSERS = [("Denim", "#2a3449", "#3f4b64"), ("Light denim", "#5f7899", "#8298b3"), ("Black", "#232428", "#34363b"), ("Grey", "#63676d", "#7d8187"), ("Light grey", "#a6a9ad", "#bdbfc2"),
            ("Navy", "#26324d", "#37456a"), ("Brown", "#5c4330", "#735642"), ("Sand", "#b79c72", "#caaf86"), ("Olive", "#55572f", "#6c6e42"), ("Red", "#8a2f2a", "#a5463f"), ("White", "#e6e3dc", "#cfccc4")]
NAMES = {  # what a part is called in the form; a part that is not here is called by its own name
    "hair:buzz": "Short", "top:tee": "T-shirt", "top:hood": "Hoodie, hood up", "top:poncho": "Poncho", "top:trench": "Trench coat", "top:longsleeve": "Long sleeves", "shoes:slipons": "Slip-ons",
    "hair:bun": "Bun", "extra:glasses": "Glasses", "extra:headphones": "Headphones", "hair:sweep": "Swept back", "hair:part": "Parted",
    "hair:tail": "Ponytail", "top:team": "Baseball shirt", "hair:braid": "Plait", "hair:waves": "Waves", "hair:afro": "Afro", "top:puffer": "Puffer jacket", "top:vest": "Padded vest", "top:varsity": "Varsity jacket", "top:cardigan": "Cardigan", "top:tank": "Tank top",
    "bottom:cargo": "Cargo trousers", "bottom:overalls": "Overalls", "bottom:longskirt": "Long skirt",
    "top:fan": "Fan T-shirt", "top:blockhoodie": "Block hoodie", "top:paneljacket": "Panel jacket",
    "hat:cap": "Cap", "hat:beanie": "Beanie", "hat:bucket": "Bucket hat", "scarf:wrap": "Scarf", "scarf:stripes": "Striped scarf", "scarf:cape": "Cape", "bag:satchel": "Satchel",
    "prop:controller": "Game controller", "prop:mug": "Mug", "prop:plush": "Plush toy",
    "shoes:hightops": "High-tops", "shoes:sandals": "Sandals",
    "hat:helmet": "Space helmet", "hat:tricorn": "Tricorn", "hat:ninja": "Ninja mask", "hat:crown": "Crown", "hat:party": "Party hat",
    "outfit:dress": "Dress", "outfit:jumpsuit": "Jumpsuit", "outfit:robe": "Robe", "outfit:astronaut": "Astronaut", "outfit:pirate": "Pirate", "outfit:ninja": "Ninja",
}
# the worn extras, each a row with "None" first; colours are pairs (main, second) of the file's slots hat/hat2, scarf/scarf2 and bag/bag2
HATS = [("Navy", "#2f4a6b", "#e0d8c8"), ("Black", "#26282c", "#d9d7d1"), ("Red", "#b0382f", "#f0ece3"), ("Forest", "#3d6a43", "#e6e2cc"), ("Mustard", "#d9ac35", "#3a3226"), ("Grey", "#70757c", "#e4e2dc"), ("Cream", "#e6dcc4", "#8a3a2c")]
# shoes (12-22 review: the sole and trim stay neutral, only the upper takes the colour): three slots each (shoe, shoe2, shoe3); what shoe2 and shoe3 colour depends on the shoe (laces, sole, trim, stripe)
SHOES = [("Brown", "#7b4a29", "#c79d6a", "#2a2018"), ("Black", "#25262a", "#6b6d73", "#101012"), ("Tan", "#9a6b3c", "#d2b184", "#3b2a1c"), ("White", "#e8e6e0", "#d6d4cc", "#6d6b66"),
         ("Navy", "#26365a", "#e6e0d0", "#2a2c30"), ("Red", "#a9352e", "#ece6da", "#2a2220"), ("Green", "#3d6a43", "#e6dcc4", "#2a2c30"), ("Grey", "#70757c", "#e4e2dc", "#2a2c30")]
SCARVES = [("Red", "#b0382f", "#e6e0d0"), ("Navy", "#26365a", "#d9a82e"), ("Forest", "#3d6a43", "#e6dcc4"), ("Mustard", "#d9ac35", "#3a3226"), ("Grey", "#70757c", "#e4e2dc"), ("Plum", "#62468c", "#e8e2ea"), ("Gold", "#ffbe2e", "#fff3cf")]
BAGS = [("Brown", "#78512f", "#382a1e"), ("Black", "#26282c", "#4a4c52"), ("Olive", "#6a6a3b", "#3a3a20"), ("Navy", "#26365a", "#3f4b64"), ("Tan", "#c7ad82", "#7a5a38"), ("Red", "#8a2f2a", "#3a1a18")]
PROPS = [("Red", "#c23b32", "#f2ead8"), ("Orange", "#e08a3a", "#fbeed2"), ("Yellow", "#e6bf45", "#6b4b2a"), ("Green", "#4f9a5b", "#eef0da"), ("Teal", "#3a9a94", "#f1e7d0"), ("Blue", "#3f74c4", "#e9eef6"),
         ("Purple", "#7e5bb0", "#efe4f4"), ("Pink", "#e48bab", "#fdf0ee"), ("Black", "#2c2e33", "#b5463c"), ("White", "#f0ede4", "#7d8ea3"), ("Gold", "#d4a437", "#fff1c0")]
# the second colours a "... second colour" row offers (name, colour): a neutral light, a dark and greys, and bold ones that sit beside the main colours
TRIMS = [("White", "#efece6"), ("Cream", "#e6dcc4"), ("Light grey", "#b9bcc0"), ("Grey", "#70757c"), ("Dark grey", "#3a3d42"), ("Black", "#26282c"),
         ("Red", "#b0382f"), ("Yellow", "#d9ac35"), ("Green", "#4d7f45"), ("Blue", "#2e66a3"), ("Navy", "#26365a"), ("Brown", "#6f4a30")]
# what Random (and the sets of ready-made figures after the first) gives to one body only; the form offers it to both
WITH = {"mark:stubble": "a", "mark:beard": "a", "mark:goatee": "a", "mark:moustache": "a", "bottom:skirt": "b", "bottom:longskirt": "b", "outfit:dress": "b"}


def label(part):
    s = part.split(":")[1]
    return NAMES.get(part, s.replace("-", " ").capitalize())


def read(path):
    d = open(path, "rb").read()
    n = struct.unpack_from("<I", d, 12)[0]
    return json.loads(d[20:20 + n])


def parts_of(j, kind):
    return [p for p in j["extensions"]["LCO_avatar"]["parts"] if p.startswith(kind + ":")]


def face_rows_proof(j):
    """the proof's face: one picture of 8 x 8 cells, a row for each layer"""
    c = 1 / 8
    brows = lambda col: {"uv": {"face.browL": [col * c, 3 * c], "face.browR": [col * c, 3 * c]}}
    mouth = lambda col, row: {"uv": {"face.mouth": [col * c, row * c]}}
    cheek = lambda col: {"uv": {"face.cheekL": [col * c, 6 * c], "face.cheekR": [col * c, 6 * c]}}
    return [
        {"id": "eyes", "label": "Eyes", "slot": "eyes", "choices": [{"id": n.lower().replace(" ", "-"), "label": n, "colors": {"eyes": h}} for n, h in EYES]},
        {"id": "brows", "label": "Brows", "choices": [{"id": n.lower(), "label": n, **brows(k)} for n, k in (("Calm", 0), ("Thick", 4), ("Thin", 5), ("Straight", 6), ("None", 7))]},
        {"id": "mouth", "label": "Mouth", "choices": [{"id": n.lower(), "label": n, **mouth(k, r)} for n, k, r in (("Smile", 0, 4), ("Soft", 4, 5), ("Even", 1, 4), ("Line", 5, 5), ("Smirk", 6, 4), ("Cat", 6, 5))]},
        {"id": "marks", "label": "Marks", "usual": "cheeks", "choices": [{"id": n.lower(), "label": n, **cheek(k)} for n, k in (("None", 7), ("Cheeks", 0), ("Freckles", 1))]},
    ]


# rows of the face: those that the form always has, and those of a figure whose head has bones for them, behind which of the others they come
FACE = ["eyes", "brows", "mouth", "nose", "ears", "face-shape", "marks"]
MUST = ["eyes", "brows", "mouth", "marks"]


def face_rows(j):
    cells = next((m["extras"].get("cells") for m in j["materials"] if m.get("extras", {}).get("face") == "mouth"), None)
    if cells == [8, 8]:
        return face_rows_proof(j)
    rows = j["extensions"]["LCO_avatar"].get("rows")
    if rows:
        return [rows[k] for k in FACE if k in MUST or k in rows]
    raise SystemExit("the face of these files is laid out in a way this script does not know: see face_rows_proof")


def moves():
    """{part: {bone: (x, y, z)}}: the bones that the choice with a part moves. It is the constant MOVES of figure/blender/gear2.py, whose shapes they carry; read and not run, so that Blender's modules need not be there"""
    with open(os.path.join(HERE, "scripts", "avatar", "figure", "blender", "gear2.py"), encoding="utf-8") as f:
        for n in ast.parse(f.read()).body:
            if isinstance(n, ast.Assign) and getattr(n.targets[0], "id", "") == "MOVES": return ast.literal_eval(n.value)
    raise SystemExit("gear2.py has no MOVES")


def prints():
    """the pictures for the chest as the choices of the row "print": the constants of figure/blender/prints.py, read and not run (see moves)"""
    c = {}
    with open(os.path.join(HERE, "scripts", "avatar", "figure", "blender", "prints.py"), encoding="utf-8") as f:
        for n in ast.parse(f.read()).body:
            if not isinstance(n, ast.Assign): continue
            t = n.targets[0]
            if isinstance(t, ast.Tuple) and [x.id for x in t.elts] == ["COLS", "ROWS"]: c["COLS"], c["ROWS"] = ast.literal_eval(n.value)
            elif getattr(t, "id", "") == "PRINTS": c["PRINTS"] = ast.literal_eval(n.value)
    return [{"id": i, "label": n, "uv": {"print.chest": [round(k % c["COLS"] / c["COLS"], 6), round(k // c["COLS"] / c["ROWS"], 6)]}} for k, (i, n, *_) in enumerate(c["PRINTS"])]


def rows(j):
    part = lambda kind: [{"id": p.split(":")[1], "label": label(p), "parts": [p]} for p in parts_of(j, kind)]
    dark = lambda h: "#" + "".join("%02x" % int(int(h[i:i + 2], 16) * 0.72) for i in (1, 3, 5))
    usual = {p.split(":")[0]: p.split(":")[1] for p in j["extensions"]["LCO_avatar"]["default"].split(",")}
    extra = {p.split(":")[1] for p in parts_of(j, "extra")}
    glasses = [{"id": "none", "label": "None"}]
    if "glasses" in extra:
        glasses.append({"id": "glasses", "label": "Glasses", "parts": ["extra:glasses"]})
    if "headphones" in extra:
        glasses.append({"id": "headphones", "label": "Headphones", "parts": ["extra:headphones"]})
    if {"glasses", "headphones"} <= extra:
        glasses.append({"id": "both", "label": "Both", "parts": ["extra:glasses", "extra:headphones"]})
    for p in sorted(extra - {"glasses", "headphones"}):
        glasses.append({"id": p, "label": label("extra:" + p), "parts": ["extra:" + p]})
    face = {r["id"]: r for r in face_rows(j)}
    size = lambda k, a: [{"id": i, "label": n, k: v} for i, n, v in a]
    cloth = lambda pal, a, b: [{"id": n.lower().replace(" ", "-"), "label": n, "colors": {a: c, b: d}} for n, c, d in pal]
    cloth3 = lambda pal, a, b, c: [{"id": n.lower().replace(" ", "-"), "label": n, "colors": {a: x, b: y, c: z}} for n, x, y, z in pal]
    opt = lambda kind: [{"id": "none", "label": "None"}] + part(kind)
    # "<x>-trim": the second colour (slot x2) of the garment; "Matching" sets nothing, so the colour row's own second colour stands (Rust: choices.rs, TRIM)
    trim = lambda kind, lab: {"id": kind + "-trim", "label": lab + " second colour", "slot": kind + "2", "usual": "matching",
                              "choices": [{"id": "matching", "label": "Matching"}] + [{"id": n.lower().replace(" ", "-"), "label": n, "colors": {kind + "2": c}} for n, c in TRIMS]}
    # "<x>-pattern": a pattern on the garment's main cloth in its two colours; the names are known to the code (Rust: pattern.rs, KINDS)
    pattern = lambda kind, lab: {"id": kind + "-pattern", "label": lab + " pattern", "usual": "plain", "choices": [{"id": "plain", "label": "Plain"}]
                                 + [{"id": n.lower(), "label": n, "pattern": {kind: n.lower()}} for n in ("Stripes", "Hoops", "Checks", "Dots", "Camo")]}
    # the costumes: worn instead of the top and the bottom (Rust: choices.rs, OUTFIT); their first colour, "Usual", leaves each one its own
    costume = []
    if parts_of(j, "outfit"):
        costume = [{"id": "outfit", "label": "Costume", "usual": "none", "choices": opt("outfit")},
                   {"id": "outfit-color", "label": "Costume colour", "slot": "outfit", "usual": "usual", "choices": [{"id": "usual", "label": "Usual"}] + cloth(CLOTH, "outfit", "outfit2")},
                   trim("outfit", "Costume")]
    worn = {}
    for kind, lab, pal in (("hat", "Hat", HATS), ("scarf", "Scarf", SCARVES), ("bag", "Bag", BAGS)):                      # a row only when the file has the things
        if parts_of(j, kind):
            worn[kind] = [{"id": kind, "label": lab, "usual": "none", "choices": opt(kind)}, {"id": kind + "-color", "label": lab + " colour", "slot": kind, "usual": pal[0][0].lower(), "choices": cloth(pal, kind, kind + "2")}, trim(kind, lab)]
    # what it has in its hand: every thing has colours of its own ("Usual" sets nothing), so one row of colours serves them all
    held = [{"id": "prop", "label": "Held item", "usual": "none", "choices": opt("prop")},
            {"id": "prop-color", "label": "Held item colour", "slot": "prop", "usual": "usual", "choices": [{"id": "usual", "label": "Usual"}] + cloth(PROPS, "prop", "prop2")}] if parts_of(j, "prop") else []
    # what is printed on the chest: one patch for each top that takes one ("print:tee" lies on "top:tee"; Rust: choices.rs, PRINT), and which picture is on it. "Usual" sets
    # nothing: the top is as it is made, with the print of its own or without one.
    chests = ["top:" + p.split(":")[1] for p in parts_of(j, "print") if p != "print:none"]
    printed = [{"id": "print", "label": "Print", "usual": "usual", "on": chests, "choices": [{"id": "usual", "label": "Usual"}, {"id": "none", "label": "None"}] + prints()}] if chests else []
    out = [
        {"id": "body", "label": "Body", "choices": [{"id": "a", "label": "First", "body": "a"}, {"id": "b", "label": "Second", "body": "b"}]},
        {"id": "height", "label": "Height", "usual": "usual", "choices": size("tall", [("small", "Small", 0.94), ("usual", "Usual", 1.0), ("tall", "Tall", 1.05)])},
        {"id": "width", "label": "Build", "usual": "usual", "choices": size("wide", [("slim", "Slim", 0.95), ("usual", "Usual", 1.0), ("broad", "Broad", 1.06)])},
        {"id": "head", "label": "Head", "usual": "usual", "choices": size("head", [("small", "Small", 0.95), ("usual", "Usual", 1.0), ("large", "Large", 1.05)])},
        {"id": "skin", "label": "Skin", "slot": "skin", "usual": "3", "choices": [{"id": str(i + 1), "label": "Tone %d" % (i + 1), "colors": {"skin": c}} for i, c in enumerate(SKIN)]},
        {"id": "hair", "label": "Hair", "usual": usual.get("hair", ""), "choices": part("hair")},
        {"id": "hair-color", "label": "Hair colour", "slot": "hair", "usual": "dark-brown", "choices": [{"id": n.lower().replace(" ", "-"), "label": n, "colors": {"hair": c, "brows": dark(c)}} for n, c in HAIR]},
        *worn.get("hat", []),
        *[face[k] for k in FACE if k in face],
        *costume,
        {"id": "top", "label": "Top", "usual": usual.get("top", ""), "choices": part("top")},
        {"id": "top-color", "label": "Top colour", "slot": "top", "usual": "blue", "choices": cloth(CLOTH, "top", "top2")},
        trim("top", "Top"),
        pattern("top", "Top"),
        *printed,
        {"id": "bottom", "label": "Bottom", "usual": usual.get("bottom", ""), "choices": part("bottom")},
        {"id": "bottom-color", "label": "Bottom colour", "slot": "bottom", "usual": "denim", "choices": cloth(TROUSERS, "bottom", "bottom2")},
        trim("bottom", "Bottom"),
        pattern("bottom", "Bottom"),
        {"id": "shoes", "label": "Shoes", "usual": usual.get("shoes", ""), "choices": part("shoes")},
        {"id": "shoe-color", "label": "Shoe colour", "slot": "shoe", "usual": "usual", "choices": [{"id": "usual", "label": "Usual"}] + cloth3(SHOES, "shoe", "shoe2", "shoe3")},
        *worn.get("scarf", []), *worn.get("bag", []), *held,
        {"id": "glasses", "label": "Glasses", "choices": glasses},
    ]
    # the satchel and the skirt move the shapes that a cape lies on out to themselves; without them those stay hidden in the body
    mv = moves(); have = {x.get("name") for x in j["nodes"]}
    for r in out:
        for c in r["choices"]:
            m = {b: {"move": list(v)} for p in c.get("parts", []) for b, v in mv.get(p, {}).items() if b in have}
            if m: c["bones"] = m
    return out


PRESETS = [  # the ten of the proof's parts, until the figure's own presets.json is there
    dict(body="a", skin="3", hair="tousled", **{"hair-color": "dark-brown"}, eyes="brown", brows="calm", mouth="smile", marks="none", top="tee", **{"top-color": "blue"}, bottom="jeans", **{"bottom-color": "denim"}, shoes="sneakers", glasses="none"),
    dict(body="b", skin="2", hair="long", **{"hair-color": "light-brown"}, eyes="green", brows="thin", mouth="soft", marks="none", top="longsleeve", **{"top-color": "red"}, bottom="jeans", **{"bottom-color": "light-denim"}, shoes="slipons", glasses="none"),
    dict(body="a", height="tall", skin="8", hair="buzz", **{"hair-color": "black"}, eyes="dark-brown", brows="thick", mouth="smile", marks="none", top="hoodie", **{"top-color": "grey"}, bottom="joggers", **{"bottom-color": "black"}, shoes="sneakers", glasses="none"),
    dict(body="b", skin="6", hair="curls", **{"hair-color": "black"}, eyes="amber", brows="calm", mouth="smile", marks="none", top="tee", **{"top-color": "yellow"}, bottom="skirt", **{"bottom-color": "navy"}, shoes="boots", glasses="none"),
    dict(body="a", skin="1", hair="spiky", **{"hair-color": "copper"}, eyes="blue", brows="straight", mouth="smirk", marks="freckles", top="jacket", **{"top-color": "olive"}, bottom="jeans", **{"bottom-color": "grey"}, shoes="boots", glasses="none"),
    dict(body="b", height="small", skin="4", hair="bob", **{"hair-color": "black"}, eyes="dark-brown", brows="thin", mouth="soft", marks="cheeks", top="hoodie", **{"top-color": "teal"}, bottom="shorts", **{"bottom-color": "sand"}, shoes="sneakers", glasses="glasses"),
    dict(body="a", width="broad", skin="5", hair="buzz", **{"hair-color": "brown"}, eyes="brown", brows="thick", mouth="even", marks="none", top="longsleeve", **{"top-color": "navy"}, bottom="jeans", **{"bottom-color": "black"}, shoes="boots", glasses="glasses"),
    dict(body="b", height="tall", skin="9", hair="bun", **{"hair-color": "black"}, eyes="dark-brown", brows="calm", mouth="smile", marks="none", top="jacket", **{"top-color": "purple"}, bottom="jeans", **{"bottom-color": "denim"}, shoes="slipons", glasses="none"),
    dict(body="a", width="slim", skin="3", hair="curls", **{"hair-color": "sandy"}, eyes="teal", brows="calm", mouth="smile", marks="freckles", top="hoodie", **{"top-color": "orange"}, bottom="shorts", **{"bottom-color": "navy"}, shoes="sneakers", glasses="headphones"),
    dict(body="b", skin="2", hair="ponytail", **{"hair-color": "blond"}, eyes="light-blue", brows="thin", mouth="smile", marks="none", top="tee", **{"top-color": "white"}, bottom="joggers", **{"bottom-color": "grey"}, shoes="sneakers", glasses="none"),
]


def given(src):
    path = os.path.join(src, "presets.json")
    if not os.path.exists(path):
        return [{"look": l} for l in PRESETS]
    p = json.load(open(path))
    return p["presets"] if isinstance(p, dict) else p


def coloured(l, all_rows):
    """the colours that a look's choices give"""
    out = {}
    for r in all_rows:
        id = l.get(r["id"], "")
        c = next((c for c in r["choices"] if c["id"] == id), None) or next((c for c in r["choices"] if c["id"] == r.get("usual")), r["choices"][0])
        out.update(c.get("colors", {}))
        if id.startswith("#") and r.get("slot"):
            out[r["slot"]] = id
    return out


def doubles(src, all_rows):
    """a figure can have more than one mark in its face (a beard and lines); the form gets one more choice for each such pair"""
    marks = next(r for r in all_rows if r["id"] == "marks")
    for p in given(src):
        on = [o for o in p.get("outfit", []) if o.startswith("mark:")]
        if len(on) > 1 and not any(c.get("parts") == on for c in marks["choices"]):
            names = [label(o) for o in on]
            marks["choices"].append({"id": "-".join(o.split(":")[1] for o in on), "label": " and ".join([names[0]] + [n.lower() for n in names[1:]]), "parts": on})


def bodies(all_rows):
    """which choices go with one body only"""
    for r in all_rows:
        for c in r["choices"]:
            w = {WITH[p] for p in c.get("parts", []) if p in WITH}
            if len(w) == 1:
                c["with"] = w.pop()


def presets(src, all_rows, more):
    marked = {tuple(c.get("parts", [])): c["id"] for r in all_rows if r["id"] == "marks" for c in r["choices"]}
    ids = {r["id"]: {c["id"] for c in r["choices"]} for r in all_rows}
    out = []
    for i, p in enumerate(given(src)):
        look = dict(p["look"])
        # sizes and shapes have lists of their own, in the words of the form's rows
        look.update({k: v for k, v in {**p.get("size", {}), **p.get("shape", {})}.items() if k in ids})
        on = tuple(o for o in p.get("outfit", []) if o.startswith("mark:"))
        if len(on) > 1:
            look["marks"] = marked[on]
        for k, v in look.items():
            if k not in ids or v not in ids[k] and not v.startswith("#"):
                # a proof preset may name what another figure does not have: the row's usual choice stands in
                print("preset: no such choice", k, v)
        if p.get("expr") in more["faces"]:
            look["face"] = p["expr"]
        if p.get("idle") in more["stands"]:
            look["stand"] = p["idle"]
        # the form's colours are the nearest that have a name: what the figure really has stands beside them
        have = coloured(look, all_rows)
        for s, c in p.get("colors", {}).items():
            if s in more["slots"] and have.get(s) != c:
                look["slot:" + s] = c
        out.append({"id": str(i + 1), "label": p.get("label") or "Figure %d" % (i + 1), "look": look, "turn": int(p.get("turn", 0)), "phase": float(p.get("phase", 0))})
    return out


def beside(src, js, all_rows):
    """what a look can hold beside its rows"""
    ext = js[0]["extensions"]["LCO_avatar"]
    every = [j["extensions"]["VRMC_vrm"].get("expressions", {}) for j in js]
    has = lambda f: all(f in e.get("preset", {}) or f in e.get("custom", {}) for e in every)
    faces = list(dict.fromkeys(p["expr"] for p in given(src) if p.get("expr") and has(p["expr"])))
    stands = [a["name"] for a in js[0]["animations"] if a.get("extras", {}).get("stand")]
    slots = sorted(ext["colors"])
    rowed = {s for r in all_rows for c in r["choices"] for s in c.get("colors", {})} | {r.get("slot") for r in all_rows}
    # colours without a row, the ones that belong together (shoe, shoe2, shoe3) as one
    sets = {}
    for s in slots:
        if s not in rowed:
            sets.setdefault(s.rstrip("0123456789"), []).append(s)
    kits = []
    for k in sorted(sets):
        # the looks written in the form's own words come last: a made figure draws its loose colours by their place in this list
        first, last = ([{s: p["colors"][s] for s in sets[k]} for p in given(src) if ("words" in p) == w and all(s in p.get("colors", {}) for s in sets[k])] for w in (False, True))
        kit = first
        for r in ext.get("rows", {}).values():
            if r.get("slot") in sets[k] and len(sets[k]) == 1:
                kit += [c["colors"] for c in r["choices"]]
        kit += last
        kit = [c for i, c in enumerate(kit) if c not in kit[:i]]
        if kit:
            kits.append(kit)
    return {"faces": faces, "stands": stands, "slots": slots, "kits": kits}


def sums():
    names = sorted(f for f in os.listdir(OUT) if f != "SHA256SUMS")
    return "".join("%s  %s\n" % (hashlib.sha256(open(os.path.join(OUT, f), "rb").read()).hexdigest(), f) for f in names)


def main():
    if "--check" in sys.argv[1:]:
        ok = open(os.path.join(OUT, "SHA256SUMS")).read() == sums()
        print("assets: as listed" if ok else "assets: changed")
        return 0 if ok else 1
    src = sys.argv[1] if len(sys.argv) > 1 else FIGURE
    if not all(os.path.exists(os.path.join(src, f)) for f in GLBS):
        print("no avatar-a.glb and avatar-b.glb in", src)
        return 1
    os.makedirs(OUT, exist_ok=True)
    js = [read(os.path.join(src, f)) for f in GLBS]
    for k in ("hair", "hat", "top", "print", "bottom", "outfit", "shoes", "scarf", "bag", "prop", "extra"):
        a, b = (parts_of(j, k) for j in js)
        if a != b or not a:
            print("the two bodies have different parts, or none:", k, a, b)
            return 1
    r = rows(js[0])
    doubles(src, r)
    bodies(r)
    more = beside(src, js, r)
    for f in GLBS:
        open(os.path.join(OUT, f), "wb").write(open(os.path.join(src, f), "rb").read())
    dump = lambda o: json.dumps(o, indent=1, ensure_ascii=False) + "\n"
    open(os.path.join(OUT, "rows.json"), "w").write(dump({"version": 1, "rows": r, **more}))
    open(os.path.join(OUT, "presets.json"), "w").write(dump({"version": 1, "presets": presets(src, r, more)}))
    open(os.path.join(OUT, "SHA256SUMS"), "w").write(sums())
    print("from", src)
    print(open(os.path.join(OUT, "SHA256SUMS")).read(), end="")
    return 0


sys.exit(main())

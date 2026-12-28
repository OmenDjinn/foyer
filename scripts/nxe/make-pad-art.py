#!/usr/bin/env python3
"""Writes the pictures of the controllers: nxe/nxe/assets/pads/*.svg and nxe/nxe/screens/pad-art.slint.

The drawings are AL2009man's (scripts/nxe/pad-art/, MIT, see LICENSE and SOURCE.txt there): one file for the Xbox Series, the DualShock 4 and
the DualSense. This script takes each apart by its layers, and writes:
  <model>.svg              the whole controller, for the small pictures (guide rows, header, layout pages)
  <model>-body.svg         the controller without its sticks
  <model>-stick-l|r.svg    a stick, which the tester moves, and -lit.svg, the same pressed
  <model>-b<bit>.svg       a button pressed, one for each bit of `PadTest.buttons`; <model>-lt|rt.svg the triggers
  pad-art.slint            the places of all of these in the 410 x 270 frame every pad is drawn in
Every file is flattened to plain paths (rsvg-convert) with short numbers, so that it loads fast.

Run it from anywhere:  python3 scripts/nxe/make-pad-art.py   (needs rsvg-convert and Pillow)
Do not edit the files it writes by hand, change this file and run it again.
"""
import copy
import io
import pathlib
import re
import subprocess
import sys
import xml.etree.ElementTree as ET

from PIL import Image

ROOT = pathlib.Path(sys.argv[1]) if len(sys.argv) > 1 else pathlib.Path(__file__).resolve().parents[2]
SRC = pathlib.Path(__file__).resolve().parent / "pad-art"
PADS = ROOT / "nxe/nxe/assets/pads"
OUT = ROOT / "nxe/nxe/screens/pad-art.slint"

SVG = "{http://www.w3.org/2000/svg}"
INK = "{http://www.inkscape.org/namespaces/inkscape}"
ET.register_namespace("", SVG[1:-1])
SHAPES = ("path", "ellipse", "rect", "circle")
# the frame of the pads, and how wide a picture is in the numbers of its file
FRAME_W, FRAME_H, UNITS = 410, 270, 1640
# a pressed part: its face, its sign, its rim
LIME, DARK, RIM = "#c5f04c", "#0d1208", "#f6ffdc"
# how far a stick travels, as a part of its width
TRAVEL = 0.2

# the layers of each drawing. `lit`: the bit of `PadTest.buttons` to the id of the layer; with a box when a layer holds more than one button
# (x0, y0, x1, y1 as parts of the layer: the Xbox D-pad is one piece, and so are its two bumpers)
PLUS = "path19817"
MODELS = {
    "xbox": dict(
        name="XboxArt", left="g95973", right="g4173", lt="path17344", rt="g27170", drop=(), rim={},
        lit={0: "g13159", 1: "g13164", 2: "g13174", 3: "g13169", 6: "g8857", 7: "g8820", 14: "g13092",
             4: ("rect35488", (0, 0, 0.285, 1)), 5: ("rect35488", (0.715, 0, 1, 1)),
             8: (PLUS, (1 / 3, 0, 2 / 3, 0.36)), 9: (PLUS, (1 / 3, 0.64, 2 / 3, 1)), 10: (PLUS, (0, 1 / 3, 0.36, 2 / 3)), 11: (PLUS, (0.64, 1 / 3, 1, 2 / 3))}),
    # the dots of its touchpad are half the file and cannot be seen; its black outline would be lost on the dark panels
    "ds4": dict(
        name="Ds4Art", left="g4305", right="g4295", lt="g2888", rt="g4285", drop=("path1057",), rim={"path2167": "#85898d", "path897": "#85898d"},
        lit={0: "g3091", 1: "g3098", 2: "g3127", 3: "g3134", 4: "g2888-6", 5: "g4285-6", 6: "g2810", 7: "g2827", 8: "g3194", 9: "g3221", 10: "g3214", 11: "g3206", 14: "g3630"}),
    "dualsense": dict(
        name="DualSenseArt", left="g5800", right="g5696", lt="g51182-0", rt="g51166-6", drop=(), rim={},
        lit={0: "g50495", 1: "g50489", 2: "g50501", 3: "g50483", 4: "g1288", 5: "g59279", 6: "g50517", 7: "g50533", 8: "g50669", 9: "g50681", 10: "g50644", 11: "g50675", 14: "path1961"}),
}


def tag(e):
    return e.tag.split("}")[-1] if isinstance(e.tag, str) else ""


def find(root, id_):
    for e in root.iter():
        if e.get("id") == id_:
            return e
    raise SystemExit(f"the drawing has no layer {id_}")


def paint(e, **style):
    s = e.get("style") or ""
    for k, v in style.items():
        s = re.sub(rf"(^|;){k}:[^;]*", "", s) + f";{k}:{v}"
    e.set("style", s.strip(";"))


def without(root, ids):
    r = copy.deepcopy(root)
    for e in list(r.iter()):
        for c in list(e):
            if c.get("id") in ids:
                e.remove(c)
    return r


def only(root, id_):
    """The drawing with nothing left in it but the layer `id_`."""
    find(root, id_)
    r = copy.deepcopy(root)

    def go(e):
        for c in list(e):
            if tag(c) == "defs" or c.get("id") == id_:
                continue
            if any(x.get("id") == id_ for x in c.iter()):
                go(c)
            else:
                e.remove(c)

    go(r)
    return r


def pressed(root, id_):
    """The layer `id_` as it looks while it is held: its face lime, its sign dark."""
    top = find(root, id_)
    shapes = [e for e in top.iter() if tag(e) in SHAPES]
    named = any((e.get(INK + "label") or "") for e in shapes)
    for n, e in enumerate(shapes):
        label = (e.get(INK + "label") or "").lower()
        if e is top or "color" in label or (not named and n == 0):
            paint(e, fill=LIME, opacity="1")
        elif "out" in label:
            paint(e, fill=RIM)
        else:
            paint(e, fill=DARK)
    return root


def picture(root, box):
    """The part `box` of the drawing as a small file of plain paths."""
    r = copy.deepcopy(root)
    x0, y0, x1, y1 = box
    k = UNITS / float(root.get("viewBox").split()[2])
    r.set("viewBox", f"{x0:.4f} {y0:.4f} {x1 - x0:.4f} {y1 - y0:.4f}")
    r.set("width", f"{(x1 - x0) * k:.2f}")
    r.set("height", f"{(y1 - y0) * k:.2f}")
    s = subprocess.run(["rsvg-convert", "-f", "svg"], input=ET.tostring(r), capture_output=True, check=True).stdout.decode()
    if "<image" in s or "<mask" in s:
        raise SystemExit("a part of the drawing is no plain path (a filter?)")
    s = re.sub(r"<\?xml[^>]*\?>|<!--.*?-->|<defs/>", "", s, flags=re.S)
    s = re.sub(r"</?g[^>]*>", "", s) if not re.search(r"<g[^>]*(transform|clip-path|opacity)", s) else s

    def path(m):
        p = m[0]
        # a path that is scaled keeps more of its numbers
        digits = 4 if "transform=" in p else 1
        short = lambda n: re.sub(r"\.?0+$", "", f"{float(n[0]):.{digits}f}") if "." in n[0] else n[0]
        p = re.sub(r' d="[^"]*"', lambda d: re.sub(r"-?\d+\.\d+", short, d[0]).replace(" Z M", "ZM").strip(), p)
        p = p.replace("d=", " d=", 1) if " d=" not in p else p
        p = re.sub(r"rgb\(([\d.]+)%, ([\d.]+)%, ([\d.]+)%\)", lambda c: "#%02x%02x%02x" % tuple(round(float(v) * 2.55) for v in c.groups()), p)
        return re.sub(r' (fill-opacity|stroke-opacity)="1"| fill-rule="nonzero"', "", p)

    s = re.sub(r"<path[^>]*>", path, s)
    return re.sub(r"\s*\n\s*", "\n", s).strip() + "\n"


def bounds(root):
    """Where the drawing has ink, in its own units."""
    _, _, w, h = map(float, root.get("viewBox").split())
    r = copy.deepcopy(root)
    r.set("width", str(UNITS))
    r.set("height", str(round(UNITS * h / w)))
    png = subprocess.run(["rsvg-convert"], input=ET.tostring(r), capture_output=True, check=True).stdout
    im = Image.open(io.BytesIO(png))
    k = w / im.width
    return tuple(v * k for v in im.getchannel("A").getbbox())


def main():
    PADS.mkdir(parents=True, exist_ok=True)
    for f in PADS.glob("*.svg"):
        f.unlink()
    code, spots = [], {}
    for model, m in MODELS.items():
        root = ET.parse(SRC / f"{model}.svg").getroot()
        _, _, w, h = map(float, root.get("viewBox").split())
        root = without(root, m["drop"])
        for e in root.iter():
            # no blur and no blending: they would come out as bitmaps
            if "filter:url" in (e.get("style") or ""):
                paint(e, filter="none")
            if "mix-blend-mode" in (e.get("style") or ""):
                paint(e, **{"mix-blend-mode": "normal"})
        for id_, c in m["rim"].items():
            paint(find(root, id_), fill=c)
        k = FRAME_W / w
        top = (FRAME_H - h * k) / 2
        full = (0, 0, w, h)

        def write(name, r, box):
            (PADS / f"{model}{name}.svg").write_text(picture(r, box))
            return box[0] * k, top + box[1] * k, (box[2] - box[0]) * k, (box[3] - box[1]) * k

        def image(name, p, x="", y=""):
            return (f'Image {{ x: {p[0]:.2f} * root.u{x}; y: {p[1]:.2f} * root.u{y}; width: {p[2]:.2f} * root.u; height: {p[3]:.2f} * root.u; '
                    f'source: @image-url("../assets/pads/{model}{name}.svg"); }}')

        write("", root, full)
        lines = [image("-body", write("-body", without(root, (m["left"], m["right"])), full))]
        spots[model] = {}
        # the triggers fill from below; the bumpers lie over them
        for side in ("lt", "rt"):
            part = only(root, m[side])
            x, y, pw, ph = write(f"-{side}", pressed(part, m[side]), bounds(part))
            lines.append(f"if root.{side} > 0.004 : Rectangle {{ x: {x:.2f} * root.u; width: {pw:.2f} * root.u; height: {ph:.2f} * root.u * Math.min(1, root.{side}); "
                         f"y: {y + ph:.2f} * root.u - self.height; clip: true; Image {{ x: 0px; y: parent.height - self.height; width: {pw:.2f} * root.u; height: {ph:.2f} * root.u; "
                         f'source: @image-url("../assets/pads/{model}-{side}.svg"); }} }}')
        for bit in sorted(m["lit"], key=lambda b: (b not in (4, 5), b)):
            layer = m["lit"][bit]
            layer, part_of = layer if isinstance(layer, tuple) else (layer, (0, 0, 1, 1))
            part = only(root, layer)
            x0, y0, x1, y1 = bounds(part)
            box = (x0 + (x1 - x0) * part_of[0], y0 + (y1 - y0) * part_of[1], x0 + (x1 - x0) * part_of[2], y0 + (y1 - y0) * part_of[3])
            p = write(f"-b{bit}", pressed(part, layer), box)
            lines.append(f"if Bits.on(root.buttons, {bit}) : " + image(f"-b{bit}", p))
            if bit == 1:
                spots[model]["b"] = (p[0] + p[2] / 2, p[1] + p[3] / 2, p[2])
        for side, bit in (("left", 12), ("right", 13)):
            s, part = side[0], only(root, m[side])
            box = bounds(part)
            p = write(f"-stick-{s}", part, box)
            write(f"-stick-{s}-lit", pressed(part, m[side]), box)
            spots[model][side] = (p[0] + p[2] / 2, p[1] + p[3] / 2, p[2])
            go = [f" + root.{s}{a} * {p[2] * TRAVEL:.1f} * root.u" for a in "xy"]
            lines.append(f"if !Bits.on(root.buttons, {bit}) : " + image(f"-stick-{s}", p, *go))
            lines.append(f"if Bits.on(root.buttons, {bit}) : " + image(f"-stick-{s}-lit", p, *go))
        code.append(f"component {m['name']} inherits PadFrame {{\n    " + "\n    ".join(lines) + "\n}\n")

    def pick(fn):
        return (f'art == "ds4" ? {fn("ds4")} : art == "dualsense" ? {fn("dualsense")} : {fn("xbox")}')

    def stick(axis):
        return pick(lambda a: f'(stick == "right" ? {spots[a]["right"][axis]:.1f} : {spots[a]["left"][axis]:.1f})')

    def button(axis):
        return pick(lambda a: f'{spots[a]["b"][axis]:.1f}')

    OUT.write_text(
        "// GENERATED by scripts/nxe/make-pad-art.py: change that script and run it again, do not edit this file.\n"
        "// The controllers of the tester, the calibration and the layout page, drawn by AL2009man (MIT, see NOTICE.md): the body, over it the buttons\n"
        "// that are held, and the sticks, which move. `PadTest.model` says which one; every pad stands in one 410 x 270 frame.\n"
        'import { Bits, PadFrame } from "pad-parts.slint";\n\n'
        "/// Where the parts another drawing points at are, in the 410 x 270 frame: the middle and the width of a stick (\"left\" | \"right\") and of the B button.\n"
        "export global PadSpots {\n"
        f"    pure public function stick-x(art: string, stick: string) -> float {{ return {stick(0)}; }}\n"
        f"    pure public function stick-y(art: string, stick: string) -> float {{ return {stick(1)}; }}\n"
        f"    pure public function stick-w(art: string) -> float {{ return {pick(lambda a: '%.1f' % spots[a]['left'][2])}; }}\n"
        f"    pure public function b-x(art: string) -> float {{ return {button(0)}; }}\n"
        f"    pure public function b-y(art: string) -> float {{ return {button(1)}; }}\n"
        f"    pure public function b-w(art: string) -> float {{ return {button(2)}; }}\n"
        "}\n\n" + "\n".join(code) + "\n"
        "/// The controller `model` (\"ds4\", \"dualsense\", anything else is the Xbox Series), `k` times the size of its frame.\n"
        "export component PadArt inherits PadFrame {\n"
        "    in property <string> model;\n"
        + "".join(
            f'    if {cond} : {MODELS[a]["name"]} {{ x: 0px; y: 0px; k: root.k; buttons: root.buttons; lx: root.lx; ly: root.ly; rx: root.rx; ry: root.ry; lt: root.lt; rt: root.rt; }}\n'
            for a, cond in (("xbox", 'root.model != "ds4" && root.model != "dualsense"'), ("ds4", 'root.model == "ds4"'), ("dualsense", 'root.model == "dualsense"')))
        + "}\n")
    files = sorted(PADS.glob("*.svg"))
    print(len(files), "pictures,", sum(f.stat().st_size for f in files) // 1024, "KB;", {f.name: f.stat().st_size for f in files if "-b" not in f.name and "-l" not in f.name and "-r" not in f.name})
    for a, v in spots.items():
        print(a, {x: tuple(round(n, 1) for n in y) for x, y in v.items()})


main()

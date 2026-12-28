#!/usr/bin/env python3
"""Makes the newer pictures of the avatar editor (those in ICONS and DRAWN below), each in colour and grey, in
nxe/nxe/assets/figures/. Only these: the older part-*.png and card-*.png pictures were made another way and are not touched
by this script.

Each picture is a close crop of our own figure (assets/avatar-a.glb) drawn by the pipeline's renderer
(scripts/avatar/figure/look.py), 234x243 on a clear background; the grey one is its luminance at two thirds
the size (156x162, luminance + alpha), as the older grey pictures are.

Those in DRAWN are drawn by the launcher's own code instead (the example `figure` of lco-avatar, on the processor), because
only that puts a held thing into the hand (the pose `idle-m` with the hold), cuts prints and patterns and knows what a
costume hides. Build it first: cargo build --release -p lco-avatar --example figure      (or name another one with FIGURE=)

    python3 scripts/nxe/make-part-icons.py [glb] [out-dir] [name ...]        ("" = the usual place; names: only those pictures)
SPDX-License-Identifier: GPL-3.0-only
"""
import os, subprocess, sys, tempfile
from PIL import Image

WORK = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "avatar", "figure")
sys.path.insert(0, WORK)
import look  # noqa: E402

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.abspath(os.path.join(HERE, "..", ".."))
GLB = sys.argv[1] if len(sys.argv) > 1 and sys.argv[1] else os.path.join(ROOT, "crates/lco-avatar/assets/avatar-a.glb")
OUT = sys.argv[2] if len(sys.argv) > 2 and sys.argv[2] else os.path.join(ROOT, "nxe/nxe/assets/figures")
SIZE = (234, 243)
BASE = "hair:part,top:tee,bottom:jeans,shoes:sneakers,eyes:calm,brows:straight,mouth:plain"

# name -> (what is worn, colours, zoom: the point looked at x,y,z and the metres from top to bottom, yaw)
# framed as close as the older pictures: a hat with the eyes under it, a scarf from the chin down, a bag from behind on the hip
# the "-color" picture wears the same thing in other colours, as the older ones do
ICONS = {
    "hat": ("hat:cap", "", "0.04,1.56,0,0.51", 28),
    "hat-color": ("hat:beanie", "color.hat=#c4472f color.hat2=#ece3c8", "0.04,1.56,0,0.51", 28),
    "scarf": ("scarf:wrap", "", "0.02,1.17,0,0.40", 20),
    "scarf-color": ("scarf:wrap", "color.scarf=#2f8f86 color.scarf2=#efe9d8", "0.02,1.17,0,0.40", 20),
    "bag": ("bag:satchel", "", "-0.12,0.94,0,0.56", 150),
    "bag-color": ("bag:satchel", "color.bag=#2f5f9a color.bag2=#d8c8a0", "-0.12,0.94,0,0.56", 150),
}

FIGURE = os.environ.get("FIGURE", os.path.join(ROOT, "target/release/examples/figure"))
# name -> (what is worn over BASE, turn, clip, the part of the whole figure's picture that is shown: its middle, sideways
# from the picture's middle and down from its top, and how tall it is; all in heights of the picture)
# a "-trim" picture has a light second colour on a dark first one (or the other way round), so that the grey one shows it too
DRAWN = {
    "outfit": ("outfit:astronaut", 20, "idle", (0, .45, .78)),
    "outfit-color": ("outfit:pirate", 20, "idle", (0, .45, .40)),
    "outfit-trim": ("outfit:robe", 20, "idle", (0, .45, .40)),
    "hat-trim": ("hat:bucket,hat-color:navy,hat-trim:cream", 28, "idle", (.02, .17, .22)),
    "top-trim": ("top:varsity,top-color:navy,top-trim:yellow", 20, "idle", (0, .40, .24)),
    "top-pattern": ("top:tee,top-color:red,top-pattern:hoops", 20, "idle", (0, .40, .20)),
    "print": ("top:tee,top-color:green,print:rocket", 12, "idle", (0, .40, .18)),
    "bottom-trim": ("bottom:joggers,bottom-color:navy,bottom-trim:white", 30, "idle", (0, .66, .30)),
    "bottom-pattern": ("bottom:shorts,bottom-pattern:checks", 24, "idle", (0, .58, .22)),
    "shoes": ("shoes:boots", 62, "idle", (.015, .742, .165)),
    "shoe-color": ("shoes:sneakers,shoe-color:red", 62, "idle", (.015, .742, .165)),
    "scarf-trim": ("scarf:stripes,scarf-color:navy,scarf-trim:yellow", 20, "idle", (0, .35, .17)),
    # the two rows of the scarf's colours while the scarf is a cape
    "cape-color": ("scarf:cape,scarf-color:red", 160, "idle", (0, .46, .50)),
    "cape-trim": ("scarf:cape,scarf-color:navy,scarf-trim:yellow,top-color:grey", 20, "idle", (0, .35, .17)),
    "bag-trim": ("bag:satchel,bag-color:brown,bag-trim:cream", 150, "idle", (-.03, .43, .24)),
    "prop": ("prop:controller", 20, "idle-m", (0, .42, .20)),
    "prop-color": ("prop:controller,prop-color:red", 20, "idle-m", (0, .42, .16)),
    # the card "Extras", beside the older card-0 to card-6
    "card-extras": ("hair:braid,skin:6,hat:bucket,hat-color:mustard,glasses:glasses,scarf:stripes,scarf-color:red,scarf-trim:cream,"
                    "top-color:navy,bag:satchel", 18, "idle", (.012, .232, .275)),
}


def sizes(name):
    """the colour picture and the grey one"""
    return ((352, 278), (271, 214)) if name.startswith("card-") else (SIZE, (156, 162))


def drawn(name):
    """one picture of DRAWN, larger than it will be"""
    worn, turn, clip, (cx, cy, tall) = DRAWN[name]
    (w, h), _ = sizes(name)
    with tempfile.TemporaryDirectory() as d:
        p = os.path.join(d, "one.png")
        subprocess.run([FIGURE, "still", p, "look=%s,height:usual,%s" % (BASE, worn), "turn=%d" % turn, "clip=" + clip,
                        "view=air", "h=2000", "mirror=0"], check=True, stdout=subprocess.DEVNULL)
        im = Image.open(p).convert("RGBA")
    H = tall * im.height
    W = H * w / h
    x, y = im.width / 2 + cx * im.height - W / 2, cy * im.height - H / 2
    return im.crop((round(x), round(y), round(x + W), round(y + H)))


def job(worn, colours, zoom, yaw):
    big = (SIZE[0] * 2, SIZE[1] * 2)
    return ("model=%s outfit=%s,%s %s clip=idle zoom=%s yaw=%d fill=.9 faces=1 dist=3.46 size=%dx%d"
            % (GLB, BASE, worn, colours, zoom, yaw, big[0], big[1]))


def main():
    names = sys.argv[3:] or list(ICONS) + list(DRAWN)
    cut = [n for n in names if n in ICONS]
    ims = dict(zip(cut, look.render([job(*ICONS[n]) for n in cut]) if cut else []))
    for n in names:
        im = ims.get(n) or drawn(n)
        file = os.path.join(OUT, n if n.startswith("card-") else "part-" + n)
        colour, grey = sizes(n)
        im.resize(colour, Image.LANCZOS).save(file + ".png")
        small = im.resize(grey, Image.LANCZOS)
        r, g, b, a = small.split()
        lum = Image.merge("RGB", (r, g, b)).convert("L")
        Image.merge("LA", (lum, a)).save(file + "-grey.png")
        print(n)


if __name__ == "__main__":
    main()

#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-only
"""Makes the backdrops of the NXE theme: the sky behind the floor, one picture per design.

    scripts/nxe/make-skies.py [OUT_DIR]          (default: nxe/nxe/assets/skies/ next to the scripts folder)
    scripts/nxe/make-skies.py --only blades      (one design)
    scripts/nxe/make-skies.py --list             (ids and labels, one per line, as in the theme manifest)

Every picture is 1280x720, drawn from soft lights written in code: a dark saturated top, a luminous band at the horizon (y about 330 to 450,
brightest near 400, where the alpha edge of floor.png is), a muted tone under it, and the decorations of the design (bokeh, rings, glows, light
shafts, ribbons). Original work, only the idea of a calm lit dashboard background is shared with its time; nothing is traced from any art.
Fixed seeds: the same run gives the same bytes. Needs numpy and Pillow.
The "classic" design is the existing assets/sky.png and is not made here.
"""
import sys
from pathlib import Path

import numpy as np
from PIL import Image

W, H = 1280, 720
HORIZON = 400
YY, XX = np.mgrid[0:H, 0:W].astype(np.float32)

# id, label (the label is what the picker and Settings show)
DESIGNS = [
    ("classic", "Classic green"),
    ("blades", "Blades"),
    ("spectrum", "Spectrum"),
    ("day", "Day"),
    ("night", "Night"),
    ("violet", "Violet"),
    ("carbon", "Carbon"),
    ("aurora", "Aurora"),
]


# ---- small tools -------------------------------------------------------------------------------------------------------------------------

def rgb(h: str):
    h = h.lstrip("#")
    return np.array([int(h[i:i + 2], 16) / 255 for i in (0, 2, 4)], np.float32)


def smooth(e0, e1, x):
    t = np.clip((x - e0) / (e1 - e0), 0, 1)
    return t * t * (3 - 2 * t)


def vgrad(stops):
    """A top to bottom gradient: stops = [(y, '#rrggbb'), ...]."""
    ys = [s[0] for s in stops]
    cols = [rgb(s[1]) for s in stops]
    out = np.zeros((H, W, 3), np.float32)
    col_y = np.arange(H, dtype=np.float32)
    for c in range(3):
        line = np.interp(col_y, ys, [k[c] for k in cols]).astype(np.float32)
        out[:, :, c] = line[:, None]
    return out


def screen(img, w, col):
    """Light over the picture: w (HxW, 0 to 1) of the colour."""
    w = np.clip(w, 0, 1)[:, :, None]
    return 1 - (1 - img) * (1 - w * col[None, None, :])


def mix(img, w, col):
    w = np.clip(w, 0, 1)[:, :, None]
    return img * (1 - w) + col[None, None, :] * w


def glow(cx, cy, rx, ry, power=2.0):
    d2 = ((XX - cx) / rx) ** 2 + ((YY - cy) / ry) ** 2
    return np.exp(-(d2 ** (power / 2)) * 1.6).astype(np.float32)


def band(y0, sigma, skew=0.0):
    """A horizontal band of light, wider below than above when skew > 0."""
    d = (YY - y0)
    s = np.where(d > 0, sigma * (1 + skew), sigma)
    return np.exp(-(d / s) ** 2).astype(np.float32)


def noise_field(rng, cells_x, cells_y):
    """Smooth value noise over the picture (0 to 1), bicubic from a small random grid."""
    g = rng.random((cells_y, cells_x)).astype(np.float32)
    im = Image.fromarray((g * 255).astype(np.uint8)).resize((W, H), Image.BICUBIC)
    return np.asarray(im, np.float32) / 255


def disc_w(cx, cy, r, soft, rim):
    """One bokeh disc as a weight: soft edge, a brighter rim. Computed in a box only."""
    pad = int(r * 1.5 + 4)
    x0, x1 = max(0, int(cx) - pad), min(W, int(cx) + pad)
    y0, y1 = max(0, int(cy) - pad), min(H, int(cy) + pad)
    if x0 >= x1 or y0 >= y1:
        return None
    d = np.sqrt((XX[y0:y1, x0:x1] - cx) ** 2 + (YY[y0:y1, x0:x1] - cy) ** 2)
    body = 1 - smooth(r * (1 - soft), r, d)
    ring = np.exp(-((d - r * 0.92) / (r * 0.08 + 0.8)) ** 2) * rim
    return (y0, y1, x0, x1), body * (1 - rim * 0.3) + ring


def bokeh(img, rng, n, rmin, rmax, box, col, a, soft=0.35, rim=0.5, fade=None):
    """n discs in box = (x0, y0, x1, y1); fade(y) gives a weight by height (None = 1)."""
    for _ in range(n):
        r = float(rmin + (rmax - rmin) * rng.random() ** 1.6)
        cx = box[0] + (box[2] - box[0]) * rng.random()
        cy = box[1] + (box[3] - box[1]) * rng.random()
        k = a * (0.35 + 0.65 * rng.random()) * (fade(cy) if fade else 1)
        got = disc_w(cx, cy, r, soft, rim)
        if got is None:
            continue
        (y0, y1, x0, x1), w = got
        w = np.clip(w, 0, 1)[:, :, None] * k
        img[y0:y1, x0:x1] = 1 - (1 - img[y0:y1, x0:x1]) * (1 - w * col[None, None, :])
    return img


def ring_set(img, cx, cy, radii, width, col, a):
    d = np.sqrt((XX - cx) ** 2 + (YY - cy) ** 2)
    for r, k in radii:
        w = np.exp(-((d - r) / width) ** 2) * k * a
        img = screen(img, w, col)
    return img


def ring_cluster(img, rng, cx, cy, size, col, a):
    """A few concentric rings, one big and its small neighbours."""
    img = ring_set(img, cx, cy, [(size, 1.0), (size * 0.8, 0.55), (size * 0.5, 0.7), (size * 0.28, 0.45)], 1.3 + size / 90, col, a)
    d = np.sqrt((XX - cx) ** 2 + (YY - cy) ** 2)
    img = screen(img, (1 - smooth(0, size * 0.95, d)) * 0.35 * a, col)
    for _ in range(3):
        ang = rng.random() * 6.28
        dist = size * (1.2 + rng.random() * 0.9)
        s = size * (0.14 + 0.2 * rng.random())
        img = ring_set(img, cx + np.cos(ang) * dist, cy + np.sin(ang) * dist * 0.7, [(s, 1), (s * 0.5, 0.7)], 1.1, col, a * 0.8)
    return img


def finish(img, seed):
    """To 8 bits with a faint dither of one step (the same for the three colours, so the file stays small)."""
    rng = np.random.default_rng(seed)
    n = (rng.random((H, W)).astype(np.float32) + rng.random((H, W)).astype(np.float32) - 1.0)[:, :, None]
    out = np.clip(img, 0, 1) * 255 + n * 0.9
    return Image.fromarray(np.clip(np.rint(out), 0, 255).astype(np.uint8), "RGB")


def thumb(img, path):
    """The small picture the backdrop list shows (224x126)."""
    img.resize((224, 126), Image.LANCZOS).save(path, optimize=True, compress_level=9)
    print(f"{path} {path.stat().st_size // 1024} KB")


def horizon(img, col, a=1.0, sigma=46, y0=HORIZON - 8, wide=0.0, skew=0.25, centre=None, spread=None):
    """The luminous band. centre and spread (x) pull the brightness to the middle of the picture."""
    w = band(y0, sigma, skew) * a
    if centre is not None:
        w = w * (0.45 + 0.55 * np.exp(-(((XX - centre) / spread) ** 2)))
    img = screen(img, w, col)
    if wide > 0:
        img = screen(img, band(y0 - 20, sigma * 3.2, 0.4) * wide, col)
    return img


# ---- the designs -------------------------------------------------------------------------------------------------------------------------

def blades(rng):
    img = vgrad([(0, "#040c2a"), (120, "#0a2268"), (260, "#1a5fc4"), (340, "#4aa2ee"), (400, "#bfe0fb"), (470, "#7fb0d4"), (580, "#53728f"), (720, "#4b5a6e")])
    img = screen(img, glow(300, 120, 520, 260) * 0.35, rgb("#2d6be0"))
    img = screen(img, glow(1050, 80, 500, 240) * 0.28, rgb("#1d4fc0"))
    # diagonal shafts, soft, fanned from the upper right
    u = XX * 0.80 + YY * 0.60
    shafts = np.zeros((H, W), np.float32)
    for k in range(9):
        c = 120 + k * 190 + rng.random() * 60
        wd = 20 + rng.random() * 55
        shafts += np.exp(-((u - c) / wd) ** 2) * (0.35 + 0.65 * rng.random())
    fade = smooth(560, 330, YY) * smooth(-40, 120, YY) ** 0.5 + 0.0
    img = screen(img, shafts * fade * 0.30, rgb("#8cc6ff"))
    # a few thin sharp blades on top
    for k in range(5):
        c = 380 + k * 230 + rng.random() * 80
        img = screen(img, np.exp(-((u - c) / 4.0) ** 2) * fade * 0.28, rgb("#c6e4ff"))
    img = horizon(img, rgb("#eaf6ff"), 0.95, 42, centre=560, spread=700, wide=0.30)
    img = bokeh(img, rng, 34, 5, 34, (0, 20, W, 380), rgb("#9fd0ff"), 0.20, rim=0.5, fade=lambda y: 0.45 + 0.55 * smooth(0, 330, y))
    img = ring_cluster(img, rng, 1000, 330, 64, rgb("#dff0ff"), 0.22)
    return img


def spectrum(rng):
    img = vgrad([(0, "#2a0405"), (110, "#6e0f0a"), (230, "#c3340d"), (320, "#f07a14"), (395, "#ffd27a"), (470, "#c58a58"), (600, "#7e5547"), (720, "#6d5048")])
    img = screen(img, glow(220, 60, 480, 240) * 0.25, rgb("#a0140c"))
    img = screen(img, glow(1020, 200, 480, 220) * 0.25, rgb("#ff8a1a"))
    # translucent ribbons: sines with a slow change of height and width, in a flowing sheet
    xs = np.linspace(0, 1, W, dtype=np.float32)[None, :]
    cols = ["#ffb347", "#ff7a2f", "#ffd27a", "#ff5a2a", "#ffa04a", "#ffe08a", "#ff6a3a", "#ffc060", "#ff8a40"]
    for k in range(9):
        ph = rng.random() * 6.28
        yc = 110 + k * 24 + 46 * np.sin(xs * 2.1 * np.pi + ph) + 22 * np.sin(xs * 4.3 * np.pi + ph * 1.9) + 30 * (xs - 0.5)
        th = 6 + 17 * (0.5 + 0.5 * np.sin(xs * 2.4 * np.pi + ph * 2)) + k * 0.6
        d = (YY - yc) / th
        # a bright thin core inside a wide soft body, like a folded sheet of light
        w = (np.exp(-d * d) * 0.20 + np.exp(-(d * 3.2) ** 2) * 0.22) * (0.65 + 0.35 * np.sin(xs * 5 + ph))
        img = screen(img, w * smooth(520, 330, YY), rgb(cols[k]))
    img = horizon(img, rgb("#fff0b8"), 0.95, 44, centre=500, spread=680, wide=0.35)
    img = bokeh(img, rng, 28, 5, 30, (0, 20, W, 360), rgb("#ffd08a"), 0.18, rim=0.45, fade=lambda y: 0.4 + 0.6 * smooth(0, 320, y))
    img = ring_set(img, 930, 120, [(48, 0.9), (30, 0.6), (11, 0.7)], 1.6, rgb("#ffcf8a"), 0.22)
    return img


def day(rng):
    img = vgrad([(0, "#2a6fd0"), (150, "#4c9be6"), (280, "#8cc8f4"), (360, "#d4ecfb"), (410, "#f6fbff"), (470, "#d4e6f2"), (600, "#a9bfd0"), (720, "#97a8b6")])
    img = screen(img, glow(280, 90, 560, 230) * 0.30, rgb("#8fd0ff"))
    # big soft white glows, like clouds of light
    img = screen(img, glow(880, 210, 360, 110, 2.4) * 0.38, rgb("#ffffff"))
    img = screen(img, glow(300, 280, 420, 90, 2.4) * 0.34, rgb("#ffffff"))
    img = screen(img, glow(1120, 330, 300, 70, 2.4) * 0.30, rgb("#ffffff"))
    img = horizon(img, rgb("#ffffff"), 0.9, 48, wide=0.25)
    img = bokeh(img, rng, 12, 12, 46, (0, 30, W, 330), rgb("#ffffff"), 0.16, rim=0.4, fade=lambda y: 1)
    img = ring_set(img, 1060, 140, [(52, 0.8), (31, 0.55)], 1.5, rgb("#ffffff"), 0.30)
    return img


def night(rng):
    img = vgrad([(0, "#02030e"), (150, "#070d2c"), (280, "#12206a"), (350, "#1f4a8c"), (400, "#3aa6b0"), (450, "#245c78"), (600, "#14284a"), (720, "#101c36")])
    img = screen(img, glow(900, 140, 560, 240) * 0.22, rgb("#3a3fc0"))
    img = horizon(img, rgb("#7ee8de"), 0.82, 40, centre=640, spread=640, wide=0.30)
    # stars: many tiny points, a few with a glow
    stars = np.zeros((H, W), np.float32)
    for _ in range(420):
        x = int(rng.random() * W)
        y = int(rng.random() ** 1.3 * 340)
        stars[y, x] = max(stars[y, x], 0.25 + 0.75 * rng.random() ** 2)
    sm = np.asarray(Image.fromarray((stars * 255).astype(np.uint8)).resize((W, H)).filter(__import__("PIL.ImageFilter", fromlist=["x"]).GaussianBlur(0.7)), np.float32) / 255
    img = screen(img, np.clip(sm * 3.2, 0, 1), rgb("#dbe8ff"))
    for _ in range(12):
        img = screen(img, glow(rng.random() * W, rng.random() * 300, 7, 7) * 0.5, rgb("#cfe0ff"))
    img = bokeh(img, rng, 20, 8, 38, (0, 60, W, 380), rgb("#4d8fd8"), 0.16, rim=0.5, fade=lambda y: 1)
    img = ring_set(img, 330, 210, [(40, 0.8), (24, 0.5)], 1.4, rgb("#6ab0ff"), 0.22)
    return img


def violet(rng):
    img = vgrad([(0, "#14052e"), (120, "#3a0f78"), (250, "#7a2cb8"), (330, "#c04ad0"), (395, "#f0b8f2"), (470, "#a874c0"), (600, "#6a4c86"), (720, "#5c4676")])
    img = screen(img, glow(260, 160, 520, 260) * 0.30, rgb("#9a3ce8"))
    img = screen(img, glow(1030, 120, 440, 230) * 0.28, rgb("#e0409e"))
    # haze: slow drifting clouds of colour
    n = noise_field(rng, 7, 4)
    img = screen(img, (n - 0.35).clip(0) * smooth(500, 120, YY) * 0.35, rgb("#d070ff"))
    img = horizon(img, rgb("#ffe4ff"), 0.9, 44, centre=600, spread=700, wide=0.30)
    img = ring_cluster(img, rng, 300, 190, 78, rgb("#f2d2ff"), 0.30)
    img = ring_cluster(img, rng, 960, 250, 56, rgb("#ffd6f2"), 0.28)
    img = ring_cluster(img, rng, 1170, 90, 38, rgb("#e8c8ff"), 0.26)
    img = bokeh(img, rng, 24, 5, 28, (0, 20, W, 360), rgb("#f0b8ff"), 0.18, rim=0.5, fade=lambda y: 0.4 + 0.6 * smooth(0, 320, y))
    return img


def arc(img, cx, cy, r, a0, a1, width, col, k):
    """A thin crisp arc of a circle from angle a0 to a1 (degrees), its ends fading out."""
    d = np.sqrt((XX - cx) ** 2 + (YY - cy) ** 2)
    ang = np.degrees(np.arctan2(YY - cy, XX - cx))
    t = np.clip((ang - a0) / (a1 - a0), 0, 1)
    inside = ((ang >= a0) & (ang <= a1)).astype(np.float32) * np.maximum(np.sin(t * np.pi), 0) ** 0.6
    return screen(img, np.exp(-((d - r) / width) ** 2) * inside * k, col)


def carbon(rng):
    """Graphite: a dark top for white text, a fine brushed grain with a faint weave, a soft cool-grey glow at the horizon (the grey of floor.png's edge),
    and a few crisp green glints and thin arcs."""
    img = vgrad([(0, "#0b0d10"), (160, "#171b20"), (300, "#2a3138"), (370, "#4a545c"), (405, "#8d9aa2"), (460, "#4a545c"), (600, "#2e353b"), (720, "#262c31")])
    img = screen(img, glow(420, 190, 620, 190) * 0.10, rgb("#8aa0ae"))
    # brushed grain: every row has its own tone that drifts slowly along it
    rows = rng.random((H, 1)).astype(np.float32)
    drift = noise_field(rng, 5, 90)
    grain = (rows - 0.5) * 0.7 + (drift - 0.5) * 0.9
    # a fine weave of period 8 px on top, faint
    weave = np.sin((XX + YY) * (2 * np.pi / 8.0)) * np.sin((XX - YY) * (2 * np.pi / 8.0))
    lum = img.mean(axis=2, keepdims=True)
    fade = 1 - 0.7 * smooth(330, 420, YY)[:, :, None]
    img = img + ((grain * 0.030 + weave * 0.020)[:, :, None]) * (0.35 + lum) * fade
    # the soft cool-grey glow at the horizon, brightest in the middle
    img = horizon(img, rgb("#c3d0d7"), 0.50, 36, centre=640, spread=720, wide=0.12)
    img = screen(img, glow(640, 392, 520, 46) * 0.10, rgb("#dfe8ec"))
    # crisp green: small cores with a short streak, and thin arcs
    g = rgb("#7bd13a")
    hot = rgb("#e4ffc4")
    for cx, cy, r, k in [(214, 118, 3.2, 0.95), (930, 74, 2.6, 0.85), (1086, 292, 3.6, 1.0), (566, 246, 2.2, 0.7), (118, 326, 2.8, 0.8)]:
        img = screen(img, glow(cx, cy, r * 4.5, r * 4.5) * 0.20 * k, g)
        img = screen(img, glow(cx, cy, r * 11, r * 0.9) * 0.55 * k, g)
        img = screen(img, glow(cx, cy, r, r) * k, hot)
    img = arc(img, 1010, 330, 120, 200, 332, 1.0, g, 0.85)
    img = arc(img, 1010, 330, 138, 214, 300, 0.8, g, 0.45)
    img = arc(img, 250, 150, 84, 20, 120, 1.0, g, 0.75)
    img = arc(img, 640, 60, 330, 30, 150, 0.9, g, 0.30)
    return img


def aurora(rng):
    img = vgrad([(0, "#030c1c"), (130, "#06203a"), (260, "#0c4660"), (340, "#127c88"), (400, "#69d9c8"), (470, "#2a8a98"), (600, "#1d4a62"), (720, "#173c52")])
    xs = np.linspace(0, 1, W, dtype=np.float32)[None, :]
    n1 = noise_field(rng, 14, 2)[:1, :] if False else None
    # curtains: wavy bands, brighter at their lower edge, with vertical streaks
    streak = noise_field(rng, 90, 2)
    for k, (c, col, amp) in enumerate([(210, "#38f0a0", 0.50), (265, "#3ad8d0", 0.42), (170, "#46f08c", 0.34)]):
        ph = rng.random() * 6.28
        yc = c + 34 * np.sin(xs * 2.3 * np.pi + ph) + 16 * np.sin(xs * 5.1 * np.pi + ph * 1.7)
        d = YY - yc
        w = np.where(d < 0, np.exp(-(d / 70) ** 2), np.exp(-(d / 14) ** 2)) * amp
        w = w * (0.55 + 0.7 * streak[:, :]) * smooth(0, 0.18, xs) * smooth(1.01, 0.8, xs)
        img = screen(img, w, rgb(col))
    # a magenta fringe along the lower edge of the lowest curtain
    ph = rng.random() * 6.28
    yc = 300 + 30 * np.sin(xs * 2.3 * np.pi + ph) + 14 * np.sin(xs * 5.1 * np.pi + ph * 1.7)
    img = screen(img, np.exp(-(((YY - yc - 6) / 30) ** 2)) * 0.34 * (0.75 + 0.35 * streak), rgb("#d83cc0"))
    img = horizon(img, rgb("#c4fff0"), 0.75, 42, centre=640, spread=720, wide=0.22)
    img = bokeh(img, rng, 16, 6, 28, (0, 40, W, 360), rgb("#7ef0d0"), 0.14, rim=0.5, fade=lambda y: 1)
    img = ring_set(img, 1100, 240, [(42, 0.7), (25, 0.5)], 1.4, rgb("#9ff5e0"), 0.22)
    return img


MAKERS = {"blades": blades, "spectrum": spectrum, "day": day, "night": night, "violet": violet, "carbon": carbon, "aurora": aurora}


def main(argv):
    if "--list" in argv:
        for i, l in DESIGNS:
            print(f"{i}\t{l}")
        return 0
    out = Path(__file__).resolve().parents[2] / "nxe" / "nxe" / "assets" / "skies"
    only = None
    args = [a for a in argv if not a.startswith("--")]
    if "--only" in argv:
        only = argv[argv.index("--only") + 1]
        args = [a for a in args if a != only]
    if args:
        out = Path(args[0])
    out.mkdir(parents=True, exist_ok=True)
    for n, (i, _) in enumerate(DESIGNS):
        if i not in MAKERS or (only and i != only):
            continue
        rng = np.random.default_rng(1000 + n)
        img = finish(MAKERS[i](rng), 7000 + n)
        path = out / f"sky-{i}.png"
        img.save(path, optimize=True, compress_level=9)
        print(f"{path} {path.stat().st_size // 1024} KB")
        thumb(img, out / f"thumb-{i}.png")
    if not only or only == "classic":
        classic = Image.open(out.parent / "sky.png").convert("RGB")
        thumb(classic, out / "thumb-classic.png")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))

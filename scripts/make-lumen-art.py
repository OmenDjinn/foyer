#!/usr/bin/env python3
"""Make Lumen's backdrops (themes/lumen/assets/art): original pictures, computed from nothing but this file.
Needs numpy and PIL. The same file gives the same bytes. SPDX-License-Identifier: GPL-3.0-only"""
import io
from pathlib import Path
import numpy as np
from PIL import Image

W, H = 1920, 1080
SEED = 20261220
LIMIT = 900_000
SMALL = (1280, 720)
SMALL_LIMIT = 170_000
OUT = Path(__file__).resolve().parent.parent / "themes/lumen/assets/art"
Y, X = np.mgrid[0:H, 0:W].astype(np.float64)


def smooth(a, b, v):
    """0 below a, 1 above b, an S curve between (no kink at either end)."""
    t = np.clip((v - a) / (b - a), 0.0, 1.0)
    return t * t * t * (t * (t * 6 - 15) + 10)


def rgb(*c):
    return np.array(c, dtype=np.float64)


def blob(cx, cy, sx, sy, power=1.0):
    return np.exp(-((((X - cx) / sx) ** 2 + ((Y - cy) / sy) ** 2) ** power))


def over(img, colour, amount):
    """Move the picture toward a colour. amount is 0..1 per pixel; the colour can vary per pixel."""
    return img + (colour - img) * amount[..., None]


def vertical(top, bottom):
    return rgb(*top) + (rgb(*bottom) - rgb(*top)) * smooth(0, H, Y)[..., None]


def across(stops):
    """A colour that changes from left to right: [(x, (r, g, b)), ...]."""
    xs = [s[0] for s in stops]
    line = np.stack([np.interp(X[0], xs, [s[1][i] for s in stops]) for i in range(3)], axis=-1)
    for _ in range(2):  # round the corners at the stops
        k = 241
        pad = np.pad(line, ((k // 2, k // 2), (0, 0)), mode="edge")
        line = np.stack([np.convolve(pad[:, i], np.ones(k) / k, mode="valid") for i in range(3)], axis=-1)
    return np.broadcast_to(line[None], (H, W, 3))


def fold(y0, waves, above, below, start, full, swell=(1400.0, 0.0)):
    """A broad fold of light, far out of focus. Its middle line is a sum of slow waves. One side of it
    falls off quickly and the other slowly, as on a turn of cloth. It grows from nothing between
    x=start and x=full, so the left of the picture stays quiet."""
    mid = y0 + sum(a * np.sin(2 * np.pi * X / length + phase) for a, length, phase in waves)
    breathe = 1.0 + 0.3 * np.sin(2 * np.pi * X / swell[0] + swell[1])
    d = Y - mid
    # the two widths join without a crease: blend them near the middle line
    mix = smooth(-60, 60, d)
    width = (above * (1 - mix) + below * mix) * breathe
    shape = np.exp(-((d / width) ** 2))
    return shape * smooth(start, full, X)


def join(*layers):
    """Lay lights over each other without ever passing full."""
    left = 1.0
    for strength, layer in layers:
        left = left * (1.0 - strength * layer)
    return 1.0 - left


def page():
    img = np.broadcast_to(rgb(5, 7, 13), (H, W, 3)).copy()
    # the shaft: it starts above the top edge, leans to the right and widens as it falls
    mid = 280 + 0.42 * Y
    wide = 250 + 0.36 * Y
    d = (X - mid) / wide
    beam = np.exp(-np.abs(d) ** 2.2) * (1 - smooth(-260, 640, Y)) / (1 - float(smooth(-260, 640, 0.0)))
    # two soft strands inside it, so that it reads as light and not as a spot
    strand = 0.90 + 0.10 * np.cos(2 * np.pi * (X - mid) / (wide * 1.5)) * smooth(0, 500, Y) + 0.10 * (1 - smooth(0, 500, Y))
    img = over(img, rgb(51, 51, 62), np.clip(beam * strand, 0, 1))
    img = over(img, rgb(27, 30, 40), blob(200, 930, 520, 270))
    return img


def home():
    # no points of light in the backdrops: the theme moves mote.png over them, and still dots look like dirt
    img = vertical((7, 11, 22), (4, 6, 12))
    sweep = (150, 2600, 2.5)  # both folds ride the same slow wave, so they never close into a shape
    light = join(
        (0.72, fold(730, [sweep, (26, 1150, 0.7)], 105, 270, 560, 1650, swell=(2600, 1.0))),
        (0.34, fold(360, [sweep, (22, 1300, 2.2)], 100, 230, 760, 1750, swell=(2400, 1.6))),
    )
    img = over(img, rgb(40, 62, 104), light)
    img = over(img, rgb(20, 34, 62), 0.45 * blob(1500, 520, 620, 420))
    return img


def welcome():
    img = vertical((9, 10, 22), (6, 5, 12))
    colour = across([(0, (34, 50, 98)), (880, (38, 52, 102)), (1330, (64, 46, 100)), (1640, (80, 48, 92)), (1920, (104, 56, 72))])
    sweep = (165, 2700, 0.5)
    light = join(
        (0.68, fold(640, [sweep, (28, 1200, 3.0)], 120, 280, 540, 1600, swell=(2500, 2.6))),
        (0.36, fold(270, [sweep, (22, 1400, 4.4)], 95, 210, 820, 1800, swell=(2300, 3.0))),
    )
    img = over(img, colour, light)
    img = over(img, colour * 0.55, 0.45 * blob(1560, 600, 640, 430))
    return img


def media():
    img = vertical((4, 11, 18), (3, 6, 11))
    colour = across([(0, (14, 58, 70)), (850, (16, 62, 74)), (1350, (22, 58, 88)), (1920, (32, 46, 94))])
    sweep = (135, 3000, 4.6)
    light = join(
        (0.64, fold(420, [sweep, (26, 1100, 5.0)], 130, 270, 500, 1550, swell=(2700, 3.3))),
        (0.40, fold(850, [sweep, (20, 1350, 0.4)], 110, 220, 760, 1750, swell=(2400, 3.8))),
    )
    img = over(img, colour, light)
    img = over(img, colour * 0.5, 0.45 * blob(1450, 560, 700, 450))
    return img


def quiet(light, floor=0.12):
    """Where the words of a page stand (the left, and everything below) the motif almost goes out."""
    return light * (floor + (1 - floor) * smooth(380, 1250, X)) * (1 - 0.82 * smooth(520, 900, Y))


def soft_rect(cx, cy, w, h, turn, blur, round_=40.0):
    """A rounded rectangle far out of focus, turned by `turn` radians."""
    c, s = np.cos(turn), np.sin(turn)
    u = (X - cx) * c + (Y - cy) * s
    v = -(X - cx) * s + (Y - cy) * c
    qx, qy = np.abs(u) - w / 2 + round_, np.abs(v) - h / 2 + round_
    d = np.hypot(np.maximum(qx, 0), np.maximum(qy, 0)) + np.minimum(np.maximum(qx, qy), 0) - round_
    return 1 - smooth(-blur, blur, d), np.exp(-((d / (blur * 0.55)) ** 2))


def ring(cx, cy, rx, ry, turn, width):
    """The line of an ellipse, soft."""
    c, s = np.cos(turn), np.sin(turn)
    u = (X - cx) * c + (Y - cy) * s
    v = -(X - cx) * s + (Y - cy) * c
    r = np.hypot(u / rx, v / ry)
    return np.exp(-(((r - 1) * min(rx, ry) / width) ** 2))


# ---- the other backdrops the user can choose for Welcome

def welcome_2():
    # first light: a warm horizon low on the right
    img = vertical((10, 12, 26), (8, 7, 14))
    glow = blob(1500, 620, 900, 230)
    img = over(img, rgb(128, 72, 66), 0.75 * quiet(glow, 0.2))
    img = over(img, rgb(196, 128, 74), 0.55 * quiet(blob(1540, 640, 520, 80), 0.1))
    img = over(img, rgb(52, 54, 104), 0.5 * quiet(blob(1300, 260, 800, 340), 0.3))
    for y0, amp, ph, strength in ((470, 16, 0.6, 0.30), (560, 22, 2.9, 0.22), (385, 12, 4.1, 0.16)):
        line = fold(y0, [(amp, 1700, ph)], 6, 40, 700, 1600, swell=(2200, ph))
        img = over(img, rgb(214, 156, 108), strength * line)
    return img


def welcome_3():
    # curtains of northern light
    img = vertical((4, 10, 18), (4, 7, 12))
    wob = 60 * np.sin(2 * np.pi * Y / 900 + 1.1) + 24 * np.sin(2 * np.pi * Y / 370 + 3.0)
    for x0, wide, strength, col in ((980, 70, 0.40, (40, 130, 110)), (1190, 130, 0.60, (38, 150, 128)), (1420, 60, 0.50, (70, 168, 130)),
                                    (1600, 150, 0.55, (44, 98, 134)), (1820, 80, 0.45, (92, 76, 146))):
        curtain = np.exp(-(((X - x0 - wob) / wide) ** 2)) * smooth(-120, 340, Y + 0.12 * (X - x0)) * (1 - smooth(300, 800, Y - 0.10 * (X - x0)))
        img = over(img, rgb(*col), strength * curtain)
    img = over(img, rgb(14, 40, 52), 0.6 * quiet(blob(1500, 420, 700, 380), 0.25))
    return img


def welcome_4():
    # deep water: a few large lamps out of focus
    img = vertical((5, 8, 24), (3, 4, 12))
    for cx, cy, r, strength, col in ((1420, 330, 250, 0.55, (44, 70, 148)), (1730, 540, 170, 0.45, (84, 62, 150)), (1090, 470, 130, 0.35, (34, 96, 142)),
                                     (1650, 150, 110, 0.35, (60, 110, 170)), (880, 200, 80, 0.22, (50, 78, 140))):
        d = np.hypot(X - cx, Y - cy)
        disc = 1 - smooth(r * 0.55, r * 1.35, d)
        img = over(img, rgb(*col), strength * quiet(disc, 0.3))
    img = over(img, rgb(20, 30, 76), 0.55 * blob(1350, 420, 760, 420))
    return img


# ---- one picture behind each page of the Media tab

def page_gallery():
    # loose prints of light, one over the other
    img = vertical((13, 9, 24), (6, 5, 12))
    img = over(img, rgb(56, 34, 76), 0.6 * blob(1420, 400, 700, 420))
    for cx, cy, w, h, turn, col, strength in ((1180, 300, 470, 300, -0.16, (86, 60, 140), 0.40), (1560, 380, 520, 330, 0.10, (150, 78, 118), 0.38),
                                              (1340, 520, 420, 270, 0.24, (64, 84, 156), 0.34), (1800, 190, 300, 220, -0.28, (168, 106, 96), 0.30)):
        fill, edge = soft_rect(cx, cy, w, h, turn, 34)
        img = over(img, rgb(*col), strength * quiet(fill, 0.2))
        img = over(img, rgb(212, 190, 236), 0.16 * quiet(edge, 0.1))
    return img


def page_downloads():
    # light that comes down in streaks
    img = vertical((4, 14, 20), (3, 7, 11))
    img = over(img, rgb(14, 56, 68), 0.65 * blob(1430, 380, 680, 460))
    slide = X - 0.14 * Y
    for x0, top, end, wide, strength in ((900, 40, 430, 9, 0.30), (1010, -80, 300, 16, 0.30), (1120, 130, 600, 7, 0.45), (1235, -40, 500, 26, 0.34),
                                         (1330, 220, 660, 10, 0.55), (1440, -60, 390, 14, 0.42), (1525, 90, 560, 34, 0.30), (1640, -90, 470, 8, 0.55),
                                         (1720, 170, 640, 18, 0.36), (1830, -20, 350, 11, 0.40)):
        streak = np.exp(-(((slide - x0) / wide) ** 2)) * smooth(top, end, Y) * (1 - smooth(end, end + 46, Y))
        head = np.exp(-(((slide - x0) / (wide * 1.3)) ** 2) - (((Y - end) / 30) ** 2))
        img = over(img, rgb(46, 142, 150), strength * quiet(streak, 0.25))
        img = over(img, rgb(176, 228, 220), strength * 0.9 * quiet(head, 0.2))
    return img


def page_spotify():
    # sound: waves that ride one over the other
    img = vertical((17, 8, 24), (8, 4, 12))
    img = over(img, rgb(68, 28, 70), 0.6 * blob(1400, 430, 760, 400))
    reach = np.exp(-(((X - 1420) / 520) ** 2))
    for k in range(9):
        t = k / 8
        amp = (34 + 92 * np.sin(np.pi * t)) * reach
        mid = 250 + 46 * k + amp * np.sin(2 * np.pi * X / (560 + 30 * k) + 0.55 * k) * np.cos(2 * np.pi * X / 1900 + 0.2 * k)
        line = np.exp(-(((Y - mid) / (3.4 + 2.2 * abs(t - 0.5))) ** 2)) + 0.28 * np.exp(-(((Y - mid) / 26) ** 2))
        col = rgb(196, 92, 130) * (1 - t) + rgb(112, 96, 204) * t
        img = over(img, col, np.clip((0.30 + 0.30 * np.sin(np.pi * t)) * quiet(line * smooth(520, 1150, X), 0.0), 0, 1))
    return img


def app_youtube():
    # a film: a lamp high on the right and its beams across the room
    img = vertical((16, 11, 14), (7, 5, 9))
    lx, ly = 1780.0, 120.0
    angle = np.arctan2(Y - ly, lx - X)
    far = np.hypot(X - lx, Y - ly)
    fan = smooth(-0.05, 0.16, angle) * (1 - smooth(0.52, 0.86, angle))
    strands = 0.55 + 0.25 * np.sin(angle * 37 + 1.0) + 0.20 * np.sin(angle * 83 + 2.4)
    beam = fan * strands * np.exp(-far / 1150) * smooth(20, 200, far)
    img = over(img, rgb(154, 112, 70), 0.62 * quiet(beam, 0.15))
    img = over(img, rgb(238, 204, 150), 0.60 * blob(lx, ly, 120, 90))
    img = over(img, rgb(72, 40, 58), 0.55 * quiet(blob(1300, 500, 640, 320), 0.2))
    return img


def app_browser():
    # ways around the world: orbits and the points on them
    img = vertical((5, 10, 24), (3, 6, 12))
    img = over(img, rgb(22, 44, 92), 0.65 * blob(1430, 420, 650, 430))
    cx, cy = 1450, 390
    for rx, ry, turn, strength in ((330, 330, 0.0, 0.34), (330, 130, -0.36, 0.30), (150, 330, -0.36, 0.26), (520, 190, -0.36, 0.22), (700, 290, 0.28, 0.14)):
        img = over(img, rgb(112, 156, 224), strength * quiet(ring(cx, cy, rx, ry, turn, 2.6), 0.15))
        img = over(img, rgb(52, 92, 170), strength * 0.6 * quiet(ring(cx, cy, rx, ry, turn, 26), 0.15))
    for px, py, r in ((1150, 510, 9), (1716, 195, 12), (1600, 640, 6), (1278, 150, 7), (1920, 560, 8)):
        img = over(img, rgb(206, 230, 255), 0.7 * quiet(blob(px, py, r, r), 0.3))
        img = over(img, rgb(96, 140, 220), 0.4 * quiet(blob(px, py, r * 5, r * 5), 0.3))
    return img


# ---- one picture behind each page of the Tools tab. They are saved smaller (SMALL): there is nothing sharp in them, and the folder of
# the theme has a limit

def page_extensions():
    # blocks of light that fit together, and one that is on its way to its place
    img = vertical((6, 15, 16), (4, 7, 10))
    img = over(img, rgb(18, 62, 52), 0.62 * blob(1430, 400, 700, 430))
    side, turn = 210, -0.14
    c, s = np.cos(turn), np.sin(turn)
    for i, j, col, strength in ((0, 0, (46, 128, 98), 0.42), (1, 0, (58, 150, 104), 0.50), (0, 1, (40, 112, 112), 0.40), (1, 1, (66, 158, 116), 0.36),
                                (2, 1, (44, 118, 126), 0.38), (0, 2, (44, 106, 92), 0.30), (1, 2, (54, 134, 96), 0.34), (2.32, -0.42, (150, 196, 116), 0.56)):
        u, v = (i - 1) * (side + 22), (j - 1) * (side + 22)
        fill, edge = soft_rect(1400 + u * c - v * s, 420 + u * s + v * c, side, side, turn, 15, 34)
        img = over(img, rgb(*col), strength * quiet(fill, 0.2))
        img = over(img, rgb(190, 236, 208), 0.20 * quiet(edge, 0.1))
    return img


def page_performance():
    # the times of the frames: a line that runs even, stumbles twice and runs even again, over the light it throws down
    img = vertical((17, 13, 10), (8, 6, 8))
    img = over(img, rgb(70, 50, 20), 0.60 * blob(1420, 440, 740, 400))
    even = 500 + 13 * np.sin(2 * np.pi * X / 210 + 0.6) + 8 * np.sin(2 * np.pi * X / 88 + 2.0)
    mid = even
    for x0, high, wide in ((1120, 90, 26), (1385, 300, 30), (1470, 120, 22), (1715, 200, 28)):
        mid = mid - high * np.exp(-np.abs((X - x0) / wide) ** 1.5)
    # (the line is as thick where it climbs as where it lies)
    line, d = np.pad(mid[0], 60, mode="edge"), np.full((H, W), 1e9)
    for k in range(-60, 61, 2):
        d = np.minimum(d, np.hypot(k, Y - line[60 + k:60 + k + W]))
    under = smooth(0, 14, Y - mid) * np.exp(-np.maximum(Y - even, 0) / 190)
    img = over(img, rgb(196, 138, 44), 0.34 * quiet(under, 0.12))
    img = over(img, rgb(214, 150, 52), 0.42 * quiet(np.exp(-((d / 20) ** 2)), 0.1))
    img = over(img, rgb(255, 222, 150), 0.88 * quiet(np.exp(-((d / 4.2) ** 2)), 0.06))
    for y0 in (200, 350):
        img = over(img, rgb(170, 140, 96), 0.13 * quiet(np.exp(-(((Y - y0) / 2.2) ** 2)), 0.0))
    return img


def page_shaders():
    # a surface of triangles, each with a light of its own
    img = vertical((9, 9, 26), (5, 5, 13))
    img = over(img, rgb(38, 36, 98), 0.62 * blob(1430, 400, 720, 430))
    rng = np.random.default_rng([SEED, 40])
    size, cols, rows = 190, 8, 6
    px = 640 + size * (np.arange(cols)[None, :] + 0.5 * (np.arange(rows)[:, None] % 2)) + rng.uniform(-34, 34, (rows, cols))
    py = -90 + size * 0.88 * np.arange(rows)[:, None] + rng.uniform(-30, 30, (rows, cols))
    for r in range(rows - 1):
        for k in range(cols - 1):
            a, b, e, f = (r, k), (r, k + 1), (r + 1, k), (r + 1, k + 1)
            for tri in (((a, b, e), (b, f, e)) if r % 2 == 0 else ((a, b, f), (a, f, e))):
                p = [(px[q], py[q]) for q in tri]
                # how far inside: the least distance to the three sides
                far = np.full((H, W), 1e9)
                turn = np.sign((p[1][0] - p[0][0]) * (p[2][1] - p[0][1]) - (p[1][1] - p[0][1]) * (p[2][0] - p[0][0]))
                for n in range(3):
                    (x0, y0), (x1, y1) = p[n], p[(n + 1) % 3]
                    far = np.minimum(far, turn * ((x1 - x0) * (Y - y0) - (y1 - y0) * (X - x0)) / np.hypot(x1 - x0, y1 - y0))
                cx, cy = sum(q[0] for q in p) / 3, sum(q[1] for q in p) / 3
                lit = float(np.exp(-(((cx - 1480) / 430) ** 2 + ((cy - 330) / 300) ** 2)))
                hue = np.clip((cx - 900) / 900 + rng.uniform(-0.2, 0.2), 0, 1)
                col = rgb(72, 166, 206) * (1 - hue) + rgb(150, 98, 220) * hue
                img = over(img, col, (0.05 + rng.uniform(0.22, 0.66) * lit) * quiet(smooth(-1.5, 3.5, far), 0.12))
                img = over(img, rgb(206, 220, 255), 0.30 * (0.25 + lit) * quiet(np.exp(-(((far - 1.5) / 2.6) ** 2)), 0.06))
    return img


def page_saves():
    # one thing and the copies that were made of it, each a little farther back and fainter
    img = vertical((6, 13, 22), (4, 6, 12))
    img = over(img, rgb(18, 52, 78), 0.62 * blob(1440, 410, 720, 430))
    far = 7
    for k in range(far, -1, -1):
        t = k / far
        w, h = 430 * (1 - 0.40 * t), 300 * (1 - 0.40 * t)
        cx, cy = 1210 + 560 * t ** 0.86, 500 - 330 * t ** 0.86
        fill, edge = soft_rect(cx, cy, w, h, -0.10, 9 + 9 * t, 38)
        near = 1 - t
        # each lies before the one behind it: it takes away what shines through, then gives its own light
        img = over(img, rgb(8, 22, 36), 0.55 * quiet(fill, 0.3))
        img = over(img, rgb(52, 132, 178) * near + rgb(66, 84, 158) * t, (0.16 + 0.34 * near) * quiet(fill, 0.2))
        img = over(img, rgb(196, 232, 250), (0.10 + 0.34 * near) * quiet(edge, 0.1))
    return img


def noise(rng, size=(H, W)):
    """Triangular noise of one step."""
    return rng.random(size) - rng.random(size)


def to_bytes(values):
    return np.clip(np.floor(values + 0.5), 0, 255).astype(np.uint8)


def png_bytes(picture):
    buf = io.BytesIO()
    picture.save(buf, "PNG", optimize=True)
    return buf.getvalue()


def save_backdrop(name, img, salt, size=(W, H), limit=LIMIT):
    """Dither to 8 bits with triangular noise of one step and a faint fine grain. A PNG with a palette
    loses nothing when there are few enough colours. Else a JPEG 4:4:4, dithered in its own colour space
    (brightness and the two colour parts apart), so that the decoder's rounding makes no steps of colour."""
    w, h = size
    if size != (W, H):
        img = np.stack([np.asarray(Image.fromarray(img[..., i].astype(np.float32), "F").resize(size, Image.LANCZOS), np.float64) for i in range(3)], axis=-1)
    rng = np.random.default_rng([SEED, 10, salt])
    light = noise(rng, (h, w)) + 0.22 * rng.standard_normal((h, w))
    plain = to_bytes(img + light[..., None])
    flat = plain.reshape(-1, 3).astype(np.uint32)
    codes = (flat[:, 0] << 16) | (flat[:, 1] << 8) | flat[:, 2]
    colours, index = np.unique(codes, return_inverse=True)
    data, suffix = None, "png"
    if len(colours) <= 256:
        picture = Image.fromarray(index.reshape(h, w).astype(np.uint8), "P")
        picture.putpalette(np.stack([colours >> 16, colours >> 8, colours], axis=1).astype(np.uint8).tobytes())
        data = png_bytes(picture)
    if data is None or len(data) > limit:
        ycc = img @ np.array([[0.299, -0.168736, 0.5], [0.587, -0.331264, -0.418688], [0.114, 0.5, -0.081312]])
        ycc += [0.0, 128.0, 128.0]
        ycc[..., 0] += light
        ycc[..., 1] += noise(rng, (h, w))
        ycc[..., 2] += noise(rng, (h, w))
        picture = Image.fromarray(to_bytes(ycc), "YCbCr")
        suffix = "jpg"
        for quality in range(99, 89, -1):
            buf = io.BytesIO()
            picture.save(buf, "JPEG", quality=quality, subsampling=0, optimize=True)
            data = buf.getvalue()
            if len(data) <= limit:
                break
        print(f"{name}: quality {quality}")
    assert len(data) <= limit, name
    for old in ("png", "jpg"):
        (OUT / f"{name}.{old}").unlink(missing_ok=True)
    (OUT / f"{name}.{suffix}").write_bytes(data)
    print(f"{name}.{suffix} {len(data)} bytes")


def mote():
    n = 64
    y, x = np.mgrid[0:n, 0:n] - (n - 1) / 2
    r = np.hypot(x, y)
    edge = np.exp(-0.5 * (31.0 / 11.0) ** 2)
    a = np.clip((np.exp(-0.5 * (r / 11.0) ** 2) - edge) / (1 - edge), 0, 1)
    out = np.full((n, n, 4), 255, np.uint8)
    out[..., 3] = np.floor(255 * a / a.max() + 0.5).astype(np.uint8)
    return out


def lift():
    """The dark at the top and at the foot of a game's picture (components/stage.slint), with a soft left edge: at the start of a game it
    is moved to the right, out of the window (screens/splash.slint). The edge is a third of the picture: half as wide as the window."""
    w, h = 768, 512
    x, y = (np.arange(w) + 0.5) / w, (np.arange(h) + 0.5) / h
    top = np.interp(y / 0.36, (0, 0.55, 1), (0x8C, 0x40, 0), right=0)
    foot = np.interp((1 - y) / 0.62, (0, 0.32, 0.72, 1), (0xD9, 0x99, 0x33, 0), right=0)
    t = np.clip(x * 3, 0, 1)
    out = np.full((h, w, 4), (4, 6, 12, 0), np.uint8)
    out[..., 3] = np.floor(np.outer(np.maximum(top, foot), t * t * (3 - 2 * t)) + 0.5).astype(np.uint8)
    return out


# the light a figure stands in: brightest under its feet, gone at the rim
FLOOR = """<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 200 60" width="800" height="240"><defs><radialGradient id="g">\
<stop offset="0" stop-color="#ffffff" stop-opacity="0.22"/><stop offset="0.55" stop-color="#ffffff" stop-opacity="0.07"/>\
<stop offset="1" stop-color="#ffffff" stop-opacity="0"/></radialGradient></defs><ellipse cx="100" cy="30" rx="100" ry="30" fill="url(#g)"/></svg>
"""


# the square tiles of the rows of Media and Tools: name, backdrop, the square cut out of it (side, left, top), the colour screened over its top
TILES = (
    ("youtube", "app-youtube", 820, 1100, 0, (0x7A, 0x32, 0x20)),
    ("browser", "app-browser", 760, 1070, 20, (0x1D, 0x43, 0x82)),
    ("spotify", "page-spotify", 700, 1150, 90, (0x64, 0x24, 0x5E)),
    ("gallery", "page-gallery", 780, 1020, 20, (0x3D, 0x2F, 0x72)),
    ("downloads", "page-downloads", 760, 1010, 80, (0x0F, 0x53, 0x58)),
    ("extensions", "page-extensions", 760, 1020, 30, (0x17, 0x56, 0x3C)),
    ("performance", "page-performance", 700, 1080, 30, (0x6A, 0x4A, 0x14)),
    ("shaders", "page-shaders", 720, 1100, 10, (0x34, 0x34, 0x86)),
    ("saves", "page-saves", 720, 940, 60, (0x17, 0x46, 0x6A)),
)


def tiles():
    """Cut the tiles out of the backdrops already saved, so that a tile is its page's own picture at a smaller size."""
    fall = np.linspace(1.0, 0.0, 320)[:, None, None]
    for name, source, side, left, top, colour in TILES:
        whole = Image.open(OUT / f"{source}.jpg").convert("RGB")
        n = whole.width / W
        cut = whole.crop(tuple(round(v * n) for v in (left, top, left + side, top + side)))
        v = np.asarray(cut.resize((320, 320), Image.LANCZOS), np.float64) / 255
        v = 1 - (1 - v) * (1 - rgb(*colour) / 255 * fall)
        Image.fromarray(to_bytes(255 * v ** (1 / 1.06)), "RGB").save(OUT / f"tile-{name}.jpg", "JPEG", quality=92, optimize=True)
        print(f"tile-{name}.jpg {(OUT / f'tile-{name}.jpg').stat().st_size} bytes")


def small_ones():
    """The backdrops of Welcome to choose from, small: a list shows all of them at once."""
    for n in (2, 3, 4):
        name = f"small-welcome-{n}.jpg"
        whole = Image.open(OUT / f"welcome-{n}.jpg").convert("RGB")
        whole.resize((352, 198), Image.LANCZOS).save(OUT / name, "JPEG", quality=92, optimize=True)
        print(f"{name} {(OUT / name).stat().st_size} bytes")


def main():
    OUT.mkdir(parents=True, exist_ok=True)
    (OUT / "floor.svg").write_text(FLOOR)
    # the order is the salt of the grain: add new pictures at the end
    for salt, make in enumerate((page, home, welcome, media, welcome_2, welcome_3, welcome_4, page_gallery, page_downloads, page_spotify, app_youtube, app_browser)):
        save_backdrop(make.__name__.replace("_", "-"), make(), salt)
    for salt, make in enumerate((page_extensions, page_performance, page_shaders, page_saves), 12):
        save_backdrop(make.__name__.replace("_", "-"), make(), salt, SMALL, SMALL_LIMIT)
    for make in (mote, lift):
        data = png_bytes(Image.fromarray(make(), "RGBA"))
        (OUT / f"{make.__name__}.png").write_bytes(data)
        print(f"{make.__name__}.png {len(data)} bytes")
    tiles()
    small_ones()


if __name__ == "__main__":
    main()

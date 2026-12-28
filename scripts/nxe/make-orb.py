#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-only
"""Makes the NXE theme's sign: a silver ball with a green F of light wrapped round it (design "B, lit swoosh F", 2026-12-21).

    scripts/nxe/make-orb.py [OUT_DIR]          (default: nxe/nxe/assets/orb/ next to the scripts folder)

Writes orb.png (the ball at the lower right of the stage and in a notice, 64 design px a side, the ball 49.3 across in the middle,
as the orb.svg it replaced) and orb-sign.png (the small sign in the guide, 40 design px, the ball 29.6 across, as the disc of the old sign). Both are drawn 4x
bigger than their design size, so they stay sharp up to a scale of 4.

Every pixel of the disc is a point on a turned sphere; the F is laid out in longitude and latitude on that sphere, so its strokes bend
with the ball. The strokes taper: thin where they meet, wide toward the rim. Original work: the idea of a lit letter on a ball is old and
common; no art is traced. Deterministic (no random numbers): the same run gives the same bytes. Needs numpy and Pillow.
"""
import math
import sys
from pathlib import Path

import numpy as np
from PIL import Image, ImageFilter

SUPER = 4                         # drawn this many times bigger, then made smaller (smooth edges)
YAW, PITCH = 16, -8               # how the ball is turned (degrees)
DX, DY = 17, -4                   # where the F sits on the ball (longitude, latitude, degrees)
LIGHT = np.array([-0.45, 0.65, 0.62])
SILVER = np.array([0.74, 0.77, 0.78])
# the F's light: dark green at the edge of a stroke, white-yellow deep inside it
EDGE, MID, CORE = np.array([0.20, 0.50, 0.03]), np.array([0.50, 0.84, 0.08]), np.array([0.90, 1.0, 0.52])
HALO = np.array([0.55, 0.90, 0.16])


def ball(n_px):
    """normals, the disc, longitude and latitude (degrees) of an n_px square that the ball fills"""
    a = (np.arange(n_px) + 0.5) / n_px * 2 - 1
    u, v = np.meshgrid(a, a)
    y = -v
    r2 = u * u + y * y
    inside = r2 <= 1.0
    z = np.sqrt(np.clip(1 - r2, 0, 1))
    n = np.stack([u, y, z], -1)
    cy, sy = math.cos(math.radians(YAW)), math.sin(math.radians(YAW))
    cp, sp = math.cos(math.radians(PITCH)), math.sin(math.radians(PITCH))
    ry = np.array([[cy, 0, sy], [0, 1, 0], [-sy, 0, cy]])
    rx = np.array([[1, 0, 0], [0, cp, -sp], [0, sp, cp]])
    q = n @ (rx @ ry).T
    lon = np.degrees(np.arctan2(q[..., 0], q[..., 2]))
    lat = np.degrees(np.arcsin(np.clip(q[..., 1], -1, 1)))
    return n, inside, np.sqrt(r2), lon, lat


def letter(lon, lat):
    """the F: a stem leaning right as it rises, and two arms that sweep down a little and widen toward the rim"""
    lon, lat = lon - DX, lat - DY
    c = -27 + 7 * (lat / 62)
    w = 6.5 + 6.5 * np.clip(np.abs(lat) / 62, 0, 1.6) ** 2
    stem = (np.abs(lon - c) <= w) & (lat <= 64) & (lat >= -62)

    def arm(lat0, drop, w0, w1, lon_end):
        t = np.clip((lon + 27) / 70, 0, 2)
        return (np.abs(lat - (lat0 - drop * t)) <= w0 + w1 * t ** 1.6) & (lon >= -32) & (lon <= lon_end)

    return stem | arm(55, 7, 7, 6, 44) | arm(12, 5, 5.5, 5, 26)


def blur(m, radius):
    im = Image.fromarray((np.clip(m, 0, 1) * 255).astype(np.uint8))
    return np.asarray(im.filter(ImageFilter.GaussianBlur(radius)), dtype=np.float64) / 255.0


def draw(box_px, ball_frac):
    """an RGBA picture box_px a side, the ball ball_frac of it across, in the middle"""
    big = box_px * SUPER
    d = int(round(big * ball_frac))
    n, inside, r, lon, lat = ball(d)
    m = letter(lon, lat) & inside

    light = LIGHT / np.linalg.norm(LIGHT)
    half = light + np.array([0, 0, 1.0])
    half /= np.linalg.norm(half)
    diff = np.clip(n @ light, 0, 1)
    spec = np.clip(n @ half, 0, 1) ** 70
    fres = (1 - n[..., 2]) ** 3
    col = SILVER[None, None] * (0.30 + 0.70 * diff)[..., None] + (0.75 * spec)[..., None] + (0.18 * fres)[..., None] * np.array([0.9, 0.95, 1.0])
    col *= (0.82 + 0.18 * np.clip(n[..., 1] + 0.6, 0, 1))[..., None]          # darker underside

    deep = np.clip(blur(m.astype(float), d * 0.02) * 1.35, 0, 1)             # 0 at a stroke's edge, 1 deep inside
    t = deep ** 1.6
    glow = np.where((t < 0.5)[..., None], EDGE + (MID - EDGE) * (t / 0.5)[..., None], MID + (CORE - MID) * ((t - 0.5) / 0.5)[..., None])
    lip = np.clip(1 - deep * 2.2, 0, 1)                                       # a darker lip along the groove
    col = np.where(m[..., None], glow * (1 - 0.40 * lip[..., None]), col)
    bloom = blur(m.astype(float), d * 0.05)
    col = col + (0.55 * bloom)[..., None] * HALO * (~m)[..., None]
    rim = np.clip((r - 0.965) / 0.035, 0, 1) * inside                         # a thin dark edge, so the ball holds on any ground
    col = col * (1 - 0.35 * rim)[..., None]

    # on the whole box: the ball, and a faint green halo where the F's light spills over the rim
    out = np.zeros((big, big, 4))
    o = (big - d) // 2
    out[o:o + d, o:o + d, :3] = np.clip(col, 0, 1)
    out[o:o + d, o:o + d, 3] = inside
    spill = np.zeros((big, big))
    spill[o:o + d, o:o + d] = m
    spill = blur(spill, big * 0.035) * 0.45
    a = out[..., 3]
    halo_a = spill * (1 - a)
    out[..., :3] = np.where((a > 0)[..., None], out[..., :3], HALO)
    out[..., 3] = a + halo_a
    img = Image.fromarray((np.clip(out, 0, 1) * 255).round().astype(np.uint8), "RGBA")
    return img.convert("RGBa").resize((box_px, box_px), Image.LANCZOS).convert("RGBA")   # premultiplied, no fringe


def main():
    here = Path(__file__).resolve().parent
    out = Path(sys.argv[1]) if len(sys.argv) > 1 else here.parent.parent / "nxe" / "nxe" / "assets" / "orb"
    out.mkdir(parents=True, exist_ok=True)
    draw(64 * 4, 49.3 / 64).save(out / "orb.png", optimize=True)
    draw(40 * 4, 0.74).save(out / "orb-sign.png", optimize=True)    # as big as the old sign's disc
    print(out / "orb.png", out / "orb-sign.png")


if __name__ == "__main__":
    main()

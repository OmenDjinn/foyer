#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-only
"""Makes the pictures of the two looks' entrances (`[entrance]` in their theme.toml): what the screen shows while the console starts
again with that look.

    scripts/make-entrance.py

Writes nxe/nxe/assets/entrance/ball.png (the ball of nxe/make-orb.py, large) and glow.png (the green light behind it), and
themes/lumen/assets/art/entrance.png (the point of light with which Lumen's own start begins, screens/boot.slint). Original work, all of
it is computed here. The lights have a little noise in them, or their dark parts would show rings; it is the same at every run. Needs
numpy and Pillow.
"""
import importlib.util
from pathlib import Path

import numpy as np
from PIL import Image

ROOT = Path(__file__).resolve().parent.parent


def light(n_px, color_at, seed):
    """an RGBA light n_px a side: color_at(r) gives red, green, blue and alpha (0 to 1) at r (0 in the middle, 1 at the edge)"""
    a = (np.arange(n_px) + 0.5) / n_px * 2 - 1
    x, y = np.meshgrid(a, a)
    c = color_at(np.hypot(x, y))
    noise = np.random.default_rng(seed).triangular(-1, 0, 1, (n_px, n_px))
    alpha = np.clip(np.where(c[..., 3] > 0, c[..., 3] * 255 + noise * 0.8, 0), 0, 255).round()
    rgb = np.clip(c[..., :3], 0, 1) * 255
    rgb[alpha == 0] = 0
    return Image.fromarray(np.dstack([rgb.round(), alpha]).astype(np.uint8), "RGBA")


def green(r):
    """soft, and gone at the edge"""
    fall = np.clip(1 - r, 0, 1)
    a = 0.34 * fall ** 2 * (3 - 2 * fall)
    return np.dstack([np.full_like(r, 0.44), np.full_like(r, 0.86), np.full_like(r, 0.20), a])


# the gradient of the point in themes/lumen/screens/boot.slint: where, and red, green, blue, alpha
POINT = [(0.00, (255, 255, 255, 255)), (0.18, (219, 232, 255, 204)), (0.46, (159, 192, 255, 51)), (0.70, (159, 192, 255, 0))]


def point(r):
    # a gradient of a square reaches to its corners there
    at = r / np.sqrt(2)
    xs = [p[0] for p in POINT]
    return np.dstack([np.interp(at, xs, [p[1][k] / 255 for p in POINT]) for k in range(4)])


def main():
    spec = importlib.util.spec_from_file_location("orb", ROOT / "scripts" / "nxe" / "make-orb.py")
    orb = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(orb)
    nxe = ROOT / "nxe" / "nxe" / "assets" / "entrance"
    nxe.mkdir(parents=True, exist_ok=True)
    orb.draw(512, 49.3 / 64).save(nxe / "ball.png", optimize=True)
    light(320, green, 360).save(nxe / "glow.png", optimize=True)
    light(192, point, 1).save(ROOT / "themes" / "lumen" / "assets" / "art" / "entrance.png", optimize=True)


if __name__ == "__main__":
    main()

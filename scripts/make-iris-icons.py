#!/usr/bin/env python3
"""Draw the signs of the round buttons of Iris (themes/iris/icons/door-*.svg) and those of the network beside its clock (net-*.svg): solid, round
shapes with something cut out of them, all on a 24 x 24 sheet and all from the numbers in this file. Nothing is read, downloaded or traced.

Every sign is what is added (white in a mask) less what is cut (black), so one plain fill carries it and the theme colours it.
    make-iris-icons.py [--check]
SPDX-License-Identifier: GPL-3.0-only"""
import math
import sys
from pathlib import Path

OUT = Path(__file__).resolve().parent.parent / "themes/iris/icons"
ADD, CUT = "#fff", "#000"
PALE = "#525252"  # a third of it: what is missing of a signal


def n(v):
    return f"{v:.2f}".rstrip("0").rstrip(".")


def box(x, y, w, h, r, ink=ADD):
    return f'<rect x="{n(x)}" y="{n(y)}" width="{n(w)}" height="{n(h)}" rx="{n(r)}" fill="{ink}"/>'


def dot(x, y, r, ink=ADD):
    return f'<circle cx="{n(x)}" cy="{n(y)}" r="{n(r)}" fill="{ink}"/>'


def area(d, ink=ADD, round_=0.0):
    """a filled outline; `round_` rounds its corners by drawing its edge with it"""
    edge = f' stroke="{ink}" stroke-width="{n(round_)}" stroke-linejoin="round"' if round_ else ""
    return f'<path d="{d}" fill="{ink}"{edge}/>'


def line(d, w, ink=ADD):
    return f'<path d="{d}" fill="none" stroke="{ink}" stroke-width="{n(w)}" stroke-linecap="round" stroke-linejoin="round"/>'


def at(deg, r, cx=12.0, cy=12.0):
    a = math.radians(deg)
    return cx + r * math.cos(a), cy + r * math.sin(a)


def star(cx, cy, r, ink=ADD):
    """four points, the sides drawn in"""
    q = r * 0.16
    return area(f"M{n(cx)} {n(cy - r)}Q{n(cx + q)} {n(cy - q)} {n(cx + r)} {n(cy)}Q{n(cx + q)} {n(cy + q)} {n(cx)} {n(cy + r)}"
                f"Q{n(cx - q)} {n(cy + q)} {n(cx - r)} {n(cy)}Q{n(cx - q)} {n(cy - q)} {n(cx)} {n(cy - r)}Z", ink, r * 0.18)


def gear(teeth=8, out=10.2, root=7.6):
    pts = []
    for i in range(teeth):
        mid = i * 360 / teeth - 90
        for deg, r in ((-15, root), (-10, out), (10, out), (15, root)):
            pts.append(at(mid + deg * 8 / teeth, r))
    return area("M" + "L".join(f"{n(x)} {n(y)}" for x, y in pts) + "Z", ADD, 1.5)


def five(cx, cy, r, ink):
    """a flower of five round petals with a heart"""
    out = "".join(dot(*at(-90 + 72 * i, r * 0.62, cx, cy), r * 0.46, ink) for i in range(5))
    return out + dot(cx, cy, r * 0.62, ink) + dot(cx, cy, r * 0.34, ADD if ink == CUT else CUT)


SIGNS = {
    # a leaf of paper with a flower at its head and one line under it
    "welcome": [box(3.5, 2.5, 17, 19, 4.2), five(12, 9.6, 4.6, CUT), line("M8 17.6H16", 1.9, CUT)],
    # a reading glass with a thick rim
    "search": [dot(10.4, 10.4, 8.1), dot(10.4, 10.4, 4.7, CUT), line("M16.3 16.3L20.2 20.2", 3.9)],
    # a box of things, and two more behind it
    "collections": [box(7, 2.2, 10, 2.3, 1.15), box(5, 5.3, 14, 2.3, 1.15), box(2.8, 8.6, 18.4, 13, 3.8), star(12, 15.1, 4.2, CUT)],
    # a camera: what was caught of a game
    "captures": [area("M8.6 4.2H15.4L17 7H7Z", ADD, 1.8), box(2.2, 6.4, 19.6, 14.4, 4), dot(12, 13.6, 4.9, CUT), dot(12, 13.6, 2.7), dot(18.4, 9.8, 1.15, CUT)],
    # an arrow that comes down into a tray
    "downloads": [box(9.9, 2.4, 4.2, 9, 1.2), area("M5.8 9.4H18.2L12 15.6Z", ADD, 2.2), line("M3.9 15.4V18Q3.9 20.2 6.1 20.2H17.9Q20.1 20.2 20.1 18V15.4", 3.2)],
    # three tiles and a round one
    "apps": [box(3, 3, 8.2, 8.2, 2.6), box(12.8, 3, 8.2, 8.2, 2.6), box(3, 12.8, 8.2, 8.2, 2.6), dot(16.9, 16.9, 4.3)],
    # a piece of a puzzle
    "extensions": [box(3, 7, 14.4, 14.4, 2.6), dot(10.2, 6.2, 3.3), dot(18, 14.2, 3.3), dot(3, 14.2, 2.7, CUT), dot(10.2, 21.4, 2.7, CUT)],
    # our own controller: a broad back, two grips, a cross and four dots
    "controllers": [area("M7.2 5H16.8C19.8 5 21.2 7.4 21.7 10.6L22.5 16.8C23 20.4 20.2 21.6 18.4 19.6L15.6 16.4H8.4L5.6 19.6C3.8 21.6 1 20.4 1.5 16.8"
                         "L2.3 10.6C2.8 7.4 4.2 5 7.2 5Z", ADD, 0.6),
                    box(6.8, 8.1, 1.9, 5.8, 0.6, CUT), box(4.85, 10.05, 5.8, 1.9, 0.6, CUT),
                    dot(16.4, 8.9, 1.15, CUT), dot(16.4, 13.1, 1.15, CUT), dot(14.3, 11, 1.15, CUT), dot(18.5, 11, 1.15, CUT)],
    # a wheel of eight teeth
    "settings": [gear(), dot(12, 12, 3.5, CUT)],
    # the ring that is open at the top, and the stroke in the gap
    "power": [line(f"M{n(at(-52, 8.4, 12, 12.8)[0])} {n(at(-52, 8.4, 12, 12.8)[1])}A8.4 8.4 0 1 1 {n(at(232, 8.4, 12, 12.8)[0])} "
                   f"{n(at(232, 8.4, 12, 12.8)[1])}", 3.4), line("M12 2.8V11.4", 3.4)],
    # ---- the programs and the other doors
    # a set with two feelers
    "video": [line("M8 2.8L12 6.6L16 2.8", 1.9), box(2.4, 6, 19.2, 15, 4.2), area("M10 10.4L15.4 13.5L10 16.6Z", CUT, 1.8)],
    # a globe
    "web": [dot(12, 12, 9.8), f'<ellipse cx="12" cy="12" rx="4.3" ry="10.4" fill="none" stroke="{CUT}" stroke-width="1.6"/>',
            line("M2 8.6H22", 1.6, CUT), line("M2 15.4H22", 1.6, CUT)],
    # two notes under one beam
    "music": [area("M8.6 5.6L19.8 3V7L8.6 9.6Z", ADD, 1.2), box(8, 6, 2.6, 12.4, 0.4), box(17.8, 4, 2.6, 12.4, 0.4),
              dot(7.2, 18, 3.5), dot(17, 16, 3.5)],
    # a dial with its hand
    "speed": [area("M4.6 19.4A10.2 10.2 0 1 1 19.4 19.4Z", ADD, 1.4), line("M12 13L16.4 8.4", 2.2, CUT), dot(12, 13, 2.3, CUT),
              dot(6.4, 12.4, 1.1, CUT), dot(8.2, 8.2, 1.1, CUT), dot(12.2, 6.6, 1.1, CUT)],
    # three sparks
    "shaders": [star(9.6, 12.4, 8.2), star(18.2, 5.6, 4), star(17.8, 18.4, 3.4)],
    # a small disk with its shutter and its label
    "saves": [area("M5 3H16.6L21 7.4V19Q21 21 19 21H5Q3 21 3 19V5Q3 3 5 3Z", ADD, 0.8), box(7.4, 3.8, 8, 4.8, 1, CUT), box(12.2, 4.6, 1.9, 3.2, 0.5),
              box(6.4, 12.4, 11.2, 9, 1.6, CUT), line("M9.2 15.4H14.8", 1.4), line("M9.2 18.2H14.8", 1.4)],
    # every game: nine small tiles
    "library": [box(2.8 + 6.5 * x, 2.8 + 6.5 * y, 5.4, 5.4, 1.7) for y in range(3) for x in range(3)],
    # a painter's board
    "themes": [area("M12 2.4C6.6 2.4 2.4 6.6 2.4 12S6.6 21.6 12 21.6C13.8 21.6 14.6 20.6 14.6 19.4C14.6 18.2 13.6 17.8 13.6 16.6"
                    "C13.6 15.5 14.5 14.8 15.6 14.8H18C20.2 14.8 21.6 13.2 21.6 11C21.6 6.2 17.3 2.4 12 2.4Z"),
               dot(7, 11.6, 1.7, CUT), dot(9.6, 7.2, 1.7, CUT), dot(14.8, 7, 1.7, CUT), dot(7.9, 16.4, 1.7, CUT)],
    # who plays
    "profile": [dot(12, 7.6, 5), area("M3.8 20.8C3.8 16.4 7.4 14 12 14S20.2 16.4 20.2 20.8Z", ADD, 1.2)],
    # two pages, one over the other: the guide over a game
    "guide": [box(2.6, 2.6, 18.8, 18.8, 4.6), box(12.4, 5.2, 6.4, 13.6, 1.6, CUT), line("M5.8 8.4H9.4", 1.7, CUT), line("M5.8 12H9.4", 1.7, CUT),
              line("M5.8 15.6H9.4", 1.7, CUT)],
    # a game that waits
    "pause": [dot(12, 12, 9.8), box(8, 7.6, 2.8, 8.8, 1.2, CUT), box(13.2, 7.6, 2.8, 8.8, 1.2, CUT)],
    # a folder
    "files": [area("M4.6 4H9.4L11.8 6.6H19.4Q21.4 6.6 21.4 8.6V18.2Q21.4 20.2 19.4 20.2H4.6Q2.6 20.2 2.6 18.2V6Q2.6 4 4.6 4Z", ADD, 0.6),
              line("M2.6 9.8H21.4", 1.5, CUT)],
    # three sliders
    "sliders": [line("M3.4 6H20.6", 2.2), line("M3.4 12H20.6", 2.2), line("M3.4 18H20.6", 2.2),
                dot(15, 6, 3.1), dot(8.4, 12, 3.1), dot(13, 18, 3.1), dot(15, 6, 1.1, CUT), dot(8.4, 12, 1.1, CUT), dot(13, 18, 1.1, CUT)],
    # an eye that is crossed out
    "hidden": [area("M1.8 12C4 7.6 7.6 5.2 12 5.2S20 7.6 22.2 12C20 16.4 16.4 18.8 12 18.8S4 16.4 1.8 12Z", ADD, 0.8), dot(12, 12, 4, CUT),
               dot(12, 12, 1.9), line("M4.4 21.4L21.4 4.4", 2.2, CUT), line("M3.2 20.2L20.2 3.2", 2.2)],
}


def bow(r, ink):
    """a piece of a ring over the dot of the signal"""
    (a, b), (c, d) = at(225, r, 12, 19.1), at(315, r, 12, 19.1)
    return line(f"M{n(a)} {n(b)}A{n(r)} {n(r)} 0 0 1 {n(c)} {n(d)}", 2.5, ink)


def signal(bars, dot_=ADD):
    return [dot(12, 18.7, 1.9, dot_), *(bow(r, ADD if i < bars else PALE) for i, r in enumerate((6, 10.4, 14.8)))]


# the network beside the clock: how strong the signal is, a plug with its cable, and nothing at all
NET = {
    **{str(i): signal(i) for i in range(4)},
    "cable": [box(4.6, 2.6, 14.8, 11.8, 2.8), box(8, 13, 8, 4.6, 1.5), line("M12 17V21.4", 2.5),
              line("M8.6 5.6V8.6", 1.5, CUT), line("M12 5.6V8.6", 1.5, CUT), line("M15.4 5.6V8.6", 1.5, CUT)],
    "none": [*signal(0, PALE), line("M6.6 4.4L20.6 18.4", 3.4, CUT), line("M4.8 5.4L18.8 19.4", 2.5)],
}
ALL = {**{f"door-{k}": v for k, v in SIGNS.items()}, **{f"net-{k}": v for k, v in NET.items()}}


def svg(name, parts):
    return (f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" width="24" height="24">\n'
            f'<!-- {name}: drawn for Iris by scripts/make-iris-icons.py, GPL-3.0-only -->\n'
            f'<mask id="m" maskUnits="userSpaceOnUse" x="0" y="0" width="24" height="24">{"".join(parts)}</mask>\n'
            f'<rect width="24" height="24" fill="#fff" mask="url(#m)"/>\n</svg>\n')


def main():
    old = []
    for name, parts in ALL.items():
        f, t = OUT / f"{name}.svg", svg(name, parts)
        if "--check" in sys.argv:
            if not f.exists() or f.read_text() != t:
                old.append(f.name)
        else:
            f.write_text(t)
    stray = sorted(f.name for kind in ("door", "net") for f in OUT.glob(f"{kind}-*.svg") if f.stem not in ALL)
    if old or stray:
        sys.exit(f"not up to date: {' '.join(old + stray)}")
    print(f"{len(ALL)} signs")


if __name__ == "__main__":
    main()

#!/usr/bin/env python3
"""Draw the signs of the ways to start a game (nxe/nxe/icons/, `Choice.icon` of the question "How do you want to start it?" and of the menu "Start with"):
solid pictograms as the others there, all on a 24 x 24 sheet and all from the numbers in this file. Nothing is read, downloaded or traced.

Every sign is what is added (white in a mask) less what is cut (black), so one plain fill carries it and the theme colours it.
    make-way-icons.py [--check]
SPDX-License-Identifier: GPL-3.0-only"""
import sys
from pathlib import Path

OUT = Path(__file__).resolve().parent.parent.parent / "nxe/nxe/icons"
ADD, CUT = "#fff", "#000"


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


def person(x, y, k, ink=ADD, wider=0.0):
    """a head over two shoulders; `y` is the middle of the head, `wider` what is added all round"""
    return (dot(x, y, 3.3 * k + wider, ink)
            + area(f"M{n(x - 5.6 * k)} {n(y + 11.6 * k)}C{n(x - 5.6 * k)} {n(y + 7.4 * k)} {n(x - 3.6 * k)} {n(y + 5.2 * k)} {n(x)} {n(y + 5.2 * k)}"
                   f"S{n(x + 5.6 * k)} {n(y + 7.4 * k)} {n(x + 5.6 * k)} {n(y + 11.6 * k)}Z", ink, 0.8 * k + 2 * wider))


SIGNS = {
    # a controller: a broad back, two grips, a cross and four dots
    "gamepad": [area("M7.2 5.4H16.8C19.8 5.4 21.2 7.6 21.7 10.6L22.4 16.4C22.9 19.8 20.2 21 18.4 19.1L15.6 16.1H8.4L5.6 19.1C3.8 21 1.1 19.800 1.6 16.400"
                     "L2.3 10.6C2.8 7.6 4.200 5.4 7.2 5.4Z", ADD, 0.6),
                box(6.8, 8.1, 1.9, 5.8, 0.6, CUT), box(4.85, 10.05, 5.8, 1.9, 0.6, CUT),
                dot(16.4, 8.9, 1.15, CUT), dot(16.4, 13.1, 1.15, CUT), dot(14.3, 11, 1.15, CUT), dot(18.5, 11, 1.15, CUT)],
    # a headset from the front: the strap over it, room for the nose under it, a light edge round its glass
    "vr": [line("M6.6 8.4C7.2 5.6 9.2 4.2 12 4.2S16.8 5.600 17.4 8.400", 2.2),
           area("M5.4 7.6H18.600C20.6 7.6 21.8 8.800 21.8 10.8V15.8C21.8 17.8 20.6 19 18.6 19H16.6C15.4 19 14.6 18.6 14 17.6L13.2 16.4"
                "C12.7 15.600 11.3 15.6 10.8 16.4L10 17.6C9.4 18.600 8.6 19 7.4 19H5.4C3.4 19 2.2 17.8 2.2 15.8V10.8C2.2 8.8 3.4 7.6 5.4 7.6Z", ADD, 0.6),
           line("M5.4 10.7H18.6", 1.5, CUT)],
    # a shield with a check: nothing extra is loaded
    "shield": [area("M12 2.6C14.5 4.4 17.1 5.2 20 5.3V11C20 16 17.1 19.500 12 21.4C6.9 19.5 4 16 4 11V5.3C6.9 5.2 9.500 4.4 12 2.6Z", ADD, 0.8),
               line("M8.3 11.9L11 14.6L15.9 9.200", 2, CUT)],
    # one in front of another
    "users": [person(16.4, 7.4, 0.94), person(8.4, 8, 1.0, CUT, 1.2), person(8.4, 8, 1.0)],
    # three sliders
    "sliders": [line("M3.4 6H20.6", 2.2), line("M3.4 12H20.6", 2.2), line("M3.4 18H20.6", 2.2),
                dot(15, 6, 3.1), dot(8.4, 12, 3.1), dot(13, 18, 3.1), dot(15, 6, 1.1, CUT), dot(8.4, 12, 1.1, CUT), dot(13, 18, 1.1, CUT)],
    # a globe
    "globe": [dot(12, 12, 9.6), f'<ellipse cx="12" cy="12" rx="4.2" ry="10.2" fill="none" stroke="{CUT}" stroke-width="1.6"/>',
              line("M2 8.7H22", 1.6, CUT), line("M2 15.3H22", 1.6, CUT)],
    # a dial with its hand
    "speed": [area("M4.8 19.2A10 10 0 1 1 19.200 19.2Z", ADD, 1.4), line("M12 13.2L16.3 8.6", 2.2, CUT), dot(12, 13.2, 2.3, CUT),
              dot(6.6, 12.6, 1.1, CUT), dot(8.4, 8.500, 1.1, CUT), dot(12.3, 7, 1.1, CUT)],
    # an open book
    "book": [area("M10.700 6.6C9 5.2 6.400 4.6 3 4.8V17.8C6.4 17.600 9 18.1 10.7 19.400Z", ADD, 1.2),
             area("M13.3 6.6C15 5.2 17.6 4.6 21 4.8V17.8C17.6 17.600 15 18.1 13.3 19.400Z", ADD, 1.2)],
    # a question
    "question": [dot(12, 12, 9.8), line("M9 9.700A3 3 0 1 1 12.1 12.6V14", 2.1, CUT), dot(12.1, 17.2, 1.35, CUT)],
}


def svg(name, parts):
    return (f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" width="240" height="240">'
            f'<!-- {name}: drawn by scripts/nxe/make-way-icons.py, GPL-3.0-only -->'
            f'<mask id="m" maskUnits="userSpaceOnUse" x="0" y="0" width="24" height="24">{"".join(parts)}</mask>'
            f'<rect width="24" height="24" fill="#fff" mask="url(#m)"/></svg>\n')


def main():
    old = []
    for name, parts in SIGNS.items():
        f, t = OUT / f"{name}.svg", svg(name, parts)
        if "--check" not in sys.argv:
            f.write_text(t)
        elif not f.exists() or f.read_text() != t:
            old.append(f.name)
    if old:
        sys.exit(f"not up to date: {' '.join(old)}")
    print(f"{len(SIGNS)} signs")


if __name__ == "__main__":
    main()

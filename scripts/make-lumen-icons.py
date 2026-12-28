#!/usr/bin/env python3
"""Make the Lumen icons: one family of thin line signs, drawn here from numbers.

SPDX-License-Identifier: GPL-3.0-only

Writes themes/lumen/icons/<name>.svg. Nothing is read, downloaded or traced, and nothing is random
(the project seed 20261220 is not needed): the same script gives the same bytes.

The grid is 24 x 24. The stroke is 1.6 everywhere. Round signs are about 19 across, square ones 17.5,
wide ones 20. Colour is white, so a theme can colorize it.
"""

from math import cos, pi, sin
from pathlib import Path

OUT = Path(__file__).resolve().parent.parent / "themes/lumen/icons"
ICONS = {}


def n(v):
    """A number as short text."""
    s = f"{v:.2f}".rstrip("0").rstrip(".")
    return "0" if s == "-0" else s


# ---- the four elements ----

def P(d):
    return f'<path d="{d}"/>'


def F(d):
    """A filled shape (play, stop, pause, a star that is on)."""
    return f'<path d="{d}" fill="#fff"/>'


def L(x1, y1, x2, y2):
    return f'<line x1="{n(x1)}" y1="{n(y1)}" x2="{n(x2)}" y2="{n(y2)}"/>'


def C(cx, cy, r):
    return f'<circle cx="{n(cx)}" cy="{n(cy)}" r="{n(r)}"/>'


def D(cx, cy, r=1.1):
    """A small solid dot."""
    return f'<circle cx="{n(cx)}" cy="{n(cy)}" r="{n(r)}" fill="#fff" stroke="none"/>'


def R(x, y, w, h, rx=2.0):
    return f'<rect x="{n(x)}" y="{n(y)}" width="{n(w)}" height="{n(h)}" rx="{n(rx)}"/>'


# ---- helpers ----

def at(cx, cy, r, deg):
    """A point on a circle; 0 is to the right, 90 is down."""
    a = deg * pi / 180
    return cx + r * cos(a), cy + r * sin(a)


def pt(p):
    return f"{n(p[0])} {n(p[1])}"


def arc(cx, cy, r, a0, a1):
    """An arc from a0 to a1 degrees, clockwise on screen."""
    big = 1 if (a1 - a0) % 360 > 180 else 0
    return P(f"M{pt(at(cx, cy, r, a0))}A{n(r)} {n(r)} 0 {big} 1 {pt(at(cx, cy, r, a1))}")


def poly(points, close=False):
    return "M" + "L".join(pt(p) for p in points) + ("Z" if close else "")


def line(*points):
    return P(poly(points))


def star_d(cx, cy, r, inner=0.46):
    pts = [at(cx, cy, r if i % 2 == 0 else r * inner, -90 + i * 36) for i in range(10)]
    return poly(pts, True)


def spark(cx, cy, r):
    """A four point star with soft sides."""
    return P(f"M{n(cx)} {n(cy - r)}Q{n(cx)} {n(cy)} {n(cx + r)} {n(cy)}Q{n(cx)} {n(cy)} {n(cx)} {n(cy + r)}"
             f"Q{n(cx)} {n(cy)} {n(cx - r)} {n(cy)}Q{n(cx)} {n(cy)} {n(cx)} {n(cy - r)}Z")


def icon(names, *parts):
    for name in names.split():
        assert name not in ICONS, name
        ICONS[name] = "".join(parts)


# ---- small marks ----

def plus(cx, cy, r):
    return L(cx - r, cy, cx + r, cy) + L(cx, cy - r, cx, cy + r)


def cross(cx, cy, r):
    return L(cx - r, cy - r, cx + r, cy + r) + L(cx + r, cy - r, cx - r, cy + r)


def tick(cx, cy, r):
    return line((cx - r, cy), (cx - r * 0.3, cy + r * 0.7), (cx + r, cy - r * 0.65))


SLASH = L(4.4, 4.4, 19.6, 19.6)
RING = C(12, 12, 8.7)
BOX = R(4, 4, 16, 16, 3)
PLAY_D = "M7.3 5.6L17.7 12L7.3 18.4Z"

# ---- arrows ----

icon("chevron-left", line((14.6, 5.5), (8.6, 12), (14.6, 18.5)))
icon("chevron-right", line((9.4, 5.5), (15.4, 12), (9.4, 18.5)))
icon("chevron-up", line((5.5, 14.6), (12, 8.6), (18.5, 14.6)))
icon("chevron-down", line((5.5, 9.4), (12, 15.4), (18.5, 9.4)))
icon("left", L(4.5, 12, 19.5, 12), line((10.5, 6), (4.5, 12), (10.5, 18)))
icon("right", L(4.5, 12, 19.5, 12), line((13.5, 6), (19.5, 12), (13.5, 18)))
icon("up", L(12, 4.5, 12, 19.5), line((6, 10.5), (12, 4.5), (18, 10.5)))
icon("down", L(12, 4.5, 12, 19.5), line((6, 13.5), (12, 19.5), (18, 13.5)))
icon("back", RING, L(8, 12, 16.2, 12), line((11.4, 8.4), (7.8, 12), (11.4, 15.6)))
icon("forward", RING, L(7.8, 12, 16, 12), line((12.6, 8.4), (16.2, 12), (12.6, 15.6)))
icon("swap", L(4.5, 8.5, 19, 8.5), line((15.3, 4.8), (19, 8.5), (15.3, 12.2)),
     L(5, 15.5, 19.5, 15.5), line((8.7, 11.8), (5, 15.5), (8.7, 19.2)))
icon("child", P("M5.5 5V11.5A3 3 0 0 0 8.5 14.5H18.5"), line((14.5, 10.5), (18.5, 14.5), (14.5, 18.5)))

# ---- marks ----

icon("plus", plus(12, 12, 7.5))
icon("minus", L(4.5, 12, 19.5, 12))
icon("close", cross(12, 12, 6.2))
icon("check", line((4.5, 12.5), (9.5, 17.5), (19.5, 6.8)))
icon("add new", RING, plus(12, 12, 4.2))
icon("remove", RING, L(7.8, 12, 16.2, 12))
icon("ok", RING, tick(12, 12, 4.2))
icon("error", RING, cross(12, 12, 3.3))
icon("info", RING, L(12, 11.2, 12, 16.2), D(12, 7.9))
icon("question", RING,
     P("M9.3 9.6A2.75 2.75 0 1 1 12 12.6V13.6"), D(12, 16.6))
icon("warning warn", P("M10.3 4.9a2 2 0 0 1 3.4 0l7.2 12.3a2 2 0 0 1-1.7 3H4.8a2 2 0 0 1-1.7-3z"),
     L(12, 9.6, 12, 13.4), D(12, 16.8))
icon("dots more", D(5, 12, 1.9), D(12, 12, 1.9), D(19, 12, 1.9))
icon("dots-vertical", D(12, 5, 1.9), D(12, 12, 1.9), D(12, 19, 1.9))
icon("options", RING, D(7.6, 12, 1.3), D(12, 12, 1.3), D(16.4, 12, 1.3))
icon("dirty", D(12, 12, 5))
# to end a game or an app: an outline like its neighbours in the control bar, not the filled square of a player
icon("quit", R(4.2, 4.2, 15.6, 15.6, 3.6), cross(12, 12, 3))

# ---- player ----

icon("play", F(PLAY_D))
icon("pause", F("M7 5.5h2.6v13H7zM14.4 5.5H17v13h-2.6z"))
icon("stop", F("M7.6 6.2h8.8a1.4 1.4 0 0 1 1.4 1.4v8.8a1.4 1.4 0 0 1-1.4 1.4H7.6a1.4 1.4 0 0 1-1.4-1.4V7.6"
              "a1.4 1.4 0 0 1 1.4-1.4z"))
icon("next", F("M5.5 6L14.5 12L5.5 18Z"), L(18.5, 6, 18.5, 18))
icon("previous", F("M18.5 6L9.5 12L18.5 18Z"), L(5.5, 6, 5.5, 18))
icon("play-circle", RING, F("M10.2 8.6L15.6 12L10.2 15.4Z"))
icon("play-last", arc(12, 12, 8.7, -150, 150), line((3, 4.6), (4.47, 7.65), (7.8, 7.1)),
     F("M10.2 8.6L15.6 12L10.2 15.4Z"))
icon("shuffle", P("M3.5 7H7c4.5 0 5.5 10 10 10h3.2"), P("M3.5 17H7c1.6 0 2.8-1.200 3.8-2.8"),
     P("M13.4 9.6C14.4 8 15.5 7 17 7h3.2"),
     line((17.6, 4.4), (20.2, 7), (17.6, 9.6)), line((17.6, 14.4), (20.2, 17), (17.6, 19.6)))
icon("repeat", P("M4.5 12V10a3 3 0 0 1 3-3h11"), line((15.6, 4), (18.6, 7), (15.6, 10)),
     P("M19.5 12v2a3 3 0 0 1-3 3h-11"), line((8.4, 14), (5.4, 17), (8.4, 20)))

# ---- turning arrows ----

icon("restart", arc(12, 12, 8.4, 25, 335), line((21, 5), (19.61, 8.45), (16, 7.6)))
icon("refresh busy working", arc(12, 12, 8.2, 190, 325), line((19.2, 3.6), (18.8, 7.4), (15, 7)),
     arc(12, 12, 8.2, 10, 145), line((4.8, 20.4), (5.2, 16.6), (9, 17)))
icon("undo", P("M5 9h9a5 5 0 0 1 0 10H9"), line((9, 5), (5, 9), (9, 13)))
icon("rotate", R(5, 11.5, 14, 9, 2), arc(12, 12, 8.4, 212, 322), line((19.6, 3), (18.62, 6.83), (14.9, 6.2)))
icon("history recent", arc(12, 12, 8.4, -155, 155), line((3, 5), (4.39, 8.45), (8, 7.6)),
     line((12, 7.6), (12, 12), (15.2, 13.8)))

# ---- time ----

icon("clock", RING, line((12, 7), (12, 12), (15.6, 14)))
icon("timer", C(12, 13.2, 7.6), L(9.6, 2.8, 14.4, 2.8), L(12, 2.8, 12, 5.6), L(12, 13.2, 15, 10.2),
     L(17.8, 6.2, 19.2, 7.6))
icon("calendar", R(4, 5, 16, 15, 3), L(4, 10, 20, 10), L(8.5, 3, 8.5, 6.6), L(15.5, 3, 15.5, 6.6),
     D(8.5, 14), D(12, 14), D(15.5, 14))

# ---- people ----

HEAD_BODY = C(12, 8, 4) + P("M4.8 20.2c0-4 3.2-6.2 7.2-6.2s7.2 2.2 7.2 6.2")
icon("user", HEAD_BODY)
icon("users", C(9, 8.4, 3.6), P("M2.8 19.6c0-3.6 2.7-5.6 6.2-5.6s6.2 2 6.2 5.6"),
     P("M15.4 4.9a3.6 3.6 0 0 1 0 7"), P("M17.6 14.4c2.2.7 3.6 2.5 3.6 5.2"))
icon("user-plus", C(9.4, 8.2, 3.8), P("M3 19.8c0-3.8 2.8-5.9 6.4-5.9s6.4 2.1 6.4 5.9"), plus(18.2, 9.4, 3))
icon("user-x", C(9.4, 8.2, 3.8), P("M3 19.8c0-3.8 2.8-5.9 6.4-5.9s6.4 2.1 6.4 5.9"), cross(18.2, 9.4, 2.4))
icon("profile", RING, C(12, 9.8, 3), P("M6.4 18.4c1-2.6 3.1-3.8 5.6-3.8s4.6 1.2 5.6 3.8"))
icon("avatar figure tip-figure", C(12, 5.4, 2.6), line((5.5, 10.6), (12, 11.4), (18.5, 10.6)),
     L(12, 11.4, 12, 15), line((8, 21), (12, 15), (16, 21)))
icon("figure-face", RING, D(9, 10), D(15, 10), P("M8.4 14.4c.9 1.5 2.100 2.2 3.6 2.2s2.7-.7 3.6-2.2"))
icon("figure-random", BOX, D(8.4, 8.4, 1.4), D(15.6, 8.4, 1.4), D(12, 12, 1.4), D(8.4, 15.6, 1.4),
     D(15.6, 15.6, 1.4))
icon("accessibility", RING, D(12, 7.4, 1.4), L(7.4, 10.2, 16.6, 10.2), L(12, 10.2, 12, 13.2),
     line((9.4, 17.6), (12, 13.2), (14.6, 17.6)))

icon("figure-hair", R(3.5, 6, 17, 5, 1.8), *[L(x, 11, x, 17.5) for x in (5.6, 8.8, 12, 15.2, 18.4)])
icon("figure-clothes", P("M8.500 4L3.500 7.500l2 4l2.500-1V20h8v-9.500l2.500 1l2-4L15.500 4c-.5 1.600-1.900 2.500-3.500 2.500"
                         "S9 5.600 8.500 4z"))
icon("figure-shoes", P("M3.500 6.500H9c.5 3 2 4.500 4.500 5l4.500 1c1.700.4 2.500 1.600 2.500 3.200v2.3h-17z"), L(3.5, 15, 20.5, 15))
icon("figure-glasses", C(7, 14, 3.6), C(17, 14, 3.6), P("M10.600 13.500q1.400-1.200 2.800 0"), L(3.4, 13.5, 5.2, 7),
     L(20.6, 13.5, 18.8, 7))

# ---- pads and input ----

def small_pad(y):
    """A small pad body with its top at y."""
    return P(f"M9 {n(y)}h6c2 0 3 2.2 3 4.8c0 1.5-.6 2.5-1.6 2.5c-1.2 0-1.4-1.5-2.8-1.5h-3.2"
             "c-1.4 0-1.6 1.5-2.8 1.5c-1 0-1.6-1-1.6-2.5c0-2.6 1-4.8 3-4.8z")


LOW_PAD = ("M7.4 10h9.2c3 0 4.6 3.400 4.6 7c0 2-.9 3.500-2.400 3.500c-1.800 0-2.200-2.300-4.300-2.300h-5"
           "c-2.100 0-2.500 2.300-4.300 2.300c-1.500 0-2.400-1.500-2.400-3.500c0-3.600 1.600-7 4.600-7z")
PAD_D = ("M7.4 6.5h9.2c3 0 4.6 3.400 4.6 7.5c0 2.3-.9 3.8-2.4 3.8c-1.8 0-2.2-2.3-4.3-2.3h-5"
         "c-2.1 0-2.5 2.3-4.3 2.3c-1.5 0-2.4-1.5-2.4-3.8c0-4.1 1.6-7.5 4.6-7.5z")
icon("gamepad pad runner runner-gamepad game", P(PAD_D), plus(8.2, 11.4, 2), D(14.6, 12.3, 1.3), D(16.9, 10, 1.3))
icon("gamepad-off", P(PAD_D), D(14.6, 12.3, 1.3), D(16.9, 10, 1.3), L(4.4, 3.6, 19.6, 20.4))
icon("dpad", P("M9.2 4.4a1.4 1.4 0 0 1 1.4-1.4h2.8a1.4 1.4 0 0 1 1.4 1.4v4.8h4.8a1.4 1.4 0 0 1 1.4 1.4v2.8"
              "a1.4 1.4 0 0 1-1.4 1.4h-4.8v4.8a1.4 1.4 0 0 1-1.4 1.4h-2.8a1.4 1.4 0 0 1-1.4-1.4v-4.8H4.4"
              "A1.4 1.4 0 0 1 3 13.4v-2.8a1.4 1.4 0 0 1 1.4-1.4h4.8z"))
icon("stick-left", line((3.6, 8), (3.6, 16), (7.6, 16)), R(11.5, 4.5, 9, 3.8, 1.9), L(16, 8.3, 16, 15.6),
     P("M11 20a5 4.400 0 0 1 10 0z"))
icon("stick-right", R(3.5, 4.5, 9, 3.8, 1.9), L(8, 8.3, 8, 15.6), P("M3 20a5 4.400 0 0 1 10 0z"),
     P("M16.400 16V8h2a2.200 2.200 0 0 1 0 4.400h-2M18.400 12.400L21 16"))
icon("shoulder", P(LOW_PAD), F("M6.400 4.600h4a1.200 1.200 0 0 1 0 2.400h-4a1.200 1.200 0 0 1 0-2.400z"))
icon("trigger", P(LOW_PAD), F("M6.200 7V5.400a2.500 2.600 0 0 1 5 0V7z"))
icon("rumble", small_pad(8.4), L(2.8, 9, 2.8, 15), L(21.2, 9, 21.2, 15))
icon("gyro motion", small_pad(12.3), arc(12, 14.9, 9.8, 232, 308), line((5.6, 4.3), (6, 7.2), (8.9, 7.1)),
     line((18.4, 4.3), (18, 7.2), (15.1, 7.1)))
icon("cursor runner-pointer source-pointer pointer", P("M6 3.800L19 11.600L12.900 13L9.700 19z"))
icon("touch", P("M9.500 13V5.5a1.7 1.7 0 0 1 3.4 0V11l4 .9a2.5 2.5 0 0 1 1.9 2.8l-.8 4.5a2.2 2.2 0 0 1-2.2 1.8"
               "h-4a2.5 2.5 0 0 1-2-1L5.400 14.800a1.6 1.6 0 0 1 2.4-2z"))
icon("keyboard tip-keys", R(2.8, 6, 18.4, 12, 2.5), D(6.6, 9.8), D(10.2, 9.8), D(13.8, 9.8), D(17.4, 9.8),
     L(8, 14.4, 16, 14.4))

# ---- sound and picture ----

def speaker(dx=0.0):
    return P(f"M{n(3.5 + dx)} 9.5a1 1 0 0 1 1-1H{n(7 + dx)}l4.5-3.8v14.6L{n(7 + dx)} 15.5H{n(4.5 + dx)}a1 1 0 0 1-1-1z")


icon("sound", speaker(), arc(11.5, 12, 4.2, -48, 48), arc(11.5, 12, 8.4, -48, 48))
icon("sound-low", speaker(2.4), arc(13.9, 12, 4.2, -48, 48))
icon("sound-mute", speaker(), cross(17.8, 12, 2.7))
MIC = R(9, 3, 6, 11, 3) + P("M5.5 11.500a6.500 6.500 0 0 0 13 0") + L(12, 18, 12, 21) + L(8.5, 21, 15.5, 21)
icon("mic", MIC)
icon("mic-off", MIC, SLASH)
icon("headset", P("M4 15v-3a8 8 0 0 1 16 0v3"), R(4, 13, 3.6, 6.5, 1.6), R(16.4, 13, 3.6, 6.5, 1.6),
     P("M18.200 19.500c0 1.2-1.400 1.700-3.400 1.700H13"))
NOTES = C(6.8, 17.4, 2.8) + C(17.2, 15.4, 2.8) + P("M9.600 17.400V6.200L20 4v11.400")
icon("music", NOTES)
icon("game-music", BOX, C(10, 15, 2.2), P("M12.200 15V7.500c.4 2 3.400 2 3.400 4.500"))
icon("brightness", C(12, 12, 3.8), *[L(*at(12, 12, 7.2, a), *at(12, 12, 9, a)) for a in range(0, 360, 45)])
icon("light", P("M9 15.600c-2-1.300-3.2-3.200-3.2-5.600a6.200 6.200 0 0 1 12.400 0c0 2.400-1.200 4.300-3.2 5.600V17H9z"),
     L(9.4, 20.6, 14.6, 20.6))
CAMERA = P("M3 9a2.500 2.500 0 0 1 2.5-2.500H7.500L9 4.500h6l1.500 2h2A2.500 2.500 0 0 1 21 9v8a2.500 2.500 0 0 1-2.5 2.500h-13"
           "A2.500 2.500 0 0 1 3 17z")
icon("camera", CAMERA, C(12, 12.9, 3.4))
icon("video", R(2.8, 6, 12.6, 12, 2.5), P("M15.400 10.500L21.200 7.500v9l-5.800-3z"))
icon("record", RING, D(12, 12, 3.8))
icon("clip", BOX, F("M10 8.800L15.200 12L10 15.200Z"))
icon("trailer", R(3.5, 10, 17, 10, 2), P("M3.500 10L3.200 7.200L19 3.600l.8 3.200z"),
     L(8, 6.2, 10.2, 8.4), L(13, 5.1, 15.2, 7.3))
icon("film", BOX, L(8, 4, 8, 20), L(16, 4, 16, 20), L(4, 12, 20, 12), L(4, 8, 8, 8), L(4, 16, 8, 16),
     L(16, 8, 20, 8), L(16, 16, 20, 16))
icon("tv", R(2.8, 4.4, 18.4, 12, 2.5), L(8, 19.8, 16, 19.8), F("M10.4 8L14.8 10.4L10.4 12.8Z"))
MOUNTAIN = C(8.8, 9, 1.6) + P("M5 18.500l5-5.5l3 3l2.500-2.500l4 4.500")
icon("image", BOX, MOUNTAIN)
icon("images captures", R(3, 7, 14, 13, 2.5), P("M7 3.800h11a3 3 0 0 1 3 3V17"), D(7.6, 11.4),
     P("M4.500 18.500l4-4.500l3 3l2-2l3.5 3.800"))
icon("screenshot", P("M3.5 8V6a2.500 2.500 0 0 1 2.5-2.500h2"), P("M16 3.500h2A2.500 2.500 0 0 1 20.500 6v2"),
     P("M20.500 16v2a2.500 2.500 0 0 1-2.5 2.500h-2"), P("M8 20.500H6A2.500 2.500 0 0 1 3.500 18v-2"), C(12, 12, 3.6))
icon("crop", P("M7 2.800V15a2 2 0 0 0 2 2h12.200"), P("M2.800 7H15a2 2 0 0 1 2 2v12.200"))
icon("media", R(3, 8, 18, 12, 2.5), L(6, 4.5, 18, 4.5), F("M10 11L15 14L10 17Z"))
icon("stream", D(12, 12, 1.8), arc(12, 12, 4.8, -50, 50), arc(12, 12, 4.8, 130, 230),
     arc(12, 12, 8.8, -50, 50), arc(12, 12, 8.8, 130, 230))

# ---- shapes of favour ----

HEART = "M12 19.800C6.500 16.200 3.2 12.800 3.2 9.200a4.600 4.600 0 0 1 8.800-1.900a4.600 4.600 0 0 1 8.800 1.9c0 3.600-3.3 7-8.8 10.600z"
icon("heart", P(HEART))
icon("star favourites", P(star_d(12, 12.6, 9.6)))
MEDAL = (C(12, 9, 6.2) + P(star_d(12, 9.2, 2.6)) + line((8.2, 14.2), (6.4, 21), (9.6, 19.6), (11.4, 21.2), (12, 16.8))
         + line((15.8, 14.2), (17.6, 21), (14.4, 19.6), (12.6, 21.2), (12, 16.8)))
icon("medal achievements", MEDAL)
icon("medal-star", F(star_d(12, 9.2, 2.8)), C(12, 9, 6.2),
     line((8.2, 14.2), (6.4, 21), (12, 18.4), (17.6, 21), (15.8, 14.2)))
icon("bell", P("M6 16.500V10.500a6 6 0 0 1 12 0v6l1.500 1.500h-15z"), L(12, 3, 12, 4.5),
     P("M10 20.600a2.200 1.400 0 0 0 4 0"))
icon("bookmark", P("M6.500 5.500a2 2 0 0 1 2-2h7a2 2 0 0 1 2 2v15L12 16.500l-5.500 4z"))
icon("flag", L(5.5, 3.5, 5.5, 20.8), P("M5.500 4.500c4.500-2.200 8 2.2 13.500 0v9c-5.500 2.200-9-2.200-13.5 0"))
icon("flag-check", L(4.5, 3.5, 4.5, 20.8), R(4.5, 4.5, 15.5, 10, 1.5),
     F("M9.700 4.500h5.100v5H9.700zM4.500 9.500h5.2v5H4.500zM14.800 9.500H20v5h-5.2z"))
icon("pin", P("M8.500 3.500h7l-1 6l3 3.200v1.800h-11v-1.800l3-3.2z"), L(12, 14.5, 12, 21.2))
TAG = "M3.500 5.500a2 2 0 0 1 2-2h6l9 9a2 2 0 0 1 0 2.800l-5.200 5.200a2 2 0 0 1-2.8 0l-9-9z"
icon("tag category store-generic", P(TAG), D(8, 8, 1.5))
icon("source-store store", P("M5.800 8h12.400l1.1 11a1.800 1.800 0 0 1-1.8 2H6.500a1.800 1.800 0 0 1-1.8-2z"),
     P("M8.5 10.500V7a3.500 3.500 0 0 1 7 0v3.500"))
icon("sparkles", spark(10, 13.4, 7.6), spark(17.8, 6.2, 3.4))

# ---- layout ----

QUAD = lambda r: R(4, 4, 6.4, 6.4, r) + R(13.6, 4, 6.4, 6.4, r) + R(4, 13.6, 6.4, 6.4, r) + R(13.6, 13.6, 6.4, 6.4, r)
icon("grid all-games", QUAD(1.8))
icon("grid-large", R(3, 5, 8, 14, 2), R(14.8, 5, 6.2, 5, 1.5), R(14.8, 14, 6.2, 5, 1.5))
icon("apps", QUAD(3.2))
icon("categories", P("M3.500 5.500a2 2 0 0 1 2-2h5l6.800 6.800a1.800 1.800 0 0 1 0 2.500l-4.800 4.800a1.800 1.800 0 0 1-2.500 0"
                  "L3.500 11.100z"), D(7.4, 7.4, 1.4), P("M15.600 4.800l4.6 4.700a3 3 0 0 1 0 4.200L14 20"))
icon("layout-grid", BOX, L(12, 4, 12, 20), L(4, 12, 20, 12))
icon("layout-list", BOX, L(4, 9.4, 20, 9.4), L(4, 14.7, 20, 14.7))
icon("list", L(9, 6, 20, 6), L(9, 12, 20, 12), L(9, 18, 20, 18), D(4.5, 6, 1.4), D(4.5, 12, 1.4),
     D(4.5, 18, 1.4))
icon("layers", P("M12 3.5l9 4.7l-9 4.7l-9-4.7z"), P("M3 12.4l9 4.7l9-4.7"), P("M3 16.3l9 4.7l9-4.7"))
icon("library", R(3.5, 4, 4.4, 16, 1.4), R(10.2, 4, 4.4, 16, 1.4), P("M16.4 5.6l2.7-.6l2.4 14.4l-2.7.5z"))
icon("collection", R(4, 9, 16, 11.5, 2.5), L(6.5, 6, 17.5, 6), L(9, 3, 15, 3))
icon("card", R(5, 3.5, 14, 17, 2.5), L(8.5, 14.5, 15.5, 14.5), L(8.5, 17.2, 12.5, 17.2),
     R(8.5, 6.8, 7, 4.6, 1))
icon("cards", R(3.5, 7.5, 11, 13, 2.2), P("M8.500 4.800l9.200-1.600a2 2 0 0 1 2.3 1.6l1.6 9.600a2 2 0 0 1-1.6 2.3l-2 .4"))
icon("filter", P("M4 4.500h16l-6 7.500v6l-4 2.500v-8.500z"))
icon("sort", L(4, 6.5, 13, 6.5), L(4, 12, 11, 12), L(4, 17.5, 9, 17.5), L(17.5, 5, 17.5, 19),
     line((14.6, 16.1), (17.5, 19), (20.4, 16.1)))
icon("sliders", L(3.5, 6.5, 12.2, 6.5), L(18.2, 6.5, 20.5, 6.5), C(15.2, 6.5, 2.4),
     L(3.5, 17.5, 5.8, 17.5), L(11.8, 17.5, 20.5, 17.5), C(8.8, 17.5, 2.4))
icon("hidden eye-off", P("M4 12c2-3.600 4.800-5.600 8-5.600s6 2 8 5.600c-2 3.600-4.8 5.600-8 5.600s-6-2-8-5.600z"),
     L(4.8, 19.6, 19.2, 4.4))
icon("eye", P("M2.800 12c2.2-4.2 5.4-6.3 9.2-6.300s7 2.1 9.2 6.300c-2.2 4.2-5.4 6.300-9.2 6.300s-7-2.1-9.2-6.300z"), C(12, 12, 3))

# ---- windows ----

icon("maximize", line((14, 4), (20, 4), (20, 10)), line((10, 20), (4, 20), (4, 14)), L(20, 4, 14, 10),
     L(4, 20, 10, 14))
icon("minimize", line((14, 4), (14, 10), (20, 10)), line((10, 20), (10, 14), (4, 14)), L(14, 10, 20, 4),
     L(10, 14, 4, 20))
icon("scale", BOX, line((13, 8), (16, 8), (16, 11)), line((11, 16), (8, 16), (8, 13)), L(16, 8, 8, 16))
icon("pip", R(2.8, 5, 18.4, 14, 2.5), R(11.6, 11.4, 6.4, 4.6, 1))
icon("overlay", R(3, 3.8, 14, 11, 2.5), P("M20.500 10v7.500a3 3 0 0 1-3 3H8"))
icon("switcher", R(3, 8.5, 12.5, 11.5, 2.5), P("M8.5 8.500V6a2 2 0 0 1 2-2H19a2 2 0 0 1 2 2v7.500a2 2 0 0 1-2 2h-3.500"))
icon("runner-window", R(3, 4.5, 18, 15, 2.5), L(3, 9.4, 21, 9.4), D(6.4, 7), D(9.6, 7))
icon("game-page", BOX, F("M7.5 7.500h9v4.500h-9z"), L(7.5, 15, 16.5, 15), L(7.5, 17.4, 12, 17.4))
icon("external", P("M11 6.500H6.500a3 3 0 0 0-3 3v8a3 3 0 0 0 3 3h8a3 3 0 0 0 3-3V13"),
     line((14.5, 3.5), (20.5, 3.5), (20.5, 9.5)), L(20.5, 3.5, 11, 13))
icon("link", P("M10 14a4 4 0 0 0 6 .400l3-3a4 4 0 0 0-5.700-5.700L12 7"),
     P("M14 10a4 4 0 0 0-6-.4l-3 3a4 4 0 0 0 5.700 5.700L12 17"))
icon("log-out exit", P("M10 3.800H6.500a2.500 2.500 0 0 0-2.500 2.500v11.400a2.500 2.500 0 0 0 2.5 2.500H10"), L(9.5, 12, 20.5, 12),
     line((16.5, 8), (20.5, 12), (16.5, 16)))

# ---- files ----

FOLDER = "M3 7a2.500 2.500 0 0 1 2.5-2.500H9l2.2 2.500h7.300A2.500 2.500 0 0 1 21 9.500V17a2.500 2.500 0 0 1-2.5 2.500h-13A2.500 2.500 0 0 1 3 17z"
icon("folder group tip-files", P(FOLDER))
icon("folder-plus", P(FOLDER), plus(12, 13.2, 3))
icon("folder-minus", P(FOLDER), L(9, 13.2, 15, 13.2))
icon("folder-open open", P("M3 17V7a2.500 2.500 0 0 1 2.5-2.500H9l2.2 2.500h6.300A2.500 2.500 0 0 1 20 9.500V10"),
     P("M3 18l2.700-6.800a2 2 0 0 1 1.9-1.200h12.200a1.500 1.500 0 0 1 1.4 2l-2.3 6.200a2 2 0 0 1-1.9 1.3H4.500A1.500 1.500 0 0 1 3 18z"))
PAGE = P("M5 5.500a2 2 0 0 1 2-2h7l5 5v10a2 2 0 0 1-2 2H7a2 2 0 0 1-2-2z") + P("M14 3.500v5h5")
icon("file", PAGE)
icon("copy", R(8.5, 8.5, 12, 12, 2.5), P("M5 15.500a2 2 0 0 1-1.500-2V6a2.500 2.500 0 0 1 2.5-2.500h7.500a2 2 0 0 1 2 1.500"))
icon("paste", P("M8.5 5H7a2 2 0 0 0-2 2v11.500a2 2 0 0 0 2 2h10a2 2 0 0 0 2-2V7a2 2 0 0 0-2-2h-1.500"),
     R(8.5, 3, 7, 4, 1.5), L(8.5, 12, 15.5, 12), L(8.5, 16, 13, 16))
icon("scissors", C(6.4, 6.8, 2.8), C(6.4, 17.2, 2.8), L(8.7, 8.4, 20, 17), L(8.7, 15.6, 20, 7))
icon("save", P("M4 6.500A2.500 2.500 0 0 1 6.500 4H16l4 4v9.500a2.500 2.500 0 0 1-2.5 2.500h-11A2.500 2.500 0 0 1 4 17.500z"),
     P("M8 4v4.500h6.500V4"), P("M7.500 20v-6h9v6"))
icon("trash", L(3.8, 6.5, 20.2, 6.5), P("M9 6.500V5a1.500 1.500 0 0 1 1.5-1.500h3A1.500 1.500 0 0 1 15 5v1.500"),
     P("M5.8 6.500l1 12a2 2 0 0 0 2 1.900h6.4a2 2 0 0 0 2-1.900l1-12"), L(10, 10.5, 10, 16.4), L(14, 10.5, 14, 16.4))
icon("edit", P("M4 20l1-4.500L15.800 4.700a2.100 2.100 0 0 1 3 0l.5.500a2.100 2.100 0 0 1 0 3L8.500 19z"),
     L(13.8, 6.7, 17.3, 10.2))
icon("brush", P("M20.400 3.600c-4 1.400-8 4.9-10 8.400l1.600 1.6c3.500-2 7-6 8.4-10z"),
     P("M9.400 14c-2.6 0-3.400 1.8-3.600 3.400c-.2 1.3-1 2.3-2.3 2.8c4 1.300 8.3.2 8.3-3.800z"))
icon("text", line((5, 7.5), (5, 5), (19, 5), (19, 7.5)), L(12, 5, 12, 19),
     L(9, 19, 15, 19))
icon("tip-names", R(2.8, 6, 18.4, 12, 2.5), line((6, 15), (8.5, 9), (11, 15)), L(7, 13, 10, 13),
     L(14, 10, 17.5, 10), L(14, 14, 17.5, 14))
icon("language", line((3.5, 6), (13, 6)), L(8.2, 3.8, 8.2, 6), P("M11.500 6C10.500 10 7.500 13 3.800 14.500"),
     P("M5.800 8.800c1.2 2.400 3 4.200 5.4 5.400"), line((12, 20.5), (16.5, 10), (21, 20.5)), L(13.6, 17, 19.4, 17))
BOOK = (P("M12 6.500C10 4.800 7 4.500 3.500 5v13.500c3.500-.5 6.500-.2 8.5 1.5c2-1.7 5-2 8.5-1.500V5c-3.500-.5-6.500-.2-8.5 1.500z")
        + L(12, 6.5, 12, 20))
icon("book reader", BOOK)
icon("newspaper", R(3, 5, 18, 15, 2.5), R(6.5, 8.5, 5, 4.5, 0.8), L(14.5, 9, 17.5, 9), L(14.5, 12.5, 17.5, 12.5),
     L(6.5, 16.5, 17.5, 16.5))

# ---- machine ----

icon("monitor source-pc pc", R(2.8, 4, 18.4, 12.6, 2.5), L(12, 16.6, 12, 20.2), L(8, 20.4, 16, 20.4))
CHIP = (R(6, 6, 12, 12, 2.5) + R(9.8, 9.8, 4.4, 4.4, 0.8)
        + "".join(L(x, 2.8, x, 6) + L(x, 18, x, 21.2) + L(2.8, x, 6, x) + L(18, x, 21.2, x) for x in (9.5, 14.5)))
icon("cpu source-native native", CHIP)
icon("memory", R(2.8, 6.5, 18.4, 9, 1.5), L(7, 9.5, 7, 12.5), L(12, 9.5, 12, 12.5), L(17, 9.5, 17, 12.5),
     L(6, 15.5, 6, 18.5), L(10, 15.5, 10, 18.5), L(14, 15.5, 14, 18.5), L(18, 15.5, 18, 18.5))
icon("disk", R(3, 5, 18, 14, 3), L(3, 13, 21, 13), D(7, 16), D(10.6, 16))
icon("sources", P("M4.500 6.200C4.500 4.700 7.900 3.500 12 3.500s7.5 1.2 7.5 2.700S16.100 8.900 12 8.900S4.500 7.700 4.500 6.200z"),
     P("M4.500 6.200v11.600c0 1.500 3.400 2.700 7.5 2.700s7.5-1.200 7.5-2.700V6.200"), P("M4.500 12c0 1.5 3.4 2.700 7.5 2.700s7.5-1.2 7.5-2.700"))
icon("terminal runner-terminal", R(2.8, 4.5, 18.4, 15, 2.5), line((6.5, 9), (9.8, 12), (6.5, 15)), L(12.5, 15.4, 17, 15.4))
icon("source-wine wine-glass wine", P("M6.800 3.500h10.4l.3 4.200a5.500 5.500 0 0 1-11 0z"), L(12, 13.4, 12, 20.4),
     L(8.2, 20.4, 15.8, 20.4), L(6.8, 8, 17.2, 8))
BATTERY = R(2.8, 7, 16, 10, 2.5) + L(21.2, 10.5, 21.2, 13.5)
icon("battery", BATTERY, F("M6 10.200h6v3.600H6z"))
for _level in range(4):
    icon(f"battery-{_level}", BATTERY, *[L(6.2 + 3.6 * i, 10.2, 6.2 + 3.6 * i, 13.8) for i in range(_level)])
icon("bolt", P("M13.500 3L5.500 13.500h5.500L10.500 21l8-10.500H13z"))


WIFI = [arc(12, 18.5, 4.8, 225, 315), arc(12, 18.5, 9, 225, 315), arc(12, 18.5, 13.2, 228, 312), D(12, 18.3, 1.5)]
icon("wifi", *WIFI)
icon("wifi-off", *WIFI, L(5, 4.4, 19, 20.4))
icon("lock", R(5, 10.5, 14, 10, 2.5), P("M8 10.500V7.500a4 4 0 0 1 8 0v3"), L(12, 14.4, 12, 16.6))
icon("unlock", R(5, 10.5, 14, 10, 2.5), P("M8 10.500V7.500a4 4 0 0 1 7.800-1.200"), L(12, 14.4, 12, 16.6))
icon("power", arc(12, 12.4, 8.3, -55, 235), L(12, 2.8, 12, 11))
icon("moon sleep", P("M20 14.500A8.700 8.700 0 1 1 9.500 4a7 7 0 0 0 10.500 10.500z"))

# ---- signs of the console ----

icon("home", P("M4 10.500L12 3.800l8 6.700V18a2 2 0 0 1-2 2H6a2 2 0 0 1-2-2z"), P("M9.500 20v-4.500a2.500 2.500 0 0 1 5 0V20"))
GLOBE = [RING, L(3.3, 12, 20.7, 12), P("M12 3.300c-5 4.800-5 12.6 0 17.400c5-4.8 5-12.6 0-17.400z")]
icon("globe web runner-globe source-web", *GLOBE)
CLOUD = P("M7 18.500a4.300 4.300 0 0 1-.6-8.560a5.800 5.800 0 0 1 11.2-.9a4.800 4.800 0 0 1-.6 9.460z")
icon("cloud runner-cloud", CLOUD)
TRAY = P("M4 15v3a2.500 2.500 0 0 0 2.5 2.500h11A2.500 2.500 0 0 0 20 18v-3")
icon("download", TRAY, L(12, 3.5, 12, 15), line((7.5, 10.5), (12, 15), (16.5, 10.5)))
icon("upload", TRAY, L(12, 4, 12, 15.5), line((7.5, 8.5), (12, 4), (16.5, 8.5)))
icon("installed", TRAY, line((7, 8.2), (10.6, 11.8), (17.2, 4.4)))
icon("search", C(10.5, 10.5, 6.8), L(15.6, 15.6, 20.4, 20.4))
icon("zoom-in zoom", C(10.5, 10.5, 6.8), L(15.6, 15.6, 20.4, 20.4), plus(10.5, 10.5, 3))
icon("zoom-out", C(10.5, 10.5, 6.8), L(15.6, 15.6, 20.4, 20.4), L(7.5, 10.5, 13.5, 10.5))


def gear(cx, cy, r0, r1, teeth=8):
    pts = []
    for i in range(teeth):
        a = i * 360 / teeth - 90
        pts += [at(cx, cy, r0, a - 15), at(cx, cy, r1, a - 9), at(cx, cy, r1, a + 9), at(cx, cy, r0, a + 15)]
    return P(poly(pts, True))


icon("settings", gear(12, 12, 6.9, 9.2), C(12, 12, 3))
icon("palette themes", P("M12 3.300a8.700 8.700 0 1 0 0 17.400c1.4 0 2-.9 2-1.8c0-1.300-1-1.500-1-2.6a2 2 0 0 1 2-2h2.200"
                        "a3.500 3.500 0 0 0 3.5-3.6C20.700 6.500 16.800 3.300 12 3.300z"),
     D(7.5, 12, 1.3), D(9, 7.8, 1.3), D(13.5, 7, 1.3), D(17, 9.8, 1.3))
icon("puzzle extensions extension", P("M4 8a1 1 0 0 1 1-1h3.5V6a2.5 2.5 0 0 1 5 0v1H16a1 1 0 0 1 1 1v3.5h.5a2.5 2.5 0 0 1 0 5"
                           "H17V19a1 1 0 0 1-1 1H5a1 1 0 0 1-1-1v-3.5h1a2.5 2.5 0 0 0 0-5H4z"))
icon("compass discovery", RING, P("M15.800 8.200l-2.3 5.300l-5.300 2.300l2.3-5.300z"))
icon("chart stats", L(3.5, 20.4, 20.5, 20.4), R(5, 12, 3.4, 8.4, 0.8), R(10.3, 4, 3.4, 16.4, 0.8),
     R(15.6, 9, 3.4, 11.4, 0.8))
icon("presentmon", R(2.8, 4.5, 18.4, 15, 2.5), line((5.5, 12.5), (8.5, 12.5), (10.5, 8.5), (13.5, 15.5), (15.5, 11.5), (18.5, 11.5)))
icon("speed", P("M4.600 18.500a9 9 0 1 1 14.800 0z"), L(12, 14, 16, 9.6), D(12, 14, 1.7))
icon("shaders", RING, arc(12, 12, 5, 195, 255), L(8.3, 18.2, 18.2, 8.3), L(12.5, 19.6, 19.6, 12.5))
icon("target", RING, C(12, 12, 4.4), D(12, 12, 1.4))
icon("crosshair", C(12, 12, 6.6), L(12, 2.8, 12, 7.6), L(12, 16.4, 12, 21.2), L(2.8, 12, 7.6, 12),
     L(16.4, 12, 21.2, 12))
icon("launch startup", P("M14.500 15L9 9.500C11 5 15 3.500 20.500 3.500C20.500 9 19 13 14.500 15z"),
     P("M9 9.500H5.500l-2.300 4l5 .5"), P("M14.500 15v3.500l-4 2.300l-.5-5"), C(14.8, 9.2, 1.7), L(4, 20, 6.5, 17.5))
icon("box runner-parcel source-generic generic", P("M12 3l8.500 4.500v9L12 21l-8.500-4.500v-9z"), P("M3.500 7.500L12 12l8.500-4.5"),
     L(12, 12, 12, 21))

# ---- runners ----

icon("runner-cartridge source-emulator emulator",
     P("M5 3.500h14V16h-2v4.500H7V16H5z"), R(8, 6.5, 8, 6, 1), L(10, 17, 10, 20), L(14, 17, 14, 20))
icon("runner-disc source-disc disc", RING, C(12, 12, 2.4), arc(12, 12, 5.6, 200, 265))
icon("runner-floppy source-floppy floppy", P("M4 6a2 2 0 0 1 2-2h11l3 3v11a2 2 0 0 1-2 2H6a2 2 0 0 1-2-2z"),
     R(8, 4, 8, 5, 0.8), C(12, 14.6, 2.6))
icon("runner-handheld source-handheld portable", R(2.8, 6, 18.4, 12, 3.5), R(8.2, 9, 7.6, 6, 0.8), D(5.6, 12, 1.2),
     D(18.4, 12, 1.2))
icon("runner-joystick source-arcade arcade", C(12, 6.4, 3.4), L(12, 9.8, 12, 15), R(3.5, 15, 17, 5.5, 2), D(17.4, 12.6, 1.5))

# ---- the avatar's editor ----

icon("face", RING, D(8.9, 10.2), D(15.1, 10.2), P("M8 14.2C9 16 10.400 16.800 12 16.800S15 16 16 14.2"))
icon("clothes", P("M8.6 4.4L3.2 7.300L5 11.700L7.400 10.700V19.600H16.600V10.700L19 11.700L20.800 7.300L15.400 4.4C14.900 6 13.600 6.900 12 6.900S9.100 6 8.6 4.4Z"))
icon("extras", C(7, 13.8, 3.6), C(17, 13.8, 3.6), P("M10.600 13.200C11.400 12.400 12.600 12.400 13.400 13.200"),
     P("M3.500 13L5.200 7.400H6.900"), P("M20.500 13L18.800 7.400H17.100"))

# ---- the keys of the keyboard ----

icon("backspace", P("M8.5 5.5H20.5V18.5H8.5L2.5 12Z"), P("M11.5 9L17.5 15M17.5 9L11.5 15"))
icon("shift", P("M12 4L4 12.5H8.5V19.5H15.5V12.5H20Z"))

# ---- write ----

HEAD = ('<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" width="96" height="96" fill="none" '
        'stroke="#fff" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">')


def main():
    OUT.mkdir(parents=True, exist_ok=True)
    for old in OUT.glob("*.svg"):
        if old.stem not in ICONS:
            old.unlink()
    for name, body in sorted(ICONS.items()):
        note = f"<!-- {name}: drawn for Lumen by scripts/make-lumen-icons.py, GPL-3.0-only -->"
        (OUT / f"{name}.svg").write_text(f"{HEAD}\n{note}\n{body}\n</svg>\n", encoding="utf-8")
    print(len(ICONS), "icons in", OUT)


if __name__ == "__main__":
    main()

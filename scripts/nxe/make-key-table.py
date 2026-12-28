#!/usr/bin/env python3
"""Writes nxe/nxe/components/key-table.slint: the keys and mouse buttons of the on-screen picker for a controller button's target.

Run it from anywhere:  python3 scripts/nxe/make-key-table.py
Do not edit key-table.slint by hand, change this file and run it again.

The keyboard is the shared set of the host and the theme (full size, as the rows below). Every evdev name must be in the KEYS list of
crates/lco-desktop/src/layout.rs; the script stops with a message when one is not. KEYS spells three names differently from a keyboard
catalogue: KeyCapslock, KeyNumlock and KeyKpdot, and this file follows KEYS.

Sizes are in key units (1.0 = one key pitch). The picker draws them times its own pitch. The focus arrays hold, for each key, the index the
focus goes to with up, down, left and right: the nearest key centre in that direction (a key off to the side counts four times as much as
one straight ahead, so a move stays in its row or column), -1 when nothing lies that way.
"""
import pathlib
import re
import sys

ROOT = pathlib.Path(__file__).resolve().parents[2]
LAYOUT_RS = ROOT / "crates/lco-desktop/src/layout.rs"
OUT = ROOT / "nxe/nxe/components/key-table.slint"

# a gap of 0.25 between the blocks keeps the whole board 23.75 units wide with the mouse column
GAP = 0.25
ROW_Y = [0.0, 1.5, 2.5, 3.5, 4.5, 5.5]

keys = []  # (id, cap, name, x, y, w, h)


def key(name, cap, full, x, y, w=1.0, h=1.0):
    keys.append(("key:" + name, cap, full, x, y, w, h))


def run(names, x, y, w=1.0, caps=None, fulls=None):
    """a row of keys of one width side by side; returns the x after the last"""
    for i, n in enumerate(names):
        cap = caps[i] if caps else n[3:]
        full = fulls[i] if fulls else cap
        key(n, cap, full, x, y, w)
        x += w
    return x


# ---- row 0: Esc, the F keys in three groups of four, the three system keys
key("KeyEsc", "Esc", "Escape", 0.0, ROW_Y[0])
for g, start in enumerate((2.0, 6.5, 11.0)):
    for i in range(4):
        n = g * 4 + i + 1
        key("KeyF%d" % n, "F%d" % n, "F%d" % n, start + i, ROW_Y[0])
NAV_X = 15.0 + GAP
PAD_X = NAV_X + 3.0 + GAP
run(["KeySysrq", "KeyScrollLock", "KeyPause"], NAV_X, ROW_Y[0], caps=["PrtSc", "ScrLk", "Pause"], fulls=["Print Screen", "Scroll Lock", "Pause"])

# ---- row 1
y = ROW_Y[1]
x = run(["KeyGrave", "Key1", "Key2", "Key3", "Key4", "Key5", "Key6", "Key7", "Key8", "Key9", "Key0", "KeyMinus", "KeyEqual"], 0.0, y,
        caps=["`", "1", "2", "3", "4", "5", "6", "7", "8", "9", "0", "-", "="], fulls=["Grave accent", "1", "2", "3", "4", "5", "6", "7", "8", "9", "0", "Minus", "Equals"])
key("KeyBackspace", "Bksp", "Backspace", x, y, 2.0)
run(["KeyInsert", "KeyHome", "KeyPageUp"], NAV_X, y, caps=["Ins", "Home", "PgUp"], fulls=["Insert", "Home", "Page Up"])
run(["KeyNumlock", "KeyKpSlash", "KeyKpAsterisk", "KeyKpMinus"], PAD_X, y, caps=["Num", "/", "*", "-"],
    fulls=["Num Lock", "Keypad /", "Keypad *", "Keypad -"])

# ---- row 2
y = ROW_Y[2]
key("KeyTab", "Tab", "Tab", 0.0, y, 1.5)
x = run(["KeyQ", "KeyW", "KeyE", "KeyR", "KeyT", "KeyY", "KeyU", "KeyI", "KeyO", "KeyP", "KeyLeftBrace", "KeyRightBrace"], 1.5, y,
        caps=list("QWERTYUIOP") + ["[", "]"], fulls=list("QWERTYUIOP") + ["Left bracket", "Right bracket"])
key("KeyBackslash", "\\", "Backslash", x, y, 1.5)
run(["KeyDelete", "KeyEnd", "KeyPageDown"], NAV_X, y, caps=["Del", "End", "PgDn"], fulls=["Delete", "End", "Page Down"])
run(["KeyKp7", "KeyKp8", "KeyKp9"], PAD_X, y, caps=["7", "8", "9"], fulls=["Keypad 7", "Keypad 8", "Keypad 9"])
key("KeyKpPlus", "+", "Keypad +", PAD_X + 3.0, y, 1.0, 2.0)

# ---- row 3
y = ROW_Y[3]
key("KeyCapslock", "Caps", "Caps Lock", 0.0, y, 1.75)
x = run(["KeyA", "KeyS", "KeyD", "KeyF", "KeyG", "KeyH", "KeyJ", "KeyK", "KeyL", "KeySemicolon", "KeyApostrophe"], 1.75, y,
        caps=list("ASDFGHJKL") + [";", "'"], fulls=list("ASDFGHJKL") + ["Semicolon", "Apostrophe"])
key("KeyEnter", "Enter", "Enter", x, y, 2.25)
run(["KeyKp4", "KeyKp5", "KeyKp6"], PAD_X, y, caps=["4", "5", "6"], fulls=["Keypad 4", "Keypad 5", "Keypad 6"])

# ---- row 4
y = ROW_Y[4]
key("KeyLeftShift", "Shift", "Left Shift", 0.0, y, 2.25)
x = run(["KeyZ", "KeyX", "KeyC", "KeyV", "KeyB", "KeyN", "KeyM", "KeyComma", "KeyDot", "KeySlash"], 2.25, y,
        caps=list("ZXCVBNM") + [",", ".", "/"], fulls=list("ZXCVBNM") + ["Comma", "Period", "Slash"])
key("KeyRightShift", "Shift", "Right Shift", x, y, 2.75)
key("KeyUp", "↑", "Up arrow", NAV_X + 1.0, y)
run(["KeyKp1", "KeyKp2", "KeyKp3"], PAD_X, y, caps=["1", "2", "3"], fulls=["Keypad 1", "Keypad 2", "Keypad 3"])
key("KeyKpEnter", "Ent", "Keypad Enter", PAD_X + 3.0, y, 1.0, 2.0)

# ---- row 5
y = ROW_Y[5]
x = run(["KeyLeftCtrl", "KeyLeftMeta", "KeyLeftAlt"], 0.0, y, 1.25, caps=["Ctrl", "Meta", "Alt"], fulls=["Left Ctrl", "Left Meta", "Left Alt"])
key("KeySpace", "Space", "Space", x, y, 6.25)
run(["KeyRightAlt", "KeyRightMeta", "KeyCompose", "KeyRightCtrl"], x + 6.25, y, 1.25, caps=["Alt", "Meta", "Menu", "Ctrl"],
    fulls=["Right Alt", "Right Meta", "Menu", "Right Ctrl"])
run(["KeyLeft", "KeyDown", "KeyRight"], NAV_X, y, caps=["←", "↓", "→"], fulls=["Left arrow", "Down arrow", "Right arrow"])
key("KeyKp0", "0", "Keypad 0", PAD_X, y, 2.0)
key("KeyKpdot", ".", "Keypad .", PAD_X + 2.0, y)

# ---- the mouse buttons: a column beside the numpad, from the number row down
MOUSE_X = PAD_X + 4.0 + GAP
for i, (n, cap, full) in enumerate([("left", "L", "Left mouse button"), ("right", "R", "Right mouse button"), ("middle", "M", "Middle mouse button"),
                                    ("side", "S4", "Side mouse button"), ("extra", "S5", "Extra mouse button")]):
    keys.append(("mouse:" + n, cap, full, MOUSE_X, ROW_Y[1] + i, 1.0, 1.0))

# ---- every evdev name must be one the host accepts
src = LAYOUT_RS.read_text()
m = re.search(r"pub static KEYS: &\[&str\] = &\[(.*?)\];", src, re.S)
if not m:
    sys.exit("make-key-table: no KEYS list in %s" % LAYOUT_RS)
known = set(re.findall(r'"([A-Za-z0-9]+)"', m.group(1)))
missing = [k[0][4:] for k in keys if k[0].startswith("key:") and k[0][4:] not in known]
if missing:
    sys.exit("make-key-table: not in KEYS of layout.rs: " + ", ".join(missing))
if len({k[0] for k in keys}) != len(keys):
    sys.exit("make-key-table: a key is listed twice")

# ---- the focus: the nearest centre in each direction
WEIGHT = 4.0


def centre(k):
    return (k[3] + k[5] / 2, k[4] + k[6] / 2)


def go(i, dx, dy):
    """the key whose near edge lies wholly beyond the edge of this one in that direction, nearest centre first"""
    _, _, _, ix, iy, iw, ih = keys[i]
    cx, cy = centre(keys[i])
    best, at = None, -1
    for j, k in enumerate(keys):
        if j == i:
            continue
        _, _, _, jx, jy, jw, jh = k
        beyond = {(1, 0): jx - (ix + iw), (-1, 0): ix - (jx + jw), (0, 1): jy - (iy + ih), (0, -1): iy - (jy + jh)}[(dx, dy)]
        if beyond < -0.05:
            continue
        mx, my = centre(k)
        ahead = (mx - cx) * dx + (my - cy) * dy
        side = abs((mx - cx) * dy) + abs((my - cy) * dx)
        # a move never jumps across the board: a column or row too far to the side is no neighbour
        if side > (1.6 if dx else 3.0):
            continue
        # the gap counts again: a key in the next row beats one two rows on that happens to be straighter
        score = ahead + WEIGHT * side + max(0.0, beyond)
        if best is None or score < best - 1e-9:
            best, at = score, j
    return at


def arr(vals, fmt):
    return "[" + ", ".join(fmt(v) for v in vals) + "]"


def q(s):
    return '"' + s.replace("\\", "\\\\").replace('"', '\\"') + '"'


def f(v):
    return "%.3f" % v


width = max(k[3] + k[5] for k in keys)
height = max(k[4] + k[6] for k in keys)
out = []
out.append("// GENERATED by scripts/nxe/make-key-table.py: do not edit by hand, change the script and run  python3 scripts/nxe/make-key-table.py")
out.append("// The keys of the full keyboard and the five mouse buttons for the picker of a controller button's target (components/target-picker.slint).")
out.append("// Parallel arrays; sizes in key units (1.0 = one key pitch); up, down, left, right: the index the focus goes to, -1 = nowhere.")
out.append("export global KeyTable {")
out.append("    out property <float> width: %s;" % f(width))
out.append("    out property <float> height: %s;" % f(height))
out.append("    out property <[string]> ids: %s;" % arr([k[0] for k in keys], q))
out.append("    out property <[string]> caps: %s;" % arr([k[1] for k in keys], q))
out.append("    out property <[string]> names: %s;" % arr([k[2] for k in keys], q))
out.append("    out property <[float]> x: %s;" % arr([k[3] for k in keys], f))
out.append("    out property <[float]> y: %s;" % arr([k[4] for k in keys], f))
out.append("    out property <[float]> w: %s;" % arr([k[5] for k in keys], f))
out.append("    out property <[float]> h: %s;" % arr([k[6] for k in keys], f))
for name, (dx, dy) in (("up", (0, -1)), ("down", (0, 1)), ("left", (-1, 0)), ("right", (1, 0))):
    out.append("    out property <[int]> %s: %s;" % (name, arr([go(i, dx, dy) for i in range(len(keys))], str)))
out.append("}")
OUT.write_text("\n".join(out) + "\n")
print("wrote %s: %d keys, %.2f x %.2f units" % (OUT.relative_to(ROOT), len(keys), width, height))

# The painted face: three pictures, drawn by formulas. All lengths in millimetres on the head, x > 0 = towards the outer side of an eye.
#   face.png   8 x 16 cells of 128 x 64: four shapes of eyes (rows white, iris, lids; a column per state), brows (4 shapes x 4 states)
#   mouth.png  8 x 10 cells of 128 x 96: three kinds of mouths, two rows each
#   hair.png   lines of hair, around the head x from the crown downwards
#   mark.png   4 x 4 cells of 256 x 256: beards and lines (two rows), prints for shirts (two rows)
import numpy as np, zlib, struct, os
SS = 3
EYES = ["open", "half", "shut", "joy", "wide", "sad", "out", "in"]
SHAPES = ["calm", "bright", "narrow", "soft"]
BROWS = ["calm", "up", "angry", "worry"]
BROW = ["straight", "arched", "bushy", "slim"]
MOUTHS = ["smile", "flat", "grin", "oh", "sad", "laugh", "smirk", "yawn", "aa", "ih", "ou", "ee", "soft", "line", "ooh", "teeth"]
MOUTH = ["plain", "full", "wide"]
MARKS = ["stubble", "beard", "goatee", "moustache", "lines", "wrinkles", "freckles", "none"]
PRINTS = ["peak", "arrows", "wave", "seven", "star", "leaf", "stripe", "sun"]
INK = (0.105, 0.070, 0.060)
LIP = (0.235, 0.070, 0.060)
LIPS = (0.640, 0.250, 0.225)

class Canvas:
    def __init__(s, w, h, cols, rows): s.w, s.h, s.cols, s.rows = w, h, cols, rows; s.a = np.zeros((h * SS, w * SS, 4), np.float32)
    def cell(s, col, row, hw, hh):
        """a cell that shows hw mm to each side and hh up and down; an empty border of 4 % is kept"""
        cw, ch = s.w // s.cols, s.h // s.rows; v = s.a[row * ch * SS:(row + 1) * ch * SS, col * cw * SS:(col + 1) * cw * SS]
        x = ((np.arange(cw * SS, dtype=np.float32) + 0.5) / (cw * SS) * 2 - 1) * hw; y = -((np.arange(ch * SS, dtype=np.float32) + 0.5) / (ch * SS) * 2 - 1) * hh
        return Cell(v, x[None, :], y[:, None], 2 * hw / (cw * SS), hw, hh)
    def png(s, path):
        a = s.a.reshape(s.h, SS, s.w, SS, 4)
        al = a[..., 3:].mean((1, 3)); rgb = (a[..., :3] * a[..., 3:]).mean((1, 3)) / np.maximum(al, 1e-6)
        # spread the colour into the see-through parts, so that small mip levels do not darken the edges
        done = al[..., 0] > 0.01; rgb = np.where(done[..., None], rgb, 0)
        for _ in range(20):
            acc = np.zeros_like(rgb); cnt = np.zeros(done.shape, np.float32)
            for dy, dx in ((0, 1), (0, -1), (1, 0), (-1, 0)):
                m = np.roll(done, (dy, dx), (0, 1)); acc += np.roll(rgb, (dy, dx), (0, 1)) * m[..., None]; cnt += m
            new = ~done & (cnt > 0); rgb[new] = acc[new] / cnt[new][:, None]; done |= new
        px = (np.clip(np.concatenate([rgb, al], 2), 0, 1) * 255 + 0.5).astype(np.uint8)
        raw = b"".join(b"\0" + px[y].tobytes() for y in range(s.h))
        ch = lambda t, d: struct.pack(">I", len(d)) + t + d + struct.pack(">I", zlib.crc32(t + d))
        open(path, "wb").write(b"\x89PNG\r\n\x1a\n" + ch(b"IHDR", struct.pack(">IIBBBBB", s.w, s.h, 8, 6, 0, 0, 0)) + ch(b"IDAT", zlib.compress(raw, 9)) + ch(b"IEND", b""))

class Cell:
    """x and y in mm, y upwards. A shape is a signed distance in mm (negative inside)."""
    def __init__(s, v, x, y, px, hw, hh): s.v, s.x, s.y, s.px, s.hw, s.hh = v, x + 0 * y, y + 0 * x, px, hw, hh
    def put(s, d, rgb, a=1.0, soft=None):
        m = np.clip(0.5 - d / (soft or s.px * SS * 0.8), 0, 1) * a
        m = m * (np.abs(s.x) < s.hw * 0.965) * (np.abs(s.y) < s.hh * 0.95)
        rgb = np.asarray(rgb, np.float32); rgb = rgb if rgb.ndim > 1 else rgb[None, None]
        o = m + s.v[..., 3] * (1 - m)
        s.v[..., :3] = np.where(o[..., None] > 1e-6, (rgb * m[..., None] + s.v[..., :3] * (s.v[..., 3] * (1 - m))[..., None]) / np.maximum(o, 1e-6)[..., None], s.v[..., :3])
        s.v[..., 3] = o
    def disc(s, cx, cy, rx, ry=None):
        ry = ry or rx; q = np.sqrt(((s.x - cx) / rx) ** 2 + ((s.y - cy) / ry) ** 2); return (q - 1) * min(rx, ry)
    def stroke(s, pts, w, n=10):
        """a line through points with a half width at every point, round ends"""
        p = np.array(pts, np.float32); w = np.array(w if np.ndim(w) else [w] * len(p), np.float32)
        q = np.column_stack([p, w]); q = np.vstack([2 * q[0] - q[1], q, 2 * q[-1] - q[-2]]); c = []
        for i in range(1, len(q) - 2):
            for k in range(n):
                t = k / n
                c.append(0.5 * (2 * q[i] + (q[i + 1] - q[i - 1]) * t + (2 * q[i - 1] - 5 * q[i] + 4 * q[i + 1] - q[i + 2]) * t * t + (3 * q[i] - q[i - 1] - 3 * q[i + 1] + q[i + 2]) * t ** 3))
        c.append(q[-2]); d = np.full(s.x.shape, 99.0, np.float32)
        for a, b in zip(c, c[1:]):
            dx, dy = b[0] - a[0], b[1] - a[1]; l = dx * dx + dy * dy + 1e-9
            t = np.clip(((s.x - a[0]) * dx + (s.y - a[1]) * dy) / l, 0, 1)
            d = np.minimum(d, np.hypot(s.x - a[0] - t * dx, s.y - a[1] - t * dy) - np.maximum(a[2] + (b[2] - a[2]) * t, 0))
        return d
    def poly(s, pts):
        d = np.full(s.x.shape, 99.0, np.float32); ins = np.zeros(s.x.shape, bool)
        for (x0, y0), (x1, y1) in zip(pts, pts[1:] + pts[:1]):
            dx, dy = x1 - x0, y1 - y0; t = np.clip(((s.x - x0) * dx + (s.y - y0) * dy) / (dx * dx + dy * dy + 1e-9), 0, 1); d = np.minimum(d, np.hypot(s.x - x0 - t * dx, s.y - y0 - t * dy))
            ins ^= ((y0 > s.y) != (y1 > s.y)) & (s.x < (x1 - x0) * (s.y - y0) / (y1 - y0 + 1e-12) + x0)
        return np.where(ins, -d, d)

def smooth(a, b, x):
    t = np.clip((x - a) / (b - a), 0, 1); return t * t * (3 - 2 * t)

# ---------------------------------------------------------------- eyes: half width, height of the upper and the lower lid, where the upper
# lid is highest (-1 inner .. 1 outer), how much the outer corner stands over the inner one, weight of the lid line, lashes
EYE_W, EYE_H = 46, 23                       # drawing units; on the head they are EYE_S, BROW_S, MOUTH_S times as large (mm)
EYE_S, BROW_S, MOUTH_S = 1.28, 1.22, 1.56
KIND = {"calm": (26.5, 12.2, 7.8, -0.05, 1.5, 1.15, 0), "bright": (27.0, 15.0, 8.8, 0.06, 3.0, 1.40, 1), "narrow": (28.5, 9.2, 6.2, 0.04, 3.6, 1.25, 0), "soft": (25.0, 12.4, 8.2, -0.20, -3.4, 1.10, 0)}
def eye(c, kind, st, layer):
    A, up, lo, pk, tilt, lw, lash = KIND[kind]; iy = 0.6
    if st == "wide": up, lo = up * 1.14, lo * 1.08
    T = np.linspace(-1, 1, 33)
    def top(t): return up * np.maximum(1 - np.abs((t - pk) / np.where(t > pk, 1 - pk, 1 + pk)) ** 2.15, 0) ** 0.82 + tilt * t
    def bot(t): return -lo * np.maximum(1 - np.abs(t - 0.10) ** 2.4 / (1.0 + 0.10 * np.sign(t - 0.10)) ** 2.4, 0) ** 0.85 + tilt * t
    X = T * A; U, L = top(T), bot(T)
    if st == "half": U = np.minimum(U, L + (U - L) * 0.52)
    if st == "low": U = np.minimum(U, L + (U - L) * 0.27)         # a sleepy lid: about a quarter open (half is 0.52); with half and shut it makes a blink in four steps
    if st == "sad": U = np.minimum(U, up * 0.80 - 0.26 * X)
    yu, yl = np.interp(c.x, X, U), np.interp(c.x, X, L)
    hole = np.maximum(np.maximum(c.y - yu, yl - c.y) * 0.86, np.abs(c.x) - A)
    open_ = st not in ("shut", "joy"); gx = {"out": 8.0, "in": -8.0}.get(st, -0.8); r = {"bright": 16.6, "narrow": 14.6}.get(kind, 15.6) * (1.0 if st != "wide" else 0.86)
    if layer == 0 and open_:
        # not white: a pale tone that lets half of the skin through, so that it is about as bright as the skin beside it; the lid's shade above, darker at the corners
        sh = smooth(8.0, 0.0, yu - c.y)[..., None] * 0.62; edge = smooth(A * 0.50, A, np.abs(c.x))[..., None] * 0.45
        col = np.array([0.740, 0.730, 0.720]) * (1 - sh) + np.array([0.430, 0.400, 0.400]) * sh; col = col * (1 - edge) + np.array([0.560, 0.500, 0.470]) * edge
        c.put(hole, col, 0.64)
    if layer == 1 and open_:
        rr = np.hypot(c.x - gx, c.y - iy) / r; g = 0.62 + 0.38 * smooth(0.55, -0.75, (c.y - iy) / r); g = g * (1 - 0.62 * smooth(0.74, 1.0, rr)); g = g * (1 - 0.35 * smooth(8.0, 0.0, yu - c.y))
        c.put(np.maximum(c.disc(gx, iy, r, r * 1.03), hole + 0.6), np.repeat(g[..., None], 3, 2))
        c.put(np.maximum(c.disc(gx, iy, r * 0.48), hole + 0.6), (0.030, 0.026, 0.028))
    if layer == 2:
        tt = np.linspace(-0.985, 0.985, 13)
        if open_:
            c.put(np.maximum(c.disc(gx + 4.0, iy + 4.4, 2.1, 1.9), hole + 1.2), (0.94, 0.94, 0.94), 0.80)
            y = np.interp(tt * A, X, U); w = lw * (1.15 + 1.25 * smooth(-1.0, 0.2, tt) + 0.20 * smooth(0.3, 1.0, tt))
            p = list(zip(tt * A, y + 0.8)) + [(A + 2.0, y[-1] - 0.4), (A + (6.0 if lash else 3.2), y[-1] + (2.4 if lash else -1.6))]
            c.put(c.stroke(p, list(w) + [w[-1] * 0.72, 0.35]), INK)
            if lash:
                for x0, l, a in ((0.98, 7.5, 28), (0.80, 7.0, 46), (0.58, 5.6, 60)):
                    q = np.array([x0 * A, np.interp(x0 * A, X, U) + 0.8]); e = np.radians(a); c.put(c.stroke([q, q + np.array([np.cos(e), np.sin(e)]) * l * 0.55 + [0, -0.7], q + np.array([np.cos(e), np.sin(e)]) * l], [1.6, 1.0, 0.25]), INK)
            t2 = np.linspace(-0.55, 0.99, 11); c.put(c.stroke(list(zip(t2 * A, np.interp(t2 * A, X, L) - 0.4)), np.linspace(0.25, 1.15, 11)), INK, 0.62)
            # the fold over the eye, a soft line
            t3 = np.linspace(-0.70, 0.92, 9); f = np.interp(t3 * A, X, U if st not in ("half", "low") else top(T)) * 0.82 + 6.6 + (0.0 if kind != "narrow" else -1.6)
            c.put(c.stroke(list(zip(t3 * A * 1.02, f)), [0.2, 0.7, 0.95, 1.1, 1.15, 1.1, 1.0, 0.7, 0.2]), (0.22, 0.10, 0.07), 0.42, 1.6)
        elif st == "shut":
            p = [(t * A, -2.6 - 4.2 * (1 - t * t) + tilt * 0.6 * t) for t in tt]; c.put(c.stroke(p + [(A + 4.5, tilt * 0.6 - 0.6)], list(lw * (0.9 + 1.0 * smooth(-1, 0.4, tt))) + [0.3]), INK)
            if lash:
                for x0, a in ((0.95, -18), (0.72, -38)): q = np.array([x0 * A, -2.6 - 4.2 * (1 - x0 * x0)]); e = np.radians(a); c.put(c.stroke([q, q + np.array([np.cos(e), np.sin(e)]) * 5.5], [1.2, 0.25]), INK)
            c.put(c.stroke([(-A * 0.6, 8.5), (0, 11.5), (A * 0.8, 8.5)], [0.2, 0.9, 0.2]), (0.22, 0.10, 0.07), 0.35, 1.6)
        else:
            p = [(t * A, -4.5 + 10.0 * (1 - abs(t) ** 2.0) ** 0.9 + tilt * 0.5 * t) for t in tt]; c.put(c.stroke(p, list(lw * (0.8 + 1.15 * (1 - tt * tt)))), INK)
            c.put(c.stroke([(-A * 0.55, -9.0), (0, -7.4), (A * 0.7, -9.4)], [0.2, 0.8, 0.2]), (0.22, 0.10, 0.07), 0.38, 1.6)

def brow(c, kind, st):
    # inner end, middle, peak, tail: (x, y), half widths
    P, W = {"straight": ([(-35, -1.6), (-17, 1.2), (3, 3.0), (20, 2.8), (39, -2.6)], [3.0, 5.0, 5.3, 4.2, 0.8]),
            "arched": ([(-34, -0.6), (-17, 2.4), (1, 5.0), (17, 5.0), (38, -3.0)], [2.0, 3.3, 3.4, 2.7, 0.5]),
            "bushy": ([(-37, -0.8), (-19, 1.6), (3, 2.4), (22, 1.0), (41, -5.8)], [4.2, 6.4, 6.8, 5.4, 1.6]),
            "slim": ([(-34, 0.2), (-16, 2.0), (3, 3.6), (20, 3.4), (38, -1.4)], [1.7, 2.7, 2.8, 2.2, 0.4])}[kind]
    P = np.array(P, float)
    if st == "up": P[:, 1] += [3.0, 4.6, 6.0, 6.2, 4.0]
    if st == "angry": P[:, 1] += [-6.2, -3.6, 0.2, 2.6, 3.0]; P[0, 0] += 2
    if st == "worry": P[:, 1] += [6.0, 3.6, -0.6, -2.8, -4.0]
    d = c.stroke(P, W); c.put(d, (1, 1, 1), 1.0, 1.1)
    if kind == "bushy":
        rng = np.random.default_rng(4)
        for t in np.linspace(0.05, 0.9, 16):
            x = np.interp(t, np.linspace(0, 1, 5), P[:, 0]); y = np.interp(t, np.linspace(0, 1, 5), P[:, 1]); w = np.interp(t, np.linspace(0, 1, 5), W); a = np.radians(62 - 60 * t + rng.uniform(-8, 8)); c.put(c.stroke([(x, y), (x + np.cos(a) * (w + 2.6), y + np.sin(a) * (w + 1.9))], [1.3, 0.2]), (1, 1, 1), 0.9)

MOUTH_W, MOUTH_H = 48, 36
def mouth(c, kind, st):
    k = {"plain": 1.0, "full": 0.94, "wide": 1.16}[kind]; full = kind == "full"
    LC = LIP if not full else (0.280, 0.065, 0.070); fl = {"plain": 0.46, "full": 0.62, "wide": 0.50}[kind]; th = {"plain": 0.82, "full": 1.0, "wide": 0.90}[kind]          # M1c: plain and wide had too little lip round the dark line
    def lips(a, f, up, lo, alpha=0.46):
        """painted lips around a line"""
        t = np.linspace(-1, 1, 21); x = t * a
        hi = [f(q) + up * max(1 - abs(q) ** 1.7, 0) ** 0.8 * (1 - 0.30 * np.exp(-(q / 0.16) ** 2)) for q in t]; lw = [f(q) - lo * max(1 - abs(q) ** 2.2, 0) ** 0.75 for q in t]
        c.put(c.poly(list(zip(x, hi)) + list(zip(x[::-1], lw[::-1]))), LIPS if kind != "full" else (0.660, 0.205, 0.215), alpha, 1.8); c.put(c.disc(0, f(0) - lo * 0.50, a * 0.34, lo * 0.22), (1.0, 0.66, 0.62), 0.30 * th, 4)
    def line(f, a, w=2.5, alpha=1.0):
        t = np.linspace(-1, 1, 15)
        lips(a, f, 6.2 * th if full else 3.0 * th, 9.6 * th, fl)
        c.put(c.stroke([(q * a, f(q)) for q in t], [w * (0.42 + 0.58 * (1 - q * q)) for q in t]), LC, alpha)
    def under(y, a=11, alpha=0.30): c.put(c.stroke([(-a, y + 0.8), (0, y - 0.6), (a, y + 0.8)], [0.3, 1.5, 0.3]), (0.30, 0.11, 0.08), alpha * (0.6 if full else 1), 2.6)
    def corner(x, y, s=1.0):
        for m in (-1, 1): c.put(c.stroke([(m * (x - 1.2), y - 1.4), (m * (x + 1.0), y + 0.8 * s), (m * (x + 1.8), y + 2.6 * s)], [1.9, 1.5, 0.4]), LC, 0.85)
    def opened(a, top, bot, teeth=7.0, tongue=True, low=0.0):
        t = np.linspace(-1, 1, 41); X = t * a; yt, yb = np.array([top(q) for q in t]), np.array([bot(q) for q in t])
        p = list(zip(X * 1.06, yt + (4.4 if full else 1.8) * th * np.maximum(1 - t * t, 0) ** 0.6)) + list(zip(X[::-1] * 1.06, (yb - 6.4 * th * np.maximum(1 - t * t, 0) ** 0.6)[::-1])); c.put(c.poly(p), LIPS if not full else (0.660, 0.205, 0.215), fl + 0.06, 1.8)
        d = np.maximum(np.maximum(c.y - np.interp(c.x, X, yt), np.interp(c.x, X, yb) - c.y), np.abs(c.x) - a)
        c.put(d, (0.150, 0.035, 0.040))
        if tongue: c.put(np.maximum(d + 1.0, c.disc(0, bot(0) - 1.0, a * 0.60, 9.0)), (0.66, 0.25, 0.26))
        if teeth: c.put(np.maximum(d + 0.7, np.interp(c.x, X, yt) - teeth - c.y), (0.780, 0.765, 0.735))
        if low: c.put(np.maximum(d + 0.7, c.y - np.interp(c.x, X, yb) - low), (0.740, 0.725, 0.700))
        c.put(c.stroke(list(zip(X[::4], yt[::4])), 1.15), LC); c.put(c.stroke(list(zip(X[::4], yb[::4])), [0.7 + 0.6 * (1 - q * q) for q in t[::4]]), LC, 0.85)
    a = 27 * k
    if st == "smile": line(lambda t: -3.4 + 8.2 * t * t - 0.6 * np.cos(t * 4.2) + 1.0 * t, a * 1.02, 2.7); corner(a * 1.02, 5.3, 0.9); under(-14.0)
    if st == "soft": line(lambda t: -1.4 + 4.0 * t * t, a * 0.88); corner(a * 0.88, 2.6, 0.7); under(-12)
    if st == "flat": line(lambda t: -0.8 + 0.5 * t * t, a * 0.84); under(-11)
    if st == "line": line(lambda t: 0.0, a * 0.66, 1.6)
    if st == "sad": line(lambda t: 0.8 - 5.4 * t * t, a * 0.82); under(-13)
    if st == "smirk": line(lambda t: -2.2 + 3.6 * t * t + 3.6 * t * (0.6 + 0.4 * t), a * 0.98, 2.6); c.put(c.stroke([(a * 0.96, 5.0), (a * 1.02, 6.6), (a * 1.03, 9.0)], [1.8, 1.4, 0.4]), LC, 0.85); under(-13)
    if st == "grin": opened(a * 1.02, lambda t: 1.0 + 4.2 * t * t, lambda t: -10.8 + 16.4 * t * t, 6.6); corner(a * 1.04, 6.2); under(-18, 9, 0.24)
    if st == "teeth": opened(a, lambda t: 1.0 + 3.4 * t * t, lambda t: -8.0 + 12.6 * t * t, 99, False); c.put(c.stroke([(-a * 0.84, -0.2 + 2.0), (0, -3.6), (a * 0.84, 1.8)], [0.2, 0.6, 0.2]), (0.55, 0.50, 0.48), 0.6); corner(a * 1.02, 5.2); under(-15, 9, 0.24)
    if st == "laugh": opened(a * 1.04, lambda t: 4.6 + 3.2 * t * t, lambda t: -18.5 + 26.4 * t * t, 7.4); corner(a * 1.06, 8.4)
    if st == "oh": opened(a * 0.40, lambda t: 6.0 * max(1 - t * t, 0) ** 0.5, lambda t: -10.0 * max(1 - t * t, 0) ** 0.5, 0, False)
    if st == "ooh": opened(a * 0.50, lambda t: 8.0 * max(1 - t * t, 0) ** 0.5, lambda t: -15.0 * max(1 - t * t, 0) ** 0.5, 0)
    if st == "yawn": opened(a * 0.60, lambda t: 9.5 * max(1 - t * t, 0) ** 0.5, lambda t: -23.0 * max(1 - t * t, 0) ** 0.5, 4.0)
    if st == "aa": opened(a * 0.74, lambda t: 2.6 + 1.0 * t * t, lambda t: -13.0 + 16.6 * t * t, 3.6)
    if st == "ih": opened(a * 0.78, lambda t: 1.4 + 1.8 * t * t, lambda t: -6.4 + 9.6 * t * t, 4.0, False)
    if st == "ou": opened(a * 0.27, lambda t: 3.6 * max(1 - t * t, 0) ** 0.5, lambda t: -6.0 * max(1 - t * t, 0) ** 0.5, 0, False)
    if st == "ee": opened(a * 0.94, lambda t: 1.4 + 2.8 * t * t, lambda t: -6.0 + 10.2 * t * t, 3.4, False, 2.4)

# ---------------------------------------------------------------- beards, lines, freckles. x = along the face (mm of the curved surface), y = height over the mouth
MARK_W, MARK_H = 212, 190
def grain(c, f, seed):
    """fine uneven spots, so that a beard is not one flat tone"""
    rng = np.random.default_rng(seed); h, w = c.x.shape; n = rng.random((h // f + 2, w // f + 2), np.float32); y, x = np.arange(h) / f, np.arange(w) / f; i, j = y.astype(int), x.astype(int); u, v = (y - i)[:, None], (x - j)[None]
    u, v = u * u * (3 - 2 * u), v * v * (3 - 2 * v); return (n[i][:, j] * (1 - u) + n[i + 1][:, j] * u) * (1 - v) + (n[i][:, j + 1] * (1 - u) + n[i + 1][:, j + 1] * u) * v
def beard(c, full):
    """where a beard grows: under a line from the sideburns over the cheeks to the corners of the mouth; not on the lips"""
    x = np.abs(c.x); hi = np.interp(x, [0, 16, 28, 36, 45, 58, 76, 95, 120, 146, 162, 212], [-11, -11, -8, 8, 14, 6, 4, 14, 36, 70, 128, 190] if full else [-8, -9, -6, 8, 14, 6, 4, 16, 38, 70, 126, 190])
    lo = np.interp(x, [0, 60, 110, 150, 176, 196, 212], [-112, -104, -78, -40, 4, 60, 100]); d = np.maximum(c.y - hi, lo - c.y); d = np.maximum(d, x - 203)
    m = np.maximum(np.maximum(c.y - np.interp(x, [0, 8, 28, 46, 60], [26, 25, 19, 6, -16]), np.interp(x, [0, 10, 30, 60], [8, 8, 3, 2]) - c.y), x - 50)      # moustache
    return d, m, c.disc(0, -2, 34, 10)
def mark(c, st):
    k = (1, 1, 1); top = np.clip((138 - c.y) / 26, 0, 1)                       # the strip before the ear runs out softly under the sideburn
    if st in ("stubble", "beard", "goatee", "moustache"):
        d, m, lip = beard(c, st == "beard"); g = 0.55 * grain(c, 5, 3) + 0.45 * grain(c, 11, 4)
        if st == "stubble":                                                  # a shade on the skin, not a colour of its own
            a = np.maximum(smooth(12, -22, d), smooth(6, -8, m)) * (1 - smooth(6, -4, lip)); c.put(np.zeros_like(c.x) - 9, k, a * top * (0.24 + 0.26 * g))
        if st == "beard":
            a = np.maximum(smooth(7, -9, d), smooth(4, -4, m)) * (1 - smooth(3, -3, lip)); c.put(np.zeros_like(c.x) - 9, np.repeat((0.74 + 0.5 * g)[..., None], 3, 2), a * top * (0.84 + 0.12 * g))
        if st == "moustache":
            a = smooth(3, -3, m) * (1 - smooth(3, -2, lip)); c.put(np.zeros_like(c.x) - 9, np.repeat((0.74 + 0.5 * g)[..., None], 3, 2), a * 0.90)
        if st == "goatee":
            x = np.abs(c.x); dd = np.maximum(np.maximum(c.y - np.interp(x, [0, 8, 10, 30, 46], [-11, -11, -22, -30, -44]), np.interp(x, [0, 46], [-112, -90]) - c.y), x - np.interp(c.y, [-112, -40, -14], [36, 42, 10]))
            a = np.maximum(smooth(4, -4, dd), smooth(3, -3, m)) * (1 - smooth(3, -2, lip)); c.put(np.zeros_like(c.x) - 9, np.repeat((0.74 + 0.5 * g)[..., None], 3, 2), a * (0.80 + 0.12 * g))
    L = (0.30, 0.12, 0.075)
    def ln(p, w, a, soft=5.0):
        for m in (1, -1): c.put(c.stroke([(x * m, y) for x, y in p], w), L, a, soft)
    if st in ("lines", "wrinkles"):
        b = 1.0 if st == "wrinkles" else 0.70
        ln([(32, 50), (40, 38), (45, 27)], [0.6, 2.2, 0.3], 0.26 * b, 6.0)                                # one short soft fold from the wing of the nose, open below
        ln([(34, 106), (52, 101), (74, 105)], [0.3, 1.3, 0.2], 0.30 * b); ln([(96, 129), (110, 125)], [1.2, 0.2], 0.34 * b, 3.5); ln([(97, 122), (112, 114)], [1.2, 0.2], 0.34 * b, 3.5)
        if st == "wrinkles":
            for y, w, a in ((214, 58, 0.22), (230, 46, 0.20)): c.put(c.stroke([(-w, y - 5), (-w * 0.3, y + 1), (w * 0.4, y + 1), (w, y - 5)], [0.2, 1.6, 1.6, 0.2]), L, a, 5)
            ln([(97, 135), (107, 137)], [1.0, 0.2], 0.28, 3.5); ln([(40, 98), (56, 92), (74, 95)], [0.3, 1.2, 0.2], 0.22); ln([(6, 184), (5, 173)], [1.0, 0.2], 0.20, 3.5)
            ln([(86, -22), (74, -52), (56, -70)], [0.4, 3.0, 0.4], 0.14, 9.0)                              # a softer jaw
    if st == "freckles":
        rng = np.random.default_rng(9)
        for _ in range(46):
            x, y = rng.uniform(-104, 104), rng.normal(82, 16); r = rng.uniform(1.2, 2.5)
            if abs(x) < 12 and y < 62: continue
            c.put(c.disc(x, y, r, r * 0.9), (0.42, 0.17, 0.08), rng.uniform(0.26, 0.5), 1.8)

# ---------------------------------------------------------------- prints: our own little pictures for shirts, white, tinted by the slot
def pic(c, st):
    W = (1, 1, 1)
    if st == "peak":                                                     # a mountain range with a low sun
        c.put(np.maximum(c.disc(26, 18, 34), 0 * c.x - 99), W, 0.92)
        a = c.poly([(-86, -46), (-34, 40), (-12, 8), (4, 24), (52, -46)]); c.put(a - 5, (0, 0, 0), 0.0)
        c.v[..., 3] *= np.clip(0.5 + (a - 6) / 1.5, 0, 1); c.put(a, W)
        c.v[..., 3] *= np.clip(0.5 + np.maximum(c.poly([(-34, 40), (-50, 14), (-40, 18), (-32, 8), (-24, 18), (-17, 15)]) + 0.0, -99) / 1.2, 0, 1)
        for y, w in ((-58, 70), (-70, 48), (-82, 22)): c.put(c.stroke([(-w - 8, y), (w - 10, y)], 3.2), W)
    if st == "arrows":                                                   # three slanted chevrons
        for i, a in enumerate((1.0, 0.78, 0.56)):
            x = -58 + i * 44; c.put(c.poly([(x - 14, -50), (x + 14, -50), (x + 50, 0), (x + 14, 50), (x - 14, 50), (x + 22, 0)]), W, a)
    if st == "wave":
        for i, y in enumerate((34, 8, -18, -44)):
            x = np.linspace(-84, 84, 25); c.put(c.stroke(list(zip(x, y + 11 * np.sin(x / 168 * 2 * np.pi * 1.5 + i * 0.9))), [1.5 + 6.0 * (1 - (q / 84) ** 2) for q in x], 4), W)
    if st == "seven":                                                    # a number, as on a team shirt, and a bar
        c.put(c.poly([(-42, 72), (44, 72), (44, 50), (4, -72), (-28, -72), (10, 46), (-42, 46)]), W); c.put(np.maximum(np.abs(c.x - 0) - 60, np.abs(c.y + 88) - 4), W, 0.0)
    if st == "star":
        c.put(c.poly([(np.sin(k * np.pi / 5) * (80 if k % 2 == 0 else 34), np.cos(k * np.pi / 5) * (80 if k % 2 == 0 else 34)) for k in range(10)]) - 3, W)
    if st == "leaf":
        a = np.maximum(np.hypot(c.x - 44, c.y) - 92, np.hypot(c.x + 44, c.y) - 92); R = np.radians(28)
        u, v = c.x * np.cos(R) + c.y * np.sin(R), -c.x * np.sin(R) + c.y * np.cos(R); a = np.maximum(np.hypot(u - 52, v) - 96, np.hypot(u + 52, v) - 96); rib = np.abs(u) - 2.6
        for k in (-40, -14, 12, 38): rib = np.minimum(rib, np.where(np.abs(u) < 34, np.abs(v - k - np.abs(u) * 0.62) - 2.0, 9))
        c.put(np.maximum(a, -rib), W); c.put(c.stroke([(0 + 36, -74), (0 + 52, -90)], 3.5), W, 0.0)
    if st == "stripe":
        for y, h, a in ((17, 13, 1.0), (-15, 5, 0.85)): c.put(np.maximum(np.abs(c.y - y) - h, np.abs(c.x) - 178), W, a)
    if st == "sun":
        c.put(c.disc(0, 4, 34), W)
        for k in range(12): e = k * np.pi / 6; c.put(c.stroke([(np.cos(e) * 48, 4 + np.sin(e) * 48), (np.cos(e) * (80 if k % 2 == 0 else 68), 4 + np.sin(e) * (80 if k % 2 == 0 else 68))], [5.5, 2.0]), W)

PICS = ("face", "mouth", "mark", "hair", "scalp")
HAIR, SCALP = ("hair", 1, 1, 0, 0), ("scalp", 1, 1, 0, 0)
# hair cut to stubble, painted on the skin: the head seen from above, spread out flat (the middle = the crown, the border = 160 degrees from it, up = the front)
SCALP_R = 160.0
BUZZ = [(0, 33), (18, 34.5), (32, 35), (42, 31), (49, 22), (57, 14), (64, -2), (70, -18), (78, -27), (87, -25), (97, -4), (108, -16), (124, -42), (145, -58), (165, -64), (180, -65)]
def scalp(c):
    r = np.hypot(c.x, c.y); el = 90 - r * SCALP_R; az = np.degrees(np.abs(np.arctan2(c.x, c.y))); d = (el - np.interp(az, [a for a, _ in BUZZ], [e for _, e in BUZZ])) * 2.8          # mm inside the hair line
    rng = np.random.default_rng(15); fine = rng.random((c.x.shape[0] // SS, c.x.shape[1] // SS), np.float32).repeat(SS, 0).repeat(SS, 1); g = 0.5 * grain(c, 18, 7) + 0.5 * grain(c, 40, 8); k = np.where(az > 100, 2.0, 1.0)
    a = smooth(-5.0 * k, 11.0 * k, d + 5 * (g - 0.5)); a = np.clip(a * 1.6 - 0.6 * fine * (1 - a) - 0.30 * fine, 0, 1) * (0.80 + 0.12 * g); c.put(np.zeros_like(c.x) - 9, (1, 1, 1), a * (r < 0.97))
def draw(folder):
    cv = Canvas(1024, 1024, 8, 16)
    for k, kind in enumerate(SHAPES):
        for i, e in enumerate(EYES):
            for layer in range(3): eye(cv.cell(i, k * 3 + layer, EYE_W, EYE_H), kind, e, layer)
    for k, kind in enumerate(SHAPES):                                  # the lowered lids in the two rows that were free: 12 cells (4 shapes x white, iris, lids) of 16
        for layer in range(3): n = k * 3 + layer; eye(cv.cell(n % 8, 14 + n // 8, EYE_W, EYE_H), kind, "low", layer)
    for k, kind in enumerate(BROW):
        for i, b in enumerate(BROWS): brow(cv.cell((k % 2) * 4 + i, 12 + k // 2, EYE_W, EYE_H), kind, b)
    cv.png(os.path.join(folder, "face.png"))
    cv = Canvas(1024, 960, 8, 10)
    for k, kind in enumerate(MOUTH):
        for i, m in enumerate(MOUTHS): mouth(cv.cell(i % 8, k * 2 + i // 8, MOUTH_W, MOUTH_H), kind, m)
    cv.png(os.path.join(folder, "mouth.png"))
    cv = Canvas(1024, 1024, 4, 4)
    for i, m in enumerate(MARKS): mark(Cell2(cv.cell(i % 4, i // 4, MARK_W, MARK_H)), m)
    for i, m in enumerate(PRINTS): pic(cv.cell(i % 4, 2 + i // 4, 100, 100), m)
    cv.png(os.path.join(folder, "mark.png"))
    cv = Canvas(512, 512, 1, 1); scalp(cv.cell(0, 0, 1.0, 1.0)); cv.png(os.path.join(folder, "scalp.png"))
    open(os.path.join(folder, "hair.png"), "wb").write(strands())
def strands(w=1024, h=256):
    """lines of hair: straight, fine and weak (6 % up and down); across = around a lock, down = along it; grey, tinted by the hair's colour"""
    rng = np.random.default_rng(77)
    def lane(step_):
        n = w // step_; v = rng.random(n + 1); v[-1] = v[0]; x = np.arange(w) / step_; i = x.astype(int); f = x - i; f = f * f * (3 - 2 * f); return lambda u: np.interp(u % w, np.arange(w), v[i % n] * (1 - f) + v[(i + 1) % n] * f)
    L = [(lane(3), 0.24), (lane(6), 0.30), (lane(13), 0.26), (lane(40), 0.20)]; y, x = np.mgrid[0:h, 0:w].astype(float); t = y / h
    g = sum(f(x) * k for f, k in L); g = np.clip((g - 0.5) * 1.5 + 0.5, 0, 1); px = (np.clip(0.88 + 0.12 * g, 0, 1) * 255 + 0.5).astype(np.uint8)
    rgb = np.repeat(px[..., None], 3, 2); raw = b"".join(b"\0" + rgb[k].tobytes() for k in range(h)); ch = lambda t_, d: struct.pack(">I", len(d)) + t_ + d + struct.pack(">I", zlib.crc32(t_ + d))
    return b"\x89PNG\r\n\x1a\n" + ch(b"IHDR", struct.pack(">IIBBBBB", w, h, 8, 2, 0, 0, 0)) + ch(b"IDAT", zlib.compress(raw, 9)) + ch(b"IEND", b"")
def Cell2(c):
    """marks are measured from the mouth: the cell's middle is 70 mm over it"""
    c.y = c.y + 70; return _Shift(c)
class _Shift(Cell):
    def __init__(s, c): s.__dict__ = c.__dict__
    def put(s, d, rgb, a=1.0, soft=None):
        y = s.y; s.y = y - 70; Cell.put(s, d, rgb, a, soft); s.y = y

# which cell a picture starts with, and its place: (texture, columns, rows, column, row)
def eye_cell(kind, layer, st):
    if st == "low": n = SHAPES.index(kind) * 3 + layer; return ("face", 8, 16, n % 8, 14 + n // 8)       # the one state that lives outside the EYES columns
    return ("face", 8, 16, EYES.index(st), SHAPES.index(kind) * 3 + layer)
def brow_cell(kind, st): k = BROW.index(kind); return ("face", 8, 16, (k % 2) * 4 + BROWS.index(st), 12 + k // 2)
def mouth_cell(kind, st): i = MOUTHS.index(st); return ("mouth", 8, 10, i % 8, MOUTH.index(kind) * 2 + i // 8)
def mark_cell(st): i = MARKS.index(st); return ("mark", 4, 4, i % 4, i // 4)
def print_cell(st): i = PRINTS.index(st); return ("mark", 4, 4, i % 4, 2 + i // 4)

if __name__ == "__main__":
    import sys; draw(sys.argv[1])

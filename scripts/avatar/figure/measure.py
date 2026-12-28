# Numbers read from pictures of the finished files (software renderer, the theme's camera): the light across a dark trouser leg, the eyes, how different
# the ten heads are, the shadow on the floor. python3 measure.py [path of the models with %s for the body]      exits 1 when a number is outside its limit
import sys, numpy as np, look, presets, check
PATH = sys.argv[1] if len(sys.argv) > 1 else look.HERE + "/out/avatar-%s.glb"; CAM = "fill=.68 feet=.21 dist=3.459 eye=.63"; BAD = []
L = lambda c: (c[..., :3].astype(float) * [.2126, .7152, .0722]).sum(-1)
def say(ok, text): print("  %s %s" % ("ok " if ok else "BAD", text)); (None if ok else BAD.append(text))
def pics(jobs): return [np.array(i) for i in look.render(jobs)]
F = {b: check.File(PATH % b) for b in "ab"}
def job(p, ex="", without=None):
    q = dict(p, outfit=[o for o in p["outfit"] if not without or not o.startswith(without)]); return "%s %s %s" % (presets.stands(q, PATH % p["body"]), CAM, ex)
def light():
    """across the trouser legs of a figure of 597 px in dark trousers: a dark core, both edges bright (the frames: core 15 to 25, edges 60 to 120)"""
    p = dict(presets.P[0], colors=dict(presets.P[0]["colors"], bottom="#1c2740", bottom2="#1c2740")); a = pics([job(p, "size=386x878")])[0]; C, A, B, W = [], [], [], []
    for y in range(500, 640, 6):
        r = a[y, :, 3] > 200; x = np.where(np.diff(np.r_[0, r.astype(int), 0]))[0].reshape(-1, 2)
        for x0, x1 in x:
            if x1 - x0 < 24: continue
            l = L(a[y - 1:y + 2, x0 + 1:x1 - 1].mean(0)); n = len(l); C.append(np.median(l[n * 3 // 8:n * 5 // 8])); A.append(l[:n // 4].max()); B.append(l[-(n // 4):].max()); W.append((l[n // 2:] > 2 * C[-1]).sum())
    c, l, r = (float(np.median(x)) for x in (C, A, B)); say(c < 30 and l >= 2.0 * c and r >= 3 * c, "dark trousers: core %.0f (below 30), left edge %.0f (%.1f times), right edge %.0f (%.1f times, %d px wide of a leg of about 75)" % (c, l, l / c, r, r / c, np.median(W)))
def eyes():
    """white: how much of an eye is lighter than the skin around it (head pictures); dark: is the box around an eye darker than the same box without the eyes, at 150 px"""
    J = []
    for p in presets.P:
        for w in (None, "eyes:"): J += [job(p, "size=97x221", w), job(dict(p, turn=0), "zoom=0,%.3f,0,%.3f size=1171x1171 floor=0" % (1.425 * presets.SIZE["height"][p["size"]["height"]], .5), w)]
    I = pics(J); worst, wh = (9, ""), (0, "")
    for k, p in enumerate(presets.P):
        s, b, s0, b0 = I[4 * k:4 * k + 4]; d = np.abs(b.astype(float) - b0).sum(-1) > 24; l, l0 = L(b), L(b0); w = (l > l0 + 10) & d; x = np.where(d)[1]; m = (x.min() + x.max()) / 2; v = w.sum() / d.sum(); wh = max(wh, (v, p["name"])); D = []
        for side in (d[:, :int(m)], d[:, int(m):]): pass
        q = np.abs(s.astype(float) - s0).sum(-1) > 12; ys, xs = np.where(q); m = (xs.min() + xs.max()) / 2
        for k_ in (xs < m, xs >= m): y0, y1, x0, x1 = ys[k_].min(), ys[k_].max() + 1, xs[k_].min(), xs[k_].max() + 1; D.append(L(s[y0:y1, x0:x1]).mean() / L(s0[y0:y1, x0:x1]).mean())
        worst = min(worst, (1 - max(D), p["name"])); print("    %-7s lighter than the skin: %4.1f %% of the eye; box at 150 px: %.2f and %.2f of the skin's brightness" % (p["name"], 100 * v, D[0], D[1]))
    say(wh[0] < .25, "white of the eye at most %.1f %% of it (%s)" % (100 * wh[0], wh[1])); say(worst[0] > 0, "at 150 px the box around an eye is darker than the skin there, at least by %.0f %% (%s)" % (100 * worst[0], worst[1]))
def chin(p, h):
    """the row of a picture of height h in which the chin lies"""
    f = F[p["body"]]; P = f.palette(p["idle"], p["phase"]); v = np.concatenate([f.skin(q, P) for q in f.M["skin:head"]]); z = {k: presets.SIZE[k][s] for k, s in p["size"].items()}; W = f.world(f.pose(p["idle"], p["phase"]))[f.name.index("head")]; v = W[:3, 3] + (v - W[:3, 3]) * z["head"]; v = v * [z["width"], z["height"], z["width"]]; c = v[v[:, 2] > v[:, 2].max() - .07]; H = f.lco["height"]; y = c[:, 1].min()
    return int(round(h * (1 - ((0.63 + (y / H - 0.63) * 1.02) * check.FILL + check.FEET))))
def heads():
    """how much the outlines of two of the ten cover each other: everything above the chin, as they stand and moved onto each other at the chin; and the legs"""
    I = [a[..., 3] > 110 for a in pics([job(p, "size=386x878 floor=0") for p in presets.P])]; C = [chin(p, 878) for p in presets.P]; iou = lambda a, b: (a & b).sum() / max(1, (a | b).sum()); pairs = [(i, j) for i in range(10) for j in range(i)]
    H = []
    for a, c in zip(I, C): b = a.copy(); b[c:] = False; H.append(b)
    mid = lambda b: int(round(np.where(b)[1].mean())); S = [np.roll(np.roll(b, 250 - c, 0), 193 - mid(b), 1) for b, c in zip(H, C)]
    u = [iou(H[i], H[j]) for i, j in pairs]; w = [iou(S[i], S[j]) for i, j in pairs]; g = [iou(*(np.where(np.arange(878)[:, None] >= 520, I[k], False) for k in (i, j))) for i, j in pairs]
    say(np.mean(u) < .75, "heads: mean overlap of two %.3f (below .75), biggest %.3f; moved onto each other at the chin: mean %.3f, biggest %.3f" % (np.mean(u), max(u), np.mean(w), max(w))); say(np.mean(g) < .75, "legs: mean overlap of two %.3f, biggest %.3f" % (np.mean(g), max(g)))
    print("    chin at row:", " ".join("%s %d" % (p["name"], c) for p, c in zip(presets.P, C)))
REF = dict(head=(.144, .161, .174, .194), widest=.216, shoulders=(.174, .211, .231, .241), neck=.064)      # look-04, in heights of the figure; read off, not taken over
def outline():
    """the head against the shoulders (the frames show a man: body a is held against them, b is slimmer on purpose): widths of the outline 12, 24, 36 and 48 px above the chin and 24, 36, 48 and 60 px below it, of a figure of 597 px in a T-shirt, in heights"""
    for b, hair in (("a", "hair:crop"), ("b", "hair:bun")):
        p = dict(presets.P[0], body=b, turn=0, phase=0.0, idle="idle", outfit=[hair, "top:tee", "bottom:jeans", "shoes:sneakers", "eyes:calm", "brows:straight", "mouth:plain"], shape={}); a = pics([job(p, "size=386x878 floor=0").replace("shape= ", "")])[0][..., 3] > 128; c = chin(p, 878); m = int(np.where(a[c - 40])[0].mean())
        def wide(y, only=False):
            r = a[y]; l = m
            while l > 0 and r[l - 1]: l -= 1
            k = m
            while k < len(r) - 1 and r[k + 1]: k += 1
            return (k - l + 1) / 597
        h = [wide(c - d) for d in (12, 24, 36, 48)]; s = [wide(c + d) for d in (24, 36, 48, 60)]; w = max(wide(y) for y in range(c - 110, c - 30)); n = min(wide(y) for y in range(c + 2, c + 24)); e = max(abs(x - y) for x, y in zip(h, REF["head"])); f = max(abs(x - y) for x, y in zip(s, REF["shoulders"]))
        say((b == "b" or e <= .022 and f <= .030) and abs(w - .21) <= .02 and s[3] / w < 1.2, "body %s: head %s (frames %s), widest %.3f (%.3f), shoulders %s (%s), neck %.3f (%.3f), shoulders to head %.2f (1.11)" % (b, " ".join("%.3f" % x for x in h), " ".join("%.3f" % x for x in REF["head"]), w, REF["widest"], " ".join("%.3f" % x for x in s), " ".join("%.3f" % x for x in REF["shoulders"]), n, REF["neck"], s[3] / w))
        hands = np.where(a[c + 60:c + 330].any(0))[0]; print("    outer hand to outer hand %.3f of the height (frames .33)" % ((hands.max() - hands.min() + 1) / 597))
def floor():
    """one soft disc under both feet (look-04 and others, in px of a figure of 597: centre 17 to the right, half width 153, 30 px past the left foot, 30 below the soles, 34 to 37 % darker)"""
    p = dict(presets.P[0], turn=0); a, b = pics([job(p, "size=386x878"), job(p, "size=386x878 floor=0")]); s = a[..., 3].astype(float) / 255; f = b[..., 3] > 128; ys, xs = np.where(f[600:]); sole = 600 + ys.max(); feet = np.where(f[sole - 26:sole + 1].any(0))[0]; m = (feet.min() + feet.max()) / 2
    r = np.where(f | (b[..., 3] > 0), 0, s); prof = r[sole - 40:].max(0); on = np.where(prof > .06)[0]; hw = (on.max() - on.min()) / 2; c = (on.max() + on.min()) / 2; low = np.where(r.max(1) > .06)[0].max() - sole; disc = float(np.median(r[sole - 4:sole + 5, feet.max() + 8:feet.max() + 26]))
    say(10 <= c - m <= 26 and 120 <= hw <= 185 and feet.min() - on.min() >= 22 and .28 <= disc <= .40, "floor: middle of the disc %+.0f px from the middle of the feet, half width %.0f, %d px past the left foot, %d past the right, %d below the soles; beside the right shoe %.0f %% darker, between the soles up to %.0f %%" % (c - m, hw, feet.min() - on.min(), on.max() - feet.max(), low, 100 * disc, 100 * r.max()))
if __name__ == "__main__":
    for n, f in (("light", light), ("eyes", eyes), ("heads", heads), ("outline", outline), ("floor", floor)): print(n); f()
    print("%d things are not as they should be%s" % (len(BAD), "" if not BAD else ":\n  " + "\n  ".join(BAD))); sys.exit(1 if BAD else 0)

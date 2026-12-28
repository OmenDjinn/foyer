# which frames of a clip slide: python3 slide.py a cheer shift ...
import sys; b, names = sys.argv[1], sys.argv[2:]; sys.argv = ["x"]
import check, numpy as np
f = check.File("out/build/avatar-%s.glb" % b)
for c in names:
    L = f.length(c); prev = None; ex = f.A[c].get("extras", {}); v = ex.get("speed", 0); dirn = np.array([1.0, 0, 0]) if ex.get("turn") == 90 else np.array([0, 0, 1.0])
    for i in range(int(round(L * 30)) + 1):
        P = f.palette(c, i / 30); x = {m: np.concatenate([f.skin(p, P) for p in f.M["shoes:sneakers"]]) for m in (1,)}[1]; s0 = np.concatenate([p["v"] for p in f.M["shoes:sneakers"]])[:, 0] > 0
        if prev is not None:
            o = []
            for side, nm in ((s0, "L"), (~s0, "R")):
                m = side & (x[:, 1] < 0.004) & (prev[:, 1] < 0.004)
                if m.any():
                    d = x[m] - prev[m]
                    if v and i / 30 > ex.get("from", -1) + 1 / 60: d = d + dirn * v / 30
                    q = np.quantile(np.hypot(d[:, 0], d[:, 2]), .98) * 1000; o.append("%s %.1f (%d pts)" % (nm, q, m.sum()) if q > 1.3 else "")
            o = [k for k in o if k]
            if o or x[:, 1].min() < -0.003: print(c, "%.3f" % (i / 30), " ".join(o), "low %.1f" % (1000 * x[:, 1].min()))
        prev = x

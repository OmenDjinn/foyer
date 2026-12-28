# how wide a picture every moment of a clip needs: python3 need.py a wave stretch ...     (the theme's is 0.44; 0.415 leaves room for a broad figure)
import sys; b, names = sys.argv[1], sys.argv[2:]; sys.argv = ["x"]
import check, numpy as np
f = check.File("out/build/avatar-%s.glb" % b); N = f.worn(["hair:crop", "top:jacket", "bottom:jeans", "shoes:boots", "eyes:calm", "brows:straight", "mouth:plain"]); H = f.lco["height"]; D = check.DIST * H
for c in names:
    L = f.length(c); o = []
    for i in range(int(round(L * 10)) + 1):
        P = f.palette(c, i / 10); x = np.concatenate([f.skin(p, P)[::3] for n in N for p in f.M[n]]); u = x[:, 0] * D / (D - x[:, 2]) / H * check.FILL * 2; o.append("%.1f:%.2f/%.2f" % (i / 10, -u.min(), u.max()))
    print(c, " ".join(o))

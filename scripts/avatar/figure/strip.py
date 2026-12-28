# film strips of clips for looking: python3 strip.py out.png <a|b> outfit frames WxH clip [clip ...]      (one row per clip)
import sys, os, look, grid, struct, json
def lengths(path):
    d = open(path, "rb").read(); n = struct.unpack_from("<I", d, 12)[0]; J = json.loads(d[20:20 + n])
    return {a["name"]: max(J["accessors"][s["input"]]["max"][0] for s in a["samplers"]) for a in J["animations"]}
def jobs(b, outfit, n, names, extra="", path=None):
    path = path or "%s/out/build/avatar-%s.glb" % (look.HERE, b); L = lengths(path); J = []
    for c in names:
        loop = c.split("-")[0] in ("idle", "walk", "run", "dance", "doze") or c == "sit"
        for k in range(n): t = L[c] * k / (n if loop else n - 1); J.append(grid.job("%s %s faces=1 clip=%s@%.3f %s##%s %.2f" % (b, outfit, c, min(t, L[c] - 0.001), extra, c, t)).replace(" ##", "##"))
    return J
if __name__ == "__main__":
    w, h = sys.argv[5].split("x"); J = jobs(sys.argv[2], sys.argv[3], int(sys.argv[4]), sys.argv[6:]); s = look.sheet(sys.argv[1], int(sys.argv[4]), (int(w), int(h)), J); print(sys.argv[1], s.size)

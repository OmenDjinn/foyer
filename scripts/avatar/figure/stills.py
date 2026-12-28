# Pictures the theme's scenes can use, with transparent ground, seen by the theme's camera. python3 stills.py [stills] [film]
#   stills/<preset>-<body|head|back>-<height>.png    body and back 0.44 as wide as tall, head square without floor; heights 585, 878, 1171 (720p, 1080p, 1440p)
#   stills/outline-body-<height>.png                 the resting default figure in one dark colour (with its shadow); outline-b-... the second body
#   stills/film/<preset>-<clip>/0000.png             30 pictures a second, 878 high
# Every figure stands in its own clip, at its own moment, turned and sized as presets.json says.
# Links for the theme's rig, whose figures are called preset:1 ... preset:10 and me: preset-<n>-... and me-... point to the files above.
import os, sys, shutil, subprocess, presets
H = presets.H; R = os.path.join(H, "render"); OUT = os.path.join(H, "stills"); D = os.path.join(H, "out")
HEIGHTS = (585, 878, 1171); CAM = "fill=.68 feet=.21 dist=3.459 eye=.63"; OUTLINE = "#061a22"
import json, struct
def ext(b): d = open("%s/avatar-%s.glb" % (D, b), "rb").read(); n = struct.unpack_from("<I", d, 12)[0]; J = json.loads(d[20:20 + n]); return J["extensions"]["LCO_avatar"], {a["name"]: max(J["accessors"][s["input"]]["max"][0] for s in a["samplers"]) for a in J["animations"]}
def batch(jobs, threads=2):
    l = os.path.join(H, "out", "list.txt"); open(l, "w").write("\n".join("%s soft=%d out=%s" % (j, threads, p) for j, p in jobs) + "\n")
    subprocess.run(["nice", "-n", "19", os.path.join(R, "target/release/avatar-render"), "batch", l], cwd=R, check=True, stdout=subprocess.DEVNULL); os.remove(l)
def size(h): return "size=%dx%d" % (round(h * 0.44), h)
def stills():
    E = {b: ext(b)[0] for b in "ab"}; J = []
    for f in os.listdir(OUT) if os.path.isdir(OUT) else []:
        if f.endswith(".png"): os.remove(os.path.join(OUT, f))
    os.makedirs(OUT, exist_ok=True)
    for p in presets.P:
        j = presets.stands(p, "%s/avatar-%s.glb" % (D, p["body"])); hh = E[p["body"]]["height"] * presets.SIZE["height"][p["size"]["height"]]; hd = presets.SIZE["head"][p["size"]["head"]]
        for h in HEIGHTS:
            J.append(("%s %s %s" % (j, CAM, size(h)), "%s/%s-body-%d.png" % (OUT, p["name"], h))); J.append(("%s %s %s" % (presets.stands(dict(p, turn=p["turn"] + 180), "%s/avatar-%s.glb" % (D, p["body"])), CAM, size(h)), "%s/%s-back-%d.png" % (OUT, p["name"], h)))
            J.append(("%s zoom=0,%.4f,0,%.4f feet=-9 floor=0 size=%dx%d" % (j, 0.848 * hh, 0.41 * hh * hd, h, h), "%s/%s-head-%d.png" % (OUT, p["name"], h)))
    for b, n in (("a", "outline"), ("b", "outline-b")):
        for h in HEIGHTS: J.append(("model=%s/avatar-%s.glb outfit=%s clip=idle@0 flat=%s %s %s" % (D, b, E[b]["default"], OUTLINE, CAM, size(h)), "%s/%s-body-%d.png" % (OUT, n, h)))
    batch(J); print("stills", len(J))
    for k, p in enumerate(presets.P):
        for v in ("body", "head", "back"):
            for h in HEIGHTS:
                for n in ["preset-%d" % (k + 1)] + (["me"] if k == 0 else []):
                    l = "%s/%s-%s-%d.png" % (OUT, n, v, h)
                    if os.path.lexists(l): os.remove(l)
                    os.symlink("%s-%s-%d.png" % (p["name"], v, h), l)
def film(who=presets.P[0]["name"], clips=("idle", "look-round", "run", "arrive", "leave"), h=878):
    p = [q for q in presets.P if q["name"] == who][0]; L = ext(p["body"])[1]; J = []; shutil.rmtree(os.path.join(OUT, "film"), ignore_errors=True)
    for c in clips:
        d = os.path.join(OUT, "film", "%s-%s" % (who, c)); os.makedirs(d); n = int(round(L[c] * 30)); n = n if c in ("idle", "run") else n + 1
        for i in range(n): J.append(("%s faces=1 clip=%s@%.4f %s %s" % (presets.job(p, "%s/avatar-%s.glb" % (D, p["body"])), c, min(i / 30, L[c]), CAM, size(h)), "%s/%04d.png" % (d, i)))
    batch(J); print("film", len(J))
if __name__ == "__main__":
    w = sys.argv[1:] or ["stills", "film"]
    if "stills" in w: stills()
    if "film" in w: film()

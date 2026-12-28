# a grid of outfits for looking: python3 grid.py out.png cols WxH [yaw=..] [zoom=..] -- "a hair:crop,top:tee,... [color.x=#..] [expr=..] [clip=..]" ...
import sys, os, look
F = "eyes:%s,brows:%s,mouth:%s"
def job(spec, extra=""):
    w = spec.split(); b, o = w[0], w[1]
    if "eyes:" not in o: o += ",eyes:" + ("calm" if b == "a" else "bright")
    if "brows:" not in o: o += ",brows:" + ("straight" if b == "a" else "arched")
    if "mouth:" not in o: o += ",mouth:" + ("plain" if b == "a" else "full")
    r = " ".join(w[2:]); clip = "" if "clip=" in r else " clip=idle"
    return "model=%s/out/build/avatar-%s.glb outfit=%s%s fill=.84 feet=.09 dist=3.46 %s %s" % (look.HERE, b, o, clip, extra, r)
if __name__ == "__main__":
    i = sys.argv.index("--"); w, h = sys.argv[3].split("x"); x = " ".join(sys.argv[4:i])
    s = look.sheet(sys.argv[1], int(sys.argv[2]), (int(w), int(h)), [job(j, x) for j in sys.argv[i + 1:]]); print(sys.argv[1], s.size)

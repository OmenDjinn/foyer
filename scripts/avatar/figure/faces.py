# every expression on one head, every eye, brow, mouth and mark: python3 faces.py out.png [a|b]
import sys, look, grid
b = sys.argv[2] if len(sys.argv) > 2 else "a"; J = []
Z = "zoom=0.03,1.43,0,0.50 hair"
def j(o, ex, label): J.append(grid.job("%s hair:%s,top:tee,bottom:jeans,shoes:sneakers,%s zoom=0.03,1.45,0,0.54 color.brows=#2e1c12 expr=%s" % (b, "crop" if b == "a" else "tail", o, ex)) + "##" + label)
base = "eyes:calm,brows:straight,mouth:plain" if b == "a" else "eyes:bright,brows:arched,mouth:full"
for e in ("smile", "soft", "grin", "teeth", "laugh", "smirk", "cool", "wink", "think", "yawn", "wow", "flat", "happy", "angry", "sad", "relaxed", "surprised", "blink", "aa", "oh"): j(base, e, e)
for k in ("calm", "bright", "narrow", "soft"): j("eyes:%s,brows:straight,mouth:plain" % k, "smile", "eyes " + k)
for k in ("straight", "arched", "bushy", "slim"): j("eyes:calm,brows:%s,mouth:plain" % k, "smile", "brows " + k)
for k in ("plain", "full", "wide"): j("eyes:calm,brows:straight,mouth:%s" % k, "grin", "mouth " + k)
for k in ("stubble", "beard", "goatee", "moustache", "lines", "wrinkles", "freckles"): j(base + ",mark:" + k, "smile", k)
print(look.sheet(sys.argv[1], 10, (190, 200), J).size)

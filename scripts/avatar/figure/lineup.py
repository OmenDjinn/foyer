# the ten presets side by side: python3 lineup.py out.png WxH [cols] [model=<path with %s for the body>] [extra renderer arguments]
import sys, look, presets
w, h = sys.argv[2].split("x"); cols = int(sys.argv[3]) if len(sys.argv) > 3 else 5; M = [a[6:] for a in sys.argv[4:] if a.startswith("model=")]; ex = " ".join(a for a in sys.argv[4:] if not a.startswith("model="))
J = [presets.stands(p, (M[0] if M else look.HERE + "/out/avatar-%s.glb") % p["body"]) + " fill=.80 feet=.09 dist=3.46 eye=.63 " + ex for p in presets.P]
print(look.sheet(sys.argv[1], cols, (int(w), int(h)), J).size)

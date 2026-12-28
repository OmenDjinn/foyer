# close-ups of all hair styles on both heads: python3 heads.py out.png [style ...]
import sys, look, grid
ST = sys.argv[2:] or ["crop", "messy", "part", "sweep", "buzz", "curls", "pixie", "bob", "long", "tail", "bun", "puffs"]
J = []
for h in ST:
    for y in (0, -40, -90, 170): J.append(grid.job("%s hair:%s,top:tee,bottom:jeans,shoes:sneakers zoom=0.03,1.47,0,0.60 yaw=%d" % ("b" if h in ("pixie", "bob", "long", "tail", "bun", "puffs") else "a", h, y)))
s = look.sheet(sys.argv[1], 8, (240, 250), J); print(s.size)

# the ten presets in two depths, five in front and five behind (places of the memo's 3.10), 1920x1080, on the stage pictures of the art
# task when they are there, else on a plain stage. python3 lineup_show.py out.png [directory with avatar-a.glb and avatar-b.glb]
import sys, os, look, presets
from PIL import Image
D = sys.argv[2] if len(sys.argv) > 2 else look.HERE + "/out"; K = 1.5; W, H = 1920, 1080
ART = os.path.join(look.HERE, "..", "art", "out", "assets")
try: st = Image.open(ART + "/sky.png").convert("RGBA").resize((W, H), Image.BICUBIC); st.alpha_composite(Image.open(ART + "/floor.png").convert("RGBA").resize((W, H), Image.BICUBIC))
except OSError: st = look.stage(W, H, .50).convert("RGBA")
FRONT = [(237, 573), (419, 590), (597, 600), (779, 590), (952, 573)]; BACK = [(328, 528), (509, 545), (685, 552), (864, 545), (1048, 528)]
JB, JF = [], []
for k, (x, y) in enumerate(BACK): JB.append((presets.P[5 + k], x, y, 265))
for k, (x, y) in enumerate(FRONT): JF.append((presets.P[k], x, y, 360))
def draw(L):
    jobs = []
    for p, x, y, tall in L: h = round(tall * K / .68); w = round(h * 0.62); jobs.append(presets.stands(p, "%s/avatar-%s.glb" % (D, p["body"])) + " fill=.68 feet=.21 dist=3.459 eye=.63 size=%dx%d" % (w, h))
    for (p, x, y, tall), im in zip(L, look.render(jobs)): w, h = im.size; st.alpha_composite(im, (round(x * K - w / 2), round(y * K - h * .79)))
draw(JB); draw(JF); st.convert("RGB").save(sys.argv[1]); print(sys.argv[1])

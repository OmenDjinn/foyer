# Quick looks while working: draws pictures with the renderer's software path and puts them side by side on a plain stage.
# python3 look.py out.png cols WxH "model=... clip=... yaw=..." "..."      (text after ## in a job is its label)
import subprocess, os, sys, tempfile
from PIL import Image, ImageDraw, ImageFont
HERE = os.path.dirname(os.path.abspath(__file__)); R = os.path.join(HERE, "render")
def stage(w, h, hor=.60):
    im = Image.new("RGB", (1, h))
    for y in range(h):
        hy = h * hor
        if y < hy: k = y / hy; c = (int(118 + 74 * k), int(150 + 52 * k), int(112 + 90 * k))
        else: k = (y - hy) / max(1, h - hy); c = (int(178 - 46 * k), int(182 - 46 * k), int(187 - 46 * k))
        im.putpixel((0, y), c)
    return im.resize((w, h))
def render(jobs, threads=2):
    with tempfile.TemporaryDirectory(dir=os.path.join(HERE, "out")) as d:
        ps = [os.path.join(d, "%04d.png" % i) for i in range(len(jobs))]
        open(os.path.join(d, "list.txt"), "w").write("\n".join("%s soft=%d out=%s" % (j, threads, p) for j, p in zip(jobs, ps)) + "\n")
        subprocess.run(["nice", "-n", "19", os.path.join(R, "target/release/avatar-render"), "batch", os.path.join(d, "list.txt")], cwd=R, check=True, stdout=subprocess.DEVNULL)
        return [Image.open(p).convert("RGBA").copy() for p in ps]
def sheet(out, cols, size, jobs, hor=.60, bg=None):
    w, h = size; labels = [j.split("##", 1)[1] if "##" in j else "" for j in jobs]
    ims = render([j.split("##", 1)[0] + " size=%dx%d" % size for j in jobs]); rows = -(-len(ims) // cols)
    st = bg or stage(w, h, hor); sh = Image.new("RGB", (w * cols, h * rows)); d = ImageDraw.Draw(sh); f = ImageFont.load_default(size=14)
    for k, im in enumerate(ims):
        x, y = k % cols * w, k // cols * h; t = st.copy(); t.paste(im, (0, 0), im); sh.paste(t, (x, y))
        if labels[k]: d.text((x + 6, y + 4), labels[k], fill=(16, 26, 18), font=f)
    sh.save(out); return sh
if __name__ == "__main__":
    w, h = sys.argv[3].split("x"); s = sheet(sys.argv[1], int(sys.argv[2]), (int(w), int(h)), sys.argv[4:]); print(sys.argv[1], s.size)

#!/usr/bin/env python3
"""The report of tests/bench/nxe-mem-probe.sh (phase perf spec 8.4).

    python3 -I tests/bench/mem/report.py RUN            the report of one run (also written to RUN/report.txt)
    python3 -I tests/bench/mem/report.py RUN RUN...     the runs side by side, MB at each checkpoint

RUN is an nxe-mem-probe.sh output folder (meta.txt, and run.png.d/ with what probe-inner.sh wrote). Numbers are MB
(1 MB = 1024 * 1024 bytes). Other work on the machine can push the app's anonymous pages into swap (zram here), so
a resident number can fall without anything being freed: the anonymous columns count resident plus swapped pages.
Per checkpoint (settled, library, scrolled, idle60):
  rss        VmRSS of /proc/PID/status (resident only)
  swap       VmSwap (the app's pages in swap)
  anon+sw    RssAnon + VmSwap: the app's anonymous memory, wherever it is
  file shmem RssFile, RssShmem (file pages can be dropped under memory pressure and read again)
  heap       the [heap] mapping (glibc's main arena), resident + swapped
  anon_maps  the other anonymous mappings (glibc's thread arenas, large allocations, driver memory), resident + swapped
  gpu        mappings of /dev/nvidia*, /dev/dri/*, the NVIDIA, EGL, GL, Vulkan and gbm libraries and the driver's
             memfd (resident + swapped)
  binary     the lutris-console executable's own pages
  libs       every other file mapping (libraries, fonts, ...)
"""
import os
import re
import subprocess
import sys

CHECKPOINTS = ("settled", "library", "scrolled", "idle60")
GPU = re.compile(
    r"^/dev/(nvidia|dri/)|libnvidia-|libEGL|libGLX|libGLdispatch|libGL\.|libOpenGL|libvulkan|libgbm|"
    r"nvidia_icd|/memfd:/\.gl|libdrm|libcuda|libnvcuvid|nvidia"
)
MB = 1024.0  # kB per MB


def read(path, default=""):
    try:
        with open(path, encoding="utf-8", errors="replace") as f:
            return f.read()
    except OSError:
        return default


def kv_kb(text):
    out = {}
    for line in text.splitlines():
        m = re.match(r"^(\w+):\s+(\d+) kB", line)
        if m:
            out[m.group(1)] = int(m.group(2))
    return out


def maps(path):
    """(rss, pss, anonymous, swap, name) per mapping name, kB."""
    rows = []
    for line in read(path).splitlines():
        parts = line.split("\t", 4)
        if len(parts) == 5:
            rows.append((int(parts[0]), int(parts[1]), int(parts[2]), int(parts[3]), parts[4]))
    return rows


def classify(name, binary):
    if name == "[heap]":
        return "heap"
    if name == "[anon]" or name.startswith("[anon:"):
        return "anon_maps"
    if name in ("[stack]", "[vdso]", "[vvar]", "[vsyscall]", "[vvar_vclock]") or name.startswith("[stack"):
        return "stack"
    if GPU.search(name):
        return "gpu"
    if binary and os.path.basename(name.split(" ")[0]) == binary:
        return "binary"
    return "libs"


def checkpoint(d, name, binary):
    cp = os.path.join(d, name)
    if not os.path.isdir(cp):
        return None
    st = kv_kb(read(os.path.join(cp, "status.txt")))
    ro = kv_kb(read(os.path.join(cp, "smaps_rollup.txt")))
    swap = st.get("VmSwap", 0)
    out = {
        "rss": st.get("VmRSS"),
        "swap": swap,
        "anon+sw": (st["RssAnon"] + swap) if "RssAnon" in st else None,
        "file": st.get("RssFile"),
        "shmem": st.get("RssShmem"),
        "shared": (ro.get("Shared_Clean", 0) + ro.get("Shared_Dirty", 0)) if ro else None,
        "heap": 0, "anon_maps": 0, "gpu": 0, "binary": 0, "libs": 0, "stack": 0,
    }
    gpu_rows = []
    for rss, _pss, _anon, sw, nm in maps(os.path.join(cp, "maps.tsv")):
        c = classify(nm, binary)
        out[c] += rss + sw
        if c == "gpu":
            gpu_rows.append((rss + sw, nm))
    out["threads"] = len(read(os.path.join(cp, "threads.txt")).splitlines())
    out["gpu_top"] = sorted(gpu_rows, reverse=True)[:6]
    return out


def script_lines(d):
    res = read(os.path.join(d, "run.script.result")) or read(os.path.join(d, "run.script.result.partial"))
    return [l for l in res.splitlines() if l.strip()]


def trims(d):
    # lines of crates/lco-ui/src/images.rs: "heap trim: rss A MB -> B MB in N ms"
    out = []
    for line in read(os.path.join(d, "app.log")).splitlines():
        m = re.search(r"heap trim: rss (\d+) MB -> (\d+) MB in (\d+(?:\.\d+)?) ms", line)
        if m:
            out.append((int(m.group(1)), int(m.group(2)), float(m.group(3))))
    return out


def renderer(d):
    # the script's `boot report` line names the renderer the app runs with
    for line in script_lines(d):
        m = re.search(r"boot report: (.*)", line)
        if m:
            return m.group(1)[:160]
    return "not reported"


def run_dir(run):
    return os.path.join(run, "run.png.d")


def meta(run):
    out = {}
    for line in read(os.path.join(run, "meta.txt")).splitlines():
        if "=" in line:
            k, v = line.split("=", 1)
            out[k.strip()] = v.strip()
    return out


# Causes of heaptrack's peak: each allocation stack goes to the cause of the frame nearest the
# allocation that names one (first match in this order); the rest is "other".
CAUSES = [
    ("rendering: Skia and the item renderer's caches",
     re.compile(r"\bSk[A-Z]|\bGr[A-Z]|skia|\((item_rendering|itemrenderer|partial_renderer|cached_image)\.rs\)")),
    ("decoded covers (images.rs decode)", re.compile(r"\bdecode\b.*\(images\.rs\)|decode::to_pixels")),
    ("heroes, posters, the loader (images.rs)", re.compile(r"\(images\.rs\)")),
    ("generated placeholder tiles (api/media.rs)", re.compile(r"variant_pixels|generated_tile")),
    ("theme instances: Slint interpreter repeaters, bindings",
     re.compile(r"\((repeater|instance|bindings|dynamic_item_tree|eval|eval_layout)\.rs\)")),
    ("rows and models (api/, hub)", re.compile(r"\((fill|keyed|value|mirror|host|hub|hub_[a-z_]+|lazy|models|viewwork|art)\.rs\)")),
    ("theme compile (Slint compiler)",
     re.compile(r"i_slint_compiler|\((object_tree|typeloader|parser|lookup|typeregister|expression_tree)\.rs\)|\(passes/")),
    ("library and state data (lco-core, lco-state)", re.compile(r"\((library|db|store|state|identity|query)\.rs\)")),
    ("fonts and text", re.compile(r"parley|fontique|swash|skrifa|font", re.I)),
    ("wgpu, Vulkan, EGL", re.compile(r"wgpu|vulkan|vk[A-Z]|egl|ash::", re.I)),
]


def heaptrack_files(d):
    """heaptrack-peaks.txt (heaptrack_print's top peak sites) and heaptrack-causes.txt (the peak by cause, from
    heaptrack_print's per-stack peak costs, streamed: the stack file itself would be gigabytes)."""
    data = os.path.join(d, "heaptrack.zst")
    if not os.path.exists(data):
        return None
    peaks = os.path.join(d, "heaptrack-peaks.txt")
    if not os.path.exists(peaks):
        with open(peaks, "w", encoding="utf-8") as f:
            subprocess.run(
                ["heaptrack_print", "-f", data, "-p", "1", "-a", "0", "-T", "0", "-n", "15", "-s", "10"],
                stdout=f, stderr=subprocess.STDOUT, check=False,
            )
    causes = os.path.join(d, "heaptrack-causes.txt")
    if not os.path.exists(causes):
        tot, total = {}, 0
        with subprocess.Popen(
            ["heaptrack_print", "-f", data, "-p", "0", "-a", "0", "-T", "0",
             "--flamegraph-cost-type", "peak", "-F", "/dev/stdout"],
            stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, text=True, errors="replace",
        ) as pr:
            for line in pr.stdout:
                line = line.rstrip("\n")
                i = line.rfind(" ")
                if i < 0 or not line[i + 1:].isdigit():
                    continue
                cost = int(line[i + 1:])
                total += cost
                hit = "other"
                for frame in reversed(line[:i].split(";")):
                    hit = next((name for name, rx in CAUSES if rx.search(frame)), None)
                    if hit:
                        break
                hit = hit or "other"
                tot[hit] = tot.get(hit, 0) + cost
        with open(causes, "w", encoding="utf-8") as f:
            f.write(f"heaptrack peak by cause: {total / 2**20:.1f} MiB in all (the heap only: no file pages, no "
                    "driver mappings; the frame nearest the allocation decides)\n")
            for name, cost in sorted(tot.items(), key=lambda kv: -kv[1]):
                f.write(f"{cost / 2**20:8.1f} MiB  {name}\n")
    return peaks, causes


def mb(v):
    return "-" if v is None else f"{v / MB:.0f}"


def one(run):
    d = run_dir(run)
    m = meta(run)
    binary = os.path.basename(m.get("binary", "lutris-console"))
    lines = [f"nxe-mem-probe run {m.get('label', os.path.basename(run))}"]
    for k in ("binary", "version", "env", "covers", "downs", "heaptrack", "load_start", "load_end", "started", "ended"):
        if k in m:
            lines.append(f"  {k}: {m[k]}")
    lines.append(f"  renderer: {renderer(d)}")
    cols = ("rss", "swap", "anon+sw", "file", "shmem", "heap", "anon_maps", "gpu", "binary", "libs")
    lines.append("")
    lines.append("MB          " + " ".join(f"{c:>9}" for c in cols) + "   threads")
    cps = {}
    for name in CHECKPOINTS:
        c = checkpoint(d, name, binary)
        cps[name] = c
        if c is None:
            lines.append(f"{name:<12}not sampled")
            continue
        lines.append(f"{name:<12}" + " ".join(f"{mb(c[k]):>9}" for k in cols) + f"   {c['threads']:>7}")
    base = cps.get("settled")
    for name in ("library", "scrolled", "idle60"):
        c = cps.get(name)
        if base and c:
            lines.append(
                f"{name + ' - settled':<22}"
                + " ".join(f"{k} {(c[k] - base[k]) / MB:+.0f}" for k in ("rss", "anon+sw", "heap", "anon_maps", "gpu", "file"))
            )
    lines.append("")
    sc = cps.get("scrolled")
    if sc and sc["gpu_top"]:
        lines.append("GPU mappings at scrolled (MB): " + ", ".join(f"{os.path.basename(n)} {r / MB:.1f}" for r, n in sc["gpu_top"]))
    t = trims(d)
    if t:
        freed = sum(a - b for a, b, _ in t)
        lines.append(f"heap trims: {len(t)}, {freed} MB handed back in all, longest {max(x[2] for x in t):.1f} ms")
    else:
        lines.append("heap trims: none logged")
    proc = [l.split() for l in read(os.path.join(d, "proc.tsv")).splitlines() if len(l.split()) >= 3]
    if proc:
        peak = max(int(p[2]) for p in proc)
        line = f"peak VmRSS over the run: {peak / MB:.0f} MB ({len(proc)} samples)"
        full = [p for p in proc if len(p) >= 7]
        if full:
            peak_fp = max(int(p[3]) + int(p[6]) for p in full)
            line += f"; peak RssAnon + VmSwap {peak_fp / MB:.0f} MB; most in swap {max(int(p[6]) for p in full) / MB:.0f} MB"
        lines.append(line)
    pressure = read(os.path.join(d, "scrolled", "meminfo.txt"))
    m = re.search(r"^some avg10=\S+ avg60=(\S+) avg300=(\S+)", pressure, re.M)
    if m:
        lines.append(f"memory pressure at scrolled (PSI some): avg60 {m.group(1)}, avg300 {m.group(2)}")
    sl = script_lines(d)
    fails = [l for l in sl if l.startswith("FAIL")]
    lines.append(f"script: {len(sl) - len(fails)} PASS, {len(fails)} FAIL; app exit {read(os.path.join(d, 'app.rc')).strip() or 'none'}")
    for l in sl:
        if l.startswith("FAIL") or "cpu " in l or "selection-same" in l:
            lines.append("  " + l)
    hp = heaptrack_files(d)
    if hp:
        lines.append(f"heaptrack: top peak allocation sites in {hp[0]}")
        lines.extend("  " + l for l in read(hp[1]).splitlines())
    complete = all(cps.get(n) for n in CHECKPOINTS) and not fails and read(os.path.join(d, "app.rc")).strip() == "0"
    lines.append("RESULT " + ("complete" if complete else "INCOMPLETE"))
    text = "\n".join(lines) + "\n"
    with open(os.path.join(run, "report.txt"), "w", encoding="utf-8") as f:
        f.write(text)
    return text, complete


def many(runs):
    head = f"{'run':<24}" + "".join(f"{n:>10}" for n in CHECKPOINTS) + f"{'scr-set':>9}{'anon@scr':>10}{'heap@scr':>10}{'amap@scr':>10}{'gpu@scr':>9}"
    out = [
        "MB at each checkpoint: RssAnon + VmSwap (the app's anonymous memory, resident or swapped);",
        "scr-set = scrolled - settled; the last four at scrolled (anon+swap, [heap], other anonymous, GPU mappings)",
        head,
    ]
    for run in runs:
        d = run_dir(run)
        binary = os.path.basename(meta(run).get("binary", "lutris-console"))
        cps = {n: checkpoint(d, n, binary) for n in CHECKPOINTS}
        row = f"{os.path.basename(os.path.normpath(run)):<24}"
        row += "".join(f"{mb(cps[n]['anon+sw']) if cps[n] else '-':>10}" for n in CHECKPOINTS)
        s, c = cps.get("settled"), cps.get("scrolled")
        row += f"{(c['anon+sw'] - s['anon+sw']) / MB:>+9.0f}" if s and c else f"{'-':>9}"
        row += "".join(f"{mb(c[k]) if c else '-':>10}" for k in ("anon+sw", "heap", "anon_maps"))
        row += f"{mb(c['gpu']) if c else '-':>9}"
        out.append(row)
    return "\n".join(out) + "\n"


def main():
    runs = sys.argv[1:]
    if not runs:
        print(__doc__)
        return 2
    if len(runs) == 1:
        text, complete = one(runs[0])
        sys.stdout.write(text)
        return 0 if complete else 1
    sys.stdout.write(many(runs))
    return 0


if __name__ == "__main__":
    sys.exit(main())

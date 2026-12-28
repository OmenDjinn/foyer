#!/usr/bin/env python3
"""The figures of tests/bench/nxe-baseline.sh (one-host stage 0, P5; research/one-host-routes.md).

    baseline.py show RUN...                       the figures of finished nxe-mem-probe.sh runs
    baseline.py write OUT META RUN...             writes the baseline file OUT (META: "key = value" lines to keep)
    baseline.py compare BASELINE [--base RUN...] --new RUN... [--warn TEXT]...
                                                  the new runs against the baseline (see "The verdict" below)

RUN is a target/bench/mem/<label> folder of tests/bench/nxe-mem-probe.sh, run with NXE_FRAMES=1. The figures:
  anon_<checkpoint>  RssAnon + VmSwap of the console at settled (16 s), library (50 s), scrolled (84 s) and
                     idle60 (146 s), MB
  peak_anon          the highest RssAnon + VmSwap of the 300 samples over the run, MB
  kids_anon          the most RssAnon + VmSwap that the console's child processes held together at a checkpoint, MB
                     (children.tsv of tests/bench/mem/probe-inner.sh; runs from before 2026-12-14 evening have none)
  rss_<checkpoint>, peak_rss   VmRSS at the same moments, MB (shown, not judged: file pages come and go)
  compile            the theme compile at start-up, ms (shown)
  frame_p95          the costliest frame of a typical half second of the walk: the 95th percentile of the half-second
                     windows' costliest frames, from WALK_FROM s after start-up, ms. Cost is the render pass only:
                     BeforeRendering to AfterRendering on the UI thread (crates/lco-nxe/src/lib.rs, NXE_FRAMES)
  frame_mean         the mean frame cost over the walk, ms
  frame_worst        the costliest single frame of the walk, ms. One extreme per run: it moves by about 2 ms between
                     runs of one build, so it cannot show a 0.5 ms change; frame_p95 stands for "the worst frame"
  gap_p95, gap_max   the time from one frame to the next (everything the UI thread does, not only drawing): the 95th
                     percentile of the windows' longest gaps, and the longest gap of the walk, ms
  gaps_over_25       frames of the walk that came more than 25 ms after the one before (60 Hz: two missed vsyncs)
  start_worst        the costliest frame before the walk (start-up: theme compile, first pictures), ms (shown)

The verdict. A side's figure is the mean of its runs; the change is new minus baseline, before any rounding.
  gate   the stage 1 kill gate as agreed: every anon_* figure and peak_anon +20 MB, and frame_p95 +0.5 ms (the plan's
         "worst frame", changed to p95 with the user's OK on 2026-12-14; see frame_worst)
  watch  added by the 2026-12-14 review, not part of the gate: kids_anon +20 MB, frame_mean +0.1 ms,
         frame_worst +2 ms, gap_p95 +2 ms, gap_max +10 ms, gaps_over_25 +3. Shown as WATCH; they never change the
         exit code
A change above its limit is OVER (gate) or WATCH. +/- is the 95 % noise band of the change (Welch t, from the spread of
each side's runs). "unsure" marks a gated figure whose change is closer to the limit than that band: the verdict on it
could go either way, and more runs narrow the band (about 1/sqrt(runs)). A figure that went DOWN by more than its limit
is named too: a drop can mean that something stopped loading (avatars, pictures).
With --base (the baseline's own binary measured again in the same sitting, taking turns with the new one) the new runs
are judged against those. Without it, against the runs saved in BASELINE, from another sitting: the machine may have
changed since (driver, kernel, other programs), so every limit is doubled, and a result within them is INCONCLUSIVE,
never ok.
Pictures (with --base only). The walk is the same each run, so each checkpoint's screenshot (run.png.d/<name>.png) of
a new run should match the baseline's first run. A checkpoint whose share of differing pixels (any channel off by more
than 16) is over PICTURE_LIMIT % is named under PICTURES DIFFER, unless the baseline's own runs already differ that
much there (a moving picture: not judged). It changes no exit code, but figures measured on another screen do not
compare: 2026-12-18 an E3-3 spike build came out 98 MB "lighter" because the wide picture of the game in front was
never put on screen.
Exit codes: 0 ok, 1 a gated figure OVER (even an unsure one: the means are over), 2 bad use, 3 a run or the baseline
file is unusable, 5 inconclusive (a gated figure within its limit but unsure, or the saved numbers only).
"""
import math
import os
import re
import statistics
import sys
from datetime import datetime

CHECKPOINTS = ("settled", "library", "scrolled", "idle60")
WALK_FROM = 16.0  # s after the app's first log line: the settled checkpoint (tests/bench/mem/nxe-inner.sh)
# name: (unit, limit, kind); kind "gate" decides the exit code, "watch" is shown, "-" has no limit
FIG = {}
for _c in CHECKPOINTS:
    FIG[f"anon_{_c}"] = ("MB", 20.0, "gate")
FIG["peak_anon"] = ("MB", 20.0, "gate")
FIG["kids_anon"] = ("MB", 20.0, "watch")
for _c in CHECKPOINTS:
    FIG[f"rss_{_c}"] = ("MB", None, "-")
FIG["peak_rss"] = ("MB", None, "-")
FIG["compile"] = ("ms", None, "-")
FIG["frame_p95"] = ("ms", 0.5, "gate")
FIG["frame_mean"] = ("ms", 0.1, "watch")
FIG["frame_worst"] = ("ms", 2.0, "watch")
FIG["gap_p95"] = ("ms", 2.0, "watch")
FIG["gap_max"] = ("ms", 10.0, "watch")
FIG["gaps_over_25"] = ("count", 3.0, "watch")
FIG["start_worst"] = ("ms", None, "-")
ORDER = tuple(FIG)
ANSI = re.compile(r"\x1b\[[0-9;]*m")
STAMP = re.compile(r"^(\d{4}-\d\d-\d\dT\d\d:\d\d:\d\d\.\d+)Z")
FRAMES = re.compile(
    r"frames (\d+) gap max ([\d.]+) ms, over 25 ms (\d+), cost mean ([\d.]+) max ([\d.]+) ms")
# two-sided 95 % Student t by degrees of freedom; 1.96 beyond the table
T975 = {1: 12.706, 2: 4.303, 3: 3.182, 4: 2.776, 5: 2.571, 6: 2.447, 7: 2.365, 8: 2.306, 9: 2.262, 10: 2.228,
        12: 2.179, 14: 2.145, 16: 2.120, 18: 2.101, 20: 2.086, 25: 2.060, 30: 2.042, 40: 2.021, 60: 2.000,
        120: 1.980}


class Bad(Exception):
    pass


def read(path):
    with open(path, encoding="utf-8", errors="replace") as f:
        return f.read()


def pct(sorted_vals, q):
    return sorted_vals[min(len(sorted_vals) - 1, int(round(q * (len(sorted_vals) - 1))))]


def run_figures(run):
    """One run's figures, or Bad when the run is not a whole, clean one."""
    run = run.rstrip("/")
    try:
        report, meta = read(os.path.join(run, "report.txt")), read(os.path.join(run, "meta.txt"))
    except OSError as e:
        raise Bad(f"{run}: {e.strerror}: {e.filename}")
    if "RESULT complete" not in report:
        raise Bad(f"{run}: the probe did not finish (no 'RESULT complete' in report.txt)")
    if not re.search(r"^run_hidden_exit = 0$", meta, re.M):
        raise Bad(f"{run}: the hidden run did not exit 0 (meta.txt)")
    if not re.search(r"app exit 0$", report, re.M):
        raise Bad(f"{run}: the app did not exit 0 (report.txt)")
    fig = {}
    for c in CHECKPOINTS:
        m = re.search(rf"^{c}\s+(\d+)\s+(\d+)\s+(\d+)\s", report, re.M)
        if not m:
            raise Bad(f"{run}: no '{c}' row in report.txt")
        fig[f"rss_{c}"], fig[f"anon_{c}"] = float(m.group(1)), float(m.group(3))
    m = re.search(r"peak VmRSS over the run: (\d+) MB \((\d+) samples\); peak RssAnon \+ VmSwap (\d+) MB", report)
    if not m:
        raise Bad(f"{run}: no peak line in report.txt")
    fig["peak_rss"], fig["peak_anon"] = float(m.group(1)), float(m.group(3))
    d = os.path.join(run, "run.png.d")
    kids = []
    for c in CHECKPOINTS:  # pid, RssAnon kB, VmSwap kB, name per line
        try:
            rows = [ln.split("\t") for ln in read(os.path.join(d, c, "children.tsv")).splitlines() if ln.strip()]
        except OSError:
            break
        kids.append(sum(int(r[1]) + int(r[2]) for r in rows if len(r) >= 3) / 1024)
    if len(kids) == len(CHECKPOINTS):
        fig["kids_anon"] = max(kids)
    try:
        lines = [ANSI.sub("", ln) for ln in read(os.path.join(d, "app.log")).splitlines()]
    except OSError:
        raise Bad(f"{run}: no app.log")
    m = next((re.search(r"theme compiled in (\d+) ms", ln) for ln in lines if "theme compiled in" in ln), None)
    if m:
        fig["compile"] = float(m.group(1))
    start, walk, before = None, [], []
    for ln in lines:
        s = STAMP.match(ln)
        if not s:
            continue
        t = datetime.fromisoformat(s.group(1)).timestamp()
        start = t if start is None else start
        f = FRAMES.search(ln)
        if f:
            w = (int(f.group(1)), float(f.group(2)), int(f.group(3)), float(f.group(4)), float(f.group(5)))
            (walk if t - start >= WALK_FROM else before).append(w)
    if len(walk) < 20:
        raise Bad(f"{run}: {len(walk)} frame windows in the walk (was NXE_FRAMES=1 given?)")
    tops, gaps = sorted(w[4] for w in walk), sorted(w[1] for w in walk)
    n = sum(w[0] for w in walk)
    fig["frame_p95"] = pct(tops, 0.95)
    fig["frame_mean"] = sum(w[0] * w[3] for w in walk) / max(n, 1)
    fig["frame_worst"] = tops[-1]
    fig["gap_p95"] = pct(gaps, 0.95)
    fig["gap_max"] = gaps[-1]
    fig["gaps_over_25"] = float(sum(w[2] for w in walk))
    fig["start_worst"] = max((w[4] for w in before), default=0.0)
    fig["_frames"] = n
    return fig


def runs_figures(runs):
    """{figure: [one value per run]} for the figures every run has, and "_frames"; Bad when a run is unusable."""
    if not runs:
        raise Bad("no runs given")
    per = [run_figures(r) for r in runs]
    vals = {name: [p[name] for p in per] for name in ORDER if all(name in p for p in per)}
    vals["_frames"] = [p["_frames"] for p in per]
    return vals


def mean_sd(v):
    return statistics.fmean(v), (statistics.stdev(v) if len(v) > 1 else 0.0)


def fmt(v, unit, fine=False):
    if unit in ("MB", "count"):
        return f"{v:.1f}" if fine else f"{v:.0f}"
    return f"{v:.3f}" if fine else f"{v:.2f}"


def limit_text(name, scale=1.0):
    unit, lim, kind = FIG[name]
    return f"+{lim * scale:g} {unit} {kind}" if lim is not None else "-"


def table(vals):
    n = len(vals["_frames"])
    rows = [f"{'figure':<13} {'mean':>8} {'sd':>7} {'min':>8} {'max':>8}  unit   limit"]
    for name in ORDER:
        if name not in vals:
            continue
        unit, v = FIG[name][0], vals[name]
        m, sd = mean_sd(v)
        rows.append(f"{name:<13} {fmt(m, unit):>8} {fmt(sd, unit, True):>7} {fmt(min(v), unit):>8} "
                    f"{fmt(max(v), unit):>8}  {unit:<5}  {limit_text(name)}")
    rows.append("")
    rows.append(f"per run ({n}): " + "  ".join(f"run{i + 1} {f} frames" for i, f in enumerate(vals["_frames"])))
    for name in ORDER:
        if name in vals:
            rows.append(f"  {name:<13} " + " ".join(f"{fmt(x, FIG[name][0], True):>9}" for x in vals[name]))
    return "\n".join(rows)


def load_baseline(path):
    """{figure: [one value per saved run]} from the 'per run' block of a baseline file's [figures] table."""
    try:
        text = read(path)
    except OSError as e:
        raise Bad(f"{path}: {e.strerror}")
    saved, on, block, n = {}, False, False, 0
    for ln in text.splitlines():
        if ln.strip() == "[figures]":
            on = True
            continue
        if not on:
            continue
        if ln.startswith("["):
            break
        m = re.match(r"per run(?: \((\d+)\))?:", ln)
        if m:
            block = True
            n = int(m.group(1)) if m.group(1) else len(re.findall(r"\brun\d+ ", ln))
            continue
        parts = ln.split()
        if block and parts and parts[0] in FIG and len(parts) == n + 1:
            saved[parts[0]] = [float(x) for x in parts[1:]]
    if not saved or n == 0:
        raise Bad(f"{path}: no 'per run' block in its [figures] table")
    saved["_frames"] = [0] * n
    return saved


def t975(df):
    if df >= 120:
        return 1.96
    return T975[max(k for k in T975 if k <= max(1.0, df))]


def judge(base, new, label, scale=1.0):
    """Prints the comparison; returns (over, unsure, down, watch) lists of figure names.
    scale multiplies every limit (2 for the saved runs of another sitting)."""
    over, unsure, down, watch = [], [], [], []
    nb, nn = len(base["_frames"]), len(new["_frames"])
    print(f"{'figure':<13} {label:>9} {'new':>8} {'change':>8} {'+/-':>7}  limit")
    for name in ORDER:
        if name not in base or name not in new:
            continue
        unit, lim, kind = FIG[name]
        (mb, sb), (mn, sn) = mean_sd(base[name]), mean_sd(new[name])
        d = mn - mb
        band = 0.0
        if nb > 1 and nn > 1:
            a, b = sb * sb / nb, sn * sn / nn
            if a + b > 0:
                df = (a + b) ** 2 / (a * a / (nb - 1) + b * b / (nn - 1))
                band = t975(df) * math.sqrt(a + b)
        mark = []
        if lim is not None:
            L = lim * scale
            if d > L:
                mark.append("OVER" if kind == "gate" else "WATCH")
                (over if kind == "gate" else watch).append(name)
            elif d < -L:
                mark.append("DOWN")
                down.append(name)
            if kind == "gate" and abs(d - L) < band:
                mark.append("unsure")
                unsure.append(name)
        sign = "+" if d >= 0 else ""
        print(f"{name:<13} {fmt(mb, unit):>9} {fmt(mn, unit):>8} {sign + fmt(d, unit, True):>8} "
              f"{fmt(band, unit, True):>7}  {limit_text(name, scale)}{'  ' + ' '.join(mark) if mark else ''}")
    return over, unsure, down, watch


def parse_compare(rest):
    """(base_runs, new_runs, warnings) from compare's arguments after BASELINE."""
    base_runs, new_runs, warns, cur, seen = [], [], [], None, set()
    i = 0
    while i < len(rest):
        a = rest[i]
        if a == "--warn":
            if i + 1 >= len(rest):
                raise ValueError("--warn needs a text")
            warns.append(rest[i + 1])
            i += 2
            continue
        if a in ("--base", "--new"):
            cur = base_runs if a == "--base" else new_runs
            seen.add(a)
        elif cur is None:
            raise ValueError(f"{a}: give --base RUN... and --new RUN...")
        else:
            cur.append(a)
        i += 1
    if "--new" not in seen or not new_runs:
        raise ValueError("--new RUN... is needed")
    if "--base" in seen and not base_runs:
        raise ValueError("--base was given without runs")
    return base_runs, new_runs, warns


PICTURE_LIMIT = 1.0  # % of the pixels


def picture_diffs(base_runs, new_runs):
    """The checkpoints whose picture differs between the two builds (see "Pictures" above), as lines; None without
    PIL."""
    try:
        from PIL import Image, ImageChops
    except ImportError:
        return None

    def shots(run):
        d = os.path.join(run, "run.png.d")
        try:
            return {n[:-4]: os.path.join(d, n) for n in os.listdir(d) if n.endswith(".png")}
        except OSError:
            return {}

    def off(a, b):
        x, y = Image.open(a).convert("RGB"), Image.open(b).convert("RGB")
        if x.size != y.size:
            return 100.0
        r, g, bl = ImageChops.difference(x, y).split()
        far = ImageChops.lighter(ImageChops.lighter(r, g), bl).point(lambda v: 255 if v > 16 else 0)
        return 100.0 * far.histogram()[255] / (x.size[0] * x.size[1])

    ref, base_shots, new_shots = shots(base_runs[0]), [shots(r) for r in base_runs[1:]], [shots(r) for r in new_runs]
    lines = []
    for name, path in sorted(ref.items()):
        steady = max((off(path, s[name]) for s in base_shots if name in s), default=0.0)
        if steady > PICTURE_LIMIT:
            continue
        worst = max(((off(path, s[name]), r) for s, r in zip(new_shots, new_runs) if name in s), default=None)
        if worst and worst[0] > PICTURE_LIMIT:
            lines.append(f"{name}: {worst[0]:.1f} % of the picture differs ({os.path.basename(worst[1].rstrip('/'))}"
                         f" against {os.path.basename(base_runs[0].rstrip('/'))}; the baseline's own runs within"
                         f" {steady:.1f} %)")
    return lines


def compare(path, base_runs, new_runs, warns):
    saved = load_baseline(path)
    new = runs_figures(new_runs)
    few = [f"the new side has {len(new_runs)} run(s)"] if len(new_runs) < 3 else []
    if base_runs:
        again = runs_figures(base_runs)
        few += [f"the baseline side has {len(base_runs)} run(s)"] if len(base_runs) < 3 else []
        print(f"the baseline's binary measured again in this sitting ({len(base_runs)} runs) against the new one"
              f" ({len(new_runs)} runs), means; +/- is the 95 % noise band of the change:")
        over, unsure, down, watch = judge(again, new, "baseline")
        print(f"\nfor reference only, the {len(saved['_frames'])} runs saved in {os.path.basename(path)}"
              " (another sitting) against the new ones:")
        judge(saved, new, "saved")
    else:
        print(f"the {len(saved['_frames'])} runs saved in {os.path.basename(path)} (another sitting) against the new"
              f" runs ({len(new_runs)}), means; +/- is the 95 % noise band; limits doubled:")
        over, unsure, down, watch = judge(saved, new, "saved", scale=2.0)
    print()
    for w in warns:
        print(f"WARNING: {w}")
    for f in few:
        print(f"WARNING: {f}: with fewer than 3 the noise band is wide or unknown")
    if base_runs:
        pics = picture_diffs(base_runs, new_runs)
        if pics is None:
            print("WARNING: the checkpoint pictures were not compared (no PIL)")
        elif pics:
            print("PICTURES DIFFER: the new build showed another screen at a checkpoint, so its figures there measure"
                  " something else (look at run.png.d/ of both runs before trusting them):")
            for line in pics:
                print(f"  {line}")
    if down:
        print(f"DOWN by more than the limit: {', '.join(down)} (look why: a drop can be something that stopped loading)")
    if watch:
        print(f"WATCH over their limit: {', '.join(watch)} (not part of the gate; look before deciding)")
    if over:
        shaky = [n for n in over if n in unsure]
        print(f"FAIL over the limit: {', '.join(over)}"
              + (f" (unsure: {', '.join(shaky)}; more runs settle it)" if shaky else ""))
        return 1
    if not base_runs:
        print("INCONCLUSIVE: compared only with the saved runs of another sitting. Nothing is over twice its limit,"
              " but nothing is shown within it either. Measure the baseline's own binary again beside the new one"
              " (its copy in target/bench/) for a verdict.")
        return 5
    if len(base_runs) < 2 or len(new_runs) < 2:
        print("INCONCLUSIVE: one run on a side has no noise band, so nothing is shown within its limit."
              " Run the check again with more --runs.")
        return 5
    if unsure:
        print(f"INCONCLUSIVE: within the limit by the means, but closer to it than the noise band: {', '.join(unsure)}."
              " Run the check again with more --runs.")
        return 5
    print("ok  every gated figure is within its limit, by more than the noise band")
    return 0


def main(argv):
    if not argv or argv[0] not in ("show", "write", "compare"):
        print(__doc__, file=sys.stderr)
        return 2
    try:
        if argv[0] == "show":
            print(table(runs_figures(argv[1:])))
            return 0
        if argv[0] == "write":
            if len(argv) < 4:
                print("baseline.py: write OUT META RUN...", file=sys.stderr)
                return 2
            out, meta, runs = argv[1], argv[2], argv[3:]
            vals = runs_figures(runs)
            try:
                text = read(meta).rstrip("\n") + "\n"
            except OSError as e:
                raise Bad(f"{meta}: {e.strerror}")
            text += f"runs = {' '.join(os.path.basename(r.rstrip('/')) for r in runs)}\n"
            text += "\n[figures]\n" + table(vals) + "\n"
            with open(out, "w", encoding="utf-8") as f:
                f.write(text)
            print(table(vals))
            return 0
        if len(argv) < 2:
            print("baseline.py: compare BASELINE [--base RUN...] --new RUN... [--warn TEXT]...", file=sys.stderr)
            return 2
        try:
            base_runs, new_runs, warns = parse_compare(argv[2:])
        except ValueError as e:
            print(f"baseline.py: compare: {e}", file=sys.stderr)
            return 2
        return compare(argv[1], base_runs, new_runs, warns)
    except Bad as e:
        print(f"baseline.py: {e}", file=sys.stderr)
        return 3


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))

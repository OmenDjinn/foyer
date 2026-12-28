#!/usr/bin/env python3
"""Sums up the record of the console's memory over hours of real use (crates/lco-core/src/memory_log.rs).

usage: memory-log.py [--trial] [FILE]

FILE is ~/.local/state/lutris-console/memory.log unless given. The record is on while that file is there: an empty one
starts it, deleting it ends it. Test runs of the console are left out; --trial shows only them. When the console was
replaced in between, each version is summed up on its own. Memory in MB."""
import argparse
import os
import re
import statistics
from datetime import datetime

USED, REST, SHOW, WINDOW, GAME = "in front, used", "in front, at rest", "in front, attract mode", "behind a window", "behind a game"
PLACES = (USED, REST, SHOW, WINDOW, GAME)
UNUSED = "unused memory"
# what should stay as it is where nobody uses it: its name, the figures, and by how many MB it may differ from the first
# hour in the same place. At rest it stays within a few MB (research/gameplay-ram-options.md, 2026-12-27)
GROWS = [
    ("private memory", ("own", "swap"), 40),
    ("memory held for it and its helpers", ("held",), 60),
    ("memory of its helpers", ("others",), 25),
    (UNUSED, ("unused",), 0),
]
# in front it belongs in RAM: with more than this in swap, the kernel took it, for others. Up to 30 MB stay there after a way back
TAKEN = 60
OUT = re.compile(r"own memory: (\d+) MB in RAM before, (\d+) MB after, (\d+) MB in swap; ([\d.]+) s, the longest call ([\d.]+) ms")
IN = re.compile(r"own memory: (\d+) MB of (\d+) MB in swap read in again in (\d+) ms")
# what a line needs to be counted: one that was cut short is left out
NEEDS = {
    "minute": {"front", "game", "idle", "frames", "late", "gap", "draw", "own", "swap"},
    "trim": {"unused", "unused-after", "holes", "longest"},
}


def numbers(text):
    """`a=1 b=2.5` as a dict, without what is no number."""
    out = {}
    for w in text.split():
        name, _, v = w.partition("=")
        try:
            out[name] = float(v)
        except ValueError:
            pass
    return out


def state(m):
    if m["front"]:
        # the free memory goes back 5 s after the last press
        return SHOW if m.get("attract") else USED if m["idle"] < 10 else REST
    return GAME if m["game"] else WINDOW


class Run:
    def __init__(self, pid, at, about):
        self.pid, self.begin, self.last, self.about, self.ended, self.over = pid, at, at, about, False, False
        self.minutes, self.trims, self.outs, self.ins, self.notes, self.fetched = [], [], [], [], [], None

    def add(self, at, what, rest):
        self.last = at
        n = numbers(rest)
        if what == "end":
            self.ended = True
        elif what in NEEDS:
            if NEEDS[what] <= n.keys():
                n["at"], n["fetched"] = at, self.fetched
                (self.minutes if what == "minute" else self.trims).append(n)
        elif m := OUT.match(f"{what} {rest}"):
            self.outs.append([float(x) for x in m.groups()])
        elif m := IN.match(f"{what} {rest}"):
            self.ins.append([float(x) for x in m.groups()])
            self.fetched = at
        else:
            self.notes.append(f"{at:%d.%m. %H:%M}: {what} {rest}")

    def hours(self):
        return (self.last - self.begin).total_seconds() / 3600

    def end(self):
        if self.ended:
            return "ended normally"
        try:
            with open(f"/proc/{self.pid}/comm") as f:
                if not self.over and f.read().startswith("lutris-console"):
                    return "still running"
        except OSError:
            pass
        return "ENDED WITHOUT A GOODBYE (killed, crashed, or the PC went off)"


def read(path):
    runs, live = [], {}
    with open(path, errors="replace") as f:
        for l in f:
            w = l.rstrip("\n").split(" ", 3)
            try:
                at, pid, what = datetime.fromisoformat(w[0]), int(w[1]), w[2]
            except (ValueError, IndexError):
                continue
            rest = w[3] if len(w) > 3 else ""
            if what != "start":
                if pid not in live:
                    # its first lines went with the older half of the file
                    live[pid] = Run(pid, at, {})
                    runs.append(live[pid])
                live[pid].add(at, what, rest)
                continue
            about = dict(x.split("=", 1) for x in rest.split() if "=" in x)
            if pid in live and not live[pid].about and not live[pid].ended:
                # another line was quicker than the first one
                live[pid].about = about
            else:
                if pid in live:
                    # after an error the console starts itself anew and keeps its number
                    live[pid].over = True
                live[pid] = Run(pid, at, about)
                runs.append(live[pid])
    return runs


def mid(l, *names):
    """The median of the sum of `names`."""
    v = [sum(m[n] for n in names) for m in l if all(n in m for n in names)]
    return statistics.median(v) if v else None


def table(head, rows):
    rows = [[str(c) if isinstance(c, (str, int)) else "-" if c is None else f"{c:.0f}" for c in r] for r in rows]
    width = [max(len(r[i]) for r in [head] + rows) for i in range(len(head))]
    for r in [head] + rows:
        print("  " + r[0].ljust(width[0]) + "".join("  " + c.rjust(w) for c, w in zip(r[1:], width[1:])))
    print()


def hours(runs, odd):
    """What each hour of each run looked like, by where it was; what grew goes to `odd`."""
    rows = []
    for i, r in enumerate(runs, 1):
        seen = {}
        for h in range(int(r.hours()) + 1):
            hour = [m for m in r.minutes if int((m["at"] - r.begin).total_seconds() // 3600) == h]
            made = [m["merged"] for m in hour if "merged" in m]
            for s in PLACES:
                l = [m for m in hour if state(m) == s]
                if len(l) < 5:
                    continue
                rows.append([f"run {i}, hour {h + 1}, {s}", len(l), int(sum(m["late"] for m in l))]
                            + [mid(l, n) for n in ("own", "swap", "held", "unused", "others", "huge")]
                            + [int(made[-1] - made[0]) if made else None])
                for words, names, more in GROWS:
                    # what is held falls when the kernel moves memory out and is back later: that did not grow
                    k = [m for m in l if m["front"] and m["swap"] <= TAKEN] if names == ("held",) else l
                    now = mid(k, *names) if len(k) >= 5 else None
                    if now is not None:
                        seen.setdefault((s, words, more), []).append((now, h + 1))
        for (s, words, more), v in seen.items():
            (first, a), (most, b) = v[0], max(v)
            if words == UNUSED:
                # attract mode changes its pictures without a press, and a trim waits for one or for 32 MB more
                if s != USED and most > (150 if s == SHOW else 50):
                    odd.append(f"run {i}, {s}: {most:.0f} MB held for nothing in hour {b}")
            elif s != USED and most > first + more:
                odd.append(f"run {i}, {s}: {words} went from {first:.0f} MB in hour {a} to {most:.0f} MB in hour {b}")
    table(["", "lines", "late", "own", "swap", "held", "unused", "others", "huge", "merged"], rows)


def report(runs):
    odd = []
    print(f"{sum(r.hours() for r in runs):.1f} h in {len(runs)} runs")
    for r in runs:
        a = r.about
        exe = f"; program {a.get('exe', '?')}/{a.get('built', '?')}, kernel {a.get('kernel', '?')}, huge pages {a.get('huge', '?')}" if a else ""
        print(f"  {r.begin:%d.%m. %H:%M} to {r.last:%d.%m. %H:%M}, {r.hours():.1f} h, {r.end()}{exe}")
        if "WITHOUT" in r.end():
            odd.append(f"{r.last:%d.%m. %H:%M}: the run ended without a goodbye")
        odd += r.notes
    every = [m for r in runs for m in r.minutes]
    names = ["own", "swap", "pss", "held", "unused", "shared", "others", "huge", "free"]
    print("\nBy where it was (medians). own: private memory in RAM; pss: what KDE shows; held: what the kernel holds for it and its")
    print("helpers, without files; unused: of that, for nothing; others: its helpers' private memory; free: on the whole PC")
    table(["", "lines"] + names + ["held, most"], [
        [s, len(l)] + [mid(l, n) for n in names] + [max((m["held"] for m in l if "held" in m), default=None)]
        for s in PLACES if (l := [m for m in every if state(m) == s])])
    print("Hour by hour, where it was for five lines and more (late: stutters; merged: huge pages the kernel made on the whole PC in that hour)")
    hours(runs, odd)

    trims = [t for r in runs for t in r.trims]
    if trims:
        longest = max(t["longest"] for t in trims)
        print(f"Given back {len(trims)} times: unused {mid(trims, 'unused'):.0f} MB before, {mid(trims, 'unused-after'):.0f} MB after; "
              f"{mid(trims, 'holes'):.0f} ms each, at most {max(t['holes'] for t in trims):.0f} ms, the longest call {longest:.2f} ms")
        if longest > 3:
            odd.append(f"a call of {longest:.1f} ms while memory was given back (0.5 ms in the tests)")
    outs, ins = [x for r in runs for x in r.outs], [x for r in runs for x in r.ins]
    if outs:
        print(f"Moved to zram {len(outs)} times: {statistics.median(x[0] for x in outs):.0f} MB before, "
              f"{statistics.median(x[1] for x in outs):.0f} MB left, the longest call {max(x[4] for x in outs):.1f} ms")
    # behind a game for two minutes and more, it should be in zram; the guide over the game fetches it, for a minute or so
    for i, r in enumerate(runs, 1):
        since, stays = None, []
        for m in r.minutes:
            since = (since or m["at"]) if state(m) == GAME else None
            if since and (m["at"] - max(since, m["fetched"] or since)).total_seconds() >= 120 and m["own"] > 100:
                stays.append(m)
        if stays:
            odd.append(f"run {i}: {len(stays)} lines behind a game with {mid(stays, 'own'):.0f} MB still in RAM, the first {stays[0]['at']:%d.%m. %H:%M}")
    for i, r in enumerate(runs, 1):
        if gone := [m for m in r.minutes if m["front"] and m["swap"] > TAKEN]:
            most = max(gone, key=lambda m: m["swap"])
            odd.append(f"run {i}: the kernel moved it to swap while it was in front: {len(gone)} lines, at most {most['swap']:.0f} MB "
                       f"({most['at']:%d.%m. %H:%M}), {sum(m['late'] for m in gone):.0f} stutters in them")
    if ins:
        print(f"Read in again {len(ins)} times: {statistics.median(x[0] for x in ins):.0f} MB in "
              f"{statistics.median(x[2] for x in ins):.0f} ms, at most {max(x[2] for x in ins):.0f} ms")
    back = [m for m in every if "back" in m]
    if back:
        print(f"Back in front {len(back)} times: the first picture after {mid(back, 'back'):.0f} ms, at most {max(m['back'] for m in back):.0f} ms")
        odd += [f"{m['at']:%d.%m. %H:%M}: {m['back']:.0f} ms until the first picture after a way back" for m in back if m["back"] > 100]
    n = sum(m["frames"] for m in every)
    if n:
        late = sum(m["late"] for m in every)
        print(f"Frames: {n:.0f}, {sum(m['frames'] * m['draw'] for m in every) / n:.2f} ms each; {late:.0f} stutters (over 25 ms in a movement), "
              f"the longest {max(m['gap'] for m in every):.0f} ms")
        if rough := [m for m in every if m["late"] >= 10]:
            most = max(rough, key=lambda m: m["late"])
            odd.append(f"{len(rough)} lines with 10 stutters and more, at most {most['late']:.0f} ({most['at']:%d.%m. %H:%M})")
        worst = sorted((m for m in every if m["gap"] > 100), key=lambda m: -m["gap"])[:5]
        odd += [f"{m['at']:%d.%m. %H:%M}: a stutter of {m['gap']:.0f} ms" for m in worst]
    odd += [f"{m['at']:%d.%m. %H:%M}: {m['pause'] / 1000:.0f} s without a frame in a movement (the screen was off, or it hung)" for m in every if "pause" in m]
    print("\nWorth a look:" if odd else "\nNothing stands out.")
    for o in odd[:40]:
        print("  " + o)
    if len(odd) > 40:
        print(f"  and {len(odd) - 40} more")


def dated(r):
    """Which version wrote the run: the date of its program file."""
    try:
        return f"dated {datetime.fromtimestamp(int(r.about['built'])):%d.%m. %H:%M}"
    except (KeyError, ValueError, OverflowError, OSError):
        return "not known which (its first line is gone)"


def main():
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    base = os.environ.get("XDG_STATE_HOME") or os.path.expanduser("~/.local/state")
    p.add_argument("file", nargs="?", default=os.path.join(base, "lutris-console", "memory.log"))
    p.add_argument("--trial", action="store_true")
    a = p.parse_args()
    if not os.path.exists(a.file):
        print(f"{a.file} is not there: the record is off")
        return
    runs = [r for r in read(a.file) if (r.about.get("trial") == "1") == a.trial]
    if not any(r.minutes for r in runs):
        print(f"{a.file}: nothing recorded yet")
        return
    # the figures of two versions do not belong in one table
    versions = {}
    for r in runs:
        versions.setdefault((r.about.get("exe"), r.about.get("built")), []).append(r)
    for i, l in enumerate(versions.values(), 1):
        if len(versions) > 1:
            print(f"{chr(10) if i > 1 else ''}Version {i} of {len(versions)} in this record, {dated(l[0])}")
        report(l)


if __name__ == "__main__":
    main()

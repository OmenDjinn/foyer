> Historical: describes the old Hub host and themes deleted 2026-12-19; copy in ~/Documents/Foyer-shelved-themes-reference

# Phase 6a build record

The record of how phase 6a is put together: the merges of the five parts (handheld, orbit, flow, blades, host, in
that order; [the spec](../phase6a-spec.md) section 8), what each merge brought and checked, the frame bench numbers
of each console look (spec section 0, item 4, and "Done when" 9), and what is open. Each part's own record is
`docs/phase6a/<part>.md` and comes with its merge ([handheld.md](handheld.md) is the first). Before any part,
`phase6a` took `phaseperf` in 0c43747 ("p6a lead: take phaseperf"; spec section 0). **Later agents append to it** (a
merge section, rows and lines under the lists) and never rewrite a line another agent wrote. Plain words, short; what
was not verified is said.

## Frame bench of the looks

Method: phase perf's ([../phaseperf/record.md](../phaseperf/record.md), "Frame-count method" and spec 5.1). Each look
runs `tests/bench/frame-bench.sh --theme <id>`, run A only: the release build with `e2e`, hidden, 2560x1440 at 60 Hz,
Skia over wgpu, 5009 games with covers, each run on a fresh copy of the fixture. Numbers are CPU ms per frame / fps /
missed frames (gaps over 25 ms) / longest gap ms / 240 Hz cost in cores ("fits" when CPU per frame is at most
4.17 ms). The bounds in `tests/bench/frame-limits.toml` come from the higher of a look's two runs by D-8 (CPU per frame
the larger of x 1.5 and + 0.5 ms; every look takes the 54 fps floor of `[default]`).

### Handheld (merge 1)

Three runs at the merge's head, 2026-11-28, nothing of mine running beside them: run 1 at 12:50 (load 1.48 at the
start), run 2 at 12:51 (0.96), run 3 at 13:27 with the final bounds (1.12). Runs 1 and 2 set the bounds; run 3 is
`frame-bench.sh bench_frame_handheld`, the way `make check-slow` reaches it, and passed. For comparison, the last
column is the look it started from, probe-handheld, in the phase perf gate's after numbers (two runs).

| Case | Run 1 | Run 2 | Run 3 | Bound | probe-handheld (perf gate) |
|---|---|---|---|---|---|
| home_rest | 0.693 / 60.0 / 0 / 18 / 0.166 fits | 0.693 / 60.0 / 0 / 18 / 0.166 fits | 0.660 / 60.0 / 0 / 18 / 0.158 fits | 1.20 | 0.825, 0.792 |
| library_rest | 2.244 / 60.0 / 0 / 18 / 0.539 fits | 2.211 / 60.0 / 0 / 17 / 0.531 fits | 2.244 / 60.0 / 0 / 18 / 0.539 fits | 3.37 | 1.881, 1.881 |
| focus_moves | 3.186 / 59.9 / 2 / 35 / 0.765 fits | 3.208 / 59.7 / 2 / 44 / 0.770 fits | 3.174 / 59.7 / 2 / 44 / 0.762 fits | 4.82 | 2.857, 3.014 |
| scroll | 4.570 / 60.0 / 0 / 20 / 1.097 | 4.624 / 60.0 / 0 / 19 / 1.110 | 4.677 / 60.0 / 0 / 19 / 1.123 | 6.94 | 4.086, 4.194 |
| tab_switch | 8.156 / 57.7 / 3 / 108 / 1.958 | 8.258 / 57.4 / 4 / 119 / 1.982 | 7.889 / 58.0 / 3 / 118 / 1.893 | 12.39 (and 54 fps) | 7.333, 7.017 |

Home at rest, the Library at rest and focus moves fit one 240 Hz frame; scrolling (about 1.1 cores at 240 Hz) and tab
switches (about 1.9 to 2.0 cores) do not. Against probe-handheld the look costs 0.33 to 0.36 ms more per frame on the
Library at rest, 0.16 to 0.35 ms more for focus moves, 0.38 to 0.59 ms more scrolling and 0.56 to 1.24 ms more for a
tab switch, and 0.10 to 0.17 ms less on Home. Not traced to a cause; the look builds the same items with 200 and with
2000 games (see the merge below), so the difference is in what each drawn item costs, not in the number of games.

**Phase perf's aims** (its spec section 1), Handheld:

| Aim | Handheld, 3 runs | Aim | Met |
|---|---|---|---|
| Library at rest, CPU per frame | 2.211 to 2.244 ms | at most 1.5 ms | **no**, 0.74 ms over |
| Focus moves | 3.174 to 3.208 ms | at most 2.5 ms | **no**, 0.71 ms over |
| Scrolling | 4.570 to 4.677 ms | at most 2.5 ms | **no**, 2.18 ms over |
| Tab switch | 7.889 to 8.258 ms at 57.4 to 58.0 fps | at most 4 ms, 59 or more fps | **no**, 4.26 ms over and 1 to 1.6 fps short |
| Home at rest | 0.660 to 0.693 ms | no worse than 0.8 ms | yes |

The misses are open item M1-o1. In phase perf's after numbers base and the four probe looks miss the same aims, except
the tab switches of probe-orbit and probe-blades, which meet theirs (G-o1 to G-o3); the live check on your screen is
T-42.

Reports: `~/Dev/sandbox/lco-phases/p6a-merge-handheld/frame-<n>-handheld/report.txt` (each run's folder with
its `run.script.result`), logs `frame-1.log` to `frame-3.log` there.

### Orbit (merge 2)

Three runs on the merged tree with the look on phase perf (9dfbb79; the commits after it up to the bench table change
tests and docs only), 2026-11-28, nothing of mine running beside them: run 1 at 13:42 (load 0.75 at the start), run 2
at 13:43 (0.79), run 3 at 13:44 with the final bounds (0.63). Runs 1 and 2 set the bounds (they ran against
provisional ones, M2-3); run 3 is `frame-bench.sh bench_frame_orbit`, the way `make check-slow` reaches it, and
passed. The last column is the look it started from, probe-orbit, in the phase perf gate's after numbers (two runs).

| Case | Run 1 | Run 2 | Run 3 | Bound | probe-orbit (perf gate) |
|---|---|---|---|---|---|
| home_rest | 0.825 / 60.0 / 0 / 18 / 0.198 fits | 0.825 / 60.0 / 0 / 18 / 0.198 fits | 0.792 / 60.0 / 0 / 18 / 0.190 fits | 1.33 | 0.825, 0.822 |
| library_rest | 2.112 / 60.0 / 0 / 18 / 0.507 fits | 2.079 / 60.0 / 0 / 18 / 0.499 fits | 2.079 / 60.0 / 0 / 18 / 0.499 fits | 3.17 | 2.277, 2.277 |
| focus_moves | 3.299 / 59.3 / 6 / 43 / 0.792 fits | 3.265 / 59.3 / 6 / 44 / 0.784 fits | 2.925 / 60.0 / 3 / 34 / 0.702 fits | 4.95 | 3.483, 3.574 |
| scroll | 4.677 / 60.0 / 0 / 20 / 1.123 | 4.677 / 60.0 / 0 / 19 / 1.123 | 4.409 / 60.0 / 1 / 29 / 1.058 | 7.02 | 4.919, 4.731 |
| tab_switch | 1.882 / 60.0 / 1 / 31 / 0.452 fits | 1.935 / 60.0 / 1 / 31 / 0.465 fits | 1.935 / 60.0 / 1 / 31 / 0.465 fits | 2.91 (and 54 fps) | 1.828, 1.935 |

On this look the `tab_switch` case is a root switch: RB is the next root of `Nav.roots` (the Library grid's `page(d)`
calls base's `RootKeys.step`), so its 20 presses go Library, Categories, Hidden games, Settings, Home and round again,
as on probe-orbit; the Library's own tabs are on the strip that Up reaches. Home at rest, the Library at rest, focus
moves and the root switches fit one 240 Hz frame; scrolling (1.06 to 1.12 cores at 240 Hz) does not. Against
probe-orbit the look costs 0.17 to 0.20 ms less per frame on the Library at rest, 0.18 to 0.65 ms less for focus
moves and 0.05 to 0.51 ms less scrolling, and the same on Home and for the root switches; not traced to a cause. The
CPU time comes in 10 ms steps, so a 5 s case moves by 0.033 ms per step: Home's 0.792 and 0.825 are 240 and 250 ms in
303 frames.

**Phase perf's aims** (its spec section 1), Orbit:

| Aim | Orbit, 3 runs | Aim | Met |
|---|---|---|---|
| Library at rest, CPU per frame | 2.079 to 2.112 ms | at most 1.5 ms | **no**, 0.61 ms over |
| Focus moves | 2.925 to 3.299 ms | at most 2.5 ms | **no**, 0.80 ms over |
| Scrolling | 4.409 to 4.677 ms | at most 2.5 ms | **no**, 2.18 ms over |
| Tab switch (here a root switch) | 1.882 to 1.935 ms at 60.0 fps | at most 4 ms, 59 or more fps | yes |
| Home at rest | 0.792 to 0.825 ms | no worse than 0.8 ms | yes as phase perf counts it (its base after numbers, 0.825 and 0.858, met it); 0.825 is one 10 ms CPU step over 0.8 |

The misses are open item M2-o1; the live check on your screen is T-42.

A fourth run at 2c5bd8d (14:36, load 0.94), after the Properties fix of ace5d1b (a page no case visits), passed the
same way: 0.792, 2.079, 2.949, 4.570 and 1.935 ms per frame for the five cases, each inside the range of runs 1 to 3,
with 2 frames missed in the focus moves and 1 in the scroll.

Reports: `~/Dev/sandbox/lco-phases/p6a-merge-orbit/frame-<n>-orbit/report.txt` (each run's folder with its
`run.script.result`), logs `frame-1.log` to `frame-4.log` there.

### Flow (merge 3)

Three runs on the merged tree with the look on phase perf (ab9daa6; the commits after it up to the bench table change
tests and docs only), 2026-11-28, nothing of mine running beside them: run 1 at 15:01 (load 0.57 at the start), run 2
at 15:02 (0.58), run 3 at 15:03 with the final bounds (0.56). Runs 1 and 2 set the bounds (they ran against
provisional ones, as M2-3); run 3 is `frame-bench.sh bench_frame_flow`, the way `make check-slow` reaches it, and
passed. The last column is the look it started from, probe-flow, in the phase perf gate's after numbers (two runs).

| Case | Run 1 | Run 2 | Run 3 | Bound | probe-flow (perf gate) |
|---|---|---|---|---|---|
| home_rest | 0.759 / 60.0 / 0 / 18 / 0.182 fits | 0.759 / 60.0 / 0 / 18 / 0.182 fits | 0.759 / 60.0 / 0 / 18 / 0.182 fits | 1.26 | 0.858, 0.792 |
| library_rest | 2.310 / 59.9 / 0 / 18 / 0.554 fits | 2.310 / 60.0 / 0 / 18 / 0.554 fits | 2.277 / 60.0 / 0 / 18 / 0.547 fits | 3.47 | 1.848, 1.848 |
| focus_moves | 3.379 / 59.6 / 4 / 55 / 0.811 fits | 3.153 / 60.0 / 2 / 30 / 0.757 fits | 3.425 / 59.4 / 4 / 55 / 0.822 fits | 5.07 | 3.014, 2.619 |
| scroll | 4.677 / 60.0 / 0 / 18 / 1.123 | 4.624 / 60.0 / 0 / 18 / 1.110 | 4.839 / 60.0 / 0 / 19 / 1.161 | 7.02 | 4.086, 3.925 |
| tab_switch | 8.000 / 58.1 / 3 / 104 / 1.920 | 8.101 / 57.7 / 4 / 116 / 1.944 | 8.045 / 57.7 / 4 / 112 / 1.931 | 12.16 (and 54 fps) | 7.389, 7.278 |

On this look the `tab_switch` case is a tab switch of the Library (LB/RB call `Library.select-tab-id`), as on
probe-flow and Handheld. Home at rest, the Library at rest and focus moves fit one 240 Hz frame; scrolling (1.11 to
1.16 cores at 240 Hz) and tab switches (1.92 to 1.94 cores) do not. Against probe-flow the look costs 0.43 to 0.46 ms
more per frame on the Library at rest, 0.14 to 0.81 ms more for focus moves, 0.54 to 0.91 ms more scrolling and 0.61
to 0.82 ms more for a tab switch, and 0.03 to 0.10 ms less on Home; not traced to a cause. The bench's Home is the
look's own row, which this merge made a slot window (M3-1): at 2560x1440 it has 12 slots for the 10 recent games, so
it builds the same tiles as the part's row did. Search, the only place where the row holds more games than it shows,
is not a case of the bench; `look_flow_search_window` holds it to the window.

**Phase perf's aims** (its spec section 1), Flow:

| Aim | Flow, 3 runs | Aim | Met |
|---|---|---|---|
| Library at rest, CPU per frame | 2.277 to 2.310 ms | at most 1.5 ms | **no**, 0.81 ms over |
| Focus moves | 3.153 to 3.425 ms | at most 2.5 ms | **no**, 0.93 ms over |
| Scrolling | 4.624 to 4.839 ms | at most 2.5 ms | **no**, 2.34 ms over |
| Tab switch | 8.000 to 8.101 ms at 57.7 to 58.1 fps | at most 4 ms, 59 or more fps | **no**, 4.10 ms over and 0.9 to 1.3 fps short |
| Home at rest | 0.759 ms | no worse than 0.8 ms | yes |

The misses are open item M3-o1; the live check on your screen is T-42.

Reports: `~/Dev/sandbox/lco-phases/p6a-merge-flow/frame-<n>-flow/report.txt` (each run's folder with its
`run.script.result`), logs `frame-1.log` to `frame-3.log` there; `frame-1-recheck.txt` and `frame-2-recheck.txt` are
runs 1 and 2 checked again against the final bounds (both pass).

### Silver Blades (merge 4)

Three runs on the merged tree with the look on phase perf (a5c9859; the commits after it up to the bench table change
tests and docs only), 2026-11-28, nothing of mine running beside them: run 1 at 16:22 (load 0.77 at the start), run 2
at 16:23 (0.63), run 3 at 16:26 with the final bounds (0.64). Runs 1 and 2 set the bounds (they ran against
provisional ones, as M2-3); run 3 is `frame-bench.sh bench_frame_silver_blades`, the way `make check-slow` reaches it,
and passed. The last column is the look it started from, probe-blades, in the phase perf gate's after numbers (two
runs).

| Case | Run 1 | Run 2 | Run 3 | Bound | probe-blades (perf gate) |
|---|---|---|---|---|---|
| home_rest | 0.660 / 60.0 / 0 / 18 / 0.158 fits | 0.660 / 60.0 / 1 / 28 / 0.158 fits | 0.693 / 60.0 / 0 / 18 / 0.166 fits | 1.16 | 0.825, 0.825 |
| library_rest | 1.914 / 60.0 / 0 / 18 / 0.459 fits | 1.914 / 60.0 / 0 / 18 / 0.459 fits | 1.881 / 60.0 / 0 / 18 / 0.451 fits | 2.88 | 1.947, 1.980 |
| focus_moves | 2.774 / 59.5 / 4 / 43 / 0.666 fits | 2.842 / 59.5 / 3 / 56 / 0.682 fits | 2.653 / 60.0 / 2 / 34 / 0.637 fits | 4.27 | 3.174, 3.106 |
| scroll | 4.032 / 59.9 / 0 / 23 / 0.968 fits | 3.871 / 60.0 / 0 / 23 / 0.929 fits | 3.817 / 60.0 / 0 / 19 / 0.916 fits | 6.05 | 4.086, 4.086 |
| tab_switch | 6.444 / 57.9 / 10 / 54 / 1.547 | 6.264 / 58.5 / 10 / 40 / 1.503 | 6.319 / 58.5 / 8 / 36 / 1.516 | 9.67 (and 54 fps) | 1.882, 1.882 |

On this look the `tab_switch` case is a root switch: RB is the next blade (`[nav] lb_rb = "roots"`, the look's
`step-root`), so its 20 presses go round the five blades (Library, Categories, Hidden games, Settings, Home) four
times, as on probe-blades. Home at rest, the Library at rest, focus moves and scrolling fit one 240 Hz frame (scrolling
0.92 to 0.97 cores at 240 Hz); the root switches (1.50 to 1.55 cores) do not. Against probe-blades the look costs
0.13 to 0.17 ms less per frame on Home at rest, 0.03 to 0.10 ms less on the Library at rest, 0.26 to 0.52 ms less for
focus moves and 0.05 to 0.27 ms less scrolling, and 4.38 to 4.56 ms more for a root switch, with 8 to 10 frames missed
in the 3.1 s of the case against the probe's 1.

Where the root switch's cost goes, in two scratch runs at 16:24 and 16:25 (the look edited in place and restored from
git after each; not used for the bounds): with the fade-in of the five blade pages removed (drawn at full opacity at
once) the case cost 6.429 ms per frame, the same; with the sweep's animations removed (the blades, the panel and its
title land at once) 5.326 ms at 59.2 fps, with 9 frames missed. So the sweep, which moves and resizes the page with
the panel for 180 ms after each switch, is about 1 ms of it; the other 3.4 ms over probe-blades are not traced (each
switch builds the page of the new blade, as on the probe).

**Phase perf's aims** (its spec section 1), Silver Blades:

| Aim | Silver Blades, 3 runs | Aim | Met |
|---|---|---|---|
| Library at rest, CPU per frame | 1.881 to 1.914 ms | at most 1.5 ms | **no**, 0.41 ms over |
| Focus moves | 2.653 to 2.842 ms | at most 2.5 ms | **no**, 0.34 ms over |
| Scrolling | 3.817 to 4.032 ms | at most 2.5 ms | **no**, 1.53 ms over |
| Tab switch (here a root switch) | 6.264 to 6.444 ms at 57.9 to 58.5 fps | at most 4 ms, 59 or more fps | **no**, 2.44 ms over and 0.5 to 1.1 fps short |
| Home at rest | 0.660 to 0.693 ms | no worse than 0.8 ms | yes |

The misses are open item M4-o1; the live check on your screen is T-42.

Reports: `~/Dev/sandbox/lco-phases/p6a-merge-blades/frame-<n>-silver-blades/report.txt` (each run's folder
with its `run.script.result`), logs `frame-1.log` to `frame-3.log` there; `frame-1-recheck.txt` and
`frame-2-recheck.txt` are runs 1 and 2 checked again against the final bounds (both pass); `frame-x1-nofade.log` and
`frame-x2-nosweep.log` are the two scratch runs.

### The host (merge 5)

The host has no look of its own; its code (UI sounds into the fake sink, the music gates, the idle flag, the
ThemeStore) runs under every theme. Two runs on the merged tree at 51fafee, 2026-11-28, nothing of mine running
beside them: base with runs A and B as `make bench` runs it (run 1 started at 18:27 once the load of the bench build
had dropped below 4; run 2 at 18:31), then the four looks, run A (18:29 and 18:34); loads 0.25 to 1.22 in the
reports. Every case passed its bound. The last column is phase perf's gate (its two after runs) for base, and the
three runs of each look's merge above for the looks.

| Case (base) | Run 1 | Run 2 | Bound | Phase perf gate |
|---|---|---|---|---|
| home_rest | 0.792 / 60.0 / 0 / 18 / 0.190 fits | 0.792 / 60.0 / 0 / 18 / 0.190 fits | 1.36 | 0.825, 0.858 |
| library_rest | 2.442 / 60.0 / 0 / 18 / 0.586 fits | 2.475 / 60.0 / 0 / 18 / 0.594 fits | 3.72 | 2.475, 2.475 |
| focus_moves | 3.958 / 58.8 / 6 / 92 / 0.950 fits | 3.910 / 58.9 / 9 / 67 / 0.938 fits | 6.12 | 4.042, 4.077 |
| scroll | 5.484 / 60.0 / 0 / 22 / 1.316 | 5.538 / 60.0 / 0 / 22 / 1.329 | 8.55 | 5.699, 5.645 |
| tab_switch | 6.906 / 58.4 / 4 / 69 / 1.657 | 6.906 / 58.4 / 3 / 76 / 1.657 | 11.03 (and 54 fps) | 7.348, 7.213 |

Base's run B: first frame 629 and 629 ms (bound 959; gate 609, 639), RSS settled 502 and 508 MB (595; 495, 494),
with the Library open 575 and 572 MB (658; 558, 558), after the full scroll 596 and 625 MB (717; 607, 617), idle CPU
0.033 and 0 % on Home and 0 and 0 % on the Library (0.2).

| Case (looks, CPU ms per frame) | Handheld, runs 1, 2 (merge 1) | Orbit (merge 2) | Flow (merge 3) | Silver Blades (merge 4) |
|---|---|---|---|---|
| home_rest | 0.693, 0.726 (0.660 to 0.693) | 0.759, 0.825 (0.792 to 0.825) | 0.759, 0.759 (0.759) | 0.627, 0.627 (0.660 to 0.693) |
| library_rest | 2.244, 2.178 (2.211 to 2.244) | 2.046, 2.046 (2.079 to 2.112) | 2.277, 2.277 (2.277 to 2.310) | 1.881, 1.881 (1.881 to 1.914) |
| focus_moves | 3.163, 3.299 (3.174 to 3.208) | 2.891, 3.140 (2.925 to 3.299) | 3.299, 3.051 (3.153 to 3.425) | 2.517, 2.628 (2.653 to 2.842) |
| scroll | 4.785, 4.677 (4.570 to 4.677) | 4.409, 4.462 (4.409 to 4.677) | 4.624, 4.516 (4.624 to 4.839) | 3.710, 3.710 (3.817 to 4.032) |
| tab_switch | 7.989, 7.778 (7.889 to 8.258) | 1.935, 1.828 (1.882 to 1.935) | 7.989, 7.989 (8.000 to 8.101) | 6.264, 7.569 (6.264 to 6.444) |

The fps of the tab switches: Handheld 57.7 and 58.0, Orbit 60.0 and 60.0, Flow 57.7 and 57.7, Silver Blades 58.4 and
58.2. At 240 Hz, base fits Home, the Library at rest and focus moves (scrolling 1.32 to 1.33 cores, tab switches 1.66);
Handheld and Flow do not fit scrolling (1.08 to 1.15) or tab switches (1.87 to 1.92); Orbit does not fit scrolling
(1.06 to 1.07); Silver Blades fits scrolling (0.89) but not its root switches (1.50 to 1.82). Every CPU number is
inside or under the spread of the earlier runs but four: Handheld's run 2 Home at rest (0.033 ms over, one 10 ms CPU
step), its run 2 focus moves (0.09 over), its run 1 scroll (0.11 over) and Silver Blades' run 2 root switches
(7.569 ms, 1.13 over its merge's runs and under its bound of 9.67; its run 1 gave 6.264). The host's code adds no
CPU cost per frame the bench sees. Base's memory is a little higher than at phase perf's gate: settled 502 and 508 MB
against 495 and 494, with the Library open 575 and 572 against 558 (7 to 17 MB more; after the full scroll 596 and 625
against 607 and 617); not traced, a likely part is the audio engine's thread and its libraries; inside the bounds.

**Phase perf's aims** (its spec section 1), the merged tree:

| Aim | Base | Handheld | Orbit | Flow | Silver Blades |
|---|---|---|---|---|---|
| Library at rest, at most 1.5 ms | **no**, 2.442 to 2.475 | **no**, 2.178 to 2.244 | **no**, 2.046 | **no**, 2.277 | **no**, 1.881 |
| Focus moves, at most 2.5 ms | **no**, 3.910 to 3.958 | **no**, 3.163 to 3.299 | **no**, 2.891 to 3.140 | **no**, 3.051 to 3.299 | **no**, 2.517 to 2.628 |
| Scrolling, at most 2.5 ms | **no**, 5.484 to 5.538 | **no**, 4.677 to 4.785 | **no**, 4.409 to 4.462 | **no**, 4.516 to 4.624 | **no**, 3.710 |
| Tab switch, at most 4 ms and 59 fps | **no**, 6.906 at 58.4 | **no**, 7.778 to 7.989 at 57.7 to 58.0 | yes, 1.828 to 1.935 at 60.0 | **no**, 7.989 at 57.7 | **no**, 6.264 to 7.569 at 58.2 to 58.4 |
| Home at rest, no worse than 0.8 ms | yes, 0.792 | yes, 0.693 to 0.726 | yes as phase perf counts it, 0.759 to 0.825 (one 10 ms CPU step over) | yes, 0.759 | yes, 0.627 |

The misses are open item M5-o2 (base's are phase perf's own, the looks' M1-o1 to M4-o1); the live check is T-42.

Reports: `~/Dev/sandbox/lco-phases/p6a-merge-host/frame-<n>/<theme>/report.txt` (with each run's folders),
logs `frame-<n>-base.log` and `frame-<n>-looks.log` there.

## Open items

Carried from the merges; each part's record has the full text.

- **M1-o1** (handheld merge): the Handheld look misses phase perf's aims for the Library at rest, focus moves, scrolling
  and tab switches (numbers above); scrolling and tab switches do not fit one 240 Hz frame in the hidden bench. It costs
  up to 1.24 ms per frame more than probe-handheld; not traced.
- **M1-o2** (handheld merge, the part's item 1, half closed): `lco-theme check themes/handheld ... --strict` exits 3 for
  one line only, the info `unknown key 'audio.ui_synth' ignored` (the schema of spec 3.4 comes with the host's merge).
  The part's other line, the `nav-root-unreachable` warning for `categories`, is gone: phase 4's final head added the
  route.
- **M1-o3** (handheld merge, the part's items 2, 3, 4 and 9; widget library, `themes/lco`, host's in 6a): GroupedRows
  clips the focused tile's ring to its right edge in the grouped Library; TextEntryBox blinks its caret for as long as
  text entry is open (endless ambient motion: the host's `ambient-endless` check may flag the text-entry layer of every
  theme that uses it); VGrid does not keep the focused row second as the console does and lifts the focused tile with
  a shadow; GroupedRows reports no move onto a section header, so that move is silent.
- **M1-o4** (handheld merge, the part's item 8; `crates/lco-themes/src/mock.rs`, host's): the flat Library grid has no
  golden, because the mock groups the library by runner in every case and has no flag for a flat view. The part asks
  for a mock flag (for example `flat`) so a `handheld-library-flat` golden can show the look's own grid.
- **M1-o5** (handheld merge, the part's item 6): `make theme-check` still checks base only, and `lco-theme screens`
  without a path lists base and `_probe-*` only (by design: it picks those folders). This merge checked the look by
  hand (see Check); the host's merge makes `theme-check` run every shipped theme (spec 8.2, item 7).
- **M1-o6** (handheld merge): the comments in `Makefile`, `README.md` and `tests/check-all.sh` say `make check-slow` runs
  the frame benches of "the four probe looks"; with `handheld` in `looks` it runs five (about 30 s more). Those files
  are the host's in 6a and its merge changes them; `tests/bench/README.md` says it now.
- **M1-o7** (handheld merge, the part's item 7): not verified: the look in the real app, the dark variant drawn, Home at
  sizes other than 16:9, pictures at other window sizes (the grids at 1280 x 800 and 1280 x 1024 were checked in the
  mock only), the `ui_synth = "pop"` sound (heard only after the host's merge), and every console number against your
  own console (T-31).
- **M2-o1** (orbit merge): the Orbit look misses phase perf's aims for the Library at rest, focus moves and scrolling
  (numbers above); scrolling does not fit one 240 Hz frame in the hidden bench (1.06 to 1.12 cores). Its root switch
  (the `tab_switch` case) and Home meet theirs. It costs 0.05 to 0.65 ms per frame less than probe-orbit; not traced.
- **M2-o2** (orbit merge, the part's first open item, half closed): `lco-theme check themes/orbit ... --strict` exits 3
  for one line only, the info `unknown key 'audio.ui_synth' ignored` (the schema of spec 3.4 comes with the host's
  merge), as M1-o2. The part's `nav-root-unreachable` warning for `categories` is gone (phase 4's final head added the
  route), and so is its `probe_themes_render` failure on the rows marked `pending = "ui-confirm"` (none is left; the
  test passes in the check).
- **M2-o3** (orbit merge, the part's item 4; host's `crates/lco-themes/src/params.rs`): `merged()` adds a child's
  `[[palette]]` list to its parents', so Orbit also lists base's Dracula and Classic, and the default palette resolves
  to base's `dracula` (Orbit then draws its parameter defaults, Dark). The part proposes: when a theme of the chain
  declares palettes, drop the ones collected from its parents. `look_orbit_palettes` is ready for it: with that change
  it takes its other branch and requires Orbit to list only `dark` and `light` and to resolve to `dark`; the host's
  merge should see it switch.
- **M2-o4** (orbit merge, the part's item 5, as M1-o5): `lco-theme screens` without a path checks base and the
  `_probe-*` folders only, and `make theme-check` checks base only, so neither covers Orbit. This merge ran the look by
  hand (see Check); the host's merge makes `theme-check` run every shipped theme (spec 8.2, item 7).
- **M2-o5** (orbit merge, the part's item 3; the host's `crates/lco-themes/tests/looks.rs`, not on this branch yet):
  when `look_input_contract` reuses the phase 4 probe contract on the looks, the roots check of `probe.rs:306`
  (`t.ends_with("-orbit") || t.ends_with("-blades")`) must also hold for the id `orbit` itself (for example
  `t == "orbit" || t.ends_with("-orbit")`), unless looks.rs installs each look under its probe's id. The host's branch
  pairs `("orbit", "_probe-orbit")` in looks.rs; which of the two it does was not checked here.
- **M2-o6** (orbit merge, the part's item 6, now in two files): the host's branch gives the widget library's
  `GroupedRows` (`themes/lco/widgets-organize.slint`) a `stepped(string)` callback for the move and scroll sounds.
  Orbit's grouped Library and, since this merge, its grouped collection page (M2-1) play their sounds through the
  look's `CursorSound`; at the host's merge each binds `stepped` or keeps its `CursorSound`, never both (two sounds per
  move).
- **M2-o7** (orbit merge): M1-o6 grows by one: with `orbit` in `looks`, `make check-slow` runs six look benches (about
  30 s more), while the comments in `Makefile`, `README.md` and `tests/check-all.sh` (the host's files in 6a) still say
  "the four probe looks"; `tests/bench/README.md` says it now.
- **M2-o8** (orbit merge, the part's last item): not verified: the look in the real app, real audio (the `soft` synth,
  heard only after the host's merge), a pad, the frame cost at 240 Hz (T-42), Orbit's numbers against your own console
  (T-31), the Light colours in the app (`lco-theme dev` has no palette option; the part looked at scratch renders), and
  pictures at sizes other than 1280 x 720.
- **M2-o9** (orbit merge, found here, not fixed): the dialog's progress fill (`screens/dialog.slint`) is the plain
  accent `#0070d1` on its track `raised` `#2a3045`, 2.64:1, under the 3:1 a bar needs against what is next to it;
  `Look.c-accent-fill` (`#1a80e0`) would give 3.24:1. No test reads a drawn colour of that page, so the one-word change
  is left for a later task on the look, with a test that measures it.
- **M3-o1** (flow merge): the Flow look misses phase perf's aims for the Library at rest, focus moves, scrolling and
  tab switches (numbers above); scrolling and tab switches do not fit one 240 Hz frame in the hidden bench (1.11 to
  1.16 and 1.92 to 1.94 cores). Home meets its aim. It costs up to 0.91 ms per frame more than probe-flow; not traced.
- **M3-o2** (flow merge, the part's first open item, half closed): `lco-theme check themes/flow ... --strict` exits 3
  for one line only, the info `unknown key 'audio.ui_synth' ignored` (the schema of spec 3.4 comes with the host's
  merge), as M1-o2 and M2-o2. The part's `nav-root-unreachable` warning for `categories` is gone (phase 4's final head
  added the route), and so is its `probe_themes_render` failure on the rows marked `pending = "ui-confirm"` (none is
  left; the test passes in the check).
- **M3-o3** (flow merge, the part's review r8; widget library, `themes/lco/widgets-organize.slint`, host's in 6a): the
  grouped Library's focus ring is clipped, as M1-o3's first point (only its right edge shows on the first tile). The
  part's text for the host merge: "GroupedRows: set `lift: false` on its `Tile`, or give the row's clip rectangle a
  margin of 3 percent of `tile-w` on each side (y and x), so the lifted tile and its ring are not cut; re-bless the
  grouped goldens of base, the probes and the looks."
- **M3-o4** (flow merge, the part's review r6, as M1-o5 and M2-o4): `lco-theme screens --require 1.2` without a path
  checks base and `_probe-*` only (`crates/lco-themes/src/bin/lco-theme.rs`, the host's), and `make theme-check` checks
  base only, so neither covers Flow; this merge ran the look by hand (see Check). The part's text for the host merge:
  "make the default scan of `screens --require` take every folder of the built-in themes folder that has a
  `theme.toml` and is not a test theme (name starting with `_`, except `_probe-*`), or have `make theme-check` name the
  four look folders; a test must fail when a look lacks a request-1 screen."
- **M3-o5** (flow merge, the part's item): on Home the hint bar says "Select" for A, though A starts the game in Flow.
  The hints are the app's; hints set by a theme are a later feature (Q-74).
- **M3-o6** (flow merge, the part's item): the waves are not bound to `Motion.idle` (API 1.4, not used in 6a); they
  stop on their own 20 s after the last key, which `look_flow_wave_rests` holds.
- **M3-o7** (flow merge): M1-o6 and M2-o7 grow by one: with `flow` in `looks`, `make check-slow` runs seven look benches
  (about 30 s more), while the comments in `Makefile`, `README.md` and `tests/check-all.sh` (the host's files in 6a)
  still say "the four probe looks"; `tests/bench/README.md` says it now.
- **M3-o8** (flow merge, found here, not fixed; phase perf's code, `crates/lco-ui/src/images.rs`, the host's crate in
  6a): `images::tests::heap_trim_hands_free_pages_back` failed once in this merge's first `make check` ("the trim
  handed back 7656 KiB of 19656 KiB"; it wants 8192) and passed in the second and 5 of 5 times alone
  (`heap-trim-1.log` to `heap-trim-5.log` in the scratch folder). Not traced; a likely cause: it measures the Rss of
  the mapping that holds its blocks, a glibc arena that other test threads of the same binary can use while the suite
  runs. Not changed here (the merge has no code in that crate); a possible fix: run it alone (a test binary of its
  own) or count only the pages its own blocks covered.
- **M3-o9** (flow merge, the part's last item): not verified: the look in the real app (only the mock, the hidden
  harness and the frame bench ran), the Search row with a real library (the test uses 500 mock results), a real mouse
  and pad, real audio (the `tick` synth, heard only after the host's merge), the frame cost at 240 Hz (T-42), Flow's
  numbers against your own console (T-31), and pictures at sizes other than 1280 x 720.
- **M3-o10** (flow merge, seen in the user journal; not this merge's code: phase 3's boot guard,
  `crates/lco-themes/src/boot_guard.rs`, and `GOOD_AFTER` in `crates/lco-ui/src/app.rs`): a start counts as good only
  after 120 s, and your Alt+F4 is kill -9, so closing the console within two minutes counts as a failed start, and two
  in a row open the safe screen. On 2026-11-28 the installed console was closed that way after 33 s (the 06:10:39
  start, whose boot record stayed all day) and after 70 s (the 15:45:16 start); the next start, 15:47:56, logged "no
  theme could be shown: safe mode" with no theme fault. Not changed here (a decision for the host or a later phase;
  see User data in Merge 3). A possible way, not tried: count the start as good at the first drawn frame with focus
  and heartbeat and keep the 120 s for the watchdog only (the boot record cannot tell a kill from a crash).
- **M4-o1** (blades merge): the Silver Blades look misses phase perf's aims for the Library at rest, focus moves,
  scrolling and root switches (the `tab_switch` case; numbers above); the root switches do not fit one 240 Hz frame in
  the hidden bench (1.50 to 1.55 cores) and miss 8 to 10 frames in 3.1 s. Home meets its aim. It costs 0.03 to 0.52 ms
  per frame less than probe-blades on every case but the root switch, which costs 4.38 to 4.56 ms more: about 1 ms is
  the sweep's re-layout of the page (a scratch run without the sweep), the rest is not traced.
- **M4-o2** (blades merge, the part's first open items): `lco-theme check themes/silver-blades ... --strict` exits 3: 0
  errors, 11 warnings `writes Nav.zone "blades", a zone the app has no hints for` (home, library, hidden, categories
  and settings), the info `unknown key 'audio.ui_synth' ignored` (the schema of spec 3.4 comes with the host's merge,
  as M1-o2, M2-o2 and M3-o2) and 8 infos of the Slint compiler. Without `--strict` it exits 0, and the host's
  `theme-check` runs it without. The part's `nav-root-unreachable` warning for `categories` is gone (phase 4's final
  head lists the route in `NAV_REACHABLE_ROUTES`), and so is the `probe_themes_render` failure it met on the 12 pairs
  marked pending ui-confirm (none is left; the test passes in the check). The part's text for the host, not applied here (M4-3): in
  `crates/lco-themes/src/analyze.rs`, `KNOWN_ZONES`, after `"empty",`, the lines `// the console looks' own zones
  (phase 6a spec 3.1)`, `"roots",`, `"hub",`, `"strip",`, `"blades",`; and in `lco-ui`'s hints, zone `blades` shows
  "Left/Right: Switch", "A: Open", "B: Back", "Guide: Main menu" (LB/RB do the same as Left/Right). Today `hints_for`
  gives the blades the Home shelf's row on Home, the grid's row on the Library and Hidden games, and the route's own
  set on Categories and Settings.
- **M4-o3** (blades merge, the part's item; widget library, `themes/lco`, the host's in 6a): no move sound in the lists
  whose shared widget has no `moved` callback: the context menu, submenu, picker, add-to-category, the category,
  organizer and rule lists (`CollectionList`, `ManageList`, `RuleList`), the filter panes and the on-screen keyboard.
  A `changed` on their index also fires when the layer opens, so the look does not guess. The part's text for the host
  merge: when the widgets expose `moved`, the look adds `moved(i) => { Lco.sound("move"); }` to each. T-40 says so.
- **M4-o4** (blades merge, the part's item, Q-84; the host's `crates/lco-themes/src/params.rs`, as M2-o3): base's
  palettes Dracula and Classic reach Silver Blades through the chain and the theme picker lists them for it, where they
  change nothing. The look gives its colour sets as `[[variant]]`s (Standard, High contrast, Unified green, Night) for
  this reason. M2-o3's proposed fix (drop the parents' palettes when a theme declares its own) would not hide them here,
  since the look declares none; Q-84 asks whether to hide inherited palettes a theme does not use.
- **M4-o5** (blades merge, as M1-o5, M2-o4 and M3-o4): `lco-theme screens --require 1.2` without a path checks base and
  the `_probe-*` folders only, and this branch's `make theme-check` checks base only, so neither covers Silver Blades;
  this merge ran the look by hand (see Check). The host's `theme-check` takes every folder of `themes/` that has a
  `theme.toml` and does not start with `_` (silver-blades among them).
- **M4-o6** (blades merge): M1-o6, M2-o7 and M3-o7 grow by one: with `silver-blades` in `looks`, `make check-slow` runs
  eight look benches (about 30 s more), while the comments in `Makefile`, `README.md` and `tests/check-all.sh` (the
  host's files in 6a) still say "the four probe looks"; `tests/bench/README.md` says it now.
- **M4-o7** (blades merge, the part's cosmetic items): on the Hidden blade with few games the focused game's caption
  sits at the bottom of the panel, far from the tiles; in the grouped rows the Favourite pill covers most of the
  shared `Tile`'s favourite star at its top right (the star is the widget's; before review r9 the runner chip covered
  it).
- **M4-o8** (blades merge, the part's review r3 and r8): Home keeps its place by index (`home-shelf`, `home`), so when
  a shelf reorders (Recently played after a game ran) the place it comes back to can be another game of the same
  shelf; and when a refused blade switch is followed by a Back that lands on exactly the blade that was asked for, that
  Back plays the move sound.
- **M4-o9** (blades merge, the part's last items): not verified: the look in the real app (only the mock, the hidden
  harness and the frame bench ran), real audio (the `chime` synth, heard only after the host's merge), the mouse on the
  blades, the variants in the real theme picker, the font after a live switch in the app (the mock measures it), the
  refused switch with the real rule editor guard (live check T-44 and builder check B-7), 1080p and 4K pictures (only
  measured by conformance), the fan turned on, the theme parameters page, the frame cost at 240 Hz (T-42), and the
  look's numbers against your own console (T-31).
- **Closed at the host merge** (Merge 5): M1-o2, M2-o2, M3-o2 and M4-o2 (`lco-theme check --strict` exits 0 on each
  look: the schema of spec 3.4 knows `audio.ui_synth`, and `blades` is a known zone with hints); M1-o5, M2-o4, M3-o4
  and M4-o5 (`theme-check` runs every shipped theme, and `screens --require` without a folder checks the looks);
  M1-o6, M2-o7, M3-o7 and M4-o6 (the comments); M2-o5 (the roots rule); M2-o6 (checked: one sound per move); M4-o3
  for the context menu and the submenu (the rest is M5-o3); and the host's own: its suite's `LCO_LOOKS_PENDING`, the
  full `make lint`, `look_nav_differs` on base alone and `states.py strict --write` after each look (all four looks
  are in; the check, the lint and `states.py check` pass without them).
- **M5-o1** (host merge; widget library, `themes/lco/widgets-organize.slint`): the grouped Library's focus ring is
  still clipped (M1-o3's first point, M3-o3); the flow part's text is not applied (M5-9). It is for a task that can
  look at every grouped picture of base, the four probes and the four looks before their re-bless.
- **M5-o2** (host merge): with the host's code in, base and the four looks miss the same phase perf aims as before
  (numbers in "The host (merge 5)" above): base the Library at rest, focus moves, scrolling and tab switches (2.44 to
  2.48, 3.91 to 3.96, 5.48 to 5.54 and 6.91 ms at 58.4 fps; phase perf's own misses), the looks as M1-o1 to M4-o1.
  Base's memory is 7 to 17 MB above phase perf's gate; not traced.
- **M5-o3** (host merge, the host's review r6 and M4-o3's rest): no move sound in base's picker, add-to-category,
  categories, collections, filter, extensions and theme-picker lists, nor in the looks' pickers, add-to-category,
  category, organizer and rule lists, filter panes and on-screen keyboard: their shared widgets (`PickerList`,
  `CollectionList`, `ManageList`, `RuleList`, `FilterPanes`, the keyboard) report no moves. T-40 says so.
- **M5-o4** (host merge, the host's items): not verified: real audio (the four synth presets, music, the 45 s close),
  a real DPMS or lock event and the Wayland side of the screens-off source (review r10: no automatic test runs it), the
  CPU with music on: T-40 and T-41. The look-id scan reads `hub_tests_6a.rs`, `hub_tests_h3.rs` and
  `nested_guard.rs` as production code (they are included by `#[path]`), so a look id in those tests would fail it;
  none is there.
- **M6-o1** (take of phaseperf-after; older than phase 6a): in the four looks, and in the four probes they came from,
  B from a game page puts the Library on its first game. On Back to a Library-type page the hub selects the game at
  `Nav.recall(<page>)` (`Hub::follow_ring`), and only base calls `Nav.remember` on its list pages (its grid's
  `remember-as`); the looks call it on Home only, so `Nav.recall` is 0. Seen in hidden runs, flat and grouped, with
  and without the fix (`~/Dev/sandbox/lco-phases/p6a-take-fix/looks-flat.sh` and `looks-library.sh`); by
  the code a collection page and the Hidden list do the same (not run). A tab click is not affected. Two ways to fix
  it: each look's `library`, `collection` and `hidden` screens remember their place on every move (`Nav.remember`
  with the page's route and `Library.selected-index`), or the hub remembers the place itself when a theme selects a
  game on such a page (`select_shown`, `select_in`, `select_key`), outside the opening window the fix added. The two
  scratch scripts are the tests for it.
- **M6-o2** (take of phaseperf-after, seen in the snapshots of the scratch runs; not investigated): in the real app at
  2560x1440 the hint bar of each look on the Library shows "Main menu" twice, the Guide hint and a label at the right
  end; in Handheld and Silver Blades the two overlap. Base shows it once; the looks' goldens (the mock, 1280 x 720)
  do not show it.
- **M6-o3** (M3-o10 after the take of phaseperf-after): a start counts as good once it has run 30 s now (the fix's
  `GOOD_AFTER`), so a later close no longer counts as a failed start; two closes within 30 s of a start still
  open the safe screen. Q-86 asks whether to count a start as good at its first drawn page.

## Merges

### Merge 1: handheld (the phase lead, label p6a-merge-handheld, 2026-11-28)

**Merge.** `git merge --no-ff phase6a-handheld` (head 80427cc) into `phase6a` at 0c43747 gave merge commit 30d6b69.
The part was cut from a4cb2b7, before phase perf; `phase6a` had moved only by taking `phaseperf`. No conflicts: the
part adds 51 new files (+5534: `themes/handheld/`, `crates/lco-themes/tests/look_handheld.rs`,
`tests/golden/states-look-handheld.toml`, eight baselines in `tests/golden/states/handheld/`, [handheld.md](handheld.md))
and changes no existing file. `Cargo.lock` is unchanged by `cargo check --workspace` (no `Cargo.toml` changed).

**The look onto phase perf** (spec section 0, items 2 to 4; item 8 of "Exact text for phase 6a" in
[../phaseperf/record.md](../phaseperf/record.md)), ae92f6e:

- `themes/handheld/theme.toml`: `api = "1.3"` (was "1.2"). The look binds no 1.4 member.
- The two lines after `want-key` in the `GroupedRows` of `screens/library.slint` and of `screens/collection.slint`:
  `want-section-index: Library.selected-section-index;` and `want-in-section: Library.selected-in-section;`. The
  collection page shows `Library.groups` like the Library page, so it takes them too (base gets them for both pages
  through `LibView`).
- `screens/picker.slint` takes phase 4's last change to the probes' picker (2d2b398, "fix the chained picker's first
  row"): a new `Picker.owner` while the layer is open starts the list again on `Picker.selected`.
- Nothing else needed changing. The look shows its games with `VGrid` and `GroupedRows` of `themes/lco`, windowed by
  phase perf, and Home's row repeats `Library.recent` (at most 10 games, D-3). The look reads only public members of
  those widgets (`cur`, `cur-x`, `cur-y`, `tile-w`, `zone`), which phase perf kept. With 200 and with 2000 mock games
  it builds the same number of items on every place `items-per-game` measures: at 1920x1080 Home 800, the Library
  1454, the grouped Library 2247, Hidden 1400, Search 1365; at 1280x720 800, 1097, 1686, 1043, 1008.
- Tests for these rules, in the look's own test file (8ba974e), each shown to fail once with the look's code broken
  (the file restored from git after each; log `mutations.log` in the scratch folder):

| Test | Checks | Broken | Failure |
|---|---|---|---|
| `look_handheld_items_bounded` | `items-per-game` on the look at 1920x1080 and 1280x720 | Home's row over `Library.games` | "(1920, 1080): items-per-game: home builds 2510 items with 200 games and 18710 with 2000" |
| `look_handheld_grouped_far` | game 250 of section 17 of twenty is focused and drawn in the grouped Library and a grouped collection; `api = "1.3"` | the two lines gone from `library.slint` | "library: the grouped view did not land on game 250 of section 17" (0 tiles, 1 expected) |
| | | the two lines gone from `collection.slint` | "collection: the grouped view did not land on game 250 of section 17" |
| | | `api = "1.2"` | "the look binds 1.3 members, so its theme.toml says api = \"1.3\"" |
| `look_handheld_picker_new_owner` | after the field picker's fourth row, a new owner (the operators) starts on row 0 | no `changed owner` handler | "the operators start on row 0, the row the app names: [\"Picker.pick-id(op.3)\"]" |

`api = "1.2"` alone is not caught by `lco-theme check`: a scratch copy of the look declaring 1.2 while binding the two
1.3 members passes with 0 errors and 0 warnings, so the manifest line is checked by the test above.

**Exact text applied**, from [handheld.md](handheld.md) "Text for files this part does not own":

- 66ea4a3: `tests/golden/states.py` lists `states-look-handheld.toml` in `FILES`; `states.py strict --write` then gave
  exactly the part's eight lines in the generated block of `tests/golden/strict.txt` (`1280x720:states/handheld/
  handheld-<state> 0 650 1280 720  # hint-bar`, home, library, game, game-running, context-menu, settings, main-menu
  and running); `states.py check`: "52 states, 13 regions, strict.txt agrees". The host's branch reads every
  `states-look-*.toml` with a pattern instead; at its merge that line replaces this one.
- 65357a7: [../final-round.md](../final-round.md): the part's questions as Q-65 (menu text 30 or 36 px), Q-66 (keyboard
  keys 72 or 88 px), Q-67 (toast whole text or the 640 px cap), Q-68 (Settings form or a left column), Q-69 (fewer
  columns or smaller tiles in windows narrower than 16:9) and Q-70 (dark or white text on the Running pill and chip),
  each with the part's default; the Handheld sentence in T-31's "what to look for"; the 1280 x 800 live check as T-43
  (5 min, sitting 2a after T-42). The totals add up again: 1046 minutes (785 for the T rows, 261 for the S rows),
  sitting 2a 3 h 31 min.
- Not applied, because they are requests to the host, not text: the mock flag for a flat Library golden (M1-o4) and the
  widget library items (M1-o3).

**Frame bench** (bfc5641): the `[handheld]` table in `tests/bench/frame-limits.toml` (id `bench_frame_handheld`, dir
`themes/handheld`, `runs = "a"`, the bounds above with their after numbers in comments) and `handheld` at the end of
`looks`, so `frame-bench.sh --looks` and `make check-slow` run it; a row for it in `tests/bench/README.md`.
`frame_report.py` passes both saved runs with the final bounds, and run 3 passed live.

**Fixes for the check:** eec647b `cargo fmt` on `look_handheld.rs` and 91dda60 clippy's `collapsible_if` in its
`param_keys` (the part's suite ran neither); both are the part's own code, small, fixed here.

**Golden pictures.** None re-blessed. The look's eight states drawn on the merged tree, twice
(`tests/golden/run.sh --theme handheld --twice`): eight PASS against the part's baselines, so phase perf's widgets and
this merge's changes draw the same pictures at 1280 x 720. With the look's file in `FILES`,
`tests/golden/run.sh --self-test all` passes (exit 0, 13:18 to 13:26).

**Check.** JOBS=6, `WAYLAND_DISPLAY` and `DISPLAY` unset. Logs in `~/Dev/sandbox/lco-phases/p6a-merge-handheld/`.

| Command | Result |
|---|---|
| `make JOBS=6 check` at bfc5641 (`check-1.log`) | failed at `cargo fmt --check` (`look_handheld.rs`); fixed in eec647b |
| the same at eec647b (`check-2.log`) | failed at clippy (`collapsible_if`, `look_handheld.rs:563`); fixed in 91dda60 |
| the same at 8ba974e (`check-3.log`, 12:57 to 13:15) | exit 0: the doc scripts and their self-tests ok, `cargo fmt --check` ok, both clippy runs ok, `cargo test` with `LCO_REQUIRE_SANDBOX=1`: 76 result lines, 2329 passed, 0 failed, 22 ignored; among them the ten `look_handheld_*` tests, `probe_input_contract`, `probe_themes_render` (no pending pair left), `theme_items_bounded`, `the_shipped_grouped_views_take_the_1_3_indices` and the text floor scan `no_text_size_in_any_shipped_theme_can_shrink_below_the_floor` |
| `make JOBS=6 lint` (`lint.log`) | LINT PASS (18 scripts, 42 PASS lines) |
| `make JOBS=6 theme-check` (`theme-check.log`) | exit 0: audit-assets 0 problems (the look included), base check and conformance ok, screens ok for base and the probes |
| `lco-theme check themes/handheld --builtin themes --lib themes/lco --strict` | exit 3: 0 errors, 0 warnings, the one info of M1-o2, and 19 infos of the Slint compiler that a binding sets a property to its default value |
| `lco-theme conformance themes/handheld --bundled --builtin themes --lib themes/lco` | "conformance ok" (with `items-per-game`) |
| `lco-theme screens --require 1.2 themes/handheld ...` | "handheld: screens ok for 1.2" |
| `tests/golden/run.sh --theme handheld --twice` | 8 PASS |
| `tests/bench/frame-bench.sh --theme handheld`, twice, then `frame-bench.sh bench_frame_handheld` | `PASS bench_frame_handheld` each time: runs 1 and 2 against provisional bounds (probe-handheld's), run 3 against the final ones (numbers above) |
| `python3 scripts/check-docs.py --strict` with this record | ok |

Not run here: the e2e steps, `make golden` as a whole (the look's states and the harness self-tests were run), `make
bench`, `make check-slow` as a whole (the look's bench was run alone), `SLOW=1 make check-all` (the gate's, after the
host's merge) and anything in the real app.

**Defaults chosen** (this merge's own; the part's are in [handheld.md](handheld.md) "Defaults chosen"):

- **M1-1** The collection page's grouped rows take the two 1.3 inputs too (phase perf's text names the Library only,
  because the probes' collection page comes from base).
- **M1-2** The look's tests for phase perf's rules go into the look's own test file, not into `windowed.rs` or
  `theme_base.rs` (both the host's in 6a), so the host's merge meets no change in its files.
- **M1-3** The part's questions keep its words; the cost column is the lead's: Low for a param or a choice inside the
  look, Medium for an own Settings layout (Q-68). T-43 takes 5 minutes and uses `--windowed` with a temporary KWin rule
  for the 1280 x 800 size (the console has no size option).
- **M1-4** The frame bounds come from the higher of the two runs (D-8, phase perf's G-3); run 3 only checks them.

**Self-check** (lean list):

- The merge's task is delivered: merged, the look on phase perf (api 1.3, the two lines, the picker), conformance with
  `items-per-game`, the frame bench table with three runs, the exact texts applied, `make JOBS=6 check` green, this
  record, the part's worktree removed. What is not done is in the open items.
- No write to real Lutris or console data, and no app binary run outside the hidden harness: see User data.
- No file, database or network work on the UI thread: the merge changes theme files, tests and docs only; no Rust code
  of the app.
- No panic on bad input: no app code changed; conformance ran the look in every data case (empty, one game, 5000,
  long names, right-to-left, no art, running, hidden, no trailer, unknown fields).
- No made-up value: the look shows what the API gives; the frame numbers are measured and named with their runs.
- No key in code, logs or test output: none is involved.
- Every shipped theme draws every screen: no screen was added; `conformance --bundled` passes on the look and on base.
- Focus never lost and B always goes back: conformance's Escape and focus checks pass on the look; `probe_input_contract`
  passes.
- Its tests fail when the code is broken: the five breaks in the table above, each exit 101.

**User data.** The listings of the four lutris-console user folders at 12:53 and at 13:27 are the same
(`user-data-start.txt`, `user-data-end.txt` in the scratch folder, 154 entries each). `~/.local/share/lutris/pga.db`
kept its size and mtime (135168, 1795710700), `~/.local/bin/lutris-console` and `~/.local/bin/lco-theme` theirs
(61354872 and 45860216 bytes, mtime 1795856056), and `~/.config/lutris` does not exist. Only `lco-theme` ran by hand
(check, conformance, screens), with no display in its environment; the app (the frame bench) and `lco-theme dev`
(the goldens) ran only inside `tests/bench/run-hidden.sh`. No nested KWin or app of this merge was left running. Nothing was installed.

**Clean-up.** The part's worktree `.worktrees/p6a-handheld` (clean at 80427cc, 120 MB, no cargo target left) is
removed; the branch `phase6a-handheld` is kept, and so are the part's scratch folders
`~/Dev/sandbox/lco-phases/p6a-handheld/` and `p6a-handheld-fix/` (5.5 MB, the mutation and suite logs its
record names). No second cargo target was made. This worktree's target is 63 GB after the check (34 GB before); it
holds the bench build and its two 5000-game fixtures (`target/bench`, 2.6 GB), which the next looks' merges reuse; the
fixtures stay until the phase's clean-up.

### Merge 2: orbit (the phase lead, label p6a-merge-orbit, 2026-11-28)

**Merge.** `git merge --no-ff phase6a-orbit` (head 1ded7b3) into `phase6a` at ca57356 gave merge commit 8e6c502.
The part was cut from a4cb2b7, before phase perf. No conflicts: the part adds 55 new files (+4947: `themes/orbit/`,
`crates/lco-themes/tests/look_orbit.rs`, `tests/golden/states-look-orbit.toml`, six baselines in
`tests/golden/states/orbit/`, [orbit.md](orbit.md)) and changes no existing file. `Cargo.lock` is unchanged by
`cargo check --workspace` (no `Cargo.toml` changed).

**The look onto phase perf** (spec section 0, items 2 to 4; item 8 of "Exact text for phase 6a" in
[../phaseperf/record.md](../phaseperf/record.md)), 9dfbb79:

- `themes/orbit/theme.toml`: `api = "1.3"` (was "1.2"); the header of `theme.slint` says the 1.3 API. The look binds
  no 1.4 member.
- The two lines after `want-key` in the `GroupedRows` of `screens/library.slint` and of `screens/collection.slint`:
  `want-section-index: Library.selected-section-index;` and `want-in-section: Library.selected-in-section;` (the
  collection page shows `Library.groups` too, as M1-1 found for Handheld).
- `screens/picker.slint` takes phase 4's last change to the probes' picker (2d2b398): a new `Picker.owner` while the
  layer is open starts the list again on `Picker.selected`. The jump follows an A, so by `CursorSound`'s rule (a sound
  only after a key that moves a cursor) it plays nothing; read from the code, not tested.
- `screens/collection.slint`: the grouped view gets the `CursorSound` line of the Library page, so a move in a grouped
  collection plays `move` and LT/RT plays `scroll` (spec 3.1); the part had given sounds only to the collection's flat
  grid (M2-1).
- Nothing else needed changing. The look shows its games with `VGrid` and `GroupedRows` of `themes/lco`, windowed by
  phase perf, and Home's row repeats `Library.recent` (at most 10 games, D-3). It reads only public members of those
  widgets (`cur`, `cur-x`, `cur-y`, `tile-w`, `tile-h` and `take-focus` of `VGrid`; `sec`, `ci`, `on-header`, `zone`
  and `take-focus` of `GroupedRows`), which phase perf kept. With 200 and with 2000 mock games it builds the same
  number of items on every place `items-per-game` measures: at 1920x1080 Home 906, the Library 1422, the grouped
  Library 2419, Hidden 1469, Search 1306; at 1280x720 906, 1422, 1968, 1367, 1306.
- Tests for these rules, in the look's own test file (efec124), each shown to fail once with the look's code broken
  (`mutate.py` in the scratch folder breaks one file, runs the one test and restores the file from git; logs
  `mutations.log` and `mut/M1.log` to `mut/M6.log`):

| Test | Checks | Broken | Failure |
|---|---|---|---|
| `look_orbit_items_bounded` | `items-per-game` on the look at 1920x1080 and 1280x720 | Home's row over `Library.games` | "(1920, 1080): items-per-game: home builds 5276 items with 200 games and 46676 with 2000" |
| `look_orbit_grouped_far` | game 250 of section 17 of twenty is focused and drawn in the grouped Library and a grouped collection; `api = "1.3"` | the two lines gone from `library.slint` | "library: the grouped view did not land on game 250 of section 17" (0 tiles, 1 expected) |
| | | the two lines gone from `collection.slint` | "collection: the grouped view did not land on game 250 of section 17" |
| | | `api = "1.2"` | "the look binds 1.3 members, so its theme.toml says api = \"1.3\"" |
| `look_orbit_picker_new_owner` | after the field picker's fourth row, a new owner (the operators) starts on row 0 | no `changed owner` handler | "the operators start on row 0, the row the app names: [\"Picker.pick-id(op.3)\"]" |
| `look_orbit_keys` (a new case of its sound list) | Right in a grouped collection plays one `move`, RT one `scroll` | the collection's `CursorSound` line gone | "grouped collection: Right plays [\"Lco.sound(move)\"], got []" and the same for RT |

**Fixes for the check** (the part's own code, small, fixed here; the part's suite ran no fmt, no clippy and no lco-ui
test):

- a5f0fe1 `cargo fmt` on `look_orbit.rs`; 1cfb18f clippy's `needless_range_loop` (the loop of `look_orbit_row` over
  the first four recent games) and `type_complexity` (the case list of `cursor_sounds`, now `type SoundCase`), found by
  running both on `lco-themes` before the first check.
- ace5d1b: the first check's `api::theme_fix_tests::no_text_size_in_any_shipped_theme_can_shrink_below_the_floor`
  (lco-ui: the text floor scan over every `.slint` file under `themes/`) failed on `screens/properties.slint` line 23,
  the game's name beside the Properties pane at `Look.tx(Look.p-title-font) * 0.75`: a floored size made smaller
  again, which can fall under the couch floor in a small window. It is now
  `Math.max(Lco.min-text(), Look.tx(Look.p-title-font) * 0.75)`: the same 28 px at 1280x720 and above, never under the
  floor (no golden shows that page). The scan is the test: it failed in `check-1.log` and passes in `check-2.log`.

**Exact text applied**, from [orbit.md](orbit.md) "Exact text for files this part does not own":

- 79f0527 (items 1 and 2): `tests/golden/states.py` lists `states-look-orbit.toml` in `FILES` after the handheld file
  (the host's pattern for every `states-look-*.toml` replaces both at its merge); `states.py strict --write` then gave
  exactly the part's seven lines in the generated block of `tests/golden/strict.txt` (`1280x720:states/orbit/
  orbit-<state> 0 678 1280 720  # hint-bar` for context-menu, game, home, library, main-menu and settings, and
  `1280x720:states/orbit/orbit-library 64 74 1216 114  # tab-strip`); `states.py check`: "58 states, 13 regions,
  strict.txt agrees".
- Not applied, because they are for files that come with the host's merge or are requests, not text: item 3 (the
  probe roots check in the host's `looks.rs`, M2-o5), item 4 (the palette fix in the host's `params.rs`, M2-o3), item 5
  (`lco-theme screens` and the gate covering the looks, M2-o4) and item 6 (`GroupedRows.stepped` after the host's
  merge, M2-o6).
- The part's other open items as found here: the `--strict` exit 3 and the pending `probe_themes_render` rows (M2-o2,
  half closed); its note that the dark accent `#0070d1` (about 3.7:1) was the colour of the bold Settings headings is
  closed by the part's own review fix r8 (1dd3fa4): headings, pills and the toggle draw the style's `accent-2` = `accent-fill` `#1a80e0` (4.75:1 on the
  background). `#0070d1` is left on non-text only: the border of the extension page's host note and the dialog's
  progress fill, which is 2.64:1 on its track (`raised`), under the 3:1 for non-text (M2-o9).

**Final round** (ed442b7, [../final-round.md](../final-round.md)): the part's question as Q-71 (keep Light as Orbit's
second colour set, or drop it until it is compared with a real light theme; default keep it, Dark the default; Low).
The part's T-31 goes into T-31's "what to look for" (the row at y 124, tile 168 and the 1.5 grow, the hub cards
360 x 120, the top tabs, the colours, the Light set). Its T-33 (the `soft` synth on real audio) and T-35 (frame cost at
240 Hz) are T-40 and T-42 by spec section 0, item 7, and each gets one Orbit sentence (M2-4). No time changed: the
totals stay 1046 minutes and sitting 2a 3 h 31 min. No download.

**Frame bench** (13a574a): the `[orbit]` table in `tests/bench/frame-limits.toml` (id `bench_frame_orbit`, dir
`themes/orbit`, `runs = "a"`, the bounds above with their after numbers in comments, and a comment that its tab switch
is a root switch) and `orbit` at the end of `looks`, so `frame-bench.sh --looks` and `make check-slow` run it; the row
of `tests/bench/README.md` names it. `frame_report.py` passes both saved runs with the final bounds, and run 3 passed
live.

**Golden pictures.** None re-blessed. The look's six states drawn on the merged tree twice
(`tests/golden/run.sh --theme orbit --twice`), after 9dfbb79 and again at ace5d1b: six PASS against the part's
baselines each time, so phase perf's widgets and this merge's changes draw the same pictures at 1280 x 720. With the
look's file in `FILES`, `tests/golden/run.sh --self-test all` passes (exit 0, the same 13 PASS lines as at the handheld
merge, 14:27 to 14:34, `golden-selftest.log`).

**Check.** JOBS=6, `WAYLAND_DISPLAY` and `DISPLAY` unset. Logs in `~/Dev/sandbox/lco-phases/p6a-merge-orbit/`.

| Command | Result |
|---|---|
| `make JOBS=6 check` at 13a574a (`check-1.log`, 13:46 to 14:03) | failed in `cargo test`: `no_text_size_in_any_shipped_theme_can_shrink_below_the_floor` on Orbit's Properties title (above); fixed in ace5d1b. Before it the doc scripts, `cargo fmt --check`, both clippy runs and 2325 tests passed (68 result lines, the seven `look_orbit_*` among them); the test binaries and doc tests after lco-ui's unit tests did not run |
| the same at ace5d1b (`check-2.log`, 14:05 to 14:23) | passed (make printed no error; the log ends with the last doc test): the doc scripts and their self-tests ok, `cargo fmt --check` ok, both clippy runs ok, `cargo test` with `LCO_REQUIRE_SANDBOX=1`: 77 result lines, 2336 passed, 0 failed, 22 ignored; among them the seven `look_orbit_*` and ten `look_handheld_*` tests, `probe_input_contract`, `probe_themes_render`, `theme_items_bounded`, `the_shipped_grouped_views_take_the_1_3_indices` and the text floor scan |
| `make JOBS=6 lint` (`lint.log`) | LINT PASS (18 scripts, 42 PASS lines) |
| `make JOBS=6 theme-check` (`theme-check.log`) | exit 0: audit-assets 0 problems (the look included), base check and conformance ok, screens ok for base and the probes |
| `lco-theme check themes/orbit --builtin themes --lib themes/lco --strict` | exit 3: 0 errors, 0 warnings, the one info of M2-o2, and 14 infos of the Slint compiler that a binding sets a property to its default value |
| `lco-theme conformance themes/orbit --bundled --builtin themes --lib themes/lco` | "conformance ok" (with `items-per-game`), before and after ace5d1b |
| `lco-theme screens --require 1.2 themes/orbit --builtin themes --lib themes/lco --user /nonexistent` | "orbit: screens ok for 1.2" |
| `tests/golden/run.sh --theme orbit --twice` | 6 PASS, twice (above) |
| `tests/bench/frame-bench.sh --theme orbit`, twice, then `frame-bench.sh bench_frame_orbit` | `PASS bench_frame_orbit` each time: runs 1 and 2 against provisional bounds, run 3 against the final ones (numbers above) |
| `nice -n 15 cargo test -j 6 -p lco-themes --test look_orbit` | 7 passed (`look-orbit-4.log`) |
| `python3 scripts/check-docs.py --strict` with this record | ok |

Not run here: the e2e steps, `make golden` as a whole (the look's states and the harness self-tests were run), `make
bench`, `make check-slow` as a whole (the look's bench was run alone), `SLOW=1 make check-all` (the gate's, after the
host's merge) and anything in the real app.

**Defaults chosen** (this merge's own; the part's are in [orbit.md](orbit.md) "Defaults chosen"):

- **M2-1** A grouped collection page plays the look's sounds with the Library page's `CursorSound` line (spec 3.1 asks
  for a sound on every real move; the part wired only the collection's flat grid). At the host's merge both pages take
  either that or `GroupedRows.stepped` (M2-o6).
- **M2-2** The look's tests for phase perf's rules go into the look's own test file, not into `windowed.rs` or
  `theme_base.rs` (both the host's in 6a), as M1-2.
- **M2-3** Runs 1 and 2 ran against provisional bounds, the largest of the existing tables (base's, and Handheld's tab
  switch), so a first run of a look cannot fail on a bound that is not its own; the final bounds come from the higher
  of the two runs by D-8 (M1-4), and run 3 checks them.
- **M2-4** The part's T-33 and T-35 become one sentence each in T-40 and T-42 (spec section 0, item 7), with no new row
  and no new time.
- **M2-5** The text floor fix keeps the part's size (three quarters of the title size) and adds the floor, rather than
  adding a parameter.

**Self-check** (lean list):

- The merge's task is delivered: merged, the look on phase perf (api 1.3, the two lines, the picker), conformance with
  `items-per-game`, the frame bench table with three runs, the exact texts applied, `make JOBS=6 check` green, this
  record, the part's worktree removed. What is not done is in the open items.
- No write to real Lutris or console data, and no app binary run outside the hidden harness: see User data.
- No file, database or network work on the UI thread: the merge changes theme files, tests and docs only; no Rust code
  of the app.
- No panic on bad input: no app code changed; conformance ran the look in every data case (empty, one game, 5000,
  long names, right-to-left, no art, running, hidden, no trailer, unknown fields).
- No made-up value: the look shows what the API gives; the frame numbers are measured and named with their runs.
- No key in code, logs or test output: none is involved.
- Every shipped theme draws every screen: no screen was added; `conformance --bundled` passes on the look and on base.
- Focus never lost and B always goes back: conformance's Escape and focus checks pass on the look; `probe_input_contract`
  passes.
- Its tests fail when the code is broken: the six breaks in the table above, each exit 101, and the text floor scan
  failed on the old Properties line.

**User data.** The listings of the four lutris-console user folders (path, size, mtime) at 13:47 and at 14:35 are the
same, and the same as the handheld merge's end listing (`user-data-start.txt`, `user-data-end.txt` in the scratch
folder, 154 entries each). `~/.local/share/lutris/pga.db` kept its size and mtime (135168, 1795710700),
`~/.local/bin/lutris-console` and `~/.local/bin/lco-theme` theirs (61354872 and 45860216 bytes, mtime 1795856056), and
`~/.config/lutris` does not exist. Only `lco-theme` ran by hand (check, conformance, screens), with no display in its
environment; the app (the frame bench) and `lco-theme dev` (the goldens) ran only inside `tests/bench/run-hidden.sh`.
No nested KWin or app of this merge was left running. Nothing was installed.

**Clean-up.** The part's worktree `.worktrees/p6a-orbit` (clean at 1ded7b3, 124 MB, no cargo target left) is removed;
the branch `phase6a-orbit` is kept, and so are the part's scratch folders `~/Dev/sandbox/lco-phases/p6a-orbit/`
and `p6a-orbit-fix/` (22 MB, the logs and renders its record names). No second cargo target was made. This worktree's
target is 67 GB after the checks (66 GB before this merge); it holds the bench build and its two 5000-game fixtures
(`target/bench`, 2.6 GB), which the next looks' merges reuse; the fixtures stay until the phase's clean-up.

### Merge 3: flow (the phase lead, label p6a-merge-flow, 2026-11-28)

**Merge.** `git merge --no-ff phase6a-flow` (head 0791b85) into `phase6a` at bd2ca34 gave merge commit 02466c5. The
part was cut from a4cb2b7, before phase perf. No conflicts: the part adds 53 new files (+4727: `themes/flow/`,
`crates/lco-themes/tests/look_flow.rs`, `tests/golden/states-look-flow.toml`, six baselines in
`tests/golden/states/flow/`, [flow.md](flow.md)) and changes no existing file. `Cargo.lock` is unchanged by
`cargo check --workspace` (no `Cargo.toml` changed).

**The look onto phase perf** (spec section 0, items 2 to 4; item 8 of "Exact text for phase 6a" in
[../phaseperf/record.md](../phaseperf/record.md)), ab9daa6:

- `lco-theme conformance themes/flow --bundled` failed at the merge on `items-per-game: search builds 1804 items with
  200 games and 12604 with 2000` (`conf-flow-0.log`): Search shows its results in the look's own row
  (`components/row.slint`, D-3), which built a tile for every result and only hid the ones out of view. The row is now
  a slot window as spec 0, item 2 asks: a `strip` that glides carries `NavMath.window-rows(width, pitch, 2)` slots,
  the window follows the strip's animated x (`NavMath.window-first`), slot `k` shows result `NavMath.window-row(k,
  ...)`, copied on change, `z` its result's index, the pointer acting on the slot's result. A tile's place is the
  strip's x, the slot's x and its own shift after the focus (`FlowRow.after`), the three adding up to the part's
  `FlowRow.x`, so it glides the same way. A key move that slides the row by more than 10 tiles lands at once (M3-2).
  Home goes through the same row: at 16:9 its window has 12 slots for at most 10 recent games, so it builds the same
  tiles as before (the wide Library tile stays one element of its own).
- `themes/flow/theme.toml`: `api = "1.3"` (was "1.2"); the header of `theme.slint` says the 1.3 API. The look binds
  no 1.4 member.
- The two lines after `want-key` in the `GroupedRows` of `screens/library.slint` and of `screens/collection.slint`:
  `want-section-index: Library.selected-section-index;` and `want-in-section: Library.selected-in-section;` (the
  collection page shows `Library.groups` too, as M1-1).
- `screens/picker.slint` takes phase 4's last change to the probes' picker (2d2b398): a new `Picker.owner` while the
  layer is open starts the list again on `Picker.selected`; like the part's `changed sel`, it also notes that row as
  the one the screen set, so the jump plays no move sound (spec 3.1, the part's review r2).
- Nothing else needed changing. The look's other lists of games are the widget library's `VGrid` and `GroupedRows`,
  windowed by phase perf, read through their public members only, and the attract page repeats `Library.recent`. With
  200 and with 2000 mock games the look builds the same number of items on every place `items-per-game` measures: at
  1920x1080 Home 753, the Library 1401, the grouped Library 2398, Hidden 1348, Search 689; at 1280x720 744, 1401,
  2194, 1348, 668.
- The row drawn by the part's code and by the slot window, compared on seven scratch states at 1280 x 720 (Search at
  rest, after 5 Right, after End, after End Left Left; Home after 3 Right, after End, after 4 Right and Down; the part's
  `row.slint` in a scratch copy of `themes/` as the baseline, `states.py --themes --golden-dir` in
  `~/Dev/sandbox/lco-phases/p6a-merge-flow/vis/`): the same pictures, except 2 pixels of Search after End that
  differ by 6 in one channel at a tile edge (the three added parts round differently from the one sum). The mock's
  Search has 12 results, so these states do not slide the window; the test below does.
- Tests for these rules, in the look's own test file (34c3f61, as M1-2), each shown to fail once with the look's code
  broken (`mutate.py` in the scratch folder breaks one file, runs the one test and restores the file from git; logs
  `mutations.log` and `mut/`):

| Test | Checks | Broken | Failure |
|---|---|---|---|
| `look_flow_items_bounded` | `items-per-game` on the look at 1920x1080 and 1280x720 | the part's `row.slint` (no window) | "(1920, 1080): items-per-game: search builds 1804 items with 200 games and 12604 with 2000" |
| `look_flow_search_window` | with 500 results at most 16 tiles are built; a walk of 40 results keeps the focused one at slot 1 and the one before at slot 0, painted in result order; one step reads at most 4 rows over the frames of its glide; End lands at once and the step after it glides; the pointer acts on the result drawn under it; 3 results build 3 tiles | the part's `row.slint` | "500 results build 500 tiles: a window, not a list" |
| | | a glide for any slide (`glide-max` 1000) | "one tile labelled 'Tile: Result 0499': []" (End after 16 ms) |
| | | `snapping` kept from the jump before | "the step after End glides: result 498 at (245.3, ...) after 16 ms" |
| | | the slot's result bound to `i-now` (no copy) | "one step read a result 170 times over 12 moving frames" |
| | | hover reports the slot number | "hover acts on the game drawn under the pointer: [Library.select-key(r-7) ...]" |
| | | no `z` on the slots | "after 7 steps the tiles are painted out of game order: [12, 5, 6, ...]" |
| | | the tile's shift glides on a jump | "End lands at once: result 499 at (270.5, ...) after 16 ms" |
| | | the tile's grow glides on a jump | "End lands at once: ... width 175.7 ..." |
| `look_flow_grouped_far` | game 250 of section 17 of twenty is focused and drawn in the grouped Library and a grouped collection; `api = "1.3"` | the two lines gone from `library.slint` | "library: the grouped view did not land on game 250 of section 17" (0 tiles, 1 expected) |
| | | the two lines gone from `collection.slint` | "collection: the grouped view did not land on game 250 of section 17" |
| | | `api = "1.2"` | "the look binds 1.3 members, so its theme.toml says api = \"1.3\"" |
| `look_flow_picker_new_owner` | after the field picker's fourth row, a new owner (the operators) starts on row 0 with no move sound | no `changed owner` handler | "the operators start on row 0, the row the app names: [\"Picker.pick-id(op.3)\"]" |
| | | the handler without noting the row | "the app's new list plays no move sound: [\"Lco.sound(move)\"]" |

**The part's probe contract.** The host's `look_input_contract` and `look_params_pages` will run phase 4's probe
contract on the looks. Run now with Flow standing in for the Flow probe (a scratch copy of `themes/` with Flow in
`_probe-flow` under the probe's id, `LCO_PROBE_THEMES` pointing at it), `probe_input_contract` and
`probe_params_pages` pass (`contract-flow.log`, 109 s). Flow drives the Library's tabs with LB/RB, so the roots check
of `probe.rs:306` holds for the id `flow` as it is (M2-o5 is about Orbit and Silver Blades).

**Fixes for the check** (the part's own code, small, fixed here): 5ec5065 `cargo fmt` on `look_flow.rs` (the part's
suite ran no fmt; clippy found nothing in it).

**Exact text applied**, from [flow.md](flow.md) "Open items" and "For docs/final-round.md":

- 314c650: `tests/golden/states.py` lists `states-look-flow.toml` in `FILES` after the orbit file (the host's pattern
  for every `states-look-*.toml` replaces the three at its merge); `states.py strict --write` then gave exactly the
  part's seven lines in the generated block of `tests/golden/strict.txt` (`1280x720:states/flow/flow-<state> 0 673
  1280 720  # hint-bar` for context-menu, game, home, library, main-menu and settings, and
  `1280x720:states/flow/flow-library 0 6 1280 52  # tab-strip`); `states.py check`: "64 states, 13 regions,
  strict.txt agrees".
- e1361e9 and d187e28: the five goldens the part re-blessed after its review (dabfd24: `flow-library`, `flow-game`,
  `flow-context-menu`, `flow-settings`, `flow-main-menu`) are listed in `tests/golden/UPDATED.txt` with the part's
  numbers and what changed on screen, then signed and cleared (M3-6). Looked at old (bb352ea) and new of each, with a
  mask of the changed pixels (`rebless/<state>-cmp.png`) and a zoom of the game page's hint bar: the focus outlines,
  the tab underline, the favourite badge and the Reset arrow are white instead of blue (review r8), and the two wave
  bands moved (review r5: they stay at their start under reduced motion, which the harness draws with); the hints and
  the labels in the hint bar are the same. `flow-home` did not change.
- 0cc7856, [../final-round.md](../final-round.md): the part's nine questions as Q-72 (LB/RB on Home step 6 or 5), Q-73
  (B in the Home row), Q-74 (the "Select" hint for A), Q-75 (the row's start at slot 0), Q-76 (three info cards),
  Q-77 (A in the Library and Search), Q-78 (the focused row of lists), Q-79 (seven form-like screens) and Q-80 (the
  mouse on the row), each with the part's default and cost. Its live test goes into T-31 as the part said (the row,
  the strip, the cards, the colours and the waves against your own frames, then the keys, the mouse, the waves at rest
  and motion off; 20 to 35 min, M3-5), and one Flow sentence each into T-40 (the `tick` preset) and T-42 (the row
  slide and the wave; Search's jumps land at once). The totals add up again: 1061 minutes (800 for the T rows, 261 for
  the S rows), sitting 2a 3 h 46 min; `scripts/check-docs.py --strict` checks the sums. No download.
- Not applied, because they are requests to the host, not text for a file of this merge: the GroupedRows clip
  (M3-o3) and the `screens --require` scan (M3-o4).

**Frame bench** (6abca50): the `[flow]` table in `tests/bench/frame-limits.toml` (id `bench_frame_flow`, dir
`themes/flow`, `runs = "a"`, the bounds above with their after numbers in comments) and `flow` at the end of `looks`,
so `frame-bench.sh --looks` and `make check-slow` run it; the row of `tests/bench/README.md` names it.
`frame_report.py` passes both saved runs with the final bounds, and run 3 passed live.

**Golden pictures.** None re-blessed by this merge (the part's five are signed above). The look's six states drawn on
the merged tree twice (`tests/golden/run.sh --theme flow --twice`), with the slot window before its commit and again
at 6abca50: six PASS against the part's baselines each time, so phase perf's widgets and this merge's changes draw the
same pictures at 1280 x 720. With the look's file in `FILES`, `tests/golden/run.sh --self-test all` passes
(exit 0, the same 13 PASS lines as at the earlier merges, 15:48 to 15:55, `golden-selftest.log`).

**Check.** JOBS=6, `WAYLAND_DISPLAY` and `DISPLAY` unset. Logs in `~/Dev/sandbox/lco-phases/p6a-merge-flow/`.

| Command | Result |
|---|---|
| `make JOBS=6 check` at 6abca50 (`check-1.log`, 15:04 to 15:21) | failed in lco-ui's unit tests on `images::tests::heap_trim_hands_free_pages_back` (M3-o8; no code of this merge is in that crate). Before it the doc scripts, `cargo fmt --check`, both clippy runs and 2335 tests passed (68 result lines, the ten `look_flow_*` among them); the test binaries after lco-ui's unit tests did not run |
| the same at 6abca50 (`check-2.log`, 15:22 to 15:41) | passed (make printed no error; the log ends with the last doc test): the doc scripts and their self-tests ok, `cargo fmt --check` ok, both clippy runs ok, `cargo test` with `LCO_REQUIRE_SANDBOX=1`: 77 result lines, 2346 passed, 0 failed, 22 ignored; among them the ten `look_flow_*`, the seven `look_orbit_*` and the ten `look_handheld_*` tests, `probe_input_contract`, `probe_themes_render`, `theme_items_bounded`, `the_shipped_grouped_views_take_the_1_3_indices`, the text floor scan and `heap_trim_hands_free_pages_back` |
| `make JOBS=6 lint` (`lint.log`) | LINT PASS (18 scripts, 42 PASS lines) |
| `make JOBS=6 theme-check` (`theme-check.log`) | exit 0: audit-assets 0 problems (the look included), base check and conformance ok, screens ok for base and the probes |
| `lco-theme check themes/flow --builtin themes --lib themes/lco --strict` | exit 3: 0 errors, 0 warnings, the one info of M3-o2, and 31 infos of the Slint compiler that a binding sets a property to its default value |
| `lco-theme conformance themes/flow --bundled --builtin themes --lib themes/lco` | "conformance ok" (with `items-per-game`); it failed on Search before ab9daa6 (above) |
| `lco-theme screens --require 1.2 themes/flow --builtin themes --lib themes/lco --user /nonexistent` | "flow: screens ok for 1.2" |
| `tests/golden/run.sh --theme flow --twice` | 6 PASS, twice (above) |
| `tests/bench/frame-bench.sh --theme flow`, twice, then `frame-bench.sh bench_frame_flow` | `PASS bench_frame_flow` each time: runs 1 and 2 against provisional bounds, run 3 against the final ones (numbers above) |
| `nice -n 15 cargo test -j 6 -p lco-themes --test look_flow` | 10 passed (`look-flow-5.log`) |
| `python3 scripts/check-docs.py --strict` with this record | ok |

Not run here: the e2e steps, `make golden` as a whole (the look's states and the harness self-tests were run), `make
bench`, `make check-slow` as a whole (the look's bench was run alone), `SLOW=1 make check-all` (the gate's, after the
host's merge) and anything in the real app.

**Defaults chosen** (this merge's own; the part's are in [flow.md](flow.md) "Defaults chosen"):

- **M3-1** The look's own row becomes the slot window, rather than Search switching to the widget library's `HRow`:
  `HRow` has no pinned slot with the 44 px shift after the focus, no grow of the focused tile and no wide tile, which
  are Flow's row (spec 3.1); D-3 keeps the row math in the look, and spec 0, item 2 names the `NavMath.window-*`
  helpers for it. Home and Search keep one row component.
- **M3-2** A key move that slides the row by more than 10 tiles lands at once, as the guide's "Jumps" asks; up to 10
  it glides as the part built it. 10 is the most Home's row can slide (10 recent games and the wide tile), so Home
  keeps every glide (LB/RB, LT/RT, B); only Search's longer moves (LT/RT, a new list of results) land at once. Until
  the next key or pointer move after such a jump, the row's other changes (the focus leaving for Search's keyboard)
  also show at once.
- **M3-3** The look's tests for phase perf's rules go into the look's own test file, not into `windowed.rs` (the
  host's in 6a), as M1-2 and M2-2.
- **M3-4** Runs 1 and 2 ran against provisional bounds, the largest of the existing tables, as M2-3; the final bounds
  come from the higher of the two runs by D-8, and run 3 checks them.
- **M3-5** The part's live test goes into T-31 as the part wrote ("part of T-31, about 15 minutes"), so T-31 takes 35
  minutes; its sound and frame points go into T-40 and T-42 as one sentence each (M2-4's way). The part's questions
  keep its words behind a short bold label.
- **M3-6** The part's five re-blessed goldens are listed in `tests/golden/UPDATED.txt` and signed and cleared at this
  merge, after looking at old and new (spec 8: only the merges and the gate write that file), the way phase 4's
  merges signed theirs.

**Self-check** (lean list):

- The merge's task is delivered: merged, the look on phase perf (the slot window in its own row, api 1.3, the two
  lines, the picker), conformance with `items-per-game`, the frame bench table with three runs, the exact texts
  applied, `make JOBS=6 check` green on the second run (the first failed on M3-o8, outside the merge), this record, the
  part's worktree removed. What is not done is in the open items.
- No write to real Lutris or console data, and no app binary run outside the hidden harness: see User data.
- No file, database or network work on the UI thread: the merge changes theme files, tests and docs only; no Rust code
  of the app.
- No panic on bad input: no app code changed; conformance ran the look in every data case (empty, one game, 5000,
  long names, right-to-left, no art, running, hidden, no trailer, unknown fields); the row draws nothing in a slot past
  the last result (`look_flow_search_window`, 3 results).
- No made-up value: the look shows what the API gives; the frame numbers are measured and named with their runs.
- No key in code, logs or test output: none is involved.
- Every shipped theme draws every screen: no screen was added; `conformance --bundled` passes on the look and on base.
- Focus never lost and B always goes back: conformance's Escape and focus checks pass on the look; phase 4's probe
  contract passes with Flow in the probe's place (above).
- Frame cost: no item per game outside the visible window on any place `items-per-game` measures, and a focus move
  in the row reads at most 4 rows (`look_flow_search_window`); the frame bench numbers are above.
- Its tests fail when the code is broken: the thirteen breaks in the table above, each exit 101.

**User data.** The listings of the four lutris-console user folders (path, size, mtime) at 14:39 and at 15:55
(`user-data-start.txt`, `user-data-end.txt` in the scratch folder, 154 entries each) differ: between 15:45:16 and
15:48:04 the console's own files changed (a new `theme-cache/base-a631cb6e3263016d.json`, the helper's `__pycache__`
written again, `app.lock`, the `-shm` and `-wal` files of its two databases, and `theme-boot.json` gone). The user
journal says why: the installed console was started from its desktop entry (unit `app-org.lutrisconsole.Console@...`)
at 15:45:16, on DP-2 with your pads, and ended by SIGKILL at 15:46:26, then started again at 15:47:56 and ended by
SIGKILL at 15:50:07. Those were your runs (the desktop entry, pads turned on during the run), not this merge's: nothing of this merge runs the installed binary or uses
the real `HOME` (in that window it ran the probe-contract tests on a scratch copy of the themes and the goldens inside
`tests/bench/run-hidden.sh`), and none of those files was opened. The installed helper's `__pycache__` had been stale
since the install at 11:54 and was not written during this merge's two `make check` runs (15:04 to 15:41), so the
lco-ui tests did not start the installed helper. The 15:47:56 start opened the safe screen; see M3-o10.
`~/.local/share/lutris/pga.db` kept its size and mtime (135168, 1795710700), `~/.local/bin/lutris-console` and
`~/.local/bin/lco-theme` theirs (61354872 and 45860216 bytes, mtime 1795856056), and `~/.config/lutris` does not exist.
Only `lco-theme` ran by hand (check, conformance, screens), with no display in its environment; the app (the frame
bench) and `lco-theme dev` (the goldens) ran only inside `tests/bench/run-hidden.sh`. No nested KWin or app of this
merge was left running. Nothing was installed.

**Clean-up.** The part's worktree `.worktrees/p6a-flow` (clean at 0791b85, 122 MB, no cargo target left) is removed;
the branch `phase6a-flow` is kept, and so are the part's scratch folders `~/Dev/sandbox/lco-phases/p6a-flow/`
and `p6a-flow-fix/` (35 MB, the logs, mutation runs and pictures its record names). This merge's two scratch copies of
the themes folder (10 MB) are deleted; its logs and pictures (15 MB) stay. No second cargo target was made. This
worktree's target is 68 GB after the checks (67 GB before this merge); it holds the bench build and its two
5000-game fixtures (`target/bench`, 2.6 GB), which the next looks' merges reuse; the fixtures stay until the phase's
clean-up.

### Merge 4: blades (the phase lead, label p6a-merge-blades, 2026-11-28)

**Merge.** `git merge --no-ff phase6a-blades` (head 7d7190c) into `phase6a` at 46bdb27 gave merge commit b566aea.
The part was cut from a4cb2b7, before phase perf. No conflicts: the part adds 53 new files (+4948:
`themes/silver-blades/`, `crates/lco-themes/tests/look_blades.rs`, `tests/golden/states-look-silver-blades.toml`, six
baselines in `tests/golden/states/silver-blades/`, [blades.md](blades.md)) and changes no existing file. `Cargo.lock`
is unchanged by `cargo check --workspace` (no `Cargo.toml` changed). The runner was stopped on 2026-11-28 right after
the flow merge and restarted; this task found no merge begun and no commit of its own, and started from 46bdb27.

**The look onto phase perf** (spec section 0, items 2 to 4; item 8 of "Exact text for phase 6a" in
[../phaseperf/record.md](../phaseperf/record.md)), a5c9859:

- `themes/silver-blades/theme.toml`: `api = "1.3"` (was "1.2"). The look binds no 1.4 member; the header of
  `theme.slint` names no API version.
- The two lines after `want-key` in the `GroupedRows` of `screens/library.slint` and of `screens/collection.slint`:
  `want-section-index: Library.selected-section-index;` and `want-in-section: Library.selected-in-section;` (the
  collection page shows `Library.groups` too, as M1-1).
- `screens/picker.slint` takes phase 4's last change to the probes' picker (2d2b398): a new `Picker.owner` while the
  layer is open starts the list again on `Picker.selected`. The look's picker plays no move sound at all (M4-o3), so
  the jump is silent.
- Nothing else needed changing. `lco-theme conformance --bundled` passed `items-per-game` already at the merge, before
  these changes (`conf-blades-0.log`). The look shows its games with `VGrid` (the Library, a collection, Hidden games,
  Search) and `GroupedRows` (the grouped Library and collection) of `themes/lco`, windowed by phase perf, and reads only
  public members of them (`cur`, `cur-x`, `cur-y`, `tile-w`, `take-focus` of `VGrid`; `sec`, `ci`, `on-header`, `zone`
  and `take-focus` of `GroupedRows`), which phase perf kept. Home's row repeats the games of `Library.shelves`, which
  the app fills with one shelf, Recently played, of at most `HOME_RECENT` = 10 games (`crates/lco-ui/src/hub.rs`), so
  it is a list of values (phase perf D-3; M4-9), and builds its tiles only in the visible window. With 200 and with 2000
  mock games the look builds the same number of items on every place `items-per-game` measures: at 1920x1080 Home 753,
  the Library 1257, the grouped Library 2117, Hidden 1209, Search 1605; at 1280x720 753, 1257, 2117, 1209, 1761 (the
  look scales with the window height, so both 16:9 sizes lay out the same).
- Tests for these rules, in the look's own test file (a6ae5b1, M4-1), each shown to fail once with the look's code
  broken (`mutate.py` in the scratch folder breaks one file, runs the one test and restores the file from git; logs
  `mutations.log` and `mut/M1-*.log` to `mut/M5-*.log`):

| Test | Checks | Broken | Failure |
|---|---|---|---|
| `look_blades_items_bounded` | `items-per-game` on the look at 1920x1080 and 1280x720 | Home's row over `Library.games` | "(1920, 1080): items-per-game: home builds 1135 items with 200 games and 4735 with 2000" |
| `look_blades_grouped_far` | game 250 of section 17 of twenty is focused and drawn in the grouped Library and a grouped collection; `api = "1.3"` | the two lines gone from `library.slint` | "library: the grouped view did not land on game 250 of section 17" (0 tiles, 1 expected) |
| | | the two lines gone from `collection.slint` | "collection: the grouped view did not land on game 250 of section 17" |
| | | `api = "1.2"` | "the look binds 1.3 members, so its theme.toml says api = \"1.3\"" |
| `look_blades_picker_new_owner` | after the field picker's fourth row, a new owner (the operators) starts on row 0 | no `changed owner` handler | "the operators start on row 0, the row the app names: [\"Picker.pick-id(op.3)\"]" |

**The part's probe contract.** Run again on the merged tree with Silver Blades standing in for the blades probe (a
scratch copy of `themes/` with the look in `_probe-blades` under the probe's id, `LCO_PROBE_THEMES` pointing at it),
`probe_input_contract` and `probe_params_pages` pass (`contract-blades.log`, 107 s). The roots check of
`probe.rs:306` (`t.ends_with("-blades")`) holds for the look's own id `silver-blades` too, so M2-o5 is about Orbit
only.

**Fixes for the check** (the part's own code, small, fixed here; the part's suite ran no fmt and no clippy):
a8c408d `cargo fmt` on `look_blades.rs`; cbec68f clippy's `cloned_ref_to_slice_refs` (`[want.clone()]` in
`look_blades_switch`, now `[want]`) and `needless_borrow` (in `look_blades_variants`), found by running both on
`lco-themes` before the first check.

**Exact text applied**, from [blades.md](blades.md) "Exact text for files this part does not own" and its record:

- 7aace59: `tests/golden/states.py` lists `states-look-silver-blades.toml` in `FILES` after the flow file (the host's
  pattern for every `states-look-*.toml` replaces the four at its merge); `states.py strict --write` then gave the
  seven lines the part's rectangles give in the generated block of `tests/golden/strict.txt`
  (`1280x720:states/silver-blades/silver-blades-<state> 0 596 1280 720  # hint-bar` for context-menu, game, home,
  library, main-menu and settings, and `1280x720:states/silver-blades/silver-blades-library 200 96 1060 150  #
  tab-strip`); `states.py check`: "70 states, 13 regions, strict.txt agrees".
- a09dbd8 and bb2da70: the two goldens the part re-blessed after its review (review r9: a1326af `silver-blades-library`
  and 4a37ff3 `silver-blades-context-menu`, whose `UPDATED.txt` lines were in its commit messages only) are listed in
  `tests/golden/UPDATED.txt` with the part's numbers and what changed on screen, then signed and cleared (as M3-6).
  Looked at old (b854b16) and new of each, with a mask of the changed pixels (`rebless/<state>-cmp.png`) and a 3x zoom
  of the changed area: the focused grouped tile's runner mark moved from inside the tile, where its chip showed only
  "...", to under the tile after the name, and the Favourite pill moved up; the tab strip, the hint bar and the menu
  are the same. At tolerance 0 the two baselines differ in 6723 and 6716 pixels (the part's run counted 6721 for the
  context menu).
- 8876a5a, [../final-round.md](../final-round.md) (M4-4): the part's four questions as Q-81 (the wrap at the ends of
  the blades), Q-82 (66 settings, not every number), Q-83 (the renamed font) and Q-84 (inherited palettes), with its
  defaults and costs; its live check as T-44 (the mouse on the blades and the variants, 10 min, in sitting 2a after
  T-43; M4-5 for its risk cell); its builder check as B-7 (phase 4 has B-6). One Silver Blades sentence each in T-31
  (the numbers to compare) and T-40 (the `chime` preset and the lists that stay silent; M4-6). The totals add up
  again: 1071 minutes (810 for the T rows, 261 for the S rows), sitting 2a 3 h 56 min; `scripts/check-docs.py
  --strict` checks the sums. No download.
- c2f49c7, `PLAN.md`: the part's line goes into the 6a row (M4-7).
- Not applied (M4-3): the part's `KNOWN_ZONES` text for the host's `crates/lco-themes/src/analyze.rs` and its hints for
  the zone `blades` in `lco-ui` (M4-o2), and the widget library's `moved` (M4-o3). `NAV_REACHABLE_ROUTES` lists
  `categories` already (phase 4's final head).

**Frame bench** (fa44e81): the `[silver-blades]` table in `tests/bench/frame-limits.toml` (id
`bench_frame_silver_blades`, dir `themes/silver-blades`, `runs = "a"`, the bounds above with their after numbers in
comments, and a comment that its tab switch is a root switch) and `silver-blades` at the end of `looks`, so
`frame-bench.sh --looks` and `make check-slow` run it; the row of `tests/bench/README.md` names it. `frame_report.py`
passes both saved runs with the final bounds, and run 3 passed live.

**Golden pictures.** None re-blessed by this merge (the part's two are signed above). The look's six states drawn on
the merged tree twice (`tests/golden/run.sh --theme silver-blades --twice`, `golden-blades-1.log`): six PASS against
the part's baselines, so phase perf's widgets and this merge's changes draw the same pictures at 1280 x 720.
With the look's file in `FILES`, `tests/golden/run.sh --self-test all` passes (exit 0, the same 13 PASS lines as at
the earlier merges, 16:51 to 16:58, `golden-selftest.log`).

**Check.** JOBS=6, `WAYLAND_DISPLAY` and `DISPLAY` unset. Logs in `~/Dev/sandbox/lco-phases/p6a-merge-blades/`.

| Command | Result |
|---|---|
| `nice -n 15 cargo clippy -j 6 -p lco-themes --all-targets -- -D warnings`, before the check (`clippy-themes-1.log`, `-2.log`) | failed on the part's `look_blades.rs` (two lints); fixed in cbec68f, then exit 0 |
| `make JOBS=6 check` at fa44e81 (`check-1.log`, 16:27 to 16:47) | passed (make printed no error; the log ends with the last doc test): the doc scripts and their self-tests ok, `cargo fmt --check` ok, both clippy runs ok, `cargo test` with `LCO_REQUIRE_SANDBOX=1`: 79 result lines, 2357 passed, 0 failed, 23 ignored; among them the eleven `look_blades_*` tests (and their font helper, ignored: `look_blades_font` runs it), the ten `look_flow_*`, seven `look_orbit_*` and ten `look_handheld_*` tests, `probe_input_contract`, `probe_themes_render` (no pending pair left), `theme_items_bounded`, `the_shipped_grouped_views_take_the_1_3_indices`, the text floor scan and `heap_trim_hands_free_pages_back` |
| `make JOBS=6 lint` at fa44e81 (`lint-1.log`) | LINT FAIL: `no_ignore` on the part's `#[ignore]`d `look_blades_font_probe`, which has no line in `tests/lint/ignore.allow`; fixed in c81e39c (a line like the one of `exec_orphan.rs`'s child helper) |
| the same at c81e39c (`lint-2.log`) | LINT PASS (18 scripts, 42 PASS lines) |
| `make JOBS=6 theme-check` (`theme-check.log`) | exit 0: audit-assets 0 problems (the look included), base check and conformance ok, screens ok for base and the probes |
| `lco-theme check themes/silver-blades --builtin themes --lib themes/lco --strict` (`check-blades-1.log`) | exit 3: 0 errors, the 11 `nav-zone` warnings and the `audio.ui_synth` info of M4-o2, and 8 infos of the Slint compiler that a binding sets a property to its default value; without `--strict` exit 0 |
| `lco-theme conformance themes/silver-blades --bundled --builtin themes --lib themes/lco` | "conformance ok" (with `items-per-game`), at the merge (`conf-blades-0.log`) and on the look on phase perf (`conf-blades-1.log`) |
| `lco-theme screens --require 1.2 themes/silver-blades --builtin themes --lib themes/lco --user /nonexistent` | "silver-blades: screens ok for 1.2" (api 1.3) |
| `tests/golden/run.sh --theme silver-blades --twice` | 6 PASS, twice (above) |
| `tests/golden/run.sh --self-test all` (`golden-selftest.log`) | exit 0, the same 13 PASS lines as at the earlier merges (16:51 to 16:58) |
| `tests/bench/frame-bench.sh --theme silver-blades`, twice, then `frame-bench.sh bench_frame_silver_blades` | `PASS bench_frame_silver_blades` each time: runs 1 and 2 against provisional bounds, run 3 against the final ones (numbers above) |
| `LCO_PROBE_THEMES=<scratch copy> cargo test -p lco-themes --test probe -- probe_input_contract probe_params_pages` | 2 passed (`contract-blades.log`, above) |
| `nice -n 15 cargo test -j 6 -p lco-themes --test look_blades` | 8 passed, 1 ignored at the merge (`look-blades-1.log`); the three new tests 3 passed (`look-blades-2.log`) |
| `python3 scripts/check-docs.py --strict` with this record | ok |

Not run here: the e2e steps, `make golden` as a whole (the look's states and the harness self-tests were run), `make
bench`, `make check-slow` as a whole (the look's bench was run alone), `SLOW=1 make check-all` (the gate's, after the
host's merge) and anything in the real app.

**Defaults chosen** (this merge's own; the part's are in [blades.md](blades.md) "Defaults chosen"):

- **M4-1** The look's tests for phase perf's rules go into the look's own test file, not into `windowed.rs` (the
  host's in 6a), as M1-2, M2-2 and M3-3.
- **M4-2** Runs 1 and 2 ran against provisional bounds, the largest of the existing tables, as M2-3; the final bounds
  come from the higher of the two runs by D-8 (rounded up to 0.01 ms), and run 3 checks them. The two scratch runs that
  looked for the root switch's cost (M4-o1) are not counted.
- **M4-3** The part's `KNOWN_ZONES` text is not applied here: the list names the zones the app builds hints for, and
  `lco-ui` has no hints for `blades` yet (the part's hint text is for the host too), so the names alone would silence
  a warning that is true. Both belong to the host's merge as one change (M4-o2). The warning does not fail the gate:
  the host's `theme-check` runs `lco-theme check` without `--strict`.
- **M4-4** The part's numbers mapped to free ones: its Q-48 to Q-51 are Q-81 to Q-84, its T-36 is T-44 and its B-6
  is B-7 (phase 4 has B-6); in its notes T-35 is T-42 and Q-47 is Q-64 (spec section 0, item 7).
- **M4-5** T-44's risk cell names the theme choice and its variant (set them back afterwards), as T-43 does, where
  the part wrote "none": the row picks a theme and steps its variants.
- **M4-6** T-31 and T-40 get one Silver Blades sentence each (the numbers to compare; the `chime` preset and the lists
  that stay silent), as the other three looks have theirs; the part sent none for them. No new time.
- **M4-7** The part's PLAN line goes into PLAN's 6a row behind a lead-in that names the looks merged so far (Handheld,
  Orbit, Flow, Silver Blades); the row's status ("Specified 2026-11-25, not built") stays the gate's to change.
- **M4-8** The part's six review tests and this merge's three tests are not added to section 5 of the spec, as at the
  earlier merges: they run in `make check`, and the gate's ids lint requires the two key tests only.
- **M4-9** Home's row over `Library.shelves` stays a repeater, not a slot window: the app sends one shelf of at most
  10 games (phase perf D-3 keeps the repeaters of lists of values), and the row builds its tiles only in view.
- **M4-10** The part's ignored font helper gets a line in `tests/lint/ignore.allow` (the host's file in 6a), the way
  `exec_orphan.rs`'s child helper has one, rather than a change to the part's test: `make lint` is part of the gate.

**Self-check** (lean list):

- The merge's task is delivered: merged, the look on phase perf (api 1.3, the two lines, the picker), conformance with
  `items-per-game`, the frame bench table with three runs, the exact texts applied (the host's two not applied, M4-3),
  `make JOBS=6 check` and `make JOBS=6 lint` green, this record, the part's worktree removed. What is not done is in
  the open items.
- No write to real Lutris or console data, and no app binary run outside the hidden harness: see User data.
- No file, database or network work on the UI thread: the merge changes theme files, tests, docs and one lint baseline
  line; no Rust code of the app.
- No panic on bad input: no app code changed; conformance ran the look in every data case (empty, one game, 5000,
  long names, right-to-left, no art, running, hidden, no trailer, unknown fields).
- No made-up value: the look shows what the API gives; the frame numbers are measured and named with their runs.
- No key in code, logs or test output: none is involved.
- Every shipped theme draws every screen: no screen was added; `conformance --bundled` passes on the look and on base.
- Focus never lost and B always goes back: conformance's Escape and focus checks pass on the look; phase 4's probe
  contract passes with Silver Blades in the probe's place (above).
- Frame cost: no item per game outside the visible window on any place `items-per-game` measures; the frame bench
  numbers are above.
- Its tests fail when the code is broken: the five breaks in the table above, each exit 101; the lint failed without
  the allow line.

**User data.** The listings of the four lutris-console user folders (path, size, mtime) at 16:09 and at 16:58 are the
same, and the same as the flow merge's end listing (`user-data-start.txt`, `user-data-end.txt` in the scratch folder,
154 entries each). `~/.local/share/lutris/pga.db` kept its size and mtime (135168, 1795710700),
`~/.local/bin/lutris-console` and `~/.local/bin/lco-theme` theirs (61354872 and 45860216 bytes, mtime 1795856056), and
`~/.config/lutris` does not exist. Only `lco-theme` ran by hand (check, conformance, screens), with no display in its
environment; the app (the frame bench) and `lco-theme dev` (the goldens) ran only inside `tests/bench/run-hidden.sh`.
No nested KWin or app of this merge was left running (a nested KWin started at 16:58 from the `pperf-after` worktree is
not this merge's). Nothing was installed.

**Clean-up.** The part's worktree `.worktrees/p6a-blades` (clean at 7d7190c, 122 MB, no cargo target) is removed; the
branch `phase6a-blades` is kept, and so are the part's scratch folders `~/Dev/sandbox/lco-phases/p6a-blades/`,
`p6a-blades-fix/` and `p6a-blades-review/` (51 MB, the logs, mutation runs and renders its record names). This merge's
scratch copy of the themes folder (6.3 MB) is deleted; its logs and pictures (2.8 MB) stay. No second cargo target was
made. This worktree's target is 70 GB after the checks (68 GB before this merge); it holds the bench build and its two
5000-game fixtures (`target/bench`, 2.6 GB), which stay until the phase's clean-up.

### Merge 5: host (the phase lead, label p6a-merge-host, 2026-11-28)

**Merge.** `git merge --no-ff phase6a-host` (head 047dad8) into `phase6a` at f5802a9 gave merge commit e8a0e96 (110
files). 25 files had conflicts with phase perf, phase 4's final head and the four look merges; each kept both sides:

- `Cargo.lock`: lco-ui's dependencies of both sides (`lco-audio`, `lco-base`); `cargo check` left the resolved file as
  it was.
- `Makefile`: both `.PHONY` lists; the host's `theme-check` loop over every shipped theme folder (`SHIPPED_THEMES`:
  no `_` folder, not `lco`); phase perf's `check-slow` (the slow suites, then `frame-bench.sh --looks`).
- `README.md`: the config block with phase 4's `lutris_python` and the host's `ui_sounds`, `ui_sound_volume`, `music`,
  `music_volume` and `idle_after_s`; the Settings sentence names `lutris_bin`, `lutris_python`, `library_sort` and
  `idle_after_s` as the keys the page cannot change. `crates/lco-core/src/config.rs`: both sides' fields and defaults.
- `crates/lco-desktop/src/power.rs`: phase 4's version (both sides made the same fix);
  `crates/lco-desktop/tests/private_bus.rs`: both tests (phase 4's LogOut loop, the host's PinAll and Sleep loop).
- `crates/lco-themes/src/conformance.rs`: both checks, phase perf's `items-per-game` and the host's
  `ambient-endless`, with both `Options` fields (on by default).
- `crates/lco-ui/src/api/golden_members.rs`: the host's version (it reads member lists through
  `lco_themes::members`), with phase perf's 1.3 as a snapshot and a 1.4 test (below).
- `crates/lco-ui/src/hub.rs`: `Bg` keeps phase perf's `Library` and gains the host's `Store`; both sides' fields;
  `refresh` runs phase perf's view steps, then the host's zone and sound sync; `tick` and `schedule` add the host's
  waiting sound, store timer and idle deadline to phase perf's. `crates/lco-ui/src/main.rs`: phase 4's window-state
  lines, then the host's focus, output and pointer events, then the keyboard path. `crates/lco-ui/src/e2e.rs`: the
  host's `wait_limit` beside phase 4's pointer commands.
- `docs/api.md`, `docs/themes/guide.md`: both sides' sections, the host's moved to 1.4 (a new guide section 3.3);
  `docs/themes/api-reference.md` regenerated.
- `tests/gate/owners.txt`, `tests/gate/run_id.py`, `tests/gate/step_files.txt`, `tests/lint/test_ids.py`: both
  blocks; the merge order is phase 4's ten, phase perf's four, then handheld, orbit, flow, blades and host;
  `run_id.py` sends a 6a e2e id to `tests/e2e/phase6a.sh` and phase 4's to `phase4.sh`.
- `tests/golden/states.py`: the host's pattern for `tests/golden/states-look-*.toml` in place of the look merges'
  list; `states.py check` says "70 states, 13 regions, strict.txt agrees", so no `strict --write` was needed.
- `tests/lint/ids.py` and `tests/lint/ids_selftest.sh`: phase perf's table and the 6a table of section 5 with its Step
  column (spec section 0, item 5): `check` ids are proved from `check.log`, `e2e-phase6a` ids from
  `e2e-phase6a.log`, `check-slow` ids from `check-slow.log` and required only when that log exists, a step the tool
  does not know stops it; the self-test `ids-reads-phase6a` gained five checks for it. `tests/lint/ignore.allow`: both,
  plus a line for the 1.3 snapshot writer (an ignored test run by hand).
- `themes/_golden-api13/theme.slint`: phase perf's (spec section 0, item 1); the host's 1.3 golden became
  `themes/_golden-api14`.
- `themes/base/components/grid.slint`: phase perf's windowed grid with the host's sound in `go()`;
  `themes/lco/widgets-organize.slint`: phase perf's `GroupedRows` with the host's `step()` and `stepped`.

**Onto phase perf** (spec section 0):

- Item 1, theme API 1.4 (and the nine items of "Exact text for phase 6a" in
  [../phaseperf/record.md](../phaseperf/record.md)), in the merge commit: `api-minor: 4`; line 1 of `api.slint` says
  `version 1.4`, with the 1.4 sentence, and its list ends `1.2, 1.3, 1.4.`; the two members' comments start `1.4:`;
  `API_MINOR` 4; `themes/_golden-api13/members-1.3.txt` written from phase perf's `api.slint`
  (`git show 010e970:themes/lco/api.slint`: the 1.2 list and the two `Library` members, 836 lines); the new
  `themes/_golden-api14` reads `Motion.idle` and `Params.aspect` (`LCO_BLESS_GOLDEN=1 cargo test -p lco-ui
  golden_members` changed nothing after it); `OLDER` in `api_merge.rs` gains `_golden-api14`; `api_version_rules`
  checks 1.5; the host's `theme_api13_golden` is `theme_api14_golden`. Base and the probes stay `api = "1.3"`, so
  `theme_base.rs` is unchanged. The e2e theme `_idle` declares 1.4 (it binds `Motion.idle`); `_sounds` and `_store`
  stay 1.3 (M5-1). The host's comments that said 1.3 for its members (`idle.rs`, `manifest.rs`, `api/fill.rs`,
  `lco-theme.rs`, `mock.rs`) say 1.4.
- Items 2 and 3 (windowed lists, the looks' api): the host's theme changes are the sound calls in base (Home's shelf,
  the grid's `go()`, `FormPage`, `SidePanel`, the context menu, `GroupedRows.stepped`), the menus' sound line of this
  merge, `_golden-api14` (no list) and the three e2e test themes (no list of games). Base's `GameGrid` and the
  widgets' `HRow`, `VGrid` and `GroupedRows` stay as phase perf left them (the host added a callback and moved the
  key handling of `GroupedRows` into a function; no repeater changed). `conformance --bundled` with `items-per-game`
  passes on base and the four looks (Check).
- Item 5 (the UI code is phase perf's): the host's hooks sit on phase perf's hub. A focus change reaches the audio
  engine through `sync_sound`: the layer count, the route name, the focus and game flags and the route's music
  source, which `SoundBridge` keeps for 10 s (host H-7); nothing grows with the library. The ThemeStore's reads and
  writes run on `bg` (`Bg::Store`). `ids.py` reads section 5 with its Step column (above).
- Item 6 (no sound from the frame table): checked by reading, not run (`scripts/live-frames.sh` opens the console in
  your session). The script copies a fixture it checked to hold `.lco-fixture` at its root (`cp -a`) and points
  `XDG_DATA_HOME` into the copy, so `lco_audio::choose` gives the fake sink; it also sets `LGUI_FIXTURE`, which makes
  `lco_desktop::fakes_required()` true, and that forces the fake sink as well. The script is unchanged.
- Item 7 (final-round ids): Q-61 to Q-64 and T-40 to T-42 are in `docs/final-round.md` under these numbers since
  the phase lead took phase perf (0c43747); the part's T-33 and T-34 are T-40 and T-41, its Q-44 to Q-47 are Q-61 to
  Q-64, and its H-6 question is Q-85 (below).
- Item 8 (the scope cut): the merge adds nothing to `[media.slots]` and no hook for a dropped feature.

**Exact text applied.** From [host.md](host.md) "Text for files this part does not own":

- 7ac93b8, `crates/lco-input/src/reader.rs`: SDL's gamepad type names are matched by "nintendo", "joycon" and
  "gamecube" (every Nintendo name has "nintendo"), and the `ALLOWED` entry of `theme_no_look_id_in_rust` is dropped;
  the test's self-check now plants that line in `reader.rs` and expects it found. A row `NintendoSwitchJoyconLeft`
  in `family_table` keeps the family.
- `docs/phase6a/record.md`: the spec's D-1 to D-9 and the part's H-1 to H-7, under Defaults chosen below (numbers
  mapped). `docs/final-round.md`: the H-6 question as Q-85 (the next free number). `PLAN.md`: the 6a row's status
  (M5-12).

From the look merges' records, the texts sent to the host's files:

- b884607, M2-o5 (orbit): the probe contract's roots rule holds for the id `orbit` itself (looks.rs installs each look
  under its own id); before it `look_input_contract` failed with "orbit: the manifest's [nav] lb_rb says roots true,
  against the look of 7.4".
- 669caec, M4-o2 (blades): `"blades"` in `KNOWN_ZONES`, and `hints_for` gives the blade strip (layer none) A Open,
  B Back, Left/Right Switch and Guide Main menu; `lco-theme check themes/silver-blades --strict` now exits 0 (it gave
  11 `nav-zone` warnings). `roots`, `hub` and `strip` are not added (M5-4). New tests:
  `the_blade_strip_has_its_own_prompts` (lco-ui) and `every_literal_zone_a_look_writes_has_hints` (looks.rs).
- fa13e4c, M1-o5, M2-o4, M3-o4 and M4-o5 (the flow part's text): `lco-theme screens --require 1.2` without a folder
  checks every folder of the built-in themes folder that has a `theme.toml` except the test themes (`_*`), the
  `_probe-*` ones included, so `make theme-check` covers base, the four looks and the probes; new test
  `screens_require_without_a_folder_checks_the_looks_and_skips_test_themes` (a look without a request-1 screen fails
  the scan, a `_test-*` folder with the same hole is skipped).
- a32a40b, M4-o3 (blades): the shared `ContextMenu` reports `moved` since the host's branch, so Silver Blades'
  context menu and submenu add `moved(i) => { Lco.sound("move"); }`; so do Handheld's two menus and base's submenu
  (M5-6). New test `every_look_menu_sounds_once_on_a_real_move` (looks.rs: Down, Up, Up on each look's two menus give
  one, one and no move sound; it failed for Handheld and Silver Blades before the change); `base_sounds_only_on_a_real_move`
  gained the submenu. T-40's Silver Blades sentence says so.
- cd1aaf0, M1-o6, M2-o7, M3-o7 and M4-o6: `Makefile`, `README.md` and `tests/check-all.sh` say `make check-slow` runs
  the benches of the four probes and the four looks (about 4 minutes; SLOW=1 adds about 6), and what `theme-check`
  covers.
- M2-o6 (orbit): checked, nothing to change: only base binds `GroupedRows.stepped`; Orbit's grouped Library and
  collection keep their `CursorSound`, and Handheld, Flow and Silver Blades their own sound code, so no move plays
  two sounds.

Not applied: M1-o3's first point and M3-o3 (the `GroupedRows` ring clip, M5-9), M2-o3 and M4-o4 (the palette
proposal; Q-84 asks, M5-10), M1-o4 (a mock flag for a flat Library golden: a request, no text) and M2-o9 (a look's
colour, not the host's file).

**Fixes for the check:** 51fafee, owner rows for `bench_frame_handheld`, `_orbit`, `_flow` and `_silver_blades`
(each under the merge that added its bench table): the first `make lint` failed in `lint_test_ids` with "no row in
tests/gate/owners.txt" for the four, since `ids.py` now reads the 6a table.

**Frame bench** (no table changes: the host brings no theme with a bench of its own): two runs of base (runs A and
B) and of the four looks (run A) at 51fafee; every case passed its bound. The numbers and phase perf's aims are in
"The host (merge 5)" under Frame bench of the looks above: the CPU numbers are inside the spread of the earlier runs
but four small ones, so the host's code adds no CPU cost per frame the bench sees; base's memory is 7 to 17 MB above
phase perf's gate; the misses of the aims are open item M5-o2.

**Golden pictures.** None re-blessed. `tests/golden/run.sh --theme <id> --twice` on the merged tree at 51fafee
(`golden-base.log`, `golden-handheld.log`, `golden-silver-blades.log`, 18:37 to 18:43): base's 43 pairs (its context
menus and `submenu-status` among them), Handheld's 8 and Silver Blades' 6 PASS, each drawn twice the same and equal
to its stored picture; the probes' pairs passed in `probe_themes_render` (`make check`). Orbit's and Flow's states were
not drawn here: this merge changed none of their files, and the widget library's change adds two callbacks and moves
`GroupedRows`' key handling into a function with the same steps.

**Check.** JOBS=6, `WAYLAND_DISPLAY` and `DISPLAY` unset. Logs in `~/Dev/sandbox/lco-phases/p6a-merge-host/`.

| Command | Result |
|---|---|
| `cargo check` runs after the resolution (`cargo-check-1.log` to `-3.log`, the last with lco-ui's `e2e`) | finished; `Cargo.lock` the same as the resolved file |
| `make JOBS=6 check` at cd1aaf0 (`check-1.log`, 17:48 to 18:11) | passed (make printed no error; the log ends with the last doc test): the doc scripts and their self-tests ok, `gen-theme-api-doc.py --check` ok, `cargo fmt --check` ok, both clippy runs ok, `cargo test` with `LCO_REQUIRE_SANDBOX=1` and without `LCO_LOOKS_PENDING`: 84 result lines, 2409 passed, 0 failed, 24 ignored; among them the `audio_*`, `idle_*` and `theme_*` tests of section 5, `look_nav_differs`, `look_input_contract` and `look_params_pages` on the four real looks, the looks' own tests, `probe_input_contract`, `probe_themes_render`, `theme_items_bounded` and `heap_trim_hands_free_pages_back` |
| `make JOBS=6 lint` at cd1aaf0 (`lint-1.log`) | LINT FAIL: `lint_test_ids` and `lint_check_partial_steps_by_merge`, the four bench ids without an owner row; fixed in 51fafee |
| the same at 51fafee (`lint-2.log`) | LINT PASS (18 scripts, 43 PASS lines, `ids-reads-phase6a` among them) |
| `make JOBS=6 theme-check` (`theme-check-1.log`) | exit 0: audit-assets 0 problems (themes and `tests/e2e/themes`); `check` and `conformance --bundled` ok on base, flow, handheld, orbit and silver-blades; `screens --require 1.2` ok for the four probes, base and the four looks |
| `make JOBS=6 e2e-phase6a` (`e2e-phase6a-1.log`, 18:21 to 18:23) | 5 passed, 0 failed: `e2e_looks_switch_live` (through the four real looks), `e2e_motion_idle`, `e2e_music_gates`, `e2e_sounds_logged`, `e2e_theme_store_restart` |
| `lco-theme check themes/<id> --strict` for base and the four looks (`check-strict-<id>.log`) | exit 0 each, 0 errors, 0 warnings (only the Slint compiler's infos) |
| `python3 tests/golden/states.py check` | "70 states, 13 regions, strict.txt agrees" |
| `tests/bench/frame-bench.sh` and `--theme handheld --theme orbit --theme flow --theme silver-blades`, twice (`frame-<n>-base.log`, `frame-<n>-looks.log`) | `PASS bench_frame_base` twice and `PASS bench_frame_handheld`, `_orbit`, `_flow`, `_silver_blades` twice (18:27 to 18:36; numbers above) |
| `python3 scripts/check-docs.py --strict` with this record | ok (and `tests/lint/docs_phase4.py`: PASS) |

Breaks, each made once and restored (the file back from a copy, `git diff` clean after):

| Break | Test | Result |
|---|---|---|
| the default scan of `screens --require` back to base and `_probe-*` | `screens_require_without_a_folder_checks_the_looks_and_skips_test_themes` | failed (exit 0, not 1) |
| `"blades"` taken out of `KNOWN_ZONES` | `every_literal_zone_a_look_writes_has_hints`, `the_blade_strip_has_its_own_prompts` | both failed; `lco-theme check themes/silver-blades` gave the 11 warnings again |
| the blade-strip branch of `hints_for` off | `the_blade_strip_has_its_own_prompts` | failed |
| `\|\| t.contains("switch")` back in `reader.rs` | `theme_no_look_id_in_rust` | failed, naming `crates/lco-input/src/reader.rs:287` |
| `ids.py` proving every 6a id from `check.log` | `tests/lint/ids_selftest.sh` | 4 FAIL lines of `ids-reads-phase6a` (`e2e_motion_idle`, `e2e_sounds_logged`, `bench_frame_silver_blades`, the `--step check-slow` list) |
| the menus' `moved` line absent (before a32a40b) | `every_look_menu_sounds_once_on_a_real_move` | failed, 8 lines (Handheld and Silver Blades, both menus, Down and Up) |
| base's submenu line taken out | `base_sounds_only_on_a_real_move` | failed ("submenu: a step") |
| the roots rule before b884607 | `look_input_contract` | failed (orbit, above) |

Not run here: `make golden` as a whole, `make golden-api`, `make golden-real`, `make bench` as a whole (its
`bench_frame_base` ran), `make check-slow` as a whole (the looks' benches ran alone), the other e2e steps,
`SLOW=1 make check-all` (the phase gate) and anything in the real app.

**Defaults chosen.** The spec's (the host's text for this record; its numbers mapped by spec section 0, item 7):

- D-1 Sounds: synthesised presets, on in the four looks, UI volume 85 (gain 0.42), base silent; no download (Q-61).
- D-2 Music: none ships; your own files in user-assets/<theme-id>/music/; on, volume 80; pause when not in front,
  stop during a game, close the output after 45 s of silence (Q-62).
- D-3 Row math in each look, not in themes/lco/nav.slint.
- D-4 Ambient motion is finite in the looks; Motion.idle after 60 s without input, window not in front, a game
  running, or the screen off or locked (Q-63).
- D-5 Navigation choices (Q-18): Silver Blades switches with LB/RB and Left/Right on the tab strip; Flow launches
  on A with no detail page (Details on Down twice); Handheld opens search on Y.
- D-6 Names and fonts: Handheld, Orbit, Flow, Silver Blades; Open Sans, Noto Sans, Open Sans Condensed (Q-64).
- D-7 ThemeStore saved per theme in state.db: 256 keys, 4 KB per value, 2 s debounce (Q-43 answered).
- D-8 Params.aspect is added with Motion.idle (API 1.4, since phase perf took 1.3) though no look uses it yet.
- D-9 Probes stay as test themes; the looks are new folders.
- H-1 to H-7: see [host.md](host.md), "Defaults chosen" (its T-33 is T-40 here).

This merge's own:

- **M5-1** The e2e test themes `_sounds` and `_store` stay `api = "1.3"`: they bind no 1.4 member, and a theme
  declares the lowest version it needs. `_idle` binds `Motion.idle` and declares 1.4.
- **M5-2** `states.py` takes the host's pattern for the look files in place of the list the look merges kept (the
  same four files, read in name order).
- **M5-3** `power.rs` keeps phase 4's text (the same fix on both sides); `private_bus.rs` keeps both tests.
- **M5-4** Of the blades part's `KNOWN_ZONES` text only `"blades"` is added: the list names the zones the app has
  hints for, and the part sent hints for the blade strip alone. `roots`, `hub` and `strip` (zones of the
  other looks' Home pages) would hide a warning that is true; the looks write them through a property, which the scan
  does not read, so no warning shows today either way.
- **M5-5** The blade strip's hints put A and B first, as every zone of `hints.rs` does, then Left/Right (glyph
  `dpad-h`) and Guide; LB and RB, which do the same as Left/Right, get no hint of their own.
- **M5-6** M4-o3's line also goes into Handheld's context menu and submenu and base's submenu: the same widget, silent
  for the same reason, and spec 3.1 asks for a sound on every real move. Orbit and Flow already played theirs.
- **M5-7** The look-id lint keeps its `ALLOWED` list, empty, so a later line that needs one has the place.
- **M5-8** The owner rows of the four look benches go under the merge that added each table.
- **M5-9** The `GroupedRows` ring clip (M1-o3's first point and M3-o3's text) is not applied: either way it changes
  every grouped Library picture of base, the four probes and the four looks (the mock groups by runner in every
  case), and each changed picture must be looked at before a re-bless. Open item M5-o1.
- **M5-10** The palettes stay as they are (M2-o3, M4-o4): the part's change is a proposal, and Q-84 asks you;
  its default is "Listed as today".
- **M5-11** The new tests of this merge are not added to section 5 of the spec (as M4-8): they run in `make check`.
- **M5-12** PLAN's 6a row says all five parts are merged and the phase gate has not run; its open list names the lists
  that stay silent, the frame aims the looks miss and the live checks.
- **M5-13** The host has no look of its own, so the frame bench ran base (as `make bench` runs it, runs A and B) and
  the four looks (run A): the host's code (sounds, music gates, idle) runs under each.
- **M5-14** M3-o10 (quick closes open the safe screen) is not changed: it is phase 3's boot guard and no part sent
  text for it. The default stays (a start is good after 120 s) and Q-86 asks you.

**Self-check** (lean list):

- The merge's task is delivered: merged, conflicts resolved keeping both sides, API 1.4, the exact texts applied (the
  ones not applied are named with their reasons), `make JOBS=6 check`, `make JOBS=6 lint`, `theme-check` and
  `e2e-phase6a` green, the frame bench recorded, this record, the part's worktree removed. What is not done is in the
  open items.
- No write to real Lutris or console data, and no app binary run outside the hidden harness: see User data.
- No file, database or network work on the UI thread: this merge's own Rust code is a hint table row, a zone name, a
  CLI folder filter and a match on a type name; the host's hooks keep the ThemeStore on `bg` and do no work per
  focus move that grows with the library (above). (Correction at the review, p6a-rv-safety-5: this was wrong. The
  host's sound bridge looked up a sound's files on the UI thread at every sound, and listed the music folder there
  every 10 s. Since 0d865ce the engine thread does both.)
- No panic on bad input: the new code reads strings and folder names; `screens --require` skips a folder without a
  `theme.toml` as before.
- No made-up value: the hints name what the keys do on the strip; the frame numbers are measured and named with their
  runs.
- No key in code, logs or test output: none is involved.
- Every shipped theme draws every screen: `screens --require 1.2` now checks the four looks too, and passes;
  `conformance --bundled` passes on base and the four looks.
- Focus never lost and B always goes back: `look_input_contract` and conformance pass on the four looks; the menu
  sound change adds a callback only.
- Frame cost: `items-per-game` passes on base and the four looks; the frame bench numbers are above.
- Its tests fail when the code is broken: the breaks in the table above.

**User data.** The listings of the four lutris-console user folders (path, size, mtime) at 17:03 and at 18:45 are the
same (`user-data-start.txt`, `user-data-end.txt` in the scratch folder, 154 entries each, the same as the blades
merge's end listing). `~/.local/share/lutris/pga.db` kept its size and mtime (135168, 1795710700),
`~/.local/bin/lutris-console` and `~/.local/bin/lco-theme` theirs (61354872 and 45860216 bytes, mtime 1795856056), and
`~/.config/lutris` does not exist. Only `lco-theme` ran by hand (check, conformance, screens), with no display in its
environment; the app (the frame bench, the e2e step) and `lco-theme dev` (the goldens) ran only inside
`tests/bench/run-hidden.sh`. No process of this merge was left running (the builds seen at the end were another
worktree's, `pperf-after-review`). Nothing was installed.

**Clean-up.** The part's worktree `.worktrees/p6a-host` (clean at 047dad8, 119 MB, no cargo target) is removed; the
branch `phase6a-host` is kept, and so are the part's scratch folders `~/Dev/sandbox/lco-phases/p6a-host/`,
`p6a-host-fix/` and `p6a-host-review/` (1.6 MB, the logs its record names). This merge's scratch folder keeps its logs,
bench reports and the conflict copies (3.5 MB). No second cargo target was made. This worktree's target is 133 GB after
the checks (70 GB after the blades merge): the debug builds of the merged tree with the new crate (`target/debug/deps`
108 GB) and the bench build with its two fixtures (`target/bench`, 3.2 GB); they stay for the phase gate and its
clean-up.

### Take of phaseperf-after (the phase lead, label p6a-take-fix, 2026-11-28)

On 2026-11-28 the lead fixed two things of the installed phase perf build on `phaseperf-after` (its record is "After
the install" in [../phaseperf/record.md](../phaseperf/record.md)): B in a grouped Library put the highlight on another
game, and the boot guard counted a start as good only after 120 s. This take brings both into `phase6a` before its
gate. Logs, scripts and pictures: `~/Dev/sandbox/lco-phases/p6a-take-fix/`.

**Merge.** `lco-workflows/state/perf-after.ready` said `ready 9b793c8` at 20:41 (waited from 18:47). `git merge
--no-ff 9b793c8` into `phase6a` at bb0b13e gave merge commit 4469507 (20 files): `phaseperf-after`'s 09e5394 (the two
fixes), 608356d (the review's fix: a tab switch pushes the selected place even when its index was pushed last), and
6c25f2f and 9b793c8 (its record). Two files had conflicts, both docs; each kept both sides:

- `docs/api.md`: the hardening note (15) names the new test hook `LCO_E2E_VIEW_DELAY_MS`, beside 6a's (8) (the
  ThemeStore saved per theme); the section "Phase perf, after the install" goes after phase perf's gate section and
  before "Phase 6a", and its boot guard line points to Q-87.
- `docs/final-round.md`: 6a's Q-61 to Q-86 stay; the fix's Q-61 (the boot guard's rule for a screen that reports no
  frames) is Q-87, the next free number (spec section 0, item 7: a part's record keeps its numbers and the merge maps
  them, so `docs/phaseperf/record.md` still says Q-61). Q-86 (quick closes open the safe screen, M3-o10) says what the
  fix changed: a start counts as good once it has run 30 s, so only closes within 30 s count as unfinished; its
  question stays (count a start as good at its first drawn page with the focus?), default "As today (30 s)". The
  total is 1072 minutes, 17 h 52 min: 6a's 810 for the T rows and the fix's 262 for the S rows (its S-7 is 7 minutes,
  was 6); `check-docs` adds up the rows and the sittings.

The code merged without a conflict. `NavRemember` calls the fix's `Hub::theme_remember` inside 6a's `react_inner`;
6a's `after_event` plays a host sound from the nav mark (route, params, depth, layers) and from a few events, and
neither a dropped `Nav.remember` nor a forced push of `Library.selected-index` changes them. `app.rs` has the fix's
`GOOD_AFTER` (30 s) and `good_start_timer` beside 6a's code; `main.rs`, `e2e.rs`, `api/host.rs`, `api/nav.rs`, the
Makefile, README and `docs/themes/guide.md` took both sides' hunks. `cargo check --workspace --all-targets` and `cargo
check -p lco-ui --features e2e --all-targets` passed and left `Cargo.lock` as it was.

**The 120 s tick in this phase's tests and scripts.** None waits for it. A grep of 6a's files (`tests/e2e/phase6a.sh`,
`tests/e2e/phase6a/`, the e2e themes `_idle`, `_sounds` and `_store`, `crates/lco-themes/tests/phase6a.rs`, `looks.rs`
and `look_*.rs`, `crates/lco-ui/src/hub_tests_6a.rs`, `audio_bridge.rs`, `idle.rs`, `theme_store.rs`, `hub_sound.rs`,
`tests/check-all.sh`, `tests/gate/`) for `boot`, `GOOD_AFTER`, `wait boot-guard`, `LCO_E2E_PRODUCTION` and the numbers
120, 150 and 240 found no wait on the boot guard; the only waits are the fix's own (`tests/e2e/startup.sh`, 60 s).
Text that still said the old time: README's `make e2e-startup` line (2f04a0f, below) and Q-86 (in the merge). M3-o10
and M5-14 of this record stay as written, with M6-o3 under Open items.

**Fixes for the check:**

- 2f04a0f: README's `make e2e-startup` line said "a 2.5 min production start"; it says 35 s, with the good line at 30 s.
- fe1a248: `make golden-real` failed on `theme-picker` (934295 px, 25.3 %): since the looks were merged, the real app's
  theme picker lists Flow, Handheld, Orbit and Silver Blades under Base. No 6a merge had run `golden-real`, so the
  failure is older than this merge. Looked at the old and the new picture side by side (`rebless/` in the scratch):
  the four new rows are the change; Text size, Motion, the palette line and the hint bar are the same. Re-blessed with
  `tests/golden/real.sh --update` (only `theme-picker` UPDATED); two renders are equal, and `real.sh --twice` passes.

**Check.** JOBS=6, `WAYLAND_DISPLAY` and `DISPLAY` unset, nothing else of mine running beside each step.

| Command | Result |
|---|---|
| `make JOBS=6 check` at 4469507 (`check-1.log`, 20:44 to 21:08) | passed: check-docs and its self-tests, the secret and asset checks, `gen-theme-api-doc.py --check`, `cargo fmt --check`, both clippy runs, `cargo test` with `LCO_REQUIRE_SANDBOX=1`: 84 result lines, 2422 passed, 0 failed, 24 ignored (the host merge had 2409; the fix brings 13 tests) |
| the fix's tests by name (`fix-tests-1.log`) | 14 passed: `ui_back_to_a_grouped_view_keeps_the_game`, `_filtered_`, `_collection_page_`, `_the_hidden_view_`, `ui_back_after_a_reload_tells_the_theme_the_new_place`, `ui_library_from_home_keeps_the_game_of_a_sorted_view`, `ui_remember_reads_the_shown_rows`, the two `ui_tab_switch_*`, `ui_view_delay_hook_holds_the_answer_back`, `the_view_delay_hook_needs_a_script_run`, `the_boot_guard_counts_a_start_as_good_after_30_s`, `the_boot_guard_keeps_the_record_of_a_theme_without_focus`, and the older `the_boot_guard_logs_what_it_saw_a_bounded_number_of_times_and_ends_once_good` |
| `make JOBS=6 e2e-library` (`e2e-library-1.log`, 60 s with the build; again after the breaks, `e2e-library-2.log`) | LIBRARY E2E PASS both times: the long list run with the fix's tab click ("3 / 6" drawn, A opens Blue Harbor, B comes back on it), and the grouped run, which kept 901010 and 901034 with "view is on its way" both times and the hook armed |
| `make JOBS=6 e2e-startup` (`e2e-startup-1.log`) | STARTUP E2E PASS in 77 s; the production start's good line came 32 s after the start |
| `make JOBS=6 lint` | LINT PASS (18 scripts, 43 PASS lines) |
| `make JOBS=6 e2e-phase6a` | 5 passed, 0 failed |
| `make JOBS=6 e2e-themes` | THEMES E2E PASS (the boot guard runs 5 and 6 among them) |
| `make JOBS=6 golden-real` | FAIL on `theme-picker` (above); after fe1a248, `tests/golden/real.sh --twice` passes: the 8 scenarios 0 px, the 7 state rows PASS |
| `make JOBS=6 golden-api` | 0 px on every sheet |
| `python3 scripts/check-docs.py`, also `--strict` | ok |

Breaks in the merged tree, each made once and restored (`git diff` clean after; logs in `breaks/`):

| Break | Test | Result |
|---|---|---|
| the opening rule of `theme_remember` off (`&& false`) | the fix's hub tests | 5 failed: grouped, filtered, from Home, after a reload, collection |
| the forced push after a tab switch taken out | the same | the two `ui_tab_switch_*` failed |
| `GOOD_AFTER` back at 120 s | the boot guard tests | `the_boot_guard_counts_a_start_as_good_after_30_s` failed ("31 s: the start counted as good, the record is gone") |
| the pre-merge hub logic (no opening rule, the hub's list read, no forced push), the hook kept | `tests/e2e/library.sh` | failed as the fix's record says: the tab click (A opened Bench Sleeper, "3 / 6" not drawn) and the grouped run (901028 came back on 901020, no "view is on its way") |

**The new scenario with the console looks.** The grouped run of `tests/e2e/library.sh` cannot choose a theme: it runs
base, with base's key paths and base's hub line ("view is on its way" comes only from `Nav.remember`, which only base
calls on a list page). So it ran on base (above), and a scratch copy (`looks-library.sh`) ran the fix's two new steps
with each look selected: switched as `e2e_looks_switch_live` does, the Library opened with `go library`, `expect
sections 0` right after B in place of the hub line (the page opened before its lists), and a last A that must open
the selected game.

| Look | Tab click: A opens Blue Harbor, B comes back on it | B from a game page, grouped by runner, lists held back 400 ms |
|---|---|---|
| Handheld, Orbit, Flow, Silver Blades | pass | **fail**: B comes back on the first game (Distant Forge 0004, 901004), not on 901010 |

The failure is older than this merge: the looks never tell the hub their place on a list page (M6-o1). The same
happens with no grouping and no hook (`looks-flat.sh`: base keeps 900004 at index 3; the four looks and the four probes
come back on 900002, index 0), and the same with the pre-merge hub logic (Handheld, flat and grouped).

Not run here: `make golden` (the mock goldens; this merge changed no theme, widget or mock code), `make bench` and
`check-slow` (no screen, theme or model path changed, so the frame cost rule does not apply: the forced push is one
more push of one property when a page's view comes), the other e2e steps, `SLOW=1 make check-all` (the phase gate),
and anything on your desktop.

**Defaults chosen.**

- **M6-1** Q-86 keeps its question, with the fix's 30 s as today's answer (6a asked; the fix shortened the window).
- **M6-2** The fix's Q-61 is Q-87 here; `docs/api.md` says Q-87; the fix's record keeps Q-61.
- **M6-3** M6-o1 is recorded, not fixed: it is not this merge's, and a fix changes every shipped theme but base, or the
  hub's rule for a theme that does not call `Nav.remember`, with tests and a frame bench.
- **M6-4** The theme picker's real golden is re-blessed here, after looking at it, so the gate does not stop on a
  picture that shows what 6a built.
- **M6-5** The looks' runs of the new scenario stay a scratch script, not a gate step: the grouped one fails until
  M6-o1 is fixed, and it is the test for that fix.

None of these is a question for you, so `docs/final-round.md` gets none.

**Self-check** (lean list):

- Delivered: the merge with both fixes and the review's, the conflicts resolved keeping both sides, `make JOBS=6
  check` green, the fix's hub tests, its e2e scenario (on base) and `e2e-startup` run, the looks tried (M6-o1), this
  record. The README line and the golden are fixed in their own commits.
- No write to real Lutris or console data: see User data. No app run outside `tests/bench/run-hidden.sh`.
- No file, database or network work on the UI thread: this task's own changes are a README line and a picture; the
  fix keeps the hook's sleep on `lco-view`.
- No panic on bad input, no made-up value, no key: nothing new is shown or read.
- Every shipped theme draws every screen: no theme changed; `e2e-phase6a` (the switch through the four looks) passes.
- Focus and B: base keeps the game on B (the e2e); the looks do not (M6-o1, older).
- The tests fail when the code is broken: the breaks above.

**User data.** The listing (names, sizes, mtimes; no file opened) of the four lutris-console user folders, pga.db,
the two installed programs and `~/.config/lutris` at 20:41 and 21:42 (`user-data-start.txt`, `user-data-end.txt`):
pga.db the same (135168, 1795710700), `~/.config/lutris` absent. The installed program, its helper and its shipped
themes changed at 20:55:36: the install of 9b793c8 (`.worktrees/installed` is at 9b793c8), another task's. This task
installed nothing and ran no install script.

**Clean-up.** No second cargo target. The scratch folder (211 MB) keeps its logs, scripts, pictures and the fixtures of
its hidden runs; they and the e2e outputs under `target/` stay for the phase's clean-up. This worktree's target is 134
GB. No process of mine is left running.

**Open items:** M6-o1 to M6-o3 under Open items above.


## The gate (the phase lead, label p6a-gate, 2026-11-28 and 29)

After the five merges and the take of phaseperf-after the gate went through "Done when" of [the spec](../phase6a-spec.md)
section 6 and the ids of its section 5, built what was missing, ran `SLOW=1 make JOBS=6 check-all`, fixed what failed
and wrote the docs. Every log named here is in the gate's scratch, `~/Dev/sandbox/lco-phases/p6a-gate/`.
JOBS=6, `WAYLAND_DISPLAY` and `DISPLAY` unset for every command.

### What the gate built

- **5261280, B in the console looks comes back on the game** (M6-o1). On a Library-type page (`library`,
  `collection`, `hidden`) the hub now files the game a theme selects (`Library.select`, `select-key`, `select-in`) as
  that page's place, as `Nav.remember` does (`Hub::remember_selected`: `Nav::remember` and `Nav::remember_key`, two
  map writes, no list read), except while the page that just opened waits for its view (`Hub::list_page_opening`, the
  rule `theme_remember` had). The looks never call `Nav.remember` on a list page, so B from a game page came back on
  the first game; base calls it and is unchanged. Way 2 of M6-o1 (the hub), not way 1 (every look's three screens):
  one place, and a third-party theme gets it too. Tests (`hub_tests_views.rs`): `ui_back_keeps_the_game_of_a_theme_that_never_remembers`
  (flat Library at index 3, grouped by runner in two sections), `ui_back_keeps_the_game_the_pointer_selected`
  (`select-key`), `ui_back_keeps_the_game_of_a_look_on_a_collection_and_the_hidden_page`, and
  `ui_a_select_while_the_page_opens_is_not_the_place` (a `Library.select(0)` while the page opens must not overwrite
  the remembered game). With `remember_selected` emptied all four failed ("the ring came back on another game",
  `m6o1-break1.log`); without the opening rule the last one failed (`m6o1-break2.log`). The 13 tests of the take-fix
  and the hub's other tests pass (`m6o1-tests-2.log`, `m6o1-ui-all-1.log`: 1028 passed). The take-fix's scratch
  scripts, run hidden on the merged tree with each look (`looks-e2e/`): `looks-flat.sh` FLAT PASS for the four
  looks (each came back on its game; before: on 900002, index 0), `looks-library.sh` LOOKS LIBRARY PASS (grouped by
  runner with the lists held back 400 ms, and the tab click, all four looks).
- **7f21e55, the caret stops blinking.** `TextEntryBox` (`themes/lco/widgets-overlay.slint`) blinked its caret for as
  long as the box was open: the one endless animation of every shipped theme (spec "Done when" 5), which
  `ambient-endless` did not see (it compares what the testing backend reports of each element; the caret's Timer
  toggles `visible`). Now the blink restarts when the box opens and when its text or cursor changes, and stops after
  20 half-periods of 530 ms (10.6 s) with the caret on (GTK's `gtk-cursor-blink-timeout`, 10 s; design only).
  Test `the_caret_stops_blinking_10_s_after_the_last_change` (`api/theme_fix_tests.rs`); it failed with the stop
  taken out ("11 s after the box opened: the caret is on and still", `caret-break1.log`) and with the restart taken
  out ("a new character: the caret blinks", `caret-break2.log`). The four older caret tests pass.
- **a8c9a67 and bdbab51, "Main menu" once in the looks' bars** (M6-o2). `HintBar` gets `without-guide` (false): the
  `guide` hint takes no room, for a theme whose bar has its own "Main menu" group (phase 4 spec 6.6); a hint that
  does not fit whole in the bar's width is not drawn, nor the ones after it (base's own rule). The four looks set
  `without-guide: true` and end their bar where the group starts (`width: mm.x - self.x`). Test
  `every_look_shows_main_menu_once_with_the_apps_hints` (`crates/lco-themes/tests/looks.rs`): the Library's hints of
  the real app and a longer row, at 1280x720 and 2560x1440 in each look. Before: "Main menu" drawn twice in six of
  the eight cases (`mainmenu-break1.log`); with the bar's old width a long hint ran under the group in all four looks
  (`mainmenu-break2b.log`, `mainmenu-break3.log`). The 24 goldens of the looks are unchanged (`golden-<look>-2.log`:
  the mock's hints have no guide hint), so nothing was re-blessed. Hidden real-app pictures of each look's Library
  bar at 2560x1440: `looks-e2e/bar3-<look>.png` (looked at: "Main menu" once, nothing under it).
- **45da06a, the heap trim test** (M3-o8). It summed the resident size of the one mapping that held its first
  block; glibc can put the blocks in more than one mapping while other test threads run. It now sums every mapping
  that holds one of its blocks (`mappings_rss`). With the trim call taken out it fails ("handed back 0 KiB of 32816
  KiB", `heap-trim-break.log`); three runs pass (`heap-trim-1.log`). The trim code is unchanged.
- **c6383aa, two first writes at once made two backups.** Gate run 1 failed in `check` on
  `categories::tests::concurrent_first_writes_all_succeed` (2 backups, want 1; `gate1.log`). Cause, in
  `backup_before_write` (`crates/lco-core/src/categories.rs`): each write reads the clock before it takes the lock;
  the write that read it first can get the lock second, and it saw the other's backup as made "after now"
  (`duration_since` fails) and made a second one. Now a noted backup is fresh when it is less than the window away
  from the write's clock read in either direction; a clock set back by more than the window still makes a backup.
  Test `a_backup_noted_after_a_writes_clock_read_counts_as_fresh` (deterministic: a write 1 s "earlier" after a
  backup; a clock set back by more than the window); it failed without the fix ("left: 2, right: 1: a backup noted
  after the write read the clock is fresh"), and with a fix that takes every earlier clock as fresh ("a clock set back
  by more than the window makes a backup"). 60 runs of both tests pass. Not a data risk (an extra dated copy of
  pga.db), but the gate's first step.
- **aa73493, the installed console had no console look.** `scripts/install.sh` installed `themes/lco` and
  `themes/base` only, so an install of this phase would have listed base alone in the theme picker (an installed
  binary reads `/usr/share/lutris-console/themes` and `shipped-themes/` only, `ThemeRoots::from_env`). It now
  installs the library and every folder of `themes/` that has a `theme.toml` and a name that does not start with `_`
  (the Makefile's `SHIPPED_THEMES`): base and the four looks. `tests/install-test.sh` checks that every shipped theme
  and no test theme is installed, that each installed folder holds every file of its source, that the installed
  checker passes each look and lists it from `shipped-themes`. Without the fix 13 checks fail (`install-before.log`:
  the list of themes, the files of each look, the checker on each, the list of each); with it all 69 pass
  (`install-after.log`), the uninstall and purge checks among them.
- **99533a4, the lists that played no move sound** (M5-o3, "Done when" 4, spec 3.1: a look calls
  `Lco.sound("move")` when its focused index really changed). The shared widgets reported no moves, so most lists
  were silent. Now `PickerList`, `ManageList`, `CollectionList`, `RuleList`, `FilterPanes` and `FormList` have a
  `moved(int)` callback and `OskGrid` a `moved(int, int)`: a key that really moves the focus (not the opening, not
  the app, not the pointer, not an end), as `ActionList` had. Base, Handheld and Silver Blades bind them to
  `Lco.sound("move")` (picker, add-to-category, the Categories page, the tag manager, the rule editor, the filter
  panel, the keyboard; Handheld's text entry and Settings too); base's Extensions page and theme picker play it on a
  real move; Orbit's text entry gets the `CursorSound` its keyboard layer has. Orbit and Flow keep their own
  trackers there (binding `moved` too would play two sounds). Test `every_theme_list_sounds_once_on_a_real_move`
  (`looks.rs`, base and the four looks, 11 places each): one move sound for Down and for Up, none while the page or
  layer opens, none for Up on the top row. Before: 56 failures (`m5o3-before2.log`: base 20, Handheld 22, Silver
  Blades 12, Orbit's text entry 2); after: it passes. Base stays silent on speakers (no `ui_synth`): its calls play a
  user's own sounds for base.
- **ee843fb, one sound per key in the grouped Library** (M1-o3's silent headers). Handheld played from
  `GroupedRows.selected`, which a section header does not call, so a step onto a header and LT/RT were silent; Silver
  Blades watched the place itself and played a second sound when RB on a collection page changed the data under it.
  Both play from `GroupedRows.stepped` now (base's way; `move` for a step, `scroll` for LT/RT). Tests (`looks.rs`, base
  and the four looks): `every_theme_grouped_library_sounds_once_on_a_real_move` (the Library and a collection: Right,
  Left, Down, Up onto the header, LT, RT, and nothing for RT on the last header; before: 6 failures, all Handheld,
  `grouped-before.log`) and `no_key_plays_two_sounds_in_any_theme` (11 keys on every route and with every layer open;
  before: Silver Blades' RB, `doubles-before.log`).
- **9d9ec6d, the idle CPU measure waits for the theme list** (`tests/perf/script-measure.sh`, the first step of
  `check-slow`). Gate run 1 measured 530 ms of CPU in 60 s (limit 250 ms; phase perf's gate: 60 ms); three more runs
  520, 500 and 590 ms (`idle-debug-1.log`). Cause (`idle/t2/timeline.txt`, the CPU of every thread each 0.5 s): the
  console itself uses 45 ms in 54 s (0.08 % of one core); the rest was the thread `lco-theme-list`, which in a test
  run checks every shipped theme in the app itself at the start (the installed app asks `lco-theme` and keeps its
  answers). There were one shipped theme before this phase and five now, so it ran 4.3 s in a debug build and its end
  fell into the 60 s. The script now waits for the list (`wait 60 themes-listed N`, N counted from `themes/`) before
  it marks the CPU: 90, 80 and 90 ms (0.15 %, under the design target of 0.2 %, `idle-debug-2.log`). Without the wait
  it fails (above).
- **5d09b79, conformance has time on a busy machine.** `lco-theme conformance` gave up after 120 s. Since the
  host's `ambient-endless` check (30 s of mock time on every route and layer) a debug build needs about 117 s for
  base (the test file `engine2_conformance` took 45 s at the looks' merges, 122 to 124 s since the host's), and with
  another program on four cores its CLI test ran into the limit (`check-sounds.log`: "conformance timed out after
  120 s"; with the committed themes the command took as long, so it was not this gate's change). The limit is a guard
  against a theme that hangs; the default is 300 s now (the guide says so).
- **8400efb, no query budget for the engine of a test run.** Run of `check` on 99533a4's tree while the machine was
  busy (load 55, `check-sounds2.log`): `ui_filter_panes_lb_rb` found no facets. The engine that tests and snapshots run
  on the calling thread (`Deps::inline_bg`) stopped a query after 250 ms of wall time (the budget of phase 4 spec 5.4)
  and gave an empty panel; with the budget set to 0 the test fails with the same words. `Engine::without_budget` gives
  that engine a clock that stands still; the app's engine on the `lco-query` thread keeps the budget, and its own tests
  in `lco-rules` (a hand clock) are unchanged. Test `ui_inline_engine_has_no_query_budget` (failed without the call,
  "left: 26.025585ms, right: 0ns"; the app's engine must count real time); with the budget at 0 both tests pass.
- **55943c8, the stale snapshot test.** Gate run 2's `check` failed on `ui_library_snapshot_stale_answers` (1 of 2423
  tests). Each library snapshot is prepared on a thread of its own, so the newer answer can come first; the test
  looked for the older one's drop as soon as the newer was applied. With the first snapshot's thread held back 400 ms
  it failed as in the gate (`snapshot-before.log`); now it waits for the drop (20 s at most) and passes with that delay
  in place too (`snapshot-after.log`). Only the test changed: the console dropped the older answer as it should.
- **bb52a33, no "warnings (1)" on every theme after a check on a busy machine.** Gate run 2's `golden-real` failed on
  `theme-picker` (9352 px): all five rows said "warnings (1)". `slow-compile` compares wall time with 150 ms (1500 ms in
  a debug build), and another program was using every core (load 21 to 23: 1591 to 1766 ms in a debug build, 213 to
  312 ms in a release build). The app keeps a theme's report until the theme changes, so a first start on a busy
  machine would have left those words in the installed console's list too. The app's own checks have their own budget
  now (`APP_COMPILE_BUDGET_MS`, 1000 ms, 10000 in a debug build: `ChildValidator::budget_ms` hands it to
  `lco-theme check --budget`, and the checks inside the app take it from `app::check_options`); `lco-theme check`
  keeps 150 ms for theme authors. Tests: `the_apps_own_check_has_a_compile_budget_of_its_own`
  (`crates/lco-themes/tests/child.rs`: a compile 2 s longer gives no warning, one 60 s longer does, and so does a
  caller's own `--budget`; failed with the code as it was, "compile took 4015 ms (budget 1500)", `slow-before.log`, and
  with the child's budget set back, `slow-child-break2.log`) and `the_apps_theme_checks_have_the_budget_of_a_busy_machine`
  (`crates/lco-ui/src/app.rs`; failed without the field, "left: 1500, right: 10000", and with the child's budget set
  back). The picture is as it was (`golden-real-2.log`): nothing was re-blessed for it.
- **8259b8a, `VGrid` lands where the app puts the focus.** The frame benches before the final run (`quiet1/`, on
  013cf60, whose code is bb52a33's) were inside their bounds, but Silver Blades' blade switch had gone from 6.3 ms of
  CPU per frame at its merge to 8.7 (four runs, 8.62 to 8.78). Traced (`bisect/`): with the theme files of before the
  gate 8.53 and 8.73, with the program of before the gate (c9e152a) 6.32 and 6.24, so it was 5261280. Since then the
  Library comes back on its game, and `VGrid` landed a far move at once only when a key made it: it glided from the first
  game to the remembered one, 60 rows in 200 ms, and built every row between (on the screen the list ran past). Base's
  `GameGrid` has had the rule since phase perf (`lands`: a focus set from outside more than one row away is there at
  once; guide, "Long lists"); `VGrid` has it now. A key's step and the pointer glide as before. It also ends the same run
  at every Library tab switch of Handheld, Flow and two probes (table below). Tests (`crates/lco-themes/tests/windowed.rs`):
  `theme_grid_lands_where_the_app_puts_the_focus` (base's `GameGrid` and `VGrid`, 500 games: the app's far move, the
  same read before the handlers ran, the move back, another tab, End and Home land, and at most the new window of games
  is read; the app's step of a row and a key's step after a landing glide) and
  `theme_vgrid_glides_for_the_pointer_and_for_a_first_step`. Breaks, each run (`vgrid-break*.log`): the widget as it was
  (with `strip-y` only) and the duration from `snapping` alone ("18547 of 27703 left after a frame"), no `changed`
  handler, no `init`, the pointer without its row or with the landing's flag, `goto` without its flag, and base's grid
  without its rule: one of the two tests failed each time. The 12 test files of the widgets and looks pass
  (`vgrid-themes-1.log`). The tab switch bounds of the five themes are tightened (`tests/bench/frame-limits.toml`, by
  D-8 from the two runs after it).

  | tab_switch, CPU ms per frame (fps) | At the merges | Before (013cf60) | After, two runs | Bound |
  |---|---|---|---|---|
  | probe-handheld | 7.333, 7.017 (phase perf's gate) | 6.851 (58.4) | 4.624, 4.516 (60.0, 60.0) | 6.94 |
  | probe-flow | 7.389, 7.278 (phase perf's gate) | 7.000 (58.1) | 4.677, 4.570 (60.0, 60.0) | 7.02 |
  | Handheld | 7.889 to 8.258 | 7.709 (57.7) | 5.161, 5.538 (60.0, 60.0) | 8.31 |
  | Flow | 8.000 to 8.101 | 7.889 (58.1) | 5.215, 5.430 (60.0, 60.0) | 8.15 |
  | Silver Blades (blade switch) | 6.264 to 6.444 | 8.722 (57.9) | 5.525, 5.856 (58.3, 58.3) | 8.79 |

  Every other case is inside the spread of the runs before it (interleaved runs of the old and the new widget, three
  each: probe-handheld's scroll 4.14 to 4.36 and 4.09 to 4.36, Orbit's 4.46 to 4.68 and 4.62 to 4.79).
- **913284a, the progress bar of Orbit's dialog** (M2-o9): its fill is `accent-fill` (`#1a80e0`, 3.24:1 on its track
  `raised`) instead of the plain accent (2.64:1, under the 3:1 a bar needs). `look_orbit_palettes` measures the pair in
  both colour sets and reads the bar's two lines in `dialog.slint`; it failed on the file as it was
  (`final/orbit-dialog-before.log`) and with the pair of the old colour ("accent #0070d1 on raised #2a3045 is 2.64:1",
  `final/orbit-dialog-break.log`). No golden shows that page.
- **44ac06e, the lock test of `lco-rules`.** The stress run of 04:26 (below) had one failure that was not made by its
  copies sharing a folder or a game id: `pga_stamp_keeps_the_process_locks` counted 1 lock where it had counted 2. The
  kernel gives `/proc/locks` in pieces, so while other processes take and drop locks one read can miss an entry or give
  it twice; the test read it once. Beside three scripts that lock and unlock files (`final/locks/`) it failed 5 of 300
  runs; now it counts the different entries of 20 reads and passes 600 of 600. With `pga_stamp` opening and closing a
  handle of its own on pga.db it still fails ("after pga_stamp, left: 0, right: 2", `final/locks/break.log`). The other
  failures of that run came from the copies (`fixture_built` and `backup_dir_outside_test_mode` share a folder per
  target, `late_forked_member_is_found_and_killed` a game id in the environment).
- **9c957f6, two goldens of base re-blessed** after looking at each old and new picture
  (`rebless/{settings-end,safe}.{old,new}.png`): `settings-end` (Settings, General, the last rows: the four Sound
  rows of the host's merge are in it now) and `safe` (the safe screen's list: "Try theme" rows for flow, handheld,
  orbit and silver-blades, because four more themes ship). Both differences are what the phase adds; no other golden
  changed in gate run 1 (the step ran every state and these two failed).
- **The docs commit (this section comes with it):** README, PLAN.md's 6a row (built), [../api.md](../api.md) "Phase 6a: the gate", the
  guide ([../themes/guide.md](../themes/guide.md): the caret, the blind spot of `ambient-endless`, `HintBar`, the
  place on a list page), the `Nav.remember` comment of `themes/lco/api.slint` and the regenerated API reference,
  [../third-party.md](../third-party.md) (GTK, design only), [../final-round.md](../final-round.md) (Q-88, Q-89), this
  section.

### "Done when" (spec section 6), on the gated head

1. **Met.** `make theme-check` runs `lco-theme check` and `conformance --bundled` (with `items-per-game` and
   `ambient-endless`) on base and the four looks, `screens --require 1.2` and the asset audit; each look also loads
   from a copy in a scratch user folder (`look_input_contract`); no Rust source names a look
   (`theme_no_look_id_in_rust`).
2. **Met.** `look_nav_differs` and the key tests of each look (`look_handheld_row`, `_keys`, `look_orbit_row`,
   `_keys`, `look_flow_row`, `_keys`, `look_blades_switch`, `_labels`) pass in `check`.
3. **Met.** `theme_check_audio` passes (a missing file, Opus, a 5 s sound, a bad route key and an unknown preset fail).
4. **Met since 99533a4 and ee843fb.** One move sound per real move and none at an end: the looks' row tests, the menu
   test of the host merge, `every_theme_list_sounds_once_on_a_real_move` (the lists, above),
   `every_theme_grouped_library_sounds_once_on_a_real_move`, `no_key_plays_two_sounds_in_any_theme` and
   `e2e_sounds_logged`; music follows route, theme, focus and game (`ui_music_follows_route_and_theme`,
   `e2e_music_gates`); no test opens a real device (`audio_fixture_forces_fake`; `run-hidden.sh` sets
   `LCO_AUDIO=fake`). Not covered by a test: the moves of the lists these tests do not name (for example a theme's own
   Details rows), and every sound on real audio (T-40).
5. **Met since 7f21e55.** `ui_motion_idle_rule`, `e2e_motion_idle`, `theme_mock_idle_flag`; no shipped theme animates
   forever: `ambient-endless` passes on all five, and the caret, which it could not see, now stops. A Timer that only
   toggles `visible`, or a colour change alone, is still invisible to the check (the guide says so).
6. **Met.** `ui_theme_store_persists`, `e2e_theme_store_restart`.
7. **Met.** `e2e_looks_switch_live` (base, Handheld, Orbit, Flow, Silver Blades and back, the PID the same).
8. **Met, as the check can.** The text floor of conformance reads the height of every Text box of every shipped theme
   through the interpreter (the testing backend gives no font size; phase 3's rule).
9. **See Check below.** `SLOW=1 make JOBS=6 check-all` on the gated head with `e2e-phase6a`, the looks' frame benches in
   `check-slow` and `ids` reading section 5 (below, Check); each look's frame numbers with their 240 Hz cost are in
   "Frame bench of the looks" above and the gate's run below; `scripts/audit-assets.py` passes on the four looks; the
   docs say what the code does.

### Data, reuse, extensions

- **New fields and their sources.** Phase 6a adds no field to a game: the looks show the same data as base (names,
  covers and banners from Lutris's folders, runners, categories, favourites, the console's own tags and statuses), so
  no game lacks anything new, and a game without a cover gets each look's placeholder tile, as in base. What is new
  and where it comes from: the UI sounds (the theme's `[audio] ui_synth` preset, synthesised at run time by
  `lco-audio`; the theme's `[sounds]` files; your `user-assets/<theme-id>/sounds/`; base has none and is silent),
  the music (your `user-assets/<theme-id>/music/`, a theme's `[audio.music]`; no theme ships music, so without your
  files there is none), `Motion.idle` (the time since the last key, pad or pointer input, whether the window is the
  active one, the game tracker, and the screens-off source: KWin's DPMS state over Wayland and
  `org.freedesktop.ScreenSaver.GetActive`), `Params.aspect` (the window size and the theme's `[design] aspects`),
  the ThemeStore (rows of `state.db`'s `theme_store` table, written by the theme), and four Settings > Sound keys and
  `idle_after_s` in `config.toml`.
- **Reused, with licences** (spec section 2 and each part's record): ported, batocera-emulationstation's
  `AudioManager.cpp` (MIT, notice in `crates/lco-audio/src/engine.rs` and [../third-party.md](../third-party.md));
  crates rodio 0.23.0 (MIT OR Apache-2.0) with its decoders (symphonia 0.5.5, MPL-2.0), cpal 0.18.2 (Apache-2.0),
  wayland-client 0.31.15 and wayland-protocols-plasma 0.3.12 (MIT), zbus 5.19.0 (MIT, already used); fonts Open
  Sans, Noto Sans and Open Sans Condensed (SIL OFL 1.1, copied from this PC with their licence; Silver Blades' copy
  renamed, Q-83); numbers and behaviour only, in our own code: switchOS, prosperoOS and blades-in-godot (no
  licence), Nintendo-Switch-ish, PS5ish, d4v1 Ps4-UI and XboxBladesSlider (MIT), PlayStation-X (CC BY-NC-SA 4.0,
  numbers only); design only: OpenGamepadUI, lutris-gamepad-ui and pegasus-frontend (GPL-3.0), Playnite and ES-DE
  (MIT), and the gate's GTK caret timeout (LGPL-2.1-or-later, the 10 s default only). No console logo, name, glyph,
  sound or font (`scripts/audit-assets.py`).
- **Extensions:** none. Sounds and music are theme assets; no feature of this phase is an extension.

### Defaults chosen

The spec's D-1 to D-9 as built (Merge 5 above lists them), the parts' in their records, the merges' M1-1 to M6-5.
The gate's own:

- **G-1** The place on a list page is filed by the hub when a theme selects a game (M6-o1's way 2), not by changes
  to every look's screens: one place in the code, and a theme that never calls `Nav.remember` gets it too.
- **G-2** The caret stops about 10 s after the last change, with the caret on (GTK's default); Q-88 asks.
- **G-3** `HintBar.without-guide` is a property a theme sets, false by default, so base, the probes and a
  third-party theme draw their bars as before.
- **G-4** A hint is drawn only when it fits whole in the bar's own width, and the looks end the bar at their Main
  menu group; Q-89 asks whether you would rather have the Guide hint in the list and no group.
- **G-5** Home and End in a list are a move (the `moved` callback), as `ActionList` had them since the host's merge,
  not a `scroll`; LB and RB between the filter panel's panes are a move too.
- **G-6** Orbit and Flow keep their own list sound trackers; the new `moved` callbacks are bound in base, Handheld
  and Silver Blades only.
- **G-7** The grouped Library's clipped ring (M5-o1) stays open: the fix changes every grouped picture of nine
  themes, which needs a task that looks at each before it re-blesses them.
- **G-8** The first-write backup counts a noted backup as fresh within the window on either side of the write's
  clock read.
- **G-9** `scripts/install.sh` takes the shipped themes by the Makefile's rule (a `theme.toml`, no leading `_`), so a
  new look is installed without a script change.
- **G-10** The heap trim test sums every mapping that holds one of its blocks; it stays in the `lco-ui` test binary.
- **G-11** The idle CPU measure starts when the theme list has come (a fixed longer sleep would fail again with the
  next theme).
- **G-12** `lco-theme conformance` gives up after 300 s by default (`--timeout` as before).
- **G-13** The engine that tests and snapshots run on the calling thread has no query budget; a larger budget there
  would fail again on a busier machine.
- **G-14** The app's own theme checks warn about a compile over 1 s (10 s in a debug build), `lco-theme check` over
  150 ms as before: the list in the app is for you (a theme that is slow on any day), the command for a theme's author.
- **G-15** `VGrid` lands only for a focus the app sets more than one row away; the pointer always glides (the list must
  not jump under it), and one row glides whoever moves it. The tab switch bounds of the five themes it helps are
  tightened now, so a grid that runs over its rows again fails `check-slow`.

### Self-check (lean list)

- **Delivered:** "Done when" 1 to 8 (4 and 5 since this gate's commits), 9 by the check below; the docs; the open
  items under "Open items of the gate".
- **No write to real Lutris or console data:** every app run went through `tests/bench/run-hidden.sh` on fixtures;
  outside it only `lco-theme` (check, conformance, screens) on the repo's themes and the cargo tests; see User data.
- **No file, database or network work on the UI thread:** the hub's new code is two map writes; the widget
  callbacks and the caret are theme code; the backup fix and the install script do not run in the UI.
- **No panic on bad input, no made-up value, no key:** nothing new is shown or read.
- **Every shipped theme draws every screen:** `theme-check` (`--bundled`) and `e2e-phase6a` on all five.
- **Focus and B:** the looks now keep the game on B (above); `e2e-library` passes on base.
- **Each new test failed with its code broken:** the breaks named above.
- **Frame cost** (the standing rule: the gate changed the looks' bars, the lists' callbacks and the place on a list
  page): the frame benches before the final run showed that the last of these made Silver Blades' blade switch 2.4 ms per
  frame dearer; 8259b8a fixes the cause (the table above). The numbers of the final run are below.

### Check

Gate run 1, `SLOW=1 make JOBS=6 check-all` on 45da06a (2026-11-28 22:31 to 2026-11-29 00:05, `gate1.log`): 23 of 27
steps green; `check` red (the race of c6383aa), `golden` red (the two pictures of 9c957f6), `check-slow` red (the idle
CPU measure of 9d9ec6d) and `ids` red (469 ids without a proof, because `check` stopped at its first failure). Between
that run and the final one, on the fixed tree: `make JOBS=6 check` twice (`check-sounds.log`: the conformance limit of
5d09b79; `check-sounds2.log`: the facets of 8400efb; nothing else failed), the tests of `lco-ui` alone (1030 and 10
passed, `lco-ui-1.log`), conformance of the five themes (ok), `make JOBS=6 e2e-phase6a` (its five scripts pass,
`e2e-phase6a-2.log`), both hosted-swap runs (`hosted-swap-1.log`, `hosted-swap-2.log`) and
`tests/bench/frame-bench.sh --looks` (eight looks within their bounds, `looks-bench-1.log`).

Gate run 2, the same command on c7d0c6f (2026-11-29 01:25, `gate2.log`): `check` red (the test race of 55943c8, 1 of
2423 tests) and `golden-real` red (the picture of bb52a33); the other 15 steps up to `golden-api` green. I stopped it
in `theme-check` at 03:12 (base, Flow and Handheld had passed): it was red already, and another program was using
every core (load 20 to 23), so `check-slow` and `bench` could not have been measured.

On 013cf60, while the machine was quiet (03:24 to 03:35, load 0.5 to 4, `slow-bench-1.log`, `quiet1/`): `check-slow` (idle
CPU 100 ms in 60 s of 250; both hosted swaps; the frame benches of the eight looks) and `bench` green. Those numbers
led to 8259b8a. A third full run, started after them, was stopped in `check` for it.

**2026-11-29, 04:30:41, the machine ran out of memory, and it was this gate's doing.** After 8259b8a and 8a5d496 I
started a stress run (04:26, `stress/`): every test program, three copies of it at once, to find tests that fail on a
busy machine. At the turn of `lco-ui` the three copies kept the memory of every test that had built a theme, together
about 60 GB, and systemd-oomd ended the whole Claude app with this gate and every other agent in it. Nothing of the gate's work was lost
(all of it was committed). The cause, its fix and the numbers are the next chapter's ("Memory of the test program",
p6a-memleak, 96d0ec8 to b04534a). Since then every heavy command of the gate runs in a scope of its own with a memory
limit and no swap (`tools/capped.sh`, 20 GB for `check-all`), one at a time, and no stress run uses copies.

Back at it on b04534a (09:58, `final/`): the `lco-ui` test program at 16 threads, limit 14 GB, 1033 passed with a peak of
3,568 MB in 89 s (`final/memrun16.log`); `api::theme_fix_tests` with one thread, 104 passed, peak 470 MB, 80 to 170 MB
between the tests and flat (`final/memrun-fix1.log`). Before the fix the first was stopped at 16 GB after 355 tests and
the second peaked at 13,169 MB. The `ids` step, tried on the logs of gate run 2, of p6a-memleak's last `make check` and
of the quiet benches, missed the ten ids of the steps that had not run (install-test, core-integration) and no other
(`final/ids-try`).

**Gate run 4**, `SLOW=1 make JOBS=6 check-all` on c1234c2 (the docs commit, the gated head) under `capped.sh 20`, 10:07
to 11:52, `WAYLAND_DISPLAY` and `DISPLAY` unset (`final/gate4.log`, `final/gate4-logs/`): 25 of 27 steps green. `bench`
was red on one case, `bench_rules_5000/pga_rebuild` p95 5.11 ms (limit 5), and `ids` with it (one id without its line).
That case is phase 4's and no code of this phase is in it; it has about 0.7 ms of room on a quiet machine (4.19 in gate
run 1, 4.36 in `quiet1/`), and the 1-minute load was 3.05, because other programs were using the machine. Eight runs of
the case right after, at load 1.2, gave 4.25 to 4.50 ms. The frame benches of that run were up to 24 % over their
merges' numbers too (Orbit's focus moves 3.938 ms, 3.185 in a run right after at load 1.3), inside their bounds.
Nothing in the code and no limit was changed for it. The next run asked for a quieter machine before each bench, with the
load check's own variables (`LCO_BENCH_MAX_LOAD=2.5`, default 4, and `LCO_BENCH_WAIT_S=1800`, default 300): stricter,
never looser.

**Gate run 5, the final one**, the same command with those two variables on c1234c2, 11:55 to 13:38 (`final/gate5.log`,
`final/gate5-logs/`): **CHECK-ALL PASS, all 27 steps green.** Seconds: check 1295, lint 83, helper-test 46,
run-hidden-test 16, e2e 101, e2e-startup 76, e2e-library 52, e2e-themes 95, e2e-ext 102, e2e-focus 36, e2e-phase4 588,
e2e-phase6a 110, nested-activate 17, input-idle 46, golden 2121, golden-api 131, golden-real 237, theme-check 272,
release 1, install-test 24, core-readback 9, core-integration 89, api-doc 0, check-docs-strict 1, check-slow 423, bench
187, ids 0. `check`: 2442 passed, 0 failed, 24 ignored in 85 programs. `ids`: all 741 required ids ran, no baseline
allow line is left. `pga_rebuild` 4.32 ms. `check-slow`: 90 ms of idle CPU in 60 s (0.15 % of a core, limit 250 ms);
the hosted swap run 254.7 MB after 40 swaps (247.4 after 10) and its leak self-test caught; the eight look benches and
base inside their bounds (below). The load was 1.65 to 1.71 on average in `check-slow` and `bench` (2.8 at most; one
bench waited 30 s for it). Memory of the whole scope, read every 5 s: at most 2.6 GB anonymous, 5.8 GB with the page
cache in run 5; run 4 (more to build, so more cache) touched its 20 GB limit and gave cache back; no process was killed
(`oom_kill` 0) in either.

The frame numbers of run 5 (the columns are as in "Frame bench of the looks": CPU ms per frame / fps / missed frames /
longest gap ms / 240 Hz cost in cores; run A, hidden, 2560x1440 at 60 Hz, 5009 games):

| Case | Base | Handheld | Orbit | Flow | Silver Blades |
|---|---|---|---|---|---|
| home_rest | 0.792 / 60.0 / 0 / 25 / 0.190 fits | 0.693 / 60.0 / 0 / 18 / 0.166 fits | 0.825 / 60.0 / 0 / 18 / 0.198 fits | 0.792 / 60.0 / 0 / 18 / 0.190 fits | 0.627 / 60.0 / 0 / 18 / 0.150 fits |
| library_rest | 2.442 / 59.9 / 0 / 18 / 0.586 fits | 2.244 / 60.0 / 0 / 18 / 0.539 fits | 2.046 / 59.9 / 0 / 18 / 0.491 fits | 2.244 / 60.0 / 0 / 18 / 0.539 fits | 1.881 / 59.9 / 0 / 18 / 0.451 fits |
| focus_moves | 4.028 / 58.7 / 7 / 91 / 0.967 fits | 3.276 / 59.6 / 4 / 46 / 0.786 fits | 3.140 / 59.7 / 4 / 54 / 0.754 fits | 3.333 / 59.8 / 4 / 46 / 0.800 fits | 2.740 / 59.6 / 4 / 48 / 0.658 fits |
| scroll | 5.484 / 60.0 / 0 / 22 / 1.316 | 4.703 / 59.7 / 1 / 37 / 1.129 | 4.409 / 60.0 / 0 / 19 / 1.058 | 4.570 / 60.0 / 0 / 19 / 1.097 | 3.871 / 59.9 / 0 / 23 / 0.929 fits |
| tab_switch | 7.072 / 58.4 / 4 / 87 / 1.697 | 5.215 / 60.0 / 1 / 29 / 1.252 | 1.882 / 60.0 / 1 / 31 / 0.452 fits | 5.376 / 60.0 / 1 / 26 / 1.290 | 5.824 / 58.5 / 14 / 37 / 1.398 |

Base's run B: first frame 599 ms (bound 959), RSS settled 507 MB (595), with the Library open 569 MB (658), after the full
scroll 625 MB (717), idle CPU 0.033 % on Home and on the Library (0.2). The four probes are in their bounds
(`final/gate5-logs/check-slow.log`). Compared with the merges: the Library at rest, focus moves and scrolling of every
look are inside or at the spread of its merge's runs; the tab switches of Handheld and Flow dropped from 7.9 to 8.1 ms
to 5.2 and 5.4, Silver Blades' root switch from 6.3 to 5.8 (8259b8a). The bench switches no theme,
so it says nothing about the trim of p6a-memleak itself (2 to 4 ms on the worker, ML-o2); it shows that nothing else got
dearer. At 240 Hz Home, the Library at rest and focus moves fit one frame in every theme (scrolling in Silver Blades,
root switches in Orbit), scrolling (but Silver Blades' 0.929) and tab or blade switches (but Orbit's) do not.

**Phase perf's aims** (its spec section 1) in that run: Home at rest (no worse than 0.8 ms) yes for every theme as
phase perf counts it (Orbit 0.825 is one 10 ms CPU step over); the Library at rest (1.5 ms) no for every theme, 1.881
to 2.442; focus moves (2.5 ms) no, 2.740 to 4.028; scrolling (2.5 ms) no, 3.871 to 5.484; tab switches (4 ms and 59
fps) yes for Orbit only. The misses are M1-o1 to M4-o1 and M5-o2; T-42 measures them on your screen.

After it only this record changed (record-only commits on top of c1234c2; no other file). On the final head `check-docs.py`,
`check-docs.py --strict`, `check-secrets.py` and `gen-theme-api-doc.py --check` pass, and so does `make lint` (LINT PASS,
18 scripts, 43 PASS lines, `final/lint-final2.log`); no other step of the gate reads this file, so the full gate was not
run again.

### User data

Nothing of the user's was opened or written by the gate: no console data, no Lutris data, no install. The metadata
(names, sizes, times; never content) of the four console folders, `pga.db` and the installed programs was read at the
start (2026-11-28 21:42), when the gate came back (29 Nov 09:58) and at the end (13:38), `user-data-*.txt` in the
scratch. Between the first two the user's own console runs wrote (the installed build 9b793c8 was started at 08:58 and
09:34 and closed with Alt+F4, and it left a daily state backup and the base theme's check report); between 09:58 and
13:38 nothing changed. `~/.config/lutris` does not exist before and after.

### Clean-up

The gate left no process running and no second cargo target. Its scratch is `p6a-gate/` (about 170 MB, the logs of every
run; the two old binaries of the bisect are deleted); the p6a target folder (140 GB, mostly old generations of test
programs) and the test fixtures are left for the phase's clean-up step, as the rules say.

### Open items of the gate

- **G-o1** The grouped Library's focus ring is still cut at the row's edge in base, the probes and the looks (M5-o1,
  G-7).
- **G-o2** Every look misses some of phase perf's frame aims, and scrolling and tab or blade switches do not fit one
  240 Hz frame in the hidden bench (M1-o1 to M4-o1, M5-o2; the gate's numbers below); T-42 measures them on your
  screen.
- **G-o3** Not verified: real audio, a real DPMS or lock event, the pad, the 240 Hz screen and the looks by eye
  (T-40 to T-44, T-19, T-31); the install of this phase (another task's) and the looks in the installed console.
- **G-o4** Two closes within 30 s of a start still open the safe screen (M6-o3, Q-86).
- **G-o5** `ambient-endless` does not see a Timer that only toggles `visible`, nor a change of colour alone; the
  guide asks theme authors to make such motion finite all the same.
- **G-o6** `bench_rules_5000/pga_rebuild` (phase 4's limit 5 ms) is at 4.2 to 4.5 ms on a quiet machine and read 5.11
  once on a machine in use (gate run 4): a gate there can set `LCO_BENCH_MAX_LOAD=2.5 LCO_BENCH_WAIT_S=1800`. A faster
  copy of the pga tables or a looser limit is for a later phase.
- Closed by the gate: M6-o1, M6-o2, M3-o8, M5-o3 (and M4-o3's rest), M1-o3's caret point, M2-o9; the race of two first
  writes (gate run 1); the false "warnings (1)" of a check on a busy machine (gate run 2); the cost and the run-over of
  a Library that opens on its game (8259b8a).

## Memory of the test program (the phase lead, label p6a-memleak, 2026-11-29)

On 2026-11-29 at 04:30:41 systemd-oomd ended the Claude app with every agent in it: a stress run of three copies of
the `lco-ui` unit-test program had used about 60 GB. This step found why that program kept the memory of its tests,
fixed it, and looked at the running app, which lost memory in another way. Start: 8a5d496. Every run went through
`tools/memrun.sh` or `tools/capped.sh` (14 GB, 20 GB for `make check`), one at a time; nothing was killed at a limit
after the fix. The logs named here are in `~/Dev/sandbox/lco-phases/p6a-memleak/`.

### The causes

Three, all measured; the lines are those of 8a5d496.

1. **A window that is shown and then only dropped is never freed** (the tests, the validator, the conformance driver
   and the mock rig; not the running app). Slint's `WindowInner::show` (i-slint-core 1.19.0, `window.rs` 2114 to 2123)
   puts a strong reference to the component into its window, only `hide` (2149 to 2153) takes it out, and the component
   owns the window: a cycle. Slint's `ComponentHandle::show` says it ("maintains an extra strong reference while the
   window is visible"). Every rig called `show()` and was then only dropped: `crates/lco-ui/src/api/`
   `theme_fix_tests.rs` 48, 113, 929, 1509, `widget_tests.rs` 28 and six more, `geometry_tests.rs` 175 and 737,
   `golden_members.rs` 452; `crates/lco-ui/src/` `app.rs` 424 (the window of an app a test builds), `drawn.rs` 132,
   `hub.rs` 10568 and 10633, `hub_confirm_tests.rs` 192, `hub_ext.rs` 3680 and 3724; `crates/lco-themes/src/`
   `analyze.rs` 2079, `conformance.rs` 272, 523, 652, 694 and 805, `mock.rs` 4507; its tests. With the instance stayed
   the compiled theme and both type loaders of the compiler, which a definition keeps. What one cycle kept (heap in
   use, debug build): an inline theme 19.5 MB, the widget test theme 45 MB, base 75 MB, the app of a drawn test 31 MB,
   a conformance run of the fixture theme 55 MB. It was so since 2026-11-21 (39cb635), so the older builds kept
   about as much (535f307 has 956 tests and 103 of them in `theme_fix_tests`; inferred, not measured). Bisect, one thread:
   compile and drop keeps 0; create and drop 0 (base: the fonts, 0.4 MB); show and drop 42 MB; show, hide and drop 0;
   `HubLite` with its callbacks 0.
2. **A theme list worker goes on when nobody waits for its list** (app code, `crates/lco-themes/src/manager.rs` 587,
   `ThemeManager::list_async`). A test that builds the app starts one; with the validation in this process it compiles
   all nine themes, also after the app is gone. Up to 30 were at it at the same time in `hub::confirm_tests` (2.4 GB
   with one test thread). In the running app it only does work for a list that a newer one has replaced.
3. **glibc keeps what a compile on a worker thread frees** (app code, `manager.rs` 806, `apply_async`). Every theme
   switch compiles on a new thread; the compile leaves about 60 MB of free blocks in the arena glibc gave that thread,
   and the next switch gets another arena. `MALLOC_ARENA_MAX=1` shows that nothing live grows: the same run then stays
   at 173 MB from the second switch to the twentieth.

### The fix

- **1:** `lco_themes::headless::Shown` shows a component and hides it when it is dropped (not while a thread panics:
  a second panic in there would end the whole program). The rigs, the validator, the conformance driver and the mock
  rig hold what they show through it; the app of a test is an `app::TestApp`, the theme crate's `World` keeps its
  guard. The app has no such guard on purpose: it shows its one window for the life of the process, and hiding it
  from a thread-local's destructor at exit would add a risk for nothing.
- **2:** the worker reads a flag before each theme (`ListWorker`), set when a newer list is asked for or the manager goes.
- **3:** the worker of a switch, and of a list that compiled in this process, calls `lco_themes::heap::trim`
  (`malloc_trim(0)`, the call phase perf's image loader makes since D-7) before it answers. 2.1 to 4.3 ms on the worker;
  the UI thread only waits for the answer behind the black scrim meanwhile. It trims when its thread compiled
  (`loader::compilations()`, counted per thread), so after a theme the check in this process refused as well (ce77ecd;
  the first version asked `Prepared::compiles`, which a refused theme does not carry).
- Not used: `MALLOC_ARENA_MAX` (phase perf measured it and left it, lock contention between the threads), one
  long-lived worker thread (it would keep its 60 MB, and a hanging switch would block the next one).

### Numbers

The test programs (peak is the memory of the run's cgroup, 16 threads unless the row says so; "kept" was still held when
the tests ended):

| Run | Before (8a5d496) | After |
|---|---|---|
| `lco-ui`, all tests, 16 threads | stopped at 16 GB after 355 tests (the lead's run) | 1033 passed, peak 3,625 MB, 90.5 s (2,944 MB and 83 s in a run without the two new tests) |
| `lco-ui`, all tests, 4 threads | stopped at 12 GB after 289 tests (the lead's run) | 1033 passed, peak 1,347 MB, 160.8 s |
| `lco-ui`, all tests, 1 thread | not run to the end; 889 tests (all but the theme modules) kept 3,448 MB | 1033 passed, peak 586 MB, 507.6 s |
| `api::theme_fix_tests`, 1 thread | 104 passed, peak 13,169 MB, 102.5 s | 104 passed, peak 470 MB, 46 to 57 MB between the tests (flat), 103.1 s |
| `lco-themes`: `theme_base` | stopped at 14,336 MB after 42 s | 56 passed, 2,215 MB, 85 s |
| `probe` | 8,639 MB, 510 s | 5 passed, 1,442 MB, 490 s |
| `looks` | 7,328 MB, 85 s | 10 passed, 921 MB, 55 s |
| `windowed` | 4,399 MB, 86 s | 12 passed, 1,608 MB, 76 s |
| `engine2_conformance`, `conformance` | 2,025 and 1,661 MB, 130 s each | 1,127 and 758 MB, 85 and 80 s |
| `look_blades`, `look_flow`, `look_handheld`, `look_orbit` | 1,577, 1,461, 1,372, 922 MB | 1,005, 991, 870, 629 MB |
| the others of `lco-themes` | at most 521 MB | at most 360 MB (`engine3` 274 with its new tests) |

The running app, hidden (`tests/bench/run-hidden.sh`, the marker fixture, a release build with `--features e2e`, the
real renderer, production theme checks in `lco-theme`), 20 switches the way the picker does them with Keep answered, the
memory sampled from outside at rest (`looks-mem.sh`, `looks-round.sh`; anonymous memory with swap, RSS in brackets). The
binary of "before" was built at 03:39 from the same Rust code (8259b8a and 8a5d496 change themes, tests and docs):

| Run | start | 2 switches | 10 | 20 |
|---|---|---|---|---|
| before, base and Orbit in turn | 118.9 MB (334.7) | 272.2 (525.9) | 747.4 (1,001) | 1,141 (1,395) |
| before, the same with `MALLOC_ARENA_MAX=1` | 107.1 (324.0) | 172.5 (427.3) | 173.1 (427.8) | 173.3 (428.1) |
| after, base and Orbit in turn | 118.7 (337.4) | 146.0 (402.4) | 152.0 (408.3) | 155.7 (411.9) |
| after, the same on the final code (ce77ecd) | 118.0 (348.3) | 144.9 (408.9) | 153.4 (417.5) | 161.1 (425.1) |
| before, base and the four looks in turn | 118.5 (334.7) | 274.4 (528.5) | 480.0 (733.6) | 837.7 (1,091) |
| after, base and the four looks in turn | 117.6 (346.1) | 152.4 (414.6) | 150.7 (412.6) | 155.7 (417.6) |

### The new tests, and how they fail without the fix

Each runs in a child process of its own (`alone`), glibc only, and compares the memory after cycle 6 with cycle 2; the
bounds do not depend on the machine.

- **`api::memory_tests::measured::rigs_give_their_memory_back`** (`lco-ui`): an inline theme, the widget theme's rig,
  base's rig and the app of a drawn test, six times each: the heap in use (`mallinfo2`) grows 0.0, 0.0, 1.7 and 1.8 MB
  in cycles 3 to 6 (the fonts, see the open items), limit 4 MB; the component is gone after the drop (a weak handle).
  With the `hide()` in `Shown` taken out: the weak handle finds the theme; with that check off as well, 77.9, 180.0,
  300.4 and 123.8 MB. With `TestApp` keeping another window: "the host window is still there".
- **`api::memory_tests::every_window_of_a_test_is_hidden_again`** (`lco-ui`): reads every source file; a line that
  shows a window must be `Shown`'s or one of the app's and the tools' in its list. It found `golden_members.rs` 452,
  which the hand search had missed (it failed on it before that test was changed).
- **`rigs_give_their_memory_back`** (`lco-themes`, `engine3.rs`): the world of these tests, the mock rig, the validator
  and the conformance run: 0.0 MB each, limit 4. Without `hide()`: 16.5, 38.9, 38.8 and 219.6 MB.
- **`a_worker_gives_the_memory_of_its_compile_back`** (`lco-themes`): a switch, a list and a switch to a theme that is
  refused, all checked in this process, with a thread that stays and takes the arena the last worker left, so each worker
  gets another: the anonymous memory grows 1.2 to 1.9, at most 0.8 and 0.6 to 2.2 MB (four runs), limit 8. Without the
  trim after a switch 36.7 MB, without the one after a list 30.4 MB, and with the first version's condition 25.8 MB for
  the refused theme.
- **`manager::tests::a_list_worker_stops_when_a_newer_list_is_wanted_or_the_manager_is_gone`** (`lco-themes`): without
  the check of the flag "a stopped worker went on", without `ListWorker`'s `Drop` "the older worker goes on".
- **`images::tests::heap_trim_hands_free_pages_back`** runs alone in a child process too (it measured the whole
  program; a worker of another test can now trim between its two reads).

### Self-check (lean list)

- **Delivered:** the cause (file and line), the fix where it is, the numbers before and after, the regression tests with
  the proof that they fail, the hidden measurement of the app.
- **No write to real Lutris or console data:** every app run went through `run-hidden.sh` on a marker fixture built by
  `tests/fixture/build_fixture.py` in my scratch; outside it a `lutris-console` binary ran only with `--version`.
- **No file, database or network work on the UI thread:** the new app code is a flag and a `malloc_trim(0)`, both on the
  worker threads of `ThemeManager`. A debug line only (`lco_themes::heap`).
- **Frame cost:** no per-row item or work; the trim holds an arena's lock for 2 to 4 ms per switch while the scrim is
  black. The frame benches were not run (the gate after me runs them).
- **No panic on bad input:** `Shown` does not hide while a thread unwinds; a theme that cannot be shown is now an error
  of the check (`instantiate-failed`) or a failure of the conformance run, where the result was ignored before.
- **Each new test failed with its code broken** (above), and everything was put back.

### Not verified, and open items

- **ML-o1** (small, not fixed) Slint registers the fonts of a theme again for every instance
  (`RegisterCustomFontByPath`, slint-interpreter `eval.rs` 2360 to 2390; fontique only appends to a family) and keeps
  them until the thread ends: 0.45 MB per instance of base, Flow or Silver Blades, 1.9 MB of Orbit. In the app it is at
  most the 3 to 16 MB that the 18 switches after the second add in the table above. A fix needs the font imports taken
  out of the source and registered once per file, or Slint's `unstable-fontique-012` feature to remove a duplicate;
  both are more than this step.
- **ML-o2** The memory of the installed console after real switches was not measured (T-42 in `docs/final-round.md` has the
  check now). The frame cost of the trim was not benched (2.1 to 4.3 ms on the worker, behind the scrim).
- **ML-o3** The images' heap trim (D-7) and the new one are separate; the loader still trims by its own rule (RSS 16 MiB
  over its last trim), so after a switch lowered RSS it waits a little longer. RSS stays under the loader's last base
  plus 16 MiB either way.
- The golden pictures, `check-all` and the other end-to-end scripts were not run here; `tests/e2e/themes.sh` passed (the
  picker, a refused theme, keep and revert, the panic keys), `make check` passed (below).

### Check

`make JOBS=6 check` through `capped.sh 20`, three times, each green with 2442 passed, 0 failed, 24 ignored in 85 programs:
on the code of b544a7f (`check1.log`, 08:39 to 09:00), on c5cc58d (`check2.log`, 09:04 to 09:25) and on d05ce78, the last
code with its docs (`check3.log`, 09:36 to 09:56; `capped.sh` had lowered its limit to 18 GB, 22 GB were free). In the
last run the anonymous memory of the whole scope, read every 2 s, stayed under 3.7 GB (`check3-anon.log`; the dependencies
were built already). `cargo fmt --check` and both clippy lines are part of it. `tests/e2e/themes.sh` (a refused theme is
in it) on the debug e2e build: `THEMES E2E PASS` on the code of b544a7f and on the final code (ce77ecd). After d05ce78
only this section changed.

### For the gate

`make JOBS=6 check` ran under `capped.sh 20` (a limit of 18 GB in the last run) with under 3.7 GB of anonymous memory in
use; `check-all` was not run here, its steps run one after the other and the test programs in it are those of `check`, so
20 is enough as far as this step can say. The biggest test program is `lco-ui` with 3.6 GB at 16 threads; three copies of
it at once would need about 11 GB (3 x 3.6; not run). The slow suite `tests/hosted-swap.sh` compiles on the thread of its
window, so it never saw cause 3. Look at: the frame benches of a look switch (the trim), and the time of the two
`rigs_give_their_memory_back` tests (about 20 s in `lco-ui`, 11 s in `lco-themes`, each in a process of its own).

### User data

Nothing of the user's was touched: no console data, no Lutris data, no install; no process of the user's was started
or stopped.

## Review (the phase lead's fix task, label p6a-fix, 2026-11-29)

The review of phase 6a (label p6a-rv-safety) confirmed ten findings: seven medium, three low. All are closed: nine in
code, p6a-rv-safety-9 by a line in the spec (the two looks are parked). Each code fix has a test that failed on the code
before it, and each part of a fix was broken once more at the end to see a test fail (the mutation scripts `mut*.py` and
their logs, `~/Dev/sandbox/lco-phases/p6a-fix/`). The work was cut off by the machine going down on 2026-11-29
at 16:38; nothing of it was lost.

| Id | Outcome | What changed | Test |
|---|---|---|---|
| p6a-rv-safety-1 (medium): a cut-off mp3 ended the sound thread or the app | fixed (57bc1ad) | every piece of decoder code runs inside `guard::guarded` (a panic is "this file does not play", one log line, the file is skipped): `probe`, `Clip::from_file`, songs. `song.rs` replaces rodio's `build_looped`: every pass of a loop is a decoder of its own, built on the engine thread and queued before the pass before it ends (no gap), and what the output's callback pulls from (`Pass`) ends where its decoder panics. `Engine::turn` catches a panic of the engine itself and starts over; `Audio::send` says once when the thread is gone | `a_cut_off_mp3_does_not_decode_and_does_not_panic`, `a_folder_of_a_cut_off_mp3_leaves_the_sound_thread_alive`, `a_song_that_broke_while_it_played_is_tried_once`, `a_panic_in_the_engine_is_caught_and_sound_goes_on`, `the_sound_thread_outlives_a_panic` (tests/audio.rs), the unit tests of `song.rs` and `guard.rs`, the cut-off mp3 in `theme_check_audio`. 34 mutations caught |
| p6a-rv-safety-2 (medium): a sound output that dies while it is open | fixed (51ceb60) | the output is opened with an error callback that sends the engine `Cmd::Lost`; the engine closes the output, keeps the song's place and opens again after 3 s, or after 60 s when that happens twice within 60 s. At most 32 UI sounds wait in an output (a stuck one no longer grows), and a clip's samples are shared, not copied. Another device than the default one is taken only until the default one worked once | `the_sound_thread_hears_of_a_lost_output`, `a_lost_output_is_opened_again_and_the_song_goes_on` and the cases beside it (tests/audio.rs), `a_stuck_output_takes_few_sounds_and_copies_none`, `a_stream_s_end_is_reported_and_a_glitch_is_not`, `another_device_is_taken_only_until_the_default_one_worked` (backend.rs). 29 mutations caught. Live, on a private PipeWire with a null sink (`live/dead.out`): killed and started again with music playing, the music is back 6 s later with no key pressed; 400 UI sounds while it was dead took 0.5 MB (before: 12.8 MB); killed again at once, it is back a minute later |
| p6a-rv-safety-3 (medium): a key set before the saved keys arrive replaced the saved value | fixed (2bec8e8) | the saved keys are read before a theme's first screen (at the start, and in a live switch's prepare worker). Should a theme still set a key before they are there, the saved value wins (that set is dropped) | `a_default_set_before_the_saved_keys_arrive_does_not_replace_the_saved_value`, `a_theme_s_saved_keys_are_there_before_its_first_screen`, `a_set_that_waits_in_the_queue_when_the_saved_keys_arrive_was_made_before_them` (hub_tests_6a.rs), e2e `e2e_theme_store_restart` runs 3 and 4 with the new test theme `tests/e2e/themes/_storedef` (the finding's own case). All failed before |
| p6a-rv-safety-4 (medium): caps not held in state.db, no key limit, a failed write lost | fixed (2bec8e8) | the caps (256 keys, values of 4096 bytes, now also keys of 256 bytes) apply to the merged map, the saved rows first, and only what passed them is written. `theme_store.rs` keeps unsaved keys per theme, writes one batch at a time in one transaction and puts a failed batch back (a newer value of the same key wins), tried again after 2 s, then twice as long each time up to 60 s, and once more at the exit. A read-only `state.db` is not written | `the_caps_hold_in_state_db_over_many_starts`, `a_key_of_more_than_256_bytes_is_refused`, `a_write_that_fails_is_written_again_later`, `a_write_that_failed_is_written_at_the_exit`, `unsaved_keys_arm_the_timer`, `a_write_whose_worker_does_not_start_is_written_later`, `nothing_is_written_to_a_read_only_state_db` (hub_tests_6a.rs), `a_batch_is_written_whole_or_not_at_all` (lco-state), eight unit tests of `theme_store.rs`. Both findings: 24 mutations caught; the e2e fails on a build with the fix taken out |
| p6a-rv-safety-5 (medium): file work on the UI thread at every sound and music recheck | fixed (0d865ce) | the UI thread hands the engine the theme's sound data (`Cmd::Theme`) and then names only slots and routes; the engine thread looks the files up and keeps an answer 5 s. A thread that called `ban_lookups_here` (the app's UI thread, `uithread::mark_ui`) fails a debug assertion when it looks for a sound file. The Self-check sentence of merge 5 has a correction | `a_banned_thread_cannot_look_for_sound_files`, `the_engine_finds_a_theme_s_sounds_and_music_itself` (tests/audio.rs), `the_marked_thread_cannot_look_for_sound_files`, `a_theme_s_sounds_reach_the_engine`, `a_route_is_sent_once_until_it_is_old`, `an_engine_that_is_attached_later_gets_the_theme_with_the_user_s_folder`, `ui_music_follows_route_and_theme`. 25 mutations caught. Hidden run with the reviewer's way of looking (a shim that logs the UI thread's file calls, `live/uiio-2000.log`): 40 s of moves with 2000 songs, no call for a sound or a song (before: two per move and 2000 every 10 s) |
| p6a-rv-safety-6 (medium): `lco-theme check` refused a good theme on a relative path and skipped its parents' sounds | fixed (272fe9d) | `audio_check.rs` canonicalises the theme folder before it compares, and looks at the `[sounds]` of every theme of the chain under that theme's id (a theme's music is its own: only the theme checked) | `theme_check_audio_finds_the_sounds_of_a_relative_path`, `theme_check_audio_looks_at_the_parents_sounds` (both failed before; 6 mutations caught); the reviewer's themes checked again |
| p6a-rv-safety-7 (medium): Silver Blades' game page drew values without their source | fixed (6b3f697, e0b395e) | its list is limited to the Organize fields, as Orbit's. The new test found two more: **Handheld**'s game page drew eleven core fields without a source (it draws it beside the label, in the chip and under the description now), and **Orbit**'s Organize list had no height, so it was never drawn (it is now) | `every_theme_draws_a_field_with_its_source` (looks.rs; every group and every core field, every route and layer of base and the four looks). Failed before with Silver Blades (4 lines), Orbit (1) and Handheld (11). 11 mutations caught |
| p6a-rv-safety-8 (low): the sound rule untested on most screens | fixed (b97a696) | the test below. It found base's own game page, dialog and Home's top bar silent on a move: they follow the rule now (base has no sound of its own; a user's own file for base is heard there now) | `every_theme_place_sounds_once_per_step_and_never_at_an_end` (looks.rs; Home, game, Hidden, main menu, power, dialog of base and the four looks: each step one move, none at an end, LT and RT), the top bar in `base_sounds_only_on_a_real_move`. Failed before on base (8 lines); 32 mutations caught: every sound call of each of the 24 look screens and 5 base files taken out, a sound at both ends on three |
| p6a-rv-safety-9 (low): Flow's and Handheld's game pages leave parts out | documented (9a76fc2) | `docs/phase6a-spec.md` 3.1 says what each look's game page draws: both show the Organize fields on Details only, Flow draws no page badge (the looks are parked) | none (a document) |
| p6a-rv-safety-10 (low): the crates' licences | fixed (9a76fc2) | `docs/third-party-crates.md` (414 crates the binaries link, with version, licence and source address; the other packages of `Cargo.lock` by name), made by `scripts/third-party-crates.py`; `docs/third-party.md` has Symphonia's MPL-2.0 section and names no dropped phase; check `crates` of `scripts/check-docs.py` compares the list with `Cargo.lock`, and `make check` compares it with `cargo tree` | 11 cases in `scripts/test-check-docs.py` (10 mutations caught); before the fix the check listed 11 problems |

**Found while fixing, fixed too.** A key that the old theme set at the moment of a live switch was saved under the new
theme's name (`a_key_one_theme_sets_as_it_goes_is_not_the_next_theme_s`, `each_instance_has_the_theme_store_of_its_own_theme`,
`a_new_instance_has_its_own_theme_s_store_whenever_the_hub_pushes`). With the extension host off, the ThemeStore was
never loaded or saved (`the_theme_store_needs_no_extension_host`).

**Goldens re-blessed** after looking at old and new (`rebless/` in the scratch): `states/silver-blades/silver-blades-game`
(the four field rows are gone: Play time, Last played, ProtonDB, Main story), `states/handheld/handheld-game` and
`handheld-game-running` (the sources beside the genre chip and the facts). Nothing else in them changed (the boxes of the
changed pixels are in the texts' rows).

**Defaults chosen**

- **RV-1** A saved value wins over a key the theme set before its saved keys were there (replaces host default H-3). Known
  limit: a default that a theme sets in a later turn of the event loop (a Timer or a `changed` handler) after the keys
  came counts as the theme's own.
- **RV-2** A lost output is opened again after 3 s, after 60 s when it dies again within 60 s; a device that cannot be
  opened is tried every 60 s, as before. Once the default device worked, no other one is taken (the console must not
  move to another output by itself).
- **RV-3** The engine keeps a lookup 5 s and the UI sends the route again every 10 s, so new songs are found within 10 s
  as before (replaces host default H-7).
- **RV-4** `lco-theme check` looks at the parents' sounds, not at their music: a theme's music is its own (`chain.rs`).
- **RV-5** The fix of Handheld and Flow is small where they are parked: a source beside each value, nothing more. Their
  Organize fields stay on Details.
- **RV-6** `docs/third-party-crates.md` is a file of its own (485 lines), linked from `docs/third-party.md`.

**Open items** (low, in the user's checklist under "Known small issues")

- **RV-o1** Flow's grids (Library, a category page, Hidden) and its grouped Library play `move` for LT and RT; spec 3.1
  says `scroll`. The shared test allows it for Flow only. Flow is parked.
- **RV-o2** A move between two parts of a page (a row to the top bar, the games to the tabs, the pages to the rows in
  Properties, the blades to a panel) plays no sound in base, Handheld, Orbit and Silver Blades; Flow plays one. Spec 3.1
  speaks of the focused index, so no test asks for it.
- **RV-o3** Handheld and Flow: see p6a-rv-safety-9.

**Self-check** (lean list)

- **Delivered:** the ten findings above, the three defects the new tests found (Handheld, Orbit, base), two ThemeStore
  defects. `docs/api.md`, `docs/themes/guide.md`, `docs/themes/api-reference.md` (regenerated), the spec 3.1, 3.4 and 3.5.
- **No write to real Lutris or console data:** tests use temporary folders; every app run went through
  `tests/bench/run-hidden.sh`; the sound server of the live runs was a private one inside the sandbox.
- **No file, database or network work on the UI thread:** finding 5 removes what was there; the ThemeStore is read and
  written on `bg` workers. The UI thread still stats `pga.db` and its WAL every 2 s (phase 1's poll, as before).
- **No panic on bad input:** that is finding 1; a theme with a broken sound gets a message of the check.
- **No made-up value:** finding 7 (a value shows its source). **No key** is involved anywhere.
- **Every shipped theme draws every screen:** `make theme-check` (check, conformance with `items-per-game`, screens) passes
  on base and the four looks. Focus and B: no navigation changed; the conformance run and the input contract pass.
- **Frame cost:** no element per game or row was added; Handheld's two new Texts per known fact are on the game page.
- **Each new test fails with its code broken** (the table).

**Check.** `make JOBS=6 check-all` on 01f6d71 (a docs commit on 9a76fc2, the last code) under `capped.sh 20`, `WAYLAND_DISPLAY`
and `DISPLAY` unset, 29 Nov 18:15 to 19:53 (`gate.log`, `gate-logs/`): **CHECK-ALL PASS, all 26 steps green** at the
first run. Seconds: check 1229, lint 93, helper-test 42, run-hidden-test 16, e2e 102, e2e-startup 75, e2e-library 51,
e2e-themes 91, e2e-ext 102, e2e-focus 35, e2e-phase4 577, e2e-phase6a 138, nested-activate 17, input-idle 47, golden
2107, golden-api 131, golden-real 236, theme-check 273, release 100, install-test 24, core-readback 9, core-integration
90, api-doc 0, check-docs-strict 1, bench 274, ids 0. `check`: 2498 passed, 0 failed, 24 ignored in 84 programs (2442
in gate run 5). `ids`: all 741 required ids ran. `bench_rules_5000/pga_rebuild` 4.28 ms (limit 5). `check-slow` was not
run. Before the gate, on 9a76fc2: clippy on every target and with `e2e`, `make lint`, `make theme-check`, and the 88
mutations of findings 1, 2 and 5 once more (88 caught, `mut-final.log`).

The frame bench of base in that run (load 0.43; CPU ms per frame, the bound in brackets): Home at rest 0.792 (1.36), the
Library at rest 2.376 (3.72), focus moves 3.841 (6.12), scrolling 5.699 (8.55), tab switches 6.758 (11.03) at 58.7 fps;
first frame 609 ms (959), RSS settled 498 MB (595), with the Library 564 (658), after the full scroll 623 (717), idle CPU
0 % on Home and 0.033 % in the Library (0.2). Gate run 5 read 0.792, 2.442, 4.028, 5.484, 7.072, 599 ms, 507, 569, 625
MB. The four looks are parked and were not measured; only their game pages changed, which the bench does not open.

**User data.** Nothing of the user's was opened or written. The metadata (names, sizes, times) of the four console
folders at the end (20:00) is, line by line, what the gate read on 29 Nov at 13:38; the installed programs and `pga.db`
have the times they had then; `~/.config/lutris` does not exist. No process was left running, no second cargo target made.

**Not verified.** Nothing of it ran on the real desktop, sound device or pad: T-40 has the step for a lost output.

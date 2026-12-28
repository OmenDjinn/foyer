# tests/bench: hidden runs of the app

Run a native binary so it cannot touch the real desktop, devices, system bus, the user's
Lutris/Steam data or the network.

    tests/bench/run-hidden.sh [--out PNG] [--size 2560x1440] [--outputs N] [--delay S | --marker FILE]
                              [--fixture DIR] [--path-mode clean|session] [--env K=V]... -- COMMAND...
    tests/bench/isolate.sh [--net] [--rw DIR] [--dev NODE] [--env K=V] [--pidfile F] FIXTURE session|clean -- COMMAND...

`run-hidden.sh` starts `COMMAND` inside a nested `kwin_wayland --virtual` (size, output
count configurable) inside `isolate.sh`, takes one spectacle screenshot after a delay or
when a marker file appears, stops the command by PID, checks that no process carrying the
fixture marker is left (exit 5 if one is) and moves the PNG to `--out`. Logs go to
`<out>.d/` (kwin.log, inner.log, command.log, command.rc). About 5 s for a trivial command.
The command sees `WAYLAND_DISPLAY=lco-nested`, no `DISPLAY`, HOME and XDG_*_HOME in the
fixture, `XDG_RUNTIME_DIR=/run/lgui/rt`, a private session bus, no `/dev/input`.

Always call it from a shell that has the real session variables removed:

    env -u WAYLAND_DISPLAY -u DISPLAY -u PULSE_SERVER -u PIPEWIRE_REMOTE -u DBUS_SESSION_BUS_ADDRESS \
        tests/bench/run-hidden.sh --out /tmp/x.png -- lutris-console --windowed

(`isolate.sh` builds the child environment from a whitelist and refuses to start if a real
session variable would leak, so this is belt and braces. It also refuses any fixture folder that is the real home or
inside it, except under `~/Dev`; `tests/bench/isolate-guard-test.sh` feeds it the console's own folders, `.ssh`, keyrings
and more.)

Files: `isolate.sh` (sandbox: env -i whitelist, bubblewrap with new pid/ipc/uts/net
namespaces, read-only `/`, minimal `/dev`, empty `/run`, `/tmp` and `~`, private
bus from `bus.conf`, PATH shims first, exit 97 if the real `~/.config/lutris` appears),
`bus.conf` (private session bus, no service activation), `shims/` (no-op systemctl,
loginctl, reboot, sudo, ... they log to `$FIXTURE/shim.log`), `run-hidden.sh`,
`nested-outer.sh` (starts KWin), `nested-inner.sh` (runs the command, screenshot, teardown).

GPU: `run-hidden.sh` exposes `/dev/dri/renderD128` and the `/dev/nvidia*` nodes (never
`/dev/dri/card*`, `/dev/input`, hidraw, i2c, snd) so KWin and GL renderers work. Use
`--no-gpu` to test without. For the golden tests use `SLINT_BACKEND=winit-skia-software`.

## The benchmarks

The old `make bench` harnesses (`bench.sh`, `ui-bench.sh`, `frame-bench.sh`, the frame scripts and
`frame-limits.toml`) are gone with the old Hub host. What is left measures the NXE console:

| Script | What it does |
|---|---|
| `nxe-mem-probe.sh LABEL BIN` | one hidden run of the NXE console, sampled at four checkpoints (memory, frame time) |
| `nxe-baseline.sh save / check` | turns the probe into a yes/no check against a saved baseline (`baselines/`) |
| `mem/` | the sampler (`probe-inner.sh`), the NXE driver (`nxe-inner.sh`, `nxe-steps`), `report.py`, `baseline.py` |

`load-lib.sh` holds the load check (`load_check`: wait while the 1-minute load is not below `LCO_BENCH_MAX_LOAD`,
default 4, for up to `LCO_BENCH_WAIT_S`, default 300 s, then exit 75); nothing sources it at the moment.

The memory probe (`nxe-mem-probe.sh`, `mem/probe-inner.sh`, `mem/report.py`; phase perf spec 8.4): one hidden run of the release build, sampled from
outside the app at Home (settled), the Library at rest, after a full scroll and 60 s later: VmRSS, anonymous memory
resident or swapped, the `[heap]`, the other anonymous mappings, the GPU driver's mappings, file pages, threads, and the
heap trims of the image loader. `tests/bench/nxe-mem-probe.sh LABEL BIN` writes
`target/bench/mem/<label>/report.txt`; `python3 -I tests/bench/mem/report.py RUN RUN...` puts runs side by side
(compare the anonymous column, not RSS: zram swaps idle pages). Options, A/B runs and heaptrack: the script's header.
About 3.5 minutes.

`tests/bench/nxe-mem-probe.sh LABEL BIN` is the same probe for the NXE look: NXE has no e2e script, so the app is driven
by `NXE_STEPS` (`mem/nxe-steps`) and `mem/nxe-inner.sh` asks for the four checkpoints on a timer (settled ~16 s, library
~50 s, scrolled ~84 s, idle60 ~146 s). It needs the NXE test kit (`LCO_NXE_KIT`, default the sandbox fx3) and `lco-theme`
beside BIN. Compare `anon+sw`, not RSS: the GPU driver's mappings swing by tens of MB between runs.
At each checkpoint `probe-inner.sh` also lists the console's child processes (pid, anonymous and swapped kB, name) in
`run.png.d/<checkpoint>/children.tsv`.

### The NXE baseline (one-host stage 0, P5)

`tests/bench/nxe-baseline.sh` turns `nxe-mem-probe.sh` into a yes/no check of the NXE console's RAM and frame time:

- `nxe-baseline.sh save [NAME]` copies the build (`target/bench/release/lutris-console` with `lco-theme`, and this
  checkout's `themes/` and `nxe/`) to `target/bench/baseline-NAME/`, measures the copy and writes
  `tests/bench/baselines/nxe-NAME.txt`: what was measured (git commit, binary sha256, theme sums, kit sum, walk, machine)
  and each figure's mean, spread and per-run values. Nothing is replaced unless every run succeeds.
- `nxe-baseline.sh check tests/bench/baselines/nxe-NAME.txt [--bin BIN]` (or `make nxe-baseline BASE=...`) measures
  BIN. While the baseline's copy is still in `target/bench/` and still the build the file names, the copy is measured
  again in the same sitting and the two take turns (A B, B A, A B ...), so both see the same machine. Without the copy
  it judges against the saved runs, with every limit doubled, and can only say FAIL or INCONCLUSIVE.
- Each build gets 1 warm-up run first (thrown away: the first run of a sitting came out about 20 MB lighter on
  2026-12-14) and then 5 measured runs. A run is about 2.6 min, so a check at the defaults is 12 runs, about 32 min.
  At 3 runs the noise band on the RAM checkpoints was +/-26 to 42 MB, wider than the 20 MB limit; 5 runs narrow it.
- The gate (the stage 1 kill gate): every `anon_*` checkpoint and `peak_anon` +20 MB, and `frame_p95` +0.5 ms (the
  plan's "worst frame", changed to p95 with the user's OK on 2026-12-14: the 95th percentile of the half-second
  windows' costliest frames; the single costliest frame moves by about 2 ms between runs of one build, so it is shown
  as a watch figure). Watch figures (child processes' RAM, mean frame, frame gaps) are shown and never change the exit
  code. A gated change closer to its limit than its 95 % noise band is "unsure": run again with more `--runs`.
- `frame_p95` follows the GPU's power state more than the build (found 2026-12-20). With the GPU idle (0 % busy)
  both builds read 8-11 ms and jump between runs; with something keeping it lightly busy (3-30 %) both read 3.4-4.2
  ms. `nxe-e3-3-off.txt` (4.10 ms) was saved with the GPU 15-29 % busy, so its "for reference" frame line is not
  comparable with an idle sitting. For a frame verdict hold the clock floor for the whole check:
  `sudo nvidia-smi -lgc 1500,3345` before (floor only, the maximum stays) and `sudo nvidia-smi -rgc` after.
- With the clock floor, `frame_p95` lands on ordinary scroll windows (about 3.3-3.7 ms), and one build's runs spread
  about ±0.4 ms. 6+6 runs cannot tell 0.3 ms apart: End 3's +0.317 at 6+6 came out +0.12 (-0.17..+0.39) at 10+10
  and the opposite way in an interleaved 4+4 (2026-12-20, `research/end3-plan.md`). For a 0.1-0.2 ms verdict use
  about 30 runs a side; `research/end3-final-ab/walk-cmp.py` splits a run's window tops by walk phase.
- Exit codes: 0 ok, 1 a gated figure over its limit, 2 bad use, 3 a run failed or the copy is not the named build,
  4 the machine never got quiet (1-minute load under 1.0 and the GPU under 30 % before each run), 5 inconclusive.
  The check also warns when the sources are newer than BIN, BIN is the baseline's own build, or the walk, the kit or
  the machine changed since the baseline.
- With the copy measured again, the checkpoint screenshots of each new run are compared with the baseline's first run:
  a checkpoint where more than 1 % of the pixels differ is listed under PICTURES DIFFER (unless the baseline's own
  runs differ that much there). It changes no exit code, but a figure measured on another screen means nothing: on
  2026-12-18 a spike build came out 98 MB lighter because the wide picture of the game in front never came up.

`tests/bench/mem/baseline.py` (the figures and the verdict) says exactly how each figure is read; `nxe-baseline.sh
report RUN_DIR...` prints the figures of finished runs.

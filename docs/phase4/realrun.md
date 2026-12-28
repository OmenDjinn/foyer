> Historical: describes the old Hub host and themes deleted 2026-12-19; copy in ~/Documents/Foyer-shelved-themes-reference

# The real session of 2026-11-26

What went wrong when you used the installed console (build 9eb3b4a) on 2026-11-26, why, and what branch
`phase4-realrun` changes. Written by the task labelled pa-realrun on 2026-11-27. Linked from [record.md](record.md).
Every reproduction ran hidden, in a nested KWin with a fixture; nothing ran on your desktop or on your data.

## What happened

| Time | What | Source |
|---|---|---|
| 17:03:34 to 17:05:14 | First start of the day: 1 min 40 s, 6.1 s of CPU, 308 MB. No game. | your user journal |
| 18:54:37 | Second start, from the desktop entry (unit `app-org.lutrisconsole.Console@<id>.service`) | journal |
| 18:54:43 | Lutris 0.5.22 starts as the console's child: the console ran `lutris lutris:rungameid/<id>` for eFootball PES 2021 | Lutris's own log (copy read by reader r2) |
| 18:54:48 | PES2021.exe starts; its fullscreen window covers the console from 18:54:49 | kernel log, Wallpaper Engine plugin lines |
| 18:56:37, 18:58:37 | The console's only log lines: `ERROR ... boot guard kept: the theme has focus but the renderer has reported no frame yet` | journal |
| 19:00:37 | Not in the journal: the boot guard's third tick counts the start as good without frames, as a WARN that the log filter dropped, and removes the boot record. The timer then kept firing every 2 minutes for the rest of the run | code (app.rs at 8442917); `~/.local/state/lutris-console` was last changed at 19:00:37.29 |
| 19:31:38 | Alt+F4 on the game. Your Alt+F4 is `kdotool getactivewindow getwindowpid \| xargs kill -9` (the "Kill Process" unit), not KDE's "not responding" dialog | journal, `net.local.kdotool.desktop` |
| 19:31:40 | Lutris: "Stopping eFootball PES 2021 SEASON UPDATE (wine)", "Shutting down Lutris"; Lutris writes `pga.db` (its playtime) | Lutris's log, the file's mtime |
| 19:43:41 to 19:43:48 | DP-2 sends hotplug "change" events, nvidia-drm logs flip timeouts | journal |
| 19:45:33 | Alt+F4 on the console: SIGKILL. systemd's line for the unit: 2 h 40 min of CPU, 5.2 GB memory peak, 694.8 MB swap peak | journal |

## The cause

1. **The CPU, memory and swap numbers were the game's, not the console's.** The console started Lutris as a plain
   child process. `setsid` gives it a new session but keeps it in the console's cgroup, so Lutris, umu, Proton, Wine
   and PES ran inside the console's systemd unit for 36 minutes. systemd's "Consumed ... memory peak ... swap peak"
   line counts the whole cgroup, and so do System Monitor and systemd-oomd. 36 minutes of a game under Wine at about
   4 cores is about 2 h 24 min; Lutris, Wine's helpers and the console make up the rest.
2. **The boot guard errors were a real console bug, but a harmless one.** With the default renderer the console
   draws through Skia's wgpu surface. That surface calls Slint's rendering notifier only when Slint is built with
   the feature `unstable-wgpu-30`, and this build did not have it. The notifier was accepted and never called, so
   the boot guard never saw a frame although the screen was drawn. It logged an ERROR at 2 and 4 minutes, a hidden
   WARN at 6 minutes, and from then on removed the boot record again every 2 minutes. Every start of 4 minutes or
   more with the default renderer did this. A start you end with Alt+F4 (kill -9) within 6 minutes counted as an
   unfinished theme start; two in a row make the next start use the base theme, or safe mode when base was the theme
   (your preset dracula is a palette of base). With the fix a start counts as good after 2 minutes. _(2026-11-28,
   phase perf after the install: once it has run 30 s, and a screen that reports no frames is forgiven at the third
   30 s look, 90 s; docs/phaseperf/record.md, "After the install".)_
3. **The journal said nothing else** because the console's default log filter kept only ERROR lines: no "fullscreen
   on output", no "lutris launch spawned", no focus, no frame report.

Not known, and not reproducible here: what the console showed after the game, from 19:31:40 until you killed it at
19:45:33, and whether you started PES 2021 yourself. The new log lines below answer the first question next time.

## How it was reproduced

Hidden nested KWin (`tests/bench/run-hidden.sh`), two virtual outputs at 2560x1440 and 60 Hz, `output = "Virtual-1"`
(the second output, as DP-2 is not KWin's first), `take_focus = true`, the default renderer, `LCO_E2E_PRODUCTION=1`
(boot guard and watchdog on), a synthetic fixture whose game 900001 was replaced by a stand-in "heavy game": a
fullscreen test window over the console, 2 busy processes and 1 GB held. The whole hidden run sat in a transient user
scope, so systemd's "Consumed" line for it shows what a unit total includes. The nested outputs cannot do HDR, wide
gamut, VRR or 240 Hz (KWin's virtual backend has none of them).

| Run | Build | Result |
|---|---|---|
| E1 | 8442917 (the same launch, boot guard and renderer code as 9eb3b4a) | The game's cgroup was the console's (`/proc/<pid>/cgroup` equal). systemd: 3 min 5 s of CPU, 1.6 GB memory peak, 234 MB swap peak for the scope; the console itself 0.83 s of CPU in 255 s and at most 383 MB; the game 175 s. The log had exactly the two lines of your journal, at +2 and +4 minutes, while Slint's own counter showed frames drawn |
| E2 | the fix, release | Frames counted through wgpu from the first draw; the boot guard's first tick: "the start counts as good (focus, heartbeat, a drawn frame)". The console used 50 ms of CPU in 60 s while the game covered it, 0.78 s in 195 s in all, at most 387 MB |
| E3 | the fix, release | Virtual-1 turned off and on with kscreen-doctor inside the nested session: KWin moved the console to Virtual-0 and back to Virtual-1; 10 ms of CPU while off, frames came again after. No redraw spin |
| E4 | the fix, release, 12 minutes | see "The long run" below |

## What branch phase4-realrun changes

| Commit | Change | Test (each fails with its change reverted once) |
|---|---|---|
| 2c51bcf | A game starts in its own systemd user scope: `systemd-run --user --scope --quiet --collect --unit=app-lutrisconsole-net.lutris.Lutris-<id>x<pid>x<time>.scope -- lutris lutris:rungameid/<id>`, named like KDE's own app scopes. Only when the console runs under your systemd user manager (its cgroup is under `user@<uid>.service`, the manager's private socket exists, `systemd-run` is on PATH); otherwise, and with `LCO_GAME_SCOPE=0`, the plain child as before. `setsid`, the tracker and Stop are unchanged (the scope runs Lutris in the foreground) | `a_scope_needs_the_user_manager_its_socket_and_systemd_run`, `scope_units_follow_the_desktop_naming_and_never_repeat`, `the_command_line_wraps_lutris_in_systemd_run_only_with_a_scope`, `a_scoped_launch_runs_lutris_through_systemd_run` (a stand-in systemd-run); the live test `live_a_launched_game_leaves_the_console_cgroup` (`LCO_LIVE_SCOPE_TEST=1`, a stand-in lutris script in a real scope) passed once: the journal said "Started Lutris game 900001 (started by Lutris Console)" |
| bd15fa3 | Slint's feature `unstable-wgpu-30`, so the wgpu surface calls the notifier. A renderer that accepts the notifier and never calls it no longer needs frames (frames are required once it has called). The boot guard's lines say what it sees (renderer, how frames are reported, frames since the theme was built and in all, the wanted output, the window's output, fullscreen, focus, size, visible), at WARN or INFO, at most 5 "kept" lines, and the timer stops once the start counted as good. The default log keeps warnings and the console's own info lines. A self-watch thread | `tests/e2e/startup.sh` check 6 (below); `a_notifier_that_is_never_called_does_not_hold_the_start_back`; `the_default_log_filter_keeps_warnings_and_the_console_milestones`; the five self-watch tests |
| f0c77dd | `tests/e2e/startup.sh` check 6; the window's focus and occlusion changes and every activation request are logged at INFO (at most 200 window lines a run); the `--script` words `wait boot-guard`, `wait frames`, `frames mark`, `wait frames-after-mark`, `wait output`, `boot report`, `expect frames-counted`, `expect frames-api`, and `LCO_E2E_FULLSCREEN=1` | `window_focus_and_occlusion_changes_are_logged_up_to_a_bound`; check 6 greps the focus and activation lines |
| ff871ab | clippy | |
| 24be1bf | `phase4` merged in (pa-leak: test runs never start the installed helper) | |
| 538080c | The boot guard's log decision as `GuardLog` in `crates/lco-ui/src/app.rs`, so the bound and the end are tested | `the_boot_guard_logs_what_it_saw_a_bounded_number_of_times_and_ends_once_good` |

**The guard, so this kind of fault cannot burn CPU or memory unnoticed again.** `crates/lco-ui/src/selfwatch.rs`: a
thread reads `/proc/self/stat` and `/proc/self/statm` every 30 s (the console's own process, never a game's). When the
console's own CPU stays above 0.5 cores for two periods in a row, or its resident memory passes 1.5 GB, it logs one
WARN with the three busiest threads, and the UI thread adds the window report (renderer, frames, output, focus). An
alarm re-arms only after the value fell below 0.25 cores or 1 GB, and a run logs at most 10. With games in their own
scope, systemd's numbers for the console's unit are the console's own again, and the boot guard's lines now say what
it saw.

**The production start is now under test.** `tests/e2e/startup.sh` check 6 starts the console hidden on the
production path (boot guard, watchdog, child validation) with the default renderer, fullscreen on the second of two
outputs and no `RUST_LOG`, waits for the boot guard's first tick (120 s; 30 s since 2026-11-28), and checks: frames are counted through
wgpu, the boot guard says "the start counts as good (focus, heartbeat, a drawn frame): renderer skia (reports frames
through wgpu)", no "boot guard kept" and no ERROR line, the info lines are kept, the window's focus is logged, and a
Guide press while unfocused logs its activation request. With the feature removed it fails at `wait frames 1 30`
(timed out), the defect of your session. Before this no e2e ran the default renderer on the production path: the
theme e2e runs use Skia's software renderer, which never calls the notifier either, so no test ever saw a frame
counted on that path. The `e2e-startup` step takes about 2 min 50 s now instead of 42 s. The default log of that
run is 14 lines in 2.5 minutes. _(2026-11-28: with the 30 s tick the step takes 75 s; the good line comes 32 s
after the start.)_

## The long run (E4)

The fixed release build on the production path for 12 minutes (2 outputs, `output = "Virtual-1"`, take_focus on, no
`RUST_LOG`, no Slint frame printing), sampled every 5 s:

| Part | The console's own CPU | Note |
|---|---|---|
| Start, then 110 s idle | 0.55 s in all, 40 ms of it in the 110 s | frames counted through wgpu from the first draw |
| Boot guard tick at +120 s | | "the start counts as good (focus, heartbeat, a drawn frame)", timer stopped |
| The stand-in game for 5 minutes, fullscreen over the console | 130 ms in 240 s | 2 busy processes, 1.8 GB resident |
| 2 minutes after the game | 30 ms | frames again at once; "activation: Requested(KwinScript)" logged |
| Virtual-1 off for 60 s | 20 ms in 30 s | KWin put the console on Virtual-0 |
| Virtual-1 on again, 2 minutes | 30 ms | back on Virtual-1 and drawing |
| The whole run | 0.94 s in 725 s (0.13 % of a core, most of it the start) | resident memory at most 387 MB and flat; 20 log lines; no self-watch warning |

systemd's line for the hidden run's scope, which here still held the game as a plain child (the nested session has no
user manager to make a scope with): 10 min 7 s of CPU and 1.5 GB memory peak, almost all the stand-in game's. That is
the shape of your session's numbers; with the fix the game's share goes to the game's own scope in your session.

## Ruled out, with the evidence

* **KDE's "not responding" kill.** The two "Kill Process" units are your Alt+F4 binding (kill -9). The 19:31:38 press
  hit PES (Lutris logged the stop at 19:31:40, the console lived on); the 19:45:33 press hit the console.
* **A stuck UI thread.** The boot guard's timer fired on time at +120.0 s and +240.0 s, and the 30 s watchdog never
  aborted.
* **A redraw spin after a surface failure, or after the output went away.** E3 turned the console's output off and on:
  10 ms of CPU while off, frames again after, no spin. Not tested: the real DRM flip timeouts of 19:43 (no nested
  backend makes them).
* **A configure loop on the named output.** The console asks for its output once; `tests/e2e/startup.sh` checks 1 and 6
  and E1 to E4 moved it to Virtual-1 at once and kept it there.
* **The console's memory or CPU growing.** E1, E2 and E4: the console's resident memory stays flat near 385 MB, and its
  CPU stays under one second for 12 minutes of use; an idle console draws no frame (2 frames in the first 2
  minutes of check 6), so a 240 Hz output does not cost more at idle.
* **A theme rebuilt in a loop, the input reader, the game tracker, the hub's event log.** Bounded or one-shot in the
  code (readers r1 and r2 checked each), and E1 to E4 show no growth.
* **A fallback to another renderer in your session.** The fallback writes its reason to stderr, which the journal
  keeps; there was none, and with OpenGL the frames would have been counted.

## Open

* **What the console showed after the game, and whether its focus came back.** Unknown; the journal of the next real
  session now has `window focus: true|false`, `window occluded: ...`, `activation: Requested(...)` and the boot
  guard's report.
* **Whether you started PES 2021 yourself.** Reader r1 found a way a launch could start without a press the
  controller-wake service saw: SDL reports a button that is already held when the pad's dock re-enumerates it (here
  at 18:54:39 to 18:54:41, 2 s after the start), and the input layer turns a South press into Accept at once. One
  Accept on Home only opens the game page; a launch needs a second Accept, so this needs the button held through two
  enumerations of the dock. Not tested; the question is in the final-round row S-25.
* **Your monitor's real conditions** (HDR, wide colour, VRR, 240 Hz, the NVIDIA "NVD" stand-in screen when the Samsung
  is off): the nested session has none of them. The final-round row below covers them.
* **Wine left behind after a killed game.** With the game in its own scope, what stays is in the game's scope and
  visible as such (`systemctl --user list-units 'app-lutrisconsole-*'`).
* **No automatic way back when `systemd-run` cannot make the scope.** The launch then fails like a broken Lutris
  install (the failure toast, Play works again) on every try; `LCO_GAME_SCOPE=0` is the way out. KDE starts every
  app through the same systemd call, so this is not expected in your session.

## Defaults chosen

* **The game's scope** (D-RR-1): every game the console starts runs in its own transient user scope named
  `app-lutrisconsole-net.lutris.Lutris-<game id>x<console pid>x<time>.scope`, so System Monitor and systemd show it
  as Lutris and not as the console, and stopping the console's unit or systemd-oomd acting on it does not take the
  game with it. `LCO_GAME_SCOPE=0` goes back to the plain child. Question Q-53 in [../final-round.md](../final-round.md).
* **The self-watch levels** (D-RR-2): 0.5 cores over two 30 s periods, 1.5 GB resident; re-arm below 0.25 cores and
  1 GB; at most 10 warnings a run.
* **The default log** (D-RR-3): without `RUST_LOG`, warnings and errors of everything plus the info lines of the
  console's own crates; extension and theme lines stay at warn. `RUST_LOG` still replaces it.
* **Slint's `unstable-wgpu-30`** (D-RR-4): an unstable Slint feature, needed only for the notifier. It also compiles
  wgpu's GL backend and femtovg's wgpu path into the binary (Slint keeps avoiding GL unless `WGPU_BACKEND` asks for
  it). A Slint upgrade may rename the feature; `tests/e2e/startup.sh` check 6 fails if frames stop being counted.
* **A silent notifier** (D-RR-5): a renderer that accepts the notifier and never calls it is treated like one without
  a notifier: the boot guard needs focus and the heartbeat, not frames.

## Self-check (lean mode)

* Delivered: the cause, a fix with tests that fail without it, the guard, the docs; the e2e row named above.
* No real writes: every run used a fixture with the marker; the live scope test (opt-in) only starts a stand-in
  script through your systemd user manager and leaves no unit behind (`--collect`). Your console data, Lutris data,
  `~/.config/lutris` (absent) and `pga.db` were not written.
* No UI-thread I/O added: the self-watch reads `/proc` on its own thread; the boot report reads Slint's and winit's
  memory only. The boot record is removed once per start now instead of every 2 minutes.
* No panic paths added; no made-up value (the report prints what winit and Slint return, "unknown" otherwise); no
  keys; no new screen, so no theme work; focus and B unchanged (logging only).
* Tests fail when broken: each new test failed once with its change reverted (section "Checks").

## Checks

| Check | Result |
|---|---|
| `cargo test -p lco-core -p lco-themes -p lco-ui` (nice 10, `-j 6`, a scratch HOME, `LCO_REQUIRE_SANDBOX=1`), after the merge of `phase4` | 1457 passed, 0 failed, 17 ignored; `lco-ui` again after 538080c: 963 passed, 0 failed, 3 ignored. The scratch HOME stayed empty |
| clippy `--all-targets -D warnings`, and `-p lco-ui --features e2e --all-targets -D warnings` | both green, again after 538080c |
| `cargo fmt --check` | green |
| `make lint` | LINT PASS (18 scripts, 36 PASS lines), with the new paths of `e2e-startup` in `tests/gate/step_files.txt` |
| `make e2e-startup` | STARTUP E2E PASS in 167 s; 173 s after 538080c |
| `make e2e-themes` | THEMES E2E PASS in 75 s; 74 s after 538080c |
| `make e2e-focus`, `make e2e`, `make e2e-library`, `make install-test` | FOCUS E2E PASS (38 s), E2E PASS (101 s), LIBRARY E2E PASS (22 s), install-test green (125 s, the release build included) |
| `python3 scripts/check-docs.py --strict` | ok |
| Not run | golden, golden-api and golden-real (no drawing code changed: the notifier only counts frames, and the golden renders use the software renderer), e2e-ext and e2e-phase4 (their code changed only by log lines), the full gate |

Each new test failed once with its change reverted, and passed again with it:

| Test | Reverted | Result |
|---|---|---|
| `a_scope_needs_the_user_manager_its_socket_and_systemd_run`, `the_command_line_wraps_lutris_in_systemd_run_only_with_a_scope`, `a_scoped_launch_runs_lutris_through_systemd_run` | the scope in `crates/lco-core/src/launch.rs` | the three failed |
| `tests/e2e/startup.sh` check 6 | Slint's `unstable-wgpu-30` (and the `WGPU30` arm that needs it) | `FAIL wait frames 1 30 (timed out)`, STARTUP E2E FAIL: the defect of the real session |
| `a_notifier_that_is_never_called_does_not_hold_the_start_back` | `focus_ok` on `frames_supported` again | failed |
| `the_default_log_filter_keeps_warnings_and_the_console_milestones` | the old ERROR-only default | failed |
| `window_focus_and_occlusion_changes_are_logged_up_to_a_bound` | the 200-line bound | failed (1002 lines, 201 wanted) |
| `cpu_alarm_needs_two_high_periods_and_fires_once_until_it_rearms`, `a_run_logs_at_most_the_bound`, `memory_alarm_fires_once_and_rearms_below_its_level` | the CPU re-arm level, the bound of 10, the memory re-arm level | each failed |
| `the_boot_guard_logs_what_it_saw_a_bounded_number_of_times_and_ends_once_good` | the bound of 5 "kept" lines; the end after a good start | each failed |

> Historical: describes the old Hub host and themes deleted 2026-12-19; copy in ~/Documents/Foyer-shelved-themes-reference

# Phase perf, part covers: where the memory goes, and the image loader's share

_2026-11-27, task pperf-covers, branch `phaseperf-covers` cut from a601d75 (the perf spec). Spec:
[phaseperf-spec.md](../phaseperf-spec.md) 8.4. Lean process: no review, a Self-check at the end._

Every run was hidden (`tests/bench/run-hidden.sh`: a nested KWin at 2560x1440, a private bus, no network), on a
fixture in my scratch folder, never on your desktop or your data. Fixture: `tests/fixture/build_fixture.py --mode
synthetic --games 5000 --seed 4242 --epoch 1795210000` (the frame bench's options), then a copy of the speed check's
`make_covers.py`: 5009 games, a 264x352 JPEG cover and a 184x69 banner each, 4482 games on the All tab. Base theme,
default renderer (Skia over wgpu on the NVIDIA GPU), release build with the `e2e` feature and line tables (heaptrack
needs symbols; the shipped release strips them, which changes no memory number).

## What I built

| Path | What |
|---|---|
| `tests/bench/mem-probe.sh` (deleted 2026-12-19 with the Hub; the NXE probe is [tests/bench/nxe-mem-probe.sh](../../tests/bench/nxe-mem-probe.sh)) | One hidden run of the app on a fresh copy of `--fixture DIR` (covers hard-linked; `--no-covers` leaves them out), with the e2e script below, sampled from outside by the inner probe. Options `--binary`, `--env K=V` (for the app only, not for the nested KWin), `--heaptrack`, `--downs N`, `--label`, `--out`, `--keep`. Exit 0 only when every checkpoint was sampled, the script passed and the app exited 0. Writes only into its output folder (default `target/bench/mem/<label>`; an earlier run there is replaced, a folder holding anything else is refused) |
| [tests/bench/mem/probe-inner.sh](../../tests/bench/mem/probe-inner.sh) | Runs inside the nested session: starts the app (under `heaptrack --record-only` with `--heaptrack`), samples `/proc/<pid>/status` every 0.5 s, and at each checkpoint writes `smaps_rollup`, `status`, every mapping's Rss, Pss, Anonymous and Swap (summed per mapping name from `/proc/<pid>/smaps`), the threads, and the system's memory pressure |
| [tests/bench/mem/scroll.script](../../tests/bench/mem/scroll.script) | The checkpoints: **settled** (Home, 10 s after `wait settle`), **library** (All tab, `wait settle` and 5 s), **scrolled** (760 Down presses from the first row, then `wait settle` and 5 s; one more Down must keep the selected game, which proves the last row was reached), **idle60** (60 s later). Each checkpoint waits until its sample is written |
| [tests/bench/mem/report.py](../../tests/bench/mem/report.py) | The report of a run (`report.txt`), or several runs side by side; for a heaptrack run, heaptrack_print's top peak sites and the peak by cause (streamed: the per-stack file would be 2.6 GB) |
| `crates/lco-ui/src/images.rs` (deleted with the Hub) | `LOADER_BUDGET_BYTES` = 32 MiB: the loader's cache is an LRU bounded by bytes (width x height x 4 per entry; a stamp per entry and a `BTreeMap` of stamps, so a read or an eviction is O(log n); a picture bigger than the whole budget is not kept) instead of `CACHE_CAP` = 200 entries. A private `heap` module: `trim()` (`malloc_trim(0)` through `libc` under `cfg(all(target_os = "linux", target_env = "gnu"))`, a no-op elsewhere), `rss_bytes()` (`/proc/self/statm`) and `TrimPolicy`. The worker whose job takes the pending count from 1 to 0 (exactly one per drained queue) asks the policy; it trims when RSS grew 16 MiB or more since the last trim and logs `heap trim: rss A MB -> B MB in N ms` at debug level. The first drained queue only takes the starting point: the loader is made on the UI thread, which reads no file. `Loader`'s API (`new`, `request`, `pending`, `cached`) is unchanged; decoding still caps at 600x900 |

Commands: `tests/bench/mem-probe.sh --fixture DIR --binary BIN --label NAME --out DIR [--env K=V] [--no-covers]
[--heaptrack]`, then `python3 -I tests/bench/mem/report.py RUN...` for a side-by-side table.

## Reuse

- **The speed check's kit** (our own scripts, sandbox `lco-perf-2026-11-26/scripts`): `run.sh` became
  `mem-probe.sh` (the run-hidden call, the environment, the load record), `probe.sh` became `probe-inner.sh` (the
  0.5 s /proc sampler and the `req-NAME` handshake, now with per-mapping Rss and Swap), `memidle-720.script` became
  `scroll.script` (the same checkpoints, plus a wait for each sample and the end-of-list check), `make_covers.py` made
  the fixture's covers (a copy in my scratch, as the spec says, until the bench part's `build_fixture.py --covers`).
- **The phase 4 harness**: `tests/bench/run-hidden.sh` and `isolate.sh` unchanged; `--marker` waits for the probe's
  `probe-done`.
- **glibc `malloc_trim`** through the `libc` crate 0.2.191 (`src/unix/linux_like/linux/gnu/mod.rs:1171`), already a
  dependency of lco-ui. malloc_trim(3): "Since glibc 2.8 this function frees memory in all arenas and in all chunks
  with whole free pages." The statm read follows `crates/lco-ui/src/selfwatch.rs:153-156`.
- **heaptrack 1.5.0** (installed, LGPL-2.1-or-later, run from outside, nothing linked); `--record-only`, because the
  script would otherwise open `heaptrack_gui` at the end. **jemalloc** (`/usr/lib/libjemalloc.so.2`, BSD-2-Clause)
  only through `LD_PRELOAD` in one A/B run.
- **A byte-bounded LRU**: `clru` 0.6.3 (MIT, `CLruCache` with a `WeightScale`) is already in the tree through
  `i-slint-core`, and its weighted capacity is the same idea. Not used: lco-ui would need a new direct dependency
  (spec 2: no new dependency, and `Cargo.toml` is the views part's file); the 50 lines in `images.rs` follow its
  design (an entry over the whole capacity is refused).
- **Slint's Skia renderer** shares a pixel buffer instead of copying it (`i-slint-renderer-skia` 1.19.0
  `cached_image.rs:24-29`, `shared_pixel_data`), so a decoded cover is held once however many holders it has (hub,
  loader cache, rows, the renderer's per-item `image_cache`, `itemrenderer.rs:420`).

## How memory was counted

This PC swaps idle anonymous pages to zram even with gigabytes free (other builds ran meanwhile; in one run the
console's RSS fell from 784 MB to 237 MB within the 60 s idle while 484 MB sat in swap). So resident memory alone
misleads. The main number below is the console's **anonymous memory, resident or swapped** (`RssAnon + VmSwap`,
"anon"); RSS is given where nothing was in swap. File pages (the binary, libraries, fonts) are 190 to 230 MB of RSS
without memory pressure and fall when the kernel drops them; they come back when used.

## Before: base at a601d75

Anonymous memory (MB) at each checkpoint, one row per hidden run, on the binary built from a601d75:

| Run | settled | library | scrolled | idle60 | RSS at scrolled |
|---|---|---|---|---|---|
| before-1 | 285 | 404 | 545 | 545 | 423, 264 in swap |
| before-2 | 285 | 404 | 549 | 547 | 784, none in swap |
| `MALLOC_ARENA_MAX=2` | 296 | 410 | 497 | 496 | 662 |
| `LD_PRELOAD=/usr/lib/libjemalloc.so.2` | 272 | 399 | 503 | 498 | 443, 200 in swap |
| `GLIBC_TUNABLES=glibc.malloc.mmap_threshold=131072` (my extra: big blocks always mapped on their own) | 261 | 391 | 513 | 513 | 786 |
| no covers (two runs) | 269, 244 | 390, 365 | 401, 375 | 401, 375 | 557; 316, 225 in swap |
| software renderer (`SLINT_BACKEND=winit-skia-software`) | 266 | 393 | 532 | 532 | 438, 144 in swap |

The peak RSS of before-2 was 823 MB (the speed check's 789 MB was after 720 of the 747 rows). Base shows 6 columns
at 2560x1440, so the full scroll is 746 Down presses; the speed check's `memidle-720` stopped 27 rows short.

heaptrack, one run of the same script (`--heaptrack`, line-table build; the run is slower and its RSS is not
compared): peak heap 452 MB. By the frame nearest the allocation, of the 431 MiB in recorded stacks at the peak:

| Cause | MiB at the peak |
|---|---|
| decoded covers (`images::decode` → `to_pixels` → `SharedPixelBuffer::clone_from_slice`) | 146.8 |
| theme instances: the Slint interpreter's repeater instances and their bindings | 138.5 |
| rows and models (`api/`, the hub) | 47.2 |
| generated placeholder tiles (`api/media.rs` `variant_pixels`: 192 variants x 160x240x4) | 28.1 |
| theme compile (Slint compiler) | 14.5 |
| wgpu, Vulkan, EGL | 12.0 |
| library and state data | 11.1 |
| heroes, posters and the rest of `images.rs` | 8.9 |
| Skia and the item renderer's caches | 8.2 |
| fonts, other | 16.0 |

## The breakdown, MB per cause

From Home at rest (settled) to after a full scroll, before this change (anon MB; the averages of before-1 and
before-2):

| Cause | MB | Evidence | Who acts on it |
|---|---|---|---|
| Home at rest: Slint, the theme interpreter, Skia, wgpu, the library | 285 | settled | nobody in this phase |
| Opening the Library: an item per game (base's `GameGrid` builds a `Rectangle` and a `TouchArea` for each of the 4482 games), the rows of 4482 games, the 192 generated tiles (28 MiB) | +119 | library minus settled, 106 to 107 of it in the UI thread's `[heap]`; without covers +121, all `[heap]`; heaptrack: interpreter instances, rows, tiles | grids (the slot window), views (lazy rows) |
| Scrolling, without covers | +10 | the two no-covers runs, library to scrolled (+11, +10) | none needed |
| Decoded covers and heroes kept | +146 | the image threads' arenas (the anonymous mappings other than `[heap]`) grow by 146 MB from settled to scrolled with covers, by 0 and 1 MB in the two runs without (the class itself differs by up to 25 MB between runs of one binary, so within-run growth is the measure); heaptrack: 146.8 MiB from `images::decode`, 8.9 MiB of heroes. The hub keeps up to `COVER_CAP` = 400 covers (400 x 264x352x4 = 141.8 MiB, `hub.rs:150`); the loader's 200 entries are the same buffers | views (the art store's 96 MiB budget); this part: the loader's own share |
| Of the above, memory freed but kept by glibc's arenas | 36 to 65 | `MALLOC_ARENA_MAX=2` -50, jemalloc -44, the pinned mmap threshold -36, this part's heap trim -65 (below) | this part |
| The GPU path, beyond the software renderer | +15 anon; `/dev/nvidiactl` 22 MB at settled, 46 after the scroll; the driver's libraries 80 to 100 MB of file pages (`libnvidia-gpucomp` alone 52 to 72 MB) | the software renderer run: 532 anon at scrolled, no GPU mapping, 343 MB RSS at settled against 473 to 521 | outside the console's code: open item |
| Files: the binary (41 MB), libraries, fonts, Mesa's `libLLVM` (25 MB, loaded by the EGL probing next to the NVIDIA driver) | 190 to 230 RSS | the file columns of the reports | outside: open item |

Idle for 60 s after the scroll frees nothing (idle60 equals scrolled in every run).

## After: this change

| Run | settled | library | scrolled | idle60 | RSS at scrolled |
|---|---|---|---|---|---|
| after-1 | 269 | 351 | 482 | 482 | 760, none in swap |
| after-2 | 267 | 351 | 481 | 481 | 759, none in swap |
| after, `MALLOC_ARENA_MAX=2` | 251 | 345 | 474 | 474 | 380, 228 in swap |
| after, no covers (two runs) | 251, 246 | 372, 366 | 381, 377 | 381, 377 | |

The runs went one after the other, except after-1: it started while the heaptrack run of the before binary was in
its last 3.5 minutes (two hidden sessions at once). after-2 ran alone and agrees with it within 2 MB at every
checkpoint.

- **-53 MB with the Library open and -65 MB after the full scroll** (404 to 351, 547 to 481.5; two runs each, each
  pair within 4 MB). The image threads' arenas grow by 92 MB from settled to scrolled instead of 146 (195 against
  251 MB at scrolled); the `[heap]` ends at 273 against 282. Peak RSS of the run 823 to 760 MB. Settled moves only
  within the runs' spread: no trim happens before it, and the no-covers runs of one binary differ by up to 25 MB
  there.
- **The trims**: 14 and 15 per run, 173 and 179 MB handed back in all. The first, when the Library opens, takes RSS
  from 547 to 472 MB in 1.7 to 1.9 ms; the others give back 4 to 17 MB in 0.2 to 0.7 ms. They run on a loader
  thread, but `malloc_trim` holds each arena's lock while it works, so a UI-thread allocation can wait up to that
  long (open item 3).
- **`MALLOC_ARENA_MAX=2` on top gives 8 MB more** (474 against 481.5), so I do not propose it: fewer arenas also
  means more lock contention between the 44 threads.
- Without covers the loader gets no job, so nothing is trimmed: the no-covers runs before and after are the same
  within their spread (401 and 375 against 381 and 377).
- The loader's byte budget saves nothing by itself in this fixture while the hub holds 400 covers (the loader's
  entries are the same buffers). It bounds the loader where it matters: 200 entries of 600x900 covers (Steam's
  `library_600x900`) were up to 412 MiB; now 32 MiB, 15 of them.

What still stands between this and the aim (after a full scroll at most settled + 150 MB): after this change the
console holds 214 MB more after the scroll than at Home (anon): +83 MB for opening the Library and +131 MB from the
scroll, nearly all of it covers. The windowed grids and lazy rows take the first; the art store's byte budget
(96 MiB beyond the keep set) the second. The integrator measures the merged tree with the same command (spec 8.4 (4)).

## Exact text for other parts' files

None. Every cause these numbers found outside `images.rs` is already another part's task (grids: an item per game;
views: lazy rows and the art store's byte budget) or outside the console's code (the GPU driver, Mesa's EGL probing).
Two findings for views, without exact text because each changes behaviour that needs its own tests:

- **A hero for every game the focus passes.** Each Down press selects a game and `rebuild_selected` asks the loader
  for its hero: 760 hero jobs in one scroll (shrink, saturate, upscale, blur on a worker; 196 KB each), of which the
  hub keeps 6. Asking only when the focus has rested (about 150 ms) would save that worker time and churn. Memory
  held is not affected.
- **The generated tiles** cost a fixed 28.1 MiB (192 variants of 160x240, `api/media.rs`). Smaller variants scaled up
  would save most of it but change the pictures of art-less games (goldens), so not in this phase.

## Tests, and how each failed first

`nice -n 15 cargo test -j 3 -p lco-ui images::`: 10 passed (the 7 old ones and these 3; the old
`lru_evicts_oldest_and_cache_hits` now gives its LRU a budget of two 1x1 pictures).

| Test | What it checks | Broken on purpose (then reverted) | Failure |
|---|---|---|---|
| `ui_loader_cache_bytes` | bytes per entry (a 600x900 cover costs 2,160,000, a 264x352 one 371,712); 200 covers leave the newest 90 and at most 32 MiB; 40 covers of 600x900 leave 15; LRU order with reads and with a two-cover picture; a picture over the budget is refused; the `Loader` itself ends at 90 entries after 150 covers | every entry counts 1 and the cap is 200 entries (the old cache) | `left: 1, right: 2160000` |
| | | the loader built with twice the budget | `left: 150, right: 90` |
| | | a read does not make the entry the newest (FIFO) | the LRU-order assertion |
| `ui_heap_trim_policy` | with fakes for the trim and the RSS, 3 workers and a test thread marked as the UI thread: the first drained queue only takes the starting point; 15 MiB of growth does not trim, 16 does; no trim while a job is left (released one by one); after a trim the next one counts from the RSS after it; a process that grows at every read still trims once for a drained queue of 30 jobs; the trim never runs on the UI thread | the check after every job | `trimmed with 4 jobs left` |
| | | no growth threshold | `15 MiB of growth is not enough` |
| | | the policy called from `request` (the UI thread) | the debug assertion `the heap is trimmed on a loader thread` |
| | | the last three jobs of a queue check | `trimmed with 2 jobs left` |
| | | two checks per drained queue | `one trim per drained queue`, 4 against 3 |
| | | the trim hook called from `request` | the trim count of the first drained queue, 4 against 0 |
| `heap_trim_hands_free_pages_back` | the real hooks: `rss_bytes` is the resident size (within 256 MiB of VmRSS, below VmSize); in a thread of its own, 512 blocks of 64 KiB with every other one freed, `trim()` hands back at least 8 MiB of that arena's mapping (about 16 MiB in practice) | `trim()` without the `malloc_trim` call | `the trim handed back 0 KiB of 32812 KiB` |

The mem-probe scripts are tools, not gate tests: their proof is the runs above, each with `RESULT complete`, and the
end-of-list check failed as it should on a short scroll (30 and 720 presses: `FAIL expect selection-same`).

Suite on the final code (each with `nice -n 15`, `-j 3`):

| Command | Result |
|---|---|
| `cargo test -p lco-ui images::` | 10 passed; six more runs in a row, 10 passed each |
| `cargo clippy -p lco-ui -- -D warnings` | clean |
| `cargo clippy -p lco-ui --all-targets -- -D warnings` | clean |
| `cargo test -p lco-ui --bin lutris-console` (every in-process test of the crate) | 956 passed, 3 ignored (ignored before this part too) |
| `rustfmt --edition 2024 --check crates/lco-ui/src/images.rs` | clean |
| `python3 scripts/check-docs.py` | ok |
| `tests/bench/mem-probe.sh --fixture <5000 games with covers>` before (a601d75) and after | `RESULT complete` twice each; numbers above |
| `report.py` rerun on a copy of the heaptrack run | the same causes file, byte for byte |

## Defaults chosen

- D-7 as the spec gives it: 32 MiB in the loader, a trim after 16 MiB of growth, glibc builds only, decoded covers
  at most 600x900.
- The first drained queue takes the trim's starting point instead of reading RSS when the loader is made (that is
  on the UI thread, which reads no file, even in /proc). The startup growth before it is not trimmed until RSS grows
  16 MiB more (the first trim came when the Library opened).
- The trim compares with the RSS read right after the last trim, as the spec says. Under swap pressure RSS can fall
  without anything being freed; then the next trim waits until RSS is 16 MiB above that last reading.
- A picture bigger than the whole budget is not cached (it cannot happen at 600x900: 2.1 MB).
- mem-probe's scroll: 760 Down presses at 150 ms (the frame bench's `key-gap` word comes with the bench merge); the
  end-of-list check makes a shorter list or a theme with fewer columns fail loudly instead of measuring less.
- The main number is anonymous memory resident or swapped, for the reason above; RSS is reported too.
- No exact text for other files (above).

## Self-check

- Delivered in full: (1) measured before changing anything, with every A/B run of the spec plus the mmap threshold,
  and one heaptrack run; (2) `images.rs` as specified; (3) no cause needed text for another part's file; (4) is the
  integrator's.
- No write to real Lutris or console data: every run used a copy of my scratch fixture inside the hidden harness; the
  app binary ran outside it only with `--version` (with `WAYLAND_DISPLAY` and `DISPLAY` unset).
- No file, database or network work on the UI thread: the new statm read and the trim run only on a loader thread
  after its job (the policy has a debug assertion; `ui_heap_trim_policy` runs with the test thread marked as the UI
  thread); `Loader::new` reads nothing.
- No panic on bad input: a missing or broken cover still gives `None` (the old tests), an unreadable statm means no
  trim, a poisoned lock is taken over, a picture over the budget is skipped, an empty queue never underflows the
  counter (it is only decremented after a send that worked).
- No made-up value: the probe report prints `-` or `not sampled` for what it did not see. No key anywhere.
- Every shipped theme still draws every screen: no theme, screen or API change; conformance not re-run for that
  reason.
- Focus and B: no UI change; the 14 complete hidden runs each passed `expect screen library` and the end-of-list
  check.
- Every new test failed with its code broken (the table above). Frame bench: not run (no screen, theme or model path
  changed, and it does not exist on this branch yet).

## Open items

1. **The GPU driver's memory** (`/dev/nvidiactl` 22 MB at Home, 46 MB after a scroll; the NVIDIA libraries 80 to
   100 MB of file pages) and **Mesa's `libLLVM` and `libgallium`** (about 28 MB of file pages, loaded when the EGL
   vendor probing opens Mesa beside the NVIDIA driver): outside the console's code; not changed, numbers above.
2. **Cover memory with the hub's 400-cover cap**: 146 MB after a full scroll until the views part's art store lands.
3. **Trim pauses**: a trim holds each arena's lock for up to 1.9 ms (the first one; later ones 0.2 to 0.7 ms), so a
   UI-thread allocation in that moment waits. At most once per drained queue and 16 MiB of growth (about 15 per full
   scroll). If the frame bench shows a missed frame at a trim, the next step is trimming only after the focus rests.
4. **Not verified**: musl or other non-glibc builds (the trim is a no-op there by design); the after numbers on the
   merged tree (the integrator's run).

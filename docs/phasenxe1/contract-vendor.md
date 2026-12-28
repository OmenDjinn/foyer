# Phase nxe1, contract step vendor: patched Slint and the figure crates

_2026-11-29, label pnxe1-contract-vendor, on branch `phasenxe1` from 839f1b2. Spec: `docs/phasenxe1-spec.md` 8.0
(vendor), 0 item 5, 2, 5, 7 (D-1, D-11). Plan: 2.1, 4.7, 6.0 (points 1 and 2), 9.2 of the memo; `slint-3d.md` 5, 11, 13;
`critic-build/clockfix`; `nxe-early/lco-avatar`. Lean process: no review, the Self-check below. Logs and pictures:
`~/Dev/sandbox/lco-phases/pnxe1-contract-vendor/` (called S here)._

## What was built

- **`vendor/slint/`**: i-slint-core, i-slint-compiler and i-slint-renderer-skia 1.19.0 as crates.io has them, without
  `tests`, `benches`, `Cargo.lock`, `Cargo.toml.orig` and `.cargo_vcs_info.json` (523 files, 7.5 MB), with one patch on
  top. **`vendor/slint.patch`** (17 files, +979 -79 lines) is the patch of slint-3d (14 files, nine properties for
  perspective, masks and reflections) and the clock lines of the memo's 2.1 (three files); its head says what it does,
  when it was made and under which licence. **`vendor/slint.sha256`** names the three released `.crate` files with the
  checksums of crates.io (the ones `Cargo.lock` had) and the sum of every released file.
- **`scripts/vendor-slint.sh`**: `take [VERSION]` makes the folder and the list again from cargo's cache and puts the
  patch on (a hunk that does not fit stays as a `.rej` file beside its file, with a message that says what to do), `diff`
  writes the patch again after a change by hand, `check` compares without cargo and without a network. All three were run,
  the case of a patch that does not fit too; `take` gives byte for byte the folder that is committed.
- **`vendor/{gltf,gltf-json,gltf-derive,glam,byteorder,inflections}`** with `vendor/figure-crates.sha256` and
  **`scripts/vendor-figure.py`** (from the head start): 291 files, 6.2 MB. They were made again here from the shallow
  clones in `third-party/ref` and are byte for byte those of `nxe-early/lco-avatar` (looked at again at 22:20).
- **The build**: `exclude = ["vendor"]`, `[patch.crates-io]` for the three crates of Slint, byteorder and inflections; the
  workspace lines of `nxe-early/lco-avatar/Cargo.toml` (gltf, glam, wgpu, bytemuck, naga); `unstable-fontique-012` on
  slint; `renderer-skia` on i-slint-backend-testing; `softbuffer` and `wayland` on i-slint-renderer-skia. `Cargo.lock`
  loses the six lines (source and checksum) of the three crates and gains the six figure crates, nothing else; nothing was
  downloaded.
- **`headless.rs`**: `try_init_skia()` and `init_skia()`: the headless platform with pictures (Skia's rasterizer, the
  machine's fonts, the mock clock, no window, no graphics card). `try_init()` and `init()` mean what they meant.
- **`crates/lco-themes/tests/nxe1_vendor.rs`**: the four ids of the spec and five more tests (table below).
- **Licence pages**: `docs/third-party.md` (Slint used under the GPL-3.0-only and changed, the two pictures that must not
  change, the Android code in one file, the six figure crates with their copyright lines), `docs/third-party-crates.md`
  with the table "In `vendor/`" made by `scripts/third-party-crates.py`, `vendor/README.md` (what lies there, licences,
  how to change the patch, take a new release, give it up), `vendor/rustfmt.toml` (no tool formats the folder), two lines
  in `README.md`.
- **Scanners**: `check-docs.py` reads neither the documents (but `vendor/README.md`) nor the code of vendor/, looks at
  `vendor/` paths in the main documents, and its check `crates` compares the new table with the folder and `Cargo.lock`
  and wants a licence file and a word in third-party.md for every crate (18 new cases in `test-check-docs.py`).
  `check-secrets.py` scans vendor/ as everything else (nothing found); the lint scripts do not look into it and needed no
  change (`make lint` is green).
- **A picture for the user** in `lco-phases/nxe-show` (`05-pnxe1-contract-vendor-depth.png`): a test scene with made-up
  covers, drawn by the headless platform of this step.

## What the next steps and the parts must know

1. **Nothing is needed to build with the patch.** In a new worktree the three crates compile once like a crate of
   crates.io (27 s with what depends on them, at `-j 3`). `SKIA_BINARIES_URL` is needed for a first build as before.
2. **Any theme can use the nine properties now**, whatever its `api` says; the rules that refuse them (`space-api` and the
   others of slint-3d 10) are still to come. Slint's own names are `transform-rotation-x/-y`, `transform-translate-z`,
   `transform-perspective`, `transform-perspective-origin`, `opacity-mask`, `reflection-height/-offset/-opacity`; their
   meaning is slint-3d 9, unchanged.
3. **Headless pictures:** `lco_themes::headless::init_skia()` first on the thread, then everything as before (`Shown`,
   `advance`, `take_logs`, the mock rig), then `component.window().take_snapshot()`. A thread keeps the kind it got first:
   asking for Skia after `init()` is an error, the other way round is fine. A test program that has both kinds runs each in
   a thread of its own (with one test thread all tests share the main thread). `try_init()` users (MockRig, conformance)
   are content with the Skia kind: `MockRig::open` of base and silver-blades was drawn that way (1280x720, debug build:
   opened in 0.9 to 1.0 s, 25 to 55 ms a picture; looked at, no log line). In the plain kind Slint's renderer knows no
   perspective: a click into a turned element is mapped by a parallelogram there; with `init_skia` it arrives where it is
   drawn.
4. **The clock:** `animation-tick()` and `animate` have fractions on the real clock. A clock that is stepped in whole
   milliseconds (every mock rig, golden and film) moves things bit by bit as before
   (`vendor_clock_whole_steps_as_before`, which passes with the released Slint too). What keeps whole milliseconds:
   *animated* `int` and `duration` properties (rounded by the interpreter in every frame, as before), Slint's springs
   (`easing: spring`), and the mock clock itself (`mock_elapsed_time` takes whole milliseconds).
5. **core, for `lco-avatar`:** add the member `"crates/lco-avatar"` and
   ```toml
   [profile.dev.package.lco-avatar]
   opt-level = 2
   ```
   The other workspace lines of the head start are in. Tried in a copy with the crate as it was at 21:50:
   `cargo tree --offline` resolves, `Cargo.lock` gains the block of `lco-avatar` and nothing else. Do not take its
   `[profile.dev.package."*"] opt-level = 2`: it builds every dependency anew, unlike all debug runs so far (there is a
   `"*"` table, with `incremental = false`; a table with a name wins over it). Do not take `scripts/avatar/vendor-figure.py`:
   it is `scripts/vendor-figure.py` here. The crate's `image` line (jpeg, png) is the workspace's one (with webp). Run
   `scripts/third-party-crates.py` after: the figure crates become "in the program".
6. **A change in vendor/** goes through `scripts/vendor-slint.sh diff` (then `check`), or the test is red. Say in the head
   of the patch what is new. `cargo fmt` and clippy do not touch the folder.
7. **Cost of a debug build:** what lies in vendor/ is built without incremental data (`[profile.dev.package."*"]`): with it
   the three crates took 0.95 GB in every target folder, twice the size of their libraries, and 256 units instead of 16.

## Where it differs from the plan, and why

- **The Cargo.toml of the three crates are the released ones.** slint-3d's `vendor.sh` takes the tests' and benches'
  entries out; cargo needs no file of a test it does not run, and an unchanged file can be compared with the release.
- **One line more than the clock lines of the memo:** `properties/ffi.rs` (the C interface of `animation-tick()`) cast to
  whole milliseconds, or the crate does not build with its feature `ffi`. The project does not use that feature.
- **`lco-themes` has gltf and glam as dev-dependencies.** The figure crates are used by `lco-avatar`, which comes with
  contract step core; until then nothing would build them, cargo would call the two patch lines unused and
  "build offline from vendor/" would be an empty sentence. `vendor_figure_crates_read_a_glb` uses them.
- **`[profile.dev.package."*"] incremental = false`** was not in the plan (point 7 above).
- **gltf, gltf-json, gltf-derive are newer than the release 1.4.1:** the clone (and the head start) has the repository's
  state of 11 May 2026, which still calls itself 1.4.1 (the release is of 2024). Said in `vendor/README.md`.
- **"Changed" in the new table:** three of the six figure crates have a cut `Cargo.toml` (gltf, glam, byteorder), three are
  unchanged; the list's head says which.
- **`dialog` and `sheet` of the API goldens** differ from the repository's files in both builds, as the memo says, and by
  the same pixels (dialog: 761 and 845 px by at most 2 levels, inside the comparer's tolerance; sheet: 404 and 3801 px
  inside its ignore box). The other 22 API pictures have the bytes of the repository's, before and after.
- **api-changes.md:** no line. No name, type or meaning of the theme API differs from `nxe-fix/api-1.5`.

## Numbers

`make JOBS=6 check` under `capped.sh 20`: green on 37bea52 (exit 0, 2,507 tests in 85 test programs, 21 minutes,
S/logs/check2.log); the only commit after it changes this page. An export of that commit in an empty folder resolves with
`--offline --locked`, and both scripts' checks, `third-party-crates.py --check` and `check-docs.py` pass there.

Pictures, unpatched build (839f1b2) against the patched one, same machine and fonts, compared byte for byte
(S/same.py, logs `golden-before.log`, `golden-after.log`, `golden-api-before.log`, `golden-api-after.log`):

| What | Pictures | Other bytes |
|---|---|---|
| `tests/golden/run.sh`, scenarios (base, demo data) | 53 | 0 |
| `tests/golden/run.sh`, states (43 base, 26 of the four looks, 72 of the four probes, 1 hostile) | 142 | 0 |
| `tests/golden/api.sh`, 13 scenes at two sizes | 26 | 0 |

All four runs passed against the repository's goldens too. No golden was re-blessed. After the patch
also green: `tests/golden/real.sh` (the goldens of the real app), `make theme-check` (check and conformance of base and the
four looks), `make lint` (18 scripts, 43 PASS lines), `make e2e-library`, `e2e-focus`, `e2e-themes`,
`e2e-phase4` (34 scripts) and `e2e-phase6a` (logs `golden-real.log`, `theme-check.log`, `lint1.log`, `e2e.log`, `e2e2.log`).

Frame bench of base, one run each (`tests/bench/frame-bench.sh`, release with `e2e`, hidden, 2560x1440 at 60 Hz, 5000
games; other agents' work kept the load at 3.2 to 3.9 in the first run and 2.7 to 3.8 in the second, so the difference is
noise, not a gain):

| Case | Before (839f1b2) | After | Limit |
|---|---|---|---|
| home_rest | 0.990 ms/frame | 0.891 | 1.36 |
| library_rest | 2.739 ms/frame | 2.475 | 3.72 |
| focus_moves | 4.460 ms/frame | 4.132 | 6.12 |
| scroll | 6.075 ms/frame | 5.806 | 8.55 |
| tab_switch | 7.268 ms/frame | 7.667 | 11.03 |
| tab_switch_fps | 59.0 | 58.0 | at least 54 |
| first_frame | 599 ms | 609 | 959 |
| rss_settled | 511 MB | 506 | 595 |
| rss_library | 573 MB | 570 | 658 |
| rss_after_scroll | 633 MB | 618 | 717 |
| idle_cpu_home | 0.033 % | 0.033 | 0.2 |
| idle_cpu_library | 0.100 % | 0.067 | 0.2 |

Sizes: vendor/ 13.8 MB (2.4 MB compressed); the release binary with `e2e` 64.45 to 64.47 MB. Building the three crates
and what depends on them: 27 s (debug, `-j 3`), 2 min 9 s (release with thin LTO, `-j 3`). No compiler warning from
vendor/ (a path crate's warnings would be shown).

## Tests

All in `crates/lco-themes/tests/nxe1_vendor.rs`, 0.7 s together, no network, nothing from `~/.cargo`; the Slint tests ran
30 times with all threads and 15 times with one, all green.

| Test | Checks | Seen failing with (log in S/logs/demos) |
|---|---|---|
| `vendor_is_patch_of_release` | every file of vendor/slint, with the patch taken out in a temporary folder, against the list; nine broken copies must fail | one line of `i-slint-core/timers.rs` changed ("changed: i-slint-core/timers.rs"); a file more; a file less; every mutation below |
| `vendor_patch_draws_card` | a card turned by 30 degrees, masked, mirrored, against a plain ray model: every pixel (4 levels), the edges (0.15 px; measured: 0.09), 25 clicks (0.05 px) and three that must miss; five wrong models must fail | Slint from crates.io (does not compile); no reflection (wrong pixels); no mask; the sign of the perspective; clicks mapped flat |
| `vendor_clock_has_fractions` | 50 readings of `animation-tick()` and of an `animate` on the real clock | Slint from crates.io; `animation_tick` in whole ms; progress in whole ms |
| `vendor_clock_whole_steps_as_before` | 1,900 steps of the mock clock, bit by bit `t / d` in f32 | progress computed another way (3 of 7 ms: 0.42857146 for 0.42857143); passes with Slint from crates.io, as it must |
| `vendor_figure_crates_sums` | the six crates against the list, each licence file | a byte of `glam/src/lib.rs`; `gltf-json/LICENSE-MIT` gone |
| `vendor_figure_crates_read_a_glb` | a GLB made in the test, read by gltf, placed by glam; a cut one is an error | without the two lines of `[patch.crates-io]` for byteorder and inflections nothing resolves offline (9-figure-lines-out.txt) |
| `vendor_headless_draws_or_not` | the two kinds of the headless platform and a foreign one | Skia not asked for; any kind accepted |
| `vendor_slint_script` | `vendor-slint.sh` on a small made-up release: take, check, a change by hand, diff, take again; another `.crate` file and a patch that does not fit are refused | eight changes of the script (S/logs/demos/scripts.txt) |
| `vendor_figure_script` | `vendor-figure.py` on made-up clones: what it takes and cuts, another commit, `--check` | seven changes of the script |

`scripts/test-check-docs.py`: 18 new cases (48 in all), each of them a changed tree that must fail or pass; 14 changes of
the new code in `check-docs.py` were each caught (S/logs/demos/check-docs.txt).

## Self-check

- **The spec's part delivered in full:** every item of 8.0 (vendor) and 0 item 5 above.
- **No write to real Lutris or console data:** the app ran only through `run-hidden.sh` on fixtures (goldens, frame
  bench); the tests touch only temporary folders and vendor/ (reading).
- **No file, database or network work on the UI thread; no panic on bad input:** no code that runs in the app was added
  but the two crates' patch; the headless change is test and tool code and returns errors.
- **No made-up value, no key:** every number is in a log in S; check-secrets passes over vendor/ too.
- **Every shipped theme draws as before:** 142 state pictures of every theme, byte for byte.
- **Focus, B:** untouched. **Frame cost:** table above.
- **Tests fail when the code is broken:** ten builds (nine mutated, one with Slint from crates.io), five changed files in
  vendor/, 15 changes of the scripts and 14 of `check-docs.py`, table above.

## Defaults chosen

- **D-1 and D-11** as the spec has them (patched Slint in the repository, GPL-3.0-only); the question is Q-90.
- A patch that does not fit a new release is no reason to download or to guess: the script stops and leaves `.rej` files.

## Not verified

- Slint's own unit tests with the patch (as slint-3d says: not run; the tests of its release are left out here).
- Features of Slint the project does not use: `ffi`, the Qt and linuxkms backends, FemtoVG beyond "it compiles".
- Any graphics card but this one, any architecture but x86_64 Linux. The edges' 0.15 px are of this machine's rasterizer.
- That the moves are steadier on the 240 Hz screen: T-45 of `docs/final-round.md`.
- glTF's and glam's own tests (left out); what they do with bad files is `lco-avatar`'s hostile tests.

## Searched and reused

Reused: the patch and scripts of `nxe-prep/slint-3d` and `critic-build/clockfix`, the crates and the script of
`nxe-early/lco-avatar` (made again and compared), i-slint-backend-testing's own Skia mode (instead of a platform of ours),
`patch` and `sha256sum`. Searched for a tool that keeps a patched copy of a crate: `patch-crate` and `cargo-patch` put a
patch file on before the build (a program to install and run before the first build, and nothing looks whether a copy
still is the release plus the patch), `cargo vendor` and `cargo-vendor-filterer` copy every crate of the lock file and know
no patch, a git dependency needs its host in every build. So the script is ours, 125 lines.

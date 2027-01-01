# The NXE picture net

A fixed walk through the NXE console, and its pictures. This is how you see whether a change moved any pixel
NXE draws. It was built as stage 0 of the one-host plan (`research/one-host-routes.md`). Every later stage must
leave these pictures as they are, or change them on purpose.

```bash
tests/nxe-net/run.sh
```

It needs a release build in `target/bench/release` (`lutris-console` with `lco-theme` beside it):

```bash
cargo build --release --target-dir target/bench -p lco-ui -p lco-themes --bins
```

One run takes about 90 s and touches nothing of the real desktop. The console runs in a hidden nested KWin
(`tests/bench/run-hidden.sh`) on a made-up library, with no network and no Lutris data of yours.

## What it does

1. Builds a made-up library of 40 games with covers (`tests/fixture/build_fixture.py --mode synthetic`, fixed
   epoch) at `/tmp/lco-nxe-net/run1`. It puts a made-up wide picture, wide cover and logo for game 900003
   ("Blue Harbor") in the fixture's cache, where the NXE host looks for them (`seed_art.py`, from `art/`).
   A hidden run has no SteamGrid mod to fetch them. Only n20 and later show that game.
2. Starts the console with NXE (`ui.toml`) and the still-picture settings (`settings.toml`):
   - motion 0 (reduced motion), no moving floor, no avatar, no attract mode;
   - no sounds, no music, no intro sound;
   - the made-up profile name "Player One";
   - the line under the name fixed to the game count.
3. Stops the clock that NXE reads (`LCO_FROZEN_NOW=1795210000`, `TZ=UTC`) at the fixture's epoch. The guide clock
   reads 9:26 PM in every run, and "last played" times stay the same. Only part of the console's time stops (see
   "Why some things are pinned").
4. Walks the steps in `steps` (the `NXE_STEPS` harness of `crates/lco-nxe/src/lib.rs`) and takes 178 pictures (the list is the `shot` lines of `steps`; n88-guide-share is the guide's Share tab over a running game with a recorder, made by the test-only step `share-game`, n88b to n88g are its dropdown (n88b2: its end, with the greyed row of 15 minutes), its strip and the grown preview over the four captures of `seed_captures.py`, n88i-guide-overlays is the player's tab over that game with MangoHud shown and PresentMon hidden (the test-only step `overlays`), n88j-guide-overlay-hidden the same after A on MangoHud, n89-captures is Settings -> Captures, and n55b and n55c are Controller settings opened from the guide over the open layout editor, and the editor after B). Pictures n62-n67 are six of them: the six (n62-n67) need recorded PresentMon sessions: `make_sessions.py` writes
   them into the walk's own folder at every run (no binary is kept), and the step `sessions DIR` (DIR relative to
   that folder) copies them into the capture folder and the index just before the page is opened.
   A step that did not happen fails the run with exit 4: the harness only logs a bad key, a failed `set` or
   `call` or a picture it could not save, so `run.sh` reads that log, counts the pictures against the `shot`
   lines, and refuses a line that is not "MS WHAT" before it starts.
5. Compares each picture with `golden/<name>.png` (`tests/golden/compare.py`). The tolerance is compare.py's
   default: a channel difference of 3, at most 200 pixels, and no 24×24 cell with 40 changed pixels.
   `GOLDEN_MAX_PX` from the shell is ignored.

Before the walk it prints the binary it runs (path, date, the start of its SHA-256) and warns when a file in
`crates/`, `vendor/` or `Cargo.lock` is newer than it. It also checks the font environment first (exit 3).
After the walk it prints what changed since the goldens were made (see `golden/source.txt` below).

| Picture | Screen |
| --- | --- |
| n01-home | Home, after start-up |
| n02-guide | the guide |
| n03-games … n06-welcome | the Games, Media (n03a), Tools (n05), Collections (n04) and Welcome channels, in the order the walk meets them |
| n07-home-profile-card, n08-profile-blade | the profile card on Home, and its blade |
| n09-game-overview, n10-game-about | a game page (game 900002), the Overview and About tabs |
| n11 … n14 | Settings: Profile, Dashboard, Sound, Controllers |
| n15-hidden … n18-theme-picker | Hidden games, Search, the game library, the backdrop picker |
| n19-end | Home again, at the end of the first 20 |
| n20-hub-art, n21-hub-about | game 900003's page (Hub layout) with its wide picture, wide cover and logo |
| n22-details | its Details page, its wide picture behind the panel |
| n23-logo-editor … n28-logo-saved | the logo editor: opened, moved, cancelled, opened again, moved, saved (the toast) |
| n29 … n31 | the backdrop picker on its first, second and fourth sky (the live preview behind it) |
| n32-form-game-page, n33-layout-choices | Settings → Game page, and its Layout choices |
| n34 … n37 | game 900003 in the Slates (Overview and About), Dashboard and Cinema layouts |
| n38-cinema-no-art | Cinema for game 900002, which has no art |
| n39-hub-again, n40-end | back on the Hub layout, then the Game page form at the end |
| n44h … n44k | the batteries of two made-up controllers (steps `pad`, `batteries`): the guide's header and Controller order, the first at 95 %, the second charging; then the notices of the controllers (steps `pad-said`, `pad-low`) |
| n62-pm-games … n67-pm-game3 | PresentMon with six recorded sessions in three games (Blue Harbor 3, Alpha Strike 2, Mystery Quest 1): the list of games; Blue Harbor opened; its second session; two sessions compared; B back to the games with the comparison kept; X clears it and the third game shows its own session |
| n103-launch-global … n103e | Settings → Launch options: its pages, Wine, the list of versions, another one chosen, and the same page read again from the file |
| n103f-launch-game … n103j | the launch options of a game; a list that Lutris lets one type into ends with "Other...", and what was typed there is on its row |
| n102-settings-updates, n102b-update-question | Settings -> Updates -> Foyer with a version that can be had (the step `updates offer`), and the question about it at Home (`updates ask`) |
| n102c-brave-question | the question on a PC that still has the regular Brave and whose user has a profile in it (`brave own`) |
| n106-updates-parts … n106c | Settings -> Updates with the parts that are updated on their own; the page of the recorder with a newer version, and damaged (the test-only step `parts`) |
| n107-extensions-official … n107e | the extensions with an official one that is not installed, the row for the community's when there is none, the page of the official one, its download, the question before it is removed |
| n104-settings-hidden, n105-power-menu | Settings -> Hidden games; the Power menu with its signs and Quit at the end (Theme API 1.54) |

The launch options (n103…) go the whole way: the console asks its real helper (`helper/lco_lutris_helper.py`), which reads
and writes the made-up library's yml files with the installed Lutris. `pinned-helper.py` only fixes what Lutris offers,
because the Wine versions, graphics cards and screens of a PC would be in the pictures. Until 2026-12-28 these pages were
left out, and nobody saw that every list on them showed raw JSON and saved nothing.

## Options

| Option | Effect |
| --- | --- |
| `--update` | Walks twice, requires the same pixels in both runs, and writes the pictures over `golden/` and the sums of what made them into `golden/source.txt`. It then checks that every golden has a picture in the walk and back. Look at every changed picture before committing it. |
| `--twice` | Walks twice and requires the same pixels in both runs (`compare.py --exact`), then compares with the goldens. |
| `--only GLOB` | Compares only the matching pictures. A golden that matches and has no new picture fails. With `--update`, re-makes only those goldens and keeps `source.txt`. The walk is always the whole walk. |
| `--sources` | Prints what the pictures would be made from today, in the form of `golden/source.txt`, and exits. |
| `--bin PATH` | Another build. `lco-theme` must stand beside it. |
| `--nxe DIR` | Other NXE files (a changed copy, for a trial). `--update` refuses it. The copy must be under the repo (the hidden run sees only some folders), and `nxe/lib/lco` is a link, so copy with `cp -rL`. |
| `--shaders` | The second walk (`steps-shaders`, 23 pictures in `golden-shaders/`): the Shaders pages against `fake-scskiller`, which talks as the real SCSKiller does. Goes with the other options. |
| `--saves` | The third walk (`steps-saves`, 15 pictures in `golden-saves/`): the page of the save backups against `fake-ludusavi`, which answers as the real Ludusavi does, and the backups `seed_saves.py` makes. Goes with the other options. |
| `--steps FILE` | Another walk, for a trial. `--update` refuses it. |
| `--out DIR` | Where the runs go. The default is `target/nxe-net/run1` (and `run2`). |
| `--size WxH` | Another screen size. The goldens are 1280×720, and `--update` refuses other sizes. |

Exit codes:

| Code | Meaning |
| --- | --- |
| 0 | every picture matches |
| 1 | a picture differs or is missing, or the two runs of `--twice` differ. The diff picture is in `target/golden/diff-<name>.png`. |
| 2 | bad use (a missing option value, a walk line that is not "MS WHAT") |
| 3 | the font environment changed (`tests/golden/env.txt`) |
| 4 | a run failed, or a step of the walk did not happen (see `run-hidden.log` and `run.png.d/command.log` in the run's folder) |

## golden/source.txt

What the goldens were made from: the start of the SHA-256 of the binary, of the NXE files (`nxe/`, links
followed), of the theme API library (`themes/lco`), of the walk with its two settings files, and the screen size.
NXE's `.slint` files are read at run time, so a changed file there moves pixels without a rebuild.

Every run prints which of these differ today, for example `since the goldens: binary nxe changed`. A failing
picture with only `binary` changed points at the Rust side; with only `nxe` changed, at the theme. The goldens of
2026-12-14 were made before this file existed; it was recorded after a run that matched them by 0 pixels.

## What was proven (2026-12-14)

- **Two runs give the same pixels.** Run twice, all 20 pictures differ by 0 pixels. A third run in another
  output folder also differs from the goldens by 0 pixels in every picture. The hidden runs draw on the GPU
  (winit + skia on wgpu), and the snapshots are still exact.
- **It catches a change.** One word changed in `nxe/nxe/screens/search.slint` ("by name" → "by title") made
  n16-search fail with 734 pixels. The other 18 pictures passed.

## Why some things are pinned

- **The profile name.** Without `name = "Player One"`, NXE shows the account's real name
  (`lco_desktop::account_name`, from the passwd entry). That would make the pictures personal and different on
  every machine.
- **The fixture path.** The made-up game scripts contain their own path, so their size ("Size on disk" on the game
  page) depends on how long the path is. The fixture is always built at `/tmp/lco-nxe-net/runN`, whatever `--out`
  is. A lock file there allows one net run at a time.
- **The themes.** The net's world has the contract library (`themes/lco`) alone. With another theme installed, NXE's
  Themes page has a row "Change to …" for each and Settings has the page "Theme", so the pictures would depend on what
  the repository ships.
- **The clock.** `LCO_FROZEN_NOW` (`crates/lco-base/src/clock.rs`) makes `lco_base::clock::now()` return that
  second. It is only for tests and is not a Theme API feature. Nothing sets it outside a test run, but nothing
  checks that either: any console started with it set has a stopped clock (it says so once on stderr, "the clock is
  frozen at …", the frozen clock that `run.sh` looks for).
- **Only part of the time stops.** About 20 places read the system clock directly (`SystemTime::now()` or
  `libc::time`), for example `crates/lco-nxe/src/live/{modes,saves,presentmon,intros,attract,forms}.rs` and the
  Hub clock in `crates/lco-ui/src/main.rs`. None of them shows a changing value on the screens of the walk
  (two runs minutes apart match by 0 pixels). A new screen that shows such a time will differ from run to run:
  read the time through `lco_base::clock::now()` there. `grep -rn 'SystemTime::now\|libc::time(' crates` lists
  them.

## What it does not cover

- **Anything that needs a real pad:** calibration, gyro, button layouts on a live device. The pad tester can be
  drawn without one (`set PadTest.model=ds4` in a walk, see `crates/lco-nxe/src/lib.rs`), but the walk does not
  do it yet.
- **Screens the walk does not open yet:** the options menu, a typed search, the stop-the-game confirmation, the
  guide's other tabs, an open settings form.
- **Anything from the network:** IGDB, news, trailers, the intro store.
- **Movement.** Motion is off, so animations, the moving floor, the avatar and the attract mode are not drawn. The
  pictures are still screens only; those are checked by hand.
- **The in-game overlay** (`--overlay`). It is a separate process.

## When a picture fails

- **One picture, once, under load.** The waits in `steps` are fixed. On a busy machine (a build, a game) a
  picture can be taken before its screen settled. Run again on a quiet machine before you look for a change.
- **Many pictures at once.** The pictures depend on the font files (`tests/golden/env.txt` pins the system
  ones; NXE's own Titillium Web is in `nxe/nxe/fonts` and counted in `source.txt`) and on the GPU stack: the
  NVIDIA driver, Mesa, wgpu and skia. After a driver or font update, look at the diff pictures, and if only the
  drawing changed, re-make the goldens with `--update` in a commit of their own. The font check also pins Open
  Sans, which NXE does not use, so an Open Sans update stops the net (exit 3) without changing a picture.

## Where the pictures came from

n01-n19 and n03a were made with `tests/nxe-net/run.sh --update --twice` on 2026-12-14 (today `--update` walks
twice by itself). The build was 6c79438 plus the uncommitted API 1.13/1.14 work in this worktree.

n20-n40 were added on 2026-12-15 for stage 2a (NXE moved onto the API 1.17 globals). They had to show what NXE
drew before the move, so they come from the build just before it: this worktree after stage 2a step 2 (API 1.17
written, NXE and its host not moved yet), copied to `~/Dev/sandbox/stage2a-old-tree`. That build walked
the whole walk twice with the same pixels, and its n01-n19 matched the older goldens by 0 pixels. Only n20-n40
were copied in (by hand, packed as `--update` packs them); n01-n19 were not re-made. `golden/source.txt` names
that build. The 41 pictures total 22 MB.

One of them changed on purpose with stage 2a: n22-details was re-made by the stage 2a build. The Details page
draws the game's wide picture behind its panel from `Library.selected.media`. Before API 1.17 only the Hub filled
that, so under NXE the page fell back to the sky. 1.17 has NXE fill it too, so the page now shows the game's art,
as it does on the Hub. The panel is the same to the pixel. The old picture is kept at
`~/Dev/sandbox/stage2a-old-run/n22-details-before-2a.png`.

# Arch and CachyOS packages

Nobody needs these to use Foyer: the AppImage and the home copy bring everything as parts of their own ([components.md](../../docs/components.md)). They are
for whoever wants Foyer from pacman, and some of the parts are made from them.

| Package | What it is |
|---|---|
| `foyer` | The console, its theme, the theme checker, the Steam launch wrapper and the Steam add-on |
| `foyer-lutris` | Lutris 0.5.23 with the low-memory changes. Takes the place of `lutris`; the library and settings stay. The part of Foyer is made from it, and stands beside the system's instead |
| `foyer-recorder` | The patched gpu-screen-recorder of the Share tab, with its own screen-reading helper. The distribution's one can stay |
| `foyer-aria2` | The patched aria2-next of the Downloads page. The distribution's aria2 can stay. `FOYER_ARIA2_BUILT` packs the one built for every system (`docs/components.md`) |
| `foyer-steamgrid` | lutris-steamgrid: wide art, logos, large covers and the picture chooser, from SteamGridDB with the user's own key |
| `foyer-inputplumber` | Optional. The patched InputPlumber of the controller pages. Takes the place of `inputplumber` |
| `foyer-presentmon` | Optional. presentmon-linux: frame limits, recordings of frame times, the readout over games |
| `foyer-ludusavi` | Optional. Ludusavi with smart sync, which the save backups work with. It is called `ludusavi-smartsync`, so the distribution's one can stay |
| `foyer-steaminput` | Optional. steaminput-shim: controllers in games that only listen to Steam Input, such as Monster Hunter Wilds. Turned on per user; puts a small file into the folder of such a game, never where there is anti-cheat |
| `mangohud`, `lib32-mangohud` | Optional. MangoHud 0.8.4 with one fix: without it Foyer does not show or hide MangoHud in a running game, because 0.8.4 can crash the game then. Same name as the distribution's, so its next version takes over. Built only when named (`build.sh OUT_DIR mangohud`) |

`foyer` needs all of them but the optional ones, so installing it brings them. The Cyberpunk mods extension is not in it: people download
it separately.

Build them all, without root and without changing the system:

    packaging/arch/build.sh OUT_DIR

`FOYER_LUTRIS_CLONE`, `FOYER_RECORDER_CLONE`, `FOYER_ARIA2_CLONE`, `FOYER_STEAMGRID_CLONE`, `FOYER_INPUTPLUMBER_CLONE`,
`FOYER_LUDUSAVI_CLONE` and `FOYER_STEAMINPUT_CLONE` name a clone on this PC to build from instead of the public source. Only the Lutris one is public in the state used here, so the others
of these are needed. The source of each changed program goes out with a release of Foyer (`scripts/source-archives.py`). `FOYER_PRESENTMON_CLONE` names a clone of presentmon-linux at the public tag its `PKGBUILD` names, with its submodules; the files are packed as they lie there.

- The build runs in a sandbox at `/build` with settings for any 64-bit PC (`makepkg.conf`), so no path or processor setting of
  the building PC gets in. Programs are linked with lld: GNU ld marks them for the processor of the building system.
- `build.sh` takes `.BUILDINFO` out of each package (it lists every program of the builder's PC) and ends with
  `packaging/check-clean.sh` over it: no such list, no program that needs more than plain x86-64, no path of a PC.
- A program in `/usr/bin` reads its files from `/usr/share/lutris-console` and `/usr/lib/lutris-console`; one in
  `~/.local/bin` (from `scripts/install.sh`) reads the ones in the home folder. Both can be installed
  (`crates/lco-base/src/installed.rs`).
- A package never touches a home folder. The Steam add-on is put into Millennium per user with
  `/usr/share/lutris-console/scripts/install-steam-plugin.sh`, the SteamGrid menu into Lutris with
  `/usr/lib/lutris-steamgrid/install.sh`.
- `foyer-inputplumber` does not start its service by itself: `sudo systemctl enable --now inputplumber`. From then on it takes
  care of every pad. Where a service of that name runs already, the package starts it again: else the old program would go on until the
  next start of the PC.
- `foyer-steaminput` needs `mingw-w64-gcc` to build. It does nothing before `systemctl --user enable --now steaminput-shim.timer`.
- The recorder links to FFmpeg: build it again when the distribution's FFmpeg gets a new major version.
- `foyer-ludusavi` must run with glibc 2.38, as Foyer itself does, though it is built with a newer one: `older-math.c` gives it the few
  functions that got a new version since. Its `PKGBUILD` stops when it needs more.
- cargo goes by the dates of the files, and makepkg gives them all one old date: the `PKGBUILD`s that build with cargo touch the source
  first. Without that a kept work folder gives the program of last time.

Not done yet: signing, the package repository, a release tag as the source of `foyer`.

# Where the source is

Foyer's own source is the repository this file is in. This page says where the source of everything else in the
downloads lies, as far as its licence asks for it or we changed it. The licences are listed in
[third-party.md](third-party.md).

## Programs we build

Their source is in the release it came with, one archive per program, beside the downloads. For what comes with Foyer that is
<https://github.com/OmenDjinn/foyer/releases>; for the official extensions (SCSKiller, Ludusavi) and for every version that Foyer
fetches on its own it is <https://github.com/OmenDjinn/foyer-components/releases>, and for PresentMon its own project.
Until Foyer 0.2.4 all of them were in the release of Foyer. An archive is the commit that was built, without its history. In
it, `FOYER-CHANGES.md` says what it is based on, when and how we changed it, and how to build it (and names a file in
which a folder of the builder's PC was renamed); `foyer-packaging/`
holds the build file it is made with: the `PKGBUILD` of the Arch package, and for the recorder and InputPlumber the script that builds them in
Ubuntu 24.04. The archive of the recorder also has the archives of FFmpeg and the other libraries that are built into it (`libraries/`).

| Program | Based on | What we changed | Archive |
|---|---|---|---|
| gpu-screen-recorder 6.2.2 | <https://git.dec05eba.com/gpu-screen-recorder>, commit b8633f7 | the replay can be paused, with no trace of the pause in the clip; screenshots and state over IPC; it works with the `gsr-kms-server` of 6.1.7 to 6.2.5 | `foyer-source-gpu-screen-recorder-6.2.2.tar.gz` |
| aria2-next 3.1.5 | <https://github.com/AnInsomniacy/aria2-next>, release 3.1.5 | an even speed limit; a download from a server without ranges fails after its tries instead of hanging | `foyer-source-aria2-next-3.1.5.tar.gz` |
| InputPlumber 0.85.0 | <https://github.com/ShadowBlip/InputPlumber>, commit 0f4b199 | input layers, gyro and trigger control, seats for players, Bluetooth DualSense | `foyer-source-inputplumber-0.85.0.tar.gz` |
| Lutris 0.5.23 | <https://github.com/lutris/lutris>, commit b9320331c | much less memory while a game runs; the game's exit code is kept; a library and settings of its own; runs on what comes with it | `foyer-source-lutris-0.5.23.tar.gz` |
| SCSKiller 1.4.10 | <https://github.com/BlueHeisenberg/SCSKiller>, commit 70aa79d | runs better under Proton, sync of recordings, output for other programs | `foyer-source-scskiller-1.4.10.tar.gz` |
| presentmon-linux 0.3.0 | our own, <https://github.com/OmenDjinn/presentmon-linux>, around <https://github.com/GameTechDev/PresentMon> | (ours) | `foyer-source-presentmon-linux-0.3.0.tar.gz` |
| lutris-steamgrid 0.3.0 | our own, a mod for Lutris | (ours) | `foyer-source-lutris-steamgrid-0.3.0.tar.gz` |
| steaminput-shim 0.1.1 | our own | (ours) | `foyer-source-steaminput-shim-0.1.1.tar.gz` |
| Ludusavi 0.32.2 | <https://github.com/mtkennerly/ludusavi>, commit b35d1a6 | smart sync between several PCs; backups can be deleted; the games of whole stores can be left out; finds the saves of games added to Steam by hand; takes over the settings of the Flatpak | `foyer-source-ludusavi-0.32.2.tar.gz` |

The aria2-next and the recorder in the update package are the same as in the AppImage.

mpv, FFmpeg and yt-dlp are as their makers publish them, but for one change in FFmpeg: it finds the certificates of the system
(`packaging/components/mpv-ffmpeg-certificates.patch`). The archives `foyer-source-mpv-0.42.0.tar.gz` and `foyer-source-yt-dlp-2026.12.12.tar.gz` hold everything they
are made of, as it was fetched (`libraries/`), and the scripts that build the two parts. Where each file comes from stands in
`packaging/components/mpv.sources` and `yt-dlp.sources`.

A program that Foyer updates on its own ([components.md](components.md)) has the source of exactly that version beside it, in the same
release: <https://github.com/OmenDjinn/foyer-components/releases>, and for PresentMon in its own project. Its page in Foyer and the
`source` of its entry in the list name the address.

For SCSKiller, read `FOYER-CHANGES.md` before building: the program and four of its Windows libraries are our builds,
the other tools beside them are its makers' own; the settings file of the cross compiler for those four libraries was
lost and is written down again there without having been tried; and that build fetches Fossilize and its parts from
GitHub.

## Libraries in the AppImage

The setup wizard uses GTK 4, VTE and libraries they need, taken from the packages of Ubuntu 24.04. Their code is not
changed; `packaging/appimage/bundle-gtk.sh` strips their symbols and sets the path they find each other by. Which package
and which version each one is stands in the image itself:

```
./Foyer-*-x86_64.AppImage --appimage-extract usr/share/licenses/foyer/bundled
cat squashfs-root/usr/share/licenses/foyer/bundled/packages.txt
```

A line reads `package version (source: name): files`. Launchpad keeps the source of every version Ubuntu has published.
With the name after `source:` and the version of the line, the page is

```
https://launchpad.net/ubuntu/+source/<name>/<version>
```

for example <https://launchpad.net/ubuntu/+source/glib2.0/2.80.0-6ubuntu3.10>. It lists the files to download: the
`.dsc`, the `.orig` archive and Ubuntu's changes. Keep a `:` of the version as it is in the address; the file names
leave out the number before it (<https://launchpad.net/ubuntu/+source/gmp/2:6.3.0+dfsg-2ubuntu6.1> has
`gmp_6.3.0+dfsg-2ubuntu6.1.dsc`).

## The base of Lutris

Foyer's Lutris brings what it runs on, as the part `lutris-base`: Python 3.12, GTK 3, WebKitGTK (for the pages where you sign in
to a store), the Python modules Lutris imports, cabextract, unzip and the libraries they need. All of it is taken from the
packages of Ubuntu 24.04. Which package and which version each one is stands in the part, with their licences:

```
cat ~/.local/share/lutris-console/components/lutris-base/current/tree/licences/packages.txt
```

The lines read as in the list above, and the source of each is at Launchpad by the same address.

`packaging/components/lutris-base.sh` builds the part, in an Ubuntu 24.04 with `packaging/components/lutris-base.libs` as the list of
what is taken. What it changes, all of it to be read there:

- every program and library is stripped of its symbols and told to look for the others beside itself;
- `libwebkit2gtk-4.1.so.0` and `libgnutls.so.30`: the fixed folder of Ubuntu in which they look for WebKit's programs and for the
  certificates is replaced by one relative to where the program stands (the same number of bytes);
- `gi/__init__.py`, the overrides of Gio, GdkPixbuf, Gtk and WebKit2 in `gi/overrides/`, `ssl.py`, `site.py` and `certifi/core.py` ask
  `own_base.py` (ours, `packaging/components/lutris-own_base.py`) where things lie.

Each library is a file of its own in `tree/lib` and can be replaced by another build of the same version. The page of the part in Foyer then
says that it was changed.

umu, which starts Proton, comes with Lutris as `tools/umu-run`: release 1.4.4 of
<https://github.com/Open-Wine-Components/umu-launcher> with another first line. It is a zip file that holds its own source.

## The AppImage runtime

The start of the AppImage is type2-runtime 20251108, unchanged:
<https://github.com/AppImage/type2-runtime/tree/20251108>. Its `scripts/docker/Dockerfile` builds it on Alpine 3.21.
Linked into it are

- libfuse 3.15.0, <https://github.com/libfuse/libfuse/releases/download/fuse-3.15.0/fuse-3.15.0.tar.xz>, with
  `patches/libfuse/mount.c.diff` of type2-runtime;
- squashfuse 0.5.2, <https://github.com/vasi/squashfuse/archive/0.5.2.tar.gz>;
- musl, zlib, Zstandard and mimalloc, as packed by Alpine 3.21.

To put another libfuse into it, change `scripts/common/install-dependencies.sh`, build, and put the new runtime in front
of the image's file system (`appimagetool --runtime-file`).

## SDL

SDL 3.4.20 is built unchanged from
<https://github.com/libsdl-org/SDL/releases/download/release-3.4.20/SDL3-3.4.20.tar.gz>.

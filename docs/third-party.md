# Third-party code in Foyer

Code ported from other projects, with the notice its licence asks for. Each ported file also keeps the
notice at its top. The crates that the program links, with the version, the licence and the source address
of each, are in [third-party-crates.md](third-party-crates.md) (made by `scripts/third-party-crates.py`;
`scripts/check-docs.py` compares it with `Cargo.lock` and with the folder `vendor/`). Their licence texts and
copyright lines are all in [third-party-licences.txt](third-party-licences.txt) (made by
`scripts/third-party-licences.py`), which goes along with every download.

## Programs that come with Foyer

They run as programs of their own beside Foyer; none is linked into it. [sources.md](sources.md) says where the exact
source of each lies.

| Program | Licence | Whose it is | Ours in it | Comes with |
|---|---|---|---|---|
| gpu-screen-recorder 6.2.2, the recorder of the Share tab | GPL-3.0-only; it holds FFmpeg and the libraries that needs, whose licences are in the part | dec05eba | changed | the AppImage, the update package, its own updates |
| aria2-next 3.1.5, the engine of the Downloads page | GPL-2.0-only, OpenSSL exception; it holds Boost, curl, Expat, FFmpeg, GPAC, libssh2, libtorrent, nghttp2, OpenSSL, spdlog, SQLite and zlib, whose licences are in the package | AnInsomniacy; Tatsuhiro Tsujikawa and others (aria2) | changed | the AppImage, the update package, its own updates |
| Lutris 0.5.23 | GPL-3.0-only; umu (GPL-3.0) comes with it | the Lutris team | changed | the AppImage, its own updates |
| the base of Lutris: Python 3.12, GTK 3, WebKitGTK and what they need | mostly LGPL-2.1-or-later and the PSF licence; each in `licences/packages.txt` of the part | their authors, as built by Ubuntu 24.04 | changed where they look for each other ([sources.md](sources.md#the-base-of-lutris)) | the AppImage, its own updates |
| InputPlumber 0.85.0, the controller service | GPL-3.0-or-later | ShadowBlip | changed | the AppImage, its own updates |
| SCSKiller 1.4.10, the shader builder | GPL-3.0-or-later with an exception | the SCSKiller authors | changed | the extension Shaders |
| presentmon-linux, frame limits and recordings | MIT; it is based on Intel's PresentMon (MIT) | OmenDjinn, Intel | ours | the extension PresentMon |
| lutris-steamgrid, the picture chooser | GPL-3.0-only | OmenDjinn | ours | the AppImage, its own updates |
| steaminput-shim 0.1.1, the controller fix for Monster Hunter Wilds | MIT; it holds parts of the mingw-w64 runtime, whose licences are in the package | OmenDjinn | ours | the AppImage, its own updates |
| mpv 0.42.0 (libmpv), which plays clips and trailers | LGPL-2.1-or-later: it is built without its parts under the GPL; it holds libass (ISC), FreeType (FTL), HarfBuzz (MIT), FriBidi and libplacebo (LGPL-2.1-or-later), whose licences are in the part | the mpv developers | unchanged | the AppImage, its own updates |
| FFmpeg 9.0.3, which cuts trailers, clips and music | LGPL-3.0-or-later as it is built: without its parts under the GPL; it holds Mbed TLS (Apache-2.0), dav1d (BSD-2-Clause), Opus, Vorbis and Ogg (BSD-3-Clause), whose licences are in the part | the FFmpeg developers | where it looks for the certificates of the system | the AppImage, its own updates, with mpv |
| yt-dlp 2026.12.12, which fetches trailers and theme music from YouTube | Unlicense; it holds meriyah (ISC) and astring (MIT) | the yt-dlp developers | unchanged; ours is the starter | the AppImage, its own updates |
| QuickJS 2026-06-04, which reads YouTube's player for yt-dlp | MIT | Fabrice Bellard, Charlie Gordon | unchanged | the AppImage, with yt-dlp |
| Ludusavi 0.32.2, which backs up the saves | MIT | Matthew T. Kennerly (mtkennerly) and others | changed | the extension Save backups |
| GTK 4, VTE and the libraries they need, for the setup wizard | mostly LGPL-2.1-or-later | their authors, as built by Ubuntu 24.04 | code unchanged, symbols stripped | the AppImage |
| SDL 3.4.20, controllers | Zlib | Sam Lantinga | unchanged | the AppImage |
| the AppImage runtime 20251108, the start of the file | MIT; it holds musl (MIT), libfuse (LGPL-2.1), squashfuse (BSD-2-Clause), Zstandard (BSD-3-Clause), zlib and mimalloc (MIT) | the AppImage project | unchanged | the AppImage |

In the AppImage the licence texts are in `usr/share/licenses` (`foyer/bundled` for the libraries, `foyer/runtime` for the
runtime) and in each package and part; in the update package and in every part they are in `licences/`.

## Skia (BSD-3-Clause), which draws the windows

[Skia](https://skia.org), Copyright (c) 2011 Google Inc., comes ready-built with the crate `skia-bindings`
(https://github.com/rust-skia/rust-skia) and is unchanged. It holds parts of libjpeg-turbo, libpng, zlib (with the
Chromium project's changes), Expat, Wuffs and the Vulkan Memory Allocator. Their texts are at the top of
[third-party-licences.txt](third-party-licences.txt).

## Cantarell (OFL-1.1), the font of the window frames

Where the desktop draws no frame around a window, the crate `sctk-adwaita` does, with the font Cantarell that is built
into it: Copyright (c) 2009-2011 Understanding Limited, Copyright (c) 2010-2011 Jakub Steiner, SIL Open Font License 1.1
(the text is in [third-party-licences.txt](third-party-licences.txt)).

## Slint (GPL-3.0-only), four of its crates changed

The program is built on [Slint](https://slint.dev) 1.19.0, Copyright (c) SixtyFPS GmbH <info@slint.dev>. Slint is
offered under the GNU General Public License version 3, a royalty-free licence and a paid one; Foyer uses
it under the **GPL-3.0-only**.

- **Changed on 29 and 30 November 2026:** `i-slint-core`, `i-slint-compiler`, `i-slint-renderer-skia` and
  `slint-interpreter` 1.19.0. Their complete source, as it is built into the program, is in `vendor/slint/`; the whole
  difference to the releases on crates.io is `vendor/slint.patch`, and its head says what it does: nine properties for
  perspective, masks and reflections, a clock with fractions of a millisecond, an interpreter that reads a theme's code in
  place, and a renderer that keeps what it would make again and gives back the video memory nothing holds while a game
  has the screen. The patch is ours and is GPL-3.0-only too.
  [vendor/README.md](../vendor/README.md) says how it is kept and how a new release is taken.
- The licence texts came with the releases and are kept: `vendor/slint/<crate>/LICENSES/`.
- `vendor/slint/i-slint-compiler/widgets/common/MadeWithSlint-logo-dark.svg` and `MadeWithSlint-logo-light.svg` are
  under CC-BY-ND-4.0 (no derivatives) and unchanged. The test `vendor_is_patch_of_release` compares them, as every
  file, with the release.
- `vendor/slint/i-slint-core/animations/simulations/android/spline.rs` has code of the Android Open Source Project,
  Copyright (C) 2010, Apache-2.0 (the text is in `vendor/slint/i-slint-compiler/LICENSES/Apache-2.0.txt`).

## gltf, glam, byteorder, inflections (MIT, or Apache-2.0, or the Unlicense)

Six small crates that read and pose the avatars' figures. Their source is in `vendor/`, unchanged but for the
`Cargo.toml` of three of them ([vendor/README.md](../vendor/README.md)), each with the licence files it came with.

| Crate | Licence | Copyright | Source |
|---|---|---|---|
| gltf, gltf-json 1.4.1 | MIT OR Apache-2.0 | Copyright (c) 2017 The gltf Library Developers | https://github.com/gltf-rs/gltf |
| gltf-derive 1.4.1 | MIT OR Apache-2.0 | Copyright (c) 2016 Vincent Prouillet | https://github.com/gltf-rs/gltf |
| glam 0.34.3 | MIT OR Apache-2.0 | the glam authors (its licence names nobody); it has code ported from DirectXMath, Copyright (c) 2011-2020 Microsoft Corp, Realtime Math, Copyright (c) 2018 Nicholas Frechette, and GLM, Copyright (c) 2005 - G-Truc Creation, all MIT (`vendor/glam/ATTRIBUTION.md`) | https://github.com/bitshifter/glam-rs |
| byteorder 1.5.0 | Unlicense OR MIT | Copyright (c) 2015 Andrew Gallant | https://github.com/BurntSushi/byteorder |
| inflections 1.1.1 | MIT | Copyright (c) 2016 Caleb Meredith | https://github.com/calebmer/inflections |

## Symphonia (MPL-2.0)

The sound decoders of the program, the crate `symphonia` and its parts (`symphonia-bundle-flac`,
`symphonia-bundle-mp3`, `symphonia-codec-pcm`, `symphonia-codec-vorbis`, `symphonia-core`,
`symphonia-format-ogg`, `symphonia-format-riff`, `symphonia-metadata`, `symphonia-utils-xiph`), are under the
[Mozilla Public License 2.0](https://www.mozilla.org/MPL/2.0/) and used unchanged, through `rodio`.

- Source: https://github.com/pdeljanov/Symphonia; the exact files of each part at
  `https://crates.io/crates/<crate>/<version>` (the versions are in [third-party-crates.md](third-party-crates.md)).

## jemalloc (BSD-2-Clause), the program's allocator

`lutris-console` allocates its memory through [jemalloc](https://jemalloc.net) 5.4.0 (`crates/lco-ui/src/alloc.rs`,
since 20 December 2026), built from the copy bundled in the crate `tikv-jemalloc-sys` and used through
`tikv-jemallocator` (both MIT OR Apache-2.0, https://github.com/tikv/jemallocator; versions in
[third-party-crates.md](third-party-crates.md)). jemalloc is used unchanged; its source is
`https://crates.io/crates/tikv-jemalloc-sys/<version>`, folder `jemalloc/`. Its licence (`jemalloc/COPYING`):

```
Copyright (C) 2002-present Jason Evans <jasone@canonware.com>.
All rights reserved.
Copyright (C) 2007-2012 Mozilla Foundation.  All rights reserved.
Copyright (C) 2009-present Facebook, Inc.  All rights reserved.

Redistribution and use in source and binary forms, with or without
modification, are permitted provided that the following conditions are met:
1. Redistributions of source code must retain the above copyright notice(s),
   this list of conditions and the following disclaimer.
2. Redistributions in binary form must reproduce the above copyright notice(s),
   this list of conditions and the following disclaimer in the documentation
   and/or other materials provided with the distribution.

THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDER(S) ``AS IS'' AND ANY EXPRESS
OR IMPLIED WARRANTIES, INCLUDING, BUT NOT LIMITED TO, THE IMPLIED WARRANTIES OF
MERCHANTABILITY AND FITNESS FOR A PARTICULAR PURPOSE ARE DISCLAIMED.  IN NO
EVENT SHALL THE COPYRIGHT HOLDER(S) BE LIABLE FOR ANY DIRECT, INDIRECT,
INCIDENTAL, SPECIAL, EXEMPLARY, OR CONSEQUENTIAL DAMAGES (INCLUDING, BUT NOT
LIMITED TO, PROCUREMENT OF SUBSTITUTE GOODS OR SERVICES; LOSS OF USE, DATA, OR
PROFITS; OR BUSINESS INTERRUPTION) HOWEVER CAUSED AND ON ANY THEORY OF
LIABILITY, WHETHER IN CONTRACT, STRICT LIABILITY, OR TORT (INCLUDING NEGLIGENCE
OR OTHERWISE) ARISING IN ANY WAY OUT OF THE USE OF THIS SOFTWARE, EVEN IF
ADVISED OF THE POSSIBILITY OF SUCH DAMAGE.
```

## batocera-emulationstation (MIT)

- Source: https://github.com/batocera-linux/batocera-emulationstation, `es-core/src/AudioManager.cpp`
  (read at commit `178e71f7`).
- Ported into: `crates/lco-audio/src/engine.rs` (phase 6a): the music source per view and the
  "same source keeps playing" rule (`changePlaylist`), the 40 % no-repeat history (`LAST_PLAYED_SIZE`,
  `addLastPlayed`, `songWasPlayedRecently`), the fade in and fade out (`playMusic`, `stopMusic`), the
  volume curve 10^((v-100)/40) (`getMaxMusicVolume`) and ducking (`setVideoPlaying`, `update`). What
  changed against the original is listed at the top of `engine.rs`.

```
Copyright (c) 2014 Alec Lofquist (and the batocera-emulationstation authors)

Permission is hereby granted, free of charge, to any person obtaining a copy of this software and
associated documentation files (the "Software"), to deal in the Software without restriction,
including without limitation the rights to use, copy, modify, merge, publish, distribute,
sublicense, and/or sell copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all copies or
substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT
NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND
NONINFRINGEMENT. IN NO EVENT SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM,
DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT
OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE SOFTWARE.
```

## Design only (no code copied)

- Playnite (MIT): pause the music with a fade while the window is not active and close the audio
  device after 45 s of silence (`FullscreenApplication.cs`, `Audio.cs`). Rewritten in our own code.
- ES-DE (MIT): a navigation sound only on a real move (`Sound.cpp`, `CarouselComponent.h`) and the
  nearest declared aspect ratio (`ThemeData.cpp`). Rewritten in our own code.
- lutris-gamepad-ui (GPL-3.0): one UI sound slot at most once per 50 ms (`utils/sound.js`).
  Rewritten in our own code.
- GTK (LGPL-2.1-or-later): a text cursor stops blinking 10 s after the last change
  (`gtk-cursor-blink-timeout`; the number and the behaviour only). Our own code
  (`themes/lco/widgets-overlay.slint`, `TextEntryBox`).

## Deadband (MIT), the battery question of GameSir's 2.4 GHz dongle

`crates/lco-desktop/src/pad_battery.rs` asks the dongle how full the pad's battery is. How to ask, and what the answer
means, was worked out by [Deadband](https://github.com/broroeror/deadband), Copyright (c) 2026 broroeror, MIT License.
The code here is our own, written from those facts; only the read-only question is used, never a command that changes
the pad.

# Foyer: copyright, licence and the credit it asks for

Foyer (formerly Lutris Console)
Copyright (C) 2026 OmenDjinn <https://github.com/OmenDjinn>

This program is free software: you can redistribute it and/or modify it under the terms of the GNU
General Public License as published by the Free Software Foundation, version 3 of the License only
(GPL-3.0-only). The full text is in [LICENSE](LICENSE).

This program is distributed in the hope that it will be useful, but WITHOUT ANY WARRANTY; without even
the implied warranty of MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the GNU General Public
License for more details.

## What this means in plain words

- **Anyone may use, study, change and share Foyer**, also commercially.
- **It can never be made proprietary.** Whoever shares Foyer, or a program built from it, must share it
  under the same GPL-3.0 licence and make its complete source code available. Closing the source is not
  allowed.
- **The author must be credited.** See the additional terms below.

## Additional terms (GPL-3.0 section 7(b), (c) and (e))

As permitted by section 7 of the GNU General Public License version 3, the following additional terms
apply to the material of this program that OmenDjinn wrote. They do not apply to the third-party code
listed further down, which keeps its own licence.

> Every copy of this program and every modified version or work based on it that you convey must keep
> this author attribution:
>
> **Based on Foyer by OmenDjinn — https://github.com/OmenDjinn/foyer**
>
> It must appear in the work's documentation (for example its README) and, where the work shows an
> "About", credits or legal-notices screen, on that screen as well. You must not remove or alter this
> notice or the copyright lines. (Section 7(b).)
>
> You must not misrepresent the origin of the program. A modified version must be marked as changed
> and must not be presented as the original Foyer. (Section 7(c).)
>
> This licence gives no right to use the name "Foyer" or the Foyer logo as the name or the sign of a
> modified version or of a work based on this program. (Section 7(e).)

These are kinds of terms that section 7 allows, so they stay with the work. What you may do with the
name and the logo, and what a changed version has to replace, is in plain words in
[TRADEMARK.md](https://github.com/OmenDjinn/foyer/blob/main/TRADEMARK.md).

## Third-party material

Foyer is built on code, fonts and libraries made by others. Each keeps its own licence and notice:

- [docs/third-party.md](docs/third-party.md): code ported from other projects, the changed Slint crates
  (Slint is used under the GPL-3.0-only), jemalloc, the allocator built into the program (BSD-2-Clause), and the programs
  that come with Foyer: the screen recorder, aria2, Lutris, InputPlumber, SCSKiller, presentmon-linux, Ludusavi and others.
- [docs/third-party-crates.md](docs/third-party-crates.md): every crate the program links, with its
  version and licence; [docs/third-party-licences.txt](docs/third-party-licences.txt) has all their licence texts.
- [docs/sources.md](docs/sources.md): where the exact source of every program in the downloads lies.
- `vendor/`: other people's crates built from here, each with its own licence files.
- `crates/lco-gyro/NOTICE.md`: the MIT texts of GamepadMotionHelpers and JoyShockMapper.
- Fonts: Titillium Web (`nxe/nxe/fonts/OFL.txt`), Noto Sans (`themes/lumen/fonts/OFL.txt`, the same files in `themes/iris/fonts/`) and Cantarell in the window frames, all SIL Open Font License 1.1.
- Each theme's own `NOTICE.md` (`themes/*/NOTICE.md`, `nxe/nxe/NOTICE.md`) says where every picture,
  sound and font in it comes from.

Foyer is not affiliated with Lutris, Valve, Microsoft or any console maker. Product names are used only
to say what the program works with.

<p align="center">
  <img src="docs/pictures/banner.jpg" alt="Foyer: your Linux games on a console screen. Under the name stand three of its screens: Home in the look NXE, Home in the look Lumen, and a game's page in cinema mode" width="100%" />
</p>

<p align="center">
  <a href="https://github.com/OmenDjinn/foyer/releases/latest"><img src="https://img.shields.io/github/v/release/OmenDjinn/foyer?style=flat-square&color=7cb518&label=version" alt="Latest version" /></a>
  <a href="https://github.com/OmenDjinn/foyer/releases"><img src="https://img.shields.io/github/downloads/OmenDjinn/foyer/total?style=flat-square&color=ff5ad6&label=downloads" alt="Total downloads" /></a>
  <a href="https://discord.gg/T5swxvmfPA"><img src="https://img.shields.io/badge/Discord-join%20the%20server-5865f2?style=flat-square&logo=discord&logoColor=white" alt="Join the Discord server" /></a>
  <img src="https://img.shields.io/badge/KDE%20Plasma%206-Wayland-1d99f3?style=flat-square&logo=kde&logoColor=white" alt="KDE Plasma 6 on Wayland" />
  <img src="https://img.shields.io/badge/built%20with-Rust%20%2B%20Slint-b452f0?style=flat-square&logo=rust&logoColor=white" alt="Built with Rust and Slint" />
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-GPL--3.0-e0a800?style=flat-square" alt="License: GPL-3.0" /></a>
</p>

# Foyer *(formerly Lutris Console)*

Foyer is a full-screen, **controller-first console** for the PC games in your **Lutris** library on Linux, **Steam** games included. It has **three complete looks**, a **guide that opens over your game**, **clips and screenshots**, and settings for **controllers, graphics and launch options**, all from the couch.

## Features

| Feature | What you get |
|---|---|
| **Your library** | Reads Lutris's list of games and starts them through Lutris, so your runners, Proton or Wine versions and launch options apply. Games you hide in Steam are hidden here too. When a Steam game can start in more than one way, for example in VR, Foyer asks you which. |
| **Three looks** | **Lumen**, the one Foyer begins with: one calm row of tiles over full-screen art, with the page of each game under it. **NXE**: a 3D dashboard with rows of channels, avatar figures, and game pages with details, trailers and collections. **Iris**: one row of large square games and one bar of round buttons on plain white, or on black in dark mode. |
| **Cinema mode** | A game's page with its trailer playing over the whole screen behind it. |
| **Your own pictures** | Covers, backgrounds and logos from SteamGridDB, with your own key. Each look keeps its own choice. Lumen has square covers in its rows and a portrait one beside the game in front, Iris has square covers. |
| **Guide over the game** | Tap the guide button while a game runs to open it. Hold it and the game fades out to the dashboard. Pause or mute the game while you are away, or quit it. |
| **Controllers** | Controller order, button layouts per game and per player, gyro aim and stick calibration, through InputPlumber. An optional fix makes controllers work in Monster Hunter Wilds, which can ignore them. |
| **Clips and screenshots** | Save screenshots and recordings. With background recording switched on (it is off at first), the last minutes of a game are kept, so you can save a clip afterwards. |
| **Performance** | Launch options for all games or one, graphics modes, frame limits and frame-time recordings with PresentMon, and shader compiling with SCSKiller. |
| **Steam friends** | See who is online and what they play, chat with them, invite them into your game or join theirs, in Foyer and over a running game. It needs Steam and the extension Steam add-on. |
| **Save backups** | One page shows which games are backed up and which are not, and puts an older save back. Ludusavi does the copying. The extension Save backups is our version of it, with smart sync: your backups are the same on several PCs, through your own cloud. |
| **Extras** | Downloads, theme music and your own songs, a startup video of your own, extensions and themes. |
| **Parts with their own updates** | The recorder, Lutris, the themes and the other parts of Foyer are updated one by one, each with its own list of changes and a way back. Our optional ones (PresentMon, SCSKiller, Save backups, Spotify, the Steam add-on) are in the Extensions tab, to add and remove there. |
| **Careful with your data** | Of Lutris's files it writes only `pga.db` (with dated backups) and a game's own settings file when you save it (with a backup). No telemetry, no account. |

Several of these need parts that the setup wizard installs, or that you add in the Extensions tab.

## Cinema mode

Open a game and its trailer plays over the whole screen, behind the game's page.

<p align="center">
  <img src="docs/pictures/cinema.gif" alt="NXE: from the row of games into the page of DOOM Eternal, where its trailer starts to play behind the buttons" width="100%" />
</p>

| NXE | Lumen |
|:---:|:---:|
| ![NXE: the page of Monster Hunter Wilds in cinema mode with its trailer playing](docs/pictures/cinema-wilds.gif) | ![Lumen: the page of DRAGON BALL: Sparking! ZERO, its trailer playing behind it](docs/pictures/lumen-trailer.gif) |

Trailers need **Online details**, which is on for a new Foyer: Settings › Customization › Game page switches it. In NXE the layout **Cinema** shows them like this; it is the one NXE starts with.

## Pictures

| NXE | Lumen |
|:---:|:---:|
| ![Home in NXE: a row of tiles under a night sky, with the last played game, the player's card and their avatar standing beside it](docs/pictures/home.jpg) | ![Home in Lumen: a row of square covers at the top, the art of Cyberpunk 2077 over the whole screen, its portrait cover and its Continue button](docs/pictures/lumen-home.jpg) |
| **Home** | **Home** |
| ![The Games row in NXE: Cyberpunk 2077 in front as a wide picture, the covers of the next games behind it](docs/pictures/games.jpg) | ![A game's page in Lumen: how far the story is, news, ProtonDB, reviews and the time played](docs/pictures/lumen-page.jpg) |
| **Games** | **A game's page** |
| ![NXE's guide, open over the dashboard](docs/pictures/guide.jpg) | ![Lumen's guide: a row of cards with the games played last, and a bar of signs under it](docs/pictures/lumen-guide.jpg) |
| **Guide** | **Guide** |
| ![Collections in NXE: folders with covers in them, and a wall of posters behind](docs/pictures/collections.jpg) | ![The profile in NXE: recent games with their hours, and the player's avatar](docs/pictures/profile.jpg) |
| **Collections (NXE)** | **Profile and avatar (NXE)** |

| Iris | Iris, dark mode |
|:---:|:---:|
| ![Home in Iris: a row of large square games with Cyberpunk 2077 chosen, in a ring of colour, and a bar of round buttons under it](docs/pictures/iris-home.jpg) | ![The same page on black](docs/pictures/iris-dark.jpg) |

Game names, art and trailers in these pictures belong to their publishers. Foyer comes without any games.

## Requirements and compatibility

* A 64-bit Intel or AMD processor (x86-64) and a graphics card with **Vulkan**.
* **KDE Plasma 6 on Wayland.** Plasma 5 is not supported. That includes Kubuntu 24.04.
* **glibc 2.38 or newer**: Kubuntu 24.10, Debian 13, Fedora 40 or newer, or a rolling distribution. A new enough glibc does not help without Plasma 6.

| Your system | What you get |
|---|---|
| **Arch Linux or CachyOS** with KDE Plasma 6 on Wayland | Everything. |
| **EndeavourOS, Garuda or Manjaro** with KDE Plasma 6 on Wayland | The same. Nobody has tried it on a real PC with these yet. |
| **Another distribution** with KDE Plasma 6 on Wayland | Everything that is in the download: Lutris, the recorder, button layouts and gyro, downloads. On Ubuntu and Fedora the wizard also installs what is missing from the system; elsewhere it names it. The parts were tried in bare Ubuntu 24.04 and Fedora systems, nobody has played on a real PC with these yet. |
| **Another desktop, X11, or Plasma 5** | Not supported. |

Foyer has been used on Arch-based Linux with an NVIDIA card. Other set-ups are untested.

## Download

1. Take **`Foyer-0.4.0-x86_64.AppImage`** from [**Releases**](https://github.com/OmenDjinn/foyer/releases/latest). You do not need the other files there: Foyer reads some of them when it updates itself. You can check the download against `SHA256SUMS`.
2. Make it runnable (or right click it, Properties, Permissions):
   ```sh
   chmod +x Foyer-0.4.0-x86_64.AppImage
   ```
3. Start it. The first start opens **Foyer Setup**, a wizard that explains the rest. It shows what it will run before you run it. If you close it before the end, the next start opens it again where you stopped, with **Open Foyer anyway** to stop that.

To keep a copy in `~/Applications` and add Foyer to the app menu:

```sh
./Foyer-0.4.0-x86_64.AppImage --install
```

If it does not start and the message names FUSE, install your distribution's `fuse3` package.

## Buttons

| Gamepad | Keyboard | What it does |
|---|---|---|
| D-pad or left stick | arrow keys | move |
| **A** | Enter | select, play |
| **B** | Esc | back |
| **X** | F2 | depends on the screen, for example play |
| **Y** | F3 | depends on the screen, for example details or search |
| **Start** | F10 or the Menu key | options |
| **Guide** or **Home** (tap) | F1 or Tab | the guide |
| | / or any letter | search |

The bar at the bottom of a screen shows what the buttons do there. Lumen leaves it out on Home (Settings › Customization › Dashboard › Button prompts changes that).

## Good to know

* **Updates:** Settings › Updates has one button for Foyer and all its parts, and shows what is new. It asks before it downloads, and if a new version does not start properly, the one before comes back by itself. Updates of the parts are signed, those of Foyer itself are not. [More about updates](docs/manual.md#updates)
* **Privacy:** no telemetry and no account. A new Foyer asks github.com once a day whether a newer version is out, and game sites for facts, pictures and trailers of the games you look at, by their name. Both have a switch. The rest goes online only after you switch it on or use it. [Every case, listed](docs/privacy.md)
* **Removing it:** your games and saves stay. [How to remove Foyer](docs/remove.md), and how to undo each thing the wizard did.
* **Everything else:** the settings file, backups and recovery, search and rules are in the [manual](docs/manual.md).

## Known limits

* Only Arch Linux and CachyOS have been used with it day by day. See the table above.
* Plasma 5, other desktops, Flatpak Lutris and Flatpak Steam are not supported.
* Your package manager does not update Foyer's parts. After a big system update one of them can stop starting, until a newer one is in Settings › Updates.
* By default a game is paused when you leave it for the guide or the dashboard. Online games may disconnect. You can change this in Settings.
* Without KDE's window manager (KWin), that pause can freeze a game that is closing.
* Clips are recorded in HEVC. Some players and websites cannot play it without extra codecs.
* Nexus Mods needs your own API key.
* The DLSS launch options page also shows on AMD and Intel cards, where it does nothing.
* The clock of the console has 12 hour time only.
* The Cyberpunk 2077 mods extension is not part of this download.

## Help and problems

Questions, ideas and pictures of your setup are welcome on the **[Discord server](https://discord.gg/T5swxvmfPA)**.

For a fault, open an [issue](https://github.com/OmenDjinn/foyer/issues). The form asks for the version, your system and graphics card, and the log:

```sh
journalctl --user -b -o cat _COMM=lutris-console | tail -n 200
```

Read the log before you post it. It can hold the names of your games and folders.

## Themes and extensions

NXE, Lumen and Iris are themes, and you can make your own: a theme is a folder of [Slint](https://slint.dev) files. An extension is a small program in any language.

* **[Writing a theme](docs/themes/README.md)** and the [Theme API reference](docs/themes/api-reference.md)
* **[Writing an extension](docs/extensions/README.md)**

## Building from source

```sh
cargo build --release        # makes target/release/lutris-console
```

Needs Rust 1.95 or newer, SDL3, make and a C compiler. The program, its folders and its crates are still named `lutris-console` and `lco-*`. Installing a build, the tests, the AppImage and the layout of the code: [docs/building.md](docs/building.md).

## Credits

Foyer stands on the work of others:

* **[Lutris](https://github.com/lutris/lutris)**: keeps the library and starts the games.
* **[Slint](https://slint.dev)** and **[Skia](https://skia.org)**: draw every screen.
* **[InputPlumber](https://github.com/ShadowBlip/InputPlumber)** by ShadowBlip: controllers, layouts and gyro.
* **[gpu-screen-recorder](https://git.dec05eba.com/gpu-screen-recorder)** by dec05eba: clips and screenshots.
* **[SCSKiller](https://github.com/BlueHeisenberg/SCSKiller)**: shader compiling.
* **[PresentMon](https://github.com/GameTechDev/PresentMon)** by Intel: the base of the frame-time recordings.
* **[aria2-next](https://github.com/AnInsomniacy/aria2-next)**, the successor of [aria2](https://github.com/aria2/aria2): downloads.
* **[mpv](https://github.com/mpv-player/mpv)** and **[FFmpeg](https://ffmpeg.org)**: play and cut clips, trailers and music.
* **[yt-dlp](https://github.com/yt-dlp/yt-dlp)**: trailers and theme music from YouTube.
* **[SDL](https://github.com/libsdl-org/SDL)**: reads the controllers.
* **[Gamepad-Asset-Pack](https://github.com/AL2009man/Gamepad-Asset-Pack)** by AL2009man: the controller drawings.

Everything else that is inside, with its licences: [docs/third-party.md](docs/third-party.md), [docs/third-party-crates.md](docs/third-party-crates.md), [docs/third-party-licences.txt](docs/third-party-licences.txt).

## Licence

Foyer is GPL-3.0-only ([LICENSE](LICENSE)), with additional terms under section 7 ([NOTICE.md](NOTICE.md)). Whoever passes it
on keeps this credit, marks a changed version as changed, and does not present it as the original:

> **Based on Foyer by OmenDjinn — https://github.com/OmenDjinn/foyer**

You may fork Foyer and give your version to others, but under a name and a logo of its own: [TRADEMARK.md](TRADEMARK.md).

Copyright (C) 2026 OmenDjinn. Not affiliated with Lutris, Valve, Microsoft or any console maker.

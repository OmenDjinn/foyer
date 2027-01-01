# The AppImage

One file that runs Foyer without installing it: `Foyer-<version>-x86_64.AppImage`. Make it executable and start it. The
first start opens **Foyer Setup**, the wizard that gets the PC ready; after that the file starts Foyer.
Everything Foyer cannot do without is in the file, and goes into the home folder ([components.md](../../docs/components.md)) on every system. Two
things go into the system, with the password asked for once: the controller service, and the helper that lets the recorder read the screen. What belongs to
the system stays the system's: the graphics driver, its 32-bit part, Steam. To take it all away again: [remove.md](../../docs/remove.md).

| Start it with | What happens |
|---|---|
| nothing | the wizard, while there is neither `~/.config/lutris-console/config.toml` nor `~/.local/share/lutris-console/setup-done`, and again after it was closed before the end; else Foyer |
| `--setup` | the wizard |
| `--foyer` | Foyer, without that question |
| `--install` | a copy in `~/Applications/Foyer.AppImage`, and "Foyer" and "Foyer Setup" in the app menu |
| `--uninstall` | that copy, its menu entries, its login entry, what its updates kept and Foyer's own parts go away again |

A wizard that opened by itself notes its page in `~/.local/share/lutris-console/setup-open`. While that file is there and
`setup-done` is not, the next start opens the wizard on that page again, with a "Welcome back" box. It ends for good with
**Open Foyer** on the last page, with **Open Foyer anyway** in the box, or by reaching the last page with nothing needed
missing. `--foyer` and "Foyer" in the app menu always start Foyer. A wizard you open yourself writes no such note.

`--install` marks each file it writes (`X-Foyer-AppImage=true`) and never replaces or removes a menu entry or icon without
the mark: a Foyer installed another way keeps its own. A home folder with `%` in its path gets an entry that desktops
reading it with GLib cannot start. A login entry that carries the mark (Foyer writes it for "Start Foyer when you sign in")
is pointed at the copy by `--install`. `test-apprun.sh` checks all of this with a pretend image.

## Updating

Foyer replaces the AppImage it runs from by itself: Settings › Updates ([docs/updates.md](../../docs/updates.md)). It asks
before it downloads, and the new file goes in when Foyer restarts. The file keeps its place and its name, so the menu
entries, the login entry and a shortcut in Steam go on working; a version in the name is then the old one. The version
before is kept in `~/.local/share/lutris-console/updates-appimage`, which is as large as that AppImage.

This needs a folder you may write to. Elsewhere Foyer only says that a newer version is out. Then, or to do it by hand:

1. Download the new `Foyer-<version>-x86_64.AppImage` and make it executable.
2. Start it once with `--install`. It replaces `~/Applications/Foyer.AppImage`, which is what the menu starts. An older
   file never replaces a newer one there: an old download that is started again changes nothing.

If you do not use the menu entries, just start the new file and delete the old one. Your settings and data stay.

After an update, whichever way:

- Foyer's parts are used in the newest version that is there and fits: one that came with the new file, or a newer one that was fetched before.
- The controller service and the recorder's helper are still the ones from before, because they need the password. Settings › Updates offers the
  newer version when there is one.

## What it needs from the system

- glibc 2.38 or newer: Kubuntu 24.10, Debian 13, Fedora 40 or a newer one of them, or a rolling distribution. glibc, the graphics
  driver, PipeWire, ALSA, fontconfig and FreeType are the system's own. SDL 3 is in the image for Foyer, and GTK 4 and VTE
  for the wizard.
- An x86-64 PC with **KDE Plasma 6 on Wayland** and a graphics card with Vulkan. Plasma 5 (Kubuntu 24.04) is not supported.
- For games that run on Windows: the 32-bit part of the graphics driver.
- For some pages, when they are there: `bubblewrap` (extensions) and Brave Origin (YouTube and the web browser). The wizard installs them.

## What is in it for the wizard

- `usr/bin/foyer-setup`, and its GTK 4, VTE and the libraries they need in `usr/lib/foyer-setup`. Foyer and the games it
  starts never load them. `bundle-gtk.sh` says which library is packed and which is the system's own, and why; a library
  it does not know stops the build.
- `usr/share/foyer-setup`: the GTK settings schemas, an empty folder for GIO modules and the image loader list. The wizard
  points `GSETTINGS_SCHEMA_DIR`, `GIO_MODULE_DIR` and `GDK_PIXBUF_MODULE_FILE` there; without the last it shows no SVG.
- With `PARTS`, so that a new PC needs no network for what Foyer cannot do without: `usr/share/lutris-console/components`, with Lutris and Foyer's
  helper, the base Lutris runs on, the recorder, the controller service, aria2, mpv with ffmpeg, yt-dlp, the picture chooser and the controller fix for Monster Hunter Wilds.
  They are the same files that are published for updates, and their list.
- The licences of the bundled libraries in `usr/share/licenses/foyer/bundled`, with their Ubuntu package and version.

## What is not in it

- **The official extensions** (PresentMon, SCSKiller, Save backups, the Steam add-on): the wizard and Foyer fetch them, each in its newest
  version. Spotify's small program is in the image.
- **What the wizard installs without a network**, when it was built without `PARTS`.
- **The Cyberpunk mods extension**, as with the Arch packages.

## Sources and licences

The image carries programs under the GPL and other licences. The source of the parts that were changed is published beside the
download, as `foyer-source-*.tar.gz` files of the same release. For the Ubuntu libraries, the AppImage runtime and SDL,
[docs/sources.md](../../docs/sources.md) says which version they are and where to get them. The licence texts are in the image,
in `usr/share/licenses/foyer`.

## The Steam add-on

Steam starts games through a small program of Foyer, also when Foyer is closed, and an AppImage is at another path each time it
runs. The wizard and Foyer's Extensions tab do that by themselves. From a terminal, with the add-on of this file and without a network
(it needs `jq` and [Millennium](https://steambrew.app)):

    ./Foyer-<version>-x86_64.AppImage --steam-addon --restart     # --uninstall takes it out

The small program is renewed by itself after an update of the AppImage, and Foyer offers newer versions of the add-on.
`--theme-tool` starts the theme checker (`lco-theme`) of the image.

It uses the same settings and data folders as an installed Foyer (`~/.config/lutris-console`, `~/.local/share/lutris-console`), but its
own program files.

## Building it

On Ubuntu 24.04, or in a container or folder of it, with Rust 1.95 or newer:

    sudo packaging/appimage/build.sh --deps     # the Ubuntu packages
    packaging/appimage/build.sh OUT_DIR
    PARTS=DIR packaging/appimage/build.sh OUT_DIR   # with what the wizard installs without a network

`DIR` is made of the versions that are published, right after each was packed ([components.md](../../docs/components.md), "Publishing"):

    scripts/component.sh image DIR ENTRY...     # the .json files that "pack" wrote: lutris, lutris-base, downloads, pictures, steaminput,
                                                # recorder, controllers, mpv, yt-dlp

One that is missing stops the build, and so does a file that is not the one the list in `DIR` names.

`CHECK_WORDS="NAME ..."` names what must be in no file of the image, such as your login and the name of your PC: a
container does not know them.

The script fetches SDL and the AppImage tools at fixed versions and checks their checksums, builds, and refuses to pack a program
that needs a newer glibc than 2.38.

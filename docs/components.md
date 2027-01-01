# The parts of Foyer that are updated on their own

Some of what Foyer needs is made from other projects, and some of it can break on a day when Foyer itself has no new version: a system
update brings another `gpu-screen-recorder`, or a site changes. These parts have versions of their own. They are updated, taken
back and (when they are optional) removed one by one, without a new Foyer.

| Part | Where | Program | Comes from | Without it |
|---|---|---|---|---|
| `recorder` | Settings › Updates | `gpu-screen-recorder`, our build | [foyer-components](https://github.com/OmenDjinn/foyer-components/releases) | no clips and screenshots |
| `downloads` | Settings › Updates | `aria2c`, our build of aria2-next | [foyer-components](https://github.com/OmenDjinn/foyer-components/releases) | no downloads inside Foyer |
| `lutris` | Settings › Updates | `lutris`, our build, with Foyer's helper for the settings of a game and umu | [foyer-components](https://github.com/OmenDjinn/foyer-components/releases) | no game starts |
| `lutris-base` | Settings › Updates | what Lutris runs on: Python, GTK 3, WebKitGTK and the small programs it calls, from Ubuntu 24.04 | [foyer-components](https://github.com/OmenDjinn/foyer-components/releases) | our Lutris does not start |
| `pictures` | Settings › Updates | `lutris-steamgrid-heroes`, our build | [foyer-components](https://github.com/OmenDjinn/foyer-components/releases) | no new covers, wide pictures and logos |
| `controllers` | Settings › Updates | `inputplumber`, our build | [foyer-components](https://github.com/OmenDjinn/foyer-components/releases) | no button layouts, gyro and calibration |
| `steaminput` | Settings › Updates | `steaminput-shim`, ours | [foyer-components](https://github.com/OmenDjinn/foyer-components/releases) | no controller in games that listen only to Steam |
| `mpv` | Settings › Updates | `libmpv`, `ffmpeg` and `ffprobe`, built by us without changes to what they do | [foyer-components](https://github.com/OmenDjinn/foyer-components/releases) | no clips and trailers, and no music of games; mpv and ffmpeg of the system stand in |
| `yt-dlp` | Settings › Updates | `yt-dlp` as its makers publish it, with a small QuickJS that reads YouTube's player | [foyer-components](https://github.com/OmenDjinn/foyer-components/releases) | no trailers and theme music from YouTube; a yt-dlp of the system stands in |
| `browser` | Settings › Updates | the files of the web browser, ours (`crates/lco-web/browser`) | [foyer-components](https://github.com/OmenDjinn/foyer-components/releases) | no tabs, typing and scrolling with a controller there |
| `details` | Settings › Updates | `foyer-details` and its sheet `details.json`, ours (`crates/lco-details`) | [foyer-components](https://github.com/OmenDjinn/foyer-components/releases) | no descriptions, ratings, news, trailers and themes of games |
| `nxe`, `lumen`, `iris` | Settings › Updates, Themes | a folder of files, ours (`nxe/nxe`, `themes/`) | [foyer-components](https://github.com/OmenDjinn/foyer-components/releases) | this look, or one that has a fault |
| `presentmon` | Extensions, Official | `presentmon` and its Vulkan layer | [presentmon-linux](https://github.com/OmenDjinn/presentmon-linux/releases) | no frame limits, recordings and readout |
| `scskiller` | Extensions, Official | the image of SCSKiller, our build | [foyer-components](https://github.com/OmenDjinn/foyer-components/releases) | no Shaders page |
| `ludusavi` | Extensions, Official | `ludusavi-smartsync`, our build | [foyer-components](https://github.com/OmenDjinn/foyer-components/releases) | no save backups, or those of the normal Ludusavi |
| `spotify` | Extensions, Official | `foyer-spotify`, ours (`crates/lco-spotify`) | [foyer-components](https://github.com/OmenDjinn/foyer-components/releases) | no Spotify tile, playlists and song notices |
| `steam-addon` | Extensions, Official | the add-on for Millennium, ours (`steam-plugin/`) | [foyer-components](https://github.com/OmenDjinn/foyer-components/releases) | no launch options for Steam games, no questions of Steam in Foyer, no Steam friends |

A part in the Updates belongs to Foyer: it comes with it, works without a network, and cannot be removed. An official extension is in the
list also when it is not installed.

- `crates/lco-parts`: the list, the versions, downloads, checks and the way back; no window.
- `crates/lco-base/src/parts.rs`: which copy is used now. Every program of Foyer asks this.
- `crates/lco-nxe/src/live/parts.rs`: the pages, and the work beside the window.
- `crates/lco-ui/src/parts.rs`: the step at the start, and `--components`.
- `crates/lco-setup`: the setup asks the same check.
- `packaging/components/`: what is written by hand about each part. `scripts/component.sh` makes a version.

## Which copy is used

    ~/.local/share/lutris-console/components/
      components.list          the signed list, as it was last read
      state.json               what worked, what did not, what was taken back
      recorder/versions/6.2.2-5/component.json   every file with its size and SHA-256
      recorder/versions/6.2.2-5/tree/bin/...     the files
      recorder/current         a link to the version in use

No `current` means: the copy outside is used, as before there were parts. That is what came with Foyer (`~/.local/lib/lutris-console`), our
Arch package (`/usr/lib/lutris-console`), or a build of the user's own.

At every start Foyer chooses again (`Store::settle`), so that neither side can win by accident:

- The newest version that is here and fits is used. A later Foyer that brings an older copy does not replace a newer one; one that brings
  a newer copy takes over, and the one before stays as the way back.
- A build of the user's own is never replaced. Its page offers ours beside it.
- The normal `aria2c` of the distribution is no build of the user's own: Foyer works with it while there is none of ours, and ours is used as
  soon as it is there.
- The same goes for the normal `ludusavi` of the distribution, and for the one from Flathub; and for `mpv`, `ffmpeg` and `yt-dlp` of the system.
- Lutris is a case of its own: see the next section.
- A version that does not fit this Foyer or this PC any more is not used.
- Lutris and the program of the pictures are scripts, which are the same file in many versions. Outside of the parts only pacman says which
  version of ours they are; without our package, a `lutris` under `/usr` is the normal one and any other is the user's own.

### Lutris

Ours has a folder, a library and settings of its own, `~/.local/share/lutris-console/lutris`, and the name `org.lutrisconsole.Lutris` on the desktop. It shares
nothing with a Lutris of the system, and neither starts the other. Everything it runs on is the part `lutris-base`, so it needs nothing of the system;
`needs.parts` fetches the base along with it. The base is the same for many versions of Lutris, which keeps an update of Lutris small.

- It is used from the moment it has a library (`own_lutris()` in `crates/lco-base/src/parts.rs`). From then on no other Lutris takes its place, and there
  is no way back to one without a library of its own.
- Who used Foyer before gets a copy of the library it worked with, with the same numbers, once (`crates/lco-core/src/own_lutris.rs`), and goes on
  with the sync switched on. Somebody new begins with an empty one.
- Settings › Lutris has the two bridges: the sync of both libraries, which keeps in step WHICH games there are, and the global launch options, which are
  taken over once. Nothing else crosses. Both libraries are backed up before anything is written.

Lutris and Foyer's helper are one part, because the helper imports that Lutris and reads its library. The check asks the helper which Lutris it
uses, and a version whose helper finds another one is not taken. The entry "Lutris" in the menu of the desktop stays that of the system.
The program of the pictures imports the Lutris in use too, and its check runs it together with that one.

## The controller service

InputPlumber runs as root, so its program may not lie where another program of the user could change it. It is the only part that asks for the
password (`crates/lco-parts/src/root.rs` and `root.sh`):

1. The version is fetched, checked and tried in the home folder like every other one.
2. The page says what comes, then the desktop asks for the password (`pkexec`), once for each change. In a terminal `sudo` asks.
3. As root, the files are copied to `/usr/local/lib/foyer-parts/controllers/VERSION` and compared there with the checksums of the card, because the
   folder they came from is not root's.
4. `/etc/systemd/system/inputplumber.service.d/zz-foyer-part.conf` tells systemd to start that one, and the service starts again.
5. When it does not answer on the system bus within ten seconds, the one before is started again and that version is not offered any more.

Where there is a package it is never touched: without that file it is used again, and that is what "Go back to" does. When the service keeps ending later, systemd
removes the file by itself (`foyer-controllers-back.service`), also when Foyer does not run. A package as new as the part removes it too
(`foyer-inputplumber.install`).

The rules of udev, D-Bus and polkit, the unit of the service and the part for the sound of a DualSense come with the part too, in its folder `system`.
Where our Arch package is installed they are left to it. Elsewhere `root.sh` puts them into `/etc` and `/usr/local/share`, keeps a file that lay there
before, and writes down each one. Taking the service out (`lutris-console --components remove controllers`, or `leave`) puts all of it back as it was. The
same is done without Foyer by a script it leaves for that:

    sudo sh /usr/local/lib/foyer-parts/remove            # everything of Foyer that root has; "service" after it: only the controller service

It is never updated by itself, because nobody would be there for the password. A service that the user set up is left alone.

The recorder has one thing of that kind: `gsr-kms-server`, which reads the screen without a question of the desktop, needs the right `cap_sys_admin`.
`helper.sh` copies it to `/usr/local/lib/foyer-parts/recorder/bin` and gives it that right. Without it the recorder works as well; the desktop asks then
which screen it may record.

`tests/components/alone.sh` tries all of it with a real systemd in folders with Ubuntu 24.04, Fedora and Arch Linux, without touching the service of this PC.

The Steam Input fix is run by a timer of the user (`~/.config/systemd/user/steaminput-shim.*`), which leads to the version in use. Whether the timer is
on stays the user's choice: Foyer Setup switches it on for somebody new, and its switch is in Settings › Controllers › Controller settings ›
Advanced settings. Off also takes the fix out of the games it is in.

## The add-on in Steam

Steam reads it by way of Millennium, from `~/.local/share/millennium/plugins/lutris-console`, and only when it starts. So there is one copy of it on
a PC, not one beside the other (`crates/lco-parts/src/steam.rs`):

- `current` names the version that is wanted. It is copied there, and switched on in Millennium's settings, while Steam is closed: at once, when Foyer
  starts, or right before Foyer starts Steam. Until then its page says "Waits for Steam" and offers to restart it, never under a game.
- One that Foyer Setup put there before is taken over as it is. The first update keeps it aside, for the way back.
- One that was switched off in Millennium stays off until somebody asks for it on its page.
- Removing it needs a closed Steam too. It is refused while the add-on still has to put back the launch options of a game (`originals.json`).
- A new version that does not answer from inside Steam twice goes back like any other part.

What needs it is off without it: launch options of Steam games, Steam's questions in Foyer, friends and notifications, and the lighter Steam. One
answer decides, `Live::has_addon`; the rows are grey, and the first one leads to its page. What was set is kept.

`lco-steam-env`, the start program that Steam's launch options name, stays with Foyer. The add-on and that program agree on `steam-addon 1.x`.

## The web browser

The part is files (`crates/lco-web/browser`): the add-on that lets Foyer drive the browser (`ext/`), and `browser.json` with the names and places of
the program, its start options, the pages of the web browser and of YouTube, the address of a search, and the settings of a new profile. Brave Origin
itself is not in it: the system updates that.

- A set of these files is built into Foyer, so it is never missing. `lco_web::Set::current()` is the one in use.
- They are read when the browser starts. One that is open goes on with the files it began with.
- What stays in Foyer is the other side of the interface `browser 1.0`: the socket and its messages (`lco_core::browser`), how the window is found,
  and the bar over it. The options by which Foyer finds its browser (`--class`, `--user-data-dir`, ...) are its own; a set that has one is refused.
- The key in the manifest of the add-on has to stay the same: the add-on's name comes from it, and Foyer lets no other one talk to it.
- The part did its work when the add-on says hello from inside the browser. When the browser runs and the add-on says nothing for 45 seconds, that is
  a failure; after two of them a set that is new on this PC goes back.

`tests/components/browser.sh` shows that with the real Brave Origin on a hidden desktop, without a network and with a profile of its own.

## The game details

Which sites Foyer asks about a game, what it asks and how it reads the answers: IGDB, Steam, ProtonDB, Wikidata, the game papers, the store of the
Xbox and YouTube. When one of them changes, this part is made again and Foyer is not. It is a sheet (`details.json`: the hosts and
how often each may be asked, the order of the sources, the arguments of yt-dlp) and code (`crates/lco-details`: `answer(host, what, with)`).

- Both are built into Foyer, and then it all runs inside Foyer. Only a newer version of the part is a program of its own, `bin/foyer-details`. It is
  started when something is asked and ends itself a minute after the last question. It took 2.3 MB (PSS) in a test.
- The two talk in lines of JSON over its standard input and output (`crates/lco-link`), interface `details 1.0`.
- **The program opens no connection and sees no key.** It says which page it wants. Foyer asks for it, with its own list of hosts, limits and cache, and
  adds the user's IGDB keys itself, only for `https://api.igdb.com/`. The sheet can name more hosts; `https` and a rate for each are needed.
- When it does not start, ends twice, is silent for 20 seconds or says something Foyer cannot read, what is built in answers that question at once, and
  it counts as a failure (`lco_details::client`). With another version in use, what was saved from the older one is read again.
- What stays in Foyer: how the answers of several sources are put together (`lco_ext::metadata`), the filter for play times that cannot be, and all that is
  shown.

`crates/lco-details/tests/foyer.rs` shows both ends with a page on this computer: an update while Foyer runs, and a broken version. `process.rs` there
compares the answers inside and through the program, and has the ways a program can fail.

## Spotify

What hears the Spotify app and steers it is a program of its own, `foyer-spotify`. (The app itself comes from the system.) Foyer talks to it in lines
of JSON (`crates/lco-link`), interface `spotify 1.0`; it says what plays and which playlists there are, and Foyer shows that. It took 3.3 MB (PSS) in a
test and ends with Foyer.

- It comes along with Foyer (`lib/lutris-console/spotify/foyer-spotify`) and is an extension all the same. Whoever had Foyer before has it; on a new PC it
  waits until somebody wants it. `on` in `state.json` keeps that, written once at the first start (`Store::settle_on`).
- So "Install" needs no network: the program that came along is used at once. "Remove" turns it off and deletes what was downloaded.
- It is started with the address of the user's bus and nothing else of Foyer's surroundings. When it ends by itself, it is started again after 1, 5 and
  60 seconds, then not any more. A new version that ends at once twice goes back.
- Without it the tile is not there, and Settings › Sound › Spotify leads to its page.

`crates/lco-spotify/tests/player.rs` runs it with a made-up player on a bus of its own.

## The themes

NXE, Lumen and Iris are folders of files that Foyer compiles when it starts (`crates/lco-parts/src/theme.rs`):

- The version is the one in `theme.toml`, and `needs.api` is its `api`, such as `theme 1.64`. The Theme API only grows within a major number, so a theme
  fits this Foyer when it was written for its Theme API or an older one.
- Before a new version is used it is compiled for a try with `lco-theme check`, which lies beside the program. One that does not compile is not taken.
- It comes into use when Foyer starts the next time; its page offers that. Foyer goes on with the files it began with.
- When Foyer does not come up with a version that is new on this PC, the one before is used and Foyer starts again (`lco-ui/src/nxe.rs`,
  `theme_back`). A version that has worked before is not blamed: then the safe screen comes, which can go back to what came with Foyer.
- What came with Foyer stays where it is. The newer of the two is used, so a later Foyer is never held back by an older download.
- The library `themes/lco` is the contract, not a part. A theme somebody else made, and a copy of one of these, is never touched.

NXE has one more tie: Foyer's own `nxe/scene.slint` takes `Test` and `Behind` from its `components/look.slint`. Keep these two names.

`tests/components/looks.sh` shows both on a hidden desktop: an updated theme on the screen, and the way back from one that does not start.

## What fits

A version says what it needs, and Foyer offers only what fits. The page names a newer one that does not fit, with the reason.

| Need | Meaning |
|---|---|
| `api` | the interface it speaks, `recorder 1.0`. The major number must be one that this Foyer knows, the minor one at least what it needs |
| `foyer` | the first Foyer it works with. Seldom needed: `api` says it better |
| `parts` | another part, in this version or a later one |
| `system` | glibc, libraries, programs (`fusermount3`), and for the recorder which protocols of `gsr-kms-server` it speaks |

A version can have several builds for systems with other libraries; the first one that fits is fetched. None needs that
today: what differs between systems is built into the program, and it is built on an old system.

Something in the needs that this Foyer does not know counts as "does not fit".

When Foyer has to change together with a part, the interface gets a new major number. A Foyer that speaks both can be updated first or last; the
old Foyer keeps the last version for the old interface. So neither ever waits for the other.

## A download

1. The list is read: once a day while "Check every day" is on, or when somebody asks. It is signed (Ed25519), and only a list with the
   signature of a key in `list.rs` counts. An older list than the one that is known is refused.
2. The package is fetched, over https only, and its size and SHA-256 are compared with the list. An interrupted download goes on where it stopped.
3. It is unpacked beside the others, every file is compared with the card in it, and the program is started once with `--version`.
4. Only then the link is changed, in one step. What runs goes on with the version it was started with.

A failure at any point leaves everything as it was. While a game runs nothing is fetched and nothing is exchanged; it goes on afterwards. A part
that is at work itself waits too: SCSKiller while it prepares shaders, Ludusavi while it copies saves or its window is
open, Lutris while its window or a game of it is open.

## Removing an extension

What it put elsewhere on the PC goes first, by its own means (`leave` in `job.rs`): SCSKiller takes its recorder out of the folders of the games
and out of the settings of Vulkan. When that is not possible, because a game holds a file, nothing is removed and the page says so. A copy that
Foyer Setup put into the home folder in earlier versions goes with it. What the user set, recorded and prepared stays.

## The way back

- A new version is on trial. It is taken back by itself when it does not start, or when it failed twice; Foyer says so, and the page says why.
  That version is not offered again. Once it did its work, the trial is over: the recorder recorded, a download ended well.
- What had failed for want of the part begins again then: the recording of the game that runs, and the downloads that no engine took.
- "Go back to" on its page uses the one before, until there is another new one. "Use 6.2.2-5 again" is the way forward again.
- "Use the parts that came with Foyer" in the Updates sets all updates of core parts aside. The safe screen has the same row, for a Foyer that does not start.
- Ludusavi's settings are a file of its own, and a newer version may write what an older one cannot read (`settings.rs`). A copy is kept with
  every version; one that is taken back gets its own again when it cannot read the file, and the newer file stays beside it.
- Of the library of Lutris (`pga.db`) a copy is kept with every version too. It is never put back by itself: that would forget what was
  played since. An older Lutris reads the library of a newer one.
- A version can be called back in the list (`block`); then no Foyer uses it from the next look on.

## From a terminal

    lutris-console --components                 all parts, and what is new
    lutris-console --components look            read the list now
    lutris-console --components check           is each there, and the right one?
    lutris-console --components install NAME... or: update [NAME], back NAME, remove NAME, own NAME, reset
    lutris-console --components details         the text of "Copy details"
    lutris-console --components leave           all of them go, with what they put elsewhere: before Foyer is removed (docs/remove.md)

## Settings in config.toml

    component_auto = false       # Foyer and its parts are updated without a question: fetched once a day, never during a game
    component_from = ""          # "" = our project on GitHub; else an https address or a folder of this PC that holds the list
    component_key = ""           # the public key for `component_from`; a list from elsewhere is never read with our key
    component_test_list = false  # read components-test.list: versions that are tried before all get them

## Publishing

Nothing here publishes by itself, and nothing is published without the OK of the owner. The secret half of the key lies outside of every
repository, on one PC and in one backup. Whoever has it can give every Foyer a program to run.

A new Foyer carries the versions of that day: `scripts/component.sh image` puts the packed files into the folder the AppImage is built from
([its page](../packaging/appimage/README.md), "Building it"). They have to be the published files themselves, so that a Foyer which reads the list knows
them again.

Once:

    scripts/component.sh key ~/.config/foyer-release/components.key     # prints the public half; it goes into KEYS in list.rs

"Immutable releases" is switched on in the repository first, so that a file that was published can never be exchanged. The repository needs a first
commit (`packaging/components/repository/README.md` and the `LICENSE` of Foyer): a release without one has nothing to put its tag on.

The first time all parts go out together, and whenever several do, the list comes last. It must not name a file that is not there yet:

    scripts/component.sh publish ID VERSION DIR LISTS/components.json --alone      # for each part
    scripts/component.sh publish-list LISTS/components.json                        # when all of them are up

Who packs does not need the secret key: with a made-up one (`key`) the list is put together and tried, and the owner signs it at the end with
`scripts/component.sh sign LISTS/components.json ~/.config/foyer-release/components.key`.

The new Foyer itself goes out after that, so that it finds the list on its first look.

### What is built in Ubuntu (the base of Lutris, the recorder, the controller service, mpv)

These run on every distribution with glibc 2.38, so they are built on Ubuntu 24.04, in the folder or container the AppImage is built in:

    packaging/components/lutris-base.sh OUT          # as root in there; lutris-base.libs is the list of what is taken
    packaging/components/recorder.sh SOURCE VULKAN OUT   # with an ffmpeg and the libraries that needs, at fixed versions
    packaging/components/controllers.sh SOURCE OUT
    packaging/components/mpv.sh OUT                     # mpv.sources: every archive it is built from, with its checksum
    packaging/components/yt-dlp.sh OUT                  # yt-dlp.sources: the program of its makers, and QuickJS
    scripts/component.sh pack recorder OUT --out DIR --url https://github.com/OmenDjinn/foyer-components/releases/download/recorder-6.2.2-6

SOURCE is the commit of the fork without its history (`git archive`). Each script says at its top what it needs. Before they go out, each is tried in
bare systems: `tests/components/alone.sh CONTROLLERS.zip RECORDER.zip ROOT...`.

The base gets a new version when Ubuntu fixes a fault in a library that reaches the internet (WebKitGTK, GnuTLS, OpenSSL, Python), as a distribution would do
it: run the script again, raise `version` in `packaging/components/lutris-base.json`, pack it. Lutris itself stays as it is.

### yt-dlp, and mpv

YouTube changes its pages every few weeks, and yt-dlp follows. A new one needs no build of a program of ours:

1. In `packaging/components/yt-dlp.sources`, write the new date into the two lines of yt-dlp, with the checksums of `SHA2-256SUMS` of its release. When its
   release notes name another `yt-dlp-ejs`, change those lines, too (`package-lock.json` there names the versions of `meriyah` and `astring`).
2. Write the date into `version`, `source` and `notes` of `packaging/components/yt-dlp.json`.
3. In the Ubuntu 24.04: `packaging/components/yt-dlp.sh OUT`. It leaves OUT and `OUT.sources`.
4. `scripts/component.sh pack yt-dlp OUT --out DIR --url https://github.com/OmenDjinn/foyer-components/releases/download/yt-dlp-VERSION`, and its source:
   `FOYER_YT_DLP_SOURCES=OUT.sources scripts/source-archives.py DIR yt-dlp`.
5. Fetch a trailer with it before it goes out. The rest is as for every part, below.

`mpv` goes the same way with `mpv.sources`, `mpv.json`, `mpv.sh` and `FOYER_MPV_SOURCES`. FFmpeg's security releases are the reason for most new versions: the number
behind the dash goes up when mpv itself stays. The program `bin/foyer-mpv` only loads everything and says the versions: Foyer itself opens `lib/libmpv.so.2`.

yt-dlp runs on the Python of `lutris-base` and has `ffmpeg` of the part `mpv` cut the pieces. Without the first it takes the Python of the system, which has to be
3.11 or newer.

### A program of an Arch package (Ludusavi as the example)

1. Commit the change in the fork and push it: the licence (GPL) asks for the source of exactly this build.
2. Raise `pkgrel` (our change) or `pkgver` (a new version of the project) and `_commit` in `packaging/arch/foyer-ludusavi/PKGBUILD`, and build it
   with `packaging/arch/build.sh`.
3. Write `version`, `notes`, `needs` and `source` in `packaging/components/ludusavi.json`. The version is that of the package.
4. Make the package and the entry, with the address it will have:

       scripts/component.sh pack ludusavi OUT/foyer-ludusavi-0.32.2-1-x86_64.pkg.tar.zst --out DIR \
         --url https://github.com/OmenDjinn/foyer-components/releases/download/ludusavi-0.32.2-1

5. Put it on the test list and try it here (`component_test_list = true`), with Foyer as it is out there and as it is here:

       scripts/component.sh list DIR/ludusavi-0.32.2-1.json LISTS/components.json --key KEY --test

6. The same without `--test`, then `scripts/component.sh publish ludusavi 0.32.2-1 DIR LISTS/components.json`. It compares the files with the list
   and prints the commands. The release holds the package, the source archive with `FOYER-CHANGES.md`, and `components.list`. The archive is made by

       scripts/source-archives.py DIR ludusavi      # FOYER_LUDUSAVI_CLONE names the clone

   and `publish` stops without it: the page in Foyer leads to it, and the licence asks for it. It has no history, so nothing in a commit's head goes out.

### aria2-next

The same with `downloads`, `packaging/arch/foyer-aria2` and `packaging/components/downloads.json`. The program is built on Ubuntu 24.04, in the
container the AppImage is built in, so that one file serves every system; the package is then made of it. `/build` is a folder both see:

    git -C THE_CLONE archive --prefix=aria2-next/ COMMIT | tar -x -C BUILD
    cp packaging/components/aria2-next.sh BUILD                              # then, in the container:
    bash /build/aria2-next.sh /build/aria2-next /build/out COMMIT
    FOYER_ARIA2_BUILT=BUILD/out FOYER_ARIA2_CLONE=THE_CLONE packaging/arch/build.sh OUT foyer-aria2
    scripts/component.sh pack downloads OUT/pkgs/foyer-aria2-3.1.5-1-x86_64.pkg.tar.zst \
      --out DIR --url https://github.com/OmenDjinn/foyer-components/releases/download/downloads-3.1.5-1

Our commits are in no public branch: the source goes with the release as an archive (`scripts/source-archives.py`), which has no history.

Up to 1.37.0 the part was aria2 (`downloads 1.0`). aria2-next has the same calls but another way to remember what is there: a database in
its `state-dir` instead of notes beside the file, and the file has its full length from the start. So it speaks `downloads 2.0`, and a Foyer
that knows only 1.0 is never given it: it would call a half done file finished. This Foyer knows both, and takes unfinished files of the old
engine over (`crates/lco-services/src/downloads/left.rs`). The way back to 1.37.0 begins unfinished files again.

### SCSKiller

The package is the image that `packaging/appimage/scskiller-image.sh` makes, in the place of an Arch package:

    scripts/component.sh pack scskiller OUT/SCSKiller-x86_64.AppImage --out DIR \
      --url https://github.com/OmenDjinn/foyer-components/releases/download/scskiller-1.4.10-2

The number behind the dash is ours: it goes up with every image we make of the same version. Oodle is never in it; SCSKiller fetches that itself.

SCSKiller updates itself from its makers' releases, which would replace our build. It does not when a file `.scskiller-package`, its first line
the name of who updates it, lies beside the program inside its AppImage (`usr/bin/`). `scskiller-image.sh` adds it, with the note that it is a
changed build, and `pack` refuses an image without it.

### Lutris, and the pictures of the games

As Ludusavi, with `lutris`, `packaging/arch/foyer-lutris` and `packaging/components/lutris.json`; and `pictures`,
`packaging/arch/foyer-steamgrid` and `packaging/components/pictures.json`. The packages are the same for every PC (`-any.pkg.tar.zst`).

`pack lutris` puts `helper/` of this repository beside Lutris. So a change of the helper alone is a new version of the part as well: raise
`pkgrel` of the package. The source archive holds the helper too. It also writes the folder, the name and the dark look of ours into
`lutris/build_profile.py`, and adds umu: the package for Arch Linux is a Lutris like any other, the part is the one that stands beside it.

### The controller service, and the Steam Input fix

The service is built in Ubuntu (above), with the rules and the unit of `packaging/arch/foyer-inputplumber`, and is always released together with that
package in the same version. The fix is made as Ludusavi, with `steaminput`, `packaging/arch/foyer-steaminput` and
`packaging/components/steaminput.json`. Try the service beside the package in a copy of the system first:

    tests/components/service.sh target/release/lutris-console OUT/foyer-inputplumber-VERSION-x86_64.pkg.tar.zst

### The web browser

Raise `version` in `crates/lco-web/browser/browser.json` and in `packaging/components/browser.json`, and

    scripts/component.sh pack browser crates/lco-web/browser --out OUT --url https://github.com/OmenDjinn/foyer-components/releases/download/browser-VERSION

A new message between the add-on and Foyer needs a Foyer that knows it: raise `interface` in `browser.json`, `api` in the sheet and `INTERFACE` in
`crates/lco-web/src/lib.rs`.

### The game details

Raise `version` in `crates/lco-details/details.json` and in `packaging/components/details.json`, build the program for others and pack it:

    scripts/component.sh program lco-details
    scripts/component.sh pack details target/components/build/release/foyer-details --out OUT --url https://github.com/OmenDjinn/foyer-components/releases/download/details-VERSION

`cargo test -p lco-details -p lco-media` first. A change that only the sheet needs is a new version of the whole part all the same. Something new that Foyer
has to do for it (another way to ask, another field) needs a Foyer that knows it: raise `interface` in the sheet, `api` in `packaging/components` and
`INTERFACE` in `crates/lco-details/src/lib.rs`. **No key ever goes into it.**

### Spotify

Raise `VERSION` in `crates/lco-spotify/src/lib.rs` and `version` in `packaging/components/spotify.json` (`pack` compares them), and

    scripts/component.sh program lco-spotify
    scripts/component.sh pack spotify target/components/build/release/foyer-spotify --out OUT --url https://github.com/OmenDjinn/foyer-components/releases/download/spotify-VERSION

The next Foyer brings the same version along. Something new between the two needs a Foyer that knows it: raise `INTERFACE` there and `api` in the sheet.

### A theme

Raise `version` in its `theme.toml`, write `packaging/components/NAME.json` (the same `version`, and `needs.api` as `api` there), and

    scripts/component.sh pack lumen themes/lumen --out OUT --url https://github.com/OmenDjinn/foyer-components/releases/download/lumen-VERSION

For NXE the folder is `nxe/nxe`. If it uses something new of the Theme API, a Foyer with that has to be out first.

### The Steam add-on

Its files are in this repository, so there is nothing to build: raise the version in `steam-plugin/lutris-console/plugin.json` and `backend/main.lua`
(a test holds them together), write `packaging/components/steam-addon.json`, and

    scripts/component.sh pack steam-addon steam-plugin/lutris-console --out OUT --url https://github.com/OmenDjinn/foyer-components/releases/download/steam-addon-VERSION

The rest is as for the recorder. It has to work with every Foyer that is still in use: `state.json` and `answer.json` keep what they have.

### A program with a project of its own (PresentMon)

The same, with its tag `v0.3.0` in `presentmon-linux`. The list alone goes to `foyer-components`. The file is added to that release while it is
still a draft: once "Immutable releases" is on there too, a published one takes no more files.

### When something was wrong

    scripts/component.sh block recorder 6.2.2-5 "clips have no sound" LISTS/components.json --key KEY

and publish the list. Then make a new version. A version that was published is never changed.

### Is there something new upstream?

    scripts/component.sh upstream

## Adding a part

One entry in `KNOWN` (`parts.rs`), where its copies outside lie (`outside.rs`), what else points to it (`links.rs`), how it is asked for its
version (`check.rs`), what the setup and the page say, `packaging/components/<id>.json` with a line in `upstream`, and `tree_of` in
`scripts/component.sh`. Then the code that starts it asks `lco_base::parts::file(id, path)` first, and tells `parts_worked` and `parts_failed`.
Its licence and its source are in `docs/third-party.md` and `docs/sources.md`.

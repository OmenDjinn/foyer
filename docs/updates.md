# Updates from within Foyer

Foyer looks for a newer version of itself, downloads it, puts it in at a restart, and can go back to the
version before. It works the way PS5 Upload and Lantern Engine do it (`research/update-options.md`): a small
index file and a package on GitHub Releases, a question once per version, and a page in the settings.

- `crates/lco-update`: everything that touches the network and the files; no window.
- `crates/lco-ui/src/update.rs`: the step at the start of the program.
- `crates/lco-nxe/src/live/updates.rs`: the page and the question.
- `scripts/release.sh`: makes a release.

Since Theme API 1.64 there is one page for Foyer and all its parts (`Updates`, `crates/lco-nxe/src/live/update_page.rs`; its words are in
`update_page_words.rs`): one button updates everything, and the news stand beside it. When Foyer itself has a newer version the button
fetches that, and the parts that are newer come with it or follow after the restart; else it puts in the parts. "Later" leaves the
page, and Foyer does not ask at Home about this version again. "Update by itself" is `component_auto` and covers Foyer too: it is fetched, and goes in at the next start.

"Versions and repair" on that page leads to the list behind it: `Forms` page `updates`, with Foyer in the first row (`updates-foyer`) and below
it the parts that have versions of their own (`docs/components.md`). A theme without the page shows that list at once. The question at Home
is `Dialog` id `update`.

## What can be updated

| Copy | How it is known | What Foyer does |
|---|---|---|
| home | the running program is `~/.local/bin/lutris-console`, a plain file, and the install manifest lists it | everything below |
| AppImage | `AppRun` names the file it runs from, that is an AppImage and a plain file, and its folder can be written to | the same with one file, see "An AppImage" |
| package | the program lies in `/usr/bin` or `/usr/local/bin` | the page says that a newer version is out |
| other | anything else: a build folder, an AppImage in a folder that cannot be written to | the same |

Only the first two ask or change anything, and only when they hold the app lock and are not a test run.

Not part of an update: a part that was updated on its own and is newer than the copy in this version (`docs/components.md`);
the official extensions, which have versions of their own as well; what lies in the system and needs the password (the controller
service and the recorder's helper), which Settings › Updates offers; the browser (a PC that still has the
regular Brave is asked at Home, and a terminal window puts Brave Origin in its place: `crates/lco-core/src/apps/swap.rs`),
and the two links `amethyst` and
`msvc-runtime`. Never touched: anything of the user's (`state.db`, `backups/`, `nxe/`,
`extensions/`, settings).

## The index and the package

`latest.json`, at most 64 KB:

```json
{ "format": 1, "version": "0.2.0", "time": 1798985100, "notes": "What is new, plain text",
  "db": 5,
  "files": { "home-x86_64": { "url": "https://github.com/OmenDjinn/foyer/releases/download/v0.2.0/Foyer-0.2.0-x86_64.zip",
                              "size": 97000000, "unpacked": 200000000, "sha256": "..." },
             "image-x86_64": { "url": ".../Foyer-0.2.0-x86_64.AppImage",
                               "size": 183000000, "unpacked": 183000000, "sha256": "..." } } }
```

`home-x86_64` is the package below, `image-x86_64` the AppImage as it is. `db` is the `state.db` schema the version writes;
the package also says it, an AppImage cannot be asked. A copy for which there is no entry is told that the version is
"not for this kind of PC".

Read from `https://github.com/OmenDjinn/foyer/releases/latest/download/latest.json`, or from what `update_from`
in `config.toml` names: another https address, or a folder of this PC that holds `latest.json` and the package (a
release that was made here and is not published). The url of a package is on the server of the index, or relative
to it; from a folder only its file name counts. Redirects are followed, only to https. Plain `http` is taken for
this PC itself (`127.0.0.1`, `localhost`), for tests, without redirects or a proxy. Nothing about the user, the PC
or the installed version is sent.

The package is a zip of `release.json` and `tree/`, which mirrors `~/.local`:

    release.json                      version, time, notes, the state.db schema, and every file with sha256 and size
    tree/bin/lutris-console, lco-theme, lco-steam-env
    tree/lib/lutris-console/{gsr,aria2c}/...
    tree/share/lutris-console/{shipped-themes,shipped-nxe,shipped-extensions,helper}/...
    tree/share/applications/org.lutrisconsole.*.desktop
    tree/share/icons/hicolor/.../org.lutrisconsole.*

Only paths of this shape are taken (`place.rs`, asked again at every use). A package with any other path, a link, a
file that is not listed, or a listed file that is missing or different is refused whole. `share` goes to
`$XDG_DATA_HOME` when that is set.

## When it looks, and when it asks

20 s after the start and then every minute it asks itself whether a look is due: a day after the last good one,
15 minutes after a failed one, never while a game runs or starts. `update_look = false` (the switch "Check every day")
turns that off. With another address in `update_from` it begins anew: what was seen at the old one is forgotten, and a
look is due. "Check for updates" is there whenever the page has no newer version to download, and works during a game
too. A look downloads the index and nothing else.

A newer version (semver precedence; build metadata does not count, and a test version is only offered to somebody who
runs one) is asked about once: at Home, nothing open, the console in front, no game, and the last input between 3 and
60 seconds ago, so somebody is there. The question counts as asked once it is shown, for that version and all older
ones; whatever the answer, the page goes on offering it. It is not asked about when the installed copy was put in by
hand after that version came out (then it may well be the newer one), when another copy was installed while this one
runs, or when the user went back from it. Notices wait for the same quiet moment, on any page.

## The download

"Update to X" is remembered, so the download goes on by itself after a cut (15 minutes), a restart, or a game (it waits
while one runs), until it is done or stopped. One that begins more than an hour after the look reads the index again
first. Into `updates/<sha256>.part`, with Range. 30 s without a byte ends a try. Then: size, SHA-256, unpack into a new
set, every file against the list, a flush to the disk, and the new program is run once with `--version` and
`--helper-path` (10 s, without our test variables). Only then is it "ready". A damaged package is deleted; one that
does not run on this PC is remembered and not fetched again by itself. The recorder and aria2c are run too: they need
libraries of the PC (the recorder the FFmpeg it was built with). One that does not start here is left out of the set,
and the installed one stays.

## Sets, and the swap

    updates/state.json          what waits, the version before, the trial, the last look, what was asked
    updates/swap.json           there while a swap runs
    updates/sets/<id>/          one whole version: release.json and tree/. Never changed once it is complete
    updates/changed/<version>/  files that lay in the way and were the user's: changed since the install, or never
                                Foyer's. <version>-2 and so on when another one is there already

A set is named after what is in it. Files are copied out of a set (a reflink where the filesystem has them), never
moved, so every step can be done twice and in both directions.

The swap happens in one place: at the start of the program, right after the app lock and before anything of the
console is read. "Restart now" is therefore only a restart. Programs that run (a game, the recorder, the overlay)
keep the file they were started from.

1. The new set is checked again and its program run again. Every installed file (the manifest's, and what lies where
   the new version puts something) is copied into a set of its own, flushed. A link on the way ends it here: a
   shipped folder that leads into somebody's sources is not ours to write into.
2. `swap.json`: "copying". Each file that differs is copied beside its place, then everything is flushed. No room or a
   folder that cannot be written shows here, with nothing changed.
3. `swap.json`: "moving", flushed. From here on the swap is finished, not begun again. Each copy is renamed over
   its file, then the install manifest, the program last, so whatever stops it, there is one to start. Files under
   `share/` that are no longer shipped go, when nobody changed them; programs never go (Steam's launch options name
   `lco-steam-env`). An extension that the new version does not ship at all stays as it is: somebody may use it.
4. Everything is flushed, `state.json` names the version before and the trial, `swap.json` goes.
5. The program starts itself again, once: an environment mark keeps that start from swapping.

A start that finds `swap.json` cleans up (copying) or finishes (moving). A fault during 3 turns the swap round: the
same routine puts the set of before back. After a fault the version counts as failed and the start goes on normally;
nothing here can keep Foyer from starting. One that cannot be finished is tried again at every start, and the page says
so; only when five starts ended in the middle of it, it is left alone until somebody asks for it (`--undo-update`).
Until it is finished no set is removed. `swap.json` also carries the checksums of the install manifest before and
after: with any other one `scripts/install.sh` was here in the meantime, and the swap is dropped with everything it had
put in that the new manifest does not list. (`fuzz_tests.rs` tries all of this in random order.)

The way back is the same with the program first: the one that is known to work is the one that would finish it. A
program that only the newer version has stays then, and the install manifest goes on listing it.

`state.json` carries the checksum of the install manifest it belongs to. When that is another one,
`scripts/install.sh` was here: what waits, the trial and the version before are forgotten, and nothing is touched. The
same goes for a download that ends after that.

`scripts/install.sh` and `scripts/uninstall.sh` take files for Foyer's own when the install manifest lists them, and,
while there is a `swap.json`, also when one of the sets does.

## An AppImage

An AppImage is one file, so a version of it is a set with nothing but the program: the AppImage itself. Everything above
and below holds for it, with these differences.

- `AppRun` gives Foyer the path of the file as `LCO_APPIMAGE` and takes the AppImage's own variables away. Foyer takes this
  one out of its environment first thing (`lco_base::installed`), so no game gets it, and keeps the file open: that is how it
  knows later whether another one lies in its place.
- What the updater keeps is in `updates-appimage/<folder>/` instead of `updates/`, one folder for each AppImage, named after
  its path. So a home copy on the same PC is not touched, and an old download that is started again does not end the trial
  or the way back of the copy in `~/Applications`. An AppImage that was moved or renamed takes its folder along at its next
  start, also when it was put in the place of another one. What was kept for one that is gone is removed after 30 days, by
  the next AppImage that runs: the date of the empty file `missed` in the folder says since when it has been gone. A folder
  whose `state.json` this version cannot read stays.
- The download is moved into its set, there is nothing to unpack. It is asked `--version` the way it will be started: with
  `--appimage-extract-and-run` (and a minute of time) when the running one is not mounted, as on a PC without FUSE. There
  the AppImage runtime leaves what it unpacked in `/tmp`, about 330 MB for each version, until the PC restarts.
- The file is replaced where it lies and keeps its name. The one that runs keeps the old file until it ends.
- There is no install manifest. The size and the time of the file stand for it, so another file put there by hand ends all
  plans, and one that was only moved or renamed does not.
- After the swap not the program is started again but the new AppImage (`crates/lco-ui/src/update.rs`, `start_installed`),
  without anything the old one's runtime left open, so that its mount goes away. Any other restart, for another theme
  or for the safe screen, starts the program inside of the mount, unless somebody put another AppImage in its place. That one
  starts when it answers `--version`. One that does not (half a file, or one from a browser that may not be started yet)
  leaves the running one as it is: Foyer comes back, and cannot update itself then.
- When the file was moved while Foyer runs, the page says so, and the restart finds it: the kernel knows where an open file
  is, but not one that was deleted or moved to another disk.
- The first start of another version renews the copy of `lco-steam-env` that `--steam-addon` had made.

When a new version cannot even reach its step, `Foyer.AppImage --undo-update` puts the one before back. When that does not
start either, copy it over by hand. This says which folder belongs to which AppImage:

    grep '"file"' ~/.local/share/lutris-console/updates-appimage/*/state.json

`<id>` is the set whose `release.json` names the older version. Without `--install` the last path is that of your own file:

    cp ~/.local/share/lutris-console/updates-appimage/<folder>/sets/<id>/tree/bin/lutris-console ~/Applications/Foyer.AppImage

## The trial and the way back

The first start after an update is a trial. It ends

- **passed**: the window has drawn and 10 s are over. The notice "Foyer is now X" comes then.
- **open**: closed, restarted or left with the safe-mode buttons before that. The next start is the trial.
- **failed**: the window could not be shown, or the program ended without a word. The next start goes back to the
  version before and says so. When the PC itself was restarted in between, the version gets one more try.

A way back is never on trial, so it cannot go round in circles. The version that failed is not asked about again; the
page still offers it.

The page has "Go back to X" as long as the version before is kept (one is). It asks first. Afterwards the newer one is
the one that is kept, so one can return to it.

A newer version may have changed `state.db`; its migration keeps `state.db.bak-v<n>`. After a way back the older
program puts a database it cannot write aside as `state.db.newer-v<n>` and takes that copy. The question says which day
extensions, tags and saved filters go back to.

If a new version of a home copy cannot even reach the step at its start (its program answered twice before, so this is
unlikely), the version before is a complete copy: `updates/sets/<id>/tree/bin/lutris-console --undo-update` puts it back.
The installed program takes the same option. Neither works while Foyer runs, and neither puts a newer version in: after
a way back only the page returns to that one, on trial.

## What protects it, and what does not

The index and the package come over https from the project's own GitHub page; the package must match the index.
Whoever can publish there can publish an update. There is no signature: neither of the two models has one, and a
key only helps when it is kept away from the account that publishes. `format` is there so that one can be added later:
a Foyer that does not know the format says that it has to be installed by hand.

## Making a release

    scripts/release.sh --notes FILE [--page FILE] [--appimage FILE] [--packages DIR] [--sources DIR] [--out DIR]
                       [--url ADDRESS] [--binary PATH] [--pretend]

builds the program in a room without a home folder (bubblewrap), so that no path of the building PC gets into it,
installs it with `scripts/install.sh` into a home of its own, packs what the manifest lists, and then takes the release
the way a PC does that updates to it. It stops when something is not committed, when the version is not newer than the
last tag (raise `version` in `Cargo.toml`, then `cargo update --workspace` for `Cargo.lock`), when the recorder or
aria2c is missing, or when a file or the notes name the home folder, the source folder or the address in git, or when a
program does not start on every x86-64 processor.

`--appimage` adds the AppImage, to the files and to `latest.json`; without it no AppImage is offered that version.
`--sources` adds the source archives of the changed programs (`foyer-source-*.tar.gz`, made by
`scripts/source-archives.py DIR`; its head names the variables for the clones), and `SHA256SUMS` lists every file. The
text of the release's page is `--page` (`docs/releases/<version>.md`); the notes are `docs/releases/<version>.txt`.

It publishes nothing; it prints the commands that do, in this order: push `main` of the public repository, then the tag,
then make a draft release (`gh release create ... --verify-tag --draft`), read it on GitHub and only then publish it.
Without the tag pushed first, GitHub would tag its own old default branch. `latest.json` names the package and the
AppImage by their version, and `releases/latest/download/` always leads to the newest `latest.json`, so these three go
together.

`--packages` names the folder with the Arch packages and `components/`, the parts the AppImage was built with; the recorder and aria2c are taken out of
them, so that every download has the same ones and the source archives are of what is in it. Without it they are taken as they were
built (`LCO_GSR_BUILD`, `LCO_ARIA2_BUILD`).

GNU ld marks a program with the processor the system files it links with were built for; on a PC with packages for newer
processors (CachyOS) that is x86-64-v4, and others refuse to load it. lld leaves no such mark:

    meson setup BUILD path/to/gpu-screen-recorder --buildtype=release -Dsystemd=false -Dcapabilities=false \
      -Dnvidia_suspend_fix=false -Dc_link_args=-fuse-ld=lld -Dcpp_link_args=-fuse-ld=lld
    ninja -C BUILD gpu-screen-recorder

A program that is built here also needs at least the glibc of this PC. Where that is older, the new version does not
run; Foyer says so there and keeps the one it is.

The notes are plain text, one thing per line; Foyer shows up to 6000 characters of them. The zip also holds the licence,
the notices and a `licences` folder, for whoever opens it by hand; an update leaves them out. The zip has no Cyberpunk
mods extension: it is not part of a release.

To try a release that is not published, name its folder: `update_from = "/path/to/release-0.2.0"` in `config.toml`.

GitHub sends the files of a release from another server. Whether a download gets through that, and goes on after a cut,
is a test that needs the network: `cargo test -p lco-update --lib github -- --ignored`.

# Manual

How updates work, the settings file, where backups lie, how search and rules work, extensions and themes, and how Foyer behaves in special cases.
The [README](../README.md) has the overview and the first steps.

## Updates

Foyer updates itself and its parts: Settings › Updates. One button, **Update now**, does all of it, and beside it stands what is new (RB to read it). A new Foyer goes in when it restarts. If that one does not start properly, the version before comes back by itself. You can also go back: **Versions and repair** on that page.

- **AppImage:** the file is replaced where it lies and keeps its name, so your menu entries go on working. The folder has to be one you may write to; elsewhere Foyer only tells you that a newer version is out.
- **A copy in your home folder** (put there by `scripts/install.sh`, see [building.md](building.md)) updates the same way.
- **An Arch package** you built yourself (`packaging/arch`) is not changed. Foyer only tells you that a newer version is out.

The parts of Foyer have versions of their own: the recorder, Lutris, downloads, the pictures, controllers, the web browser, the game details and the
three themes. You need not care about them one by one: **Update now** covers them. **Versions and repair** lists each with the version that is in use and
what changed, and **Go back to** on its page uses the version before again. **Update by itself** fetches new versions once a day, never while a game
runs: parts go in at once, a new Foyer when it starts the next time. It is off at first.
The optional parts (PresentMon, SCSKiller, Save backups, Spotify, the Steam add-on) are in the Extensions tab under Official. There they are added,
updated and removed. What needs one that is not there is grey, and leads to it.

When a new version of a part does not start, or fails twice, the one before is used again and Foyer says so. When Foyer itself does not start, its
safe screen has **Use the parts that came with Foyer**.

If you close Foyer Setup before the end the first time, the next start of the AppImage opens it again on the page where
you stopped. **Open Foyer anyway** in the "Welcome back" box stops that, and so does **Open Foyer** on the last page.

To open Foyer Setup again: with Foyer kept on this PC, use **Foyer Setup** in the menu. Without that, start the Foyer file with `--setup`:

    ~/Downloads/Foyer-0.4.0-x86_64.AppImage --setup

A version that does not start at all can be taken back from a terminal. With an AppImage (name your own file, if you never
ran `--install`):

    ~/Applications/Foyer.AppImage --undo-update

With a copy in your home folder:

    ~/.local/bin/lutris-console --undo-update

Updates are not signed. More, also what to do when even that does not start: [docs/updates.md](updates.md).

## Settings file

Most settings are on the Settings page. The file is `~/.config/lutris-console/config.toml`, all keys optional:

    output   = "DP-2"      # monitor name; empty = compositor default
    lutris_bin = ""        # empty = Foyer's own Lutris; without one the first of PATH, ~/.local/bin/lutris, /usr/bin/lutris
    steam_games = true     # games that Steam has installed are in your library by themselves (Settings › Lutris)
    lutris_sync = false    # Foyer's Lutris and the one of your system hold the same games (Settings › Lutris, "Sync with system Lutris")
    preset   = "dracula"   # palette of the base theme: "dracula" or "classic"
    renderer = ""          # empty = Skia, falling back to femtovg; or "skia" / "femtovg" / "skia-software"
    glyphs   = "auto"      # button glyphs: auto (from the pad), xbox, playstation, nintendo
    show_hidden = false    # show games Lutris has hidden
    online_details = false # ask game sites for facts, pictures and news of your games (Settings › Customization › Game page › Online details). On a new PC, Foyer writes `true` here at its first start
    trailers = true        # play trailers on pages that show them
    xbox_trailers = true   # games Steam does not have may take their trailer from the Xbox store (needs online_details)
    library_sort = "name"  # name, last_played, playtime; applies to the Library only (X cycles it; Home is always by last played)
    take_focus = true      # when a game you started from the console ends, take the focus back, but only if nothing else has it (see Behaviour notes)
    clean_stale_categories = false  # off by default; when on and Lutris gives a deleted game's id to a new game, remove the old game's category links (never more than 3 ids at once)
    lutris_python = ""     # the Python that runs the game settings helper (the one Lutris runs under); empty = the one that comes with Foyer's Lutris, else /usr/bin/python3
    ui_sounds = true       # UI sounds: the console's own (open, close, accept, back, launch, favourite, toast, error) and the theme's move and scroll
    ui_sound_volume = 85   # 0 to 100; the gain is 10^((v - 100) / 40), so 85 is 0.42 and 0 is silent
    music = true           # theme music (your files in user-assets/<theme-id>/music/ come first); pauses when the console is not in front, stops while a game runs
    music_volume = 80      # 0 to 100, the same curve (80 is 0.32)
    game_themes = "own"    # the music of the game in front plays in place of the theme's: off, own (only your files in my-files/music/games) or online (also searches YouTube for every game, by name and year)
    song_notice = "always" # when a new song of the music player is said (the console's setting, the NXE look has its own): always, free (while no game runs) or never
    overlay_buttons = "guide"  # the pad button or combo that opens the in-game overlay (tap) or raises the console (hold), "+"-separated, e.g. "back+start"
    game_while_away = "pause"  # what a running game does while the guide or the console is in front of it: pause, mute or keep
    game_while_away_for = {}   # the same for single games, by the game's name
    steam_reclaim = true   # while a game runs, Steam's idle memory is moved out of RAM into compressed swap now and then (Settings › Overlay options, "Steam's memory while you play")
    steam_lean = true      # a Steam the console starts keeps less memory for itself (measured: up to 350 MB less, hardly any less during a game, when steam_reclaim moves its idle memory away anyway); its games start without that; needs the console's Steam plugin (Settings › Overlay options, "Lighter Steam")
    steam_hidden = true    # a game you hide in Steam's own library is hidden here too, and shown again when you show it there (Settings › Hidden games, "Hide what is hidden in Steam")
    steam_friends = true   # your friends on Steam: the list, the chats and their messages (Settings › Steam friends)
    steam_notices = true   # while Foyer is in front, or a game it started runs, Foyer shows what Steam would pop up, in its own look (Settings › Steam friends)
    steam_notices_off = [] # kinds that Foyer does not show: messages, people, achievements, downloads, rest; Steam keeps them in its own list (Settings › Steam friends)
    in_game_overlay = true # the guide over a game, radial menus, notices and the web browser's bar and pad keyboard; always off where the desktop cannot draw over games (Settings › Overlay options, "In-game overlay")
    home_button = "menu"   # the Home button in a game: menu (tap for the menu, hold for Home) or home (tap for Home, hold for the menu) (Settings › Overlay options, "Home button in a game")
    update_look = true     # once a day Foyer checks for a new version of itself; it asks before it downloads one (Settings › Updates, "Check every day")
    update_from = ""       # where it checks: "" = the releases of this project on GitHub, else an https address of a latest.json or a folder of this PC with a release that scripts/release.sh made; no Settings row
    component_auto = false # Foyer and its parts are updated without a question: fetched once a day, never during a game; a new Foyer goes in at the next start (Settings › Updates, "Update by itself")
    component_from = ""    # where the list of parts is read: "" = this project on GitHub, else an https address or a folder of this PC; no Settings row
    component_key = ""     # the public key of a list from component_from; no Settings row
    component_test_list = false # versions of parts that are still being tried; no Settings row (docs/components.md)
    welcome = true         # the Welcome channel of a theme that has one (NXE); its last card hides it, NXE's Settings › Customization › Dashboard shows it again
    idle_after_s = 60      # seconds without input before themes stop ambient motion (Motion.idle); 15 to 600, no Settings row
    share_recording = false # keep the last minutes of a running game, for clips (needs the patched gpu-screen-recorder)
    share_keep_minutes = 5 # 1, 3, 5, 15 or 30
    share_ring = "memory"  # where they are kept: memory (up to 5 minutes, about 1 GB) or disk (about 9 GB written an hour)
    share_quality = "high" # high (20 Mbit/s) or standard (12 Mbit/s)
    share_size = "1080"    # the most pixels of a clip: 1080, 1440 or 4k
    share_sound = "all"    # all, game or none
    share_mic = false      # the microphone goes into the recording
    share_quick_seconds = 30   # what a quick save keeps
    share_for = {}         # single games: on or off
    downloads_simultaneous = 3 # files fetched at once, 1 to 8
    downloads_speed_kbps = 0   # speed limit of all downloads, 0 = none
    nexus_adult = false    # Nexus Mods: list adult mods too
    nexus_games = {}       # written by the console: the Nexus page of a game
    nexus_last = ""        # written by the console
    nexus_downloaded = {}  # written by the console

Most keys have a row on the Settings page. `lutris_bin`, `lutris_python`, `library_sort`, `idle_after_s`, `update_from`,
`component_from`, `component_key`, `component_test_list` and the `nexus_` keys the console writes have none. The file is written atomically, 300 ms after the last change. Monitor and
Renderer apply on the next start. Comments and unknown keys are kept on save. A `config.toml` that does not parse is moved to
`config.toml.bad` (the console then starts with defaults and tells you; open the `.bad` file to see what was wrong, and fix
or delete it); an unreadable one is left alone and saving is turned off. The theme you kept is stored in `ui.toml` in the same
folder.

## Lutris

Foyer brings its own Lutris, with a library and settings of its own in `~/.local/share/lutris-console/lutris`. A Lutris you have on your system is
another program: what you change in one stays there. Settings › Lutris has what connects them, and the rest of Lutris:

- **Global launch options:** what every game starts with. **Import global launch options** takes over those of your system's Lutris; that is one copy, and later changes
  stay on the side where you make them.
- **Find Steam games by itself:** a game you install in Steam is in Foyer's library, and it leaves when you remove it in Steam.
- **Sync with system Lutris:** both libraries hold the same games. A game that comes in on one side comes in on the other, with its settings that
  once; a game you remove on one side leaves the other library too. Its files are never moved or deleted. A game that both know already, also through Steam, is
  not added twice. If many games are missing at once, nothing is removed until you have said so. Both libraries are backed up before something is written.
- **Open Lutris:** its own window, for installing games and everything else it can do.

If you used Foyer before it had its own Lutris, your library was copied once, and the sync is on.

## Backups and recovery

Backups live in `~/.local/share/lutris-console/backups/`: a dated copy of `pga.db` before the first
write of a run, a snapshot (`pga-snap.*`, the newest 20 kept) before every change that deletes
something (a category delete or merge, a restore, the id-reuse clean-up), and a copy of a game's
`.yml` before every save of its settings that changes it (10 per game, and the first one kept for
ever as "Original"). `uninstall.sh --purge --yes`
keeps this folder.

    lutris-console --check-helper [--python PATH]

checks that the Python helper is installed and imports Lutris: it prints one line (`ok helper
<version> lutris <version> python <path>`, or the cause, such as `helper file missing at ...` or `import
lutris failed: ...`) and exits 0 when the helper works, 1 when it does not and 2 for a usage
error. `lutris-console --helper-path` prints where the helper must be.

    lutris-console cats restore SNAPSHOT [--category NAME] [--yes]

puts back category links from a snapshot that are missing now (after a mistaken delete or merge,
once the 10 second Undo is over). It matches games by their identity, not by id, so a link never
lands on another game that took a deleted game's id, and it changes nothing else Lutris did since.
Without `--yes` it only prints the plan; with `--yes` it takes a snapshot first and writes the
missing links in one transaction. `favorite` and `.hidden` links come back only when
`--category` names them. Exit codes: **0** a dry run or a restore that worked, **1** refused or
failed (nothing written), **2** a usage error or a `--state-db` that is not allowed, **3**
written, but the check after the write failed (the snapshot and what was written are printed).
Copying a snapshot over `pga.db` is not a recovery path: it also undoes every game and playtime
change since and is unsafe while Lutris runs.

State the console keeps for itself (stable game keys, extension consent, queued events) is in
`~/.local/share/lutris-console/state.db`; its cache is in `~/.cache/lutris-console/`. Neither is
Lutris's data.

## Save backups

Tools › Save backups shows how the saves of your games stand. It works through [Ludusavi](https://github.com/mtkennerly/ludusavi), which knows where
thousands of games keep them. The overview says how many games are safe, how many backups there are, what they cost and when they were made; the tab
Games lists every game by how it stands. **A** on a game opens its backups: put one back, keep one for good, write a note. Before a backup is put back,
the saves of now are kept as a copy of their own, so there is a way back.

**Select** deletes the backup in front, or all of the game that are not kept for good; Foyer asks first. The saves in the game are not touched. Backups that
Ludusavi keeps in its cloud are deleted there too, unless the cloud holds something else than this computer: then its copy is left alone, and Foyer says so.

After a game Foyer backs its saves up by itself, if you leave that on. Where the backups go, how many are kept and whether they go to a cloud is in
Tools › Save backups › Settings. A second drive is the better place: backups on the drive the games are on do not help when it breaks.

### Leaving games out

Tools › Save backups › Settings › Left out of backups says what is not backed up.

- **Leave out all games from** leaves out whole stores: Steam, GOG, Epic Games, EA, Ubisoft, Amazon, Battle.net, Humble Bundle, itch.io, and also what
  runs with Wine or another runner and is from no store. These games are not backed up, not counted and not asked about. What you added to Steam by hand
  is no Steam game, it has a line of its own.
- **Back up all the same** comes up under it, for the games of those stores that you want to keep safe.
- Under **Single games** you leave out one game at a time.

It goes by where your own copy is from. A game you have from two stores is left out only when both are, whichever copy you play. On the page Save
backups all games of a store are one grey line then, under "Left out"; **A** shows them. Their older backups stay until you delete them. Not every game
has cloud saves: one that is left out and has none is not kept anywhere.

With Ludusavi Smart Sync the switches for the stores (Steam to itch.io) and their exceptions are the same as in its own window (Other, "Do not back up
games from these stores"), so they count for backups you start there too, and for games that are not in your library. Wine, other runners and games added
to Steam by hand are known to Foyer only. Another Ludusavi has no such switch: then only Foyer goes by all of it.

### Which Ludusavi, and smart sync

The extension Save backups is our own version of Ludusavi, **Ludusavi Smart Sync**. Add it in the Extensions tab, or in Foyer Setup. Foyer uses that one for all
your games as soon as it is there. Smart sync keeps the backups of your games the same on several PCs, through your own cloud, in both directions; when
both sides have changed, it asks you. You start it in Ludusavi's own window: Tools › Save backups › Settings › Open Ludusavi, then Other, Cloud. On the other PC
you then put the newest backup back, like any other. It needs `rclone` from your distribution.

- Smart sync and the cloud take only the backups that are kept **Where Ludusavi keeps its own**: Tools › Save backups › Settings › Where and how many › Keep them
  in. Its window shows the same ones. On a PC that never had backups Foyer starts with that place. Where it kept them in another one, it goes on there until
  you choose this one. Backups made before stay where they are.
- What you had set in the normal Ludusavi or in the Flatpak goes on: folders, games you left out, games you added, the cloud. If both had settings, the
  ones that are really in use go on, with what you set on Foyer's pages and the games and folders you had added in the others, which are not deleted.
- Close Ludusavi's window before you change something of Ludusavi's on Foyer's pages: the window writes all its settings again.
- Without our version Foyer works with the Ludusavi you have, the distribution's or the one from Flathub. That one has no smart sync.

Foyer looks for saves in the folders Lutris knows and in Steam's own. It uses your Ludusavi settings and never changes them for that.

## Hidden games

**Hide game** in a game's menu takes it off every list. It is never shown as the game played last, or among those played lately. Settings › Hidden games
leads to them; the options of a hidden game (**Start**) begin with **Unhide game**. While you play a hidden game it is named like any other, because you have to be able to go
back to it. Its captures stay on the Captures page.

A game you hide in Steam's own library is hidden here as well, and shown again when you show it there. Only installed games come into it. One that you show
again here stays shown, whatever Steam says. The switch "Hide what is hidden in Steam" is on the same page.

## Games with more than one way to start

Some Steam games can start in more than one way: regular or in VR, with another graphics interface, with an editor. Steam asks which one every time, and
Foyer shows that question itself, so it can be answered with the controller. **X** ticks "Always use this option": the game then starts this way without
asking. **B** calls the start off.

To change it later, open the game's menu (**Start**) and go to More options › **Start with...**. "Ask every time" brings the question back. It is Steam's
own setting: what you choose here counts when you start the game in Steam, and the other way round. The row is there once Foyer has seen how the game can
start, which is after its first start or the second time you open its menu while Steam runs.

This needs the Steam add-on, version 0.2.0 or newer. With an older one, or without it, Steam's own window asks, as before. The add-on is in the
Extensions tab under Official: a newer version is offered there, and Steam starts again for it when you say so.

## Friends on Steam

Foyer has your friends on Steam: who is there, what they play, and your messages with them. It works while Steam runs, over a game too.

- **Where they are.** In NXE a row of Home, and Friends in the guide, which has the messages too and says when there are new ones. In Lumen a control in the bar of the guide, and the card Friends under
  Welcome. In Iris Friend list on your user page, and Friends in the guide.
- **Reading and writing.** **A** on a friend opens the chat, and **A** again the keyboard. Your message goes out when you choose Send. A chat counts as
  read when you open it, and Foyer sends nothing by itself.
- **Inviting.** While a game from Steam runs, **X** on a friend, or in the chat with them, asks them in. "Invite to your game" is for a friend who has the
  game too: they join from their own PC. "Play together on your PC" is Steam's Remote Play Together: Steam sends them your game over the internet, and they
  do not need it. Only the ways the game has are there, and some games let friends in only once you play online. You see who was asked, and the same card
  takes an invitation to your PC back or ends the playing together. While a friend plays along, Foyer does not pause the game when you leave it.
- **Joining.** **Y** on a friend takes you into their game, if it lets you in or they asked you. A game of your library starts as it always does, with its page
  and **B** to call it off, but Steam starts it in place of Lutris: this time does not count in Lutris, and what Lutris does before a start is left out.
- **Start** on a friend, on Foyer's own friends page, has the rest: the same invitations, the chat in Steam's own window for voice and pictures, and how others see you.
  Someone who wants to be your friend is under Requests: **A** accepts, **X** says no.

**Steam's notifications.** While Foyer is in front, or a game you started in it runs, Steam's own pop-ups do not appear. Foyer shows them in its own look:
messages, invitations, friends who come online, achievements, gifts, trades and problems with cloud saves. Press the guide button while a message stands
there, and its chat opens. Sales and news make no notification. All of them stay in Steam's own list. On the desktop Steam shows its pop-ups as always, and
when Foyer ends they are back within seconds.

Which kinds are shown is in Settings › Steam friends, and so is the switch for all of it. Your settings in Steam count too: what Steam would not pop up,
Foyer does not show either.

This needs the Steam add-on, version 0.3.0 or newer, and 0.4.0 to invite friends. With an older one, or without it, the page says so and leads to the add-on in the Extensions tab. Foyer reads
your friends from the Steam on this PC and gives them to nobody. Their pictures come from Steam's own server and are kept in
`~/.local/share/lutris-console/friends`.

## Search and rules

Library search ignores letter case and does not handle accents. The rules of smart
playlists and filters compare text with one fold function (Unicode normalisation and full case
folding), so a rule "name contains straße" finds "STRASSE" and search does not. `is`, `is one of`
on a game's name, runner and platform compare the text exactly as Lutris stores it; the rule
editor offers only "contains" and "starts with" for names. A game whose value is unknown does
not match a rule on that field, also inside "none of" (the editor's hint says so; add "is
unknown" to include such games); a game with no tags or categories counts as known empty.
"Never played" and "not played recently" skip Steam games, because the console does not read
Steam's own playtime yet, and say how many. Example rules: `docs/rules-examples.md`.

## Extensions and themes

An extension is a folder with an `extension.toml` and, for code, a program in any language that
talks JSON-RPC over stdin/stdout. Put it in `~/.local/share/lutris-console/extensions/<id>/` (or
`lco-ext install` from a build tree; it is safe while the console runs, which notices the new folder within 10 s; `lco-ext` is not installed by `install.sh`), then open Extensions (the tile in the row Tools): A turns it on (the first time a permission screen
asks, Cancel is the default), X opens its settings, Start (F10 on the keyboard) removes it, Select (F4) rescans. Secret settings (API keys) go into the
system keyring (Secret Service, KWallet); with no keyring running the extension's settings page offers
"Store keys in a private file" (off by default), and until one of the two works an extension that needs a key stays on "needs setup". In this version
an extension can manage the mods of a game (kind `mods`): it fills the Mods part of the game's page and has a page of its own, with Nexus Mods
through your key and Foyer's download queue. What else the protocol has is not shown yet, see below. Start at
`docs/extensions/README.md`; the example is `extensions/examples/hello-mods`.

Extensions run in a bubblewrap sandbox when `bwrap` works (`LCO_EXT_SANDBOX=off` turns it off; there is no settings switch yet). Without `bwrap` they run as normal programs and the permission screen says so. Programs an extension starts through `host.exec` are never sandboxed. `lco-ext run` starts an extension as you, not in a sandbox, and asks first (`--yes` skips). Consent is bound to the whole manifest and, for a folder in your extensions folder, to every file in it: updating an extension that changes any file asks again, and every user extension asked once more when this consent format (v3, which hashes every byte of up to 20,000 files and 512 MiB) arrived. Extensions have no network of their own: the sandbox has an empty network, and the only way out is `host.http`, limited to the names the permission screen showed. The consent, removal, command-setting, open-link and run-command questions are drawn by the console's own window, not by the theme, and only keys that window receives answer them (a theme cannot press a key); **Working:** the kind `mods`, the settings page with its buttons, the events `downloads.done`, `settings.changed` and `app.stopping`, and the folder poll (10 s). **In the protocol, but not used by the console yet:** fields, badges and achievements of a game, entries in a game's menu, library sources, panels other than the mods page, the events about games, `app.started`, `host.toast` and `host.ui.prompt`.

**Themes.** NXE, Lumen and Iris come with Foyer. A new Foyer begins with Lumen; who used Foyer before keeps their look. Change from one to the other under Settings › Customization › Theme, or on the Themes page (in
NXE behind the Themes tile of Home, there one step to the right; in Lumen and Iris the card Themes under Welcome). Foyer starts again behind a screen of the other one, which takes a second or two, and keeps it. Lumen (`themes/lumen/`, Theme API 1.59) has its own sounds, its own quiet music and
settings of its own (Settings › Customization › Dashboard, and Settings › Accessibility); its pictures, icons, sounds and music are made by
`scripts/make-lumen-*.py`; only the typeface, Noto Sans, comes from elsewhere (`themes/lumen/NOTICE.md`). Iris (`themes/iris/`, Theme API 1.59) is a plain
look on white with large square games, round buttons below and its own sounds; it has no music. **Dark mode** makes it black: the first switch
in Settings › Customization › Dashboard, and a button on the Themes page. Its pictures, signs and sounds are
made by `scripts/make-iris-*.py` (`themes/iris/NOTICE.md`). A theme is a folder of Slint files with a `theme.toml`; your own go in
`~/.local/share/lutris-console/themes/<id>/` and appear on the Themes page. A broken theme is refused with the reason, and the
console falls back to NXE. Start at [docs/themes/README.md](themes/README.md). The API reference
[docs/themes/api-reference.md](themes/api-reference.md) is generated from `themes/lco/api.slint`. The `lco-theme` tool
checks a theme (`./Foyer-0.4.0-x86_64.AppImage --theme-tool` runs it from the AppImage).

**Startup intro.** A video of your own can play before Foyer comes up. Settings › Customization › Startup intro › **Open the intro
folder** opens the folder on your desktop (`~/.local/share/lutris-console/nxe/intros/`, the same for every look). Put videos into it: mp4, webm,
mkv, mov, m4v, avi or ogv, five minutes at most. They show up on the page by themselves. Then choose **One I choose** or **Shuffle my intros**.
To remove one, take its file out of the folder. Foyer writes only into `.made` there, never into your files. Foyer comes with no intros, and
its store of them is gone since 0.4.0. What you downloaded from it stays, each in a folder of its own.

**Pictures in Lumen.** The rows have square covers, and the game in front shows its portrait cover beside the time played. Start on a game ›
More options › SteamGrid… › Browse pictures has all four to choose from: the wide picture, the name, the square cover and the portrait
cover. X there goes back to the one Foyer finds by itself: for the portrait, the one that looks like the square you chose, else the best
rated one. What you choose is chosen for Lumen only. The backdrop of the page Welcome is under Settings › Customization › Dashboard ›
Backdrop of Welcome; Start on that page changes it too.

## Behaviour notes

- Pad input drives the console only while its window is the active window. With a game in
  front, every pad event except Guide and hot-plug is dropped, so playing never moves the
  selection or presses Play. Keyboard input is unaffected.
- When a game you started from the console ends, the console asks for the focus back once,
  and once more 650 ms later if it still has none. It takes it only if nothing else has the
  focus: no active window, the desktop or a dock, its own window, or a window of the ended
  game's own processes. If another window is active (a browser you are typing in) the console
  only flashes its taskbar entry. If you pressed a key in the console since the game started, or
  "Take focus" is off, it does nothing. Guide always brings it forward.
- The Running state is anchored on the Lutris wrapper process (`LUTRIS_GAME_UUID` and its
  descendants). A game that leaves the wrapper (a launcher that exits and starts the game
  elsewhere) shows as ended, and a game not started through the Lutris wrapper is not seen.
- Games are launched with `lutris lutris:rungameid/<id>` with the console's own `SLINT_*`,
  `LCO_*`, `WINIT_*` variables (and Steam's `Steam*`/`STEAM_COMPAT_*` ids, if the console was
  started by Steam) removed. Your own `SDL_*` variables are passed on.
- Steam can come forward when you press the Guide button. If you want the button for Foyer alone, turn off "Guide button focuses
  Steam" in Steam, Settings, Controller.
- The library reloads on a worker thread when `pga.db` changes; the UI never waits for it.
- Test mode (`LCO_TEST_MODE=1`, `LGUI_FIXTURE`): power and window activation are
  fakes (the real backend is never constructed), and Stop and database writes only touch fixture games.
  Test mode refuses to launch any game with an id below 900000.

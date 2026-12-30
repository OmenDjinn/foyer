# In-game overlay: the guide (v4) and the style API (v3 fallback)

`lutris-console --overlay` draws the in-game menu over the game in front (any game, Wayland, HDR on
or off). Since v4 it draws **a theme's own guide**, the same `GuideView` the console shows on the
Home button, so the menu in a game looks like the menu outside one. The overlay process owns the
logic; the theme only draws it. The older v3 style file (below) is the documented fallback, used
when the guide cannot be compiled.

**Whose guide.** That of the theme the console shows, when its `theme.toml` has an `[overlay] file`; every other theme
has NXE's over its games (since Theme API 1.49; before that it was NXE's for all of them). The console starts the
overlay with that file, and the overlay draws the guide of the folder the file is in. "The theme" in this document is
that one. By hand: `lutris-console --overlay --style PATH`.

## v4: the shared GuideView

### Which file is drawn

The console starts the overlay with `--style PATH --lib PATH` (`crates/lco-nxe/src/live/overlay.rs`, `overlay_args`). `--style`
is the file `[overlay] file` of the theme that is up, when it has one and the file exists in its folder, and NXE's
otherwise, so a theme without a guide of its own has NXE's over its games. `--lib` is the library the console itself runs
the theme with (`@lco`); without it the overlay looks for the library beside the theme (`../lib/lco`, `lib/lco`, `../lco`).
The style file is not what is drawn first: the overlay uses it to find the theme folder (the nearest folder at or above it that has a `theme.toml`)
and compiles the file `guide/guide-view.slint` of that folder, through a wrapper it generates itself (`OverlayGuide`,
`crates/lco-overlay/src/style.rs`). The wrapper is a transparent window around `GuideView` and `PageRow` from
`@nxe/guide/guide-view.slint`. What stands around the guide (the dim, the question before stopping, the keyboard, the
notices) it draws itself with more files of the theme, so a theme needs these as well: `components/calm.slint`,
`keyboard.slint`, `look.slint`, `overlay.slint`, `quit-ask.slint` and `text.slint`, and `screens/toast.slint`. They and
every file they import must be in the theme's own folder: the overlay does not look in a theme it extends. What each
must export, and the contract of `GuideView` and `PageRow`, is in `docs/themes/guide.md`, "The guide over a running
game"; `crates/lco-overlay/tests/guide_contract.rs` checks it against the themes of this repository. The two library paths are `lco`
(the theme's `@lco`: `--lib`, else `lib/lco` beside the theme folder or in it) and `nxe` (the folder of the theme that is
drawn, whatever its name). Order of choice:

1. The theme's `GuideView`, through the generated wrapper.
2. If it cannot be drawn (`theme.toml` cannot be read, there is no `lib/lco/api.slint` or no `guide/guide-view.slint`, or
   the wrapper does not compile, for example because one of the files above or something it must export is missing): the
   v3 style in `[overlay] file` (see below), then the builtin style
   (`crates/lco-overlay/src/builtin.slint`). The reason is logged at WARN
   (`overlay: no guide view ({e}); drawing the v3 style`); the game is never left without a menu, but nothing tells the
   player why the menu is plainer.

So a theme with a `GuideView` still needs `[overlay] file = "..."`: without that key (or when the file is not there) the
host passes NXE's file, and NXE's guide is drawn instead of the theme's. Started by hand without `--style`, the overlay
does not look for a GuideView and draws the builtin style. The file is the v3
style of step 2 and also the way the overlay finds the theme. `lco-theme check` warns `overlay-file` when `[overlay]
file` names something that is not a file of the theme folder, and `overlay-guide` when a theme with a
`guide/guide-view.slint` of its own lacks the key or one of the files above.

The table `[overlay]` has three more keys since API 1.49, for a guide of a theme's own (`docs/themes/guide.md` 3.42):
`dim = false` (the wrapper draws no dark rectangle over the game, the guide draws its own shade), `cards = true` (the
host makes `GuideMenu.cards`) and `[overlay.pictures]` (how large the guide draws its pictures; the host then cuts each to
exactly that size for the window). Which rows the guide has, in what order and what they are called is worked out by
`lco_core::guide_menu::arrange` for both hosts, from the rows there are and the table `[guide]` of the theme whose guide is drawn (1.53,
3.53 there). What the computer allows for the menu of "Power" stands in the snapshot (`power_rows`).

### Notices over the game (1.49)

A theme with `[notices]` in its `theme.toml` (`docs/themes/guide.md` 3.44) has the console's list in its guide. The console writes it to
`lco_core::notices::path()` (`notices.json`, beside the snapshot) whenever it changes; the overlay reads it at each showing and
when the file changes, and fills `Toasts.history`, `unseen` and `quiet`. `seen()`, `forget()` and `set-quiet()` go back to the console as a
datagram on its `sound.sock` (`lco_core::notices::Ask`), and the console changes the list. With `over_games = true` what comes by itself
in the console while a game is in front is drawn by the overlay, with the theme's own `screens/toast.slint`: the console sends the notice (its
head, its text, the file of its picture, the battery of a controller) and plays the sound of it over the game. The picture is made at the
size `notice` of `[overlay.pictures]`. With the table but without `over_games` only what the overlay itself answers is shown over a game (a
capture made in its Share tab). A theme without the table has it as before: also one line of the console about a controller or about a
capture made with the buttons, without a sound.

### What is seeded

Every global the GuideView reads is set before the first frame, from the snapshot the console wrote
(`lco_core::guide::snapshot_path()`) and the theme config: `Lco` (size, `px`, `overlay = true`,
`preview` off), `Nav`/`Library` (the games with their art from `thumbs_dir()`), `Profile`,
`Session` (the running game), `Input`, `System` (`time-text` 12-hour "12:53 AM", `clock-24h` = false, `date-text`, `user-name`, `user-initial`), `Params`/`Motion`/`Tokens`, and the key
legends for the pad family. Where the theme asks for cards, the console writes them beside the snapshot (`cards.json`,
`lco_core::guide_cards::path()`), again whenever they change while a game runs, and the overlay reads the file at each showing and
when it changes; the newest capture of the game it finds itself. The card of a song (`kind` "music") moves on by itself: the file says
how far the song was and when (`song`), and the overlay works out the rest. Its three rows go to the console as a datagram on its `sound.sock`
(`lco_core::guide_sound::parse_press`); the console tells the player, writes the file anew, and the overlay looks for that every 40 ms until
1.5 s after the press. What the user has set in the theme comes the same way
(`params.json`, `lco_core::guide_params::path()`, read at each showing), so `Params.text(key)` and its kin answer as in the console
(1.49; NXE's guide asks for none of its settings). Pictures of a named size are made once and kept
(`lco_core::guide_pictures::Store`, `made` in `thumbs_dir()`, at most 16 MB). The full list, with what keeps its default, is in `docs/themes/guide.md`
and at `Lco.overlay` in the reference. A theme guards on `Lco.overlay` what it reads from a global that is not set. With **no snapshot** the guide still has the rows the overlay makes itself: Return to game, Quit
game, Controllers, volume and brightness (when they can be read), Restart and Shut down. The games, the profile, the
console's own rows such as Settings, and the Share tab come with the snapshot.
The guide moves in the overlay as it does in the console: the console writes the user's `Motion.scale` and `Motion.reduced` into the snapshot (`motion`, optional: an older snapshot reads as scale 1), and the overlay sets them on `Motion`, so `Calm.scale` follows `Motion.scale`. Reduced motion (or scale 0) means no animation at all; `LCO_OVERLAY_CALM=1` forces scale 0 on a slow machine. The software renderer ignores transform-scale and has no filter for pictures (nearest neighbour: a picture that is not
drawn at its own size has steps, see `[overlay.pictures]`), so over a game the panel grows by its box instead (`Lco.overlay` only; the console is unchanged) and the names of the side tabs are pictures the host turned. A key during the open stands it at once. A settled guide still draws no frames.

### Pad to keys

| pad | GuideView |
|---|---|
| D-pad, left stick | `key-up/down/left/right`; held directions repeat with the theme's repeat delay and period |
| A | `key-activate` |
| B | `key-back`; at the top level, back to the game |
| X | `key-secondary`. In NXE's guide the Search: raises the console on its Search page (`nav.search`) |
| Y | `key-tertiary`. In NXE's guide Home: raises the console on Home (`nav.home`). What X and Y do is the theme's: the guides of Lumen and Iris name both in a sign where they do something, and elsewhere they do nothing |
| LB, RB | `key-shoulder(-1)`, `key-shoulder(1)`: the tab before, the tab after |
| Start | over an enlarged capture `key-options` (its menu); on the Controllers page the console's Controller settings |
| Select (View, Create) | `key-view` of a theme whose `api` is 1.49 or newer; NXE has nothing on it |
| LT, RT | `key-trigger(-1)`, `key-trigger(1)` of a theme whose `api` is 1.49 or newer (a long list a screenful on); NXE has nothing on them. A trigger that is held as the guide opens is no press |
| Home / overlay button, tap | close, back to the game |
| Home / overlay button, hold | raise the console (v3 behaviour, unchanged) |

The overlay button itself can never be remapped (the layout editor refuses it). Tabs: 0 favourites,
1 games, 2 user, then Share when there is one, then system (1.27: `GuideMenu.tab-kinds`). Left and right turn the tab too, except on a row whose value they change (volume, brightness).

### What a pick does

| pick | action | exit code |
|---|---|---|
| Return to game (`nav.resume`), B at top, Home tap | close | 0 |
| Quit game (`nav.quit-game`) | confirm (the texts come from `lco_core::guide::quit_confirm`: the fixed title "Stop the game?", the warning, "Stop" and "Cancel"; over an app of the Apps channel `stop_confirm` gives `app_close_confirm` instead: "Close the app?", "Anything playing in it stops.", "Close" and "Cancel"; a power row from `power_confirm`, not from a key of `theme.toml`; the `[confirm]` table styles the console's own confirm window; the built-in wrapper draws the game's picture and name in the panel, see "The question before stopping" below); then write `QuitGame` with the game's `uuid` and leave: the console comes, and ends the game once nothing of it is seen any more (an overlay started by hand has no console, and ends nothing) | 10 with `QuitGame` |
| a game of the Favourites or Games tab (`Nav.go("game", key)`; `Session.launch` gives the same), the game-page button of the playing block | request `OpenGame { uuid }`: the console opens the game's page, no game is started | 10 |
| other `nav.*` rows, Home | request `OpenPage { page }` / `Home` | 10 |
| Power: restart, shut down | request `Power { action }` | 12 |
| Power: sleep (1.53, a theme with `[guide] power = "menu"`) | the guide stays and tells the console (the datagram `press`, `lco_core::guide_sound::parse_press`): the computer sleeps, and the game still stands when it wakes. What goes wrong comes as a notice | |
| the card of the game at the foot (`hot.card`), "Power" (`power.menu`), "Volume and brightness" (`hot.levels`) | its small menu opens or closes in the guide | |
| `Actions.invoke("game.menu", key)`, from a theme's own guide | request `OpenGame { uuid, menu }`: the game's menu opens on its page | 10 |
| Controllers | the overlay's own page: the theme's `GuidePage` draws the rows through `sub` and `page-items` (the v2/v3 contract below is what the host builds), B returns to the guide; Y on a player slot opens the slot's layout profiles (see "The layout profile pages" below) | |

The request file is `lco_core::guide::request_path()`, written atomically
(`GuideRequestFile::write`) before the process exits with 10 or 12. 10 means "raise the console and
act on request.json if present", 12 means "act on request.json without raising". 0 means back to the
game, no request. Only one overlay runs at a time.

### Over the web browser (theme API 1.18)

When the app in front is the web browser of the Apps channel (`app:browser`), Start (Y before 1.20) opens the overlay
with the browser's bar instead of the guide's panel, for a theme whose `theme.toml` names `api` 1.18 or later (`ThemeCfg::api_at_least`,
`ui.draws_browser()` in `crates/lco-overlay`). An older theme gets its guide, as over a game. The bar is the theme's: its
`GuideView` draws it when `Nav.layer` is "browser" and reads the `Browser` global (`docs/themes/guide.md` section 3.19).
Since 1.18 the wrapper imports `Browser` from `@lco/api.slint` and no longer imports NXE's `guide/web-bar.slint`; it
still draws the keyboard with the theme's `components/keyboard.slint`, as before. The host (`crates/lco-overlay/src/web.rs`) reads the browser's state from
`browser.json`, fills `Browser`, `Nav.layer` and `TextEntry`, answers the `Browser` callbacks by sending the command to the
console (which passes it to the browser), runs the keyboard, and words the hints from `Nav.zone`.

| pad | over the browser |
|---|---|
| D-pad, left stick, A | the theme's cursor on the bar, A calls the callback of what it is on |
| B | `Browser.close`: back to the browser |
| X | on a tab, `Browser.tab-close` |
| LB, RB | the tab before, the tab after, to the front; the bar stays up (back and forward are buttons of the bar) |
| LT, RT | nothing |
| L3, R3 | the page smaller, bigger |
| Start | the keyboard when a field of the page has the focus (`type-in-page`), else close the bar |
| Y, Home tap | close the bar |
| Home hold | raise the console |

While the keyboard is up (`Nav.layer` "text-entry", owners "web-address" and "web-page") every key is the keyboard's.

### Host side: the standby process (no theme part)

A theme does nothing for this; it is how the console keeps the menu quick. The feature name `overlay` of
`requires.features`, `Lco.features` and `Lco.has("overlay")` means that the host can run this process; the property
`Lco.overlay` is true only inside it.


`lutris-console --overlay --standby <args>` is the pre-spawned child. It installs the SIGUSR1/SIGUSR2/SIGTERM
handlers first, compiles the guide, and then **waits with no layer surface and no pad grabbed**.
SIGUSR2 shows the browser's tab strip or a notice while it waits, on a surface that lets clicks through and
takes no pad; the surface goes when there is nothing left to show. SIGUSR1 reads the snapshot, creates the layer surface, grabs the pads and runs as above. SIGTERM
while waiting exits 0. (SIGTERM while shown also leaves with 0.) The signals are bytes on a
self-pipe polled with the Wayland and pad fds, so a wake costs nothing while idle.

Two more signals are about its memory only (`lco_core::own_memory::Word`): SIGRTMIN+1, when a game has had the screen
for 20 seconds, moves its private memory to compressed memory (zram), and SIGRTMIN+2 reads it in again. The console
sends that one when the overlay's button goes down: a tap shows the overlay when it comes up, from memory that is back
in place. SIGUSR1 does the same by itself, so neither has to come. The console starts the child with both blocked; one
started by hand must not be sent them before it waits.

### Rendering cost

Software renderer, `ReusedBuffer`. Up to three `wl_shm` buffers take turns; each buffer remembers
what it lacks (a per-buffer damage list, collapsed to a bounding box beyond 8 rectangles), so a
frame copies only the changed regions into the buffer it commits and damages only those. The surface
is transparent outside the panel. A settled guide commits no frames: measured, one attach/commit
for the first frame and none in four seconds of idle.

Measured on this machine (release build, headless render of the real GuideView with art, the
`guide_motion` test; the worst frame of each step, which must stay under 16 ms, the frame callback):

| worst frame | 1920x1080 | 2560x1440 |
|---|---|---|
| open (29 / 28 frames) | 5.9 ms | 7.3 ms |
| tab turn (11 / 10 frames) | 5.2 ms | 7.3 ms |
| row move (10 / 10 frames) | 1.0 ms | 1.3 ms |
| close (17 / 17 frames) | 2.6 ms | 3.6 ms |

The close is drawn, then the surface is hidden once the close time (400 ms of the motion scale, none
at scale 0) has passed, even when the compositor stops sending frame callbacks. What leaves the
overlay (the console, a page, quit, power, a chosen game) hides at once. A hidden standby overlay
animates nothing and wakes nothing.

Both targets of the tab turn are met (8 ms at 1080p, 12 ms at 1440p; as medians of the earlier runs). Before the theme was changed the
same runs gave a tab turn of 11.3 ms and 18.7 ms, a row move of 3.6 ms and 5.4 ms, an open of 11.6 ms
and 16.4 ms. The area a tab turn repaints did not change (0.70 M and 1.25 M pixels), the cost per pixel
did: from 16 ns and 15 ns to 6.2 ns and 5.0 ns.

The cause (found by switching the layers of the theme off one at a time, no profiler needed): in every
frame that draws a filled `Path`, the software renderer builds its coverage mask over the whole box of
the item, however little of it can be seen (about 2 ns per pixel). Two things in the theme had large
boxes and showed little (the NXE theme's own internals, not part of the contract): the nine alpha layers of
the soft shade of each side tab (the box of the whole tab, 16 to 20 px of it visible) and the five
outlines of the slab (the box of the whole panel, only the rim differs from the last one). Together
they were about 70% of a turn. Over a game (`Lco.overlay`) they are now made only where they show:
each shade layer in a window along the outer edge of the tab, with one more path for the first and the
last two rows of the face (`Shade` and `Cap` in `nxe/nxe/components/tabs.slint`), and the slab's
outlines in four strips along its edges, with a plain rectangle between them (`Slab` in
`nxe/nxe/components/slab.slint`). The console, whose renderer keeps the picture, makes the whole paths
as before. The overlay's picture is the same as before to within 4 of 255 levels in any pixel of the
states the test draws (compared with one size per run: 720p, 768p, 1080p, 1440p and 2160p; at 1080p
the largest difference is 2). A theme of your own should keep a path's box as small as what shows of
it.

Real process: RSS 61 MB in standby (guide compiled, no surface), 98 MB after SIGUSR1 on a 2560x1440
output (measured before the change above and not measured again; the test process grew by 1.4 to
1.9 MB with the extra items).

### Fonts

The fonts come from the system (fontconfig) plus the theme's Titillium; Arabic, Japanese, Korean and
Chinese titles render through the system fallback (checked with a game list of such names).

### Tests

`cargo test -p lco-overlay --offline` (unit tests, `tests/nxe_style.rs` for the v3 styles,
`tests/guide_cursor.rs` for the cursor staying on its row when rows change while the guide is open,
which uses the `Preview` hooks `reload`, `set_main`, `cursor` and `count_sounds`,
`tests/guide_lumen.rs` for a guide with cards (theme Lumen: every picture is drawn as it was made, at four window sizes, and
the game stays to be seen), `tests/guide_iris.rs` for a guide that is one list in a panel (theme Iris: every row of the host stands in it, and
at rest nothing is drawn), `tests/guide_looks.rs` for what both owe the user (the question, the keyboard, the signs of the keys), and
`tests/guide_render.rs` for the guide of NXE). The last one writes PNGs when `LCO_OVERLAY_PNG_DIR` is set
(art from `LCO_OVERLAY_ART_DIR`): user tab, Quit confirm, Settings, Games, Controllers, Layout, at
1920x1080 and 2560x1440. It also prints the timings above; to read them run it in release with the
output shown: `cargo test -p lco-overlay --offline --release --test guide_render -- --nocapture`.
Knobs for finding what a turn costs (they change what is measured, never what is checked):
`LCO_OVERLAY_STYLE=<file>` draws with another style file than the theme's (a copy of the theme with
one layer switched off), `LCO_OVERLAY_ONLY=WxH` runs one size only (any size; its PNGs are clean, a
size that follows another one in the same process starts from a new blank buffer and the renderer,
which repaints only what changed, leaves parts of it as they were), `LCO_OVERLAY_TURNS=n` makes n tab
turns instead of 24, `LCO_OVERLAY_RECTS=1` prints the rectangles the first two turns drew.

---

# The v3 style API (the fallback)

## Choosing the style

A theme names its style in `theme.toml`:

```toml
[overlay]
file = "overlay/overlay.slint"   # relative to the theme folder
```

The console passes the file of the theme it shows (`--style PATH`), or NXE's when that theme names none. Without one, or if the file does not
compile, the overlay uses its built-in style (`crates/lco-overlay/src/builtin.slint`, the reference
implementation of this contract). This applies to the fallback style only (the v4 wrapper sets the `lco` and `nxe`
library paths and may import `@lco/...`): the v3 file is compiled on its own with slint-interpreter and must
not import `@lco/...` (the console's globals are not there). It may import files next to it and use
`@image-url`/fonts relative to itself.

### From v3 to v4

When the guide is drawn the overlay still fills the v3 names, and `Style::set` sends them on like this:

| v3 name | over the GuideView |
|---|---|
| `current`, `cell`, `pressed`, `items`, `heading` | `page-current`, `page-cell`, `page-pressed`, `page-items`, `page-heading` |
| `page` ("main", "controllers", others) | `sub` ("", "controllers", "layout"); every layout page is `sub` "layout" |
| `status`, `note` | `page-note` (`status` wins when set; the "Applies when you close this menu" note is shortened to "Applies on close") |
| `glyphs` | `page-family` and `Input.pad-family`, both with the same value |
| `legend` | `Input.hints` (the prompt line under the panel), with the key "pages" written "lb+rb"; entries with no text are left out |
| `hint` | dropped |
| `game-title`, `clock` | dropped: the guide has its own title and clock |
| `open` | the wrapper's `open`, which plays the guide's opening and closing |
| `activate`, `activate-cell` | `page-activate`, `page-activate-cell` |
| `dismiss` | not used; the pointer moving over a row is `page-pointed`, which moves the cursor |

The page ids the overlay sends (the host side, shared by both styles) are `main`, `controllers`, `profiles` and
`profile-template`, and `--game-key` gives the game of the two profile pages.

## The component

The file exports a component that `inherits Window` (the last exported one is used). The overlay
sets the properties below that exist and ignores the ones that do not; it reads `close-time` if it
exists.

| name | type | meaning |
|---|---|---|
| `game-title` | `in string` | the game's name (`title` is a built-in of `Window`, so the name has its own property) |
| `items` | `in [{id: string, label: string, enabled: bool, detail: string, off: bool, pad: bool, wireless: bool, slot: int, up: bool, down: bool, ident: bool, family: string}]` | the rows of the page (fields below); v2 styles may declare up to `wireless`, v1 styles only `{id, label, enabled}` |
| `current` | `in-out int` | the focused row; the overlay moves it on up/down, skipping disabled rows |
| `open` | `in bool` | true while shown; set to false to play the closing animation |
| `pressed` | `in int` | -1, or the row whose A press is being acted on (e.g. "Quitting...") |
| `status` | `in string` | a short line under the menu ("Quitting...", "One moment...", "Can't quit this game"), may be empty; it wins over `hint` |
| `page` | `in string` | v2: `"main"` or `"controllers"` |
| `heading` | `in string` | v2: the page's title; `""` on the main page (show the game's name then), `"Controllers"` on the controllers page |
| `hint` | `in string` | v2: a plain-text legend of the page's keys for simple styles, e.g. `A Ignore · LB/RB Move · Y Profile · X Turn off · START Settings · B Back` (it follows the focused row: "A Use" on an ignored pad, no "X Turn off" on a USB or 2.4 GHz pad); `""` on the main page |
| `clock` | `in string` | the time, `HH:MM` |
| `close-time` | `out duration` | how long the closing animation runs (the overlay waits this long before it unmaps) |
| `cell` | `in-out int` | v3: the part of the current row the focus is on: 0 the row, 1 its ▼ (move down), 2 its ▲ (move up), 3 its identify button |
| `legend` | `in [{key: string, text: string}]` | the keys of the focused row, in order, for a style that draws its own legend. `key` is `"a"`, `"b"`, `"x"`, `"y"`, `"start"` or `"pages"` (LB / RB, L1 / R1), `text` what it does ("Ignore", "Move", "Profile", "Turn off", "Settings", "Back"). On the main page it is "A Select" and "B Back"; the controllers page's keys follow the focused pad. Optional: a style without it keeps showing `hint` or its own legend |
| `note` | `in string` | layout profile pages: a line to show with the legend, "Applies when you close this menu"; `""` elsewhere. It is "The layouts file is from a newer version: not saved" when the file is read-only (never a `status`, so the legend stays). Optional |
| `glyphs` | `in string` | v3: the look of the pad last used, which says how to draw the legend's a, b, x, y: `"xbox"` A B X Y, `"playstation"` ✕ ○ □ △, `"playstation-swapped"` ○ ✕ △ □, `"nintendo"` B A Y X, `"universal"` four dots. LB RB are L1 R1 on the two Sony ones |
| `activate(int)` | `callback` | a row was clicked with the mouse |
| `activate-cell(int, int)` | `callback` | v3: the button `cell` (1, 2, 3) of row `int` was clicked with the mouse |
| `dismiss()` | `callback` | a click outside the menu |

## Contract v3: player slots

Like Steam's controller-order dialog: the controllers page lists player slots, each with buttons to
move its pad down or up and one to identify it. A style of v1 or v2 keeps working: the overlay sends
the fields it declares, LB/RB/Y still work from the pad, and left / right do nothing when the
style has no `cell` property.

Controllers page rows: first the slots, `max(4, controllers that are on)` of them. A slot with a pad
has the pad's row (`id` its InputPlumber path, `label` its name, `detail` "Player N", `slot` N,
`pad` true); an empty slot is `id` "slot-N", `label` "None", `enabled` false, `pad` false, `slot` N.
Then the controllers that are ignored (`slot` 0, `detail` "Ignored", `off` true). There is no row to switch InputPlumber on or off here: that is done in the console.
Last, while a game of the library runs, the switch for games that only know Xbox controllers: `id` "lp-as-xbox",
`label` "PlayStation controllers as Xbox", `detail` "On" / "Off", `slot` 0, `pad` false, no cells. A on it switches
it for this game (saved in `layouts.json`, applied at once). It is there while it is on, or while a PlayStation pad
is in use and InputPlumber can do it (`game-type` in its `LcoFeatures`).

Item fields: `slot` is the player number of a slot row, 0 for other rows; `up` / `down` say the pad
can move one slot up / down (its ▲ / ▼ is live; draw it greyed otherwise); `ident` says the pad can
be told to show itself (InputPlumber can rumble it); `family` is `"xbox"` or `"playstation"` (from
the pad's USB vendor: Sony is PlayStation, everything else Xbox-style), `""` for rows that are not
pads.

Which buttons a row has: a slot row with a pad has ▼ ▲ identify (cells 1, 2, 3); a pad that is ignored
has identify only (cell 3); other rows have none. Left / right on the pad move `cell` across the
row's live buttons (0 is the row); up / down keep the column when the next row has it. A on a cell
does what its button does; A on cell 0 is A on the row (Ignore / Use). Y on a player slot opens the slot's layout
profiles (below). Identify: InputPlumber rumbles the pad for about half a second, `status` "Rumbling..." until it is done;
when the pad cannot rumble, `status` says why. Closing the overlay waits for a rumble to stop (up to
1.5 s past the closing animation). InputPlumber 0.85 has no API for the player lights, so identify is
rumble only. A greyed button (`up`, `down` or `ident` false) should take its click and do nothing,
not hand it to the row under it.

PlayStation pads: a DualShock 4 shows up as a virtual DualSense in InputPlumber (its own config);
DualSense and DualSense Edge are themselves; any Xbox-style pad (XInput, generic HID gamepads
InputPlumber knows) shows up as an Xbox 360 pad. On a Sony pad the overlay reads the face buttons
by position, so ✕ accepts, ○ goes back, △ opens a slot's profiles and □ turns a wireless pad off. With
the pad's buttons exchanged (`glyphs` is `"playstation-swapped"`) ○ accepts, ✕ goes back, □ opens the
profiles and △ turns the pad off.

## Contract v2: the controllers page

Everything new is optional: a style of v1 keeps working. The overlay sets only the properties a
style has. If a style declares `items` with just `{id, label, enabled}`, the overlay sends rows with
those three fields (the interpreter refuses rows with more); it then shows the pages as plain rows,
with no `detail`, no dimmed off pads and no legend for LB/RB/X.

Item fields: `detail` is right-aligned text in the row ("Player 2", "Ignored"; empty for none); `off`
is a controller InputPlumber is told to ignore: draw it dimmed, it stays focusable; `pad` is a controller row;
`wireless` is a controller on bluetooth (X turns it off: a Nintendo or DualSense pad is powered off, any other only has its link dropped; holding Guide + Y for a second does the same from anywhere). A style that wants a legend of its own
draws it from `page` and the focused row's `pad`/`off`/`wireless`; otherwise it shows `hint`.

Main page rows: `return` "Return to game" (first, focused at start), `controllers` "Controllers"
(only once InputPlumber answered), `quit` "Quit game". Controllers page rows: one per controller
(`id` is its InputPlumber path, `label` its name, `detail` "Player N" among the controllers that are
on, in order, or "Ignored"). While InputPlumber is not managing, `status` says "InputPlumber is off:
games see the controllers as they are"; with no controllers, "No controllers".

Keys on the controllers page: A on a controller makes games ignore it or use it again (the last one in use stays:
"One controller has to stay on"); LB / RB move the
focused controller one place up / down among the ones that are on (the focus follows it); X
turns a wireless controller off (on a USB or 2.4 GHz pad the status says it has no off command: hold its Home button); B goes back to the main page (focus on `controllers`); a tap of
the overlay button closes, holding it goes to the console; up/down move; a mouse click on a row is
A on it; `dismiss` closes.

A change takes a moment (InputPlumber destroys and recreates the virtual pads): the overlay shows
`pressed` on the row and `status` "One moment...", waits until no button is held, lets go of the
pads while it works, and reads them again after. If no pad is found within 3 s it closes.

The window is the whole output (logical size, e.g. 2560x1440), transparent where nothing is drawn.
Draw a dim layer yourself if the style wants one. The game keeps the keyboard focus: the style gets
pointer input only. The pad is read by the overlay process (A accepts, B and the overlay button
close, up/down move, holding the overlay button goes to the console; v2 adds LB, RB and X on the controllers page, v3 adds left/right and Y).

Colours are sRGB; with HDR on, KWin shows white at the SDR white level, like any other window.

## The layout profile pages

Layout profiles are named, global or per game, and are given to a controller-order SLOT (Player 1 to 4), never
to a pad. On the Controllers page, Y on a slot row opens that slot's profile menu (the row's Identify cell keeps
identifying; the legend reads "Y Profile"). The console starts the overlay with `--game-key <stable_id>` when a
game runs; then the pages work on that game, and without it on the global table. The main page has no layout row
any more. Pages (same `page`, `heading`, `items`, `current` properties and item fields as v3):

| `page`             | rows |
|--------------------|------|
| `profiles`         | the picks for the slot: "Global setting" (game only, id `profile:inherit`), "Default", every global profile and every profile of the game (one is `checked`), then "New profile", "Edit", "Rename" and "Delete" (the last two only when the pick is a profile) and "Reset Default to stock" (only once the Default was edited) |
| `profile-template` | what a new profile starts from: Default, a global profile, or a profile of any game |

Two fields are `GuideRow.profile` and `GuideRow.checked` of the Theme API (1.29): `profile`, on a player slot of the
Controllers page, is the name of the slot's profile; `checked` marks the pick in use.
A name is typed on the pad keyboard of the overlay (24 characters at most). Delete asks by pressing again and
says who goes back to the global setting. Every change is applied to the overlay's copy and written to
`layouts.json` by a writer thread (under the file lock, before the overlay exits); a read-only file refuses every
press but Back. "Edit" writes the request `{"type":"edit-profile","game":<key or null>,"scope":"global"|"game","id":<id, "" for Default>,"slot":N}`
and exits with code 10; the console then comes forward on the Steam-style editor of that profile. While the
overlay is open the console keeps the pads on the identity mapping; the new layout is applied when it closes.

## The question before stopping (optional extras of a style)

A style's wrapper draws the confirm with the required `ask`, `ask-title`, `ask-body`, `ask-stop`, `ask-cancel`, `ask-sel` and the callback
`ask-pick(int)` (0 stop, 1 cancel, -1 outside). The host also sets these optional properties; a style that lacks them is simply not told
(`Style::set` ignores a missing property):

| property | meaning |
|---|---|
| `ask-subject` (bool) | the question is about a game (a quit); false for Restart / Shut down |
| `ask-name`, `ask-initial` (string) | the game's name and the letter for a game with no picture |
| `ask-picture` (image), `ask-has-picture` (bool) | the game's tile, when the library has one |
| `ask-pointed(int)` (callback) | the pointer hovers a row (the host moves `ask-sel`) |
| `ask-choose()` (function) | the pad answered: the panel closes the long way, as after a click |
| `ask-name-top`, `ask-name-bottom`, ... (out, length) | where things stand; tests read them |

The title is the fixed "Stop the game?" ("Close the app?" when an app of the Apps channel runs, see `lco_core::guide::stop_confirm`). A wrapper without `ask-name` gets the old title "Stop {name}?" ("Close {name}?" for an app) from the host, so the game is named
anyway. `AskSubject` is the console's global for the same data (NXE only; the theme API is unchanged).

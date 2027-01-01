# Theme authoring guide

Status: theme API 1.64 (`themes/lco/api.slint`; 1.2 is the phase 4 contract, see section 3.1; 1.3 is phase perf, see section 3.2; 1.4 adds `Motion.idle` and `Params.aspect`, phase 6a, see section 3.3; 1.6 adds game details, pictures, decks and logo places, see section 3.4; 1.7 and 1.8 add music, launch options, channels and the avatar, see sections 3.5 and 3.6; 1.9 adds the look as data, drop-in slots, the guide over a running game and the rules for actions, dialogs and forms that every host follows, see sections 3.7 to 3.9; 1.10 makes the NXE host answer the public globals and adds `Intros` and `Pads`, see sections 3.10 and 3.11; 1.11 adds `Forms.choose-id` and `Forms.toggle-id`, see section 3.13; 1.12 adds `Frames`, PresentMon for Linux, see section 3.14; 1.13 adds `Modes`, the graphics modes of a game, see section 3.15; 1.14 adds `PadTest`, `GuidePages`, the Details panel of a form and the ranks of a game's facts, and NXE fills `Saves`, see section 3.16; 1.15 adds `DialogSpec.subject-kind`, see section 3.17; 1.16 is held for the API of the built-in web browser and adds nothing yet; 1.17 adds `GamePage`, `Scenery`, `WideCovers`, `LogoEditor` and `Blanks`, see section 3.18; 1.18 adds `Browser`, the built-in web browser and its bar, see section 3.19; 1.19 adds the keyboard of a clicked page field, zoom and download notices, see section 3.20; 1.20 adds the browser's tab strip, see section 3.21; 1.21 moves the words and small decisions a theme used to work out itself to the host, see section 3.22; 1.22 moves the leftover words (joins, counts with their noun, on and off words, which mode is next) to the host, see section 3.23; 1.23 adds `Shaders`, the shader pre-compiler SCSKiller, and `Avatar.notice` and `Avatar.gaze`, see section 3.24; 1.25 adds the guide's Share tab, see section 3.25; 1.30 adds `Downloads`, the download queue, see section 3.27; 1.31 and 1.32 add `Nexus`, see section 3.28; 1.33 adds the Mods slot of a game's page, see section 3.29; 1.34 adds the Share tab's Save gameplay dropdown and the strip and preview of the newest captures, see "Share tab and captures (1.34)"; 1.35 adds the guide's hot settings (volume, brightness, the game's own volume), see section 3.30; 1.37 adds `Calibration.written` and `written-text` (what the stick calibration wrote), see section 3.31; 1.38 adds the mods of a whole game (`ModList`), see section 3.32; 1.39 adds the small menu of a row of the guide (`GuideMenu.menu-id`, `menu-items` and `menu-close()`), see section 3.33; 1.40 adds the Mods menu of a game (`ModsMenu`, `GamePage.mods-button`); 1.41 adds the profile in words (`Profile.fact-line` and `card`), see section 3.34; 1.42 adds `Gallery`, the page of all captures, see section 3.34a; 1.43 adds the batteries of the controllers, see section 3.35; 1.44 adds the pictures of the controllers, see section 3.36; 1.45 adds skipping in a clip, see section 3.37; 1.46 adds trimming a clip, see section 3.38; 1.47 adds the Extensions panel, see section 3.39; 1.50 adds square covers, see section 3.48; 1.51 adds the way from a running game to the app, see section 3.49; 1.52 adds the switches of the overlays in a game, see section 3.50, and makes the small picture of a game its square cover, see section 3.51; 1.53 adds a game's own pictures for Home, beside a list and in the guide, see section 3.52; 1.54 adds the page of the save backups, see section 3.54, what the screen shows while the app starts again with a theme, see section 3.55, and switching off a part of the theme file, see section 3.56; 1.56 adds the upright cover of the game in front, see section 3.59; 1.57 adds sounds that are the whole sound of a press, see section 3.57, the network in words with a few more words of a theme.toml, see section 3.58, and a dark mode, see section 3.55; 1.58 adds deleting to the page of the save backups, see section 3.54; 1.59 adds a question with several answers and a box to tick, see section 3.60; 1.60 adds the friends on Steam and their chats, see section 3.61; 1.61 adds the two layers of attract mode and OLED mode, see section 3.62; there is no 1.5, see "Versions"). Verified by the repo's own tests: loading,
validation, fallback and the golden themes `_golden-api*`. The old Hub host, its live reload (`lco-theme dev`), the conformance driver and the shipped themes (`base` and the four looks) were deleted 2026-12-19; sections that describe them are history (copy in ~/Documents/Foyer-shelved-themes-reference). Not yet
verified on a real GPU at 2560x1440@240 with HDR (a live round is planned).

## 1. The smallest theme

    lco-theme new my-theme --into ~/.local/share/lutris-console/themes
                                                # scaffolds theme.toml, theme.slint and a README
    lco-theme check ~/.local/share/lutris-console/themes/my-theme

A theme that `extends = "base"` only needs the files that differ. The rule for a replacement: the
entry file (your own `theme.slint`, or the parent's when you ship none) and your own files import
files, and a file of yours replaces the parent's file of the same name only when one of those
imports it. Files that only the parent's screens import are never replaced (section 3 says more; the
checker warns `dead-override` about a file nobody imports). `lco-theme new --extends base` writes a complete working
`theme.slint`; this is its shape (the full one lists every screen):

```slint
import { Nav } from "@lco/api.slint";
export * from "@lco/api.slint";                    // every contract global must be exported
import { Tk } from "components/tk.slint";          // base's colours, font and sizes
import { FocusGen } from "components/focus.slint"; // base's screens take focus from this
import { ContextBar } from "components/parts.slint";
import { Screen as HomeScreen } from "screens/home.slint";   // ... one import per screen

export component Theme inherits Window {
    in property <string> theme-name: "My Theme";
    background: Tk.bg;
    default-font-family: Tk.font;
    default-font-size: 16px;
    property <string> route: Nav.route;
    property <string> layer: Nav.layer;
    changed route => { FocusGen.gen += 1; }
    changed layer => { FocusGen.gen += 1; }
    public function lco-focus() { FocusGen.gen += 1; }
    public function lco-clear-focus() { }

    if Nav.route == "home" : HomeScreen { width: root.width; height: root.height; }   // ... every route
    if Nav.route != "splash" : ContextBar { }
    MainMenuScreen { visible: Nav.layer == "main-menu"; width: root.width; height: root.height; }
    // ... the other layers the same way, except these two, which take focus whenever they exist:
    if Nav.layer == "filter" : FilterScreen { width: root.width; height: root.height; }
    if Nav.layer == "pause" : PauseScreen { width: root.width; height: root.height; }
    ToastScreen { width: root.width; height: root.height; }
}
```

Without the `FocusGen` lines base's screens never take focus, and without the layers a layer
cannot open. A theme that does not extend base draws its own screens and its own focus (the
scaffold from `lco-theme new --standalone` has a root `FocusScope` that handles Escape; without
`--standalone` the scaffold extends `base`).

(`focus()` and `clear-focus()` are reserved by Slint's `Window`; the contract uses `lco-focus()`
and `lco-clear-focus()`.)

## 2. Layout of a theme folder

    <theme-id>/            folder name = manifest id
      theme.toml           manifest
      theme.slint          entry: the Theme root
      screens/<id>.slint   one file per route or layer id, each exports `Screen`
      components/*.slint   private widgets
      assets/ fonts/ sounds/   art, fonts (OFL or Apache), optional sounds
      preview.png LICENSE ASSETS-LICENSE

Where themes are found: built in (`/usr/share/lutris-console/themes` and
`~/.local/share/lutris-console/shipped-themes`; a debug build or `LCO_USE_SOURCE_THEMES=1` also
reads `themes/` of a source checkout), yours (`~/.local/share/lutris-console/themes/<id>/`) and every
folder in `$LCO_THEMES_DIR`. The id of a built-in theme (`base` and any other shipped one) is
reserved: a folder with that id in your folder is ignored with a warning, `lco-theme new` and
`lco-theme install` refuse it, and `extends = "base"` always means the read-only copy. Per-theme user settings (variant, palette, font scale, parameters) are
in `~/.config/lutris-console/themes/<id>.toml`. Art you must not ship goes in
`~/.local/share/lutris-console/user-assets/<theme-id>/` and is read through `Lco.asset(slot)`.

## 3. The manifest

Ids (and `extends`) are 2 to 41 characters: a-z, 0-9 and dashes, starting with a letter, with no
`--` and no trailing dash. `theme.toml` is at most 256 KB. Required: `id name version api entry` and `[screens] implemented`. The complete schema is
[theme.schema.json](theme.schema.json). Useful tables: `[[palette]]`, `[[variant]]` and `[[param]]`
(choices the user makes in Settings; they are written to the theme as properties, no recompile),
`[nav] roots` (the top-level destinations your theme presents), `[requires]`/`[optional]` feature
lists and `[[font]]` (licence entries).

`shelved = true` puts a theme away without deleting it: no Themes page (NXE's, the console's picker,
safe mode) offers it, except that the console's picker still lists it while it is the theme running
now. It still starts when chosen by id and can still be the `extends` parent of another theme.
Remove the key to offer it again.

Reserved, not read by the app yet (6b, 15): `[[credits]]`, the `[media]` slots and `preview.png`.
They are accepted and ignored; the checker does not look at them.

#### Sounds, music and idle (API 1.4)

- **UI sounds.** Ten slots: `move scroll accept back open close error toast launch favourite`. For a
  slot the app plays the first of: `user-assets/<theme-id>/sounds/<slot>.ogg` or `.wav` (the user's
  own), your `[sounds]` entry, each parent's `[sounds]` entry, the built-in preset of
  `[audio] ui_synth` (`pop`, `soft`, `tick`, `chime`; `none` is the default), else silence. Files are
  decoded once into memory; one slot plays at most once per 50 ms. The app itself plays `open` and
  `close` (a layer pushed or popped), `back` (a page popped), `accept` (an action ran or a page
  opened), `launch`, `favourite`, `toast` and `error` (a toast about a refused or failed action); one
  key press gives one of these: `open` or `close` wins over `accept` or `back`, and the outcome of the
  press (`error`, `launch`, `favourite`, `toast`) wins over the layer change that came with it (Play in
  a menu plays `launch`, not `close`). Your theme calls `Lco.sound("move")` when
  its focused index really changed and `Lco.sound("scroll")` for a page step or a jump, never at an
  end without wrap. The widget library's lists tell you when: `HRow`, `VGrid`, `ActionList`,
  `ContextMenu`, `PickerList`, `ManageList`, `CollectionList`, `RuleList`, `FilterPanes` and `FormList`
  have a `moved(int)` callback, `OskGrid` has `moved(int, int)` and `GroupedRows` has `stepped(string)`
  (it gives the slot, `move` or `scroll`), called after a key that really moved the focus (not on
  opening, not at an end): `moved(i) => { Lco.sound("move"); }`. Do not also watch the row yourself, or
  a press plays twice. Nothing plays from a preview or with Settings > Sound > UI sounds off. Behind a running
  game nothing plays either, but for the notices and the captures of a theme with `[notices]` (3.44).
  Since 1.49 the console plays `favourite` when a game becomes one, and `toast` when a notice comes by itself: not
  with a press that was heard already, not for a new song, and behind a game only with `over_games` (3.44). Both have to
  stand in your own `[sounds]` or as a `[[slot]]`: `ui_synth` or a file of the user alone does not count here, then a new
  favourite is heard as `accept` and a notice not at all. And a theme with a `[[slot]]` of the kind sound and the id
  `capture` hears it when a picture or a clip was saved; without one the quick chord plays `accept` and the Share tab
  nothing. Over a game the quick chord is heard only in a theme with `[notices]`. A slot with the id `key` is a key of the
  on-screen keyboard, the console's and the overlay's; without one it is `list-click`, or else `move`.
- **Music.** `[audio.music]` maps a route id or `default` to a file or a folder of your theme. The
  source of a route is the first that has music of: `user-assets/<theme-id>/music/<route>/`, your
  entry for the route, `user-assets/<theme-id>/music/`, your `default` entry. A file loops; a folder
  plays its songs shuffled and skips the last 40 % played. A route with the same source keeps
  playing; the old one fades out (`fade_out_ms`, 500) and then the new one in (`fade_in_ms`, 1000), or both at once with
  `crossfade = true` (1.49, section 3.47).
  `volume` (0 to 1) turns your music down against the user's Music volume. The music pauses (with a
  fade) while the console window is not the active one and stops while a game runs. Formats: ogg
  (Vorbis), mp3, flac and wav; Opus is refused. A place on a page may have music of its own (1.49, section 3.47).
- **Checks.** `lco-theme check` reads `[sounds]` and `[audio]`: a missing file is `audio-missing`, a
  format other than the four (Opus included) is `audio-format`, a UI sound longer than 3 s is the
  warning `sound-long`, a music key that is neither a route id, a place on its page nor `default` is `audio-route`, and an
  unknown `ui_synth` fails the schema. Your theme plays the sounds of the themes it extends, so their
  `[sounds]` are checked with it (their music is not yours and is not).
- **Idle.** `Motion.idle` is true while nobody uses the console: no key, pad or pointer input for
  `idle_after_s` (60 s), the window not the active one, a game running, or the screen that shows the
  window off or locked. An ambient animation (a pulse, a wave, a repeating marquee, a `Timer` that
  repeats) must be finite or stop while it is true: the removed (2026-12-19) `lco-theme conformance` fails a theme whose
  screen still changes, or has an animation running, 30 s after the last input with `Motion.idle`
  on (`ambient-endless`), on every route and with every layer but the toast open. (`lco-theme dev` was removed 2026-12-19.)
  The check compares what the testing backend reports of each visible element (type, place, size, opacity,
  accessible text), so a change of colour alone, or a `Timer` that only toggles `visible`, is not seen: the
  widget library's text entry caret blinked that way for as long as the box was open, and passed. Make such
  motion finite all the same. The caret now stops blinking about 10 s after the box opens or its text or cursor
  last changed (GTK's `gtk-cursor-blink-timeout`), with the caret on.
- **Aspect.** `Params.aspect` is the `[design] aspects` entry nearest to the window's ratio (the
  window's own ratio when you declare none).
- **ThemeStore.** Your keys are saved per theme id in the console's `state.db`: read when the user picks
  your theme (or it becomes active), written 2 s after a `set` and on a switch or exit; a write that fails
  is tried again. At most 256 keys, 256 bytes per key and 4096 bytes per value; more is refused. A first
  start has an empty store. Setting a default in `init` when `get` answers "" is safe: as a rule the saved
  keys are there before your first screen is built, and where they come later (`Lco.revision` changes then)
  a saved value replaces what you set before it.

A theme that extends another one overrides it file by file, and only for files the child itself
imports: a child file named like a parent file (`screens/home.slint`) takes effect only when the
child's own entry or one of its screens imports it. A file nobody in the child imports is dead, and `lco-theme check` reports it as `dead-override`.
Colour-only changes: use `[[param]]`/`[[palette]]`, which the app writes to the theme as properties.

### Versions

`api = "1.0"` is the minor you were written against; declare the highest minor you use
(`Lco.api-minor` in `themes/lco/api.slint` is the app's: every host, the console, the NXE live host,
the in-game overlay process and the `lco-theme` mock, reports the same number, the one
`lco_themes::vocab::API_MINOR` has, 12 today). A theme that asks for a newer minor than
the app has is refused ("needs app X"). Members added after 1.0 are marked in the generated
[api-reference.md](api-reference.md) (for example `Lco.preview`, 1.1).

* **There is no 1.5.** That was the number of the NXE theme's own copy of the library, which was never
  published as such. What it had and the public file lacked (the look as data, drop-in slots, the
  overlay, `Nav` pages and the files `motion`, `page`, `shelf`, `style` and `text`) arrived in 1.9, and
  no member says `since 1.5`. A theme may still say `api = "1.5"`: it is read as 1.5 and the app has it.
* **Per member (1.9).** Each member has the minor of the oldest golden snapshot that lists it
  (`themes/_golden-api*/members-1.N.txt`); a member in no snapshot is the minor being built. The
  checker reads a theme's own `.slint` files against its declared `api`: a theme that says `api = "1.8"`
  and uses `Lco.overlay` (1.9) gets the warning `api-member-newer`. The theme loads on this app and
  would break on an older one that believes the 1.8. The check is a text search (it finds `Global.member`,
  the name of a newer struct or global, an `import` of a newer file of `@lco`, and a field name only newer
  structs have), so it can miss a use but does not warn without one.
* **Features.** `[requires] features` and `[optional] features` can name `themes extensions forms osk audio`
  (1.0) and, since 1.9, `overlay music channels avatar saves online artwork` and, since 1.12, `presentmon` and, since 1.13, `modes`. A host lists the ones it
  really has in `Lco.features`, and `Lco.has("name")` asks it from a screen. The lists differ:

  | Host | `Lco.features` |
  |---|---|
  | the console | `themes forms osk audio organizing artwork`, and `online-details` when it can look things up, `saves` when it finds the saves tool |
  | NXE | `space audio avatar overlay music online artwork`, `presentmon` when PresentMon for Linux is installed, `modes`, and since 1.14 `saves` when it finds Ludusavi (`space` is read by no theme or host and stays for old NXE themes; `intros` and `pads` are not features: `Intros.available` and `Pads.managed` say it) |
  | the in-game overlay | `overlay` |
  | `lco-theme` and its mock | all of them: `themes extensions forms osk audio overlay music channels avatar saves online artwork presentmon organizing` |

  `overlay` says that the host can run the guide over a game: NXE says it, the console does not, and it does not say
  that this instance is that guide (that is `Lco.overlay`). NXE lists it only while the overlay is on, and the list can
  change while the app runs, so do not read it just once. Note that the console's own check of a theme (`check_options` in
  `crates/lco-ui/src/app.rs`) accepts only `themes forms osk` in `requires`, so a theme that requires another name is
  reported `requires-missing` there; `[optional] features` is only a hint. Test the data (an empty list, "" or -1 is
  "not known") for what a theme can do without.

### Limits

Images the theme refers to (PNG and JPEG by their header; SVG by the `width` and `height` of its
root element, or its `viewBox`; WebP, GIF and BMP do not load in this build and are a warning) may
be at most 8192 pixels on a side and 40 million pixels each, 120 million in all (`asset-too-large`);
an SVG over 2 MB, or nested more than 64 deep, is refused with the same code, and one with a
DOCTYPE, an ENTITY, or an `href` or `url()` that is not a `#fragment` or `data:` is `asset-escape`; the theme folder at most 20 MB; a `.lcotheme`
at most 20 MB packed and 20 MB unpacked with at most 2000 entries. Links inside a theme folder are
never followed. Image parameters take a relative path inside the theme folder.

### 3.1 Theme API 1.2 (phase 4: library core, Properties, organizing)

1.2 only adds (new struct fields at the end, new structs, three new globals `Presets`, `Manage` and `Rules`, new
callbacks, new values of open strings). A theme written for 1.0 or 1.1 loads unchanged: omitted struct fields take the
type default, and the golden themes `_golden-api1`, `_golden-api11` and `_golden-api12` are compiled against the
current file by the tests (`theme_api_merge_compiles`). What a theme that wants the phase 4 screens needs:

* **`[screens] params = ["organizer", "rules"]`** in `theme.toml` when it overrides `screens/categories.slint` and
  declares `api = "1.2"`: it says the theme draws the pages `organizer:<kind>` and `rules:<id>` of route `categories`. Without
  the key the app treats the theme like a 1.1 theme for those pages and says "This theme cannot show this page". A theme
  that does not override `categories.slint` gets the base theme's pages. (The app reads the key in phase 4, M1.)
* **`[confirm]`** (optional): `background`, `text`, `accent`, `danger` (`#rrggbb`), `radius` and `font-size` (px).
  The confirmation window (deletes, command-like settings, restore, extension questions) is **drawn by the app, not by the
  theme**; this table only gives it your colours. The app checks the contrast and clamps the sizes, and falls back to its own
  palette when a check fails. (The app reads the table in phase 4, M1.)
* **`Nav.zone`**: write it when your focus moves between zones. The new zone names are `filter-sections`, `filter-oneof`, `filter-range`,
  `filter-values`, `presets`, `group-header`, `manage-list`, `rule-tree`, `props-pages`, `props-rows`, `picker-multi`, `osk-suggestions` and
  `empty`; the hint bar follows it.
* Counts are `count` plus `has-count`: when `has-count` is false the number is not known yet, so draw an em dash, never 0.
* `FormRow.unset` (1.2, default false): when true the value is unknown, so draw an em dash and no control position (no Off
  toggle, no rating of 0, no slider at its minimum). Rule editor: A on the Sort or Limit row calls `Rules.edit-sort()` or
  `Rules.edit-limit()`; the app opens the picker or the number entry, a theme never passes a value.
* Call the id versions (`Library.select-tab-id`, `Picker.pick-id`, `Picker.toggle-id`, `Library.cycle-facet`) in new themes.
  `Library.toggle-facet` stays for 1.1 themes with a two-state meaning.

The generated [api-reference.md](api-reference.md) marks every 1.2 member. Rust fills the 1.2 members in phase 4, M1 and M2;
until then they hold their defaults.

### 3.2 Theme API 1.3 (phase perf: grouped views)

1.3 only adds two members to `Library`: `selected-section-index`, the index in `groups` of the section that holds the
selected game, and `selected-in-section`, the selected game's index in that section's `games` (both -1 when the view is
not grouped or nothing is selected). Rust pushes them in the same step as `groups` and `selected-section`, so they never
name another `groups` list. A grouped view puts its focus there without searching the sections (base's `GroupedRows`
binds them to `want-section-index` and `want-in-section`). A theme without the two bindings still works: its grouped
view finds the selected section, and the game only when that tile is built.

### 3.3 Theme API 1.4 (phase 6a: sounds, music, idle)

1.4 adds two members and no route, layer, struct or callback: `Motion.idle` (true while nobody uses the console;
stop ambient motion then) and `Params.aspect` (the declared `[design] aspects` ratio nearest to the window's). The
manifest keys `[sounds]` and `[audio]` are read whatever minor a theme declares. A 1.4 theme is refused by a 1.3
app. The rules are under "Sounds, music and idle" above; `themes/_golden-api14` reads both new members.

### 3.4 Theme API 1.6 (game details, pictures, logo places, decks)

1.6 only adds. (There is no 1.5: that was the number of the NXE theme's own copy of the library, never published; no member says `since 1.5`. See "Versions".) A theme with `api = "1.6"`
is refused by an older console; a theme with a lower number loads unchanged. `themes/_showcase-api16` uses every piece
in two screens; start from it.

* **Pictures and facts of the selected game** need nothing new: `Library.selected.media` has the hero, the logo, the
  wide cover (`banner`) and the icon, `Library.selected.fields` the facts and `Library.selected.screenshots` the small
  screenshots. Every slot has its `has-...`; draw your fallback while it is false.
* **`Online`**: news, the player count and one screenshot in full (`look(index)`, -1 closes it) of the game
  `Online.game-key`. Ask it only while `Online.available`. While `allowed` is false nothing is looked up:
  `request-consent()` makes the **console** ask the user; a theme cannot answer for them. `refresh()` looks again.
* **`Video`**: `Video.request(slot, key)` when your page opens and `Video.release(slot)` when it closes; draw
  `Video.frame` with `VideoSurface` only while `Video.active` and `Video.game-key` is your game. `Online.trailers` is
  the user's switch.
* **`Artwork`**: the picture chooser. `open(key, kind)` starts it, `state` says what to draw ("" is closed), `items` are
  the pictures, `more`/`load-more()` the next page, `choose(id)` saves one, `reset(kind)` goes back to the default,
  `auto()` takes the best of each kind, `close()` ends it. `state == "no-key"` means the user has no SteamGridDB key:
  say so (`message`); a theme never sees the key.
* **`LogoPlaces`**: `place-of(key)` gives the centre (`x`, `y`, 0 to 1 of the window) and the size of the logo; use your
  own place while `set` is false. Each theme has places of its own (1.49). The call is pure, so mix `Lco.revision` into the binding that makes it, or it is not
  made again after a change. The key "" is the place for every game; `own` says the game has one of its own.
* **`Decks`**: `decks` and `walls` are the styles; `use(deck, wall)` picks them, `look(id)` asks for the deck of a
  collection, and `items` gets a `DeckItem` with that id when its pictures are ready. A card's place is in a box of
  420 x 320, in the open deck; multiply by your own scale. Closed, it stands `dx`, `dy` away and turned `dturn` less, so
  animate `c` from 1 to 0 as the tile gets the focus and draw `x + dx * c`, `y + dy * c`, `turn - dturn * c`, turned
  around `px`, `py` (same units, from the card's own corner). `look-wall(id)` asks for the wall, `look-wall("")` drops it.

* **`Saves`**: backups of a game's saves, made by Ludusavi. Draw it only while `available`; while `enabled` is false,
  say that the save backups are off. `look(key)` fills `state`, `message` and `backups`; `back-up(key)` and
  `back-up-all()` make one now, `restore(key, id)` puts one back. The console asks the user before that and copies the
  saves of now first, so a theme needs no question of its own. `busy` is true while something is being done.
  The host may also change a few of Ludusavi's own settings in its Save backups pages (places, games left out,
  redirects, own games, cloud; section 3.5 and "Forms" in section 3.9). Nothing in `Saves` does that: a theme only
  draws the pages the host gives it as a form.

What the user switches (online details, trailers, the IGDB keys) is in Settings, "Game details", in every theme.

### 3.5 Theme API 1.7 (music, source emblems, DLSS, global launch options)

1.7 only adds. A theme with `api = "1.7"` is refused by an older console; a lower number loads unchanged.
`themes/_showcase-api17` uses the new pieces; `themes/_golden-api17` reads every new member.

* **`Music`**: a remote for the desktop's music player (Spotify, over MPRIS). Draw it only while `there`. Call
  `watch(true)` while your player is on screen and `watch(false)` when it goes: only then does `at`/`part` move, are
  the playlists fetched, and is the console's "now playing" notice left out. `items` are the playlists, or "Play all"
  then the songs of `opened`; `activate(index)` opens or plays one, `close()` goes back. Leave the global out and the
  console still tells the user of a new song.
* **The music of a game**: on the pages that show games the console plays the theme song of the selected game (after a
  short rest on it) in place of your route music; `Music.game-music` and `Music.game-key` say so. Nothing to do: your
  `[audio.music]` comes back when the selection moves to a game without one. The user switches it in Settings, Sound.
* **Source emblems**: `Lco.icon("source-<runner>")` for a runner your icon folders lack is the one-colour emblem from
  the user's Lutris; `colorize` it. It is an empty image (width 0) when Lutris has none: draw the runner's name.
* **DLSS**: the Properties form of a Wine game has the page id `dlss` before `organize`. Its rows are ordinary
  `Forms` rows; nothing new to draw.
* **Launch options for every game** (Settings): Lutris's global options of Wine games open as the Properties form, at
  the route `properties` with the params `host:launch-global` (pages `launch`, `runner`, `system`, `dlss`; no
  `organize`). **Ludusavi's own settings** (Tools > Save backups > Settings) open the same way with `host:ludusavi`. Draw them
  as you draw a game's Properties; Back returns to Settings. These params belong to the console: NXE shows the same
  options on pages of its own (see "Forms" in section 3.9), so a theme never builds them itself.

### 3.6 Theme API 1.8 (channels, profile, the avatar, past creations)

1.8 only adds. A theme with `api = "1.8"` is refused by an older console; a lower number loads unchanged.
`themes/_showcase-api18` uses the new pieces; `themes/_golden-api18` reads every new member. These are what the NXE
theme's Home is made of, now open to every theme.

* **`Channels`**: rows of panels for a Home. Each `Channel` has `items` (`ChannelItem`: a game, the last game, the
  profile, a category, a page, an action, a figure, a tip or "more"; a game's picture is `game.cover` when
  `has-game`, `art` is the picture of a category or the profile). Call `front(i)` when the panel in front changes
  (its game becomes `Library.selected`), `select(channel, at)` to switch channels (`at = -1`: where the user left it),
  and `activate(id)` on A. Which channels there are comes from the manifest:

  ```toml
  [[channel]]
  id = "home"
  label = "Home"
  items = ["last", "recent:6", "more"]
  start = true

  [[channel]]
  id = "mine"
  label = "Me"
  items = ["profile", "figures", "tip:themes"]

  [[tip]]
  id = "themes"
  label = "Change the look"
  text = "Themes are in Settings."
  action = "themes"
  ```

  Item tokens: `last`, `profile`, `recent[:n]`, `latest[:n]` (1.49), `all`, `favourites`, `categories`, `running`, `figures`, `more`,
  `search`, `themes`, `settings`, `extensions` (1.47), `power`, `page:library`, `page:hidden`, `hidden` (1.49), `page:downloads` (1.30),
  `page:gallery` (1.42), `page:presentmon`, `page:shaders`, `page:saves` (1.54), `group:categories`, `spotify`, `app:<id>`, `tip:<id>`.
  A game the user hid is in none of them: `page:hidden` leads to the list of those. A tip's `action` is `page:<route>`, `settings`, `settings:<page>`, `search`, `themes` or `power`; the NXE look also knows
  `guide` (opens the guide), `collections` (the Collections page), `sources` (the games by source, as Select in the Games channel),
  `library` (the Game library), `filter` (the Game library with its filter open), `hidden` (Hidden games), `app:<id>`
  (starts an app, `app:browser` or `app:youtube`, as its own panel does) and `hide-welcome` (asks, then sets the console's
  `welcome = false`, which hides the channel with the id `welcome`; Settings › Customization › Dashboard › Welcome
  channel shows it again). Without `[[channel]]` you get recent, all games, favourites and categories. `enabled = false` at a
  `[[channel]]`, a `[[tip]]` or a `[[slot]]` (1.54) switches it off: it stays in the file and is nowhere to be seen.
* **`Profile`**: the account's name and initial, the avatar's portrait, `last` (the game played last) and `facts`
  (games, installed, playtime, last played, favourites, longest: `Field`s with their state). Nothing is made up: a
  fact the console does not know has the state `unknown`.
* **`Avatar`** and the component **`Figure`** (`import { Figure } from "@lco/figure.slint";`): the user's 3D avatar,
  drawn by the console. Put a `Figure { center-x: ..; feet-y: ..; body: ..; }` where it stands; while there is no
  avatar (`Avatar.available` false) it draws a plain outline of a person. `react(place, what)`, `turn(place, by)` and
  `look(place, x, y)` move it; `presets`/`own` and `choose(id)` change it (the console asks before it replaces an
  avatar the user made). Without `Figure`, `Avatar.frame(place, figure, view, height)` is the picture. `[avatar]` in
  the manifest sets how it stands in its box (`fill`, `feet`, `fov`, `eye`, `mirror`, `mirror_length`, `shadow`,
  `fps` 30 or 60). The figure costs nothing until a theme draws one.
* **`Creations`**: the avatars the user made before (`list`, the first `in-own` of them are in use), and `shelf`, a
  ready `Channel` of them. `forget(id)` removes one after the console asks.

### 3.7 Theme API 1.9 (the look as data, slots, motion, pages, the guide over a game)

1.9 only adds. A theme with `api = "1.9"` is refused by an older app; a lower number loads unchanged, and the checker
warns `api-member-newer` when such a theme already uses a 1.9 member (see "Versions"). Most of 1.9 is what the NXE
theme's own copy of the library had and the public file lacked, now open to every theme. `themes/_golden-api19`
reads every new member.

* **`Tokens` and `[tokens]`**: the look as data. `theme.toml` has a `[tokens]` table (colours as `#rrggbb` or
  `#rrggbbaa`, lengths in pixels of your `[design] height`, `font` and `font-title` as a family or `slot:<id>`); a
  variant or a palette may set the same names, and the user's own change comes last. Read `Tokens.accent` and the
  rest in a screen: a change arrives while the theme runs. Every token has a value (what nobody set is worked out
  from `background`, `text` and `accent`). `Style.st` of `@lco/style.slint` is a `WStyle` made of the tokens: pass it
  as `st` to a widget that should follow them (the widgets' own default is still `WDefaults.dracula`).
  A name in `[tokens]` that `Tokens` lacks is ignored, and `lco-theme check` warns `token-unknown`.
* **Drop-in slots**: `[[slot]]` (`id`, `kind` picture, font, sound or music, `label`, `help`, `size`, `file`,
  `fallback`) declares a file the user may put in place of yours. `Themes.slots` lists them as `DropSlot` with the
  `state` ("user", "theme" or "none") and `Themes.open-user-folder()` opens the folder (it counts only after a press
  the host saw, once a second at most). `Lco.asset(id)` draws a picture slot, `Lco.asset-source(id)` says whose file
  stands behind any slot (ask first: with none, `asset` draws a grey checker), `Lco.font(id)` is the family behind a font
  slot. Mix `Lco.revision` into a binding that uses them. A `[[tip]]` has a `picture`: the id of a slot, an
  `[assets]` key or a file of the theme. Warnings: `slot-undeclared` (an id your sources use that nothing declares),
  `slot-file` (a `fallback` or `file` that is not in the theme folder) and `tip-picture` (a `[[tip]] picture` that is
  neither a declared slot id nor a file).
* **Pixels**: `Lco.design-height` (1080 unless `[design] height` says otherwise), `Lco.design-width` (`[design] width`, 0 = any)
  and `Lco.px`, one pixel of that design. `420 * Lco.px` is right at every window size, and with a design width a
  window narrower than the design (4:3, 5:4) shrinks the pixel so the design still fits.
* **Motion**: `[motion]` has the times in whole milliseconds (`focus_ms move_ms panel_ms page_ms leave_ms stagger_ms
  hero_ms`) and the curve names (`focus_curve panel_curve page_curve`). `Motion.focus-ms` and the others are the times as
  designed; `Motion.focus`, `move`, `panel`, `page`, `leave`, `stagger` and `hero` are ready durations already scaled by
  the user's motion setting (0 when motion is reduced). `Curves.by-name(Motion.focus-curve)` of `@lco/motion.slint`
  gives the easing. The NXE host also reads `start_ms` and `toast_ms`. `@lco/motion.slint` has the helpers
  (`Spring`, `Stagger`, `Table`).
* **Starting**: `Lco.starting` is true for `[motion] start_ms` after the app started, and again after a game has ended,
  until the first key; `Lco.returning` says it is the second case. Never after a theme switch or a reload, never under
  reduced motion, and it holds no key back. After a game (1.53) it is said the moment the game's window closes; the game leaves
  `Session.running` seconds later. When Home stood in front as the game ended only `returning` is said: play nothing, for the
  user is looking at it, but go back to the place of the game if your Home has one.
* **Pages of the theme's own**: `[screens] pages = ["group", "first", ...]` names pages that your Home file draws while
  `Nav.page` has that name (`Nav.open-page(name)` opens one; B goes back; `recall` and `leaving` work). Two names mean
  something to the app: "group" (the second level of channels, `Channels.sub`) and "first" (opened once, the first time
  the look is used). Needs your own entry file. `[screens] after_game = "stay" | "home"` says where the console stands
  when a game has ended. `Nav.root-index` is the place of the page in `[nav] roots`, `Nav.step-root(d, wrap)` moves it,
  `Nav.focus-gen` goes up on each `lco-focus()` for a screen that is not the root, and `Nav.leaving` and `leaving-page`
  name the page that plays its exit for `[motion] leave_ms` (draw it as well: `if Nav.route == "home" ||
  Nav.leaving == "home"`). `@lco/page.slint` has `Page`, the root of a screen, which takes the keys when its page or layer
  is on top and does what B must do.
* **Params without a property**: `Params.color(key)`, `num(key)`, `flag(key)` and `text(key)` read a `[[param]]` by its
  key and follow its changes; no property on the root is needed. An unknown key is transparent, 0, false or "" and
  `lco-theme check` warns `param-of-undeclared` for a literal key no `[[param]]` declares. The console's own settings
  (1.49: `lco_themes::vocab::CONSOLE_SETTINGS`, such as `trailer`) are read in the same way, except those the theme leaves
  out with `[settings] without`.
* **Input**: `Input.down` is the button held now ("a" ... "select", "" = none; for drawing, never for logic) and
  `Input.pad-battery` the pad's own battery in percent (-1 = no pad, a cable or not known; never invented).
  `[input] repeat_delay_ms` and `repeat_ms` set how a held direction repeats (30 to 5000, integers only).
  `[hints]` gives the words of the prompt bar by zone for a host that draws the theme's own bar.
* **What only NXE does today.** `Lco.starting` and `Lco.returning` stay false in the console (it has no start moment);
  `[motion] start_ms` and `toast_ms` and `[screens] after_game` are read by NXE only (the console never reads them);
  `Input.down` is filled by NXE and stays "" in the console and in the overlay; `Input.pad-battery` is -1 in every host
  before 1.43 (since then it is read, see section 3.35). Draw what an empty or default value means as "not there".
* **Channels**: `Channels.options(id)` (Start: the menu of that panel) and the second level: `sub`, `sub-current`,
  `group` ("categories" or "sources"), `group-label` and `group-detail`. After `activate()` of a group, a category or a
  source the app opens the page named "group" if the theme declares one, else its own list page.
  `ChannelItem` ids may also be "source:<id>" and "group:<id>" (compare ids, never indexes).
* **The start of a game**: NXE goes to the route `splash` when a game starts and back when it has ended or failed (the console
  does not have the route). The page stands until the game's own window has filled its screen for a few seconds, however long Steam
  and the game take; then the route is `home` again (`Nav.action` "none"), behind the game, where nobody sees the change. So it can
  stand for a minute and more: give it something that moves slowly, draw `Session.splash.line`, and never leave it by a timer.
  `[launch] page` is declared and checked by the schema, but no host reads it yet: NXE always goes to
  `splash`, the console never does, whatever it says. Do not rely on it to turn the splash on or off. `Session.cancel-launch()` and the Steam prompts are in section 3.8.
* **Overlay**: `Lco.overlay` and `[overlay] file`, the guide over a running game: see "The guide over a running game" below
  and `docs/overlay-api.md`. Since 1.49 the console starts the overlay with the file of the theme it shows, and with NXE's when that theme names none. A theme with a `guide/guide-view.slint` still names an `[overlay] file` (the overlay finds the theme from the file it is started with); an `[overlay] file` that is not a file of the theme is the warning `overlay-file`, and a guide without that key or without the other files the overlay draws it with is the warning `overlay-guide`.
* **New files of `@lco`**: `motion.slint`, `page.slint`, `shelf.slint`, `style.slint` and `text.slint`. Importing one in a
  theme that declares an older minor is a use of 1.9.
* **Checks that 1.9 adds** (all warnings): `api-member-newer`, `overlay-file`, `tip-picture`, `slot-undeclared`,
  `slot-file`, `token-unknown` and `param-of-undeclared`. The list of features that `requires` may name grew too (see
  "Versions").

### 3.8 Rules every host follows (actions, dialogs, starting a game)

These are not new members but rules that 1.9 writes down, because the console and NXE differ in details and a theme must
work on both.

* **Action ids are opaque.** `Actions.main`, `Actions.power` and the other lists hold the actions the host offers; the
  ids differ from host to host and grow over time (an older theme cannot know an id a newer host adds). A theme draws
  every row in the order it is given and calls `Actions.invoke(id)` with the id; it never matches an id to decide what
  a row is, where it goes or whether to leave it out. Read the flags and the `group`: `danger`, `checked`, `enabled`,
  `quit`. The ids in use are listed at `ActionItem` in the reference. What 1.9 adds there:
  * `nav.resume` (Return to game) and `nav.quit-game` (Quit game) come first on the user's tab while a game runs, in the
    console too. While an app of the Apps channel runs they say "Return to app" and "Close app" in a theme whose guide has cards (1.49: `[overlay] cards = true`); in any other they keep the game's words. `nav.controllers` (1.27) is the one Controllers row of the player's tab; it opens the Controller order page (`nav.controller-order`, `nav.controller-settings` and `nav.layout` still work as ids but are no longer rows). The host answers `Actions.invoke`
    for them itself.
  * **`ActionItem.quit`** is true for the one row that ends the console itself (`app.exit` in the console, `power.quit` in
    NXE). A theme over a running game leaves it out. Read the flag, not the id: an older version of the NXE theme matched
    `power.quit`, which the console does not have.
  * `pause.resume` and `pause.quit`, and `Actions.pause`, are legacy.
* **Dialogs.** The host owns the buttons and their order. The theme draws `DialogSpec.buttons` in the order given, puts
  the bar on `default-index`, paints `danger-index` as the destructive button, makes B select `cancel-index`, and
  reports only the index that was pressed with `Dialog.respond(i)`. It never decides which index means Yes: the console
  orders `["Cancel", "Stop"]` (default 0, danger 1) and NXE `["Stop", "Cancel"]` (default 1, danger 0), and a theme
  that hard-codes "1 is Yes" cancels every NXE question. The console counts its action answer only after an accept
  press it saw and 300 ms on screen; NXE does not gate. `DialogSpec.id` is opaque: compare it only to "" or to the
  id you saw before, to know that the spec was replaced in place. The texts and the button words are the host's.
  A quit or power question over a game comes from the host too (`lco_core::guide`: "Stop" and "Cancel", or "Restart"
  or "Shut down" and "Cancel", Cancel last and the default).
* **Steam prompts and the start of a game.** NXE sits on Steam's own prompts and shows them as dialogs:
  `steam-eula` is a `confirm` whose body is the licence text (up to 30000 characters) with the buttons Accept, Decline
  and Open in Steam; `steam-shaders` is a `progress` dialog that has buttons (Skip and Cancel launch) and
  a `progress` of -1 while the amount is not known; `steam-start` (1.59) asks which way to start a game that has more than
  one and has `choices`, see section 3.60. Because of them a theme must (a) scroll or cut a long `body` and
  keep the buttons in view, (b) draw buttons on a progress dialog and let `cancel-index` pick one, (c) draw a busy bar
  for `progress == -1`, and (d) keep the cursor on its button when the host replaces the spec in place (about every
  300 ms, same `id`, `kind`, `title` and number of buttons, a new `body` or `progress`), without playing the open
  animation again. `SplashInfo` has `active`, `key`, `name`, `art`, `has-art`, `logo`, `has-logo`, `status`, `elapsed-s`,
  `slow`, `failed`, `message` and `can-cancel` (NXE fills `active`, `key`, `name`, `status`, `slow`, `failed`, `message` and
  `can-cancel`, and leaves `art`, `logo` and `elapsed-s` empty; draw nothing for an empty text or picture. Since 1.49 a theme of its own gets `art`, the game's wide picture, and `logo` with `has-art` and `has-logo`, as far as there are any; either may come a moment after the page, so let it fade in. Not for an app). B on the splash calls `Session.cancel-launch()`: the launch ends (Play works again at once), and so does a
  game that is there already but has no window yet. A game that has the screen goes on.
  `Session.stop(key)` asks the host to stop a game and, once the user confirms, kills it (SIGKILL: there is no soft stop;
  for a Steam game only the subtree of the reaper Steam started for it, never Steam itself).
* **Host-optional fields.** A host fills what it knows and leaves the rest at the default; a theme draws nothing for
  an empty value. `RunningInfo.state` in NXE is only "running" (a game is in the list once it has a window), and
  `uptime-text` is "" before 1.49. `System` fields are optional for every host: the console fills `time-text` ("9:41pm") and `clock-24h` (false);
  NXE and the overlay fill `time-text` (12 hour, "3:05 PM"), `clock-24h` (false), `date-text`, `user-name` and
  `user-initial`. Nobody fills
  `volume`. Since 1.57 NXE and the overlay fill `battery-pct`, `charging`, `net-ok`, `net-kind` and `net-level` (3.58).
  Read `clock-24h` to know which text `time-text` is.

### 3.9 Forms, and what is public and what is NXE-private

* **Forms.** `Form.id` is "settings", "properties:<game-key>", "ext:<id>", "theme:<id>" (open); since 1.9 also
  "properties:layout:<key>" (NXE: a game's controller layout). Match the start of the id.
  `Form.page-ids` is an open vocabulary: draw an id you do not know like any other page. NXE's launch options of a
  game use `launch`, then the pages of the global launch options (`host:launch-global`) in the same order: `wine`
  (Wine games) or `runner` (other runners), `env`, `sys:<Group>` (one page for each larger group of system options),
  `dlss` and `misc` (one page of section rows for the smaller Wine, Lutris, display, CPU, audio and input groups). The
  global ones have an empty `save-label`: each change is written by itself a moment after it is made; a controller
  layout uses `buttons`, `sticks` and `gyro`; Settings uses the ids of its own pages. The console uses `launch`, `runner`, `system`, `advanced`, `dlss` and `organize`.
  The params of the route `properties` depend on the host (the console: a game key, `host:launch-global` and
  `host:ludusavi`; NXE: `layout:<key>`); a theme draws `Forms.current` and never builds them. The host does
  change some of Ludusavi's own settings (its `config.yaml`: the stores and roots, the ignored games, paths and
  registry, screenshots, which store clouds are left to the store, and path redirects) where the user sets them in its Save backups pages
  (the console in the form at `host:ludusavi`, NXE in its Settings pages). A copy of the file as it was is kept
  beside it before the first change (`lco-media/src/ludusavi.rs`). Saying that Ludusavi's own settings are never
  written would be wrong. `Form.page-icons` has "dirty"
  for a page that holds changed rows.
* **Public.** Everything in `themes/lco/api.slint` and the files of `@lco`, the manifest tables of the schema, and the
  contract of `GuideView` in "The guide over a running game" below. A theme for any host may use them (check the minor with
  `Lco.api-minor`).
* **NXE-private.** See section 3.11: what stays private and what is the public global since 1.10.

### 3.10 Per-host coverage

Three hosts fill the API and none fills all of it. "yes" means the host fills the data and answers the callbacks,
"part" means some of it, "no" means the host leaves the defaults. The generated [api-reference.md](api-reference.md)
says what each member is; this table says who answers it.

| Globals | Console | NXE | In-game overlay |
|---|---|---|---|
| `Lco`, `Motion`, `Params`, `Tokens` | yes | yes (`Tokens` and `Motion` come from the theme's own look) | part (`Lco.overlay`, seeded tokens) |
| `Nav`, `Library`, `Search`, `Actions`, `Dialog`, `Picker`, `Toasts` | yes | yes (a page it cannot show is refused: "This page does not work in NXE yet."; the layers `picker`, `filter` and `pause` are refused: "This does not work in NXE yet.") | part (the guide's own rows; `Dialog` is not seeded there, see the `Lco.overlay` comment in api.slint) |
| `Forms`, `TextEntry` | yes | yes (its own Settings pages and keys) | `TextEntry` yes (typing over the web browser, the name of a layout profile), `Forms` no |
| `Music`, `Online`, `Artwork`, `Creations`, `Decks`, `LogoPlaces` | yes (`Online` facts when it can look things up) | yes since 1.10 (before that NXE kept private copies of them; `LogoPlaces.set-at` keeps pin and anchor for the place of all games, and holds a game's own place by its middle; since 1.17 NXE's logo editor runs on `LogoEditor` and `LogoPlaces`, and the NXE host answers `place-of` and `reset`, see 3.11; a host that places nothing keeps the usual place) | no |
| `Saves` | yes when the saves tool is found | yes since 1.14 when Ludusavi is found (`Lco.has("saves")`; its own Save backups pages stay too) | no |
| `Profile` | yes | yes | part (`name`, `initial`, `has-picture` and `picture`) |
| `Avatar`, `Channels` | yes | yes | no |
| `Achievements` | yes | part (the data of a game's page; the route `achievements` is refused) | no |
| `Stats`, `Reader` | yes | no (the pages `stats` and `reader` are refused) | no |
| `Attract` | yes | part (NXE draws its attract mode itself; the route `attract` is refused) | no |
| `Intros`, `Pads` (1.10) | `available: false`, `managed: false` | yes | no |
| `Frames` (1.12) | `available: false` | yes when PresentMon for Linux is installed (`Lco.has("presentmon")`), else `available: false` | no |
| `Modes` (1.13) | `available: false` | yes (`Lco.has("modes")`) | no |
| `PadTest`, `GuidePages` (1.14) | `active: false`, empty | yes | no (its guide's pages come through `GuideView`: `sub` and `page-*`) |

**Exposed by the console but not used by NXE.** NXE draws what it has its own look for. The console fills these and the
NXE theme leaves them alone or refuses them:

* `Stats` and `Reader`, and the pages `stats`, `reader`, `discovery` and `theme-builder`.
* The layers `picker`, `filter` and `pause`. NXE answers `context-menu`, `submenu`, `main-menu`, `logo`, `power`,
  `dialog`, `osk`, `text-entry` and `add-to-category`.
* The callbacks the console ignores or only writes to its debug log: a theme may call them and nothing happens.
* The feature string `space`, which NXE says and no theme or host reads. It stays for older NXE themes.

A theme that is not NXE draws what the public lists give it and ignores the rest. A theme that wants a row of the
table marked "no" tests the data (an empty list, "" or -1 is "not known") or `Lco.has`, never the host's name.

### 3.11 What is NXE-private

Things the NXE theme and the NXE host share and that no other theme can rely on:

* The globals of `nxe/nxe/components/look.slint` that stay private: `Look`, `Clock`, `Mouse`, `Behind` (only the theme's own
  cross-fade and logo-editor state since 1.17), `Test`, `Faces` and `NxeLogoGeometry` (a place in NXE's own pixels; a helper that
  works on NXE's own `NxeLogoSpot` struct). Since 1.21 the logo editor's draft is the host's (`LogoEditor.draft` and the
  rest); `NxeLogoDraft` is gone.
  Since 1.17 the game page reads `GamePage`, `Library.selected.media` and `Online`, the backdrop reads `Scenery` and `WideCovers`,
  the logo editor runs on `LogoEditor` and `LogoPlaces` (the NXE host answers `place-of` and `reset`), and NXE's blank
  pictures are `Blanks`; `Wide` and `PageFacts` are gone.
* The globals that were private copies of a public one before 1.10 and are now the public one: `NxeCreations` is
  `Creations`, `NxeDecks` is `Decks`, `Pictures` is `Artwork`, `Spotify` is `Music`, and `Intros` is the public `Intros`
  (`available`, and `seen(index)` takes the tile index).
* The NXE host's own action ids (the collection actions `coll.new`, `coll.rename`, `coll.delete`, `coll.games`,
  `coll.pick`, `coll.show`, the rows of the More options menu), the ids of its Settings pages and their keys, its dialog
  ids, and the parts of its guide view that the overlay does not use (quick launch and the now-playing knobs).

### 3.12 Theme API 1.10: the route `pictures`, the layer `logo` and the golden theme

1.10 only adds. A theme with `api = "1.10"` is refused by an older app; a lower number loads unchanged, and the checker warns `api-member-newer` when such a theme already uses a 1.10 member (see "Versions"). The members themselves (Intro, Intros, Pads, Decks.find and revision, Params.options-of and preview, LogoPlaces.set-at, DialogSpec.subject-*, RunningInfo.tile-generated) are listed here; the table of 3.10 says which host fills them.

  * `Intro` and `Intros`: the boot intro and the intro store. Foyer fills `Intro`. It has no store since 1.64, so `Intros.available` is false: the user's own videos lie in a folder that the settings page `intro` opens.
  * `Pads`: the game pads the host knows (`items`, `managed`, `busy`, `identify`, `move` to an absolute index). NXE only; the console gives `items = []`, `managed = false`.
  * `Decks.find(id)` and `Decks.revision`: where the deck of an id stands (1 and up = `items[n - 1]`, -1 = asked for and being made, 0 = no deck of it here: never asked, nothing came of it, or it fell out of what the host keeps). Both NXE and the console answer it.
  * `Params.options-of(key)` and `Params.options(key)` (the same, following `revision`): the choices of a select parameter, the saved one `checked`. NXE and the console answer it from the `[[param]]` of the active theme; the overlay answers an empty list. `Params.preview(key, id)` shows a choice without saving it, "" ends it: NXE does this for "backdrop" only (its theme picker uses both), the console and the overlay do nothing.
  * `LogoPlaces.set-at(key, pin, x, y, ax, ay, size)`: a place with its anchor. The console stores x, y and size, takes pin 1 as `reset` and keeps no anchor (`place-of` answers 0.5, 0.5). NXE keeps pin and anchor for the place of all games (key "") and holds a game's own place by its middle.
  * `DialogSpec.subject-name`, `subject-picture`, `subject-has-picture` and `subject-initial` (the initial only when there is a name and no picture): what a dialog is about, for the "Stop this game?" dialog. NXE and the console fill them. 1.15 adds `subject-kind` ("game" or "app", section 3.17).
  * `RunningInfo.tile-generated`: the tile of the running game is a generated one. NXE and the console fill it.
  * Avatar ids `figure:past:<n>` for `Avatar.choose` and `Creations.forget`: a past creation by its place in the list.

* **Route `pictures` and layer `logo`.** Every theme gets a file for each (`screens/pictures.slint` and `screens/logo.slint`; the base theme and the bundled looks have thin ones with a placeholder, and the removed (2026-12-19) `lco-theme conformance` asks for them). Only NXE opens them: the console refuses both, so a theme need not draw them beyond the placeholder. List the two ids in `[screens] implemented` once the files draw something.
* **The golden theme.** `themes/_golden-api110` reads every member 1.10 added, and `themes/_golden-api110/members-1.10.txt` is the list of the whole 1.10 surface (written by `write_the_1_10_snapshot`); a later 1.x change that drops or retypes one of them stops that theme from compiling. The per-member gate of `lco-theme check` uses the snapshots to tell which minor a member came with.

### 3.13 Theme API 1.11: choices by id

1.11 only adds two callbacks to `Forms`. A theme with `api = "1.11"` is refused by an older app; a lower number loads unchanged, and the checker warns `api-member-newer` when such a theme already calls one of them (they are in no snapshot, so the gate counts them as the minor being built).

  * `Forms.choose-id(row, id)`: choose a `choice` row's entry by its `Choice.id` instead of its index, for a picker that draws the choices its own way and need not know their order (NXE's on-screen controller and keyboard for a controller button's target). Every host answers it like `choose`; an id the row does not have does nothing.
  * `Forms.toggle-id(row, id)`: flip an entry by its id. On a `multichoice` row it is `toggle-choice` by id. On a controller-layout target row of NXE it adds the key or mouse button to the ones the pad button presses together (a chord of 2 to 4), or takes it out again; the host refuses more than it can hold and says so in the row's warning.
### 3.14 Frames (1.12): PresentMon sessions

1.12 only adds. A theme with `api = "1.12"` is refused by an older app; a lower number loads unchanged, and the checker warns `api-member-newer` when such a theme already uses a 1.12 member (the 1.11 surface is kept in `themes/_golden-api111/members-1.11.txt`; what 1.12 added is read by `themes/_golden-api112`).

PresentMon for Linux is a Vulkan layer that records how long every frame of a game took. Its desktop app has a Captures page: a list of recorded sessions, five figures of the one you open, a panel about the variable refresh rate (VRR), a frame-time chart with a histogram, and a comparison of several sessions. The global `Frames` carries the same data, so a theme can draw such a page of its own.

  * The structs: `FrameSession` (one recorded play session: `title`, `when`, `length`, `fps`, `limit`, `size`, `picked`, `live`, `game`), `FrameGame` (one game of them: `title`, `count`, `first`, `front`, `when`, `fps`, `level`, `live`, `picked`), `FrameTile` (one figure: `id`, `label`, `value`, `unit`, `sub`, `level`), `FrameTick` (a mark on an axis: `at` from 0 to 1, `text`) and `FrameCompareRow` (one figure across the compared sessions: `values`, `deltas`, `better`, one entry per session). Every text is already formatted by the host ("141", "7.09 ms per frame", "-32 %"); a theme draws it as it is.
  * The data: `Frames.available` (false: draw nothing for it), `title`, `subtitle`, the list `sessions` grouped by game (a game's sessions together, newest first; `games[g].first` to `games[g].first + games[g].count - 1`) and the list `games` (most recently played first, so a page can show one row for each game and open its sessions), and `selected` (an index of `sessions`, -1 none; `Frames.select(-1)` shows none) with `loading` and `note` (why there is nothing to show). For the selected session: `heading`, `detail`, five `tiles`, the VRR panel (`vrr-*`, with the optional scale `vrr-scale-shown`, `vrr-low`, `vrr-high`, `vrr-at`), the chart (`chart-frames` and `chart-display` are Path commands in a 1000 x 1000 box: `Path { commands: Frames.chart-frames; viewbox-width: 1000; viewbox-height: 1000; }`; `chart-y`, `chart-x`, `chart-legend`), the histogram (`histogram` bar heights from 0 to 1, `histogram-x`) and `warnings`. With two or more sessions picked, `comparing` is true and `compare-title`, `compare-heads`, `compare` and `compare-paths` hold the comparison.
  * The callbacks: `Frames.select(i)` shows a session, `Frames.pick(i)` adds it to or takes it out of the comparison (at most 6), `Frames.remove(i)` moves its file to the trash, `Frames.clear-picks()` empties the comparison.
  * Who fills it: NXE, when PresentMon for Linux is installed; it also lists the feature word `presentmon` then (`Lco.has("presentmon")`) and shows the data on the page `presentmon` of the route `home` (the params are the game key; "" is every game, a key is one game: a single row). The console and the in-game overlay leave the defaults (`available` false, `selected` -1, `vrr-level` -1, everything else empty). The mock of `lco-theme` fills a full page (five sessions of two games, one of them live, a chart, a histogram and a comparison of two sessions, with `comparing` false).
  * The launch options of a game get a page id `presentmon` (frame limit, sync, overlay, recording) between `dlss` and `misc`, in `Form.page-ids`; it is NXE only and is listed for every game that has the Environment page; when PresentMon for Linux is not installed it shows a "not installed" row, so use the feature word `presentmon` to know whether it is installed. Draw it like any page id you do not know.

### 3.15 Modes (1.13): the graphics modes of a game

1.13 only adds. A theme with `api = "1.13"` is refused by an older app; a lower number loads unchanged, and the checker warns `api-member-newer` when such a theme already uses a 1.13 member (the 1.12 surface is kept in `themes/_golden-api112/members-1.12.txt`; what 1.13 added is read by `themes/_golden-api113`).

A console game has a Performance and a Fidelity mode. A PC game has its own graphics settings instead, in settings files and registry values. A graphics mode is those settings as they stood when the user kept them under a name; putting a mode on writes them back into the game. The host knows where each game keeps its settings (a list in the format of the Ludusavi manifest). The global `Modes` carries the modes of one game, so a theme can draw a page or a switch of its own.

  * The struct: `GraphicsMode` (`id`, `name`, `on-now`: the game has exactly these settings now, `last-used`: it was the last one put on, `when-text`: when it was kept). Two modes kept from the same settings are both `on-now`; after the user changes a setting in the game none is, and `last-used` still tells which one was put on last.
  * The data: `Modes.available` (false: draw nothing for it), `game-key` (the game `look` asked for), `state` ("" nothing asked, "ready" there are modes, "none" no mode kept yet, "unwritten" the game has not written its settings yet and must be started once, "unknown" the host does not know where this game keeps its settings; draw a state you do not know like "unknown"), `message` (the last outcome, "Performance is on", or why nothing can be done, "Close the game first."), the list `modes`, `suggested-name` (the first of Performance, Fidelity and Balanced that no mode has, "" when all are taken) and `can-put-back`.
  * The callbacks: `Modes.look(key)` asks for a game's modes ("" lets it go; ask again when the page shows again, the game may have run since), `Modes.use(key, id)` writes a mode's settings into the game, `Modes.save(key, name)` keeps the settings as they are now under a name (1 to 24 characters), `Modes.remove(key, id)` lets a kept mode go, `Modes.put-back(key)` writes back what the game had before the last mode was put on. Every one answers through the properties: after a callback the host fills `modes`, `message` and `can-put-back` anew.
  * What the host does itself, so a theme must not: it refuses to write while the game runs (a game holds its settings while it runs and writes them when it closes) and says so in a toast and in `message`; it asks in a dialog before `save` replaces a mode of the same name and before `remove`; it tells every outcome in a toast. A theme has no question of its own to draw.
  * Who fills it: NXE; it lists the feature word `modes` (`Lco.has("modes")`) and has its own page too: the action `game.modes` (Graphics modes, in a game's More options, listed only for a game whose settings it knows) opens a menu with the same doing. The console and the in-game overlay leave the defaults (`available` false, everything else empty). The mock of `lco-theme` fills two modes of the mock game (Performance on, Fidelity), `state` "ready" and `can-put-back` true.

### 3.16 Pages a theme could not draw before (1.14)

1.14 only adds. A theme with `api = "1.14"` is refused by an older app; a lower number loads unchanged, and the checker warns `api-member-newer` when such a theme already uses a 1.14 member (the 1.13 surface is kept in `themes/_golden-api113/members-1.13.txt`; what 1.14 added is read by `themes/_golden-api114`). Before 1.14 NXE drew these from globals of its own, so no other theme could:

  * `PadTest`: the live state of one pad while the user tests it (Settings, Controllers, Test Device Inputs). `active` says to draw it; `title`, `family` and `model` (which art: `xbox`, `ds4`, `dualsense`), the pressed `buttons` as bits, the sticks `lx ly rx ry` and triggers `lt rt` (-1 to 1, 0 to 1), the dead zones `dz-*` while `show-zones`, and `leave` (0 to 1) while B is held to leave. The host fills it about 60 times a second; a theme only draws it.
  * `GuidePages`: the guide's own pages (controller order and the like). `sub` names the page ("" none), `items` are `GuideRow`s (a pad's slot, its family, `up`/`down`/`ident` for the order arrows and the find light), `current`, `cell` and `pressed` say where the cursor is, `heading` and `note` the words around it. `activate(i)`, `activate-cell(i, cell)`, `pointed(i, cell)` and `key(name)` answer the user; the host does the moving and saving.
  * `Forms.facts-title`, `facts` (`FormFact`: `label`, `value`, `note`, `kind` "" | good | warn | bad) and `facts-foot`: a Details panel beside a form, for rows that only tell and cannot be changed. `Forms.cursor-page` and `cursor-row` tell where the host put the cursor when a form opens again, so a theme can start there.
  * The order of the rows: the host puts the rows of the kind `toggle` after the others within each part of a settings page (a part begins at a `section` row), so a theme draws `Forms.rows` in the order it gets them. The pages of the launch options keep the order Lutris gives them.
  * `FormRow.glyph`: the control a row stands for on a pad layout page (`a`, `lb`, `ls`, `dpad-up`, ... ; "" when it is none), so a theme draws the right button sign beside it.
  * `Field.rank`: how much a fact of a game's page matters, higher first, 0 for the rest. NXE now fills `GameDetail.fields` with real kinds and numbers (durations in hours in `num`, `disk_size` in bytes, dates in unix seconds, review percent) and ranks `protondb_tier` 5, `players` 4, `reviews` 3, `playtime` 2, `disk_size` 1. A theme that has room for three facts takes the three highest.
  * `Saves`: NXE fills it the way the console does (section 3.4) and lists `saves` in `Lco.features` when it finds Ludusavi. Its own Save backups pages stay.

### 3.17 Game or app (1.15)

1.15 only adds one field. A theme with `api = "1.15"` is refused by an older app; a lower number loads unchanged (the 1.14 surface is kept in `themes/_golden-api114/members-1.14.txt`; what 1.15 added is read by `themes/_golden-api115`).

  * `DialogSpec.subject-kind`: what the one thing a question is about is: `game` (a game of the library, or one Steam runs), `app` (an app of the Apps channel, such as YouTube) or "" (the question is about no one thing). The vocabulary is open: treat a word you do not know as `game`. The host already words `title`, `body` and `buttons` for it (a game: "Stop Halo?", "What you have not saved in the game is lost.", Stop / Cancel; an app: "Close YouTube?", "Anything playing in it stops.", Close / Cancel), so a theme that shows `title` needs nothing. Read the field only to word a title of your own: NXE's compact stop panel shows "Close the app?" for an app instead of its fixed "Stop the game?".

### 3.18 What NXE drew from globals of its own (1.17)

1.17 only adds. A theme with `api = "1.17"` is refused by an older app; a lower number loads unchanged (the 1.15 surface is kept in `themes/_golden-api115/members-1.15.txt`; what 1.17 added is read by `themes/_golden-api117`). 1.16 adds nothing to this file: the number is held for the API of the built-in web browser (the Apps channel). Before 1.17 NXE read these from private globals of its own (`PageFacts`, `Behind`, `Wide`), so another theme could not draw them; the NXE host now fills the public ones and NXE reads only those.

  * `GamePage`: the facts of a game's page, worked out by the host for `Library.selected` (`game-key` says which game, a moment after the selection). `line` (developer, release date and genre in one line), `about`, `tier` (the ProtonDB tier, lower case, open), `played-hours`, the hours to beat it `beat-main`, `beat-extras` and `beat-all` (to the half hour, 0 = unknown, each 0 unless more than the one before), `beat-words` over a bar of them, `fresh` (how many of `Online.news` are new). Lists of `Field`s picked for the layouts a theme may want: `tiles` (the four that matter most), `more` (every other fact), `glance` (four when the hours to beat it are known, else seven), `strip` (up to four small ones) and `details` (every fact, plus "You also have" for a franchise). A theme picks a list; it does not choose or order facts itself.
  * `Field.verdict` ("" | `good` | `ok` | `bad`, open) says how good a value is, as the host judges it (a ProtonDB tier, a review score), so a theme colours it without knowing the scale; `Field.live` marks a value that is live now (players online). NXE fills both in every `Field` it makes; the console leaves them "" and false for now.
  * `Scenery`: the art behind the screen. `key` says what it is of (`game:<Game.key>`, `wall:<ChannelItem.id>` for a wall of a category's covers, or ""), `art` and `logo` the pictures, `has-art` and `has-logo` whether to draw them (false: fade out; the last picture may still be there), and `art-revision`/`logo-revision` count up with each new picture, so start a fade on `changed art-revision`. `logo-place` is a `LogoPlace` and is written before `logo-revision` counts up; `pin` 1 means where the theme always draws it.
  * `WideCovers.items`: the wide covers of the row in front, as slots (`WideCover`: `key`, `at`, `image`, `has-image`). The host fills a slot for the game in front after a short wait and keeps it until it needs the slot again. Open the panel of the item whose game key and place match a slot's `key` and `at`.
  * `LogoEditor`: the page where the user moves a game's logo. The host opens it (`open`, `key`, `name`, and `alone` when no art is behind it, so draw `Scenery` on the page). Up to 1.20 the theme keeps the draft while the user moves it (since 1.21 the host keeps it, see section 3.22), saves through `LogoPlaces` (`set-at` or `reset` the game's own place, `set-at` the place of all games with key ""), then calls `finish("save")`; the host says so, plays the sound and closes the page. NXE answers `LogoPlaces.place-of` and `reset` since 1.17.
  * `Params.preview-key` and `preview-id`: what a host that previews a parameter shows now (NXE's backdrop picker sets them while the user moves over the skies), so a theme draws the previewed value instead of the saved one.
  * `Blanks`: an empty value of every struct of the contract, one `out` property per struct in kebab case. It is for a host that builds values in an interpreted theme; a theme has no use for it.
  * `Library.selected`, `Online` and `LogoPlaces` are unchanged but NXE now fills more of them: `media` (hero and logo) and `shots` of `Library.selected`, `Online.shot`, `has-shot`, `shot-index` and `look`, as the console does.

### 3.19 The web browser (1.18)

1.18 only adds. A theme with `api = "1.18"` is refused by an older app; a lower number loads unchanged (the 1.17 surface is kept in `themes/_golden-api117/members-1.17.txt`; what 1.18 added is read by `themes/_golden-api118`). The Apps channel holds programs that the host runs and stops like games: the web browser (`app:browser`) and YouTube in its TV look (`app:youtube`). Up to 1.17 NXE drew the browser's bar from properties of the overlay's own window, so no other theme could draw it; the overlay host now fills the public `Browser` global and NXE's guide reads only that.

  * `ChannelItem` kind `app` and ids `app:<id>`; the icon names `source-web` (the browser) and `tv` (an app that shows TV-style pages). `ChannelItem.state` (the last field) says in one word what `detail` says in a line: `ready`, `running` or `missing` (the browser it needs is not installed), "" for an item that is not an app; the vocabulary is open, so treat a word you do not know as `ready`. A 1.17 theme keeps reading `detail`, which the host still fills.
  * `Browser`: the browser's bar over the browser, drawn by the guide in the overlay (`Lco.overlay`). Y over the browser (Start since 1.20, see 3.21) opens the overlay with `Nav.layer` "browser" and `Browser.open` true; draw the bar in place of the guide's own panel and leave the browser seen behind it. The host fills `connected` (false: the rest is empty, draw `note`), `url`, `title`, `loading` and `progress`, `secure` (`https`, `http`, `error`, "": open), `can-back`, `can-forward`, the `tabs` (`BrowserTab`: `id`, `title`, `url`, `loading`, `audible`, `active`), `active` (an id) and `active-index` (to keep that tab in view), and `field` (a text field of the page has the focus).
  * The theme keeps its own cursor on the bar (that is focus) and calls the callbacks on A: `back`, `forward`, `reload` or `stop` (Reload is Stop while `loading`), `home`, `edit-url`, `tab-new`, `tab-select(id)`, `tab-close(id)`, `type-in-page`, `go(text)` and `close`. Pass tab ids, never indexes. The host decides: what cannot be done now (`back` with `can-back` false, anything while `connected` is false) is refused with the sound "error", so a theme does not grey buttons out to stop a press, only to show it.
  * What has the cursor goes in `Nav.zone`: `browser-buttons` (Back, Forward, Reload or Stop, Home), `browser-address`, `browser-tab` (X closes it) or `browser-new-tab`. The host words the hints from it.
  * Keys (1.20 changed the host's own, see 3.21): the host gives the guide Up, Down, Left, Right, A, B (it calls `close`) and X (on a tab, `tab-close`). It keeps the rest: LB and RB are `back` and `forward`, LT and RT bring the tab before or after the one in front to the front (the bar stays up and `active` follows), Y and a tap of Home close the bar, Home held goes back to the console.
  * Typing: `edit-url`, `tab-new` and a page field that has the focus open `TextEntry` over the bar (`Nav.layer` "text-entry", `Browser.open` stays true), with the owners `web-address` (layout `url`) and `web-page`. Draw the keyboard as on any page; every key is then the keyboard's. When it is done or cancelled the bar is back, or the overlay closes.
  * The layer `browser` is the overlay host's: only it opens it, and the console's `Nav.open-layer` refuses it. It is not one of the screen ids of section 4, so `--bundled` asks no theme for a `screens/browser.slint`; the bar belongs in the guide's own file. A theme without a bar (any `api` below 1.18) gets its guide over the browser as over a game.
  * `Blanks.browser-tab`: the empty `BrowserTab`, as for every other struct.
  * The console itself has no browser bar: it fills `Browser` with its defaults (closed, no tabs). The mock fills a bar with two tabs, one loading, and an Apps channel with a ready and a running app.

### 3.20 The keyboard of a clicked page field, zoom and notices (1.19)

1.19 only adds. A theme with `api = "1.19"` is refused by an older app; a lower number loads unchanged (the 1.18 surface is kept in `themes/_golden-api118/members-1.18.txt`; what 1.19 added is read by `themes/_golden-api119`).

  * A field the player clicks on a web page (the pointer, then A) opens the keyboard by itself: the overlay opens on the keyboard alone (`Browser.open` true, `Nav.layer` "text-entry", `TextEntry.owner` "web-page"); when it is done or cancelled the overlay closes instead of going back to the bar. A field the page puts the focus in by itself does not. Each key goes into the page as it is pressed, so the keyboard starts from what the field holds and a secret field starts empty and shows dots (the host never reads a password out of a page).
  * `TextEntry.done-label` (the last property of `TextEntry`): the word on the key that accepts. It is "Enter" while each key goes into a one-line page field (accepting presses Enter in the page, so a search is sent); "" everywhere else, where a theme keeps its own word (Done, OK). Draw it on the accept key when it is not "".
  * `Browser.zoom`: how big the page in front is drawn (1 is 100 %, 0 while it is not known). Show it when it is not 1, for example a small "125%" beside the address. `Browser.zoom-step(step)`: 1 zooms in, -1 zooms out, 0 goes back to 100 %; the host refuses it while `connected` is false. The host keeps L3 and R3 (zoom out and in, over the browser and on the bar) and Start (on the bar, it types into the field that has the focus, as `type-in-page`).
  * Y (Start since 1.20) over a page whose field has the focus opens the bar as before; Start on the bar then opens the keyboard.
  * `Toasts` over the app in front: the overlay draws the browser's notices (a download started or finished, the zoom) with the theme's own toast screen (the `screens/toast.slint` of the always-on layer `toast`), on a surface that takes no input, so the pointer still reaches the page. It fills `Toasts.items` with one item, id `browser`, and empties it when the time is up; nothing new for a theme to write. Only a theme that draws the bar (`api` 1.18 or more) gets them.
  * The mock draws the bar at 125 %.

### 3.21 The browser's tab strip (1.20)

1.20 only adds. A theme with `api = "1.20"` is refused by an older app; a lower number loads unchanged (the 1.19 surface is kept in `themes/_golden-api119/members-1.19.txt`; what 1.20 added is read by `themes/_golden-api120`).

  * Over the browser, Y shows and hides a row of its tabs, the tab strip. The overlay draws it while no overlay is up, on the same surface as the browser's notices: nothing in it is pressed and the pointer goes through to the page. `Browser.strip` is true while it stands; `tabs`, `active` and `active-index` follow the browser as on the bar. Draw the tabs in a slim row at the top (keep the tab in front in view) when `strip` is true and `open` is false; fade it in and out if you like.
  * While Y is held the strip shows too, and `Browser.strip-held` is true: LB and RB then go back and forward in the tab in front (`can-back`, `can-forward`), so show those by the strip. Let go of Y without going back or forward and the strip turns over (shown stays, hidden goes); after going back or forward it stays as it was.
  * The buttons over the page changed with it: LB and RB bring the tab before or after to the front (`active` follows), Y held with LB or RB goes back and forward, Start opens the bar (Start on the bar closes it again, or types into the field that has the focus as before), LT is a right click and RT a left click (A and X stay the left and right click too). On the bar LB and RB turn the tabs and LT and RT do nothing; back and forward are the bar's own buttons. Nothing for a theme to do about them; the host words its own hints.
  * Only a theme with `api` 1.20 or more gets the strip; an older one keeps the notices and the bar.
  * The mock sets `strip` and `strip-held` (with the bar open, so a theme that hides the strip under its bar draws no strip there).

### 3.22 Words and decisions made by the host (1.21)

1.21 only adds. A theme with `api = "1.21"` is refused by an older app; a lower number loads unchanged (the 1.20 surface is kept in `themes/_golden-api120/members-1.20.txt`; what 1.21 added is read by `themes/_golden-api121`). Up to 1.20 a theme worked out many small things itself: it joined counts into "3 games", picked the empty-state sentence, decided which button a question cancels with, sorted the guide's rows into tabs, and kept the logo editor's draft. 1.21 gives each of those to the host, so a new theme draws them and decides nothing. NXE reads them all now. Every addition carries a "1.21" comment in `@lco/api.slint` and is listed in `api-reference.md`; what a theme author meets first:

  * Words, worded by the host: a member ending in `-text`, `-line`, `shown`, `note` or `label` is the text to draw as it is (`Library.view-count-text`, `Search.count-text`, `Game.hours-text` and `last-text`, `Channel.count-text`, `FormRow.shown`, `Music.volume-text`, `LogoEditor.size-text` and many more). Draw it instead of joining numbers and words of your own; `ui_words` on the host side is where translations will go.
  * Empty states: `Library.empty-text` and `empty-action-label`, `Search.empty-text`, `Picker.empty-text`, `Channel.empty-label` and `empty-detail`, `Channels.sub-empty`, `Frames.empty-text`, `Achievements.empty-text`, `Music.empty-text`, `Extensions` and `GuideMenu.empty`. Draw them only while the list they belong to is empty.
  * Small decisions: `DialogSpec.confirm` (a short yes/no question a theme may draw as a compact panel), `Dialog.cancel` (B on a question: the host picks the answer), `Toasts.press` and `ToastItem.serial`, `shown` and `pinned`, `Hint.face` (the letter on a face button for the pad in hand), `Choice.shown`, `Actions.invoke-menu` and `menu-subtitle`, `Session.play`, `Params.shown` and `set`, `Themes.step-font-scale` and `step-motion-scale`, `Music.nudge-volume`, `Profile.fact`, `fact-next` and `says`. `Actions.game` now has exactly one "primary" action, first, and `Actions.invoke` does nothing for a disabled one.
  * Lists the host orders: `Library.rows` (`LibraryRow`, a name row for each group, then its games) with `selected-row` and `select-row(i)`; `Library.collection-list` and `activate-collection`; `GuideMenu` (the guide's tabs: `player`, `controllers`, `system`, the tab names, `quick-head` and the shelves of Quick launch); `TextEntry.pad-grid` and `side-keys` (the typing keys of the pad keyboard and the six keys at its sides); `Avatar.cards` (`AvatarCard`) and `edit-cards` (`AvatarEditCard`) with `activate-card`, `edit-start` and `cycle-face`.
  * Drill-downs the host keeps: a form says how it is drawn (`Form.style`, `direct`, `nested`) and where the person stands in it (`Form.level` "pages", "rows", "choices" or "pairs", `sub-row`, `own-back`); the theme reports A, B, Left, Right and the cursor with `Forms.press(i)`, `back()`, `nudge(i, dir)` and `look(i)` and moves its cursor to the index the host answers. The controller layout page gets its gear menu, picker and ring from `FormRow.gear`, `actions`, `picker`, `together`, `own`, `plain-count`, `pad-mask`, `plain-at`, `Choice.group` and `slot`, `Form.note` and `ring`. The PresentMon sessions page works the same way: `Frames.open-game`, `cursor-row`, `enter`, `leave` and `cursor`.
  * The logo editor: the host keeps the draft (`LogoEditor.draft`, `own`, `all`, `line-x`, `line-y`, `heading`, `note`, `size-text`). The theme calls `frame(LogoFrame)` with the sizes of its own layout as the page comes up, then passes the person's input on: `nudge(dx, dy, repeating)`, `glide()` once a frame while `gliding`, `stick(x, y)`, `drag(dx, dy)`, `grow(step)`, `reset-place()`, `toggle-all()` and `save()`. A theme that keeps a draft of its own and saves through `LogoPlaces`, as in 1.17, still works.
  * New structs and blanks: `LibraryRow`, `AvatarCard`, `AvatarEditCard` and `LogoFrame`, each with its empty value in `Blanks` (`library-row`, `avatar-card`, `avatar-edit-card`, `logo-frame`); `Blanks.choice` now has `slot` -1.
  * The console (the Hub host) does not fill all of 1.21 yet: some words stay "" and some callbacks do nothing there (the `1.21` comments say which; for example `Forms.press`, `back`, `nudge` and `look` do nothing in the Hub, and the logo editor's moves are NXE's). A theme that must also run in the console keeps a fallback for an empty text.

### 3.23 More words made by the host (1.22)

1.22 only adds, at the end of each struct or global (the 1.21 surface is kept in `themes/_golden-api121/members-1.21.txt`; what 1.22 added is read by `themes/_golden-api122`). It finishes what 1.21 began: the last words a theme still joined itself now come ready from the host, so a theme draws them as they are. Every addition carries a "1.22" comment and is listed in `api-reference.md`:

  * The rules page: `Rules.match-text`, `title-text`, `sort-text`, `limit-text`; `RuleNode.mode-text`, `next-mode` (the mode A sets next) and `line`.
  * Lists and sides: `Collection.side-text`, `ManagedItem.side-text`, `Game.side-lines` and `GameDetail.side-lines` (the lines under a cover), `Preset.count-text`, `Presets.overwrite-text`.
  * The filter: `Library.sort-dir-text`, `sort-index`, `group-index` (the rows the sort and group lists stand on), `Facet.chosen-text`, `from-text`, `to-text`, `min-down`, `min-up`, `max-down`, `max-up` (the ends of a range after one step), `FacetValue.shown-label` and `count-text`.
  * News and pictures: `NewsItem.byline`, `second`, `flag-text`, `GamePage.fresh-text`, `ArtItem.byline`.
  * Small lines: `ExtensionInfo.title-text`, `Music.byline`, `FormRow.head-text`, `Pair.line`, `Profile.first-fact-line`, `Diagnostic.line-text` (`Diagnostic.line` already was the line number).
  * The console (the Hub host) fills these too, except the source line of `GameDetail.side-lines` (the Hub has no source text, so that line is empty); the filter, rules and managing pages are the Hub's only.

### 3.24 Shaders (1.23): SCSKiller, and figures that notice

1.23 only adds (what 1.23 added is read by `themes/_golden-api123`). Every addition carries a "1.23" comment and is listed in `api-reference.md`.

SCSKiller compiles a game's shaders into the graphics driver's cache before the game runs, so the game doesn't stutter while it compiles them itself. The global `Shaders` carries what it knows, so a theme can draw a page for it and a panel in the System channel.

  * The structs: `ShaderRow` (a row of the games list: `kind` "head" for a section head or "game", `id`, `name`, `side-text`, `state` "stale" | "ready" | "warm" | "record" | "blocked" for the dot, the square cover `art`, `has-art`, `initial`, `tile-generated`, and `dim` for a game that can't be compiled), `ShaderCard` (a figure: `label`, `value`, `note`), `ShaderChip` (`text`, `warn`), `ShaderSwitch` (a row A changes: `id`, `label`, `value`, `detail`, `enabled`) and `ShaderJob` (a row of the queue: `id`, `name`, the cover fields, `number-text`, `side-text`, `state`).
  * The data: `available` (false: SCSKiller isn't installed and the feature word `shaders` is off; draw no panel and no page), `state` ("" not read yet, "ok", "old", "failed") with `state-text`, `gpu-line`, the tabs (`tabs`, `tab`), the games list (`rows` with its section heads, `cursor`, `position-text`, `empty-text`), the game in front (`has-detail` and the `detail-*` members: name, cover, lines, chips, cards, text, note, switches; `can-play`, `play-text`, `compile-text`), the queue (`has-now` and the `now-*` members with `now-progress` from 0 to 1; `paused`; `waiting` and `done` with their heads and counts; `queue-note`, `queue-empty-text`, `move-text`, `pause-text`, `remove-text`), the `settings` rows and `version-line`, and the System panel (`blade-line`, `blade-progress`, -1 for none, `blade-alert`, `blade-count`, `blade-detail`).
  * The callbacks: `Shaders.refresh()`, `set-tab(i)`, `select(i)` and `act(what)`: "compile", "play", "toggle:<id>", "pause", "resume", "next" (the waiting game in front goes first), "remove", "stop", "setting:<id>". The host keeps the tab and the cursor, so a theme swap keeps them.
  * Who fills it: NXE, when SCSKiller is found (a `scskiller` on PATH, or its AppImage in `~/.local/bin` or `~/Applications`); it reads SCSKiller's `status --json` and keeps one `queue --json` running while there is work. The page is `shaders` of the route `home`, opened from the panel `page:shaders` of a channel (NXE: Tools). The console and the in-game overlay leave the defaults. After a graphics driver update NXE asks once, through `Dialog`, whether to compile the games that need it again.

Figures that notice: `Avatar.notice(place, what)` and `Avatar.gaze(place, x, y, on)` let a theme say what happened beside a figure and where the user is looking; the host picks the reaction. New react faces: face:laugh, cool, flat, teeth, soft.

### 3.25 Share (1.25): screenshots and the last minutes of the game

1.25 only adds (what 1.25 added is read by `themes/_golden-api125`). Every addition carries a "1.25" comment and is listed in `api-reference.md`.

While a game runs, the host can keep its last minutes in a recorder (the patched gpu-screen-recorder) and take screenshots. The guide gets one more tab, **Share** (the last one in 1.25, before System since 1.27); three members of `GuideMenu` carry it, and no new global is needed:

  * `GuideMenu.share`: the rows of the tab, `ActionItem`s of group "share". Since 1.34 they are three: `share.shot`, `share.save` ("Save gameplay", `has-submenu`) and `nav.captures` (opens Settings, Captures). `share.save.<seconds>` are the rows of the dropdown, in `GuideMenu.share-options`, which is empty while it is closed; `share.save.900` is always there, with `enabled` false until that much is kept (`share.record`, the manual recording, is no longer sent) (see "Share tab and captures (1.34)"). A row with `enabled` false is drawn dim with its `hint` as the reason. Draw them like the rows of any other tab and send the id to `Actions.invoke`; the host does the work and shows a toast.
  * `GuideMenu.share-name`: the name of the tab ("Share"), "" when there is no Share tab (no game runs, or the recorder is not installed). A theme draws the Share tab only when this is not "".
  * `GuideMenu.tab-list`, `tab-kinds`, `tab-empty` (1.27): the tabs in the order they are drawn, what each is ("favourites", "games", "player", "share", "system") and the text of each when it has no rows; a theme reads the kind and never counts indices. `controllers` is empty from 1.27, `GuidePages.key("start")` on the Controller order page opens Controller settings.
  * `GuideMenu.all-tabs`: the names of every tab in order, the sixth included. `tabs` is unchanged (five names), so a theme that does not know 1.25 draws what it drew before.
  * The feature word `share` says the host can do this. Settings has a `captures` page (sign "screenshot").

Not in the API yet: the gallery, send to phone, trim and pad shortcuts (later slices). The strip and the preview of the newest captures came in 1.34.

### 3.26 The game page of Shaders (1.28): one game, three tabs

1.28 only adds (what 1.28 added is read by `themes/_golden-api128`). Every addition carries a "1.28" comment and is listed in `api-reference.md`.

On the Games tab of the Shaders page, A opens the game in front on a page of its own (`Shaders.act("open")`), X plays it and Y adds it to the queue. The page is a mode of the Shaders page that the host keeps (`Shaders.game-open`, with `game-tab` and `game-cursor`), so a theme swap keeps it; the games list stays under it with its row. B closes it (`act("close")`). The page's name, cover, lines and chips are the list's `detail-*` members; `can-play`, `play-text` and `compile-text` still say what X and Y do there, and the host words the prompts (`Input.hints`) for it.

  * The structs: `ShaderSegment` (a part of a bar: `share` 0 to 1, `tone` "good" | "warn" | "info" | "plain" | "hitch", `label` the words of its key) and `ShaderMark` (a mark on the frame-time chart: `at` and `y` 0 to 1, `kind` "compile" | "hitch" | "loading", `width` for a band).
  * Overview: `game-verdict` with `game-verdict-tone` ("good" | "warn" | "bad" | "busy") and `game-progress` (0 to 1 while the game compiles, else -1); the ring (`game-ring` 0 to 1 or -1, `game-ring-text`, `game-ring-note`); `game-cards`; the bar of the last play (`game-play-head`, `game-play-side`, `game-play-segments`, and `game-play-text` in its place when there is no bar); `game-note`; the rows of what can be done (`game-actions-head`, `game-actions` as `ShaderSwitch`s: `act("row:<id>")` does the one in front, a disabled one is dim) with `game-help` about the row in front; the facts (`game-facts-head`, `game-facts` as `ShaderCard`s).
  * Last play: `game-last-head`, `game-last-side`, `game-last-text`; the chart (`game-chart` and `game-chart-area` as Path commands in a 1000 x 240 box, `game-chart-x` and `game-chart-y` as `FrameTick`s, `game-chart-marks`, the key `game-chart-keys`, and `game-chart-note` in the chart's place while there is none); `game-last-cards`; the sessions (`game-sessions-head`, `game-sessions-side`, `game-sessions`, `game-session`; `act("session:<n>")` steps by -1 or 1).
  * Settings: `game-settings-head`, `game-settings` (`ShaderSwitch`s: `act("row:<id>")` gives the one in front its next value, `act("step:<id>:<n>")` steps it by -1 or 1), `game-settings-note`; beside them `game-settings-title` and `game-settings-text` about the row in front, the recording's facts (`game-record-head`, `game-record-facts`) and the last compile (`game-last-compile-head`, `game-last-compile-text`). A head that is "" has nothing to draw.
  * The callbacks: `Shaders.act` takes "open", "close", "game-tab:<n>" (a tab by number; "game-tab:next" and "game-tab:back" go round, for LB and RB), "row:<id>", "step:<id>:<n>" and "session:<n>"; `select(i)` moves `game-cursor` while the page is open. "play" and "compile" keep their names: on the page, "compile" adds the game to the queue and stays on the page.
  * Who fills it: NXE, from SCSKiller's `status --json` (the words are the host's); the frame-time chart and the sessions come from SCSKiller's own account of a play, when its version gives one, else `game-chart` is "" and `game-chart-note` says so. Since stage 2 the chart, the sessions, the facts of the Overview and the Settings rows come from `game <id> --json` (read when the page opens, and `--session <launch_unix_ms>` when `session:<n>` steps to another play), and a change of a setting goes through `game <id> set <key> <value> --json`; a SCSKiller without that verb keeps the stage-1 words. Clearing the cache or the recording asks first, through `Dialog`. The page is drawn by `nxe/nxe/pages/shaders-game.slint`.

### 3.27 Downloads (1.30): the console's download queue

1.30 only adds (what 1.30 added is read by `themes/_golden-api130`; what 1.29 added is read by `themes/_golden-api129`). Every addition carries a "1.30" comment and is listed in `api-reference.md`.

The console fetches files (a mod from Nexus Mods, a file the browser was given, what an extension asks for) through one engine, aria2: the one Varia already runs on port 6801, so the user's download manager and the console share one queue and the same two settings, or else its own copy (`~/.local/lib/lutris-console/aria2c/aria2c`, started with the first download and stopped a minute after the queue drains), which has a port and a secret of its own, so nothing else on the PC can give it work. The host owns the engine, the records, the order and every word; the global `Downloads` carries what a theme draws:

  * `Downloads.items`: one list in the order to draw, `DownloadItem`s. A section head is an item with `state` "head" (its `name` is the words, its `number-text` the count); the rows under it have `state` "active" | "waiting" | "paused" | "done" | "failed", a `progress` of 0..1 (-1 while the size is unknown), and the words `percent-text`, `size-text` ("312 MB of 1.2 GB"), `speed-text`, `left-text`, `side-text` (the right-hand words, joined by the host) and `error`. `art`, `has-art`, `initial` and `tile-generated` draw a square picture or a letter, as the rows of `Shaders` do.
  * A download that is cut off goes on by itself. Its row is "waiting" meanwhile, keeps its `id`, `progress` and `size-text`, and `side-text` says why: "waiting for the internet", "waiting for the server", "getting a new link" (Nexus Mods' links run out), "starting again" (the engine). A theme needs nothing new for this; draw `side-text` on a waiting row.
  * `Downloads.cursor` is the index of the row in front (never a head); send `select(int)` when the cursor moves and the host steps over heads. `position-text` ("2 of 7"), `empty-text`, `summary-line` ("2 downloading · 3.4 MB/s · 1 waiting") and `total-progress` are for the top of the page and the System blade (`page:downloads`).
  * The actions are words the host chooses for the row in front: `act-text` (A: "Retry" for a failed one), `pause-text` (Y: "Pause" | "Resume"), `remove-text` (X: "Cancel" while it runs, "Remove" once over) and `all-text` (Start: "Pause all" | "Resume all" | "Clear the done ones"); an empty word means the key does nothing. Send `act("act" | "pause" | "remove" | "all")`, or the explicit words `"pause" | "resume" | "cancel" | "remove" | "retry" | "pause-all" | "resume-all" | "clear-done"`. `refresh()` asks the host to look at the engine again (the page opened).
  * `available`, `state` ("" | "starting" | "ok" | "failed"), `state-text` and `engine-line` say whether an engine is there and which ("aria2 1.37 · shared with Varia").
  * `simultaneous` and `speed-limit` (KB/s, 0 = none) with their words are the two settings; Settings has a `downloads` page (sign "installed") where they are chosen (1, 2, 3, 4, 5 or 8 at once; no limit, 1, 2, 5, 10, 20 or 50 MB/s). While Varia is not running, the host writes the same two into Varia's settings file.
  * `Blanks.download-item` is the empty item (`progress` -1). The feature word `downloads` is always announced: the page itself says when no engine was found.

Not in the API yet: pictures of the rows (they come with Nexus Mods), opening a finished file's folder, and the extension host's `host.downloads.*` calls (later slices).

### 3.28 Nexus Mods (1.31): the mods of a game, as a controller browses them

`Nexus` is the host's side of nexusmods.com: Browse (the mods of one game under the tabs Trending, Latest, Updated,
Endorsed and Search), Mod (one mod's picture, words and facts) and Files (its files under heads, the file in front at the
right). Everything is decided by the host: the game a library tile stands for (looked up by name, asked once with a
confirm, then kept), the key and whose it is (kept in the system keyring, never in a file or a log line), what A does
(`act-text`: open, files, download or open on the site), the words of X, Y and Start, the order of the Search tab, the adult
filter (off by default), paging (more mods come as the cursor nears the end) and the pictures (they arrive while the list is
looked at). A Premium member's download goes into the `Downloads` queue (1.30); anyone else is taken to the file's page in
the console's browser. The structs `NexusMod`, `NexusFile` and `NexusFact`, `Blanks.nexus-mod`, `nexus-file` and
`nexus-fact`, the feature word "nexus", the Settings page id "nexus" (the key and the adult filter) and the Actions id
`game.mods` ("Find mods on Nexus" in a game's Options) come with it. A theme draws `page` and sends the keys: LB/RB
`act("tab:back")` / `act("tab:next")`, the cursor with `select(int)` / `select-file(int)`, A `act("act")`, X `act("x")`,
Y `act("y")`, Start `act("start")`, B `act("back")` (on Browse the theme leaves the page itself). In a trial run the host
answers from canned files (`LCO_NEXUS_CANNED`), so the picture net draws the pages without a network.

1.32 adds the rest of a member's day: Start on the Mod page opens its Options (`start-text` says "Options" there too,
once the page has loaded)
with the Endorse row, whose words the host puts in `endorse-text` ("Endorse" | "Endorsed" | "Endorse in N min": the site
allows an endorsement 15 minutes after a download, which the host remembers from the queue), the `act` ids "endorse" and
"reload", and the free member's download: the file's page opens in the console's browser, the site's own button fires an
`nxm://` link, the browser helper hands it to the host, which asks the API with the site's key, queues the file in
`Downloads` and closes the browser. A theme needs nothing new for that last part.

### 3.29 The Mods slot of a game's page (1.33)

1.33 is the hidden slot for mod managers: an extension of kind "mods" (extension protocol 1.2, `docs/extensions/protocol.md`
section 5) is asked `mods.summary` when a game's page opens, and what it says is `GamePage.mods-state` ("none" | "ready" |
"count"), `mods-text`, `mods-detail` and `mods-id`. A theme draws the slot when the state is not "none" (NXE adds a tile
after the facts) and may offer `GamePage.open-mods()`; the host also puts a "Mods" row (`ext.mods`) in the game's
Options. All of it is there only while the extension is switched on. Opening asks the extension `mods.open`: a notice, a web page, or its own page, which the host fetches
(`panels.get`) and shows as `Panels.page` on the route "panel" (params "<extension id>/<panel id>"), where a link or
button row goes back through `Panels.activate` and the page is fetched again. Extensions get the console's queue
(`host.downloads.*`, with `Downloads` showing whose a file is), Nexus Mods through the console's key (`host.nexus.*`) and
the slot (`host.mods.update`); `extensions/examples/hello-mods` shows the whole round trip.

### 3.30 Hot settings (1.35): the volume, the brightness and the game's own volume, in the guide

1.35 only adds (what it added is read by `themes/_golden-api135`). Every addition carries a "1.35" comment and is listed in `api-reference.md`.

A hot setting is a value that is changed where its row stands, without a page of its own. (Since 1.39 the first two stand in one small menu, see 3.33.) The guide has three: on the System tab, above Settings, **Volume** (the PC's sound, PipeWire's default output) and **Brightness** (every screen Plasma can set, moved together); on the player's tab, after the rows of the game that runs, **Game volume** (the volume of that game's own sound streams, only while a game runs; never the first row of that tab, so that the guide does not open with the bar on it). The host reads them when the guide opens and every two seconds while it is up, makes the steps (5 %, from 0 to 100; Plasma's brightness 0 is the lowest level that can still be seen, not a dark screen) and writes the rows again. A row the host cannot serve is not in the list: no Volume without PipeWire's `wpctl`, no Brightness outside Plasma. No new global and no new struct is needed:

  * A hot row is an `ActionItem` of `GuideMenu.system` or `GuideMenu.player` whose `group` is "hot". Read the group, never the id (the ids are `hot.volume`, `hot.brightness` and `hot.game-volume`).
  * `ActionItem.level` (new, the last field) is how far it is, 0..1: draw a meter in the row. `hint` says the same in words ("65 %"; "Muted", and then `level` is 0; "No sound" for a game that plays nothing yet, with `enabled` false: draw it dim). A row with `enabled` false is a plain dim row: left and right change the tab there as on any other row, and NXE draws no meter in it.
  * Left and right on the row call `GuideMenu.nudge(id, -1)` and `GuideMenu.nudge(id, 1)` instead of changing the tab. The host answers by writing the row again; a theme keeps no value of its own and never works out the next one. So that the tab can still be changed from such a row, NXE's guide turns the tabs with LB and RB from any row.
  * A held key: a theme should step a hot row on a repeat only when the hold began on that row. NXE does (a held Right that turned the tabs stops at the Volume row and never runs it up), from the `repeating` flag both hosts already give its guide.
  * A does something on a hot row only when its `glyph` is "a": `Actions.invoke(id, "")` switches the setting off and on (the Volume row: mute). On the other hot rows A is nothing: play no sound and send nothing.
  * Prompts: NXE names two zones for the row with the bar, `guide-level` (left and right step it, the shoulders change the tab) and `guide-switch` (A switches it as well), with tables in its `theme.toml`. Over a game the overlay host writes `Input.hints` for the row itself.

An older theme that draws `GuideMenu.system` as plain rows shows "Volume" and "Brightness" with their value as the hint, and A on Volume still mutes; it only cannot step them.

Not in the API yet: setting a level with the mouse (a press on the meter), a mute for the game's own volume (the pause of a game that is away mutes its streams itself), and one row per screen for the brightness.

### 3.31 What the calibration wrote (1.37)

(No member says `1.36`: that number was kept for the mod page of a game, which came as 1.38.)

1.37 only adds (what it added is read by `themes/_golden-api137`). Every addition carries a "1.37" comment and is listed in `api-reference.md`.

  * `Calibration.written` says what the result step ("done") wrote, "" on any other step: "correction" (the stick's own centre and the reach of its four sides, corrected before any game sees the stick), "dead-zone", "zones" (a dead zone and an outer limit: all that can be done where the controller service has no stick correction), "nothing" or "refused" (further off than can be corrected: what was set before stays). The host decides; a theme may colour or mark the result by it.
  * `Calibration.written-text` is the same in a few words ("Centre and range corrected"). NXE draws it over `lines`, under the close-up of the stick.

An older theme that draws `heading`, `body` and `lines` already tells the whole result: these two only name it.

### 3.32 The mods of a game (1.38)

1.38 only adds (what it added is read by `themes/_golden-api138`). Every addition carries a "1.38" comment and is listed in `api-reference.md`.

A mods extension that looks after a whole game (`extensions/cyberpunk-mods` does it for Cyberpunk 2077) gives the console a list, and the console gives the theme the global `ModList`. The page is `mods` of the route `home`, with the game's key as its params; `GamePage.open-mods()` and the row of the game's menu lead there when such an extension is on, so a theme that lists `mods` in `pages` has nothing more to decide.

  * `ModList.state` is "" or "starting" (nothing read yet: draw the wait, `state-text` says for what), "ok", "empty" or "failed" (`state-text` says it in words, `notice` why nothing can be changed, "" when all is well). `items` are the mods in their order: first those with a place in it (`movable`), then the rest.
  * The host keeps the cursor: call `select(index)` when the bar moves and follow `cursor`. `position-text` is "2 of 9".
  * The keys are `act(what)`: "toggle", "move" (pick the mod up), "more" (the menu with Delete), "add" (find mods). While `moving` is true the mod is in the hand: "up" and "down" carry it, "drop" puts it down, "cancel" puts it back, and nothing else does anything. The new place is written once, at the drop.
  * `act-text`, `move-text`, `more-text` and `add-text` are the words of those keys; "" means the key does nothing now. The host plays the sounds of `act`; the theme plays only the step of its own list.
  * `busy`, `busy-text` and `progress` (0..1, below 0 when there is no figure for it) tell about a change that is under way. The list stays usable meanwhile: changes wait in a line.
  * NXE names two zones, `list` and `move`, with a table of prompts for each in its `theme.toml`.

Not in the API yet: a mod's picture and its page on Nexus Mods, collections, and updates of mods.

### 3.33 The small menu of a row (1.39): one row for the volume and the brightness

1.39 only adds (what it added is read by `themes/_golden-api139`). Every addition carries a "1.39" comment and is listed in `api-reference.md`.

A row can have a small menu of its own, which opens at the row and leaves the page where it is. Two rows of the guide have one: **Volume and brightness** on the System tab (`hot.levels`; it takes the place of the two hot rows of 1.35) and **Save gameplay** on the Share tab (`share.save`). The third is **More options** of a game's menu (`game.more`, see below). The host says which menu is open and what stands in it; a theme draws it and keeps only the bar inside it.

  * A row with `has-submenu` opens its menu, and closes it again, with `Actions.invoke(id, "")`. `GuideMenu.menu-id` is the `id` of the row whose menu is open, "" when none is. At most one is open.
  * `GuideMenu.menu-items` are its rows (`ActionItem`). A plain row is run with `Actions.invoke(item.id, "")`: the lengths of Save gameplay, and the host closes the menu after it. A row whose `group` is "hot" is changed where it stands, just as in 1.35: `GuideMenu.nudge(item.id, -1)` and `(item.id, 1)`, a meter from `level`, the words from `hint`, and A only when its `glyph` is "a". The host writes the rows again after each step and the menu stays open.
  * `ActionItem.checked` on a hot row of `menu-items` says that the setting is switched off now (the volume is muted): draw it dim, and the word for A is "Unmute".
  * `GuideMenu.menu-close()` closes the menu: on B, on a press beside it, and when the tab it belongs to stops being in front (the host does not know which tab a theme shows). It does nothing when none is open. The host closes it itself when the guide closes or when nothing is left to show in it.
  * The row itself carries no values: its `hint` is "" and its `group` is "menu". When only one of the two is known, the row is called "Volume" or "Brightness" and its menu has that one row; when neither is, there is no row.
  * While a menu is open the host makes the right stick send the direction keys too, so both sticks work in it. A theme does nothing for that.
  * Prompts: NXE names `guide-opens` (the bar is on a row that opens a menu), `guide-menu` (in a menu of plain rows), `guide-menu-level` (on a hot row), `guide-menu-switch` and `guide-menu-unmute` (on one that A switches off, and on again), each with a table in its `theme.toml`. Over a game the overlay host writes `Input.hints` for the row itself.

NXE draws the menu as a small panel right under its row and dims the other rows. In it Up and Down stop at the ends, Left and Right do nothing on a plain row, and the shoulders, the triggers, X and Y do nothing at all.

**More options of a game's menu.** The layer `context-menu` lists `Actions.menu`; with a game in it one of the rows is `game.more`, with the group "menu" and `has-submenu`. Its menu holds what used to unfold in the list: SteamGrid, Save backups, Graphics modes, Controller layout, Launch options and Hide game, whichever the game has.

  * It is the same `menu-id`, `menu-items` and `menu-close()`; only the way to run a row differs: the row and the rows of its menu go through `Actions.invoke-menu(id)`, as every row of that layer does.
  * Back closes the menu first and the layer after it: the host sees to that, a theme does not catch B for it.
  * A row that opens the layer `submenu` (Save backups) leaves the menu open under it, so Back there returns to the menu. A theme that keeps the bar should put it back on that row.
  * "Add to collection" is a plate, too: the layer `add-to-category` lies over `context-menu`, and Back there returns to the game's menu. NXE draws it as a plate beside that menu.
  * The layer in front draws the open menu. A guide that is still open under the game's menu (from Quick launch) draws none and must not close it.
  * NXE draws it over the rows before the row when there is no room under it, and uses the prompts `guide-menu`.

`GuideMenu.share-open`, `share-options` and `share-drop` (1.34) stay and say the same for Save gameplay alone. A theme whose `theme.toml` names an `api` below 1.39 keeps the two hot rows of 1.35 on its System tab, and in it More options unfolds in the list of a game's menu as before.

The guide's System tab has no row to log out any more, and the NXE host does not list `power.logout` in `Actions.power` either; the id still works with `Actions.invoke`.

Not in the API yet: setting a level with the mouse, as in 1.35.

### 3.34 The profile in words (1.41): a line and a small card

1.41 only adds (what it added is read by `themes/_golden-api141`). Every addition carries a "1.41" comment and is listed in `api-reference.md`.

The profile block at the top right had a number and a sign ("16" and a round sign). A theme that wants words instead has two members:

  * `Profile.fact-line` is `Profile.fact` as words that stand alone: "16 games", "402 h played", "Played today", "4 favourites". It turns with `fact` (`Profile.fact-next()`), follows the same theme parameter `fact`, and is "" when there is no fact to show.
  * `Profile.card` is what a small card about the user lists, all at once (`Field`): games, playtime and favourites, always in this order, and only what is known. `key` picks the sign, `text` is the value ("402 h") and `secondary` the word after it ("played"). It does not turn and does not follow the parameter `fact`.

Since 1.41 a host also leaves `installed` out of the turns while it says the same number as `games` (it still shows when the parameter asks for it by name).

NXE offers seven looks of the block in its own parameter `corner`; `Profile` does not know which one is drawn.

### 3.34a The Captures page (1.42): every clip and screenshot of every game

1.42 only adds (what it added is read by `themes/_golden-api142`). Every addition carries a "1.42" comment and is listed in `api-reference.md`.

A channel can have the tile "page:gallery" (in NXE and Lumen it stands in Media, in Iris it is a button of the bar). It opens the page "gallery" of the route "home". `Gallery` is that page: a wall of `columns` x `rows` cards (`CaptureItem`, as in the guide's Share tab), newest first.

  * The host scans the folders, filters by tab (`kinds`, `kind`) and by game (`game-text`), turns the pages, makes the thumbnails, keeps the cursor, plays the preview, deletes and words everything. A theme draws `items`, which is the page in front only, and the grown picture.
  * The wall: the d-pad is `move-by(x, y)`, LB and RB are `turn(-1)` and `turn(1)`, X is `next-game()`, A is `act("open")`, Start is `act("menu")`. Up from the top row goes to the tabs, where Left and Right call `set-kind`.
  * A grown capture (`preview-id` is set): Left and Right are `act("rewind")` and `act("forward")` (1.45), LB and RB are `nudge(-1)` and `nudge(1)`, A is `act("toggle")`, B is `act("close")`, Start is `act("menu")`. `preview-state` has the words of `Captures.preview-state`.
  * The hints of each state are in `Input.hints` and `preview-hints`; `empty-text` says why the wall is empty.

### 3.35 The batteries of the controllers (1.43)

1.43 only adds (what it added is read by `themes/_golden-api143`). Every addition carries a "1.43" comment and is listed in `api-reference.md`.

A battery is four members, with the same meaning in each place: the number (0 to 100, -1 = not a number), the bars of a small sign (0 to 3, -1 = draw none), the words ("95 %", "Low", "Charging", "" = not known) and whether it charges. A pad may give only a word or only that it charges, so draw the text when it is not "", never the number.

  * `Input.pad-battery`, `pad-battery-bars`, `pad-battery-text` and `pad-charging`: the pad in use, for a sign beside the clock or the user.
  * `PadItem` (`Pads.items`) and `GuideRow` (`GuidePages.items`): `battery`, `battery-bars`, `battery-text` and `charging`: the pad of that row. On rows that are no pad the text is "".

A toast of the kind "pad" (`ToastItem.kind`) says that a controller connected or disconnected; a low battery comes as "warn". A theme that does not know the kind draws it as any other toast. The host decides when to say it: never for a restart of InputPlumber, and not for a pad the user turned off in a menu.

### 3.36 The pictures of the controllers (1.44)

1.44 only adds (what it added is read by `themes/_golden-api144`). Every addition carries a "1.44" comment and is listed in `api-reference.md`.

The host says which controller something is about, the theme draws it in its own way. The names are those of `PadTest.model`: "xbox" (every pad shaped like one, and any unknown one), "ds4" and "dualsense". More may come: draw the "xbox" one for a name you do not know.

  * `Input.pad-model`: the controller that last had input, for the place beside the clock; before any had, the first one that is there. "" when there is none.
  * `GuideRow.model` and `GuideRow.link` (`GuidePages.items`): the controller of the row, and how it is connected in words ("USB", "Bluetooth"). On the pages of one player's layouts every row names that player's controller; `link` is "" there. A slot with nobody in it has neither.
  * `FormRow.pad-model`: the controller a row is about: the rows of the players in "Controller layouts".
  * `Form.pad-model`: the controller to draw beside a form that is a controller layout (`Form.style` "layout"); "" for every other form.
  * `FormRow.pad-lit`: the parts of the controller the row is about, a bit each as in `PadTest.buttons`, then the left trigger (15) and the right one (16). A theme lights them in its picture; 0 lights none.

### 3.37 Skipping in a clip (1.45)

1.45 adds two words and no member: `Captures.act("rewind")` and `act("forward")`, and the same two of `Gallery.act`. While a clip is grown they go 5 seconds back or on in it, playing or paused. The host knows how far, keeps the clip within its start and end and moves `preview-progress` and `preview-time-text` with the press; over a screenshot, or a clip that cannot be played, the words do what `nudge` does.

Send them for Left and Right while `preview-id` is set, and `nudge` for LB and RB (the capture before and after). `preview-hints` and `Input.hints` say so. A theme that keeps sending `nudge` for Left and Right still works, but its legend is wrong. A host before 1.45 ignores the two words.

### 3.38 Trimming a clip (1.46)

1.46 only adds (what it added is read by `themes/_golden-api146`): the members `trim-*` of `Captures` and of `Gallery`, the menu row "trim" and three words of `act`. A clip that is grown can be cut to a part of itself. The host does all of it: the steps, the times, single pictures, the player, the words, the cut (exact to the picture) and the file. A theme shows it and goes on sending the keys it sends anyway.

  * `trim-state` is "" when nothing is trimmed. The menu of a clip has the row "trim" first, but only for a theme whose `theme.toml` names `api` 1.46 or newer.
  * "start": the first picture of the part is looked for. "end": its last one. "save": `menu` is open with "trim-new" (save as a new clip) and "trim-replace" (take the place of the old one, which goes to the trash); each row has a `hint`, a line to draw under its label. "saving": it is being written. Draw a word you do not know as "saving".
  * Draw `trim-strip` (when `trim-has-strip`): pictures from all over the clip side by side; its width is the length of the clip. `preview-progress` is where the clip is now, and `trim-from` and `trim-to` are the part that is kept: put a frame round it and darken the rest. Write `trim-start-text`, `trim-title` and `trim-end-text` over its left end, its middle and its right end. They take the place of `preview-time-text` and of the bar.
  * The keys while `trim-state` is not "": A `act("toggle")` takes the picture that is shown, B `act("close")` (`act("menu-close")` while the menu is open) goes one step back and out of the trimming from the first one, Left and Right `act("rewind")` / `act("forward")` go a second, LB and RB `nudge` one picture. New are Y, `act("play")` (play the part, or stand), and X, `act("edge")` (to the end of the clip). `preview-hints` has the words for the keys that do something now: a key without a hint does nothing.
  * `act("away")`, at any time: the theme shows something else now (another tab). The preview closes with all that is open in it. Before 1.46 a theme sent "menu-close" and "close", which only goes one step back in the trimming.

A part that is being saved is saved even when the preview, the guide or the page closes meanwhile; a toast says how it went. The new clip stands where the old one was grown.

### 3.39 The Extensions panel (1.47)

1.47 adds two words and no member. A theme gets a button for the Extensions page by naming the item `extensions` in a `[[channel]]` row of its `theme.toml`; NXE and Lumen have it in their row Tools, Iris as a round button on Home. The host makes the panel: the ChannelItem `page:extensions` of the kind "page", its label, its sign ("extensions") and its `detail`, how many extensions are installed ("1 installed"). `Channels.activate` of it opens the route `extensions`, where `Extensions` lists them and `Extensions.set-enabled` turns one on or off.

A theme without channel rows opens the same page with `Nav.go("extensions", "")`. A host before 1.47 leaves the item out.

### 3.40 The Updates page (1.48): the console updates itself

1.48 adds a word and no member: the Settings page id "updates". A theme that draws `Forms` has the page already; `Nav.go("settings", "updates")` opens it. (Since 1.62 that page holds others, like "Sound" does, and what follows is about "updates-foyer" in it: see 3.63.) The host makes the rows and their words, and they change while the page is open: first what can be done now ("Check for updates", "Update to 0.2.0", "Downloading 45 %" with a row to stop it, "Restart now", "Go back to 0.1.0"), then "What is new", then the switch "Check every day". `Forms.facts` says which version runs, which one is the newest, and when the last check was.

A new version is asked about once, with a `Dialog` like any other ("Update now", "Later"; the body holds what is new and can be long, so it has to scroll), and what came of it is told with `Toasts` or a `Dialog` with one button. A theme decides nothing here. A host before 1.48 has no such page.

### 3.41 Home shows a game's page (1.49)

Some looks have the page of a game under the row of Home: the cursor rests on a tile and its words, pictures and facts come up below. Until 1.49 those were only there on the route "game".

* **`GamePage.look(key)`**: from then on `GamePage`, `Library.selected` (with `media.hero`, `media.logo` and the screenshots), `Online` and the Mods slot are about this game, while the route is "home" and `Nav.page` is "". Nothing opens and nothing is heard. Call it from a `Timer` when the cursor has rested for about half a second, not on every step, and `look("")` when something else than a game is in front. Show the words only while `GamePage.game-key` is the key you asked for.
* **`Video.request(slot, key)` and `Video.release(slot)`**: a trailer for the game that is looked at, for example once the user goes down into its part of the page. `Video.slot` is the name you gave. The user's setting "trailer" still decides whether there are trailers at all.
* **`latest[:n]`**, an item of a `[[channel]]` row: the games played last, then those never played, by name. `recent[:n]` alone is empty on the first day.
* **`hidden`**, an item of a `[[channel]]` row: the panel "page:hidden" (Hidden games, with their number), only while a game is hidden. `page:hidden` stands there always. A theme that offers neither leaves the user no way back to a game they hid. The notice after hiding one names the first row that has it ("Find it under Welcome, Hidden games.").
* **The prompts of the Mods menu** (the page "nexus" with `ModsMenu`): `Input.hints` say what the keys do on a mod's own page and on its files, too; the zones `mod` and `files` of a theme's `[hints]` count only without the menu. If the cursor of your page can stand on the tabs, call that zone `tabs`: A says Select there.
* **`GuideView.own-back`** counts over a running game too: while it is true, B goes to `key-back()` and the guide stays open. A guide with panels of its own needs it. Until 1.49 only the console read it, and B over a game closed the guide whatever was open. See "The guide over a running game" below.
* **`GuideView.key-view()`**: Select (View, Create or Share, by the pad) over a running game. A guide whose theme says `api = "1.49"` has to have the function; it may be empty, as in NXE. In the console the same button is the page's `view` callback. Lumen opens the Share panel with it.
* **`GuideView.key-trigger(d)`** is called over a running game too, LT with -1 and RT with 1. Until 1.49 only the console did. A guide whose theme says `api = "1.49"` has to have it (it may be empty).
* **`Library.tabs`**, `active-tab`, `select-tab(i)` and `select-tab-id(id)` work in the console: all games, recently played, the favourites and the user's categories. Another tab is another list in the same page: nothing is opened and nothing is heard, so play your own sound. `active-tab` is -1 when the list in front is none of them (the hidden games, a source).

The one new member here, `GamePage.look`, is read by `themes/_golden-api149`; the rest existed and is answered now. A host before 1.49 refuses a theme that says `api = "1.49"`.

### 3.42 The guide tells what is going on (1.49): cards

Some guides show more than rows: what there is to tell just now, as cards. The host makes them, for the overlay over a game and for the console's own guide (the layer "main-menu"). A theme that draws them says so in its `theme.toml`, or none are made:

```toml
[overlay]
file = "overlay/overlay.slint"
cards = true          # GuideMenu.cards is filled
dim = false           # the guide draws its own shade over the game
[overlay.pictures]    # how large the guide draws its pictures, in pixels of the [design]
card = [432, 520]     # GuideCard.picture
wide = [520, 292]     # GuideCard.wide, where GuideCard.has-wide is true
tile = [64, 64]       # the games of the lists, and Session.primary.tile
capture = [234, 132]  # CaptureItem.thumb
ask = [148, 148]      # the game's picture in the question whether to quit it
```

* All of it is about the guide of `file`, over a game and in the console: without a `file` NXE's guide is drawn over a game, as NXE says it, and nothing reads the other keys (`lco-theme check` warns).
* **`GuideMenu.cards`** is a list of `GuideCard`, in the order to draw them: the game that runs, the song another player on this computer has loaded, the downloads that move (two at most), the newest capture of that game, its news (two at most), the games played before (six at most). `kind` says which one it is ("playing", "music", "download", "captures", "news", "game"), and only for how it looks: the words are in `head`, `title`, `line` and `text`.
* **What A does.** A card with `rows` or `text` opens: draw it large, with its text to read and its rows to choose from; each row runs through `Actions.invoke(row.id, card.key)`, and a row with `quit-game` asks as it does in the lists. (For an app the rows say "Return to app" and "Close app".) A card with neither runs `Actions.invoke(card.action, card.key)` at once. The ids are opaque as everywhere; new ones are `nav.game` (the page of a game), `nav.downloads` and `nav.share` (the Share tab, in the guide itself).
* **The card of a song** (`kind == "music"`, only while a player has a song loaded): `head` is the player ("Spotify", "Spotify · Paused"), `title` the song, `line` who plays it, `text` the album, `progress` how far it is, once a second. `picture` is its cover and always square, as wide as the width of `card`. Its three rows are `music.toggle`, `music.next` and `music.previous`: the player does them, here and over a game, the guide stays open, and the card says a moment later what came of it (the first row is "Pause" or "Play"). While the guide is up there is no notice of a new song.
* **They change while the guide is open** (the overlay sets the list anew when a file moves on, a capture comes or the song changes). Keep the cursor by `id`, never by number. They may also come a moment after the guide has opened: until the user has pressed something, stand on the first one.
* **Pictures at their own size.** The overlay is drawn in software and without a filter: a picture that is not drawn at its own size has steps. A kind named in `[overlay.pictures]` comes exactly as large as the window needs it, cut to fill the shape, and has to be drawn at `Math.round(432 * Lco.px / 1phx) * 1phx` (in a component: a global cannot convert physical pixels). A kind that is not named comes as before. `wide` pictures come only when they are named.
* **The newest capture, large**: the card of the kind "captures" has a `wide` picture although it does not open, and says in `capture` which one it is (`CaptureItem.id`). A Share tab that shows that capture larger than the others draws `wide` for it; the `thumb` of the list has the size of `capture` and may stand in until `wide` is there.
* **`dim = false`**: without it the host darkens the whole game behind the guide. With it the game stays as it is, and the guide draws what it needs under its own parts. Fade it with `on-top`: the window stays until the close is over.
* **The settings of the theme** count over a game too: `Params.text(key)`, `flag`, `num` and `color` answer there what the user has chosen (they said "", false, 0 and a grey before).
* **`Session.primary.tile`** and **`uptime-text`** are filled in both hosts: the picture of the game, and how long it has been running, as it was when the guide opened ("12 min", "1 h 12 min", "" under a minute).
* `Blanks.guide-card` is an empty card.

NXE names none of this and is drawn as before. `themes/_golden-api149` reads every new member.

### 3.43 The theme's own wall of captures (1.49)

The page "gallery" came with a wall of 4 by 2 cards and pictures of 320 x 180. A theme that draws it otherwise says so in its `theme.toml`:

```toml
[gallery]
columns = 3            # Gallery.columns
rows = 4               # Gallery.rows: one page; more rows than the window shows make a page that scrolls
picture = [504, 284]   # how large a card's picture is drawn, in pixels of the [design]
```

`Gallery.columns` and `Gallery.rows` say what the host took (each 1 to 8), and `move-by` and `turn` go by it. With `picture` the host makes `Gallery.items[].thumb` exactly so large for the window, from the capture itself, so it is as sharp as the screen; the first time a clip takes it a moment, and the card has no picture until then. The pictures of the page in front and of the next one are held while the page is open, so a page should not be much larger than what is seen. NXE names none of this and is drawn as before.

### 3.44 What came by itself (1.49): a list, pictures, awards, Do not disturb

A toast is gone after a few seconds. A theme that wants to keep what came by itself says so:

```toml
[notices]
over_games = true   # a download that ended, a mod put in its place, a controller that came: told over a running game too
awards = true       # something the user earned is told, with the sound `award`
```

* **`Toasts.history`** holds the newest 30 since the console started, the newest first: a download that ended (kind "download"), a screenshot or a clip that was saved ("capture"), something earned ("award") and other news. Not in it are the answers to a press of the user ("Added to favourites") and what is over in a moment (a controller). `unseen` says how many of them the user has not seen; call `seen()` when the list is in front of the user, `forget()` to empty it.
* **A notice has more to draw**: `head` (a short line over the text: what it is about), `picture` with `has-picture`, and in the history `when-text` ("5 min ago") and `action` with `key`: a press runs `Actions.invoke(action, key)`; "" opens nothing. The picture is the capture itself, the mod's or the game's own, whatever the notice is about. Over a game it comes at the size `notice` of `[overlay.pictures]`.
* **A controller's battery**: `battery-bars` 0 to 3 and `charging`, for a sign beside the words; -1 = draw none. Test it for `>= 0`.
* **`quiet`** is Do not disturb, `set-quiet(bool)` switches it, and the host remembers it. News then no longer pops up, in the console and over a game, but is still kept in the list; a controller that comes or goes is not told at all. Still told are the answer to a press of the user and a battery that is nearly empty.
* **Over a game** the guide has the same list, and what is done to it there counts in the console. With `over_games` the overlay shows the notice and the console plays its sound over the game.
* Two notices never cover each other: the second waits until the first is gone.

Without the table the host keeps no list, `history` is empty, and everything is told as before.

### 3.45 The Accessibility page (1.49), and the text size of a theme

Settings has a page with the id "access" ("Accessibility") while a theme of its own is on that has something for it:

* **The text size**, when `theme.toml` names some: `font_scales = [1.0, 1.1, 1.2, 1.3]`, where 1.0 is as designed. The user picks one there (or a theme's own control does it with `Themes.set-font-scale()` and `step-font-scale()`), and it arrives as **`Params.font-scale`**, over a running game too. The theme multiplies its text sizes by it. **The host changes nothing that is drawn**, so offer only sizes at which every page of the theme still fits. It is kept for each theme by itself. A single size is no choice and gives no row.
* **The movement**: the row that also stands on the page "Movement".
* **The theme's own settings** of the section "Accessibility": `section = "Accessibility"` in a `[[param]]` (high contrast, bold text, marks in the switches).

A theme with none of these has no such page, and neither has NXE.

### 3.46 A channel the user arranges (1.49)

```toml
[[channel]]
id = "board"
label = "Welcome"
arrange = true
items = ["last", "page:gallery", "page:downloads", "tip:pads", "themes"]
```

`Channel.arrange` is true for it. **`Channels.place(channel, item id, place)`** puts an item at a place among `items` (0 = first, further than the end = last), or brings one of `Channel.left-out` back there; **`leave-out(channel, item id)`** takes one out, but never the last one; **`put-back(channel)`** makes it as the theme has it. The host keeps the arrangement for each theme and sends the new list at once. How it looks while the user does it (a card that is carried, one that is off) is the theme's business; a theme keeps no order of its own. NXE's own dashboard cannot be arranged.

Only names are kept. An item that has nothing to show today keeps its place, and one a new version of the theme brings stands where the theme has it.

### 3.47 Smaller things of 1.49

* **`GamePage.play-label`**: the word for the button that starts the selected game: "Play", "Continue" for one that has been played before, "Back to the game" while it runs. The first row of `Actions.game` keeps its own word; the first row of a game's menu (`Actions.menu`) says the same as the button in a theme of its own.
* **`TextEntry.type-grid`**: the letters of the pad's keyboard as a typewriter has them, with the digits on top, ten keys in every row. `pad-grid` is the alphabet as before. Press a key of either with `TextEntry.press(action)`.
* **`Gallery.latest`**: the newest captures of all, six at most, with a picture and the `key` of their game, whatever page is in front: for a card on Home. Ask for them with `latest = true` in `[gallery]`; it is empty without that.
* **`Game.cover`** in the lists of the guide: the size `cover` of `[overlay.pictures]`, for a guide that draws its games as large tiles beside small ones of the size `tile`.
* **`Game.is-new`** is true for two weeks after a game was installed, until it is played. (It was always false before.)
* **Music on the page of a game**: `[audio.music] game` and `details` may name a folder. With `one_each = true` in `[audio]` each game keeps one piece of it, the same one every time; on every other page a folder plays through (but for a place on a page, the next point). A tune of the game itself still goes first. `duck_to = 0.45` in `[audio]`: the music steps back to this part of its volume while the guide, a question or the power menu lies over the page.
* **Music for a place on a page**: a key `"route/zone"` in `[audio.music]`, with the zone your page gives (`zone:` of `Page`), such as `"home/primary" = "assets/music/hub"`. (A row that gives one zone while a game is in front and another for its other tiles has the music follow the game with `"home/<that zone>"`, as Lumen's does.) It goes before the entry of the route while the cursor is there, and begins once the cursor has stayed for about a second, so nobody who only passes hears it. With `one_each` each game in front keeps its own piece of a folder there too; where no game is in front, the music of the page goes on. The user's own is `user-assets/<theme-id>/music/<route>/<zone>/`. Under a layer the place the page was left at still counts. A page under Home is a place by its name: `"home/gallery"`.
* **Silence on a route**: `splash = ""` in `[audio.music]`: the music goes out there (over `fade_out_ms`), and neither `default` nor a game's own tune is used. While a game starts, for one. Only what the user put into `user-assets/<theme-id>/music/splash/` is still heard.
* **`crossfade = true`** in `[audio]`: a new piece comes in while the one before it goes out, both over `fade_in_ms` and together as loud as one of them, so there is no silence between a page and the next. Who comes back within that time hears the old piece turn round where it is; a third piece waits for its turn. `fade_out_ms` is then only for music that ends with nothing after it. Without the key the old one goes first, as ever. Music that is not yours (a tune of a game) does the same; the sound of an intro does not.
* **One press, one sound**: a list that closes because something was chosen in it is not heard on top of the choice ("accept" and at once "close": only the first sounds), and neither is the page or the panel that comes with it (`page-in`, `open`). Play the sound of what was chosen, then close. The small menu of `hot.levels` is a panel of yours: play `page-in`, `open` or `back` for it, then call `Actions.invoke("hot.levels", "")`, and the app leaves out its own `accept`. The same goes for `Forms.activate` of a row that leads to another list (`FormRow.opens` is "rows") and of `Form.up`, the way back out of it.
* **Prompts**: a zone of a page under Home may have its own row, `"home/<page>/<zone>"` in `[hints]`.
* **A sound `tab` of your own** (`[[slot]]` with that id) is also what the app plays where it changes a tab itself, in the mods menu. Without one it stays `list-click`.
* **`Actions.invoke("library.clear-filters", "")`**, the id that `Library.empty-action` gives, is answered now, with the sound `accept`.
* **A program's own icon**: an app of a channel (`app:<id>`) and Spotify come with the icon the user's desktop has for the program: `ChannelItem.art` with `has-art`, and `face` is `"icon"`. It is transparent, so draw it whole on a plate of your own, never cut to fill and never tinted. While the app runs, `Session.primary.tile` is the same picture (`tile-generated` is false then), and so is `DialogSpec.subject-picture` in the question before it is closed (`subject-kind` is `"app"`). Where the desktop has no icon there is no picture, and `icon` or `sign` names a sign to draw.
* **`ChannelItem.actions`**: what else can be done with an item besides A, in the order to show it: the controller layout of an app and "Quit" while it runs, "Pause" or "Play" and "Next song" for Spotify. Each one runs through `Actions.invoke(action.id, item.id)`. The list changes while the user looks at it, so keep the cursor by `id`. Empty for everything else.
* **The item of Spotify** keeps the name of the program while a song plays; `detail` is the song and who plays it.
* **The places of the logos are yours**: what `LogoPlaces` keeps, and what the logo editor saves, belongs to the theme that is shown. (Before that all themes had NXE's, so a logo the user had moved there stood in the same place on your page.)
* **The menu of a game gives back what was chosen**: a menu opened from the guide is mostly of another game than the page behind it. `Library.selected` is that game while the menu is up, and the one before it again when the menu closes.
* **A picture of the game beside the news**: the papers' own pictures are not taken, so `NewsItem.image` is one of the game's screenshots there. These begin in the middle of `Library.selected.shots`, so the first and the last few are free for cards of your own beside the news.
* **The settings page `theme`** (Settings › Customization › Theme) is the console's own way from one theme to another, the same in every theme: a row with the installed ones, there as soon as there are two. A theme that draws `Forms` has it already, so nobody is shut in a theme without a `theme-picker` screen. `Nav.go("settings", "theme")` opens it.
* **The page About in the settings** is about your theme: its name with `summary`, `version`, `authors`, `assets_license`, the fonts and `license` of theme.toml, one row each, and under them the version and the copyright of Foyer itself. `Forms.current.footer` is what Foyer's licence asks a program to say about itself. Draw it whole: it has about 90 letters, two lines in a narrow column.

The new members are read by `themes/_golden-api149`.

### 3.48 Square covers (1.50)

The covers the shops and SteamGridDB have are upright, two to three. A theme that draws its games as squares had to cut them, and the name of the game was often in the part that went. 1.50 adds a table to `theme.toml` and no member:

```toml
[covers]
shape = "square"   # or "upright", which is what a theme without the table gets
```

* **`Game.cover`, `Game.tile` and `MediaSet.cover`** are squares then, at most 512 pixels wide, and `MediaSet.cover-aspect` is 1.0. Draw them as they are: there is nothing to cut.
* **Where they are from**: the square the user chose in this theme, else SteamGridDB's square with the art of its best upright cover. Many games have several: editions, add-ons and other art are left out by the SteamGrid mod of Lutris, which fetches them (`--kind square`). The cover that Lutris and NXE show has no say in it.
* **A game without a square** has all of its upright cover, on a copy of itself that is out of focus and darker. So does every game for the moment until its square is there, and with a SteamGrid mod that does not know squares yet. The app makes these; a theme sees squares only.
* **The guide over a game** has the same squares in `Game.tile`, `Game.cover`, `RunningInfo.tile`, `DialogSpec.subject-picture` and `ToastItem.picture`, in the sizes of `[overlay.pictures]`. The picture of a `GuideCard` stays upright, because a card is.
* **`Artwork.kinds`** are "hero", "logo" and "square" then. "wide" and "cover" are not there: they are the covers of Lutris, which such a theme does not show. A theme that builds its tabs from `kinds` has this by itself. (Since 1.56 "cover" is there too in a theme that shows the upright cover of the game in front: 3.59.)

**Every theme has its own pictures.** What the user chooses through `Artwork` in your theme is chosen for your theme: the wide picture, the logo and the square cover are kept under its id, as its logo places are, and NXE and other themes go on showing theirs. The first time your theme is shown it begins with the wide pictures, the logos and (since 1.52) the square covers NXE has at that moment. The two upright kinds, "cover" and "wide", are the exception: they are the covers of Lutris itself, so a theme that draws them has the same ones as NXE. This needs the SteamGrid mod that knows squares; an older one keeps one choice for all.

What a theme without the table gets has not changed (until 1.52, see 3.51).

### 3.49 From a game to the app (1.51)

Until now the app was simply there when the user held Home in a game, or chose Home or a page in the guide over it. Since 1.51 the game's picture goes dark first, in 150 ms, the app's window comes to the front behind that black, and once it is drawn it comes out of it. The app does all of this in every theme; the game's own picture is not copied or changed, and nothing of it is in a saved clip.

* **A theme that does nothing** gets the black taken away over its page in 220 ms.
* **A theme with a way in of its own** says how long it takes, and is then told where things are:

```toml
[motion]
arrive_ms = 420
```

  `Lco.arriving` is "dark" while the game goes dark and until the app is in front: draw black over everything, for the app's own black is taken away the moment this ends. Then it is "in" for `arrive_ms`: come out of the black, parts of the page one after the other if you like, and be done with it in that time. Then it is "" again. It may be any page, not only Home: the guide leads to all of them. "dark" may also end in "" without "in", when the user went back to the game: draw the page as always.
* No key is held back, and under reduced motion none of this happens. On a desktop that lets no app draw over a game there is no black over the game, but `Lco.arriving` is said all the same.
* **The sound**: a `[[slot]]` of the kind sound with the id `home` is heard when a button leads there (Home held, or tapped while the overlay is off), over the game. Without one it is `back`. A choice in the guide has sounded already, so nothing comes on top of it.
* This is not `Lco.returning` (1.9), which is said when a game has ended.

The new member is read by `themes/_golden-api151`.

### 3.50 MangoHud and PresentMon in the running game (1.52)

This part of 1.52 adds a word and no member. While a game runs that has a frame rate overlay in it, the player's tab of the guide has a row for it, after the Game volume of 1.35: **MangoHud** and **PresentMon**. The row says whether the overlay is shown now, and A shows or hides it, in the game that is running, with no restart.

* Such a row is an `ActionItem` of `GuideMenu.player` whose `group` is "toggle", a new word of this field. Read the group; the ids are `hot.mangohud` and `hot.presentmon`, for a sign of your own.
* `checked` says that the overlay is shown, and `hint` says it in words: "Shown" or "Hidden". Draw the words in the row: they are what the user looks for. There is no meter and there are no steps, so left and right do there what they do on every other row.
* A calls `Actions.invoke(id, "")`, as on every row. The host switches it, writes the row again and leaves the guide open.
* `enabled` false: the overlay is in the game and cannot be switched. `hint` says why: "Fixed at launch" (all of MangoHud's settings came with the launch, in `MANGOHUD_CONFIG`), "No settings file" (MangoHud found none when the game started, so it watches none), "Settings locked" or "Needs an update" (see below). Draw it dim, with the hint.
* A row is there only while the overlay is really loaded in that game, not when it was merely asked for. The host looks when the guide opens and every two seconds while it is up.

An older theme draws them as plain rows with "Shown" or "Hidden" as the hint, and A works. NXE draws them so, and Lumen has a control for each in the bar, with the word after its name.

**What the host does.** MangoHud reads its settings file again whenever it changes, so the host writes one line at the end of the file this game uses, `no_display=0` or `no_display=1` with a comment that names Foyer, and takes it out again when the game has ended (after a crash or a restart of the computer, at the next start of Foyer). The rest of the file is not touched, and other games that use the same file at that moment follow it. If the user hides MangoHud with its own keys, the row does not know. MangoHud up to 0.8.4 can crash a game when that file changes, and most of all a DirectX 12 game that Foyer paused for the guide. So the host writes the line only for a MangoHud that says it can take it, which is Foyer's build of 0.8.4 (`packaging/arch/mangohud`); with any other the row is dim. PresentMon has a command for it (`presentmon overlay show`), and starts hidden unless `PRESENTMON_OVERLAY` is 1.

Not in the API yet: MangoHud inside gamescope (`mangoapp`), which is a program of its own beside the game.

### 3.51 The small picture of a game is its square cover (1.52)

`Game.tile` is what a theme draws in the rows of a list, in the question before a game is stopped and wherever else there is room for a small square. In a theme with upright covers it was cut out of the upper part of the upright one, and the name of the game was often in what went. Since 1.52 it is the game's square cover, in every theme, and no theme has to do anything for it.

* **Where it is from**: the same place as the covers of 3.48. The square the user chose in this theme, else SteamGridDB's. `Game.tile` and `MediaSet.tile` are all of it, 192 by 192 pixels. A game that has no square keeps what it had, and so does every game until its square is there.
* **`Game.cover` has not changed**: upright, or a square for a theme with `[covers] shape = "square"`. The same over a game, with one exception: a theme that asks for a square there, such as `cover = [34, 34]` in `[overlay.pictures]`, has it made of the square cover.
* **The recorded sessions** have it as `FrameSession.tile` and `FrameGame.tile`, beside `art`, which is the cover and is meant for a larger place. There is one when `has-art` is true. `themes/_golden-api152` reads both.
* **The guide over a game** has them too, in `Game.tile`, `RunningInfo.tile` and `DialogSpec.subject-picture`. Name `tile`, `cover` and `ask` in `[overlay.pictures]` (3.42) and they are as sharp there as in the app.
* **`Artwork.kinds`** has a fifth kind for a theme with upright covers: "square", with the label "Square cover", after "hero", "wide", "logo" and "cover". A theme that builds its tabs from `kinds` has it by itself; one that knows the four by name goes on showing these. `Artwork.auto` and `Artwork.reset("")` are about all five. For a theme with `[covers] shape = "square"` nothing changes.

### 3.52 The game's own pictures on Home, beside a list and in the guide (1.53)

A theme that wanted a game's art outside its page had to take the large background, 2560 pixels wide, and shrink it. 1.53 lets a theme name a place and its size. The app picks the best picture, cuts it to exactly that size on a thread of its own, keeps it, and says what it is:

```toml
[pictures]            # [width, height] in pixels of your [design]
last = [420, 320]     # the first panel of Home, the game played last
side = [366, 171]     # what stands beside a list about the game in front

[overlay.pictures]
foot = [205, 96]      # the card at the foot of the guide
```

A place that is not named gets nothing and costs nothing. Draw the pictures at the size you named, `Math.round(420 * Lco.px)` physical pixels and so on, and they are sharp.

* **The game played last on Home**: the panel "last" of `Channels` has `art` (its wide background, cut to `last`), `logo` with `has-logo` to lie on it, and `line`, one line for under the name: "Playing now", or "Played yesterday, 12 h played". While the picture is still being made, `has-art` is false: draw what you drew before 1.53.
* **The library on Home**: the panel "page:library" has `covers`, the covers of the three games played last. They are the pictures the rows have anyway. Fewer than three with a cover: the list is empty.
* **Beside a list**: `Library.side` is the game in front, ready to draw. It waits until the selection rests, so a held key does not make it flicker. `kind` says what `picture` is: "wide" (the game's name is on it), "hero" (it is not: lay `logo` on it), "cover" (upright, show all of it), "tile" (a square) or "name" (a made picture: write the name on it). `facts` are label and value, in the order to draw, and only those that are known. Pick nothing yourself and compare no words.
* **At the foot of the guide**: `GuideMenu.foot` is one card for a tab with room under its rows: the game that runs ("Playing now", how long), else the one played last. Its `action` is "" and it takes no key, unless the theme asks for its menu (3.53). It is there in the app's own guide and in the one over a game.
* **Signs for the rows of the guide**: `ActionItem.sign` is one word, such as "library", "sound" or "off", for a picture of your own before the row. The doc comment has the list. Draw nothing for a word you do not know. `icon` stays what it was.
* **An option that changes the pace**: an `options` entry of a `[[param]]` of the kind select may have `motion = { page_ms = 1500, leave_ms = 750 }`. While the user has chosen it, these times stand in for those of `[motion]`, in `Motion` and in the app itself. NXE has its quick page turns and the slow ones of the Xbox 360 this way.
* **`Blanks.side-game`** is an empty `SideGame`.

The new members are read by `themes/_golden-api153`.

### 3.53 Which rows the guide has, and what they are called (1.53)

The rows of the guide are the app's, and a theme draws the lists as they come. With the table `[guide]` it says what it wants of them, and the app builds the lists that way, in its own guide and over a game:

```toml
[guide]
power = "menu"                  # one row "Power" in place of Sleep, Restart, Shut down and Quit
card = "menu"                   # A on the card at the foot opens a menu about its game
leave_out = ["nav.profile"]     # rows this guide does not have
[guide.names]
"nav.settings" = "System settings"
```

Every key may be left out; without the table nothing changes.

* **`power = "menu"`**: `GuideMenu.system` has one row `power.menu` (group "menu", `has-submenu`). It opens the small menu of 3.39, with `menu-id` "power.menu" and the rows `power.sleep`, `power.restart` and `power.shutdown`, whichever the computer allows, then `power.quit` ("Quit", which ends the console) at the very end. Over a game there is no Quit, as ever. The row "Power" is always the last one of the tab: the app puts it in after everything else, so no row that is added one day can stand under it. A menu that would be empty has no such row. Restart and Shut down ask first, as ever.
* **Sleep over a game** is new with it: the computer goes to sleep under the open guide, so the game still stands when it wakes.
* **`card = "menu"`** (needs `foot` in `[overlay.pictures]`, or there is no card; `lco-theme check` says so): `GuideMenu.foot.action` is "hot.card" while there is something to do with that game. Let the user go to the card and run it like any row, `Actions.invoke(GuideMenu.foot.action, "")`. `menu-id` is then "hot.card". While the game runs `menu-items` hold what can be changed in it and nothing else: its volume (a "hot" row), MangoHud and PresentMon while they are in it (group "toggle": draw a switch from `checked`). For the game played last, which does not run, they are Play, its page and its options. Run a row with `Actions.invoke(row.id, "")`, as in every small menu: the app knows which game it is. The menu stays open while a value or a switch is changed and closes when something else is done.
* The volume and the switches of the running game are not in `GuideMenu.player` for such a theme: they have one place. So the card must always be reachable; let the rows scroll before you leave it out.
* **`leave_out`** and **`[guide.names]`** go by the ids of the rows, wherever a row stands: in a tab or in a small menu. A name is a word of yours and goes through `Lco.tr` like the app's own. An id that no row has does nothing.

NXE uses all of it, Iris all but the card; Lumen says nothing and has its rows as before.

### 3.54 The page of the save backups (1.54)

Until now the backups Ludusavi makes were a list of games in Settings. The page "saves" shows how they stand: which games are safe, which were played after their last backup, how many backups there are, what they cost and what is in one. It is a tile like the others, `page:saves` in a `[[channel]]`, and it opens the page "saves" of the theme (`[screens] pages`, 3.7). A theme that does not name that page keeps the ones in Settings.

Everything on it comes from the global `Backups`, ready to draw: the words, the numbers and the order.

* **`state`** says whether there is anything to draw: "ok", "off" (the user switched save backups off; `act("on")` switches them on), "nowhere" (no folder is chosen) or "" (not read yet). `available` is false while Ludusavi is missing.
* **The overview** (`tab` 0): `ring` with `ring-text` and `ring-note`, `verdict` with its lines, four `facts`, the last thirty `days`, the `parts` that take the space and a `note`. `share` is always 0..1 of what is drawn, so a bar is `share * height`. A part with `rest` stands for all the other games: give it a colour that no game has. A `ring` of -1 means no ring.
* **`rows`** is the list of the tab in front. A "head" is a heading: the cursor never stands on it. `state` says how the saves of a game stand ("safe", "changed", "never", "none", "unknown", "out", "" while it is not looked at yet): draw a sign for each, and never by colour alone.
* **Beside the list** stands the game in front: the `detail-` members, real only while `has-detail`.
* **One game** (`game-open`): `copies` with `copy-cursor`, `copy-facts` for the backup in front, and `shot`, the picture the game keeps among its saves, or else its wide one.
* **What the user does** goes back as a word: `Backups.act("open")`, "close", "back-up", "all", "stop", "lock", "note", and "delete" (1.58, while `game-open`: the backup in front, or all of the game that are not kept for good). Putting a backup back and deleting ask first, in the app's own question. `select(i)` moves the cursor of `rows`, or of `copies` while `game-open`.
* **`progress`** and `progress-text` say what is being copied. The page stays usable meanwhile.

`refresh()` when the page opens is enough: the host looks after the saves of the games you play first and tells each answer as it comes.

### 3.55 From one look to the other (1.54)

When the user changes the theme, and when an update goes in, the app starts again. Until 1.54 the window closed, the desktop stood there, and a second later a new window opened. Now the old look goes dark, a sign stands in the middle, and the new one draws itself behind it before it goes. A theme says what that is in its `theme.toml`:

```toml
[entrance]
color = "#04070a"         # the whole screen
out_ms = 650              # how long it takes to go
[[entrance.picture]]      # up to four, from the back to the front, in the middle of the screen
file = "assets/entrance/glow.png"
size = 620                # its height, on a screen 1920 x 1080
breathe = 0.45            # how much of it comes and goes while it waits
[[entrance.picture]]
file = "assets/entrance/ball.png"
size = 240
to = { right = 184, down = 411, size = 96 }   # where it goes in the end
```

It is the entrance of the look that comes, so your theme's is seen on the way to it. It is drawn before your theme is even read, so it holds pictures only and no code. Without the table the app shows its own sign on black, and your theme needs nothing.

* **`to`** lets a picture go to the place where your theme has the same one: `left` or `right` to the middle of the picture from that edge, `down` from the middle of the screen, `size` its height there. Leave your own away meanwhile: `visible: !Lco.entering;`. The one of the entrance lies exactly on it when it fades. NXE's ball rolls to its corner like this.
* **`Lco.entering`** is true while the entrance goes. `Lco.starting` begins at the same moment, so `[motion] start_ms` plays as it always does, and is seen from its first moment. The app draws a few pictures of your start before it lets the entrance go: what your theme does in the first of them is never seen half done.
* **Under reduced motion** the pictures do not move or breathe, and `entering` stays false.
* **A look with a dark mode** (1.57): a `[[param]]` of the kind toggle may have an `entrance` of its own: `{ key = "dark", label = "Dark mode", kind = "toggle", default = false, first = true, entrance = { color = "#1f1f1f" } }`. While it is on, what it says stands in for what `[entrance]` says: the colour, the time, or all the pictures. A select has it at its `options`, such as `{ id = "black", label = "Black", entrance = { color = "#1f1f1f" } }`.
* `lco-theme check` warns `entrance-picture` when a file is not in the theme's folder or is no picture.

### 3.56 Switching off a part of the theme file (1.54)

`enabled = false` in a `[[channel]]`, a `[[tip]]` or a `[[slot]]` switches it off: it stays in the file, and nothing of it is seen, listed or loaded. NXE keeps its old channel "System" this way.

The words of `ChannelItem.sign` grew by "saves" and "download". The new members are read by `themes/_golden-api154`.

### 3.57 The voice of one thing (1.57)

Some looks give a button a sound of its own that says what it opens: paper for the news, a gear for the settings. The app plays `accept` for every choice, so both were heard. A sound `[[slot]]` whose id begins with `voice-` is the whole sound of its press: when `Channels.activate` or `Nav.go` follows within 600 ms after `Lco.sound("voice-…")`, the app's `accept` is silent, and so is the `open` or `page-in` that comes with the page. The theme may let a small scene run first and ask for the page a moment later. The next press sounds as ever. Without a file in the slot nothing is heard: give each a `fallback`.

`[screens] pages` holds up to 32 pages of a theme's own, 16 before.

### 3.58 A guide of its own kind over a game, and the network in words (1.57)

* **`[guide] levels = "rows"`**: volume and brightness are two rows of `GuideMenu.system` (group "hot", changed where they stand like any hot row) in place of the one row `hot.levels` with its small menu (3.33). `"menu"` or no key: as before.
* **`[overlay] close_ms`** (0 to 400, 400 when not said): how long the theme's guide takes to go. The overlay's window stays that long after the guide was closed, then the game goes on.
* **Notices over a game**: `[notices] seconds` (1 to 60; 0 or not said: the app's own time) is how long one stands, and with `sound = true` one that is in no list is heard too (`toast`, or `error` for what went wrong where your theme has that slot, or `award` for something earned; a capture has its own sound when it is taken), silent with the sounds switched off and under Do not disturb.
* **`System`**: the app now fills `net-ok`, `battery-pct` (-1: there is no battery) and `charging`, and adds `net-kind` ("wifi", "cable", "none", "" when unknown) and `net-level` (0 to 3 bars of a Wi-Fi signal; 0 when it is no Wi-Fi). Looked at every 10 seconds at most.
* **One capture, from any page**: `Gallery.latest` gives the newest captures to a card on Home or to the page of a game. `Gallery.act("show:<id>")`, with the `id` of one of them, opens the page `gallery` on it, grown at once (a clip plays); the captures around it are those of its game, videos and screenshots together. `act("close")` leads back to the page it was opened from, and the wall is not seen; opened on the page `gallery` itself it closes as always. With an id that is gone nothing happens. The theme plays its own sound for it, as for `act("open")`. To find the captures of the game in front compare `CaptureItem.key` with the game's key, not the names: the name of a capture is that of its folder, where signs such as ":" are left out.
* **The other games of a series**: the fact "yours" of `GamePage.details` ("You also have", three at most) names them one by one in `Field.items` too, for a theme that gives each a line of its own.
* **Home button in a game** is a setting of the user (Settings, Overlay options), not of a theme: "Menu, hold for Home" (a tap opens the overlay, as before) or "Home, hold for the menu". A theme that writes prompts about the button should not say what a tap does.

The new members are read by `themes/_golden-api157`.

### 3.59 The upright cover of the game in front (1.56)

A theme with square covers (3.48) can show the upright one of a single game as well: the one in front on Home, and the one whose page is open. It names how large it draws it at most:

```toml
[pictures]            # [width, height] in pixels of your [design]
front = [242, 363]
```

* **`Scenery.cover`** is that cover, exactly as high as you named it and as wide as its own shape makes it: most are two to three, some a little wider or narrower. Nothing is cut off, so draw it with the shape it has.
* **`Scenery.cover-key`** says whose it is, "game:" and the key of the game, like `Scenery.key`. It comes last, once the app has looked: while it names another game, nothing is known about the one in front yet. The cover of a neighbour in the row is there at once; one that has to be fetched takes a second or more.
* **`Scenery.has-cover`** is false for a game that has none, once `cover-key` names it: draw its square, `Game.cover`. A better one may come under the same key later, and `cover` changes then.
* **Where it is from**: the one the user chose in this theme, else the one that looks like the square they chose, else the best upright cover of SteamGridDB, else the one Lutris has.
* **`Artwork.kinds`** has "cover" after "square" in such a theme, so the page Pictures can offer upright covers to choose from. What is chosen there is chosen for your theme; the cover of Lutris and NXE stays as it is. This needs the SteamGrid mod that knows it; with an older one the kind has no pictures, `Artwork.state` is "error" and `Artwork.message` says why.

A theme that does not name `front` gets and costs nothing, and its `kinds` are what they were.

**A choice that moves into the settings.** Your theme kept something itself with `ThemeStore`, and now it shall be a `[[param]]` of the kind select, so that it stands in Settings. Give the parameter the same key. Until the user sets it there, it begins with what was kept, if that is the id of one of its options or the number of one, counted from 0, and nobody loses a choice.

The new members are read by `themes/_golden-api156`.

### 3.60 Which of these? A question with several answers (1.59)

Some Steam games start in more than one way: a regular start and one for VR, two graphics interfaces, an editor. Steam asks which at every start and has a box "Always use this option". The app shows that question itself, as a `Dialog` like any other, with a few more words in its `DialogSpec`:

* **`choices`**: the answers. A choice is the button with the same index, and the button after the last one cancels. Of a choice draw the sign (`icon`, for `Lco.icon`), `label`, and `detail` where it is not "": a short note that sets two with the same label apart.
* **`choices-short`**: they are few and their words short, so they fit on large tiles side by side. When it is false they need a list: there can be ten of them and more, with long words, so it has to scroll.
* **`tick-text`**, **`tick-note`**, **`ticked`**: the box that goes with the answer. The app keeps its state: call `Dialog.tick(true)` or `Dialog.tick(false)`, and the spec comes back in place with the new `ticked` (same `id`, so do not play the entrance again). No box when `tick-text` is "".
* **The answer** is `Dialog.respond(index)`, and `Dialog.cancel()` for B, as always. `default-index` says where the cursor starts.

```slint
if Dialog.spec.choices.length > 0 : HorizontalLayout {
    for c[i] in Dialog.spec.choices : Tile {
        sign: Lco.icon(c.icon);
        text: c.label;
        note: c.detail;
        chosen => { Dialog.respond(i); }
    }
}
```

A theme that knows nothing of all this still works: `buttons` has the same answers and a last one that cancels, only without the box. One that draws the choices leaves out `buttons` and `body`.

A theme needs signs of its own for "gamepad", "vr", "shield", "users", "sliders", "edit", "globe", "speed" and "book" in its `icons` folder. The look of the three themes that ship is in `components/which.slint` of each.

**Changing it later.** The menu of such a game has the row `game.start-with` ("Start with...") under More options, with the start that is used at the right. It opens a menu of `Actions.menu` like the others; there is nothing to draw for it.

The new members are read by `themes/_golden-api159`.

### 3.61 The friends on Steam, and their chats (1.60)

`Friends` holds the user's friends on Steam: who is there and what they play, the conversations, and who asks to be a friend. The app does everything: it reads them through its add-on in Steam, sorts them, keeps the cursor, opens the chats and sends what the user wrote. A theme draws them and hands over the keys.

A theme that has a table `[friends]` in its theme.toml has them. Without one there are none, and nothing of this asks for work.

```toml
[screens]
pages = [..., "friends"]   # a page of Home for them: Nav.page == "friends"
[friends]
columns = 4                # so many beside each other on the page (1 to 8)
# page = false             # there is no such page: everything opens in the guide
# guide = false            # the guide has no place for them: everything opens the page
round = true               # over a game the pictures of people come as circles
[overlay]
round_notice = "people"    # so do those of notices about a friend ("all": of every notice)
[overlay.pictures]
face = [40, 40]            # Friend.picture over a game
```

* **Two places.** `Friends.place` is "page" while the page stands in front, and "guide" while they stand in the guide: then `GuidePages.sub` is "friends" in the app, and the property `sub` of the `GuideView` over a game. Draw them in place of the guide's rows. Everything else is the same global in both, so one component does for both; only `columns` counts on the page alone.
* **The keys.** Give every key to `Friends.key(...)` while they are shown, as the names in the comment of the callback. The app moves the cursor, changes the tab, opens and closes the chat, and on B leaves the place. `Friends.hints` says what the keys do now; draw them where the prompts of the guide are, unless `Frame` does.
* **The list.** `items` is the list of the tab in front and `cursor` the place in it. Those who are there come first. The first one of a part has a `heading` ("Online: 4"); leave it out where the list is too narrow for one. Draw `state` as a sign of its own colour, never as colour alone: `line` says the same in words.
* **There is none.** `state` is anything but "ready" while there is no list. Draw `state-text`, and `state-action` as a button when it is not "": A presses it. `empty-text` stands where a tab is empty.
* **The chat.** While `chat-open` draw `chat` as its head and `lines` with the newest at the foot, over a field with `draft`, or with `write-text` while that is "". It is the only thing that can be pressed there, so it always has the cursor. A opens the keyboard (`TextEntry`), which sends when it is closed with Send. **How far it can be turned is yours to say**: call `chat-room(steps)` with how many steps of it do not fit, and move it by `chat-scroll` steps of the same size. Up at the oldest line fetches older ones while `chat-more`.
* **The ways to them.** `Actions` rows `nav.friends` and `nav.messages` in the guide (their `hint` says "4 online" and "2 new", and is "" when there is nothing to say; with `[friends] messages = false`, 1.63, there is only the first, and it says "2 new" while something waits), the tile `page:friends` in a channel, the entry `friends` in `items` of a `[[channel]]` (a row of the friends themselves: `ChannelItem.kind` "friend", with `figure-id`, `state` and `count`), and `Actions.invoke("nav.friends", "")` from anywhere. Hide yours while `Friends.available` is false: the user can switch all of it off, and not every computer has Steam.
* **Their menu** (Start on one, in the app only) is the usual `Actions.menu`, with `menu-target-kind` "friend". Its rows of the group "status" are how others see the user: draw a tick where `checked`.
* **What Steam would pop up comes as notices** of `Toasts`, in the app and over a game: `kind` is "message", "friend" (they came online, play something, want to be a friend, invite the user) or "steam" (an achievement, a gift, a trade), and what the app has a kind for keeps that. `action` is "friends.chat" or "friends.requests" where there is something to open.

The three themes that ship have them where the console they are drawn after has its own: NXE as a row of Home where the friends stand, and as pages of the guide; Lumen as a control of the bar with a panel, and a page with cards; Iris as "Friend list" at the left of the user's page. See `guide/friends.slint` of each, and `pages/friends.slint` of the last two.

The new members are read by `themes/_golden-api160`.

### 3.62 Attract mode without a cut, and OLED mode (1.61)

In attract mode one game gives way to the next in one of three ways, which the user chooses in the settings (`attract-change`): one trailer runs over into the next, the next game's artwork comes first and then its trailer, or the screen is black for a moment. A theme does not have to know which one it is. It draws two layers, and the app fills them:

* **`Attract.lower`** and **`Attract.upper`** are the layers, one over the other and both as large as the screen. An `AttractLayer` with `film` shows a trailer: draw `lower-frame` or `upper-frame`. One without it shows artwork: `media.hero`, or `media.cover` where `media.has-hero` is false. One with `key` "" is empty. Let the artwork move a little if you like; begin with that when `key` changes.
* **`upper-shown`** turns, and `upper` comes or goes over `lower` in `blend-ms`. The app only ever fills the layer that is not seen. `lower` is always drawn whole; only the opacity of `upper` moves.
* **`covered`** is the black between two games. It has to be full after 600 ms.
* Do not multiply these times with `Motion.scale`: the app counts on them, and lets go of what was behind when they are over.

```slint
Layer { of: Attract.lower; frame: Attract.lower-frame; }
Layer {
    of: Attract.upper;
    frame: Attract.upper-frame;
    opacity: Attract.upper-shown ? 1 : 0;
    animate opacity { duration: Attract.blend-ms * 1ms; easing: ease-in-out; }
}
Rectangle {
    background: black;
    opacity: Attract.covered ? 1 : 0;
    animate opacity { duration: 600ms; }
}
```

The words are `Attract.item` and `Attract.clock-text` as before. `item` changes while `name-shown` is false, so one name fades out and the next one in; you need no second copy of it.

**OLED mode** (`attract-oled`) keeps the name and the clock from burning into the screen. The app decides what is seen and where; the theme follows:

* **`name-shown`**, **`clock-shown`**, **`shade-shown`** (the dark behind the words) and **`keys-shown`** (the two prompts) say what is there, `name-ms` how long it takes to come or go.
* **`light`** is how bright the words and the clock are: use it as their opacity.
* **`swapped`**: the name and the clock change sides. It turns while nothing is seen of them, so do not animate that.
* **`drift-x`** and **`drift-y`** say how far they are from their places, in parts of the screen's width and height, towards the middle. Animate that way in `drift-ms`, evenly (`linear`). With OLED mode off these are a few steps now and then, as every theme should take them.

A theme that knows nothing of this goes on as it was: `Video` still has the newest trailer. Only it cuts between the games, and shows the clock as it always did.

The new members are read by `themes/_golden-api161`.

### 3.63 The official extensions, and the parts that are updated on their own (1.62)

Some of what Foyer brings has versions of its own and is updated without a new Foyer (`docs/components.md`). A theme decides nothing about it.

**What Foyer needs** stands in Settings: the page "updates" holds the page "updates-foyer" (what "updates" was until 1.61) and one for each part, such as "part-recorder". They are forms like any other: the rows say what can be done now ("Update to 6.2.2-5", "Go back to 6.2.2-4", "Check it"), `Forms.facts` says which version is there, and the rows change while the page is open. Under the pages stand rows of the list itself: "Check for updates", a switch, "Use the parts that came with Foyer", "Copy details".

**What can be left out** stands on the page `extensions`, in two tabs: `Extensions.tabs` has their names, "Official" and "Community", `Extensions.tab` is the one in front and `Extensions.shown` holds its extensions. LB and RB, or a press on a name, call `Extensions.set-tab(i)`. The page opens with the official ones, and when the user comes back to it from the page of an extension it stands as it was left. The official ones that Foyer updates are always there, also when they are not installed; the other tab can be empty, and `empty-text` says why. `Extensions.installed` still holds all of them, the official ones first, for a theme without tabs.

A on an entry is `Extensions.activate(id)`: `ExtensionInfo.action` says what that does, and `action-text` is the word for a button. It is "open" for an official one that is updated on its own: its page comes on the route `properties`, with a row to install it, the version, and the way back. It is "toggle" for the others, as before. `second-line`, `details`, `error` and `removable` are filled for both. A theme that still calls `set-enabled` opens the page of an official one with it, too, so an older theme works as it is.

Whether an entry has a switch says `action`, not `official`: an extension that comes with Foyer is official too, and is switched on and off.

A host before 1.62 has no `tabs`, and no `activate`.

### 3.64 Asking a friend into the game (1.63)

While the user is in a game of Steam they can ask a friend into it: to join from their own PC, or to play along in the user's game over the internet (Steam's Remote Play Together). X on a friend, or in their chat, opens a small card with the ways there are. The app knows which ones, words them, keeps the cursor and sends the invitation when A is pressed; nothing goes out on its own.

* **The card.** While `Friends.asking` draw it in the place of the list or the chat, or over them: `ask-title` ("Play with Ann"), `ask-text` (the user's game) and `ask-rows`, one to three `Choice`s with a `label`, a `detail` that says what comes of it (up to two lines), an `icon` and an `id`. `ask-cursor` is the one in front. Whom it is about is `Friends.chat` while `chat-open`, else the friend at `cursor`. Give the keys to `Friends.key(...)` as before; a pointer calls `act("way:<n>")`. The rows, the title and the text stay as they were while the card goes.
* **Who was asked.** `Friend.asked` is "Invited", "Asked to play along" or "Plays along", and "" for everybody else. Draw it as a few quiet words beside the friend.
* **Joining** needs nothing of a theme: Y as before. A game of the library is started with its page (`Session.splash`) like any other, and leads into the friend's game.

A theme without the card must not say it has 1.63 and hide it: X opens it in every theme with `[friends]`, and the keys belong to it until B. Themes for an older version get no card: X tells in a notice that the menu of the friend (Start) has the same.

The new members are read by `themes/_golden-api163`.

### 3.65 One update for everything (1.64)

Foyer and its parts are updated with one button, and the page shows at length what is new. The global `Updates` has all of it; the host looks, fetches, checks, puts in, words everything and keeps the cursor.

* **Say that you have the page.** Add `"updates"` to `pages` in the `[screens]` table of `theme.toml`, and draw it where your other pages of Home stand (`route: "home"`, `page: "updates"`). "Updates" in the Settings opens it then. A theme that does not name it keeps the list in the Settings (section 3.63), also when its `theme.toml` leaves `pages` out.
* **Left: how things stand.** `title` in large letters, `lines` under it (amber while `tone` is "warn"), a bar while `state` is "looking" or "working" (`progress` from 0 to 1; -1: show that something happens, not how far it is). Then `rows`: the first `buttons` of them are buttons beside each other, the others stand below as lines, a "toggle" with a switch and a "page" with an arrow. `cursor` is the one in front; draw its `help` if you have room.
* **Right: the news.** `news-title`, `news-side` and `news`, in order: "title" is a part with its version, "head" a heading such as "Repaired", "item" one thing with a dot before it, "text" a paragraph. Draw `lead` stronger than `text`; Slint's `StyledText` with `@markdown("**\{n.lead}** \{n.text}")` keeps both in one paragraph. The news are often longer than the page: give them as much room as you can, and scroll them.
* **Keys.** Hand every key to `Updates.key(...)`. Only while `reading` is true do up and down stay with you: scroll the news by about a line and a half, and draw no row in front. RB (or right, past the last button) begins that, B or left ends it; the host does both. A pointer calls `select(i)` and `press(i)`, and its wheel scrolls the news at any time.
* **`@lco/mark.slint`** draws Foyer's own sign in any size, `FoyerMark { width: 64px; height: 64px; }`.

"Versions and repair" leads back into the Settings: the form "updates" with a row for each part, its version, its own news and the way back, as it was. There the switch and "Check for updates" are left out, because this page has them.

The new members are read by `themes/_golden-api164`.

## 4. What a theme must draw

The route ids are `home library collection hidden game details search settings properties
extensions theme-picker categories discovery stats achievements reader attract splash
theme-builder credits pictures`; the layer ids are `main-menu context-menu submenu add-to-category power
dialog picker osk text-entry filter pause logo`, plus the always-on `toast`. `docs/phase3-spec.md`
section 4 says what each is for and in which phase the app fills it. `Nav.go` and `Nav.open-layer`
refuse what this version cannot fill with "not available in this version": in phase 4 the layer
`pause` (phase 11) and the routes `discovery stats achievements reader attract theme-builder
credits`; `filter` and `categories` work since phase 4. (The layer `pause` is legacy since 1.9: no host opens it
now that the guide is drawn over the running game, see "The guide over a running game" below. `Actions` rows
`pause.resume` and `pause.quit` are legacy too. The layer id stays in the vocabulary, so `--bundled` still asks for a screen for it.) Since 1.10 `pictures` (a route, where a game's pictures are chosen) and `logo` (a layer, where its logo is placed) are in the vocabulary: the console cannot open them (`Nav.go` and `Nav.open-layer` refuse them like `credits`), NXE does, and `--bundled` asks every theme for a screen file for each. A screen file exports a
component `Screen`, has no required `in` properties, reads only contract globals, and has
`public function lco-focus()`. A screen you do not write comes from the `extends` chain and finally
from `base`.

Rules that cost the shipped theme time (details in `themes/base/README.md`):

* Create pages with `if Nav.route == ...`; keep layers always instantiated and toggle `visible`
  (destroying the layer that holds the keyboard focus loses the focus). A layer that takes focus
  whenever it exists (base's filter and pause) is created with `if` instead.
* Text is never smaller than 1/50 of the window height (21.6 px at 1080p): the removed (2026-12-19) `lco-theme conformance`
  fails a theme with smaller text on any route or layer, at 1080p and at 720p (the check reads the
  text box height, not the font size, so it can miss text squeezed into a taller box; the shipped
  theme's own source lint reads literal `font-size:` values only, so a size computed through a
  variable, `Tk.x` or a product is not linted. A third-party theme is not source-linted at all, so
  the rendered check is the only guard for it). A `WStyle` a theme builds must have `font` of at
  least `Lco.min-text()`.
* Reset a layer's state when it becomes the top layer, not in `lco-focus()`.
* Everything is keyed by `Game.key` (a stable string), never by list index, except `Library.select`.
* A field with `state != "value"` has no value: show nothing or "unknown", never a default.
* All durations go through `Motion.dur(ms)`; honour `Motion.reduced`.
* Callbacks have unnamed positional parameters. Pure functions must live in a global.

### Parameters: from `theme.toml` to a screen

A `[[param]]` table in `theme.toml` becomes a property on the `Theme` root and an entry in
`Params.items`:

```toml
[[param]]
key = "card-radius"      # id; the property name unless `target` is set
label = "Card corners"
kind = "slider"          # toggle slider select color text font image
default = 12
min = 0
max = 24
step = 2
```

```slint
export component Theme inherits Window {
    // the value arrives here, with the type of `kind` (number for a slider)
    in property <float> card-radius: 12;
    // a screen reads it through the root, or bind to Params.revision for derived values
}
```

The resolved value is the manifest default, then the variant, then the palette, then the user's
own setting; numbers are clamped to `min` and `max`. A param whose target property is missing or
of another type is a `param-invalid` warning and is ignored. Changing a value is a property
change, not a recompile. `Params.items` lists the same values for a screen that wants to draw a
settings list itself.

In the console a parameter stands in Settings > Customization. `section` says on which page: "Dashboard", "Game page" or
"Attract mode", "Movement" (1.53, under the speed of everything), "Profile" for the page of that name, or "Accessibility" (1.49, 3.45). One with another `section`, or with none, is on the
Dashboard page (1.49; before that it was not listed). A page lists the choices in the order of your file, with the switches under
them. `first = true` (1.57) puts a setting at the top, a switch too: your dark mode, for example.

A page of your own can set one as well: `Params.set(key, id)` keeps the choice `id` of a select (1.21), or "true" or "false" of a
toggle (1.57).

Under a theme's own settings stand the console's: what the console does, whatever theme is shown. Their keys are `motto`, `fact`,
`figure`, `welcome`, `game-art`, `category-deck`, `category-wall`, `online-info`, `trailer`, `xbox-trailers`, `attract-wait`,
`attract-style`, `attract-change` and `attract-oled` (1.61); `Params` answers for them too, and they have one value for all themes. A theme that declares a parameter of one of
these keys (with the same option ids) has a value of its own for it. One that changes nothing in your theme you leave out (1.49):

```toml
[settings]
without = ["category-deck", "welcome"]   # no decks of cards on the collections, no channel "welcome"
```

It is not listed then, and the console works as if it were not set.

### Key and focus rules

* B (Escape) must leave something on every route and every layer: it closes the top layer, else
  goes back. The host also runs `Nav.back()` when B is held for 1.5 s, so a theme that forgets it
  cannot trap the user. the removed (2026-12-19) `lco-theme conformance` presses Escape on every route and with every layer open over the library, home and details pages, in four data cases (normal, empty, one game, long names).
* A layer takes the keys while it is on top (`Nav.layer`); the page under it must not react.
* `lco-focus()` is called by the host after a page or layer opens and once more 60 ms later
  (the elements of a new page exist only after the next render). It must be safe to call twice.
* The host's own boxes (the confirmation for extension consent, the safe screen) take the keys
  and the pointer from the theme; a theme cannot answer them.
* The panic escapes (Ctrl+Alt+Shift+F12, or Select and Start held for 3 s on a pad) open the safe
  screen before any theme sees the key.

## 5. Widget library

`import { ... } from "@lco/widgets.slint"`: `HRow`, `VGrid`, `ActionList`, `ContextMenu`,
`PickerList`, `FormList`, `PanelView`, `DialogShell`, `OskGrid`, `TextEntryBox`, `HintBar`,
`ToastStack`, `Tile`, `CoverArt`, `HeroBackdrop`, `VideoSurface`, `FieldList`, `FieldRow`,
`RunnerBadge`, `Button`, `Toggle`, `Chip`, `Pill`, `ProgressBar`, `ProgressRing`, `Skeleton`,
`Marquee`, `ScrimGradient`, `PageTransition`, `RingFrame`, `ListRow`, `Focusable`, styled by the
`WStyle` struct. Key handling (the console key map) is built into the list widgets. The widgets
carry no console branding and no sounds; glyphs are drawn from shapes per pad family.

The focused card of the base theme is raised and scaled, and its ring and shadow overlap the lower
edge of the card above it by a few pixels (the raise is larger than the row gap). This is intended:
the focused card draws on top, like the focus pop of a console shelf. A theme that wants no overlap
sets a row gap of at least the raise plus the ring width.

Things the host does that a theme author needs to know (all in the `api.slint` comments):

* **Hint glyph `lb+rb`.** The library, settings and theme pages send one `Tab` prompt for the two
  shoulder buttons with the glyph value `lb+rb`. `HintBar` draws the `lb` and the `rb` glyph side by
  side, and the library `Glyph` draws the pair itself (two plates, or one `PgUp/PgDn` keycap on a
  keyboard). A theme that draws `h.glyph` with its own code must split the value at the `+`. This
  value is new in API 1.1, so the host sends it only to a theme that declares `api = "1.1"` or
  newer. A theme that declares 1.0 gets the two shoulder prompts as two hints (`lb` and `rb`, same
  label), so nothing it draws shows raw text.
* **A long word on a title card.** A card without a cover that has a single word wider than the card
  (for example `UNCHARTED(tm):`) draws its title on one line and elides it, so the word is never
  broken in the middle. The rest of the name is not on that card; it is on the Home title, the game
  page and the focused caption. A wide-script name (CJK) wraps over lines. This is a decision, not an
  oversight.
* **Variant and palette lists.** The base theme page finds the active entry in lists of any length, so
  Y and the palette keys step through all of them. The library helper `NavMath.index-of-choice` looks
  at the first 16 entries only: a theme that uses it for longer lists must find the entry itself.
* **`Theme.has-params` and `Themes.open-params`** (1.49): `has-params` is true for the theme in front when it
  declares parameters of its own, and `open-params` opens the settings page that lists them. The settings of a theme
  that is not in front cannot be opened, so it says false. Before 1.49 it was false for every theme but NXE.
* **`HintBar`** draws a hint only when it fits whole in the bar's width, and none after one that does
  not (base's own bar has the same rule). A theme that draws its own "Main menu" group beside the bar
  sets `without-guide: true` (the `guide` hint then takes no room) and ends the bar where that group
  starts, so "Main menu" is shown once and no hint runs under it; the four console looks do (`width:
  mm.x - self.x`).
* **The place on a list page.** When a theme selects a game on `library`, `collection` or `hidden`
  (`Library.select`, `select-key`, `select-in`), the app files it as that page's place, as
  `Nav.remember` does, so B from the game's page comes back on it although the theme never calls
  `Nav.remember` there. Not while the page that just opened waits for its lists: the app puts the ring
  on the remembered game then. `Nav.remember` stays for a theme that wants to file another place.
* **`DialogSpec.cancel-index`** is the button B selects. `-1` (or a value outside the buttons) means B
  does nothing; the base theme still closes a one-button dialog that is not a progress dialog on B, so
  a dialog with a single OK button can always be dismissed.

### Long lists

A library can hold thousands of games. Slint visits every element a theme has built on every frame,
also the ones scrolled out of a clipped area, and an interpreted theme pays more for each one (5 to
7 times compiled code at 5000 rows). A list that builds one element per game gets slower with every
game the user adds. Build elements only for the rows that can be on screen.

`HRow`, `VGrid` and `GroupedRows` of `@lco/widgets.slint` and base's `GameGrid` already do this: a
screen that shows its games with them costs the same with 50 games or 5000. A theme that draws its
own list of games uses a slot window, with the helpers of `NavMath`:

* **Slots:** `R = ceil(L / p) + 2 * M` slot rows, with `L` the length of the viewport, `p` the row
  pitch (tile plus gap) and `M` = 2 spare rows on each side: `NavMath.window-rows(L, p, 2)`.
* **The first row shown:** `first = clamp(floor(s / p) - M, 0, max(0, rows - R))`, with
  `rows = ceil(n / cols)` and `s` the strip's offset where it is now: read the animated `y` (or `x`)
  of the strip, not where it is going, so the window follows a glide.
  `NavMath.window-first(s, p, 2, rows, R)`.
* **Which row a slot shows:** slot row `r` (0 to R - 1) shows row `first + mod(r - first, R)`, with
  `mod(a, b) = Math.mod(Math.mod(a, b) + b, b)`: `NavMath.window-row(r, first, R)`. A slot keeps its
  row while the window slides; only the slot that leaves takes the row that enters, so a step of the
  focus rebuilds one row of tiles, not all of them.
* **Copy on change:** Slint re-evaluates every binding that depends on an animated value on each
  frame of the animation, and every binding that depends on a changed value even when its own
  result stays the same. Keep each slot's row in a plain property that a `changed` handler (and
  `init`) copies from the computed one: then only a slot whose row really changes reads its game
  again. Bound straight to the window, every slot reads its game again, and redoes everything drawn
  from it, on every frame of a glide.
* **Games:** slot `(r, c)` shows game `row * cols + c` (`cols` = 1 for a list or a row that runs
  along x). A slot past the last game draws nothing and takes no pointer input. The pointer acts on
  the slot's game index, never on the slot number.
* **Jumps:** a move of more than one row lands at once (no glide), so no empty rows slide past.
  Decide it before the strip moves: a glide keeps the duration it started with, and the slots'
  `changed` handlers can read the strip before a `changed` handler of the focus has run. Set the
  flag in the function that moves the focus (as `HRow` does); for a focus set from outside (the
  game the app remembers when a page opens, another tab's first game), derive it from values that
  handler stores (`lands` in `VGrid` and in base's `GameGrid`).
* **Paint order:** give each slot `z: <its game index>` when tiles overlap (a raised focused tile and
  its shadow): the slots are reused in any order, the game index keeps the order of the games.

A vertical list of games, one per row:

```slint
import { Game } from "@lco/api.slint";
import { NavMath, Tile } from "@lco/widgets.slint";

export component GameList inherits Rectangle {
    in property <[Game]> games;
    in property <int> cur;
    property <length> pitch: 90px;
    property <int> slots: NavMath.window-rows(root.height, root.pitch, 2);
    property <int> first: NavMath.window-first(-strip.y, root.pitch, 2, root.games.length, root.slots);
    clip: true;
    strip := Rectangle {
        y: Math.min(0px, root.height / 2 - root.cur * root.pitch);
        animate y { duration: 160ms; }
        for k in root.slots : slot := Rectangle {
            property <int> i-now: NavMath.window-row(k, root.first, root.slots);
            property <int> i: 0;
            init => { slot.i = slot.i-now; }
            changed i-now => { slot.i = slot.i-now; }
            z: slot.i;
            y: slot.i * root.pitch;
            height: root.pitch - 10px;
            if slot.i < root.games.length : Tile {
                game: root.games[slot.i];
                focused: slot.i == root.cur;
            }
        }
    }
}
```

`GroupedRows` builds a section's header and tiles only while the section is within one viewport of
the visible area (each section keeps an empty rectangle of its height in the layout), and its tiles
are a slot window of columns. It finds the app's selection by index, so a far section needs no
search. Bind its two inputs (API 1.3) next to `want-section` and `want-key`:

```slint
        want-section-index: Library.selected-section-index;
        want-in-section: Library.selected-in-section;
```

The focus moves there when the game at those indices has `want-key`; stale indices (another game)
are ignored. With -1 (an app older than 1.3, or no selection) it goes to the section named
`want-section`, onto `want-key` when that tile is built, else onto the section's first game.

Lists of values (tabs, categories, tags, filter values, menus, form rows, toasts) and Home's recent
row (the app sends at most 10 games) need no window. The favourites are as many as the user marks:
window them.

**The check:** the removed (2026-12-19) `lco-theme conformance` runs `items-per-game`. On Home, the Library (as a grid and
grouped by runner), Hidden games and Search it gives the theme 200 and then 2000 mock games and
counts every element the theme built, drawn or clipped away. A place that builds more than 64
elements more with the bigger library fails the theme, for example `items-per-game: library builds
2481 items with 200 games and 6081 with 2000; build only the visible rows (guide: "Long lists")`.

## 6. Loading, checking and fallback

* **Checking**: `lco-theme check <dir>... [--quick] [--json] [--strict] [--mock N] [--timeout S]
  [--budget MS] [--no-instantiate]` compiles the theme against the real API, checks the manifest, imports and
  assets, and instantiates it with mock data in every data variant (`--quick`: the normal case only) (normal, empty, one game, 5000
  games, long names, right-to-left, no art, running, hidden, no trailer, unknown fields) on every
  route and layer; `--mock N` adds one more case with N games; `--budget MS` sets the compile time above which `slow-compile` warns (default 150; 1500 in a debug build; the app's own checks pass 1000, because the machine can be busy when the app checks and the report is kept). Errors are `file:line:col`.
  The command line runs the check on a worker thread of the command (see the command table), not in
  a child process; only the app validates in a child process.
* **Conformance**: the removed (2026-12-19) `lco-theme conformance <dir>... [--bundled]` is the test every theme should pass
  (spec 9.2.2): everything `check` does, plus Escape (B) goes back on every route and closes every
  layer, the arrow keys move the selection and Return (A) does something on the library page, arrow keys with a layer open never move the page behind it, no text on any route or layer is
  smaller than window height / 50 (at 1920x1080 and 1280x720), no game name (long English, and long Thai with no spaces) is given a box wider than half or taller than a third of the window on Home, Library, Search or the game page, no list of games builds elements for every game (`items-per-game`, see "Long lists" in section 5), and Slint logs no warning or binding loop. The name check measures the box a theme draws the name in; it cannot see text that spills out of a small box. A panic in the checker is reported as a failure of the theme. `--bundled` also requires a file
  in `screens/` for every route and layer (a shipped theme must not rely on a parent).
* **In the app**: a theme is validated in a child process with a 5 second limit and the result is
  cached by folder hash. A broken theme is refused and the running one stays; at start an invalid
  saved theme falls back to `base`; if `base` itself fails the app shows a small safe-mode screen.
  Boot guard: a theme whose start was attempted several times without reaching a first frame is replaced by `base` at the next start. A start counts as good once the theme has run 30 s (120 s before 2026-11-28) with its focus delivered, a ticking loop and a frame the renderer reported. If the renderer reports no frame at all (an occluded or powered-off output can do that), the start counts as good at the third 30 s tick (90 s; 6 minutes before 2026-11-28) with focus and heartbeat; a theme that fails earlier is still counted.
* **Off the UI thread**: validation, the compile and the picker's status list run on a worker
  thread. The window keeps drawing (and the pad keeps working) while a switch is prepared; the
  screen fades to black for the swap. A switch that takes longer than 30 seconds is given up with
  `validator-timeout` and the running theme stays. Starting another switch drops the older one.
  Start-up builds the first theme blocking, right after the window is shown (fullscreen is requested before the show, and moved to the configured output as soon as Slint has created the window).
* **Questions the app asks itself**: a theme can call every callback of the API, so anything that
  grants something is asked by the app, not by the theme. The consent to run an extension, removing
  an extension, and saving a command-like extension setting open a box drawn by the compiled host
  window. Only keys that window receives answer it (Left or Right to pick, A to answer; Cancel is
  selected first); keys go to the box and `Dialog.respond` does nothing for it. For the dialogs a theme does draw, the console counts the action button of `Dialog.respond` (index 1, and 2 for the unsaved-changes guard) only for the top dialog layer, after an accept press the host saw (Enter, Space, pad A, a click or a touch; arrow keys and D-pad moves do not count) and after 300 ms on screen: a dialog that answers on a timer is ignored. Cancel (any other answer) always closes the question at once. NXE orders its buttons the other way and does not gate the answer; see "Dialogs" in section 3.9 and never hard-code which index means Yes. A theme that
  steals the focus back can make the box harder to answer: the box takes the keys again on a
  200 ms timer, and nothing guarantees that this wins against a theme that grabs the focus again at
  once (r22-HC-4 is only partly fixed); it can never answer the box itself.
  Theme authors do not draw these. `Forms.set-text` and `Themes.remove` are not acted on by the
  app today; when they are, they will need the same gate.
* **Files**: a theme's files must be real files. A symbolic link as `theme.slint` or as any
  imported `.slint` file, or an import that goes through a linked folder inside the theme folder,
  is an `import-escape` error (its target could be any text on the machine), and folder walks do not follow links. A theme folder itself may be a link.
* **Inherited entry file**: a theme without its own `theme.slint` uses its parent's. The text is
  compiled at the child's path so the child's own screens and components win, relative
  `@image-url` paths in it point into the parent (unless the child ships a file of that name), and
  its errors are named after the parent (`parent/theme.slint:3:1`).
* **Per screen**: a screen file that fails to compile is replaced by the parent's (or `base`'s) and a
  warning is listed; only a screen no theme can supply rejects the theme.
* **Switching**: main menu > Themes. The console asks "Keep this theme?" and reverts after 15 seconds
  (Cancel is the default). Hold Select+Start for 3 seconds or press Ctrl+Alt+Shift+F12 for safe mode (the app reads both before any theme sees them, so a theme that swallows keys cannot block them). Holding B for 1.5 seconds closes the top layer or goes back even if the theme ignores Escape. Without the `lco-theme` checker next to the app, only the shipped themes can be loaded.
* **Safe screen**: a start that failed twice in a row, or `LCO_NXE_SAFE=1`, starts the safe screen with no theme; picking a theme there starts it and resets the boot record. The renderer fallback, `--safe-mode`, `--theme-dev` and `lco-theme dev` were removed 2026-12-19 with the Hub host.
* **Packaging**: `lco-theme pack` makes a `.lcotheme` (the folder zipped); `lco-theme install` unpacks
  it into a temporary folder, validates and renames. Nothing runs at install.

### Command reference

| Command | What | Exit codes |
|---|---|---|
| `lco-theme check <dir>... [--quick]` | validate one or more theme folders; every data case (empty library, one game, long names, 5000 games) unless `--quick`, which runs the normal case only (the app's own start-up check) | 0 ok, 1 errors or timeout, 2 usage, 3 warnings with `--strict`, 4 validator died; several folders: the worst wins (2, then 4, 1, 3) |
| `lco-theme pack <dir> [-o file]` | check (with instantiation, every data case), then zip | 0, 1 errors or timeout, 2 usage, 4 validator died |
| `lco-theme install <file> [--into dir]` | unpack, validate (every data case), rename into the user folder | 0, 1 refused, 2 usage, 4 validator died |
| `lco-theme new <id> [--extends <theme> \| --standalone] [--into dir]` | scaffold a standalone API theme (`--extends` names an existing theme and fails when it is missing) | 0, 1 refused, 2 usage |
| `lco-theme list` | themes found, with status | 0 |
| `lco-theme screens` / `schema` | the route and layer ids / the manifest schema | 0 |

An unknown option, an option the command does not read (`pack --json`), a missing or
malformed value (`--timeout -1`) and too many arguments are usage errors (exit 2). The default
timeout is 20 seconds per folder and at most 3600. The check runs on a
worker thread of the command, not in a child process: a timeout abandons the thread and exits.

## 7. Licensing rules

Shipped themes use only original art and OFL or Apache fonts; sounds are silent by default (CC0 or
synthesised only). No console logos, console fonts, console sounds or store trade dress. Every asset
and font needs a licence entry in `theme.toml` or `ASSETS-LICENSE`. Your own themes can use what
you are allowed to use; art you cannot redistribute belongs in `user-assets/`.

## Notes from the hardening pass

* **Assets and icons.** `Lco.asset(slot)` reads `user-assets/<theme-id>/`, then `assets/` of the theme and of each theme it extends. `Lco.icon(name)` reads the `icons/` folders of that chain, then the built-in `lco/icons`; no built-in set exists yet, so an unknown icon gives the placeholder. `lco-theme dev` reads the same folders.
* **Text size.** `Lco.min-text()` is the window height divided by 50 (`WStyle.min-text` in the widgets). The font scale is limited to 0.8 to 1.6. Backdrop blur exists in Slint 1.19 (Skia and femtovg draw it; the software renderer does not).
* **Right to left.** The widget library does not mirror for `Lco.rtl`: widgets draw text unchanged and leave the layout to the theme. A theme must mirror its own layout when `Lco.rtl` is true.
* **Submenus.** `Actions.open-sub` opens a `submenu` layer and `Actions.menu` then holds the children with `menu-depth` 2. It does nothing when the action has no children or no context menu is open.
* **Secrets.** A typed secret is handed to its owner once, in the `Change` returned by `save()`; a theme never sees it.
* **Source of an extension's text.** `DialogSpec` and `ToastItem` have no source member: for an extension action the host writes the extension name into the dialog title ("<ext>: ...") and a first body line "From <ext>", and prefixes toasts with "<ext>: ".
* **Unknown values.** `Game.playtime-s` and `last-played-s` are -1 when unknown; the badge key for a game that is not installed is `not-installed`.


## The guide over a running game (`Lco.overlay`) and `GuideView`

The NXE theme draws its guide with one shared component, `GuideView` (`nxe/nxe/guide/guide-view.slint`). The
console screen `screens/main-menu.slint` is a thin `Page` around it. The in-game overlay process draws the same
view over the game's picture. How the overlay process finds and runs it is in `docs/overlay-api.md`; this section is
what a theme has to provide.

Over a game the guide is that of the theme the console shows, when its `theme.toml` has an `[overlay] file`; every other
theme has NXE's (before 1.49 it was NXE's for all of them). "The theme" below is the one the overlay was started with.

* **What a theme needs.** `[overlay] file` in `theme.toml` (the overlay is started with that file and finds the theme
  from it), and the files below with every file they import, all in the theme folder itself (a file of a theme it extends
  does not count). `@lco` is the library the console itself uses. The wrapper the overlay generates (`wrapper()` in
  `crates/lco-overlay/src/style.rs`) imports:
  * `guide/guide-view.slint`, exporting `GuideView` and `PageRow`: the guide;
  * `components/look.slint`, exporting `Clock` and `Test` (re-exported for the host);
  * `components/calm.slint`, exporting `Calm`: the time the dim behind the guide takes to clear;
  * `components/text.slint`, exporting `TextGuide` and `Type`: the tab names the host turns;
  * `components/overlay.slint`, exporting `Overlay`, and `components/quit-ask.slint`, exporting `AskLayout`: the question
    before stopping;
  * `components/keyboard.slint`, exporting `Keyboard`: typing over the web browser and the name of a layout profile;
  * `screens/toast.slint`, exporting `Screen`: the web browser's notices.

  **The least there must be of each** stands at the end of this section, ready to be copied; `nxe/nxe`, `themes/lumen`
  and `themes/iris` are three complete examples. If one of the files is missing or does not compile, or lacks something the wrapper uses, the overlay logs the WARN
  "overlay: no guide view (...); drawing the v3 style" and draws the plainer v3 style, and the player is not told.
  `lco-theme check` warns `overlay-guide` when a theme with a guide of its own lacks the key or one of these files, and
  `crates/lco-overlay/tests/guide_contract.rs` fails first when a theme of this repository loses a member, and it
  compiles the files of the end of this section.
* **`Lco.overlay`** (read only, set by the host) is true only in the overlay process. When it is true a theme's
  guide must: draw no rotated text (the software renderer ignores rotation: the host draws the tab names turned and
  hands them over as pictures, `word-images` and `side-words` below); draw no window dim (the wrapper draws it, unless
  the theme says `dim = false`, section 3.42); grow
  the panel by its size, not by a transform (the software renderer ignores transform-scale), and run animations at
  `Motion.scale` like the console (NXE reads `Calm.scale`, which follows `Motion.scale`; the overlay gets the user's motion setting from the console's
  snapshot, and 0 with reduced motion); draw no Clock or orb glint; and hide the
  now-playing block and the row that quits the console (`ActionItem.quit`, never matched by id). `Lco.has("overlay")` is a
  different thing: it says that the host can run the overlay, not that this instance is that guide.
* **Seeded and not seeded.** In the overlay process these are filled: `Lco`, `Motion`, `Nav` (`route` is "" and `layer`
  is "main-menu" at the start), `Library` (`recent`, `games` and `favourites` only), `Profile` (`name`, `initial`,
  `has-picture`, `picture`), `Session` (`has-running`, `running`, `primary`), `Input` (`hints`, `pad-family`, `glyph-set`,
  `pad-connected`, `down` (always ""), `pad-battery` (-1), `last-device` ("pad" once the web browser's bar or a keyboard
  was up)), `System` (`time-text`, `clock-24h`, `date-text`, `user-name`, `user-initial`), `Params` (what the user has set, since
  1.49), `Tokens`, `Actions.main`, `Actions.power` and `GuideMenu` (`cards` only where the theme asks for them, section 3.42); also `Browser` (the web browser's bar and tab
  strip), `TextEntry` (while something is typed), `Toasts` (the web browser's notices, and what came by itself where the theme asks for it, section 3.44) and `Captures`. All the
  other globals (`Dialog`, `Music`, `Channels`, `Avatar`, `Creations`, `Online`, `Artwork`, `Saves`, `Decks`, `Forms`
  and the rest of `Library`, `Profile` and `Actions`) keep their defaults. `Lco.asset` answers an empty picture; `Lco.sound` works, the
  console plays it. `Params.text(key)`, `flag`, `num` and `color` say what the user has set in your theme since 1.49 (`Params.items`
  stays empty); a console before that tells nothing, and they answer "", false, 0 and a grey: draw your default then. Guard on `Lco.overlay` whatever you read from a
  global that is not seeded.
* **`GuideView` properties.** In: `on-top` (the guide is open: false, then true, plays the opening), `repeating` (the key that
  comes is held down), `sub` ("" for the guide's own rows; any other word for a page of the host, drawn from `page-items`:
  "controllers" and "layout" over a game, "order" in the console), `page-items` (`[PageRow]`), `page-current`, `page-cell`, `page-family` (the value of `Input.pad-family`), `page-pressed`, `page-heading`, `page-note`,
  and, over a game only, the turned tab names as pictures, one for each tab: `word-images` (`[image]`, drawn for the tab
  in front) and `side-words` (`[image]`, drawn on the side tabs). Out: `zone-name`, `own-back`, `there` (something of the guide is still
  drawn; for the console), `tab`, `cur-row`,
  `names` (`[string]`, the tab names the host turns) and `cur-id` (1.39, the id of the row with the bar).
* **`PageRow`** is the API's `GuideRow` under this name (`import { GuideRow as PageRow } from
  "@lco/api.slint"; export { PageRow }`): fourteen fields the host fills by name: `id`, `label`, `detail`,
  `enabled`, `off`, `pad`, `wireless`, `slot`, `up`, `down`, `ident`, `family` and, since 1.29, `profile` and `checked`.
* **Callbacks.** `page-activate(row)`, `page-activate-cell(row, cell)`, `page-pointed(row)`.
* **Functions.** `enter()`, `open-on(tab, row)`, `id-at(tab, i)` (up to 1.38; from 1.39 the overlay reads `cur-id`), and
  the keys `key-up`, `key-down`, `key-left`, `key-right`, `key-activate`, `key-secondary`, `key-tertiary`,
  `key-shoulder(d)`, `key-back`, since 1.34 `key-options` and since 1.49 `key-view` and `key-trigger(d)`. The overlay maps LB to `key-shoulder(-1)`, RB to
  `key-shoulder(1)`, LT to `key-trigger(-1)`, RT to `key-trigger(1)`, Start over an enlarged capture to `key-options` and Select (View, Create) to `key-view`, and sets
  `on-top` while the guide is open. Only the console calls `row-id(tab, i)` and `key-wheel(d)`, and only the console reads `zone-name` and `there`.
  The overlay never uses them, but `GuideView` is shared with the console screen, so they stay in the file.
* **B.** While `own-back` is true, B calls `key-back()` and the guide stays; else B closes the guide. The overlay asks a theme
  whose `api` is 1.49 or newer. For an older one it goes by what the host itself has open (a small menu, a grown capture).
* **Tabs.** `tab` and `open-on(tab, row)` are a place in `GuideMenu.tab-list`: favourites, games, the user's, Share (only over a game with Share rows), system (`GuideMenu.tab-kinds` says which is which)
  (`open-on` of the system tab opens: volume and brightness (one row since 1.39; only what can be read), Settings, the extensions row, then the power rows).
  A on a game of the favourites or games tab calls `Nav.go("game", key)`: the game's page opens in the console (the overlay
  raises the console for it); a game is never started from these tabs. Quick launch is what starts one (`Session.launch`). The guide has no Game library,
  Your avatars or Themes row (the host leaves `nav.library`, `nav.figures` and `nav.themes` out of `GuideMenu`; it still
  answers `Actions.invoke` of them for other themes and shortcuts). The game that runs is named beside the controller sign at the top of the panel (`Guide.playing`), in the console and over a game; the console has no block of buttons for it any more.
* **Rows.** The rows come from `Library.favourites`, `Library.recent` and the lists of `GuideMenu` (`player`, `system`,
  `share`), which the host sorts from `Actions.main` and `Actions.power`. While a game runs
  `nav.resume` (Return to game) and `nav.quit-game` (Quit game) come first on the user's tab, in the console too (over an app "Return to app" and "Close app", in a guide with cards), and
  `nav.controller-order` (Controller order), `nav.controller-settings` (Controller settings) and `nav.layout` (Controller layout) are no longer rows (1.27): the player's tab has one `nav.controllers` row, in game and in the console (off when InputPlumber is off). `Actions.invoke` of `nav.controllers` and `nav.controller-order` is
  answered by the host, which then sets `sub`; `nav.controller-settings` and `nav.layout` open a page in the console (in game the overlay asks the console to open it); `GuideView` shows `pages.slint` (`GuidePage`) in place of the rows while
  `sub` is not empty. The Controller order page and the layout profile pages are drawn by the theme's `GuidePage` from `page-items`; the
  host builds the rows. The overlay leaves out the row with `ActionItem.quit`.
  Guide button chords (a console setting, on by default): Guide plus a partner button takes a screenshot, changes the volume,
  asks to quit the game or turns the controller off instead of opening the guide. With chords on the guide opens when Guide is
  released and no partner fired. This is the host's business; a theme sees nothing of it and `Input.pad-family` may be
  "xbox", "playstation", "playstation-swapped", "nintendo" or "universal" (see `Input` in the reference).
* **The question before stopping a game or the console.** The wrapper draws it itself with the theme's `Overlay` and
  `AskLayout` (in NXE the look of the console's own dialog: panel, the game's picture and name, the two rows; see `docs/overlay-api.md`)
  and the host's texts (`lco_core::guide::quit_confirm` and `power_confirm`; not a key of `theme.toml`). A
  theme's `GuideView` is not asked for it.
* **Rows that change while the guide is open.** A game starts or stops (Return to game and Quit game come and go at the top
  of the user tab), a controller comes (the Controllers row), the last played change their order, or a
  favourite is added or taken away: `GuideView` keeps every tab's cursor on the same row, the one with the same `id` (a game's
  `key` on the first two tabs), including the places of the tabs that are not in front and the cursor during a tab turn. A
  row that is gone leaves the old number, kept in range (as `lco_core::guide::cursor_after`). It is silent: no sound, no
  landing of the bar. Nothing to do in a host: it replaces the lists of `GuideMenu`, `Library.favourites` or
  `Library.recent` (a model that is replaced, or changes its length, is seen). The first 128 favourites are followed by
  id; past that the cursor keeps its number. Out: `cur-row` is the row with the bar.
* **Legend.** The button legend is drawn from `Input.hints`.

### The least a guide over a game needs

Eight files. With them the overlay comes up, answers every key and asks before it stops a game; how it looks is up to you. (A test
compiles them as they stand here: `the_least_of_the_guide_is_enough`.)

```slint
// guide/guide-view.slint
import { Actions, GuideRow as PageRow, Lco } from "@lco/api.slint";
export { PageRow }

export component GuideView inherits Rectangle {
    in property <bool> on-top: true;
    in property <bool> repeating: false;
    in property <string> sub: "";
    in property <[PageRow]> page-items;
    in property <int> page-current: 0;
    in property <int> page-cell: 0;
    in property <int> page-pressed: -1;
    in property <string> page-heading;
    in property <string> page-note;
    in property <string> page-family: "xbox";
    in property <[image]> word-images;
    in property <[image]> side-words;
    callback page-activate(int);
    callback page-activate-cell(int, int);
    callback page-pointed(int);
    out property <int> tab: 0;
    out property <int> cur-row: 0;
    out property <string> cur-id: root.id-at(root.tab, root.cur-row);
    out property <[string]> names: [];
    out property <string> zone-name: "guide";
    out property <bool> there: root.on-top;
    // true while B closes something of the guide's own
    out property <bool> own-back: false;
    public pure function id-at(t: int, i: int) -> string { return i >= 0 && i < Actions.main.length ? Actions.main[i].id : ""; }
    public pure function row-id(t: int, i: int) -> string { return root.id-at(t, i); }
    public function enter() { root.cur-row = 0; }
    public function open-on(t: int, i: int) { root.cur-row = i; }
    function step(d: int) {
        if (root.cur-row + d >= 0 && root.cur-row + d < Actions.main.length) { root.cur-row += d; Lco.sound("move"); }
    }
    public function key-up() { root.step(-1); }
    public function key-down() { root.step(1); }
    public function key-left() { }
    public function key-right() { }
    // on a page of the host (`sub`) A is the page's; on the rows it is the row's
    public function key-activate() {
        if (root.sub != "") { root.page-activate(root.page-current); }
        else if (root.cur-id != "") { Actions.invoke(root.cur-id, ""); }
    }
    public function key-secondary() { }
    public function key-tertiary() { }
    public function key-shoulder(d: int) { }
    public function key-trigger(d: int) { }
    public function key-wheel(d: int) { root.step(d); }
    public function key-options() { }
    // Select: nothing here (a guide with a Share panel may open it)
    public function key-view() { }
    public function key-back() { }
    for a[i] in root.sub == "" ? Actions.main : [] : Text {
        x: 80 * Lco.px; y: (200 + 60 * i) * Lco.px; font-size: 30 * Lco.px;
        color: i == root.cur-row ? #ffffff : #a0a0a0; text: a.label;
    }
    for p[i] in root.sub != "" ? root.page-items : [] : Text {
        x: 80 * Lco.px; y: (200 + 60 * i) * Lco.px; font-size: 30 * Lco.px;
        color: i == root.page-current ? #ffffff : #a0a0a0; text: p.label;
    }
}
```

```slint
// components/look.slint
export global Clock { in property <float> strength: 1; }
export global Test { in property <bool> on: false; }
```

```slint
// components/text.slint
export global Type { out property <bool> own: true; }
export component TextGuide inherits Text {
    in property <length> baseline;
    in property <length> cap;
    in property <float> spacing: 0;
    in property <float> embolden: 0;
    out property <length> text-width: self.preferred-width;
    y: root.baseline - 1.4 * root.cap; font-size: 1.4 * root.cap;
}
```

```slint
// components/calm.slint
import { Motion } from "@lco/api.slint";
export global Calm { out property <float> scale: Motion.scale; }
```

```slint
// components/overlay.slint
// The plate of the question; what stands on it (AskLayout) says where it is.
export component Overlay inherits Rectangle {
    in property <bool> open;
    in property <bool> game;
    in property <string> title;
    in property <length> slab-x;
    in property <length> slab-y;
    in property <length> slab-w;
    in property <length> slab-h;
    callback pressed-outside();
    out property <bool> there: root.open;
    // how dark it is behind the plate, and how strong the bar on the answers is
    out property <float> part-a: root.open ? 0.7 : 0;
    out property <float> bar-strength: 1;
    public function choose() { }
    if root.open : TouchArea { clicked => { root.pressed-outside(); } }
    Rectangle {
        visible: root.open;
        Rectangle { x: root.slab-x; y: root.slab-y; width: root.slab-w; height: root.slab-h; background: #202020; TouchArea { } }
        Text { x: root.slab-x; y: root.slab-y; width: root.slab-w; height: 60px; horizontal-alignment: center; vertical-alignment: center; color: #ffffff; text: root.title; }
        @children
    }
}
```

```slint
// components/quit-ask.slint
import { Lco } from "@lco/api.slint";
export component AskLayout inherits Rectangle {
    // the game it is about; without one only the text
    in property <bool> subject;
    in property <string> name;
    in property <string> initial;
    in property <image> picture;
    in property <bool> has-picture;
    in property <string> body;
    in property <[string]> buttons;
    in property <bool> live;
    in property <float> bar-strength: 1;
    callback chosen(int);
    callback moved(int);
    callback pointed(int);
    out property <int> current: 1;
    // the answer in front changes, with a sound (`go`) and without one (`jump`)
    public function go(i: int) { if (root.current != i) { root.current = i; root.moved(i); } }
    public function jump(i: int) { root.current = i; }
    // where the plate and its parts are
    out property <length> slab-w: 800 * Lco.px;
    out property <length> slab-h: 420 * Lco.px;
    out property <length> slab-x: (root.width - root.slab-w) / 2;
    out property <length> slab-y: (root.height - root.slab-h) / 2;
    out property <length> picture-top: root.slab-y + 60 * Lco.px;
    out property <length> picture-bottom: root.picture-top;
    out property <length> name-top: root.picture-bottom;
    out property <length> name-bottom: root.name-top + 50 * Lco.px;
    out property <length> warn-top: root.name-bottom;
    out property <length> warn-bottom: root.warn-top + 120 * Lco.px;
    out property <length> rows-top: root.warn-bottom + 20 * Lco.px;
    out property <int> shown-name-lines: 1;
    out property <int> shown-warn-lines: 2;
    Text { x: root.slab-x; y: root.name-top; width: root.slab-w; horizontal-alignment: center; color: #ffffff; font-size: 30 * Lco.px; text: root.name; }
    Text { x: root.slab-x; y: root.warn-top; width: root.slab-w; horizontal-alignment: center; color: #c0c0c0; font-size: 24 * Lco.px; text: root.body; wrap: word-wrap; }
    for b[i] in root.buttons : Text {
        x: root.slab-x; y: root.rows-top + 60 * i * Lco.px; width: root.slab-w; height: 60 * Lco.px; horizontal-alignment: center;
        color: i == root.current ? #ffffff : #808080; font-size: 28 * Lco.px; text: b;
        TouchArea { enabled: root.live; clicked => { root.chosen(i); } moved => { root.pointed(i); } }
    }
}
```

```slint
// components/keyboard.slint
// For the text fields of the console's web browser over a game; TextEntry has the text and the keys.
export component Keyboard inherits Rectangle {
    in property <bool> open;
    in property <bool> game;
    callback moved();
    callback pressed-outside();
    public function start() { }
    public function across(d: int) { }
    public function along(d: int, repeating: bool) { }
    public function press() { }
    public function lit(part: int, k: int) { }
    public function from-suggestions() -> bool { return false; }
    public function symbols() { }
    public function third() { }
    public function shift() { }
}
```

```slint
// screens/toast.slint
import { Lco, Toasts } from "@lco/api.slint";
export component Screen inherits Rectangle {
    for t[i] in Toasts.items : Text { x: 40 * Lco.px; y: (40 + 50 * i) * Lco.px; color: #ffffff; font-size: 26 * Lco.px; text: t.text; }
}
```

## Controller layouts (1.29)

The guide's Controller order page shows, per player slot, which layout profile the slot uses, and
has two sub pages (`GuidePages.sub` "profiles" and "template") to pick one. The host decides all of
it; a theme only draws three additions:

- `GuideRow.profile`: on a player-slot row, the slot's profile name ("Default", "Racing", "Story
  · this game"); empty on every other row. Draw it right-aligned where the detail sits on other rows,
  at most 40 % of the row width, and cap the label to what is left.
- `GuideRow.checked`: on the profile pages, the row in use (the slot's profile, the template
  chosen). Draw it as a dot or tick; it is never a button state.
- `GuideMenu.tab-start`: the index in `GuideMenu.tab-list` of the player's tab, the one the guide opens
  on. A theme that opens the guide on a fixed index must use this instead, because the tab list
  changes with Share.

The text entry for naming a profile has the owner "profile-name" (`TextEntry.owner`). Older themes
see the new rows as ordinary rows with an empty profile and `checked` false.

## Share tab and captures (1.34)

The guide's Share tab has three rows (`GuideMenu.share`): `share.shot` (take a screenshot),
`share.save` (Save gameplay, with a submenu) and `nav.captures` (capture settings). Under them it
shows the newest captures as a strip of thumbnails, and one capture can grow into a preview inside the
guide. The host decides all of it (scanning, thumbnails, decoding, sound, the cursor, delete, every
word); a theme draws four things and sends the keys back:

- The Save gameplay dropdown (since 1.39 it is also the small menu of its row, see 3.33: a new theme draws that instead): `GuideMenu.share-open` says whether it is open and
  `GuideMenu.share-options` holds its rows (`ActionItem`). A on `share.save` goes through
  `Actions.invoke`, as for any row, and the host opens and closes the dropdown. A on an option calls
  `Actions.invoke(option.id, "")`. B or Left inside the dropdown calls `GuideMenu.share-drop("close")`
  (`share-drop` takes only "open", "close" or "toggle", never an option id).
  A theme whose `theme.toml` names an `api` below 1.34 cannot draw it, so it gets every row in
  `GuideMenu.share` itself, as before (1.25).
- The strip: `Captures.items` (`CaptureItem`: `kind` "clip" or "shot", `title`, `line`, `thumb` with
  `has-thumb`, `length-text`, `when-text`), `Captures.cursor` and `Captures.empty-text`, which is
  the line to show when `Captures.count` is 0. Left and Right call `Captures.nudge(-1)` and
  `Captures.nudge(1)`; A calls `Captures.act("open")`.
- The grown preview: `Captures.preview-state` is not empty while one is shown. Draw
  `preview-image` (when `preview-has-image`), a bar from `preview-progress` (0 to 1), `preview-time-text`
  and `preview-note`, and the legend from `preview-hints`. `preview-state` is "" (none), "poster" (grown, the first frame is not there yet; also a
  screenshot), "playing", "paused", "ended" or "failed" (open: draw a word you do not know as "poster"). While it is grown, A calls
  `Captures.act("toggle")`, B `act("close")`, Start `act("menu")`, Left and Right `act("rewind")` and `act("forward")`, and LB and RB
  `nudge` (before 1.45 Left and Right were `nudge`, see section 3.37). Since 1.49 `preview-at-start` and `preview-at-end` say that the
  clip has no further to go back or on: a step there changes nothing, and a theme with sounds of its own can say so. They hold while a
  clip is trimmed too, and `Gallery` has the same two.
- The capture menu: when `Captures.menu-open` is true, draw `menu-title` and `menu`; A on a row calls
  `Captures.act("menu:" + id)` and B `Captures.act("menu-close")`.

How NXE moves between these (a theme's own business, not part of the contract): Down from the last row goes to the strip and Up goes back; Left on the first card turns to the tab before. While the dropdown or the preview is open, B closes it and never the guide. The dropdown is a small menu over the rows: Left, Right and LB/RB do nothing in it. In the preview Left and Right skip in the clip and LB/RB step through the captures (1.45). The row with `has-submenu` has a small sign at its right end that points down, and up while its list is open. When the Share tab stops being in front by any way (Right, a click on a tab, LB/RB, the host choosing another tab), NXE sends `menu-close()` and `act("away")` (1.46; before it `act("menu-close")` and `act("close")`): the host does not know which tab a theme shows.

A theme that draws none of this keeps working: the Share rows are ordinary rows, and the strip and
the preview are only something it leaves out. `Blanks.capture-item` is an empty `CaptureItem` for placeholders.

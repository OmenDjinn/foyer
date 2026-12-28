> Historical: describes the old Hub host and themes deleted 2026-12-19; copy in ~/Documents/Foyer-shelved-themes-reference

# Phase 6a, part flow: the Flow look (PS4 layout)

Branch `phase6a-flow`, worktree `.worktrees/p6a-flow`, from `a4cb2b7`. Spec: `docs/phase6a-spec.md`
sections 3.1, 3.2, 5 and 8.1.

## What was built

`themes/flow/`: id `flow`, name "Flow", API 1.2, extends `base`. Nothing is bound to API 1.3.

- **Manifest** (`theme.toml`): all 33 screens in `[screens] implemented`, `params = ["organizer",
  "rules"]`; `[nav]` and `[[nav.roots]]` as in the Flow probe (home, library, categories, hidden,
  settings); `[input] nav_style = "row"`; a `[confirm]` table in the look's colours; `[audio]
  ui_synth = "tick"` (no sound file ships); `[media] hero_blur` and `[media.slots]` as data only;
  six background palettes; 52 `[[param]]` entries, each with its source in a comment (the review
  fix r3 added the panel, dialog, Details, power, cover, game page, search field, list row, glow,
  running dot, runner badge and glyph sizes); three `[[credits]]`; the three Open Sans `[[font]]`
  files.
- **Every route and layer has its own file** (`screens/`, 33 files). Own layouts: Home, Library,
  collection, game page, Details, Search, context menu, submenu, main menu, power, dialog, toast,
  splash and attract. Thin files over base's widgets in the look's colours: Settings, Properties,
  extensions, theme picker, panel, OSK, picker, text entry, filter, categories, hidden,
  add-to-category. Spec 3.2 lists properties, picker, filter, text-entry, add-to-category,
  categories and hidden as "own layout": here they are the Flow probe's files with the look's
  colours and square tiles (a default, see "Defaults chosen"). Placeholders in the look's style for
  the later screens (discovery, stats, achievements, reader, theme builder, credits, pause).
- **Home**: the function strip on top (zone `top`: Library, Categories, Hidden, Settings, Search,
  Power, and the clock); one row of square tiles (zone `shelf`): 256 px, gap 16, the first tile at
  x = 96; from the second tile on the focus is pinned at slot 1 and the row slides under it; the
  focused tile is 300 px with a 4 px white border and glow, its right neighbours move 44 px; the
  recent games end with a wide (2:1) Library tile; the title under the focused tile; three info
  cards under it (zone `strip`: Start, Activity, Details).
- **The pointer on the row** (Home and Search; review fix r1): hover moves the focus to the tile
  under the pointer (phase 4 D43) but does not slide the row: only a key puts the focus back in
  slot 1. So the hovered tile grows where it is and stays under the pointer, and small moves on it
  step nothing. A click on the focused tile is A (Home starts the game, Search opens its page); a
  click on a tile without the focus (a key moved the focus away while the pointer stood still) only
  focuses it. A right-click focuses the tile and opens its menu.
- **Keys on Home** (D-5): A starts the focused game (`Actions.invoke("game.play", key)`; a running
  game is brought forward with `Session.focus-running`; the wide tile opens the Library). Down goes
  to the strip, Down again calls `Nav.go("details", key)`. Up goes to the function strip. LB/RB step
  6 tiles, LT/RT go to the ends. Menu opens the game menu (not on the wide tile). Y searches, Guide
  opens the main menu. B goes to the first tile; on the first tile it calls `Nav.back()`.
- **Library**: the tab row on top; LB/RB call `Library.select-tab-id` with the next or previous tab
  (wrapping); a 6-column grid of square tiles, or grouped rows of square tiles; A opens the game
  page (phase 4 spec 6.0 `grid`), Menu the game menu.
- **Row math** in `themes/flow/components/row.slint` (`FlowRow.first`, `FlowRow.x`, `FlowRow.page`,
  `TileRow.pin-to`; D-3), used by Home and Search.
- **Sounds**: `Lco.sound("move")` once for each real focus change and never for a row the screen
  sets itself (a layer opening, the focus coming back, a form the app replaces): the Home row,
  cards, function strip and zone changes, the flat and grouped grids (games and headers), the tab
  strip to the games and back, the main menu, context menu, submenu, power, dialog, Settings,
  Properties (rows and the page strip), the pickers, the filter panel, Categories and its
  organizer pages, the text entry (keys and suggestions), the keyboard, the panel page, the game
  page, Details and the theme picker. `Lco.sound("scroll")` on page steps: LB/RB, LT/RT, tab and
  page changes, the filter panel's panes. Nothing at an end. A hover that moves the focus is a move
  too (review fix r2; the first version had no sound in the grouped views, the menus, the forms,
  the pickers and the keyboards).
- **Background**: a gradient `#0b57ad` to `#0e6cc4` and two wave bands of white at 8 percent. The
  keys the screens handle themselves (not the widget library's lists) move the waves one step; the
  move is eased out over 20 s (`wave-s`) and then they rest. No timer runs while nothing happens.
  With reduced motion (`Motion.scale` 0 or `Motion.reduced`) the waves stay still (review fix r5:
  they jumped on every key).
- **Focus colour**: the widget library's style (`Look.st`) has a white `accent`, so the focused row
  of a menu, form or picker, the focused key and the tab underline are white (spec "focus ring
  white"; review fix r8). The look's own blue-bright `accent` param stays for the running dot and
  "Running".
- **Zones**: `Nav.zone` is written for every zone of phase 4 spec 6.0 that the screens have
  (`shelf`, `top`, `grid`, `group-header`, `empty`, `list`, `form`, `page`, ...) plus `strip`.
- **Accessible labels** as in phase 4 spec 7.3 ("Tile: ", "Tab: ", "Menu: ", "Row: ", "Button: ",
  "Function: ", "Card: ", "Toast: ").
- **Layers** stay instantiated (`visible:`, never `if`). Text never goes under the text floor
  (`Lco.min-text()`); every text size is `max(floor, size x k)`.
- `NOTICE.md`, `fonts/OFL.txt` and the three Open Sans files (copied from `themes/base/fonts/`).

Tests: `crates/lco-themes/tests/look_flow.rs` (six tests). Goldens: `tests/golden/states-look-flow.toml`
and six baselines in `tests/golden/states/flow/`.

## Reuse, with sources

- `themes/_probe-flow` (phase 4): the manifest's nav, the Library, Hidden, categories, Properties,
  context menu, add-to-category, picker, text entry, filter and toast screens were copied and then
  changed (square tiles, page sounds, the look's panels).
- `themes/base`: the dialog's logic (default button, cancel on B, scrolling body, progress bar), the
  extension list's state words, the theme picker's keys, `components/focus.slint` and
  `components/runners.slint` (loaded through the theme chain, not copied).
- `themes/lco` widget library: `VGrid`, `GroupedRows`, `TabStrip`, `ContextMenu`, `ActionList`,
  `FormList`, `FieldList`, `PanelView`, `OskGrid`, `HintBar`, `RunnerMark`, `BadgeSlot`, `Chip`.
- `research/themes/console-spec-ps4.md` (LAYOUT, COLOURS, FONT, MOTION, NAVIGATION, SCREEN MAP):
  nearly every number (tile 256, gap 16, focus 300, shift 44, border 4, row centre 380, strip
  40..120, icons 48 gap 40, cards 440 x 180 gap 16 at 10 percent, panel `#0c0c10` at 85 percent,
  context menu 560 wide with rows 76, Details panel 760, main menu 560, power 480, dialog 840 with
  280 x 64 buttons, search field 640 x 72, motion 180 / 150 / 220 / 240 ms).
- d4v1 Ps4-UI (MIT), `main.css` lines 10-19, read in `~/Dev/sandbox/lco-themes/ps4/ref/d4v1`:
  the blue `#0e6cc4` and the white focus outline (3 px there; the spec's 4 px is used). Numbers only.
- es-theme-PlayStation-X (CC BY-NC-SA 4.0), `_theme_views/ps4-style.xml`, shallow sparse clone in
  `~/Dev/third-party/ref/PlayStation-X` (line added to `repos.txt`): focused frame x 0.162
  of the width (about one slot in from x = 96), row band 0.085 to 0.475 of the height (row centre
  380 at 1080), title font 0.054. Numbers only, written in our own words.
- Open Sans (OFL-1.1), the base theme's files.

**Searched and not used:** the ref folder's PS4Like and prosperoOS (no licence: looked at for
behaviour only, nothing taken) and PS5ish (MIT, but a PS5 layout), and the spec's section 2 list. No licensed PS4 home screen with code
exists (spec section 2 records the same); the row, strip and wave are written new.

## Tests, and how each failed first

`nice -n 15 cargo test -j 3 -p lco-themes --test look_flow`: 6 passed (2.5 s).

- `look_flow_row` (spec 5): Home opens in zone `shelf`; the tile geometry read from the accessible
  labels at 720p (first tile at x = 96 and 300 px, the next one moved by 44 px; after Right the
  focus at slot 1, the tile before it at slot 0, the right neighbour moved 44 px, no overlap; after
  a second Right still slot 1); Left on the first tile and Right / End / RB at the end log nothing;
  one `move` sound per move; End logs one `scroll`; Down gives zone `strip` and opens nothing, Down
  again `Nav.go(details, <key>)`; Right in the strip moves a card, B returns to the row; Up gives
  `top`; A logs `Actions.invoke(game.play, <key>)` and no `Nav.go`; A on the wide tile
  `Nav.go(library, )`; B jumps to the first tile, then `Nav.back()`; in the Running case A logs
  `Session.focus-running(<key>)`.
- `look_flow_keys` (spec 5): in the Library RB and LB log `Library.select-tab-id(<next / previous
  tab>)` and the scroll sound, LB on the first tab wraps to the last; Menu on the grid opens
  `context-menu` for the focused game; on Home RB logs `Nav.remember(home, 6)` and the seventh game,
  no tab and no route; LB on the first tile does nothing; Menu on a Home tile and in the info strip
  opens the game's menu, on the wide tile nothing; Y begins a search, Guide opens the main menu.
- `look_flow_wave_rests` (extra, not a spec id): with no input the waves do not move; after a key
  they move at 1 s and again at 5 s; 21 s after the key two reads 5 s apart are equal; with reduced
  motion three keys leave them where they were (review r5).
- `look_flow_pointer` (extra, review r1): with the focus at slot 1, hover on the right neighbour
  logs one `Library.select-key` and one `move`, the tile stays under the pointer, four 1 px moves
  log nothing, a click there starts that game; the same left of the pinned slot (focus on the
  fourth game, hover the tile at slot 0); after hover and a Left key, a click on the tile the focus
  left only focuses it and a second click starts it; on Search hover on the third result, small
  moves and a click open that result's page, and the click-after-a-key case only focuses.
- `look_flow_sounds` (extra, review r2): one `move` per real move and none at an end in the
  grouped Library (Left at the start nothing; Right, Left, Down, Up to the header, Up to the
  previous section, LT to the first header one each; LT there nothing; RT one), the grouped
  collection (RT to a header one, RT on the last header nothing), the context menu (Up on the
  first row nothing, Down twice one each), and for one Down each in the submenu, Settings,
  Properties, the picker, add-to-category, the filter panel, Categories, an organizer page and the
  keyboard; opening each of them, and opening it again after the move, logs no `move` (read with
  the log kept: `MockRig::page` clears it); Properties: Up to the page strip one move, RB there one
  `scroll` and no move, Down back one move; the filter panel: RB to the next pane `scroll`, no
  move; the panel page with two link rows: Down one, Down at the end nothing; the text entry's
  suggestions: Right one, Right at the last nothing, Down back to the keys one; Home: Up, Down,
  Down, Up one each; the theme picker: RT `scroll`, no move.
- `look_flow_params` (extra, review r3): setting `panel-w` to 700 moves the context menu's left
  edge and widens the main menu by 140 design px; `search-w`/`search-h` resize the search field
  (640 x 72 by default); `button-w`/`button-h` resize the dialog's buttons (64 high by default);
  `list-row` sets the look's list row (76 by default); `tile-focus` sets the splash cover (300 by
  default); and no screen or component writes 560, 840, 760, 480, 384, 640, 280 or 240 as a size.

Each check was shown to fail with its code reverted (script
`~/Dev/sandbox/lco-phases/p6a-flow/mutate.py`, log `mutate.log`; every file restored):

| Code reverted | Test | Failed at |
|---|---|---|
| Down no longer goes to the strip | look_flow_row | "Down from the row reaches the info strip" |
| Down in the strip no longer opens Details | look_flow_row | "Down again opens Details: []" |
| A opens the game page instead of starting it | look_flow_row | "A starts the focused game: [Nav.go(game, ...)]" |
| the focus not pinned (row does not slide) | look_flow_row | "still slot 1" (x 426.7 instead of 245.3) |
| neighbours not shifted | look_flow_row | "second tile" (x 245.3 instead of 274.7) |
| the move sound played without a move | look_flow_row | "Left on the first tile does nothing: [Lco.sound(move)]" |
| `Library.select-tab-id` removed from LB/RB | look_flow_keys | "RB is the next tab: [Lco.sound(scroll)]" |
| Menu on a Home tile removed | look_flow_keys | "Menu on a Home tile: []" |
| Menu in the Library grid removed | look_flow_keys | "Menu in the Library: []" |
| Home RB steps one tile | look_flow_keys | "RB steps 6 tiles" |
| the wave's animation removed (jumps) | look_flow_wave_rests | "a key starts the drift and it keeps moving" |
| a timer that never stops | look_flow_wave_rests | "no key: the waves do not move" |

The review fixes, the same way (script `~/Dev/sandbox/lco-phases/p6a-flow-fix/mutate.py`,
log `mutate.log` there; it also re-ran the twelve rows above against the new code, all failed as
they should; every file restored):

| Code reverted | Test | Failed at |
|---|---|---|
| reduced motion steps the waves again | look_flow_wave_rests | "with reduced motion a key does not move the waves" |
| hover on Home re-pins the row (it slides) | look_flow_pointer | "the hovered tile stays under the pointer" |
| a click on a tile without the focus starts it | look_flow_pointer | "and starts nothing: [... Actions.invoke(game.play, ...02)]" |
| hover on Search re-pins the row | look_flow_pointer | "the hovered result stays under the pointer" |
| a click on a result without the focus opens it | look_flow_pointer | "a click on a result without the focus only focuses it" |
| grouped Library: no sound on a game / on a header | look_flow_sounds | "grouped Library, Right: [Library.select-in(...)]" / "Up to its header: []" |
| collection: no sound on a header | look_flow_sounds | "collection, RT from a game to the next header: []" |
| context menu, submenu, Settings, Properties, picker, add-to-category, filter, Categories, keyboard, panel: no sound | look_flow_sounds | "Down in <that list>: []" (one row each) |
| the context menu, the picker, the keyboard: no reset of the remembered row on opening | look_flow_sounds | "opening <it> again: [Lco.sound(move)]" |
| Settings: the form id left out of the guard | look_flow_sounds | "opening Properties: [Lco.sound(move)]" |
| Properties: no sound to the page strip / no scroll on a page step | look_flow_sounds | "Up to the page strip: []" / "RB on the page strip: [Forms.set-page-id(runner)]" |
| filter: no scroll on a pane step | look_flow_sounds | "RB to the next pane: []" |
| text entry: no sound on a suggestion / back to the keys | look_flow_sounds | "Right on the suggestions: []" / "Down from the suggestions to the keys: []" |
| Home: no sound on a zone change | look_flow_sounds | "Home, Up to the function strip: []" |
| theme picker: RT is a move | look_flow_sounds | "RT in the theme picker: [Lco.sound(move)]" |
| context menu, main menu, search field, dialog button, list row, splash cover back to numbers | look_flow_params | the size did not follow the param (one row each) |
| the Details panel written as 760 again | look_flow_params | "console-spec sizes still written as numbers: [details.slint:36: 760]" |
| the widget focus colour blue again (`accent: self.accent`) | golden | `flow-library`, `flow-context-menu`, `flow-settings`, `flow-main-menu` FAIL (1082 to 5261 px) |

Goldens: `flow-home`, `flow-library` (tabs), `flow-game`, `flow-context-menu`, `flow-settings`,
`flow-main-menu`, each `themes = ["flow"]`, drawn with the harness (`states.py run ... --theme flow
--update --updated <scratch>`, inside `run-hidden.sh`, 1280x720) and looked at one by one; a second
run without `--update` printed `PASS` for all six. Flow's rectangles: `hint-bar` [0, 673, 1280, 720]
(the bar starts at y 673), `tab-strip` [0, 6, 1280, 52]. Checked by hand that the `hint-label`
control changes pixels inside both rectangles (Home: hint bar x 104..331; Library: hint bar and the
"All" tab) and nothing outside the bar on Home.

**Re-blessed after the review** (each changed picture looked at, old and new side by side, and the
difference mask): `flow-library` (the "All" tab underline and the favourite badge white instead of
blue; the waves), `flow-game` (only the wave behind the translucent hint bar), `flow-context-menu`
(the focused Play row white; the tab underline and badge under the dim; the waves),
`flow-settings` (the focused Fullscreen row and the Reset arrow white; the waves),
`flow-main-menu` (the focused Home row white; the waves). The waves moved because the harness draws
with reduced motion, where they now stay at their start instead of stepping once per key (r5);
that is also why the `hint-bar` rectangle changed in all five (the bar is translucent over the
waves) and `tab-strip` in `flow-library` (the underline). `flow-home` did not change. A second run
printed `PASS` for all six. The harness's list (for the merge's `tests/golden/UPDATED.txt`; written
to `~/Dev/sandbox/lco-phases/p6a-flow-fix/UPDATED.txt`):

```
flow-library flow 38438 changed: hint-bar,tab-strip
flow-game flow 8144 changed: hint-bar
flow-context-menu flow 40394 changed: hint-bar
flow-settings flow 45546 changed: hint-bar
flow-main-menu flow 42670 changed: hint-bar
```

What changed inside the regions: `hint-bar`, the wave behind the translucent bar (the hints and
"Main menu" / "Close" are the same); `tab-strip`, the active tab's underline is white.

**The rest of the 8.1 suite** (2026-11-25, after the review fixes): `check --strict` exit 3 with the
same single warning as before (`nav-root-unreachable 'categories'`, see Open items) and the `info`
for `audio.ui_synth`; `conformance --bundled` ok; `screens --require 1.2` exit 0, but it does not
look at Flow (r6, see Open items), so it was also run with `themes/flow` named: "flow: screens ok
for 1.2" (all 14 request-1 screens own files, params pages drawn by flow); `audit-assets.py` 0
problems; `cargo test --test probe`: 4 passed, 1 failed, the same result the reviewer had before the fixes:
`probe_themes_render` has 104 of 116 pairs passing, text floor `[]`, and 12 `FAIL` lines, every
one `pending ui-confirm` (the confirmation-window states that wait for phase 4's UI merge:
`confirm-delete-category` and `confirm-command` on base and the four probes,
`properties-overwritten-prompt` on base, `confirm-over-hostile` on `_test-hostile`); Flow is not
in that list. With the pending states skipped (`GOLDEN_ALLOW_PENDING=1`, what `make check-partial`
does) `probe_themes_render` passes (`test probe_themes_render ... ok`, 448 s). Logs:
`~/Dev/sandbox/lco-phases/p6a-flow-fix/` (`suite.log`, `probe.log`, `probe-pending.log`).

## Defaults chosen

- **D-3**: the row math is the look's own (`components/row.slint`).
- **D-5**: A on Home starts the game, no detail page; Details is Down twice; A on a running game
  brings it forward. A in the Library grid and in Search still opens the game page (6.0).
- The row starts with the first tile at x = 96 (no empty slot before it); the focus is pinned at
  slot 1 from the second tile on. An empty slot left of the first game looked broken.
- LB/RB on Home step 6 tiles (phase 4 spec 6.0 `shelf`, and the probe contract checks it); the PS4
  notes say 5.
- B in the row jumps to the first tile (the PS4 notes); on the first tile it is Back.
- Three info cards (Start, Activity, Details), not four: four 440 px cards do not fit the safe area.
  Activity is left out when neither playtime nor last played is known.
- Palettes: blue (default) and black have two gradient ends in the notes; purple, green, red and grey
  have one colour, so both ends are that colour.
- Open Sans copied into the theme (`fonts/`), so the look does not depend on base's files.
- The later screens (discovery, stats, achievements, reader, theme builder, credits) are placeholders
  in the look's style that name their phase, as base does.
- **Thin files where spec 3.2 says "own layout"** (review r4): Properties, picker, filter, text
  entry, add-to-category, categories and hidden are the Flow probe's files in the look's colours
  (square tiles, 6 columns, the look's panel and focus colours, sounds), not the console notes' own
  layout (a right-edge panel with 76 px rows and a white left bar). They work with every key of the
  phase 4 contract; their geometry follows the text size. Question below.
- **The pointer on the pinned row** (review r1): hover moves the focus (D43) but not the row; only a
  key pins the focus at slot 1 again. A click on the focused tile is A; on a tile without the focus
  it only focuses it (no launch). Question below.
- **Hover moves are moves**: a hover that changes the focus plays `move`, as a key does (spec 3.1
  "when its focused index really changed").
- **Zone changes are moves**: Up, Down and B between Home's strip, row and cards, the Library's tab
  strip and its games, Properties' page strip and rows, and the text entry's keys and suggestions
  play `move`.
- **Widget focus is white** (review r8): `Look.st.accent` is white, so the widget library's lists
  draw a 2 px white outline on the focused row. The console notes' "white 14 percent fill plus
  4 px white left bar" is drawn only by the look's own list rows (`ListLine`: theme picker,
  extensions). Question below.
- **Small spacings stay numbers** (review r3): the console-spec sizes are params now; paddings and
  gaps that the notes do not name (8, 12, 16, 24, 32 px and the like) stay in the screens.

## Open items

- **`check --strict` exits 3** on two expected causes, nothing else: `nav-root-unreachable
  'categories'` (base exits 3 on the same warning on this branch; phase 4's UI makes the route
  reachable) and `unknown key 'audio.ui_synth'` (the host adds the key to the schema). A scratch copy
  without both gives exit 0 (`~/Dev/sandbox/lco-phases/p6a-flow/strict-copy`).
- **strict.txt** is the host's file. With this part's file in the list, `states.py strict` adds:

  ```
  1280x720:states/flow/flow-context-menu 0 673 1280 720  # hint-bar
  1280x720:states/flow/flow-game 0 673 1280 720  # hint-bar
  1280x720:states/flow/flow-home 0 673 1280 720  # hint-bar
  1280x720:states/flow/flow-library 0 673 1280 720  # hint-bar
  1280x720:states/flow/flow-library 0 6 1280 52  # tab-strip
  1280x720:states/flow/flow-main-menu 0 673 1280 720  # hint-bar
  1280x720:states/flow/flow-settings 0 673 1280 720  # hint-bar
  ```
- The hint bar on Home says "Select" for A, though A starts the game in Flow. The hints are the
  app's; theme-bound hints are Later.
- **The grouped Library's focus ring is clipped (review r8, host fix).** `GroupedRows`
  (`themes/lco/widgets-organize.slint`, owned by the host) draws its tiles with the `Tile` default
  `lift: true` (scaled to 1.045 around the centre) inside a row rectangle exactly `tile-h` high with
  `clip: true`, so the scaled tile and its inset ring are cut at the top, the bottom and, on the
  first tile, the left: only the right edge of the ring shows (`flow-library.png`, "Mock Game 00").
  Flow cannot reach the tiles or their position from outside the widget. Text for the host merge:
  "GroupedRows: set `lift: false` on its `Tile`, or give the row's clip rectangle a margin of 3
  percent of `tile-w` on each side (y and x), so the lifted tile and its ring are not cut; re-bless
  the grouped goldens of base, the probes and the looks." The Flow probe shows the same; base also
  uses `GroupedRows` (not looked at).
- **`lco-theme screens --require 1.2` does not check Flow (review r6, host fix).** With no folder
  named, `screens_require` (`crates/lco-themes/src/bin/lco-theme.rs`, the host's) scans only `base`
  and `_probe-*`, so the 8.1 suite step and `make theme-check` pass whatever state a look is in.
  Run with the folder named it says "flow: screens ok for 1.2". Text for the host merge: "make the
  default scan of `screens --require` take every folder of the built-in themes folder that has a
  `theme.toml` and is not a test theme (name starting with `_`, except `_probe-*`), or have
  `make theme-check` name the four look folders; a test must fail when a look lacks a request-1
  screen."
- The numbers are inferred, not compared with frames of a real PS4 (T-31). Not checked at 2560x1440
  or in the real app; only the mock and the harness were run.
- The waves are not bound to `Motion.idle` (API 1.3, not used in 6a); they are finite anyway.
- `look_flow_wave_rests`, `look_flow_pointer`, `look_flow_sounds` and `look_flow_params` are extra
  test names (not spec ids); no lint requires them, and the gate's `ids` step does not know them.

## For docs/final-round.md (text for the merge)

Questions:

| Phase | Question | Default chosen | Cost to change |
|---|---|---|---|
| 6a | Flow: on Home LB/RB jump 6 tiles (the app's key table) while the PS4 notes say 5. Keep 6? | 6 | Low |
| 6a | Flow: B in the Home row goes back to the first tile; on the first tile it does nothing visible (Home is the root). OK? | Yes | Low |
| 6a | Flow: the hint bar on Home says "Select" for A, but A starts the game. Change the app's hint for Flow when themes can set hints (Later)? | Keep the app's hint until then | Low |
| 6a | Flow: the Home row starts with the first game at the left edge (slot 0) and the focus moves to the second slot and stays there from the second game on; the PS4 notes pin the focus at the second slot always, which leaves an empty slot before the first game. Keep the start at slot 0? | Slot 0 at the start | Low (one function) |
| 6a | Flow: three info cards under the row (Start, Activity, Details), not the console's four: four 440 px cards do not fit the safe area. Keep three, or make the cards smaller to fit four? | Three | Low |
| 6a | Flow: A starts the game on Home (no detail page, D-5), but in the Library grid and in Search A opens the game page, because the app's key table (phase 4 spec 6.0 `grid`) says so for every theme. Should A launch there too in Flow? | Game page in the Library and Search | Medium (the key table and its contract test) |
| 6a | Flow: the focused row of menus, Settings and pickers is a 2 px white outline (the widget library's style); the PS4 notes draw a white 14 percent fill with a 4 px white left bar, which Flow's own list rows use. Make all lists use the fill and bar? | White outline | Medium (a style option in the widget library, or own rows in Flow) |
| 6a | Flow: Properties, picker, filter, text entry, add-to-category, categories and hidden are drawn with the shared widgets in Flow's colours, not in the PS4 notes' own layout (right-edge panel, 76 px rows, white left bar). Give them Flow's own layout? | Shared widgets in Flow's colours | Medium (seven screens) |
| 6a | Flow: with the mouse, hovering a tile focuses it where it is (the row does not slide under the pointer); a click on the focused tile starts it, a click on a tile without the focus only focuses it. OK? | Yes | Low |

Live test (part of T-31, about 15 minutes, nothing changed on the PC, undo: switch the theme back):
switch to Flow at 2560x1440 on DP-2. Walk the Home row: the focused tile stays in the second slot,
larger with a white border, its neighbours move aside. Down twice opens Details; A starts a game;
LB/RB in the Library change tabs; Menu opens the right panel. Stop touching the pad: the waves stop
within about 20 s. Each move gives one tick, the row's ends none; walk the context menu, Settings
and the grouped Library: one tick per row. With the mouse: hover a tile on Home, it grows where it
is and the row does not move; small moves change nothing; a click starts that game. Turn motion
off in the theme picker: the waves stay still on every key. Compare with PS4 home frames you have
and note what differs; the sizes to tune are the look's params (Settings > Themes > Flow, X).

## Review

One review with one refuter (2026-11-25); every finding was confirmed. Fixes on this branch, each
with a test shown to fail first (the tables under "Tests").

| Id | Severity | Finding | What was done | Commit | Test |
|---|---|---|---|---|---|
| p6a-flow-r1 | medium | Hover on the pinned Home and Search rows slid the row, so the focus ran along under a still pointer and a click started the next game | Fixed: hover moves the focus without sliding the row (`TileRow.first`, `pin-to` only on keys); a click on a tile without the focus only focuses it | 8a5ef72 | `look_flow_pointer` |
| p6a-flow-r2 | medium | No move sound in the grouped Library, context menu, submenu, Settings, Properties, pickers, filter, Categories, text entry, keyboard; theme picker LT/RT played move | Fixed: one move per real focus change everywhere, none for a row the screen sets itself (a layer opening, the focus coming back, a form the app replaces); LT/RT in the theme picker and page and pane steps play scroll; Home and Properties zone changes play move. The claim "Home/End in the collection sound on the same section" did not reproduce (`GroupedRows` reports no `selected` for a header); the test checks RT on the last header plays nothing | 8a5ef72, 2e78bf2 | `look_flow_sounds` |
| p6a-flow-r3 | low | Console-spec sizes written as numbers in the screens | Fixed: 19 new `[[param]]`s with their source (panel width and second-page shift, list row, power, Details, dialog width, padding, title and buttons, cover, game page column and button, search field, glow, running dot, runner badge and glyph); the splash reads `tile-focus`; small spacings stay numbers (default) | 77a707d | `look_flow_params` |
| p6a-flow-r4 | low | Seven "own layout" screens of spec 3.2 are the probe's thin files, with no default recorded | Recorded under "Defaults chosen", final-round question added; not redrawn (seven screens, medium cost) | record commit | none (a design choice) |
| p6a-flow-r5 | low | With reduced motion the waves jumped on every key | Fixed: the waves stay still with `Motion.scale` 0 or `Motion.reduced`; the record now says which keys move the waves | d543d98 | `look_flow_wave_rests` (reduced-motion case); the goldens |
| p6a-flow-r6 | low | `screens --require 1.2` never scans Flow | Host code: noted under "Open items" with the text for the host merge; the step was run with `themes/flow` named (ok) | record commit | none here (host) |
| p6a-flow-r7 | low | Record gaps: no probe-suite result, defaults without questions, the "menus" sound claim | Fixed in this record: the 8.1 suite result, five new questions, the sound list rewritten | record commit | none (a record) |
| p6a-flow-r8 | low | The grouped Library's ring is clipped; list focus is blue, not white | Blue: fixed (`Look.st.accent` white), five goldens re-blessed after looking. Clipped ring: the widget library's `GroupedRows` (host), noted under "Open items" with the fix text for the host merge; the style question is in the final-round table | dabfd24 | the goldens `flow-library`, `flow-context-menu`, `flow-settings`, `flow-main-menu` (fail with the blue style back) |

Not verified: the real app (only the mock and the hidden harness ran), a real mouse and pad, real
audio (the sounds are the mock log's `Lco.sound` lines), 2560x1440.

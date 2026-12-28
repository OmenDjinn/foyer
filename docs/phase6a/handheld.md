> Historical: describes the old Hub host and themes deleted 2026-12-19; copy in ~/Documents/Foyer-shelved-themes-reference

# Phase 6a, part handheld: the Handheld look

Branch `phase6a-handheld` (from `a4cb2b7`, phase6a has not moved since). Spec: `docs/phase6a-spec.md`
3.1, 3.2, 5 and 8.1. Light checks (the user's choice "Light (~17 days)").

## What was built

`themes/handheld/` (theme id `handheld`, name "Handheld"), extends `base`, API 1.2, nothing bound
to API 1.3.

- **Manifest** (`theme.toml`): the 33 screen ids of `vocab::screen_ids()`, `params = ["organizer",
  "rules"]`, `[nav]` and `[[nav.roots]]` as the Handheld probe (home, library, categories, hidden,
  settings), a `[confirm]` table, variants `light` (default) and `dark`, `[audio] ui_synth = "pop"`
  (no sound file), `[media.slots.tile]` and `[media.slots.game-page]` as data, `[[credits]]` for
  Open Sans. 116 `[[param]]`s (105 at first; the review added 11, r4), each with its source in the comment above it (console-spec-switch
  numbers, switchOS / ES-DE / the Nintendo-Switch-ish Playnite theme for timings, or a written reason
  where this look departs from them). Sections: Row, Applets, Top bar, Bottom bar, Library, Text,
  Motion, Game page, Cards, Search and keyboard, Colours.
- **Components**: `look.slint` (the `Look` global: every param, derived sizes at window height / 1080,
  text sizes clamped to `Lco.min-text()`, the widget style `Look.st` and `Styles.at(font)`),
  `row.slint` (window-scroll math, wrap step, the finite ring pulse, the double ring, the square
  tile), `chrome.slint` (bottom bar, discs, top bar, page heading, scrim, modal card, placeholder
  page), `icons.slint` (own line icons as paths).
- **Own layouts**: home, library, collection, hidden, game, details, search, main-menu,
  context-menu, submenu, add-to-category, categories, properties, filter, picker, text-entry, toast,
  power, dialog, splash, pause.
- **Thin files** (the widget library in the look's style): settings, extensions, theme-picker,
  panel, osk; discovery, stats, achievements, reader, theme-builder, credits and attract are the
  look's placeholder page with their phase (attract: phase 14, as in base; see Defaults chosen).
- **Home**: top bar (user disc, search disc, clock, battery, offline), the focused game's title with
  the marker, one row of square tiles (the recent games, then "All software", which opens the
  Library), the applets of `Nav.roots`, the bottom bar (hints, "Main menu" / "Close").
  - Row: tile 384 px at 1080 lines, pitch 405, ring outside the art (7 px plus 5 px). Window
    scroll: the offset changes only when the focused tile would leave [row-begin, row-end] (both
    params), just far enough. Only the home row wraps (Left on the first is the last). LB/RB step 6
    without wrap, LT/RT go to the ends.
  - Keys: A opens (game page, or the Library from "All software"), Y `Search.begin("")`, Menu the
    game's context menu, Down the applets (zone `roots`), Up the top bar (zone `top`), B on the
    applets or the top bar back to the row, Guide the main menu, a typed letter starts a search.
  - Ring pulse: 3 cycles after each move (400 ms up, 500 ms down, 200 ms rest), then still; none
    with reduced motion.
  - Sounds: `Lco.sound("move")` only when the focused index really changed, `"scroll"` on a page
    step or an end jump, nothing at an end without wrap. The applets and the top bar discs sound on
    a real move too; so do the Library grid, the game page buttons, the dialog buttons, the main
    menu, the power and pause lists, the Properties pages and the text entry suggestions. The same
    rule holds on every page (review r6): on the Library, Collection, Hidden and Search grids LT/RT
    play "scroll" (`JumpScope` in `components/chrome.slint` sees the key on its way to the grid),
    and on the Library's tab strip Left/Right play "move", LB/RB and LT/RT "scroll".
  - Grids at other window sizes (review r1): the sizes follow the window's height, so a window
    narrower than 16:9 takes fewer columns of the same tile (`Look.fit-columns`): 6 at 16:9, 5 at
    1280 x 800, 4 at 1280 x 1024; the margins stay `grid-left` on both sides.
- **Layers** stay instantiated in `theme.slint` and switch `visible`; pages end at the divider
  (y 970 at 1080 lines), the bottom bar is the window's last band, pause and toast are full height.
- **Zones** written: `shelf`, `top`, `roots` (Home); `grid`, `group-header`, `top`, `empty`
  (Library, Hidden, collection); `primary`, `details`, `properties`, `more` (game page); `page`;
  `form`; `list`; `buttons` (dialog); `picker`, `picker-multi`; `osk-keys`, `osk-suggestions`;
  `manage-list`, `rule-tree`; `props-rows`, `props-pages`; the filter zones.
- **Labels** (phase 4 spec 7.3): "Tile: <name>" (and "Tile: All software"), "Tab: <name>",
  "Runner: <id>", "Menu: <label>" (menus and main menu discs), "Row: <key>", "Toast: <label>",
  "Root: <label>" (applets), "Button: <label>" (game page), "Settings" and "Search" (top bar discs).

## Reuse (with citations)

- The Handheld probe (`themes/_probe-handheld/`, same project): the starting files and the
  behaviour of library, hidden, categories, properties, context menu, add-to-category, picker,
  filter, text entry and toast; restyled here.
- The widget library (`themes/lco/`): VGrid, GroupedRows, TabStrip, RunnerMark, BadgeSlot,
  ContextMenu, ActionList, PickerList, FilterPanes, OskGrid, TextEntryBox, ToastStack, FormList,
  PropsList, CollectionList, ManageList, RuleList, FieldList, PanelView, HintBar, NavMath.
- Base (`themes/base/`, by the per-file fallback, not copied): `components/parts.slint` (registers
  Open Sans), `components/runners.slint` (runner glyph names), `components/focus.slint`.
- switchOS (no licence; numbers and behaviour only, own code): `layer_platform/PlatformBar.qml:7-30`
  (window scroll, wrap; `preferredHighlightEnd vpx(1077)` at 720 lines gives row-end 1615),
  `:118-131` (title fade 75 ms), `global/HighlightBorder.qml:13-28` (pulse 400/500/200 ms).
- ES-DE `CarouselComponent.h:1914-1993` (MIT, a curve): 400 ms with Slint's `ease-out-quad`.
- The Nintendo-Switch-ish Playnite theme `ListGameItemStyle.xaml:34-40` (MIT, numbers): the tile
  media slot (2 s delay, 1 s fade, 13 s). Its ring colour cycle (`:18-19`, #137bc1 to #93FAF7 over
  0.55 s, auto-reverse, `RepeatBehavior="Forever"`), planned in spec section 2, is not used (review
  r7): the ring takes console-spec-switch's measured cyan #2AD2D2 pulsing to #0FB7D9 and switchOS's
  400/500/200 ms timing, and that cycle never ends (the phase 6 rule makes ambient motion finite).
- `research/themes/console-spec-switch.md`: every size, place and colour.

## Tests and how each failed first

`crates/lco-themes/tests/look_handheld.rs`, both with `MockRig` at 1280 x 720:

- `look_handheld_row`: a 12-tile home row (11 recent games and "All software"); each Right gives
  exactly one `Lco.sound(move)` and `Nav.remember(home, i+1)`; while the next tile fits in the
  window the row does not move, else its right edge lands on the window's end; the focused tile
  stays inside the window; Right on the last reaches the first and the row is back at its start;
  Left on the first reaches the last; LB on the first does nothing (no sound); RB steps 6 with one
  `scroll`; in the Library, Right to each column gives `Library.select(i)` and one sound, Right on
  the last column and Left on the first do nothing.
- `look_handheld_keys`: Y calls `Search.begin()`; Menu on the second tile opens
  `Nav.open-layer(context-menu, <its key>)`; A opens the game page; Down gives zone `roots` (the
  applets are labelled "Root: ..."), one sound on Right there, B gives `shelf` without leaving Home;
  Up gives `top`, B gives `shelf`; A on the second applet opens the Library; X in the Library calls
  `Library.cycle-sort()`.

After the review (all with `MockRig`; the first four change the window or the theme's params
inside the test):

- `look_handheld_narrow` (r1): at 1280 x 800 and 1280 x 1024 every tile of the Library (flat),
  Collection, Hidden and Search grids lies inside the window with the grid's 16 px pad; Right x10
  on the first row reaches the row's last column and that tile is inside too.
- `look_handheld_settings_guide` (r2): Guide and Tab on Settings open the main menu; B still goes
  back.
- `look_handheld_sounds` (r6): on the four grids RT and LT give one "scroll" and no "move", LT on
  the first game nothing, Right after it one "move"; on the Library's tab strip Right gives one
  "move", RB one "scroll".
- `look_handheld_running_text` (r5): `Look.on-ring` is the better of the dark ink and white on the
  ring (the light cyan, the dark mint, a dark blue, the applet blue) and at least 4.5:1 on the
  look's own rings.
- `look_handheld_params_used` (r4): every param of theme.toml is read by a file of the look (the
  bindings in theme.slint do not count), none of the console numbers that became params is still
  written as a number outside comments, `head-h` moves Settings' form, `mark-inset` moves the
  runner mark.
- Goldens `handheld-running` and `handheld-game-running` (r5): the pill and the chip with their
  text.

Each change below was made once, the test run, and the file restored with `git checkout` (first
part; log: `~/Dev/sandbox/lco-phases/p6a-handheld/mutations.log`) or from a copy (review
fixes; log: `~/Dev/sandbox/lco-phases/p6a-handheld-fix/mutations.log`); every one failed
(exit 101, the goldens exit 1):

| Change | Test | Failure |
|---|---|---|
| `wrap-step` clamps instead of wrapping | row | "Right on the last tile reaches the first, with one move sound: []" |
| `window-offset` always pins the focused tile at the window's start | row | "Right from tile 0: tile 1 was inside the window ... but the row moved by 270" |
| `go()` plays the sound twice | row | "Right from tile 0: one move sound" (2 vs 1) |
| `go()` without the "same tile" guard | row | "LB on the first tile does nothing: [..., Lco.sound(scroll)]" |
| the Library grid plays the move sound twice | row | "Library: Right to column 1, one move sound" |
| no Y (F3) handler on Home | keys | "Y on Home calls Search.begin: []" |
| no Down handler on the row | keys | zone "shelf" vs "roots" |
| B on the applets calls `Nav.back()` | keys | zone "roots" vs "shelf" |
| no Menu handler on the row | keys | "Menu on the second tile opens its context menu: []" |
| r1: Library's `cols` back to `round(grid-columns)` | narrow | "1280x800 library first row: the tile of Mock Game 05 spans 1137.037..1326.6666, the window is 0..1280" |
| r1: the same in Hidden / Collection | narrow | "1280x800 hidden (collection) first row: ... 1137.037..1326.6666" |
| r1: the same in Search | narrow | "1280x800 search first row: the tile of Mock Game 00 spans 5.733337..195.36296" |
| r2: no F1/Tab catcher on Settings | settings_guide | "Guide on Settings opens the main menu: []" |
| r2: the catcher takes F1 only | settings_guide | "Tab on Settings opens the main menu: []" |
| r6: Library / Collection / Hidden / Search grid plays "move" always | sounds | "library: RT jumps to the last game with one scroll sound: [Library.select(41), Lco.sound(move)]" (and the same for each page) |
| r6: tab strip Right plays "scroll" | sounds | "Right on the tab strip moves one tab with one move sound: [..., Lco.sound(scroll)]" |
| r6: `JumpScope` never clears its flag | sounds | "library: Right after LT is a move: [Library.select(1), Lco.sound(scroll)]" |
| r5: `on-ring` always white | running_text | "on ring (42, 210, 210) the text is (255, 255, 255) (white expected: false)" |
| r5: a wrong luminance weight | running_text | "on ring (30, 115, 216) the text is (11, 43, 39) (white expected: true)" |
| r5: the pill's text back to white | golden handheld-running | "700 px differ" |
| r5: the chip's ink back to white | golden handheld-game-running | "619 px differ" |
| r4: the caret width back to 3 | params_used | "params no file of the look reads: [caret-w]" |
| r4: the page open back to 0.97 | params_used | "params no file of the look reads: [page-scale]" |
| r4: one menu's scale back to 0.94 | params_used | "console numbers written as numbers, not params: [screens/context-menu.slint:29: 0.94]" |
| r4: the card shadow back to 32 / #00000047 | params_used | "console numbers written as numbers ...: [components/chrome.slint:142: #00000047, ...]" |
| r4: Settings' form at 150 | params_used | "head-h 220: the form starts at 100, not 146.66667" |
| r4: the runner mark inset back to 14 | params_used | "mark-inset 14 to 30 moves the runner mark 10.666667 left and down: ... to ..." (it did not move) |

Not demonstrated by a revert: "the Library grid wraps". The grid's no-wrap is the widget library's
(VGrid, not this look's code); the test checks it, but there is no look code to take out.

Other checks run on the look:

- The phase 4 probe contract (`probe_input_contract`, `probe_params_pages`) on the look, loaded from
  a scratch copy (`LCO_PROBE_THEMES=~/Dev/sandbox/lco-phases/p6a-handheld/probe-look`,
  the look copied as `_probe-handheld`): both pass. The first run failed ("the rows are labelled
  'Menu: <label>'": the Undo row was scrolled out of a menu with 36 px rows); fixed with the
  `menu-text-size` param (below).
- The text floor line scan (`no_text_size_in_any_shipped_theme_can_shrink_below_the_floor`, lco-ui)
  passes, and fails on `themes/handheld/screens/properties.slint` when one size is made
  `Look.small * 0.6` (tried once, restored).
- Conformance first failed on "long names" (Home's title box 1749 px wide, Search's focused tile
  name 2041 px); fixed (below), then `conformance ok`.
- The hint-bar rectangle [0, 650, 1280, 720] catches a label change: the hidden view drawn with and
  without the flag `hint-label` differs in 2814 px inside it and 0 px above it.

## Suite (first run on fe1b298; run again after the review fixes, on b065e30)

| Step | Result (b065e30) |
|---|---|
| `nice -n 15 cargo build -j 3 -p lco-themes --bin lco-theme` | exit 0 |
| `lco-theme check themes/handheld --builtin themes --lib themes/lco --strict` | exit 3: 0 errors, 1 warning (`nav-root-unreachable` categories), the info `unknown-key audio.ui_synth`; both are lines the task asks for (open item 1); a scratch copy without those two lines: exit 0, 0 warnings (as on fe1b298) |
| `lco-theme conformance themes/handheld --bundled ...` | exit 0, "conformance ok" |
| `lco-theme screens --require 1.2 --builtin themes --lib themes/lco --user /nonexistent` | exit 0 (lists base and the probes); with `themes/handheld` named: "handheld: screens ok for 1.2" |
| `python3 -I scripts/audit-assets.py` | exit 0, 0 problems |
| `cargo test -p lco-themes --test look_handheld` | 7 passed (2 at first, 5 added in review) |
| `cargo test -p lco-themes --test probe` | 4 passed, `probe_themes_render` failed only on the 12 pairs marked `pending = "ui-confirm"` (104 pass); with `GOLDEN_ALLOW_PENDING=1` (as `make check-partial`) `probe_themes_render` passes |
| `states.py run --theme handheld --twice` (the look's goldens, not in the suite) | 8 PASS |

Not run after the review: the lco-ui text floor scan (no text size changed).

## Goldens

`tests/golden/states-look-handheld.toml`: handheld-home (one Right), handheld-library,
handheld-game (Mock Game 02), handheld-context-menu (undo flag, focus on Play), handheld-settings,
handheld-main-menu; `rect.handheld` for `hint-bar` (the only default region that applies: no row
sets `tabs`, `dialog` or `confirm`). Baselines in `tests/golden/states/handheld/`, rendered with
`states.py run --update --updated <scratch>` (so `tests/golden/UPDATED.txt` was not written), then
compared with `--twice`: six PASS, deterministic.

I looked at all six pictures. The first render showed every page 37 px too low and the top bar in
the middle of Home (elements without `x`/`y` are centred by Slint): pages, headings and the top bar
are now pinned; the Options icon's dots were invisible (redrawn as rings); the main menu's title sat
over the row and the greyed disc showed the page through (title dropped, disc kept opaque). The
second render is the baseline. Seen and left: in the grouped Library (the mock groups by runner)
the focused tile's ring shows only its right edge (open items).

After the review: the six states were drawn again on the fixed look and compared (all PASS: the
fixes change nothing at 1280 x 720), the `handheld-library` note now says the picture is the grouped
view (r3), and two states were added and blessed after I looked at both pictures (r5):

- `handheld-running` (case `running`, Home): Mock Game 00 first with the cyan bar and the Running
  pill, "Running" in the dark ink, readable; the ring around the tile.
- `handheld-game-running` (case `running`, game page of Mock Game 00): the chips row ends with the
  cyan "Running" chip in the dark ink.

Both were drawn with `--update --updated <scratch>` (not `tests/golden/UPDATED.txt`), then all
eight compared with `--twice`: eight PASS.

## Defaults chosen

- D-3 as the spec says: the row math lives in `themes/handheld/components/row.slint`.
- Light is the default variant; the dark colours are console-spec-switch's inferred ones.
- The window's end is `row-end` cut at the window's right edge (at 16:9 that is `row-end` itself).
- Menu rows use 30 px text (81 px rows at 1080 lines), param `menu-text-size`: nine rows (the game
  menu with Undo) do not fit above the divider at the console's 36 px / 96 px.
- Keyboard keys are 72 px (param `key-h`) in the 440 px panel: our keyboard has 5 rows; the
  console's 88 px keys fit 4.
- A toast grows to its whole text up to the window's margins (the hide toast must name where the
  game went); the console's 640 px cap is not kept. Top centre, y 48, pill, 32 px white text.
- Search results show no name strip (`title-mode: "never"`): the focused tile's scrolling name was
  wider than half the window. Home's title is cut at half the window.
- The main menu has no title: it is the applet row itself, the focused entry named under it.
- Thin screens use the widget library with `Look.st`, not base's components: base restyles through
  `tk.*` params, and a look's param keys cannot contain a dot.
- Zones for layers the 6.0 list does not name: main menu, power and pause write `list`, the dialog
  `buttons` (zones the hint bar knows).
- Properties: the pages as a column on the left (spec "sections list 560 px"), the rows on the
  right; Up on the first row goes to the pages (the probe contract), Up/Down or LB/RB change page
  there, Right or A go back to the rows.
- Pause shows `Actions.pause` when there are entries, else "Coming in phase 11".
- The picker cards play no move sound (the list widget does not say when its row really changed).
- The splash shows the cover with a still ring (no spinner: ambient motion must end).
- Settings keeps the widget library's FormList (tabs above the rows), not the console's left
  column: settings is a thin screen in 3.1.
- (r1) A window narrower than 16:9 gets fewer columns of the param's tile size, not smaller tiles:
  the tiles stay the size Home and the console spec give at that height, and the margins stay
  `grid-left`; the right margin is wider than the left when the columns do not fill the width.
- (r2) Guide (F1) and Tab on Settings are caught by a `FocusScope` around the form
  (`capture-key-pressed`, Slint 1.19) and open the main menu, as base's Settings does; the widget
  library's FormList is not changed.
- (r4) Eleven console numbers became params: `menu-radius` 14, `dialog-radius` 16,
  `shadow-blur` 32, `shadow-y` 8, `shadow-alpha` 0.28, `card-scale` 0.94, `page-scale` 0.97,
  `head-h` 150, `caret-w` 3, `mark-inset` 14, and the look's own `list-ms` 150. Numbers that stay
  written in the screens are this look's drawing, not console-spec numbers: the 3 px focus rings
  of rows and buttons and their 6 px inset (the home row's ring is `ring-outer`/`ring-inner`), the
  16 px grid pad (room for the ring and the lift), small paddings and gaps (2 to 40 px), the 2 px
  dividers and the 260 px top of the placeholder card.
- (r5) The Running pill and chip draw `Look.on-ring`, the near-black teal #0B2B27 or white,
  whichever has more contrast on the ring colour (about 8:1 on the light cyan, 9:1 on the dark
  mint), not the console's white (about 1.9:1 and 1.6:1). The fill stays the ring cyan.
- (r6) One sound rule on every page, Home's: "move" for a one-step move (a tile, an applet, a tab on
  the strip with Left/Right), "scroll" for LB/RB and LT/RT.
- (r7) The ring's colours and pulse come from console-spec-switch (measured cyan) and switchOS
  (timing), not from the Nintendo-Switch-ish cycle the spec also named (see Reuse).
- (r8) Attract mode stays the look's placeholder page until phase 14 builds it, as in base.

## Open items

1. `lco-theme check themes/handheld ... --strict` exits 3 until the host merge, for two lines the
   task asks for: the nav root `categories` (warning `nav-root-unreachable`, `NAV_REACHABLE_ROUTES`
   in `crates/lco-themes/src/manifest.rs:48` lacks `categories`; phase4-ui adds it) and
   `[audio] ui_synth` (info `unknown-key` until the schema of 3.4). A scratch copy without those
   two lines passes `--strict` with 0 warnings (exit 0).
2. Grouped Library: GroupedRows (widget library) clips the focused tile's ring to its right edge.
3. TextEntryBox (widget library) blinks its caret for as long as text entry is open (endless
   ambient motion).
4. VGrid keeps the focused row where it scrolls to, not "second row" as the console does, and
   lifts the focused tile with a shadow (the console's art does not move).
5. Fixed in review (r2): FormList takes F1 itself, so the look catches F1 and Tab before it.
6. `lco-theme screens --require 1.2` without a path lists only base and `_probe-*`; the look was
   checked by naming it (`screens --require 1.2 themes/handheld ...`: "screens ok for 1.2").
7. Not verified: the look in the real app (only the mock, `lco-theme dev` snapshots and the hidden
   KWin); the dark variant was not rendered; other window sizes were checked only in the mock (the
   grids at 1280 x 800 and 1280 x 1024, `look_handheld_narrow`), not drawn as pictures; Home at
   those sizes was not checked; `ui_synth = "pop"` is not heard until the host merges the
   synthesiser; every console number stays "inferred" until T-31.
8. The flat Library grid (the app's default view: VGrid with the runner mark and the badge slot)
   has no golden: the mock groups the library by runner in every case and has no flag for a flat
   view (`MockRig::flat()` exists for tests only). Needs a mock flag from the host (see below).
9. Grouped Library and collections: a move onto a section header (Up, LT/RT) is silent, because
   GroupedRows (widget library) reports only moves between games. Widget library item, with 2.

## Text for files this part does not own

`tests/golden/strict.txt`, in the generated block (`tests/golden/states.py strict --write` with the
three state files gives exactly these lines, sorted with the others by state name):

```
1280x720:states/handheld/handheld-context-menu 0 650 1280 720  # hint-bar
1280x720:states/handheld/handheld-game 0 650 1280 720  # hint-bar
1280x720:states/handheld/handheld-game-running 0 650 1280 720  # hint-bar
1280x720:states/handheld/handheld-home 0 650 1280 720  # hint-bar
1280x720:states/handheld/handheld-library 0 650 1280 720  # hint-bar
1280x720:states/handheld/handheld-main-menu 0 650 1280 720  # hint-bar
1280x720:states/handheld/handheld-running 0 650 1280 720  # hint-bar
1280x720:states/handheld/handheld-settings 0 650 1280 720  # hint-bar
```

`crates/lco-themes/src/mock.rs` (host): a mock flag (for example `flat`) that shows the Library
ungrouped, so a `handheld-library-flat` golden can show the look's own grid with its runner mark
and badge slot (open item 8).

Widget library (`themes/lco/`): GroupedRows clips the focused tile's ring to its right edge (open
item 2) and reports no move onto a section header (open item 9).

`tests/golden/states.py`: `FILES` should list `states-look-handheld.toml` so `make golden` draws the
six rows without `--file`.

`docs/final-round.md` (questions for the user, defaults already taken):

- Handheld menus: keep 30 px menu text so the whole game menu fits, or the console's 36 px rows
  with the menu scrolling? (default 30 px, param `menu-text-size`)
- Handheld keyboard: 72 px keys in the console's 440 px panel, or 88 px keys in a taller panel?
  (default 72 px, param `key-h`)
- Handheld toasts: whole text up to the window's width, or the console's 640 px cap with the text
  cut? (default whole text)
- Handheld settings: the widget library's tabs-over-rows form, or a console-like left column of
  categories (an own layout)? (default the form)
- T-31 for Handheld: compare the row (tile 384, pitch 405, ring 7 + 5), colours (page #EBEBEB,
  ring #2AD2D2) and the dark variant with frames of your own console.
- Handheld grids in windows narrower than 16:9 (1280 x 800, 4:3): fewer columns of the same tile,
  or six smaller tiles that fill the width? (default fewer columns)
- Handheld Running pill and chip: dark text on the cyan (readable, about 8:1), or the console's white
  text (about 1.9:1)? (default dark text, `Look.on-ring`)
- Live check (not automatic): the Handheld look on a 1280 x 800 screen (Steam Deck size) in the
  real app: the Library, Hidden, a category and Search show 5 columns inside the window, and Home's
  row and applets fit.

## Review

Findings of the phase 6a review of this part and what was done (fix commits on `phase6a-handheld`,
"p6a handheld: ..."):

| Id | Sev | Finding | Done | Test |
|---|---|---|---|---|
| r1 | medium | the four grids ran off windows narrower than 16:9 (6 columns always) | fixed: `Look.fit-columns` gives fewer columns of the same tile between the `grid-left` margins (Library, Hidden, Collection, Search, keyboard open too) | `look_handheld_narrow` at 1280 x 800 and 1280 x 1024; failed with each page's old `cols` |
| r2 | low | Guide did nothing on Settings (FormList takes F1) | fixed: a `FocusScope` around the form catches F1 and Tab (`capture-key-pressed`) and opens the main menu | `look_handheld_settings_guide`; failed without the catcher and with F1 only |
| r3 | low | the `handheld-library` golden note described a flat grid; the picture is grouped | fixed: the note says grouped; the flat grid golden waits for a host mock flag (open item 8); the ring clipping is a widget library item (open item 2) | note only |
| r4 | low | console-spec numbers written in the screens, not params | fixed: 11 params (radii, shadow, open scales, top band, caret, list glide, mark inset); the numbers that stay are listed under Defaults chosen | `look_handheld_params_used`; failed on six reverted sites |
| r5 | low | white text on the ring cyan (about 1.9:1) in the Running pill and chip | fixed: `Look.on-ring` (dark ink or white by contrast) | `look_handheld_running_text`; goldens `handheld-running`, `handheld-game-running`; each failed with white |
| r6 | low | move/scroll sounds differ between pages | fixed: LT/RT on every grid play "scroll" (`JumpScope`), the tab strip's Left/Right "move" | `look_handheld_sounds`; failed on each page, on the strip, and with a flag that never clears |
| r7 | low | the planned Playnite ring colour cycle unused, not recorded | recorded under Reuse and Defaults chosen | doc |
| r8 | low | attract listed as an own layout but is the placeholder page | recorded: placeholder until phase 14 (Defaults chosen); moved to the placeholder list | doc |
| r9 | low | `Look.roots-lbrb` and `Look.root-index()` unused | removed | `lco-theme check` and the look tests compile the look |

Seen while fixing and left open: grouped rows play no sound for a move onto a section header (open
item 9).


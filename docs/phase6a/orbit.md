> Historical: describes the old Hub host and themes deleted 2026-12-19; copy in ~/Documents/Foyer-shelved-themes-reference

# Phase 6a part "orbit": the Orbit look (the PS5 look)

Spec `docs/phase6a-spec.md` 3.1, 3.2, 5 and 8.1. Branch `phase6a-orbit` (worktree `.worktrees/p6a-orbit`), cut
from `phase6a` at a4cb2b7; commits `p6a orbit: ...`. Label p6a-orbit, 2026-11-25. Everything ran hidden: the
look tests on Slint's testing backend through `lco_themes::mock::MockRig`, the pictures through
`tests/bench/run-hidden.sh`. No window on the desktop, no network, no user data.

**Result:** `themes/orbit/` draws all 33 screens with its own file each; `look_orbit_row`, `look_orbit_keys`,
`look_orbit_palettes` and `look_orbit_params` pass and each check was shown to fail with its code reverted; six golden states with
baselines in `tests/golden/states/orbit/`; the phase 4 probe contract passes on Orbit too (run by hand, see
Tests). One warning stays in `lco-theme check --strict` (exit 3): `nav-root-unreachable` for the root
`categories`, the same for base and `_probe-orbit` at this commit; phase 4's ui row (`phase4-ui`) adds
`categories` to `NAV_REACHABLE_ROUTES`, which clears it.

## Research first (what exists, what was reused)

| What | Found | Used |
|---|---|---|
| `themes/_probe-orbit` (phase 4) | the manifest roots, `[nav] lb_rb = "roots"`, the Library, Hidden and Categories screens with the 1.2 organizer and rules pages | copied (3.1 "Starts from"); its screens are the base of `library`, `hidden`, `categories` |
| The widget library `themes/lco` (`@lco/widgets.slint`) | Tile, HeroBackdrop, ScrimGradient, HintBar, TabStrip, VGrid, RunnerMark, BadgeSlot, GroupedRows, ContextMenu, FieldList, PanelView, FormList, ListRow, ToastStack, NavMath | yes, styled with the look's `WStyle` (`Look.st`); the loader's per-file fallback makes base's own components draw in base's style, so the thin screens use the library, not base's files |
| prosperoOS `GameBar.qml:73-126, 167-176` (no licence) | pinned slot, 100 ms slide, 200 ms OutCubic row entry, outline sizes 125/85/65 | numbers and behaviour only, our own code (`components/row.slint`); the collapse scale 0.76 = 65/85 |
| PS5ish `ListGameItemStyle.xaml:41-59` (MIT) | focus scale 1 to 1.5 around origin (0.5, 0.1) in 75 ms | the numbers (no XAML ported), notice in `NOTICE.md` |
| OpenGamepadUI `cardui_home.gd:199-221` (GPL-3) | the hero follows the focused card | design only: `HeroBackdrop` on `Library.selected`, one cross-fade per focus change |
| `research/themes/console-spec-ps5.md` (S1) | every other size, colour and timing, and the light variant (bg, text, ring) | the `[[param]]` sources; S1 names Inter, but D-6 picks Noto Sans from this PC |
| Slint 1.19 `transform-scale`, `transform-origin` | the grow without relayout | yes; window positions of children follow the transform (`ItemRc::map_to_window`), which the row test uses |
| Noto Sans | `/usr/share/fonts/noto` (Arch `noto-fonts` 1:2026.11.01-1, v2.015), OFL text from base | copied, no download |

**Searched and not used:** a licensed PS5 theme with code to port (prosperoOS has no licence; PS5ish is a Playnite
XAML theme, so only numbers transfer); Inter (S1's pick) and Source Sans 3 are not on this PC and D-6 forbids a
font download.

## What was built

* `themes/orbit/theme.toml`: id `orbit`, name "Orbit", `api = "1.2"`, `extends = "base"`, `[screens] implemented`
  = the 33 ids, `params = ["organizer", "rules"]`, `[nav] lb_rb = "roots"` and the probe's `[[nav.roots]]` (Home,
  Library, Categories, Hidden, Settings), `[confirm]`, `[audio] ui_synth = "soft"` (no sound file), `[media]`
  with `hero_blur` and the `hero` and `game-page` slots as data, three `[[font]]` Noto Sans, `[[credits]]`,
  two `[[palette]]` (Dark, the default, and Light) and 76 `[[param]]`, each with its source in a comment
  (review: `toast-h` removed, `accent-fill` added).
* `components/look.slint` (`Look`): every param read from `Params.items` by key with the manifest default as
  fallback, `px`/`tx` (design pixels at 1080p, text never under the floor), the `WStyle` and the sounds
  (`moved`: `Lco.sound("move")` only when the index changed; `paged`: `Lco.sound("scroll")` on LT/RT steps that
  moved; `key-sound()` and `CursorSound`, below). LB/RB call base's `RootKeys.index()` and `RootKeys.step(d)`
  (`components/rootkeys.slint`, by the per-file fallback; review r11 removed Look's copy).
* Sounds of the library's widgets (review r2): the theme root wraps every screen in a `FocusScope` whose
  `capture-key-pressed` notes each key in `Look` (`key-serial`, `key-dir`: an arrow, PageUp/PageDown, Home/End;
  `key-page`: Home/End) and rejects it, so the screen still takes it. `CursorSound { at: <a widget's cursor> }`
  plays `move` (`scroll` after LT/RT) when `at` changed after such a key, once per key; a change from A, Menu,
  the app or the pointer is silent (a layer that opens resets its cursor without a sound). Used by the context
  menu, submenu, picker, add-to-category, filter, OSK, Settings, Properties, Categories (page, organizer, rule
  editor), the extension panel and the grouped Library; the grids' `moved` and the Library strip call
  `Look.key-sound()`.
* `components/row.slint` (D-3, the row math lives in the look): `RowMath.drawn-left/layout-x`, `RowTile`
  (labelled "Row tile: <name>"; its pointer area sits on the scaled face) and `OrbitRow`: the tile `pinned` has
  its drawn left edge at the slot (x = side margin), the focused tile is drawn `focus-scale` times larger, every
  tile around the same origin (`focus-origin-x`, `focus-origin-y`), and the drawn tiles keep the tile gap;
  collapsed (zone `hub`) every tile at `collapse-scale`, none grown; entry and collapse 200 ms OutCubic, slide
  100 ms, grow 75 ms; a "Game library" end tile opens the Library. Home pins the focused tile on every key and
  on a click; a pointer hover focuses a tile where it is (review r1).
* `components/hub.slint` (Play, Details, Options cards), `chrome.slint` (top tabs = `Nav.roots` with the clock,
  the bottom bar), `parts.slint` (pills, round Options button, chips, page frame, right panel, placeholder).
* 33 screens, one file each. Home: zones `shelf`, `hub`, `roots`; Up from the row to the tabs, Down to the hub
  (the row collapses), A on a tile opens the game page, A on Play plays (`Actions.invoke(<first action>, key)`),
  Details opens Details, Options and Menu open the game's context menu, LB/RB the previous or next root
  (wrapping), LT/RT the ends of the row, Y and typing start search, Guide the main menu. Other pages write the
  zones of phase 4 spec 6.0. Layers are always instantiated (`visible`); attract, pause and the later phases'
  pages are honest placeholders ("Coming in phase N"), as in base.
* Ambient motion: the hero cross-fades once per focus change (`hero-ms`), nothing loops.

## Tests (spec 5) and how each failed first

`nice -n 15 cargo test -j 3 -p lco-themes --test look_orbit`: 4 passed (after the review fixes).

| Test | Checks | Shown failing with (one revert each, `revert-check.py` in the scratch folder, then restored) |
|---|---|---|
| `look_orbit_row` | zone `shelf`; after 0 to 3 Right the focused "Row tile" is the right recent game, its box at slot 0 (64 px at 720p), drawn at `focus-scale` from theme.toml (1.5) and its art at the rectangle the origin (0.5, 0.1) gives; the others at 1; every gap between drawn tiles is the tile gap (no overlap); one "move" sound per real move, none at either end, one "scroll" on RT; Down gives zone `hub`, every tile at `collapse-scale`, the focused one still at slot 0, gaps scaled; Up grows it back; `Params.items` with focus-scale 1.3 draws 1.3 with the gaps kept | x-of ignoring the cursor (slot left: x 192); scale not applied (drawn at 1); a fixed 1.5 instead of the param (1.3 case); no grow offset (gap -12 px: overlap); no collapse (tiles at 1); Down not entering the hub (zone `shelf`); `moved` playing on every press (sound at the ends) |
| `look_orbit_keys` | RB and LB on Home give `Nav.go(<next or previous root>)` from the mock's `Nav.roots` (wrapping), and on the Library with no tab change; Menu on the second tile and in the hub opens `Nav.open-layer(context-menu, <that key>)`; hub A on Play gives `Actions.invoke(game.play, key)`, on Details `Nav.go(details, key)`, Right stops on Options and A opens the menu; the menu's rows stay inside the `menu-w` panel; B from the hub returns to the row, B on the row gives `Nav.back()`; Up gives zone `roots`, Right and A go to the next root, B returns | Home's PageDown handler removed; `step-root` not calling `Nav.go`; the row's Menu handler removed; the hub's Menu handler removed; the menu sized from the window instead of the panel (rows to x 2257) |
| `look_orbit_palettes` (extra) | Dark and Light resolve through `lco_themes::params::resolve` without a warning, Light sets every colour param, text and quiet text 4.5:1 on backgrounds and surfaces, text on the focus 4.5:1, focus and accent 3:1 | a misspelt key in the light palette (warning and a colour left dark); a light `dim` of `#8a8f9c` (contrast under 4.5) |
| review additions to `look_orbit_row` | the focused tile's drawn left edge at the slot (r4); a click 3 px inside the grown tile's drawn left edge, outside its box, opens it (r4); on the first frame after Right and after Down no tile has moved (r5); three 1 px pointer moves over the third tile, on the row and from the hub, focus it once and a click there opens it (r1). The drawn scale is measured from the art's window position (r11), not read from an accessible value | r1: the hover re-pinning the row (focus walked 02, 04, 06, 08); r4: the pinned box instead of the drawn edge (drawn from x 36); the pointer area on the unscaled box (the click logged nothing); r5: the origin switched at once for tiles without the focus (x 64 to 92 on the first frame) |
| review additions to `look_orbit_keys` | 21 cases of one key on a screen whose cursor a library widget owns (context menu Down, RT, Down on the last row, Menu opening it; submenu, picker, add-to-category, filter, OSK, Settings, Properties, Categories page, organizer and rule editor, a two-button panel Down and Down at its end, the Library grid Right and RT, its strip, the grouped Library Right and RT): one `move`, one `scroll` or nothing (r2); the picker panels inside `menu-w` and the Properties rows inside `props-w` (r3); the Play card and pill read the host's label ("Starting...") and show its reason ("Waiting for the game", "Not installed") (r9) | r2: before the wiring every case that wants a sound failed (and the grid's RT played `move`); `key-dir` never set; the grouped view's CursorSound removed; the panel's removed; the categories one reduced to the page list. r3: the old minimums (rows from x 936 and 510). r9: the fixed labels |
| `look_orbit_params` (extra, review r3 and r7) | every `[[param]]` key is read as `p-<key>` or `c-<key>` besides its definition; its default is the same in theme.toml, look.slint's `pn`/`pc` fallback and the theme root's property; every entry of the resolved `Params.items` lies inside the windows `Look.idx` scans (read from its `pw(key, n)` lines) | `toast-h` unread (before its removal); a `tile-gap` fallback of 20; a root `hub-gap` of 22; the last window `pw(key, 72)` removed (entries 72 to 74 past it) |
| review additions to `look_orbit_palettes` | `on-focus` on `accent-fill` 4.5:1 and `accent-fill` on the background 3:1, and the style really pairs them (`text-on-accent: self.on-focus`, `accent-2: self.c-accent-fill`) (r8); with no palette chosen every colour is Dark's; while the chain lists dracula, classic, dark, light (the host merge of item 4 below) the default resolves to dracula, otherwise Orbit must list only dark and light and resolve to dark (r6) | r8: `accent-fill` at S1's `#0070d1` (4.06:1); `accent-2` back on `c-accent`. r6: checked by a scratch edit, restored: with base's palettes removed (the host fix simulated) the case passes, and with Light made the default it fails (bg colours and "want dark") |

Also run (before the review): the phase 4 probe contract on Orbit, `LCO_PROBE_THEMES=<scratch>` with Orbit copied in as
`_probe-orbit` (id `probe-orbit`): `probe_input_contract` and `probe_params_pages` passed (101 s). The default
regions on Orbit's rectangles: a second render differs by 0 px, the `hint-label` control by 1615 px (hint bar)
and 735 px (tab strip).

Suite after the review fixes (spec 8.1, all in this worktree): `cargo build -p lco-themes --bin lco-theme` ok;
`lco-theme check themes/orbit ... --strict` exit 3 with the one known warning (`nav-root-unreachable`,
`categories`) and 0 errors; `conformance themes/orbit --bundled` ok; `screens --require 1.2` (no path) ok, but
it checks only base and the `_probe-*` folders, so I also ran it with `themes/orbit`: "orbit: screens ok for 1.2"
(item 5 below); `audit-assets.py` 0 problems; `--test look_orbit` 4 passed; `--test probe` 4 passed, 1 failed:
`probe_themes_render` fails only on the 12 golden states marked `pending = "ui-confirm"` (confirm-delete-category
and confirm-command on base and the four probes, properties-overwritten-prompt on base, confirm-over-hostile on
`_test-hostile`), which only `make check-partial` may skip; none involves Orbit, and the same failure is there
without this part's changes (review r10). The probe contract on Orbit again (copied in as `_probe-orbit`, id
`probe-orbit`, `LCO_PROBE_THEMES=<scratch>`): `probe_input_contract` and `probe_params_pages` passed (112 s).

## Goldens

`tests/golden/states-look-orbit.toml`: `orbit-home`, `orbit-library` (tabs = true), `orbit-game`,
`orbit-context-menu`, `orbit-settings`, `orbit-main-menu`, each `themes = ["orbit"]`; `rect.orbit` of the
default regions: hint-bar `[0, 678, 1280, 720]`, tab-strip `[64, 74, 1216, 114]` (measured on the pictures).
Baselines rendered with `states.py run --file tests/golden/states.toml --file tests/golden/states-look-orbit.toml
--theme orbit --update --updated <scratch>` (the harness's `dev_argv` inside `run-hidden.sh`, 1280x720), then a
plain `run` printed `PASS golden:orbit-<screen> orbit` for all six. I looked at every picture: home, library,
game, context-menu (first render had the menu rows running off the panel: fixed, re-rendered, looked again),
settings, main-menu; after the colour parameters five stayed byte-equal and `orbit-main-menu` was re-blessed
once (the tray made solid, a greyed card dims its text instead of the card: 140831 px inside the tray, the
hint bar's top row is the tray's blended bottom edge), looked at again. `tests/golden/UPDATED.txt` was not written (the list went to the scratch folder). The light
palette was looked at once in eight scratch renders (not a golden: `lco-theme dev` has no palette option).

After the review fixes a plain `run` failed three states, all expected: `orbit-home` (163876 px: the row moved
28 px right so the focused tile's drawn edge and its name line up with "Home", the title and the Play card at
x 64), `orbit-main-menu` (160867 px: the same row behind the tray; the tray itself unchanged) and
`orbit-settings` (4510 px: the "General" pill, the section heading, the toggle and the scale bar in the lighter
`accent-fill`). I rendered them into the scratch folder, looked at each against its old picture, copied the
three in and a plain `run` printed `PASS` for all six. Re-blessed: `orbit-home`, `orbit-main-menu`,
`orbit-settings`.

## Review

The review of this part (11 findings, all confirmed) and what was done. Commits on `phase6a-orbit` after 8305ff2.

| Id | Sev. | Finding | Done | Test (shown failing first) | Commit |
|---|---|---|---|---|---|
| r1 | medium | a hover re-pinned the row, so the tile slid from under the pointer and the focus walked along the row | a hover focuses the tile where it is (`hover-to`); a key or a click pins the focused tile (`OrbitRow.pinned`); the name line follows the focused tile | `look_orbit_row`: three 1 px moves over one tile focus it once, on the row and from the hub; a click opens it | 6c473da |
| r2 | medium | most screens played no move sound; LT/RT on the grids played move | key capture at the theme root, `CursorSound` on every library widget's cursor, `Look.key-sound()` in the grids and the strip | `look_orbit_keys`: 21 one-key cases (move, scroll, nothing at an end, nothing when the menu opens) | ea5dcf2 |
| r3 | low | props-w and menu-w overridden by larger minimums; toast-h never read | panels sized from `props-w` and `menu-w` only; `toast-h` removed | `look_orbit_keys`: picker and Properties rows inside their panels; `look_orbit_params`: every param read | 34b3932 |
| r4 | low | the grown tile stuck 28 px into the margin; its pointer area was the small box | the pinned tile's drawn left edge is the slot; the pointer area is on the scaled face | `look_orbit_row`: drawn edge at the slot; a click on the grown edge opens it | 8d0bfdd |
| r5 | low | a tile losing focus jumped sideways (origin switched at once) | every tile keeps the origin (0.5, 0.1), also collapsed | `look_orbit_row`: first frame after Right and after Down, no tile moved | 8d0bfdd |
| r6 | low | Orbit inherits base's palettes; the default resolves to dracula | host fix proposed (item 4 below); Orbit's test checks Dark is drawn and asks for dark once the host drops inherited palettes | `look_orbit_palettes` (shown by a scratch edit, see Tests) | f4f7b39 |
| r7 | low | the param lookup scans 80 entries; defaults written in three places | guard test (no change to the lookup; lifting it into the library stays D-3's later step) | `look_orbit_params`: windows cover Params.items; the three defaults agree | 34b3932 |
| r8 | low | dark text on the accent blue was 4.07:1 | new colour param `accent-fill` `#1a80e0` (5:1) as the style's `accent-2` | `look_orbit_palettes`: on-focus on accent-fill 4.5:1, the style pairs them | 1dd3fa4 |
| r9 | low | Play ignored the host's label and reason | the hub card and the pill read `Actions.game[0].label`, and show its `hint` while disabled | `look_orbit_keys`: "Starting..." with "Waiting for the game", "Not installed" | 49191d8 |
| r10 | low | the record left out the probe suite result and the `screens` gap | both added (Tests above, item 5 below) | none (record) | this commit |
| r11 | low | Look copied base's RootKeys; the row tile read out its scale | `RootKeys.index()`/`step(d)` called from the screens; `accessible-value` removed, the test measures the drawn scale | `look_orbit_keys` (LB/RB) and `look_orbit_row` (measured scale) | 8d0bfdd |

Goldens re-blessed for these fixes: `orbit-home`, `orbit-main-menu`, `orbit-settings` (4f76a22, see Goldens).

## Defaults chosen (open decisions taken without asking)

* **Light palette shipped, Dark default.** S1 calls the light variant "an invented extension" and gives bg, text
  and ring; the other light colours are ours, chosen for contrast (the test checks them).
* **A on a row tile opens the game page; A on the hub's Play plays** (3.1 "A plays from the hub"; phase 4 6.0
  keeps A = open on a tile).
* **The Categories root stays** as in the probe (it shows once `phase4-ui` is merged).
* **Small spacings are literals** on a 4 px grid (4 to 40 design px: paddings, gaps inside cards); every size,
  colour and timing that S1 or a source names is a `[[param]]`, plus five of ours marked [design] in their
  comment: `tab-gap`, `form-w`, `label-col`, the `hover` and `warning` colours.
* **Attract, pause and the pages of later phases are placeholders** with the phase number, as base draws them.
* **The main menu tray is solid** (S1 gives no fill; a 97 % fill let the page behind show through a greyed card).
* **Review r1: a hover focuses a tile where it is; any key or a click pins the focused tile again** (the row
  slides). Freezing the slide on `Input.last-device` was the other option; the mock does not set it, and a
  key would then have to undo the freeze anyway.
* **Review r4 and r5: the pinned tile's drawn left edge is the slot, every tile grows around the same origin
  (0.5, 0.1), also while collapsed.** The collapsed row therefore sits `0.1 x 0.24 x tile` lower (4 px at
  1080p) than with origin (0, 0); in exchange no tile jumps when the focus or the zone changes. The tile left of
  the pinned one shows 72 design px in the margin (prosperoOS also draws the items before its slot).
* **Review r2: Home/End (LT/RT) are page steps and play `scroll`; arrows and PageUp/PageDown play `move`**;
  one key plays at most one sound; a cursor change from A, Menu, the app or the pointer is silent (a hover on
  the Home row still plays `move`, as before).
* **Review r3: the Properties pane is `props-w` wide (480 px at 720p) with `label-col` labels**; the picker
  panels are `menu-w` wide; `toast-h` is removed (the library's toast takes its height from its text).
* **Review r8: a new colour param `accent-fill` [design], `#1a80e0`** (5:1 under the dark text, 4.75:1 on the
  background), is the style's `accent-2` (pill fills, the toggle, section headings, the match count); S1's
  `#0070d1` stays the `accent` param. Light: `#0062b8` for both (white text 6.1:1).

## Exact text for files this part does not own

1. `tests/golden/strict.txt`, inside the block of the phase 4 states (sorted with the others; `states.py strict
   --write` makes it once `states.py` reads `states-look-*.toml`):

   ```
   1280x720:states/orbit/orbit-context-menu 0 678 1280 720  # hint-bar
   1280x720:states/orbit/orbit-game 0 678 1280 720  # hint-bar
   1280x720:states/orbit/orbit-home 0 678 1280 720  # hint-bar
   1280x720:states/orbit/orbit-library 0 678 1280 720  # hint-bar
   1280x720:states/orbit/orbit-library 64 74 1216 114  # tab-strip
   1280x720:states/orbit/orbit-main-menu 0 678 1280 720  # hint-bar
   1280x720:states/orbit/orbit-settings 0 678 1280 720  # hint-bar
   ```

2. `tests/golden/states.py` (host 7): `FILES` must also read `tests/golden/states-look-*.toml`, or `orbit-*` is
   never drawn by the gate.
3. `crates/lco-themes/tests/looks.rs` (host 7), when it reuses `probe_input_contract`: the probe check
   `roots == (t.ends_with("-orbit") || t.ends_with("-blades"))` (probe.rs:306) must also hold for the id `orbit`
   itself, e.g. `t == "orbit" || t.ends_with("-orbit")`.
4. `crates/lco-themes/src/params.rs` `merged()` (host): a child's `[[palette]]` list is added to its parents', so
   Orbit (and every look) also lists base's Dracula and Classic, which change nothing in a look, and the first
   default is base's `dracula` (Orbit then draws its param defaults, i.e. Dark). Proposed: when a theme of the
   chain declares any palette, drop the palettes collected from its parents before adding its own. Orbit's
   `look_orbit_palettes` then asks for dark by itself (review r6; the gate should see it switch branches).
5. `crates/lco-themes/src/bin/lco-theme.rs` `screens` (host or gate, review r10): with no path it checks only the
   base and the `_probe-*` folders of `--builtin` (lco-theme.rs:669-695 filters `n == r.base_id ||
   n.starts_with("_probe-")`), so the suite's step never covered Orbit. Either list the shipped looks there too
   or have the gate pass each look folder; `screens --require 1.2 ... themes/orbit` prints "orbit: screens ok
   for 1.2" at this commit.
6. After the host merge (review r2): base's `GroupedRows` gains `stepped(slot)`; Orbit's grouped Library may
   bind it instead of its own `CursorSound`, but must not do both (two sounds).

## For the final round (report; only merges and the gate write `docs/final-round.md`)

* T-31: compare Orbit's numbers (row y, tile 168 and 1.5 grow, hub 360x120, tab pitch) with frames of the real
  console; all are inferred.
* T-33: the `soft` UI synth on real audio once the host merge plays it.
* T-35: Orbit's frame cost at 240 Hz (the hero cross-fade and the row slide).
* Question: keep Light as a palette of Orbit, or drop it until it is compared with a real light theme?
* No download needed.

## Open items

* `--strict` exits 3 until `phase4-ui` (categories reachable) is merged; nothing to change in Orbit.
* Inherited palettes (item 4 above; the host's change, Orbit's test is ready for it).
* `lco-theme screens` without a path does not cover the looks (item 5 above).
* Not verified: anything with a real app window, real audio, a pad, or the 6b media slots.

> Historical: describes the old Hub host and themes deleted 2026-12-19; copy in ~/Documents/Foyer-shelved-themes-reference

# Phase 6a part "blades": the Silver Blades look

Branch `phase6a-blades`, from `a4cb2b7` (phase6a did not move while this part was built). Spec:
`docs/phase6a-spec.md` 3.1, 3.2, 5 (`look_blades_switch`, `look_blades_labels`) and 8.1.

## What was built

- `themes/silver-blades/`, a new look that extends `base` (api 1.2). Copied from `themes/_probe-blades`
  (the probe stays unchanged as a test theme, D-9) and redrawn from
  `research/themes/console-spec-xbox360.md`.
  - `theme.toml`: id `silver-blades`, name "Silver Blades"; `[screens] implemented` = the 33 ids,
    `params = ["organizer", "rules"]`; `[nav] lb_rb = "roots"` with the probe's five roots (Home,
    Library, Categories, Hidden games, Settings); `[confirm]` in the silver dialog colours; three
    `[[font]]` and one `[[credits]]` entry for Open Sans Condensed (family "Silver Blades
    Condensed", review r1); `[audio] ui_synth = "chime"`, no sound files; `[media.slots.game-page]`
    and `[media.slots.hero]` as data only; 66 `[[param]]`s (31 sizes, times and switches, 35 colours
    since review r4), each with its source in `help` (`[spec]` = the console spec, `[BIG]` =
    blades-in-godot, `[BS]` = XboxBladesSlider; the tags name no console, like every string the user
    sees); four `[[variant]]`s: Standard, High contrast, Unified green, Night (review r4).
  - `components/look.slint`: the `Look` global (exported by `theme.slint` so tests read what the params
    resolved to, as base exports `Tk`; every param, the scale `k = height / 1080`, the text
    floor in `fs()`, the five colour groups of the spec: orange Home, green games, blue Categories,
    teal Hidden, purple Settings and the rest), `step-root(d)` (LB/RB and Left/Right on the strip:
    `Nav.go` to the next or previous root in `Nav.roots` order, wrapping; from a page that is no
    root the first or the last root) and `moved()` (one `move` sound only when the index really
    changed, `scroll` for a jump).
  - `components/blades.slint`: `BladeMath` (D-3: the blade x math lives in the look) and the
    `BladeStrip`: the blades up to and including the selected one stack left (centre x = 155 + 70 i
    at 1080 lines), the rest stack right, mirrored, with the panel between them
    (left edge = first-x + pitch x sel + 42, right edge R = 1745 - 62 x (blades to the right), clamped
    to 1545..1745); labels turned by `transform-rotation` = param `blade-label-rotation` (90, clockwise),
    never under the text floor; the fan (param `blade-fan`, off) turns each blade about a far pivot,
    0.2 degrees per step; the sweep 180 ms, the panel content fades in 100 ms after it, the select
    colour 150 ms. No timer and no loop: motion happens only on a switch.
  - `components/frame.slint`: `SubFrame` (full-bleed page title at x 270), `GlassRow` (the focused
    row is a near-white glass bar), `SilverBox` (silver dialog with an olive header and a status dot),
    `Bar` (the hint bar in the footer band, with "Main menu" / "Close"), `Caption` (the focused game's
    name under a grid), `Later` (pages of later phases) and `BladeKeys` (zone `blades`: Left/Right and
    LB/RB switch, Down, A or B go into the page, Guide main menu, Y search).
  - `components/form.slint`: base's FormPage rows (`themes/base/components/formpage.slint`, same
    project) with glass rows, the form pages as a text tab strip of their own (zone `tabs`, because LB
    and RB change the blade on this look), a bar for sliders, an em dash for unset values, whole rows
    only above the footer line.
  - `theme.slint` and 33 files in `screens/`. Own layout: home (shelves of `Library.shelves` as glass
    rows and the focused shelf's games), library (category strip, grid or grouped rows, runner mark,
    badge slot), hidden (a blade while it is a root, else full-bleed), categories (the page, the
    organizers and the rule editor; PageUp/PageDown taken before the lists with
    `capture-key-pressed` so LB/RB always change the blade), collection, search, game, details,
    properties, main-menu (silver guide panel from the left), context-menu and submenu (silver menus
    from the right, status dot), add-to-category, picker, filter, osk, text-entry, dialog, power,
    toast, splash, pause. Thin: settings, extensions, theme-picker, panel (ports of base's logic with
    this look's rows), discovery, stats, achievements, reader, attract, theme-builder, credits (the
    `Later` page with base's texts).
  - `fonts/`: `SilverBladesCondensed-Regular.ttf`, `-SemiBold.ttf`, `-Bold.ttf` and `OFL.txt`: this
    PC's `ttf-opensans` 3.003-1 `OpenSans-Condensed*.ttf` (`/usr/share/fonts/TTF`,
    `/usr/share/licenses/ttf-opensans`) with only the `name` table changed to the family "Silver
    Blades Condensed" (review r1, OFL Modified Version; Open Sans has no Reserved Font Name).
    `NOTICE.md` names every file and the change.
- `crates/lco-themes/tests/look_blades.rs`: `look_blades_switch`, `look_blades_labels`.
- `tests/golden/states-look-silver-blades.toml` and six baselines in `tests/golden/states/silver-blades/`.

Zones written: every zone of phase 4 spec 6.0 that these pages have (the probe contract's walk reaches
them all, see Tests) plus `blades`. Accessible labels: phase 4 spec 7.3 ("Tab: ", "Menu: ", "Row: ",
"Toast: ", "Button: "), and the look's own "Blade: <label>", "Blade label: <label>", "Blade panel",
"Slider: <id>". Layers are instantiated and toggled with `visible`.

## Reuse (research first)

| What | From | How |
|---|---|---|
| Stack rule, mirror, fan pivot, 0.18 s sweep, 0.1 s after, 0.15 s select | blades-in-godot `Scripts/blade.gd:180-208` (`get_left_position`, `get_right_position`, `rot_pos`), `CFG/ScreenData.json`; no licence | numbers and behaviour only, own code in `components/blades.slint` |
| The same stack rule (`i <= index` left, the rest right) | XboxBladesSlider `js/main.js:23-38`, MIT, (c) 2024 Alberto del Real | behaviour only, no code |
| Tab pitch 70, centre x = 155 + 70 i, panel edges, bands, text sizes, colour groups, the variants | `research/themes/console-spec-xbox360.md` | the sizes, times and colours a user may change are `[[param]]`s with the source in `help`; spacing inside a widget and alphas are named in place (Defaults chosen, review r4) |
| Starting files, key handling, zones | `themes/_probe-blades` (this project) | copied, then redrawn |
| Form rows, extensions, theme picker, panel, credits texts | `themes/base` (this project) | ported, each file names its source |
| Widgets | `themes/lco` (VGrid, GroupedRows, TabStrip, ActionList, ContextMenu, PickerList, FieldList, ...) | used as they are |
| Font | Open Sans Condensed, OFL, on this PC | copied with `OFL.txt`, renamed in its `name` table with fontTools 4.68 (system package; D-6, review r1, no download) |

Searched and not used: a blades theme with code we may port (blades-in-godot has no licence; the
Slopdash-Blades clone in `third-party/ref` was only read). Nothing was downloaded.

## Tests

Six more tests since the review (`look_blades_font`, `_pointer`, `_home_return`, `_params`, `_sounds`,
`_variants`): see Review. The builder's two:

`look_blades_switch` (Hidden mock case, every root listed):
- RB and LB from each of the five roots go to the next and the previous root in `Nav.roots` order
  (wrapping), one `Lco.sound(move)` each;
- Up from Home's first shelf reaches zone `blades`; Right, Right, Left, Left, Left there go to the next
  and previous roots and the focus stays on the strip on the new page; Down leaves it;
- for every selected root, each blade's centre is left of the panel when it is at or before the
  selected one and right of it otherwise, in `Nav.roots` order;
- fan on: every blade but the selected one turns, all stay on their stacks; fan off: upright again;
- X in the Library grid and in the Hidden grid gives `Library.cycle-sort()` and no `Nav.open-layer`;
  Left on the first tile makes no sound, Right one `move`;
- Hidden view: Y gives no call at all, Menu opens the game's menu, A on its first row unhides.

`look_blades_labels`: the manifest's `blade-label-rotation` default is 90; at 1280x720 and 854x480,
on Home and on Categories, every label is drawn at the param's angle (the top-left corner the testing
backend reports is checked against the turn about the label's centre), also after the root property is
set to -90 (so the param drives it), and every label box is at least window height / 50 high.

How each failed first (each hunk reverted once, the test run, the file restored from the commit;
`~/Dev/sandbox/lco-phases/p6a-blades/mutate.log`):

| Hunk reverted | Test | Failure |
|---|---|---|
| `step-root`: `i + d` made `i - d` | switch | `RB on home: ["Lco.sound(move)", "Nav.go(settings, )"]` |
| `BladeKeys`: Right no longer switches | switch | `Right on the blades of home: []` |
| `BladeMath.on-left`: `j <= sel` made `j < sel` | switch | `on home: blade Home is on the left stack (1013.3 < 131.3)` |
| Library grid `option` opens the context menu | switch | `X in the Library grid sorts: ["Nav.open-layer(context-menu, g1-0000000000000000)"]` |
| Hidden grid `search` unhides | switch | `Y in the Hidden view does nothing: ["Actions.invoke(game.unhide, g1-0000000000000004)"]` |
| grid `moved` plays two sounds | switch | `Right moves one tile: [move, move, select(1)]` |
| the first grid sound code (`last` bound to `Library.selected-index`) | switch | `Right moves one tile: ["Library.select(1)"]`: a real bug the test found; fixed |
| blade fan `transform-rotation` removed | switch | `fan on: blade Home turns (0 px)` |
| label `transform-rotation` removed | labels | `the label "Home" is drawn at 90 degrees (corner -34.0 px from the centre line, want 15.5)` |
| label turned by a fixed `90deg` | labels | `param -90: ... (corner 15.5 px from the centre line, want -15.5)` |
| label font `size x k x 0.3` (no floor) | labels | `the label "Home" is 10.0 px high, under the text floor 14.4` |

The phase 4 probe contract on this look: a scratch themes folder with `lco`, `base`, the other three
probes and this look copied as `_probe-blades` (id `probe-blades`),
`LCO_PROBE_THEMES=<folder> cargo test -p lco-themes --test probe -- probe_input_contract probe_params_pages`:
both pass (the first run found the game menu's Undo row cut off at 720 lines; fixed by a 26 px dialog
font and a taller menu). This is what the host's `looks.rs` will run on the look.

Conformance: `lco-theme conformance themes/silver-blades --bundled` passes (it first failed long names
on Search and the game page: the shared tile's scrolling title is laid out as wide as the whole name,
and the page title had no cap; the grids now draw no title on the tile and show the focused name as a
caption, the title is at most 940 px at 1080 lines).

## Goldens

Rows `silver-blades-home`, `-library` (`tabs = true`), `-game`, `-context-menu` (flag `undo`),
`-settings`, `-main-menu`, all `themes = ["silver-blades"]`. Rectangles: `hint-bar` [0, 596, 1280, 720]
(the footer band) and `tab-strip` [200, 96, 1060, 150] (the category strip in the Library panel); the
dialog and confirm regions apply to no row. Rendered with `tests/golden/states.py run --file
tests/golden/states.toml --file tests/golden/states-look-silver-blades.toml --theme silver-blades
--update --updated <scratch>/UPDATED.txt` (dev_argv inside `run-hidden.sh`, 1280x720), then without
`--update`: six `PASS`. `tests/golden/UPDATED.txt` was not written.

Since the review: `silver-blades-library` and `silver-blades-context-menu` re-blessed for r9 (the
runner mark under the focused grouped tile; the context menu row shows the dimmed Library under the
menu); both looked at before and after, cropped at 3x around the focused tile. `UPDATED.txt` lines (in
the commit messages): `silver-blades-library silver-blades 6723 same`, `silver-blades-context-menu
silver-blades 6721 same`. The other four did not change (font rename, r2, r3, r4, r6, r8: all `PASS`).
The three variants are not golden rows (`states.py` has no variant key): each was drawn once in a
scratch copy whose default variant was that one (`--themes` and `--golden-dir` in
`~/Dev/sandbox/lco-phases/p6a-blades-fix/variants/`), all six rows, and every picture looked
at.

Pictures looked at (all six, after every change): home, library, game, context-menu, settings,
main-menu. Found and fixed by looking: the guide panel's clock band was centred over the rows (it and
the silver dialog header had no `y`), the Scale slider showed nothing, a cut row showed above the form
footer, the condensed font was not used (below). Also checked with `--flag hint-label` in a scratch
golden folder: the control changes pixels in both rectangles (hint bar x 211..827, tab strip
x 43..133 inside them), so both regions can fail.

Font: `default-font-family: "Open Sans Condensed"` drew the normal-width Open Sans (Fontique registers
the imported files under their typographic family "Open Sans", width condensed). The build first asked
for "Open Sans", which worked only while no other theme had registered base's normal-width "Open Sans"
in the same process (review r1). Since the review the files carry the family "Silver Blades
Condensed" and the look asks for that: `look_blades_font` measures the same label box (88 x 31 at
1280x720) with the look alone and after base, and the six baselines did not change (all `PASS` after
the rename). The earlier check (a render of Home in a hidden session whose fontconfig has no Open
Sans, pixel-identical) was not run again.

## Suite (results at the head named in the final report)

| Command | Result |
|---|---|
| `nice -n 15 cargo build -j 3 -p lco-themes --bin lco-theme` | ok |
| `lco-theme check themes/silver-blades ... --strict` | exit 3: "ok (0 errors, 12 warnings, 9 info)", the same diagnostics as before the review, all waiting for other parts (below); base and `_probe-blades` exit 3 too (the same `categories` warning) |
| `lco-theme conformance themes/silver-blades --bundled ...` | ok |
| `lco-theme screens --require 1.2 ... --user /nonexistent` | ok (it lists base and the probes only; run with `themes/silver-blades` named: ok, "screens ok for 1.2") |
| `python3 -I scripts/audit-assets.py` | 0 problems |
| `cargo test -p lco-themes --test look_blades` | 8 passed, 1 ignored (`look_blades_font_probe`, the helper `look_blades_font` runs in child processes) |
| `cargo test -p lco-themes --test probe` | 4 passed (`probe_input_contract`, `probe_params_pages`, the tab and picker script tests); `probe_themes_render` fails as before: 104 pairs pass, 12 pairs are `pending ui-confirm` rows (confirm-delete-category, confirm-command, properties-overwritten-prompt, confirm-over-hostile in base, the probes and `_test-hostile`), which only `make check-partial` may skip; this part changes none of them |
| probe contract on this look (a copy as `_probe-blades`, `LCO_PROBE_THEMES=<folder> ... -- probe_input_contract probe_params_pages`) | both pass with the 66 params |
| `tests/golden/states.py run ... --theme silver-blades` | six `PASS` |

The strict exit 3 at this commit:
1. `info: unknown key 'audio.ui_synth' ignored`: spec 3.1 asks for the key; the host adds `[audio]` to
   the manifest schema (3.4).
2. `warning: nav root 'categories': the app cannot open the route 'categories' yet`
   (`NAV_REACHABLE_ROUTES`, `crates/lco-themes/src/manifest.rs`): the same in base and every probe.
3. 11 x `warning: writes Nav.zone "blades", a zone the app has no hints for`: spec 3.1 asks every look
   to write its own zone; `KNOWN_ZONES` (host) does not list the looks' zones yet.

## Defaults chosen

- D-3: the blade math is in `themes/silver-blades/components/blades.slint`, not in `themes/lco`.
- D-5: LB/RB and Left/Right on the strip switch blades; Up from the first row of a blade's page reaches
  the strip; Down, A or B go back into the page.
- D-6: Open Sans Condensed from this PC, no download; renamed in its `name` table to the family "Silver
  Blades Condensed" and selected by that name (review r1, above). Question Q-50 below.
- The ends wrap: LB on the first blade goes to the last, RB on the last to the first (phase 4 6.0 and
  the probe contract's `step_root`); the 2005 dashboard stopped at the ends. Question below.
- Hidden games is a blade only while its root is listed (games are hidden); otherwise the page is
  full-bleed and LB/RB go to the first or last root (phase 4 6.0, TB-25).
- Sub-pages (game, details, properties, collection, search, extensions, theme picker, panel and the
  later-phase pages) are full-bleed in their group's colour, like the console's sub-screens.
- Grids draw no title on the tile; the focused game's name is a caption under the grid.
- Menus and dialogs use 26 px text at 1080 lines (the panel lists 35 px), so a game's whole menu fits
  above the footer at 720 lines.
- After a switch the page fades in from 30 % (not 0) once, so text is never fully invisible while it
  settles.

Since the review:
- r1: the condensed faces are renamed copies (family "Silver Blades Condensed", name table only) rather
  than another condensed font, so the look keeps the font the spec names (Q-50).
- r2: anything that puts the focus into a root page (a click on a row or a tile, a widget taking the
  focus) lets go of the blades. A click on a category tab of the Library's strip while the blades have
  the focus changes the tab and leaves the focus on the blades.
- r3: Home remembers its place with `Nav.remember("home-shelf", shelf)` and `Nav.remember("home",
  game)`, as base remembers its index under `home`; it keeps indexes, so when a shelf reorders (Recent
  after a game ran) the place can be another game of the same shelf.
- r4: the sizes, times and colours a user may want to change are `[[param]]`s (66: the 26 of the build,
  the five colours of each of the five groups, silver, outline, dialog band, text on silver, the menu
  focus row, the four button discs, and the menu and page text sizes, the page title width, the dialog
  header, the hidden games' opacity). Spacing inside a widget, the glass and scrim alphas and the
  `WStyle` colours other than the menu focus row stay named constants in place: phase 4 spec 1392 and
  phase 6a spec 8.1 say every number is a param; this look narrows that (Q-49). The variants are
  `[[variant]]`s, not `[[palette]]`s: base's palettes (Dracula, Classic) reach every theme that extends
  base through the chain, and a look's own palettes would be listed with them. High contrast keeps
  every text at 7:1 or more (white on deep group colours; the menu focus row #226116); Night is
  invented (the spec says so), dark panels tinted by the group, #eeeeee text; Unified green paints
  every group in the games green.
- r4: the hidden games' tiles are drawn at 85 % (`hidden-pct`), not the 60 % the console spec gives
  for its hidden list, so the art and the caption keep their contrast on the teal panel.
- r6: the label turn is -90 or 90 only (step 180); a right blade is at least 30 design px wide (the
  smallest right pitch) whatever the right limit; the label's size is capped so its turned line fits
  across its strip (never under the text floor).
- r8: the blade switch sound plays when the selected blade became the one a switch asked for; a stale
  request is cleared by the next blade change, so in the rare case where a refused switch is followed
  by a Back that lands on that very blade, that Back makes the sound. In the grouped rows the pointer
  makes no sound (the build played `move` on hover), and LT or RT to a group's header plays `scroll`.
- r9: the grouped rows draw the runner mark under the focused tile (the widget's default), not inset.

## Open items

- No move sound in lists whose shared widget has no `moved` callback: context menu, submenu, picker,
  add-to-category, the category, organizer and rule lists, the filter panes, the on-screen keyboard
  (`themes/lco`, host's). A `changed` on their index also fires when the layer opens, so the look does
  not guess. When the widgets expose `moved`, add `moved(i) => { Lco.sound("move"); }`.
- Sounds and `ui_synth` do nothing until the host merge; not heard.
- Not run in the real app (`lco-ui`), only in `lco-theme dev` renders and the mock: the dirty rule
  editor guard on LB/RB, the real Nav stack, real art.
- Not looked at: 1080p and 4K renders (conformance measured them, no picture was viewed), the fan
  turned on, the theme parameters page, every page other than the six golden rows and the Hidden view.
- On the Hidden blade with few games the caption sits at the bottom of the panel, far from the tiles.
- Grouped rows: the focused tile's Favourite pill now covers most of the shared `Tile`'s favourite star
  at its top right (the runner chip covered it before r9); the star is the widget's.
- The theme picker lists base's palettes (Dracula, Classic) for this look too: they come through the
  chain and change nothing here (Q-51).
- Not checked live (added to the exact text below): the variants in the real theme picker (Y), the
  mouse on the blades, the font after a live switch in the app (the mock measures it), the refused
  switch with the real rule editor guard.
- Live checks already in `docs/final-round.md`: T-35 (frame cost, Silver Blades first), T-31
  (calibration), Q-32/T-19 (look sign-off), Q-47 (fonts).

## Review

The review of this part (`p6a-blades-review`, scratch tests in
`~/Dev/sandbox/lco-phases/p6a-blades-review/`). Every fix has a test; each test was run before
the fix (the three medium ones together, `fail-first-r1-r2-r3.log`) and each fix hunk was reverted once
afterwards with `mutate.py` (logs `mutate-r1-r3.log`, `mutate-r5-r6.log`, `mutate-r8.log`,
`mutate-r4.log`, `mutate-r9.log`, all in `~/Dev/sandbox/lco-phases/p6a-blades-fix/`).

| Id | Severity | Finding | Answer | Commit | Test, and how it failed |
|---|---|---|---|---|---|
| p6a-blades-r1 | medium | After a live switch from base the look draws normal-width Open Sans | Fixed: the three faces are renamed copies with the family "Silver Blades Condensed" (name table only, OFL, no Reserved Font Name; NOTICE.md says so); `default-font-family` and the manifest's `[[font]] family` agree | 17b592f | `look_blades_font` (the label box in a child process with the look alone and one that opened base first): before "88x31 with the look alone and 117x31 after base"; with the family set back to "Open Sans": "is drawn condensed (117x31)" |
| p6a-blades-r2 | medium | Mouse while the blades have the focus: first click swallowed, wrong zone, focus returns to the blades | Fixed: Home's and the form's `FocusScope`s take no focus on click (their TouchAreas give it); every click into a root page lets go of the blades and writes the zone, explicitly where the click leaves the page (A, Menu) and by a `changed` on the page's focus everywhere else (Home, Library, Hidden, Categories, the form) | 17b592f | `look_blades_pointer`: before "the first click on a shelf row on the blades selects its game: []"; reverted one at a time: Home scope "...: []", Library and Hidden "back on library/hidden after a tile click, the focus is on the grid", form scope "the first click on a Settings row on the blades acts: []", form click "a click on a Settings row leaves the blades", Home `to-page` "back on Home after a tile click, the focus is on the shelf". Reverting only the row click's own `on-blades = false` passes: the focus `changed` catches it (two layers by design) |
| p6a-blades-r3 | medium | Home forgets the focused shelf and game on Back | Fixed: Home remembers `home-shelf` and `home` on every move and restores them, clamped, when it is built again; its window scroll starts at the restored game | 17b592f | `look_blades_home_return` (the test plays the app's remember and recall; the mock's recall is 0): before "back on Home, the selection stays on the game that was open: [Library.select-key(g1-0000000000000000)]"; without the shelf: "Up after the return goes to the first shelf: []" |
| p6a-blades-r4 | low | Colours and many sizes are not params; no variant of the console spec ships; not recorded | Fixed: 35 colour params and five more sliders, variants High contrast, Unified green and Night; the narrower rule and the hidden 85 % are under Defaults chosen with Q-49 | 1ba103f | `look_blades_variants` (defaults equal the theme's, a colour set on the root is what `Look.body`/`bright`/`header-col`/`footer-col`/`ink` return, contrast 4.5:1 for every variant and 7:1 for High contrast and Night): body() hard-coded "param home-body is what Look.body(0) draws"; a binding removed "the Theme root has no property"; a default off by one "the theme starts from the manifest default"; High contrast's blue body back to #1673ca "4.84:1, under 7:1"; the menu row literal "param menu-accent is the menus' focus row". Pictures of the variants: Goldens |
| p6a-blades-r5 | low | The label floor check measured the line box, so a font under the floor could pass | Fixed: the check divides the box by the font's line ratio, read from the shipped file's `hhea` and `head` tables (1.362), 1 px for rounding | 9145144 | `look_blades_labels`: a 12.5 px label font at 720 lines fails "has a font of about 12.5 px (a box 17.0 px high), under the text floor 14.4" (the old check passed that box) |
| p6a-blades-r6 | low | Allowed param values break the layout | Fixed: rotation step 180 (-90, 90); right blades keep 30 design px when the right limit passes the right edge; the label size is capped by its strip | 9145144 | `look_blades_params`: before "blade-label-rotation allows 0 degrees"; then "blade Library is at least 30 design px wide ...: []"; then "the label Library (44.0 px line) fits across its blade (33.3 px)" |
| p6a-blades-r8 | low | Sound rules: move before a refused switch, move instead of scroll on some page steps | Fixed: `step-root` records the asked blade and the Theme root plays `move` when the selected blade becomes it; the grids read LT and RT (Home, End) from the key in a `capture-key-pressed` around them (Library, Hidden, collections, Search); the grouped rows sound on a key's move only, headers too; the theme picker's Home and End play `scroll` | 0abba34 | `look_blades_sounds`: sound before `Nav.go` "a refused blade switch makes no sound: [Lco.sound(move)]"; distance rule "End in a one-row grid: one scroll sound: [Lco.sound(move), ...]"; no key note "End in the grouped rows: one scroll sound: []"; sound on any change "the pointer focuses a tile without a sound"; and `look_blades_switch` with the root's sound removed "RB on home: one move sound". The refused switch is the test's own `Nav.go` that leaves the route; the real rule editor guard was not run |
| p6a-blades-r9 | low | The runner chip on grouped Library tiles elides to "..." | Fixed: the grouped rows draw the mark under the focused tile after its name (Library and collections); "Wine" shows | a1326af, 4a37ff3 | golden `silver-blades-library` (and `-context-menu`, which shows the Library under the menu): with the mark inset again, "6714 px differ" |

## Exact text for files this part does not own

`crates/lco-themes/src/analyze.rs` (host), `KNOWN_ZONES`, after `"empty",`:

```rust
    // the console looks' own zones (phase 6a spec 3.1)
    "roots",
    "hub",
    "strip",
    "blades",
```

`lco-ui` hints (host): zone `blades` shows "Left/Right: Switch", "A: Open", "B: Back", "Guide: Main
menu" (LB/RB do the same as Left/Right).

`crates/lco-themes/src/manifest.rs`, `NAV_REACHABLE_ROUTES`: add `"categories",` in the commit that
lets the app open that route from a root (the warning is in base and every probe too).

`docs/final-round.md`, section 1, a new row after Q-47 (number it at the merge):

```
| Q-48 | 6a | **Silver Blades at the ends.** LB on the first blade goes to the last one and RB on the last to the first, as every console theme's LB/RB on its roots does. The 2005 dashboard stopped at the ends. Keep the wrap? | Wrap | Low |
| Q-49 | 6a | **Silver Blades settings.** The sizes, times and colours you may want to change are theme settings (66, with the colours of each blade), plus the variants High contrast, Unified green and Night. Spacing inside a widget and transparencies stay fixed in the theme's code, although the plan says every number is a setting. Enough, or every number? | These 66 | Low |
| Q-50 | 6a | **Silver Blades font name.** The theme ships Open Sans Condensed (OFL) renamed to "Silver Blades Condensed" (only the name inside the files changed; the licence allows it), so another theme's Open Sans can never stand in for it after a theme switch. OK? | Renamed copies | Low |
| Q-51 | 6a | **Inherited palettes.** Every theme built on base lists base's palettes Dracula and Classic in the theme picker, although they change nothing in a console theme. Hide inherited palettes a theme does not use? | Listed as today | Low |
```

`docs/final-round.md`, "Checks the builder runs alone", a new row (number it at the merge):

```
| B-6 | 6a | Silver Blades hidden with `LCO_AUDIO=fake`: one blade switch logs one `ui move`, LB in the rule editor with unsaved changes (the guard refuses) logs none, LT in the Library grid one `ui scroll`, Left on the first tile nothing; Home in a session whose fontconfig has no Open Sans still draws the condensed faces, also after a live switch from base (`e2e_looks_switch_live`) | the sound engine arrives with the host part; the font check was run once at the blades head, before the rename |
```

`docs/final-round.md`, section 2 (live tests), a new row after T-35 (number it at the merge):

```
| T-36 | 6a | **Silver Blades with the mouse and its variants.** Up to the blades, then click a shelf row, a game and a Settings row; open a game and go back; in the theme picker press Y through Standard, High contrast, Unified green and Night | Each first click acts, the hint bar leaves the blades, Back and closing a menu return to the row or game you clicked; Home comes back on the game you opened; every variant is readable at 2.5 m | 10 min | none |
```

`PLAN.md`, phase 6a: "Silver Blades (`themes/silver-blades`): built and reviewed (9 findings fixed);
key tests `look_blades_switch`, `look_blades_labels`, review tests `look_blades_font`, `_pointer`,
`_home_return`, `_params`, `_sounds`, `_variants`; goldens `golden:silver-blades-*` (six); variants High
contrast, Unified green, Night. Open: move sounds in shared-widget lists, `blades` zone hints,
`audio.ui_synth` schema (host)."

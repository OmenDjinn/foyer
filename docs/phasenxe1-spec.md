# Phase nxe1 spec: theme API 1.5, what any theme needs to recreate a console exactly

_2026-11-29, label pnxe1-spec. Branch `phasenxe1`, cut from phase 6a's final head b00d07d (it has p6a-memleak, the 6a gate and the 6a review). **Lean process:** this spec, three contract steps one after another, six parts at once, merges in pairs, the gate once, one review, the install._

This spec is the plan made short. The plan is `memo.md` in `~/Dev/sandbox/lco-phases/nxe-prep/` ("plan 4.5 C" is its section 4.5, letter C), with the lead's decisions in `lead.md` beside it ("lead 8") and the exact API text in `nxe-fix/api-1.5/`. The sandbox work that is taken over lies in `~/Dev/sandbox/lco-phases/nxe-early/` ("early/..."; read its `README.md`, `status.md`, `api-wishes.md` and `api-changes.md` at your start). Nothing of the plan is copied here: a part reads the sections its task names. Where two differ, the first wins: the user's words, `~/Dev/Claude Design/lco-workflows/state/nxe-answers.txt` (not there on 2026-11-29; read it at your start if it is), lead, this spec, plan. `PLAN-rework.md` has no section for this phase.

Words: a **look** is a shipped theme other than base; the **host** is the Rust side; a **token** is a value of a look that base's screens and the widget library read; a **place** is a spot where a figure is drawn.

What decides when time forces a choice (lead 7): the NXE dashboard can read as NXE at the first glance and the first key press; the figure looks like a grown-up; nothing hitches.

## 0 The plan checked against the base (b00d07d; the plan was read at 8a5d496)

1. **Still as the plan says:** the one rendering notifier (`crates/lco-themes/src/host.rs:398`), `vocab.rs:4-5`, the 27 globals of `themes/lco/api.slint`, `nav.rs` (`go` replaces the params of the same route but for the D51 rule, 252-311), hints of Home (`api/hints.rs:131-132`), `snapshot.rs:189, 371`, the B loop and the text floor of `conformance.rs` (296-316, 428-475), `RepeatState::with_timing` (`router.rs:41`), `reader.rs`, `i-slint-backend-testing` 1.19.0 with feature `renderer-skia` in the local registry. **36** lines match `property <WStyle> st` in `themes/lco`, one is the comment at `widgets-core.slint:4`: 35 defaults, as the plan says.
2. **Moved:** `theme_api14_golden` is `crates/lco-themes/tests/phase6a.rs:769`, `api_version_rules` `validate.rs:452`, the three mock tests `misc.rs:13, 328, 360`, the contract tests `contract_tests.rs:179, 261, 282, 375`, the per-frame-clock and text-floor tests `theme_fix_tests.rs:679, 2288`, the 50 % rule for names `conformance.rs:753`, `ThemeListing` `manager.rs:79`, the theme list `hub.rs:3505-3545`, the root strip `hub.rs:4437`, the launch `hub.rs:5398-5510`, the end of a game `hub.rs:5941`, the end of a theme switch `hub.rs:5993`.
3. **Sound was rewritten by the 6a review.** The sound thread alone looks at the disk (`SoundChain::resolve`, `crates/lco-audio/src/chain.rs:152`: `.ogg` and `.wav` only; the music formats are `AUDIO_EXT`, line 53). `fold` is `audio_bridge.rs:60`, `theme_sound` 258 (the ten names only), the navigation rule `slot_for_nav` 93. So a silent slot cannot be skipped in `fold` on the UI thread: `flush` hands the noted names over by rank and the sound thread plays the first that has a sound.
4. **`FrameClock` exists** (`host.rs:30`, phase perf: first frame, longest gap, missed frames); `e2e.rs:405` writes the SEGMENT line from it. The histogram of plan 6.2 is added to both.
5. **`make check` also runs `scripts/third-party-crates.py --check`.** It takes the linked crates from `cargo tree` and skips every path inside the repository, and its page says "None of them is changed". Vendored crates would fall out of the list: the script, the page and `check-docs.py` (`check_crates`) get a table "In `vendor/`" (name, version, licence, changed by which patch or unchanged). This is contract vendor's.
6. **Causes of the lead's faults (lead 8), found by reading, not run:** (a) `themes/orbit/screens/theme-picker.slint`: the list is a `Rectangle { vertical-stretch: 1 }` in a layout with `alignment: start`; (b) `finish_apply_theme` (`hub.rs:5993`) copies every diagnostic, notes of level info too, into `Themes.diagnostics`, and the new look's page is built before the list says which theme is active; (c) a page change by B at the bottom of the stack (`Nav.go("home", "")` from a root) has the same depth, so `slot_for_nav` calls it "accept"; (d) `ProgressBar`'s fill has no `x` (`widgets-core.slint:309`), so Slint centres it; (e) the shared `Toggle` (`widgets-core.slint:275`) draws its knob in `text` on `accent-2`, and Flow (`look.slint:99-101`) and Silver Blades (`look.slint:156-167`) give both the same colour: the shared knob takes `text-on-accent` where the two are too near to be told apart (base's pixels stay).
7. **`state.db` needs no migration:** `kv_get` and `kv_set` exist (`crates/lco-state/src/store.rs:58-64`). `System.user-name` and `user-initial` exist and nobody fills them. `sdl3` 0.22.1 has the pad's power information (`joystick.rs:305`). One call of `xdg-open` exists (`main.rs:471`).
8. **Changes of who does what, so that no part waits for another:** the two rules of conformance that the starter needs (plan 4.6 2, end: 0.75 of the width for a name on route `game`, marks compared without case) are core's, not engine's; the hook in the rendering notifier that the figure needs is core's (a list of closures), not text sent to engine; the picture the app makes for a game without art is drawn in `crates/lco-ui/src/api/media.rs:59-107`, so reading `cover-from` and `cover-to` there is nav's; the headless backend is tool's (lead 2).
9. **No golden of the real app shows Settings** (`tests/golden/real-states.toml`), so the two new rows of 3.1 change no picture there; the mock's pictures of Settings have their own rows.

## 1 What you get, by request point

| Request point (shortened) | What nxe1 delivers | Proof (section 5) |
|---|---|---|
| "has to be 1:1 to the original, its not just dracula theme with an xbox 360 spin on it" | The look as data: 49 **tokens** that base's screens, the widgets, the confirm box and the covers without art read; a look that says three colours shows none of base's. `lco-theme check --inherited` proves it with marker pictures | `theme_tokens_no_base_leak` (the starter's 33 pictures), `look_no_base_palette` (the parked looks), `theme_inherited_marker` |
| The same: depth, doors, mirrors, fades | **Perspective, masks and reflections** in Slint (nine properties on every element; a patch of three crates, kept in the repo), a clock with fractions of a millisecond | `vendor_patch_draws_card`, `vendor_clock_has_fractions`, `kit_space_docs_scene` |
| The same: rows in depth, names, deals, doors, "feel" | The closed **motion law**, `DepthRow`, `Ladder`, deals and folds, timelines, pages that leave, texts placed by cap height: library parts a theme writes 60 to 120 lines with | `kit_spring_retarget`, `film_row_step_frames`, `kit_captext_metrics` |
| "recreate the xbox 360 nxe theme ... along with avatars as well" | **Figures:** our own grown-up character, your own `.glb` or `.vrm` in its place, several at once, choices in Settings; nothing is drawn, stepped or kept on the card when no figure is shown, when the console is idle or a game runs | `avatar_*`, `ui_avatar_bridge` |
| "people should be able to recreate these themes with ease using the app's api" | All of it is the public API 1.5: **channels** of panels from the app's data, pages of the theme's own, drop-in **slots** (fonts, pictures, sounds), prompt words, held buttons, launch and return, with an API reference and a short page for every new member; `lco-theme shot`, `film`, `compare`, `gradient` | `starter_compiles_and_conforms`, `film_*`, `theme_doc_examples_compile` |
| "this is an alternative ui for lutris" | Nothing Lutris does is built: channels are lists the console already has, the profile shows only what is known | `ui_channels_kinds`, `ui_profile_unknown_is_dash` |
| "smoothness of it, is what truly matters" | A channel of 5000 games reads the rows you see; the tile gets no dearer; a histogram of the frame times in the bench | `ui_channels_5000`, `kit_tile_cost`, `kit_row_faces`, `theme_frame_histogram` |
| Faults you can see in the installed 6a build (lead 8) | Orbit's Themes page lists the looks; no loader notes on a Themes page and the highlight on the look that was applied; B from a page of the main menu plays "back"; volume bars fill from the left; the switch shows its knob | `look_orbit_theme_list`, `ui_theme_notes_hidden`, `ui_theme_list_on_applied`, `ui_sound_back_from_menu_page`, `kit_progress_from_left`, `kit_toggle_knob_seen` |

**Not in nxe1** (lead 2): the theme itself (nxe2); the `dev` window's new keys and overlays, `eject`, `new --from`, the other five starters, the rewriting of the guide, `Carousel`, `BladeStack` and the proof of ease (phase feel). No new library feature, nothing dropped on 2026-11-26, no hooks for either. The parked looks change only where the shared fix changes them.

## 2 Reuse, and what is new

| Feature | Reused (how; licence) | New |
|---|---|---|
| Perspective, masks, reflections | take over: `nxe-prep/slint-3d/` (our patch of i-slint-core, -compiler, -renderer-skia 1.19.0, its scenes, docs text section 9, checker codes section 10). Slint is used under GPL-3.0-only, the patch is GPL-3.0-only; the two MadeWithSlint SVGs of the compiler (CC-BY-ND-4.0) stay unchanged | the drift test, `vendor-slint.sh`, the update note |
| The clock's fractions | take over: `nxe-prep/critic-build/clockfix/` (five lines on top of the patch) | its test |
| Motion law, rows, names, deals, pages, figure element, styles | take over: `nxe-fix/api-1.5/*.slint` (run and filmed there), `nxe-fix/rig`, `nxe-fix/scenes`, `nxe-fix/tools` as the source of the tests | goldens, fuzz and film tests in the project |
| Rows of 5000 | extend: `crates/lco-ui/src/api/lazy.rs`, `NavMath.window-*` (phase perf) | the `RowSlot` pattern (plan 2.1) |
| Tokens | extend: `WStyle`, `Params`, the palettes and variants of `theme.toml` | `tokens.rs` (plan 4.5 A) |
| Channels | call: the app's own lists, `Actions.invoke`, `Nav.go`, the menus. Nothing of the kind to take over: Pegasus gives a theme its collections and games, ES-DE its systems and game lists (audit 2.4) | `[[channel]]`, the host's side |
| Own pages, leaving pages | extend: the rule D51 of `nav.rs` and the Back stack | `Nav::place()` |
| Fonts by slot | call: `fontique` through slint 1.19.0's feature `unstable-fontique-012` (MIT or Apache-2.0) | the family name by file hash, once per run |
| Reading figures | vendored, unchanged: gltf, gltf-json, gltf-derive 1.4.1, glam 0.34.3 (MIT or Apache-2.0), byteorder 1.5.0 (Unlicense or MIT), inflections 1.1.1 (MIT), from the shallow clones in `third-party/ref`; only `src/`, `Cargo.toml` and the licence files. call: wgpu 30.0.2, bytemuck, image, toml, serde_json (in the lock file already) | nothing is fetched |
| Drawing figures | take over: `nxe-prep/avatar-proof/render` as moved into `early/lco-avatar` (our own code) | the bridge to the app |
| The character | take over: `early/figure` (our own Blender scripts and GLBs) | what `early/figure` has not finished |
| Sounds' rules | extend: `lco-audio`; `early/sounds` is nxe2's input and the test files of nav | own slot names, `<name>-layer` |
| `film`, `shot` | call: `i-slint-backend-testing` 1.19.0 with `renderer-skia` and a mock clock; take over the key, pointer and clock rules of `nxe-fix/rig`; `headless.rs` and `Shown` | the commands |
| `compare`, `gradient` | port to Rust: `nxe-fix/fidelity/probe.py`, `motion_rule.py` (our own), `nxe-memo`'s gradient table | the commands |
| API reference, guide pages | extend: `scripts/gen-theme-api-doc.py`; take over: the exact guide text of `api-audit.md` 6.7, corrected by plan 5.2 point 4 | the library parts in the reference; examples that are compiled by a test |

**Searched and not used:** pictures of the swing made beforehand, strips and a 3D pass of our own for panels (`slint-3d.md` 3); for the figure the crates of the table in `avatars.md` 6.1 (three-d, rend3, renderling, kiss3d, fyrox, bevy and others: OpenGL, archived, another wgpu version, or a whole engine with its own window) and, for its clips, Mesh2Motion and open-avatar-lib (our own clips instead); for pages, every NXE remake without a licence or under CC BY-NC-SA (numbers and ideas only, `prior-art.md`).

**Guardrail (plan 9):** no console logo, name, sound, font, picture or avatar item enters the repo; the reference frames and the measured tables stay in the sandbox; no test or golden holds a picture of the original. The check that can be made: `scripts/audit-assets.py` with its deny list, and `avatar_terms`.

## 3 Screens and API

### 3.1 Screens

No new route and no new layer. Three pages of the Settings form are new, as `Forms` rows, so base, the four parked looks and the probes draw them with the form screen they have and no look gets a new file: **Profile** (page `profile`: your name, your picture), **Figure** (page `avatar`: 17 choices, Random, Reset, Save, the files of your folder with name and credit, "Open the folder"), and the **settings page of a theme** (owner `theme:<id>`: its `[[param]]` rows that are not hidden, its channels, its slots, the motion scale; `Themes.open-params`, which does nothing today). Pages a theme declares in `[screens] pages` are its own; base and the looks of today declare none. Nothing else on any screen of a theme of API 1.0 to 1.4 changes but the repairs of 1 (plan 4.6 point 6).

### 3.2 Theme API 1.5: the exact text

The text of `nxe-fix/api-1.5/` is fixed (lead 3): a name, a type or a meaning changes only where it does not compile or cannot do what it must, with one line in `early/api-changes.md` (old, new, why, who). Additive: nothing is renamed or removed; no member of 1.4 changes its meaning.

| File | Goes into (contract api, but the last two rows) |
|---|---|
| `structs.txt`, `globals.txt` | `themes/lco/api.slint`: 4 structs before the line `// GLOBALS` (one field on each line); the globals `Tokens`, `Channels`, `Profile`, `Avatar` |
| `lco.txt`, `motion-global.txt`, `params.txt`, `nav.txt`, `themes-global.txt`, `input.txt` | the globals `Lco`, `Motion`, `Params`, `Nav`, `Themes`, `Input` |
| `motion.slint`, `shelf.slint`, `text.slint`, `page.slint`, `figure.slint`, `style.slint` | `themes/lco/` (`WStyle` and `WDefaults` move to `style.slint`; `widgets-core.slint` hands them on; the 35 defaults of `st` stay as they are until kit) |
| `schema-additions.json` | `docs/themes/theme.schema.json` |
| `theme-example.toml` | the parser's test file (contract core) |
| `starter-depth/` | `themes/_starter-depth` (contract core; afterwards tool's) |

In numbers: 100 `in` and 8 `out` properties, 12 callbacks, 8 pure callbacks, 5 functions. The bump and the 14 tests that turn red, each made green by adding what it asks for: plan 4.8, with the line numbers of section 0.

### 3.3 The wishes (`early/api-wishes.md`): what I recommend; contract api decides each and says so in its record

| Wish | Recommendation |
|---|---|
| 1 a silent slot must not swallow the others | take, part nav, on the sound thread (0, item 3); test `ui_sound_silent_slot` |
| 2 several files for one slot in turn | no new member: three `[[slot]]` rows and a counter in the theme do it. If a user's own file must replace all three: `fallback` may name another slot (`"slot:channel"`) |
| 3 `<name>-layer` by the layers open before the press; `error` stays `error` | take (it is what plan 4.5 F means); part nav. The closing tone after A in a dialog: not now |
| 4 open the output at the first input | not now: 6a's `audio_lazy_open_and_close` says a stream never opens before a sound; the delay is measured first (T-47) |
| 5 own slot names and formats | take, part nav: every `[[slot]] kind = "sound"` and `<name>-layer` pass `theme_sound`; a user's `.mp3` and `.flac` are found for UI sounds too |
| `CapText.text-width` (in `early/theme/lib/lco/text.slint`, not in the list yet) | take: one `out property <length>` |

### 3.4 What the host does (plan 4.5), by owner

| Rule | Owner | Test ids |
|---|---|---|
| A tokens: resolve and push (core); confirm box, `no-tokens`, palettes (engine); covers without art (nav) | core, engine, nav | `theme_tokens_resolve`; `theme_tokens_chain`, `theme_no_tokens_warns`, `theme_palette_rule`; `ui_cover_from_tokens` |
| B lists, C channels, O where the app decides, H settings page of a theme and the pages Profile and Figure | data (words and limits of `[[channel]]`: engine) | `ui_channels_*`, `ui_profile_*`, `ui_theme_settings_page`, `theme_channels_parse` |
| D leaving pages, E own pages (`Nav::place()`: core) | nav | `ui_nav_*`, `ui_nav_place` |
| F fonts and slots (files, families, fallbacks: engine; callbacks, folder, sounds: nav), G hints (file: engine; rows: nav) | engine, nav | `theme_slots_fallback`, `theme_font_swapped`, `theme_hints_rule`, `ui_slots_answered`, `ui_sound_names_layer` |
| I overlay (false until phase 11) | engine | `theme_conformance_finds` |
| J figures | avatar | `avatar_ticks_stop`, `avatar_places`, `ui_avatar_bridge` |
| K held buttons, pad battery, L pace, N start, Q launch and return, P what a theme may do alone, R theme list (fields: engine) | nav | `ui_input_down`, `ui_repeat_and_toast_times`, `ui_starting`, `ui_launch_page`, `ui_after_game_home`, `ui_theme_press_gate`, `ui_theme_list_filled`, `theme_listing_fields` |
| M `Ambient` | kit | `kit_ambient_stops` |

### 3.5 The tool (part tool)

`lco-theme shot <id> --state <route, layer or own page> --size WxH -o a.png`, `film <id> --state S --keys "Right*3" --ms 1500 --hz 60|144|240 -o frames/ [--list names]`, `compare <id> --ref <folder>` (differences in numbers with a picture; never needs a picture of the repo), `gradient table.txt -o sky.png` (undithered unless `--dither`), `--data file.toml` for all of them and for `dev` (channels, games, fields, forms, actions, toasts, texts for the mock), `check --inherited` (plan 4.6 4), the `space-*` codes of plan 4.7 (`space-flat` is dropped), `unknown-key`, `no-tokens`, and a last line of `check` that is never "ok" when a screen fell back. Plan 5.2 points 2, 3 and the messages of point 1; the rest of 5.1 and 5.2 is phase feel's.

## 4 Data, storage and safety

| What | Where | Who writes, how |
|---|---|---|
| A theme's channels as the user changed them (name, shown, order, added, the start channel), the own page `first` shown once | `state.db`, `kv`, one JSON value per theme id (`theme.channels:<id>`), at most 64 KB | data, 2 s after a change, at a switch and at the exit, in a `bg` closure; a value that cannot be read is kept as it is and the theme's own list is shown, with one log line |
| Your name for the profile; which figure is used | `state.db`, `kv` (`profile.name`, `avatar.figure`) | data; avatar, in `bg` closures |
| The built-in figure's choices | `~/.local/share/lutris-console/avatars/look.toml`, the one before in `look-before.toml` (one Undo) | avatar: written beside and renamed, only after a press of the user's (P); an unreadable file is never overwritten, the defaults are shown and a message says so |
| Your own files: `avatars/*.glb, *.vrm, picture.png, picture.jpg, picture.webp`; `user-assets/<theme id>/` (`<slot>.ttf, .otf, .png, .jpg, .webp`, `sounds/`, `music/`) | the user's folder | nobody: read only, confined to the folder (no symlink out, no `..`), off the UI thread, no file name in a log |

* **Backups and migrations:** no schema change; `state.db` has its daily and migration copies. Nothing of Lutris, Steam or any store is read or written anew. Tests use the fixture with its marker.
* **Limits** (plan 2.6, 4.5 F): a figure file 96 MB, 200,000 triangles, 256 joints, 64 textures, 4096 px, 256 MB decoded, 200 clips, read on a worker in `catch_unwind` with a 20 s watchdog, no external URI; a font 8 MB, 4 a theme; a preview 4 MB inside the theme's folder; a picture as `images.rs` says; a sound at most 5 s. Over a limit: one plain sentence, and what was in use stays.
* **What a theme may do alone** is plan 4.5 P. Themes of others still run no code beyond Slint.
* **Network, keys, logins:** none. No download: the figure crates come from the shallow clones, wgpu and the rest from the local registry, offline.
* **The UI thread** reads and writes no file and no database (`lint_ui_no_db` stays green); a focus move does no work that grows with the library.
* **Figures and the card:** plan 4.5 J and 2.6. Nothing is submitted, stepped or kept while no place is asked for, on `Motion.idle`, while a game runs, or when the window is hidden.
* **Licences:** 2; every vendored crate keeps its licence files, `docs/third-party.md` names them, the patch lies beside them, each has a test that fails without it and `vendor/README.md` says how to take a new release.

## 5 Tests

Gate steps: `check` (cargo tests; proof `test <name> ... ok` in `check.log`), `e2e-phasenxe1` (after `e2e-phase6a`: `tests/e2e/phasenxe1.sh`, one script per id in `tests/e2e/phasenxe1/`, `PASS <id>`), `check-slow` (`tests/avatar/slow.sh`, called by `check-slow-suites`; `PASS <id>`; the gate requires these ids only when `check-slow.log` exists). The word in brackets is the owner. An id is required once its owner's record is in the tree (`docs/phasenxe1/contract-<owner>.md` for vendor, api and core, else `docs/phasenxe1/<owner>.md`: phase perf's rule in `ids.py`). Its merge name in `owners.txt` is `nxe1-<owner>`. How a test fails in full: plan 6.1 to 6.6, 4.6 point 5; the cell says it short. `theme_no_look_id_in_rust` (6a) also refuses `"nxe"`. No test is `#[ignore]`d. Every test that shows a window holds it through `Shown`.

| Id | Where (owner) | Fails when | Step |
|---|---|---|---|
| `vendor_is_patch_of_release` | lco-themes (vendor) | one byte of a vendored Slint file, with the patch taken out again in a temporary folder, differs from the released file's SHA-256 (a list in the repo, no network, no `~/.cargo`), or a file is missing or new | check |
| `vendor_patch_draws_card` | lco-themes (vendor) | a card turned by 30 degrees, masked and mirrored, does not compile, its corners, mask and mirror are not where the formula puts them, or a click inside it arrives elsewhere | check |
| `vendor_clock_has_fractions` | lco-themes (vendor) | on the real clock 50 readings of `animation-tick()` are all whole milliseconds | check |
| `vendor_figure_crates_sums` | lco-themes (vendor) | a byte of gltf, gltf-json, gltf-derive, glam, byteorder or inflections differs from the list, or a licence file is missing | check |
| `theme_bump` | lco-themes (api) | `API_MINOR`, `Lco.api-minor`, line 1 of `api.slint`, the guide and the schema do not all say 1.5, `members-1.4.txt` is not the whole surface of 1.4, or a member of it is gone | check |
| `theme_api15_golden` | lco-themes (api) | `_golden-api15` does not load or does not read every new member, or a 1.5 theme loads on minor 4 | check |
| `theme_tokens_resolve` | lco-themes (core) | one of the 49 values is not what the chain, variant, palette and user say, a theme of 1.0 to 1.4 or a standalone one does not get `WDefaults.dracula`'s numbers, or a rig shows a theme without pushing them | check |
| `kit_tokens_base_unchanged` | lco-themes (core) | one of base's 24 pictures differs from `tests/golden/nxe1-base.sha256` | check |
| `theme_manifest_15` | lco-themes (core) | `theme-example.toml` does not parse to the values it names, or one of its tables with a wrong type or a value out of range gives no warning or is taken | check |
| `ui_nav_place` | lco-ui (core) | an own page's place is not `home/<page>`, another page's is not its route, or one of the five places that ask does not use it | check |
| `theme_tokens_chain` | lco-themes (engine) | a 1.5 child of a token parent gets a value of base's palette (in its tokens or its confirm box), or a parent's lengths are not counted by the parent's own design height | check |
| `theme_unknown_key` | lco-themes (engine) | a misspelt key of `theme.toml` gives no `unknown-key` with the nearest name | check |
| `theme_channels_parse` | lco-themes (engine) | an item word, a limit or the kind of a channel is read wrong, or 5000 declared panels read a row | check |
| `theme_slots_fallback` | lco-themes (engine) | a missing or broken font, one of 9 MB or a fifth one gives no message or no fallback | check |
| `theme_font_swapped` | lco-themes (engine) | a font file replaced while the app runs is not drawn, or 20 loads register one file twice | check |
| `theme_hints_rule` | lco-themes (engine) | a hint on a key without a use is kept, or an own page has rows that are not its own | check |
| `theme_space_rules` | lco-themes (engine) | the good line of one of the `space-*` codes is reported or the bad one is not | check |
| `theme_inherited_marker` | lco-themes (engine) | a look with one leaked place passes `--inherited`, or one without fails | check |
| `theme_no_tokens_warns` | lco-themes (engine) | a 1.5 theme without `[tokens]` gets no `no-tokens`, or a 1.4 theme gets one | check |
| `theme_palette_rule` | lco-themes (engine) | a theme with `[tokens]` or palettes of its own lists base's palettes | check |
| `theme_own_globals` | lco-themes (engine) | a 1.4 theme with its own `global Tokens` stops loading, or a 1.5 theme with one loads | check |
| `theme_conformance_finds` | lco-themes (engine) | one of five broken starters passes: B dead on the Library as a root, a dead own page, text made small by a transform, a name too wide, a dead overlay | check |
| `theme_hostile` | lco-themes (engine) | `_test-hostile` (every new callback on a timer, NaN, infinity, 100,000 px) makes the loader or the mock fail, hang or grow | check |
| `theme_listing_fields` | lco-themes (engine) | author, summary or licence are not read, or a preview outside the folder, through a link, of 5 MB or missing is taken or stops the theme from loading | check |
| `theme_frame_histogram` | lco-themes (engine) | median, 95 %, 99 % or longest of a made-up row of frame times is wrong, or a mark does not start anew | check |
| `kit_widget_default_is_style` | lco-ui (kit) | a widget without `st` shows a palette value of base in a theme with tokens | check |
| `kit_widget_defaults_neutral` | lco-ui (kit) | a widget without `st` has a colour of `WDefaults.dracula` in a 1.5 theme, or not all of its 1.4 look in a 1.4 theme | check |
| `kit_old_themes_look_same` | lco-ui (kit) | `_golden-api14-tokens` (own `global Tokens`) or `_golden-api14-nost` (widgets without `st`) draws one pixel that 1.4 did not draw | check |
| `kit_tile_cost` | lco-ui (kit) | 40 tiles cost over 5 % more than 40 copies of 1.4's tile (medians of 50 alternating runs in one program, three tries) | check |
| `kit_row_faces` | lco-ui (kit) | with 5000 items and a held key a face is worked out again that does not come into view | check |
| `kit_spring_retarget` | lco-ui (kit) | a new goal in the middle of a move loses the speed (the limits of `row-run` in motion.toml) | check |
| `kit_drive_never_past` | lco-ui (kit) | in 2,000 random runs the law passes its goal, goes backwards, or `jump` starts a leg | check |
| `kit_motion_scale` | lco-ui (kit) | scale 2 is not half the speed, or 0 does not jump | check |
| `kit_deal_and_fold` | lco-ui (kit) | the depths of `deal-out` and `fold` are off, the gaps are not summed, or 14 panels at 21:9 are not drawn | check |
| `kit_row_keeps_place` | lco-ui (kit) | a count of 6, then 0, then 6, or a shorter list, moves the row | check |
| `kit_captext_metrics` | lco-ui (kit) | cap height or baseline are off by over 0.5 px for one of six families at three sizes | check |
| `kit_ladder` | lco-ui (kit) | 5000 names build more than 6 slots, or a count of 0 or 1, a shorter list or a jump from outside misplaces a name | check |
| `kit_ambient_stops` | lco-ui (kit) | something changes on idle or under reduced motion, or strength is not 0 within a second | check |
| `kit_page_keys` | lco-ui (kit) | one line of "Keys of Page" (plan 4.3) is not so, by key or by pad, with an inner list, a text box, a layer, a leaving page or a root that is not Home | check |
| `kit_space_docs_scene` | lco-ui (kit) | the docs scene of perspective, masks and reflections differs from its picture | check |
| `kit_progress_from_left` | lco-ui (kit) | a bar's fill does not begin at its left edge (fault d) | check |
| `kit_toggle_knob_seen` | lco-ui (kit) | the knob of a switch that is on cannot be told from its track in base, Flow or Silver Blades (fault e) | check |
| `kit_grouped_ring_whole` | lco-ui (kit) | the focus ring of the first tile of a grouped list is cut (D23, 6a's M5-o1) | check |
| `kit_page_leaves_base` | lco-themes (kit) | in a look without a `theme.slint` the old page is not drawn while `Nav.leaving` names it, or an own page is drawn under Home | check |
| `theme_tokens_no_base_leak` | lco-themes (kit) | one of `_starter-depth`'s 33 pictures holds one of base's 22 palette values or a marker pixel; run again with one token wired to the old constant it must fail | check |
| `look_no_base_palette` | lco-themes (kit) | a picture of a parked look holds one of the 22 values (Orbit's and Flow's own dark shades are allowed by name) | check |
| `look_orbit_theme_list` | lco-themes (kit) | Orbit's Themes page shows no row of the list (fault a) | check |
| `ui_nav_leaving` | lco-ui (nav) | the old page is not named for `leave_ms`, gets keys, leaves under reduced motion, or a second change does not end the first | check |
| `ui_nav_own_page` | lco-ui (nav) | open, back, recall, hints, a theme switch or Home's place are wrong, or the route is not `home` | check |
| `ui_nav_library_back` | lco-ui (nav) | B on the Library as a root does not end on Home in base and the four looks | check |
| `ui_input_down` | lco-ui (nav) | `Input.down` is not the last button that is still down, or stays after a release or a lost focus; the pad battery is not -1 when unknown | check |
| `ui_repeat_and_toast_times` | lco-ui (nav) | `[input]` or `toast_ms` do not count, outlive a theme switch, or shorten an error | check |
| `ui_starting` | lco-ui (nav) | `Lco.starting` comes after a theme switch, a reload or under reduced motion, not at a start or after a game, or outlives the first key | check |
| `ui_launch_page` | lco-ui (nav) | with or without `[launch] page`: start, slow start, failure, cancel or end leave the wrong page, or `Session.splash` has made-up or old data | check |
| `ui_after_game_home` | lco-ui (nav) | with `after_game = "home"` the console does not stand on the start channel's first panel, without it not where it was | check |
| `ui_theme_press_gate` | lco-ui (nav) | choose, more-presets, open-user-folder, activate or options work without a press, or twice in a second; a figure of the user's is replaced without the question | check |
| `ui_theme_list_filled` | lco-ui (nav) | author, summary, licence or picture are missing, a picture is decoded on the UI thread, or is kept when the page has gone | check |
| `ui_theme_notes_hidden` | lco-ui (nav) | a note of level info stands in `Themes.diagnostics` after a switch (fault b) | check |
| `ui_theme_list_on_applied` | lco-ui (nav) | in base or a look the highlight of the Themes page is not on the look that was applied (fault b) | check |
| `ui_params_typed` | lco-ui (nav) | `Params.color, num, flag, text` do not follow the value, the variant or `revision` | check |
| `ui_cover_from_tokens` | lco-ui (nav) | the picture of a game without art does not take `cover-from` and `cover-to` in a look that says them, or changes in one that does not | check |
| `ui_slots_answered` | lco-ui (nav) | `Lco.has`, `asset-source`, `font` or `Themes.slots` say something else than the folder holds | check |
| `ui_sound_names_layer` | lco-ui (nav) | an own slot name or `<name>-layer` is not played, the layers are counted after the press, `error` becomes `error-layer`, or a user's `.mp3` or `.flac` is not found | check |
| `ui_sound_silent_slot` | lco-ui (nav) | a slot without a sound swallows the sound of the press | check |
| `ui_sound_back_from_menu_page` | lco-ui (nav) | B on a page that was opened from the main menu plays another slot than back (fault c) | check |
| `e2e_nxe1_pages` | script (nav) | in a look with own pages, `leave_ms` and hints: open, B, theme switch, B on the Library | e2e-phasenxe1 |
| `e2e_nxe1_launch` | script (nav) | a fixture game: start, failure, cancel, end, return, with `[launch] page` and `after_game = "home"` | e2e-phasenxe1 |
| `e2e_nxe1_input` | script (nav) | a held key or button, the repeat pace, the toast's time, lost focus | e2e-phasenxe1 |
| `e2e_nxe1_gate` | script (nav) | `_test-hostile` runs for a while and something was chosen, opened or started, or memory grew | e2e-phasenxe1 |
| `e2e_nxe1_themes` | script (nav) | the Themes page: list, pictures, notes, highlight, `open-params` | e2e-phasenxe1 |
| `e2e_nxe1_sounds` | script (nav) | the fake sink's log: own names, layers, the silent slot, B from a page of the main menu | e2e-phasenxe1 |
| `ui_channels_5000` | lco-ui (data) | a channel of 5000 reads a row when it is set, more than 10 for the first picture, or more than 4 for a step at 240 Hz | check |
| `ui_channels_user_changes` | lco-ui (data) | rename, hide, move or an added category do not survive a restart, or `fixed` can be changed | check |
| `ui_channels_empty` | lco-ui (data) | an empty reason is wrong, or the place is lost while a list is empty | check |
| `ui_channels_front_selects` | lco-ui (data) | `front` or `select(c, i)`, `(c, 0)`, `(c, -1)` do not set `Library.selected`, the art and the remembered place | check |
| `ui_channels_activate` | lco-ui (data) | an item kind does another thing than plan 4.5 C says, or `options` opens no menu | check |
| `ui_channels_sub` | lco-ui (data) | categories or sources do not open as the second level, B does not return to the panel, or without a page `group` the list does not open | check |
| `ui_channels_kinds` | lco-ui (data) | one of the eleven kinds of items or five kinds of channels is wrong, or a row is made up | check |
| `ui_profile_unknown_is_dash` | lco-ui (data) | an unknown fact is 0 and not state unknown, or a Steam game's playtime comes from Lutris | check |
| `ui_profile_settings_pages` | lco-ui (data) | Profile or Figure are missing in Settings, or base or one of the four looks does not draw one of the two pages | check |
| `ui_theme_settings_page` | lco-ui (data) | a param, channel or slot row is missing or hidden ones show, a value is not kept, or `has-params` is wrong | check |
| `e2e_nxe1_channels` | script (data) | channels of the 5000-game fixture: step, front, activate, options, rename, hide, restart | e2e-phasenxe1 |
| `avatar_fuzz` | lco-avatar (avatar) | one of 400 damaged files panics out of the worker, hangs over 2 s or has none of the three outcomes | check |
| `avatar_limits` | lco-avatar (avatar) | a file just over a limit is taken, or one just under is refused | check |
| `avatar_planner_deterministic` | lco-avatar (avatar) | the same seed gives another row of clips in 10 minutes, a clip comes twice in a row, or no long one in three | check |
| `avatar_ticks_stop` | lco-avatar (avatar) | with a fake clock and renderer something is asked for after three ticks while a place is hidden, gone or covered, or with two windows | check |
| `avatar_places` | lco-avatar (avatar) | of 13 places not three run at 60, nine at 15 and one is a still; NaN, 0 or 100,000 px is not clamped; a place is kept after three ticks | check |
| `avatar_outline` | lco-avatar (avatar) | without a choice, while loading or with a broken file no dark outline is drawn | check |
| `avatar_height_ignores_hair` | lco-avatar (avatar) | hair changes the body's height | check |
| `avatar_retarget_clip` | lco-avatar (avatar) | a clip on another skeleton misses its poses | check |
| `avatar_default_files` | lco-avatar (avatar) | a shipped GLB's SHA-256 is not the recorded one | check |
| `avatar_presets_freed` | lco-avatar (avatar) | pictures of presets stay after their page has gone | check |
| `avatar_frame_fits` | lco-avatar (avatar) | a clip of the default figure touches the picture's border at fill 0.68 and aspect 0.44 | check |
| `avatar_proportions` | lco-avatar (avatar) | crotch .63 +-.02, fingertips .71 +-.02, head .27 to .30 of the height do not hold | check |
| `avatar_terms` | lco-avatar (avatar) | a file name or a text of the crate names a console or its maker | check |
| `ui_avatar_bridge` | lco-ui (avatar) | a place gets no new picture per tick, `Avatar.tick` moves without a place, on idle, in a game or in a preview, or the form's rows and the file choice do not reach the figure | check |
| `e2e_nxe1_figure` | script (avatar) | Settings, Figure: a choice is not drawn, Save does not survive a restart, a broken own file gives no plain message, or a tick is counted while the console is idle | e2e-phasenxe1 |
| `avatar_fuzz_slow` | script (avatar) | the same with 4,000 files | check-slow |
| `avatar_gate_stops` | script (avatar) | wgpu counts a submit or a buffer with no place, on idle, in a game or hidden, or the card's memory is not given back after 1 s | check-slow |
| `avatar_still_matches` | script (avatar) | the software still and the card's picture differ by 3 levels or more on average | check-slow |
| `film_row_step_frames` | lco-themes (tool) | the film of the demo row at 60, 144 and 240 Hz is not `row-step` of motion.toml by the rule of plan 7.3 | check |
| `film_is_repeatable` | lco-themes (tool) | two runs give different bytes | check |
| `film_shot_state` | lco-themes (tool) | a route, layer or own page at a size is not drawn, or an unknown state or a bad size does not end with a message and exit 2 | check |
| `film_compare_finds` | lco-themes (tool) | a flat colour off by 12, an edge off by 4 px or a missing picture is not reported, or an equal pair is | check |
| `film_data_file` | lco-themes (tool) | a channel, game, field, form, action, toast or text of `--data` is not in the picture's state, or a bad file has no line number | check |
| `gradient_rebuild_error` | lco-themes (tool) | the PNG differs from its table by over 2 levels | check |
| `starter_compiles_and_conforms` | lco-themes (tool) | `_starter-depth` does not compile, has a warning or fails conformance | check |
| `theme_check_last_line_never_ok` | lco-themes (tool) | a screen that does not compile or a missing picture ends in "ok" | check |
| `theme_help_has_examples` | lco-themes (tool) | a command of 3.5 has no example in `--help` | check |
| `theme_doc_names_every_library_part` | lco-themes (tool) | a component, function or struct of `themes/lco` is missing in the API reference (the generator's own test gets the list of names) | check |
| `theme_doc_examples_compile` | lco-themes (tool) | an example of the new guide pages does not compile with the shipped library | check |

## 6 Done when

1. Every id of section 5 passes; `make check-all` is green (SLOW=1 once), and no test of 1.0 to 1.4 was loosened.
2. A look that says `[tokens] background, text, accent` and nothing else shows none of base's palette values on any of the 33 screens (the starter and the four parked looks in a test), and `lco-theme check --inherited` names every inherited place.
3. The goldens of API 1.0 to 1.4 load and draw as before. Base's 24 pictures are the same bytes after core; after kit's style change only the pictures plan 4.6 point 6 names differ, by its limits, and the list is in the commit. The pictures of the parked looks that the shared fix changes were looked at and are listed.
4. `_starter-depth` runs in the hidden session (the row in depth, the names, a held key), and a test look with a page that leaves and a figure; with the numbers of plan 8 for what exists in nxe1 (rows with 40 and 5000 games, names, rest, idle) from the histogram, in the record; base's and Silver Blades' frame bench before and after, no bound broken; idle at most 0.2 % of a core with the figure on screen.
5. A figure of ours that reads as a grown-up (the show folder has its pictures) and a file of the user's kind (the VRM sample, the fuzzed ones) work or are refused with one sentence. Nothing of it costs anything when not shown.
6. The five faults of lead 8 are gone, each with its test.
7. The API reference holds every library part; each new member has a short, correct page whose examples compile; `README.md`, `docs/api.md` and the schema say 1.5.
8. The safety review has read everything that takes a file from the user's folders (fonts, figures, sounds, pictures, `theme.toml`) and plan 4.5 P; no finding of high or medium is open.
9. Nothing in the repo is a console's; `audit-assets` and `avatar_terms` are green; `theme_no_look_id_in_rust` knows `nxe`.

## 7 Defaults, questions and live tests

Defaults chosen (each also in the record of the part that builds it):

* **D-1 Patched Slint** in the repo, about 8.6 MB, and the figure's crates, about 6.8 MB (Q-90). Fallback if contract vendor is red: plan 13, first two rows.
* **D-2 The figure** is a grown-up of our own (Q-91); the work does not wait for the answer (lead 1).
* **D-3 The parked looks** change by at most 0.7 % of a picture (Q-92).
* **D-4 Away:** figures, `Ambient` and everything that never stops come to rest within a second (Q-93).
* **D-5 After a game** a look that says nothing stays where it was (Q-94).
* **D-6 Your name and picture:** Settings, else the account's real name; your file, else the figure's head, else the account's picture (`~/.face`, `~/.face.icon`, AccountsService's icon file), else none; files only, no D-Bus (Q-95).
* **D-7 What a theme may do alone:** plan 4.5 P, a press first and once a second; it asks before it replaces a figure you made (Q-96).
* **D-8 Conformance:** the new rules (own pages, overlay, B on a root that is not Home, the drawn height of a text) count for `api = "1.5"`, which base says from core on; a theme of 1.0 to 1.4, the parked looks among them, is measured as today.
* **D-9 Settings of channels** lie in `kv` of `state.db`, not in `ThemeStore` (a theme can write that itself and it holds 4 KB).
* **D-10 The mock draws a still** of the default figure by the software path: `lco-themes` depends on `lco-avatar` without its card feature, so `shot` and `film` show a figure.
* **D-11 GPL-3.0-only:** the project is so already; the patch and the vendored Slint make it a must (recorded under Q-90).
* **D-12 The page Figure** has rows and no picture in base and the parked looks, as plan 4.5 H says; NXE's editor draws the figure (nxe2; Q-97).

Added to `docs/final-round.md`: questions Q-90 to Q-97, live tests T-45 to T-48. The other five questions of plan 11 (name, sounds, held direction, facts line, guide tabs) are nxe2's.

## 8 Parts and merge order

### 8.0 The three contract steps (one agent each, on `phasenxe1`, one after another)

Record: `docs/phasenxe1/contract-<key>.md`. Each ends with `make JOBS=6 check` green under the memory cap. A step that is red beyond repair takes the fallback of plan 13 and says so.

**vendor** (plan 6.0 1, 2; 2.1; 4.7; 9.2; `slint-3d.md` 5, 11, 13): `vendor/slint/{i-slint-core,i-slint-compiler,i-slint-renderer-skia}`, `vendor/slint.patch`, `vendor/slint.sha256`, `scripts/vendor-slint.sh`, `vendor/{gltf,gltf-json,gltf-derive,glam,byteorder,inflections}` with `vendor/figure-crates.sha256` and `scripts/vendor-figure.py` (from `early/lco-avatar`), `vendor/README.md` (what lies there, licences, how to take a new release); `[patch.crates-io]`, `exclude = ["vendor"]`, the workspace lines of `early/lco-avatar/Cargo.toml`, Cargo.lock offline; `renderer-skia`, `softbuffer`, `wayland`, `unstable-fontique-012`; a Skia mode of `headless.rs`; `crates/lco-themes/tests/nxe1_vendor.rs`; the licence pages of 0, item 5; `check-docs` and the other repo scanners skip `vendor/` where they must; the goldens and the frame bench before and after.
**api** (plan 4.1 to 4.4, 4.8; 6.0 3): the files of 3.2 with their whole Rust side and empty answers; the wishes of 3.3 decided; `members-1.4.txt`, `_golden-api15`; the generator with the library parts. Nothing does anything yet.
**core** (plan 6.0 4 to 7; 4.4; 4.5 A, E; 4.6 3): tokens whole (`base/theme.toml` says `api = "1.5"` and its Dracula table as `[tokens]`); the manifest structs and their parser; the two conformance rules of 0, item 8; `themes/_starter-depth`; the seams below; the gate's files: prefixes `kit avatar film gradient vendor starter motion figure fonts nxe assets`, `NXE_STEPS`, `--specnxe1` with the records' folder, the merges `nxe1-vendor nxe1-api nxe1-core nxe1-engine nxe1-kit nxe1-nav nxe1-data nxe1-avatar nxe1-tool` in `ORDER` (`test_ids.py`, `run_id.py`), the rows of `owners.txt` for every id of section 5, the e2e folder rule and `avatar_*` scripts in `script_has` and `run_id.py`, step `e2e-phasenxe1` in `check-all.sh`, the Makefile and `step_files.txt` with its runner `tests/e2e/phasenxe1.sh` (6a's, pointed at the new folder; no partial gate, as 6a), `tests/avatar/slow.sh` in `check-slow-suites`, `"nxe"` in `theme_no_look_id_in_rust`; PLAN.md and README.md lines.

| Seam that core leaves (signatures in its record) | File (owner after core) | Filled by | Used by |
|---|---|---|---|
| tokens: resolve, push (one helper for the hub and every rig) | `lco-themes/src/tokens.rs` (engine) | core, whole | all |
| `[motion] [screens] [launch] [avatar] [[channel]] [[tip]] [[slot]] [hints] [input] design.width complete` as structs | `manifest.rs` (engine) | core, whole | nav, data, avatar |
| words and limits of channels, the default four | `lco-themes/src/channels.rs` (engine) | engine | data |
| slots: list, file, source, font family | `lco-themes/src/slots.rs` (engine) | engine | nav, data |
| hint rows by place and zone | `lco-themes/src/hints_file.rs` (engine) | engine | nav |
| the mock's data from a file | `lco-themes/src/data_file.rs` (engine) | engine | tool |
| the report of `--inherited` | `lco-themes/src/inherited.rs` (engine) | engine | tool |
| histogram of `FrameClock`, its four numbers in the SEGMENT line of `e2e.rs` | `host.rs` (engine) | engine | tool's report |
| hook list in the rendering notifier (setup, before, after, teardown) | `host.rs` (engine) | core, whole | avatar |
| film, compare, gradient: empty modules | `lco-themes/src/{film,compare,gradient}.rs` (tool) | tool | tool |
| `select, front, activate, options, changed, page rows`, called by `hub.rs` | `lco-ui/src/api/{channels,profile,theme_page}.rs` (data) | data | nav's hub |
| `frame_of, react, turn, look, choose, asks_before, more, presets, own, portrait, rows, set`; `attach(host)` called by `app.rs` | `lco-ui/src/avatar_host.rs` (avatar) | avatar | nav's hub, data |
| `Nav::place()` in its five places; the Settings rows Profile and Figure | `nav.rs`, `hub.rs`, `hints.rs`, `snapshot.rs` (nav) | core, whole | nav, data |
| one empty test file per part | `lco-themes/tests/nxe1_{engine,tool}.rs`, `lco-ui/src/api/nxe1_kit_tests.rs`, `lco-ui/src/hub_tests_nxe1_{nav,data}.rs`, `lco-ui/src/avatar_host_tests.rs`, `tests/avatar/slow.sh` | the part | |

`crates/lco-avatar` (from `early/lco-avatar`: Cargo.toml with the card behind a feature, `lib.rs` with the types the bridge needs, `available: false`) is put in by core; avatar fills it. **After core nobody owns** (the merge agent applies exact text, which a part writes under "Exact text for the merge" in its record): Makefile, Cargo.toml, Cargo.lock, the other crates' `Cargo.toml`, `tests/gate/`, `tests/lint/`, `tests/check-all.sh`, `tests/run-id.sh`, PLAN.md, README.md, `docs/final-round.md`, `crates/lco-core`, `crates/lco-desktop`, `crates/lco-ext`, `crates/lco-base`, `crates/lco-rules`, `helper/`, `packaging/`, this spec, and every file that no part names.

### 8.1 Rules for every part

Branch `phasenxe1-<part>`, worktree `.worktrees/pnxe1-<part>`, record `docs/phasenxe1/<part>.md` with "Self-check", tests and how each failed first, defaults, open items, "Exact text for the merge". Start from the head start (early/, read `status.md` again), check it, take it over, finish it, connect it to real data. One heavy command at a time under `tools/capped.sh` (14 GB for one test program), GPU work through `tools/gpu.sh`; run only your own tests while you build, the whole suite of your row at the end. A measured number a test needs (a curve of `motion.toml`, a limit) is written into the test as numbers; no picture and no table of the original comes into the repo. No part needs another part to be green: where something is not there yet, the seam's empty answer stands. At most three pictures of our own work go into the show folder. Frame cost: a part that changes a widget, a model path or the host records base's frame bench.

### 8.2 engine (`crates/lco-themes`)

**Owns** `crates/lco-themes/src/**` except tool's files (8.7); `docs/themes/theme.schema.json`; `crates/lco-themes/tests/**` except kit's (`theme_base.rs`, `themekit_p4.rs`, `looks.rs`, `look_*.rs`) and tool's (`nxe1_tool.rs`, `nxe1_vendor.rs`); `themes/_test-hostile`, `themes/_probe-*`.
**Builds** plan 6.2 with 4.5 A, F, G, I, R, 4.6 points 3 and 4, 4.7 (codes of `slint-3d.md` 10), 5.2 point 1's `unknown-key`; the mock (channels with all eleven kinds and a second level, profile, the figure's still, `ThemeStore`, `recall`, states for the 21 routes, 12 layers and declared pages, the data file); conformance as 6.2 says with D-8; the histogram (H1). Takes over the checks of `nxe-fix/tools` where they fit.
The confirm box takes its colours from the tokens here (`manifest.rs` `ConfirmStyle`); the covers are nav's.
**Done** when its ids pass, no golden of 1.0 to 1.4 changes, the safe screen depends on no token, and the conformance run of base takes at most 10 % longer than today (plan 8, the gate's own row).

### 8.3 kit (library and base, Slint)

**Owns** `themes/lco/**`, `themes/base/**`, `themes/_golden-api*` (1.0 to 1.5 and the two new 1.4 ones), `themes/_test-widgets`, `themes/{flow,handheld,orbit,silver-blades}/**` (only what the style change forces, and faults a and e), `crates/lco-ui/src/api/{widget_tests,drawn_tests,geometry_tests,golden_members,theme_fix_tests,nxe1_kit_tests}.rs`, `crates/lco-ui/examples/**`, `crates/lco-themes/tests/{theme_base,themekit_p4,looks}.rs` and `look_*.rs`, `tests/golden/**`.
**Builds** plan 6.1 with 4.3, 4.5 M, 4.6 points 1, 2, 6 (D1 to D12, D14, D15, D23 of `api-audit.md` 1.3; base's root) and lead 8 a, d, e. The library files come from `nxe-fix/api-1.5/`, their tests from `nxe-fix/scenes`, `tools` and `logs`. Not: `Carousel`, `BladeStack`, the 38 English texts of D13. A list fills the style once; tiles take plain values.
**Done** when its ids pass, base's pictures are as 6 says, every picture it blessed again was looked at and is listed, and each library part has a 20-line example that compiles (tool puts it into the guide).

### 8.4 nav (`crates/lco-ui`, `lco-input`, `lco-audio`)

**Owns** `crates/lco-ui/src/**` except kit's, data's and avatar's files; `crates/lco-input/**`, `crates/lco-audio/**`; `docs/api.md`; `tests/e2e/**` except `phasenxe1/e2e_nxe1_channels.sh` (data) and `e2e_nxe1_figure.sh` (avatar) and the test looks these two name `_nxe1-channels` and `_nxe1-figure`, with the 6a and phase 4 scripts unchanged; `tests/fixture/**`; `tests/live/**`.
**Builds** plan 6.3 with 4.5 D, E, F (callbacks, folder, sounds), G, K, L, N, P, Q, R, the covers of A, the wishes 1, 3, 5 of 3.3 (as contract api decided them) and lead 8 b, c; its scripts in `tests/e2e/phasenxe1/` with their test looks in `tests/e2e/themes/_nxe1-*`; a row of `rigs_give_their_memory_back` for a theme with tokens, fonts, slots, own pages and figures.
**Done** when its ids pass, focus is never lost and B always goes back in base and the four looks, the phase 4 and 6a suites of lco-ui are unchanged and green, and base's frame bench has not moved.

### 8.5 data (channels, profile, settings of a theme)

**Owns** `crates/lco-ui/src/api/{channels,profile,theme_page}.rs`, `crates/lco-ui/src/hub_tests_nxe1_data.rs`, `crates/lco-state/**`, `tests/e2e/phasenxe1/e2e_nxe1_channels.sh`, `tests/e2e/themes/_nxe1-channels/`.
**Builds** plan 6.4 with 2.2, 4.5 B, C, H, O and the facts; storage by section 4. It reads the library through what `hub.rs` hands to its seams and changes nothing in `hub.rs`.
**Done** when its ids pass, `Library.*` rows are never read for a channel that is not drawn, and no fact is made up.

### 8.6 avatar (`crates/lco-avatar`, the bridge)

**Owns** `crates/lco-avatar/**`, `crates/lco-ui/src/avatar_host.rs`, `avatar_host_tests.rs`, `scripts/avatar/**`, `tests/avatar/**`, `tests/e2e/phasenxe1/e2e_nxe1_figure.sh`, `tests/e2e/themes/_nxe1-figure/`.
**Builds** plan 6.5 with 2.6, 4.5 J, P (what it must refuse), 3.10's clips where the crate needs them, from `early/lco-avatar` (crate, tests, scripts) and `early/figure` (the character: shapes, faces, clothes, clips, presets, `rebuild.sh`). A clip of the character that leaves the frame of `avatar_frame_fits` is changed, not the test; if it cannot, the numbers `fill` and `aspect` move with a line in `early/api-changes.md`. The crate's GPU tests run from `tests/avatar/slow.sh` (through `tools/gpu.sh`).
**Done** when its ids pass, the figure's pictures (front, side, three outfits) lie in the show folder, a test look in a hidden session draws the figure and the page Figure changes it, and all of section 4 holds.

### 8.7 tool (`lco-theme`, docs, vendor upkeep)

**Owns** `crates/lco-themes/src/bin/lco-theme.rs`, `scaffold.rs`, `headless.rs`, `film.rs`, `compare.rs`, `gradient.rs`, `crates/lco-themes/ui/**`, `crates/lco-themes/tests/nxe1_tool.rs`, `nxe1_vendor.rs`, `docs/themes/{guide,README,api-reference}.md`, `docs/third-party.md`, `docs/third-party-crates.md`, `scripts/**` except `scripts/avatar/`, `vendor/**`, `themes/_starter-*`, `tests/bench/**`.
**Builds** 3.5, plan 6.6 as cut by lead 2 (5.2 points 2 and 3, the messages of 1; not the `dev` keys, `eject`, `new --from`, starters, guide rewrite, proof of ease), `frame_report.py` with the histogram's four numbers and the card's memory of our process as `nvidia-smi` gives it (printed, no limit; its self-tests grow with it), the short guide pages: tokens; movement; rows in depth; perspective, masks and reflections (`slint-3d.md` 9); text by cap height; channels; own pages, leaving, hints; launch, start and return; slots; the figure and your own file (no site named); what a theme may do alone and what it costs; `shot`, `film`, `compare`, `gradient`. The scaffold writes `api = "1.5"`.
The text of the pages starts from `api-audit.md` 6.7; where a part's record says another thing, the code is right.
**Done** when its ids pass, the docs say what the code does, and the film of the demo row matches the measured curve.

### 8.8 Merge order

**engine, kit, nav, data, avatar, tool**; merged in pairs (engine + kit, nav + data, avatar + tool), each pair with `make JOBS=6 check` under the cap and the parts' suites, and base's frame bench. Then `make JOBS=6 check-all`, the safety review (6, point 8), the install.

Parts that change `crates/lco-ui` (`needs_phase4_ui`): kit, nav, data, avatar.

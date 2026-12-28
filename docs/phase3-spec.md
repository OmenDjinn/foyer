> Historical: describes the old Hub host and themes deleted 2026-12-19; copy in ~/Documents/Foyer-shelved-themes-reference

# Phase 3 spec: theme engine, extension host, state.db, phase 2 fixes

_2026-11-21. Branch `phase3`. Written by the lead; the build agents (section 10) implement it. The contracts are drafts that are additive-only inside major 1 (not frozen for good, see the status line below): [themes/lco/api.slint](../themes/lco/api.slint) (theme API 1.0, now 1.1: additions only), [docs/extensions/protocol.md](extensions/protocol.md) with [extension.schema.json](extensions/extension.schema.json) (extension API 1.0), [docs/themes/theme.schema.json](themes/theme.schema.json) (theme manifest), [docs/state-db/](state-db/) (SQL migrations). Later changes to them are additive only (section 5.7)._

_Status (hardening pass, 2026-11-21): phase 3 is built (commit 3e41f80). Sections 1 to 7, 9 and 11 are the contract and still current; section 8 (work split for the finished build) and 10 (milestones, agents) are **historical**. The contracts are additive-only inside major 1 and stay open to additions until the first real extensions of phases 5, 8 and 12 have used them (PLAN.md, "What may still change")._

_Marks: **Decision** = chosen here, with the reason. **[verified]** = run by the lead today (how is stated). **[from research]** = taken from the research files, not re-run. **[unverified]** = needs a test in the milestone named._

Research this builds on: theme-synthesis, theme-slint-runtime, theme-prior-art, console specs (`console-spec-*.md`), feat-synthesis, feat-extension-api, feat-organizing-discovery, feat-theme-media, meta-synthesis. The prototypes are in `~/Dev/sandbox/lco-themes/slint-runtime/` (interpreter, hosting, swap) and `~/Dev/sandbox/lco-lbpn/extension-api/` (stdio host).

## 1 Scope and decisions

### 1.1 What phase 3 delivers

1. **Theme engine.** Themes are folders of Slint files plus a `theme.toml`, compiled at run time by `slint-interpreter`, installed by dropping a folder into a user folder, switched at run time from Settings, validated on load with clear errors, falling back to a working default. Layout **and** navigation are the theme's.
2. **Theme API 1.0** (`themes/lco/api.slint`), the widget library, and the current UI (Dracula) rebuilt on them as the base theme `themes/base`, covering every screen that exists today.
3. **Extension host and API 1.0**: out-of-process extensions (library sources, metadata sources, actions, achievements, panels, events) installed and run without rebuilding the app, declarative settings, host-owned secrets, cache and offline behaviour, a consent screen, an extension manager, a documented minimal example.
4. **state.db** with migrations, stable game identity, and the job and cache infrastructure the later phases use.
5. **Phase 2 fixes** still open (section 8).

Not in phase 3: the four console themes (phase 6), metadata sources (phase 5), importers (phase 8), the theme builder UI (phase 6). Everything they need from the formats exists and is tested with the golden theme and fake extensions here.

### 1.2 The user's requirements and where each is met

The rows group the user's three requests; not every bullet has a row of its own (for example the alternate executable, the after-start hook, fanart, micro-trailers and video snaps sit inside the phase rows of PLAN.md, and the review's coverage table lists each bullet). "Phase" is where it is finished; "now" is what exists at 3e41f80.

| Request bullet | Met by | Phase |
|---|---|---|
| **1. Selected-game view:** disk size | field `disk_size` (table in 5.2); the local folder scan is ported as a built-in source (6.3); Steam's install size comes from the Steam source | 5 |
| ProtonDB tier | field `protondb_tier`, ProtonDB extension | 5 |
| HowLongToBeat | fields `hltb_*`, extension, **opt-in** (off until switched on, with a terms notice) | 5 |
| Achievements | field group `achievements`; Steam achievements from Steam's local files (phase 5, selected-game view), other services in phase 12 | 5, 12 |
| Controller support, edition, genre, rating | fields `controller_support edition genre maturity_rating` (5.2); a missing value is hidden, never 0 | 5 |
| Developer, publisher, franchise, release date, description, game modes | fields behind the **Details** button (5.2 table); the Details page (route `details`) exists in `themes/base`; opened by Select or F4 or the gamepad pill on the game page | 5 |
| Background trailer, readable | `Video` global and host rules (5.6); frames arrive with the Steam source | 5 |
| Properties and categories | `Forms` route `properties:<key>` and the `categories`, `add-to-category` screens exist as skeletons; real edits in phase 4 | 4 |
| Steam playtime from Steam | Steam local files (phase 5, assigned to the selected-game view). **Until then Steam-runner games show no playtime** (6.3); the unplayed and not-played-recently rules use Lutris data until phase 5, when Steam-runner games read Steam's playtime (a Steam game with no Steam value is unknown and matches neither unplayed nor played) | 5 |
| Remove the Wine, Steam and Native tabs, keep the runner on hover as an icon | the tabs are gone (the Library tab list is All, Favourites, Recent); the runner icon on hover and your own categories are the phase 4 row in PLAN.md | 4 |
| Hidden games place | route `hidden` and `themes/base/screens/hidden.slint` exist; filled in phase 4 | 4 |
| Rename, delete a category, remove a game from one | phase 4 (Properties and organizing), writes to `pga.db` with a dated backup | 4 |
| **2. Themes:** layout and navigation change (Switch tile row, PS4/PS5 tile rows with a hero area, Xbox 360 blades) | Slint-code themes, theme-owned focus zones and key handling, Nav.roots presented by the theme (3.1, 5.1, 5.4, table in 5.9) | 3 (engine), 6 (themes) |
| Live, as packages in a user-writable folder | `~/.local/share/lutris-console/themes/<id>/` (3.1, 3.2); `.lcotheme` zips | 3 |
| Switch at run time from Settings | Themes global, ComponentContainer swap, keep-or-revert prompt (3.8) | 3 |
| Clear errors and a working fallback | 11-step pipeline, diagnostics with codes and file:line:col, per-screen fallback, boot guard, safe mode (3.4, 3.7, 3.11) | 3 |
| Every screen covered | Closed route/layer vocabulary (4); base theme implements what exists today and has skeletons for the rest; per-file fallback for anything a theme skips | 3, then each phase |
| Four console themes on the public format, no console logos, sounds or fonts | API checked against the four specs (5.9); CI lint forbids theme ids in Rust; asset audit (9.5) | 6 |
| Theme music and video snaps | Manifest `[audio]`, `[media.slots]`, the Video global (5.6) | 6 |
| No-code theme builder later | Manifest `[[param]]`, `[[variant]]`, `[[palette]]` and user overrides are the builder's data model (3.6) | 6 |
| **3. LaunchBox/Playnite style features with an extension API built early:** the API itself, installs and runs without rebuilding, documented, minimal example | Section 6, protocol.md, `extensions/examples/hello-metadata` | 3 |
| Organizing, metadata and media, launch actions, importers, emulators, stats, overlay, achievements, saves, reader, discovery, attract mode | Contribution types and permissions cover them (6.5 table); first-party extensions arrive in phases 4 to 14 and use only this API | 4 to 14 |
| Keys entered by the user in Settings, never hardcoded | `secret` settings, Secret Service, `host.secret.get` (protocol.md section 10). The Secret Service backend is built (`secret_service.rs`, KWallet on this machine) and the opt-in private file (mode 0600) is the fallback; a real wallet is a live check. Proof that no key is hardcoded: `scripts/check-secrets.py` (in `make check`, with a self-test that a planted key fails) scans the repository for key-like strings, and a manifest that gives a `secret` setting a default is refused (the `/setting/2/default` case of `crates/lco-ext/tests/manifest.rs`, which `lco-ext install` and `check` both run) | 3, 5 |
| Cached data when a source is down | Host-owned cache, stale-while-revalidate, never replace good with error (protocol.md section 11) | 3 |
| Never show made-up values | Field state `value / loading / unknown`; unknown is hidden or an em dash; the host never fills defaults (5.2, protocol.md 11.6) | 3 |
| End-of-project report (the user's "one round at the end") | `docs/final-round.md`; the report itself is part of phase 15's done rule | 15 |

### 1.3 Decisions

1. **Themes are Slint code**, not token files. The research files disagree here: `feat-synthesis` and `feat-theme-media` plan declarative "schema 2 tokens" first and code themes later; `theme-synthesis` shows that only code can express blades or a tile row with different focus rules (and the user wants exactly that). **Decision:** one format, code themes now. The declarative part of the old plan (tokens, palettes, variants, parameters, media slots, audio, motion) survives as manifest data the theme reads (3.6), which is what the later builder edits.
2. **The focus entry points are `lco-focus()` and `lco-clear-focus()`**, not `focus()` and `clear-focus()` as in the research. **[verified]** compiling a root `Window` that defines `public function focus()` gives "Cannot override 'focus'" (and the same for `clear-focus`); the renamed functions compile and show up in `ComponentDefinition::functions()`. Scratch: `~/Dev/sandbox/lco-p3/lead/apicheck`.
3. **`export * from "@lco/api.slint"` works in the interpreter.** **[verified]** the golden theme exports all 24 globals this way and `ComponentDefinition::globals()` lists them (the research listed this as an open M0 item). Library path name is `lco` (`@lco/...`), not `console`.
4. **Identity key** is an opaque minted `game_key`, never `lutris:<id>` (7.2).
5. **Key map**: Start is the context menu (Key.Menu), Guide is the main menu (F1), X is F2, Y is F3 (5.4). This resolves finding K3 (one key for two menus) and the phase 2 spec's Start=menu clash.
6. **Validation runs in a child process** (`lco-theme check --json`, 5 s kill timeout, result cached by folder hash). The research's "watchdog aborts a compile over 2 s" cannot interrupt a compile on the UI thread; a child process can be killed, and a theme that panics the interpreter cannot take the app down.
7. **One theme API major for phases 3 to 15.** New data arrives as new fields, new globals, new field ids, new routes (section 5.7), never as renames.
8. **Extension processes are consent-based, and sandboxed with bubblewrap where `bwrap` works.** What the host brokers it enforces (network, secrets, cache, `host.exec`); inside the box the extension sees only its own folders and the folders it asked for, and it has no network of its own: the only way out is `host.http`, limited to the names of its `network` permission (protocol.md section 3a). Programs it starts through `host.exec` are not in the box, and without a working `bwrap` (or with `LCO_EXT_SANDBOX=off`) it runs as a plain program and the consent screen says so (protocol.md section 9). A user-folder extension asks for consent again when any of its files changes (content hash). A settings switch for the sandbox is phase 15.
9. **Extensions use std threads and blocking HTTP**, not a tokio process runtime: `ureq` (rustls) on worker threads. The workspace has no HTTP client yet; the host agent adds exactly one, pinned.

## 2 Architecture

```
 lutris-console (lco-ui binary)
   HostWindow (compiled, lco-themes/ui/host.slint): monitor choice, fullscreen, scrim, safe-mode screen,
        one ComponentContainer { component-factory: theme }
   wire(): Rust state -> API globals of the current theme instance (every property, every callback)
   Hub (lco-ui): AppState (route stack, layer stack, selection, sort, filters), models, services
        | reads/writes                          | pad + keyboard
   lco-core (Lutris DB, tracker, launch, stop)  lco-input (SDL3) -> key events (5.4)
   lco-state (state.db, identity)               lco-ext (extension host)
   lco-themes (loader, validator, params, host, CLI `lco-theme`)

 theme (interpreted Slint, user folder)  <-- @lco/api.slint, widgets.slint, nav.slint, glyphs.slint (read-only, shipped)
 extension (child process)               <-- JSON-RPC over stdio, brokered http/exec/secrets/cache
```

New crates: `lco-themes` (library plus `lco-theme` binary), `lco-state`, `lco-ext` (library plus `lco-ext` binary). `lco-ui` stays the app and depends on them. New top-level folders: `themes/` (`lco/` shipped library, `base/` Dracula, `_golden-api1/`, later `switch ps5 ps4 xbox360`), `extensions/` (examples, fakes for tests, later first-party extensions).

Pins (add to the workspace, exact versions): `slint-interpreter =1.19.0` with features `std compat-1-2 backend-winit backend-winit-wayland renderer-skia renderer-femtovg renderer-skia-software internal`; `i-slint-backend-testing =1.19.0` (tests only). This build loads PNG, JPEG and SVG images only (no `image-default-formats` feature; the checker warns `image-format` for anything else). `.cargo/config.toml` `[env] SLINT_ENABLE_EXPERIMENTAL_FEATURES = "component-container"`. All experimental or hidden API use (`ComponentContainer`, `create_embedded`) stays in `lco-themes/src/host.rs`; a CI test swaps themes through it, and a second test runs the fallback host (`create_with_existing_window`, whole window is the theme) so an upgrade that breaks the container is caught at once.

Rust owns all state. Slint globals are **per interpreted instance**, so a swap creates new globals; `wire()` re-sets every property and callback and the models are shared `Rc<VecModel>` handed to each instance. Nothing that must survive a swap lives in a theme.

## 3 Theme engine

### 3.1 Package layout

```
<theme-id>/                      folder name = manifest id
  theme.toml                     manifest (3.2)
  theme.slint                    entry: exports component Theme (3.5) and re-exports the API
  screens/<screen-id>.slint      one file per route or layer id of the vocabulary (4), each exports `Screen`
  components/*.slint             theme-private widgets
  assets/{images,icons,video}/   art (original or freely licensed only)
  fonts/*.ttf  + OFL text        fonts (shipped themes: OFL or Apache only)
  sounds/*.ogg|wav               optional; original or CC0 only
  schemes/*.toml                 optional palette files
  preview.png  LICENSE  ASSETS-LICENSE
```

- **Built-in** themes: `/usr/share/lutris-console/themes/` (dev: repo `themes/`); read-only. `base` (Dracula, always valid) plus later `switch ps5 ps4 xbox360`.
- **User** themes: `~/.local/share/lutris-console/themes/<id>/`, shown with a "yours" badge. **Built-in ids are reserved:** a user or extra folder with a built-in id is ignored with an `id-duplicate` warning. The repo `themes/` folder is searched only in debug builds or with `LCO_USE_SOURCE_THEMES=1`. `$LCO_THEMES_DIR` (colon list) adds folders for development and tests.
- **User art and fonts** that must never be shipped: `~/.local/share/lutris-console/user-assets/<theme-id>/` mirrors `assets/` and `fonts/`; read through `Lco.asset(slot)` (order: user-assets, the theme, the extends chain, a placeholder).
- **Per-game media overrides**: `~/.local/share/lutris-console/media/<game-key>/{cover,hero,logo,icon,banner}.png`, `trailer.webm` (phase 5 reads them).
- **User settings per theme**: `~/.config/lutris-console/themes/<id>.toml` (`variant`, `palette`, `font_scale`, `[params]`).
- `.lcotheme` = the folder zipped (top-level `theme.toml`, or one top folder). `lco-theme pack` makes it; install unpacks into a temp folder, validates, then renames. No scripts run at install.

### 3.2 Manifest

[theme.schema.json](themes/theme.schema.json) is the complete schema. Required: `id name version api entry [screens].implemented`. In short:

- `api = "1.0"` (major.minor written against). Major must equal the app's; a higher minor is an error (`api-minor-newer`: update the app, or lower `api` if the theme uses nothing newer), a lower one is fine (3.7).
- `extends = "<id>"`: one parent, resolved user folder first, then built-in; chain depth at most 3 and cycle-checked. Everything not in the theme comes from the chain, then `base` (3.3).
- `[screens] implemented / optional`: informational and used by the theme picker and by `lco-theme check`; the loader decides what is really there by looking at files.
- `[nav] roots`: the top-level destinations this theme presents (each `{id, label, route, params?, icon?}`). Rust turns them into `Nav.roots` (drops the ones whose route the app cannot reach yet: the checker warns `nav-root-unreachable`). Extension roots are not built: `accept_extension_roots` is read and kept, and root panels come with the first extension that ships a page (no phase owns it yet; the entry point of the `panel` route is phase 4). How they look (applet row, tab strip, blades) is the theme's.
- `[requires] features / [optional] features`: strings that must appear in `Lco.features` (for example `trailer`, `audio`, `extensions`). A missing required feature rejects the theme with a clear message; optional ones only tell the theme what to expect.
- `[[param]] [[variant]] [[palette]] font_scales`: parameters, layouts and colour sets (3.6).
- `[sounds] [audio] [media] [perf] [store_defaults] [[font]] [[credits]]`: data read by the host; sounds and music stay silent unless the theme or user supplies files.
- Unknown top-level keys and unknown keys in tables are ignored with an info diagnostic (`lco-theme check --strict` makes them errors). Unknown values in a closed enum (a screen id, a media role) are errors.

### 3.3 Extends and overlay rules

Resolution of a file path `p` relative to a theme:

1. the theme's own folder; 2. each `extends` ancestor's folder in order; 3. `base`.

This applies to every `.slint` import that is not found in the importing theme, to `screens/<id>.slint`, and to `assets/` lookups behind `Lco.asset()`. Rules:

- A theme can ship only the files that differ (`lco-theme new --extends base` scaffolds just `theme.toml` and `theme.slint`).
- A file resolved from an ancestor is compiled **where it lives**: its own relative imports resolve against its own folder, so `base`'s screens keep working inside a child theme.
- Imports are confined to: the theme folder, the folders of the extends chain, and the shipped `lco/` library. Anything else (`..` leaving them, absolute paths, symlinks resolving outside after canonicalising) is `import-escape`.
- `image-url` and font imports are not covered by the Slint file-loader hook **[from research, verified in the prototype]**, so the validator scans the source text of every `.slint` it loads: a literal path that is absolute, contains `..` that escapes, or points outside the allowed folders is `asset-escape`; a literal path that does not exist is `asset-missing`.
- Slint has no cycle problem for imports (it reports an error instead of hanging); only the `extends` chain needs the cycle check.

### 3.4 Screens: one contract, per-file fallback

Every vocabulary id (section 4) can have a file `screens/<id>.slint`. **File contract:**

- It exports exactly one component named `Screen`. The root fills its parent (`width: 100%; height: 100%`).
- It has no required `in` properties and reads only the contract globals (and its theme's private files, widgets, `Params`).
- It has `public function lco-focus()` that puts keyboard focus in its first zone (or last remembered one).
- Escape is handled inside it as in 5.5.

`theme.slint` (author written; `lco-theme new` writes a complete scaffold) imports every screen it uses, for example `import { Screen as HomeScreen } from "screens/home.slint";`, and shows `HomeScreen` while `Nav.route == "home"`, the context menu layer while `Nav.layer == "context-menu"`, and so on. A theme that implements only some screens still imports all of them in its scaffold: the paths it does not have resolve to the parent or base file by 3.3.

**Per-screen failure.** The validator compiles each screen file alone (`import { Screen } from "<file>"; export component Probe inherits Window { Screen {} }`). A screen with errors is recorded as failed and the loader serves the ancestor's file for that path when it compiles the real theme (`screen-failed` warning, shown in Settings). The whole theme is rejected only when `theme.slint` itself, a screen the base cannot replace, or the contract fails. **Decision:** because a replacement screen has the same contract (reads only globals), the swap needs no wiring.

### 3.5 Hosting and the Theme root

Compiled `host.slint` (in `lco-themes`) is the window the app owns: it keeps monitor choice (existing `with_winit_window` hook), fullscreen, the 120 ms swap scrim, the safe-mode screen, and one `ComponentContainer { component-factory: theme }`. A theme is compiled with `Compiler` (library path `lco` mapped to the shipped `themes/lco/`, file loader per 3.3, edition set explicitly so Slint upgrades do not change behaviour) into a `ComponentDefinition`, then instantiated embedded in the container.

**The theme root contract** (checked by introspection):

```slint
import { Lco /* ... */ } from "@lco/api.slint";
export * from "@lco/api.slint";                 // every global must be exported from the entry file
export component Theme inherits Window {
    in property <string> theme-name;
    public function lco-focus() { ... }         // required
    public function lco-clear-focus() { ... }   // required
}
```

- Embedded components receive **no automatic focus**. After every create, swap, reload and every layer change, Rust calls `lco-focus()` (and `lco-clear-focus()` before a swap). A theme moves focus itself when its page or layer changes with `changed` handlers (see `themes/_golden-api1/theme.slint` for the pattern). **[verified]** `changed route => { root.lco-focus(); }` on a root property bound to `Nav.route` compiles.
- A global is reachable from Rust only if exported from the entry file (verified in the prototype); `export *` does it.
- A theme must not redeclare a contract global or struct with other types; the loader rejects it (`wrong-type`). The structs live only in `api.slint`.
- Never swap a theme from inside the theme's own callback: the swap is deferred with `Timer::single_shot(0)`.

**Fallback host** (kept working in CI): `create_with_existing_window`, the whole app root is the interpreted theme (loses the scrim and the compiled safe-mode screen). Used if the container API breaks in a Slint upgrade, until the container code is fixed.

### 3.6 Parameters, variants, palettes, resolution

A theme declares user-adjustable values in `theme.toml`:

- `[[param]]` `{key, label, kind, default, min/max/step, options, target, section, when}` with kind `toggle slider select color text font image`.
- `[[variant]]` `{id, label, params = {key = value}}`: a named layout (list or tiles, hero on or off). Chosen by the user or by default; the theme reads `Params.variant` and branches with `if` so both branches compile once and switching is a property change, **no recompile**.
- `[[palette]]` `{id, label, values = {...} | file = "schemes/x.toml"}`: named colour sets (values are parameter overrides, usually colours).
- `font_scales` and the user's `Params.font-scale` (0.8 to 1.6).

**Resolution order** (later wins): manifest default, variant, palette, user overrides (`~/.config/lutris-console/themes/<id>.toml`), then (not params) `ThemeStore`. The result is delivered two ways: each param is set on the Theme root property named `target` (default: the key) with the right type, and the whole list is in `Params.items` with `Params.revision` bumped on change. A param whose target property is missing or of the wrong coarse type is `param-invalid` (warning; the param is ignored). Numbers clamp to `min/max`; an unknown option falls back to the default.

`Theme.has-params` is false for every theme until phase 6, and `Themes.open-params` does nothing; the Themes page offers its parameters form (F2) only when `has-params` is true. The builder of phase 6 edits exactly this data: it writes a user theme that `extends` the base with a `theme.toml` containing only overrides. Nothing else is needed from the engine.

Motion: `Motion.scale` (0 = reduced motion, which also stops video: 5.6) and `Motion.dur(ms)` in every `animate` duration. `easing` is a Slint property type, so a theme may keep a closed set of curves and choose one by a parameter; only the numbers inside a `cubic-bezier(...)` must be literals [checked in the 1.19 compiler source, not run]. Durations may be bound to properties **[from research; the phase 1 code already does it]**.

### 3.7 Validation pipeline, tiers, diagnostics

Order (module `theme_loader.rs`; the same code runs in `lco-theme check`; steps 1 to 10 run in the child process, 11 in the app):

1. Parse `theme.toml`; validate against the schema.
2. API major compare (`api-major-mismatch`), minor compare (`api-minor-newer`), `min_app`, `requires`.
3. Resolve `extends` (cycle, depth, missing).
4. For each declared screen and for every `screens/*.slint` present, check the file.
5. Pre-scan sources for escapes and missing assets (3.3).
6. Per-screen probe compile (3.4); failed screens recorded.
7. Compile the real theme with the file loader (overlay, confinement, failed-screen replacement); collect **all** diagnostics.
8. Introspect: component `Theme` exists; all 24 contract globals exported; no contract global redeclared with other types; root has `theme-name`, `lco-focus`, `lco-clear-focus`; every `[[param]]` target exists with a compatible coarse type (introspection sees coarse types only, not struct row layouts: the shared `api.slint` is the guarantee).
9. Mock instantiate in the headless (testing) backend with the mock library of 9.2, call `lco-focus()`, run one animation tick.
10. Report; cache by sha256 of the theme folder plus app version.
11. In the app: compile again in process, swap in.

**Severity tiers** (as ES-DE): *structural* errors reject the theme (manifest, api major, missing `Theme`, missing globals, contract mismatch, missing focus functions, theme.slint compile errors, import escape, extends cycle); *per-screen* errors replace that screen with the ancestor's and warn; *value* errors warn and use the default (bad parameter, missing optional asset, bad colour); numbers clamp. Any failure at swap time leaves the previous theme running. At startup the order is: last active theme, `base`, safe mode.

**Message format** (CLI, log, Settings > Themes error panel, `Themes.diagnostics`): `theme-id/path/file.slint:LINE:COL: message [code]`, level `error | warning | info`. A swap failure also raises a toast "Theme X failed: N errors, kept Y". All diagnostics are shown, not only the first.

| Code | Level | Message (template) |
|---|---|---|
| `manifest-missing` | error | `theme.toml not found in <dir>` |
| `manifest-parse` | error | `theme.toml:<l>:<c>: <toml message>` |
| `manifest-invalid` | error | `theme.toml: <json pointer>: <schema message>` |
| `id-mismatch` | warning | `folder name '<f>' does not match id '<id>'; the id is used` |
| `id-duplicate` | warning | `<id> exists in <a> and <b>; <a> wins` |
| `api-major-mismatch` | error | `theme API <x.y> is not supported (this app supports 1.x)` |
| `api-minor-newer` | error | `this theme needs an app with theme API <x.y>; this app has <a.b> (update the app, or lower `api` if the theme uses nothing newer)` |
| `validator-unavailable` | error, not cached | the child validator could not run (`lco-theme` missing or killed); built-in themes then validate in-process |
| `min-app` | error | `needs app <v> or newer (this is <w>)` |
| `requires-missing` | error | `needs the feature '<f>', which this app does not have` |
| `extends-missing` / `extends-cycle` / `extends-depth` | error | `extends '<id>' not found` / `extends chain loops: a > b > a` / `extends chain is longer than 3` |
| `screen-missing` | info | `screen '<id>' is not implemented; using the one from <ancestor>` |
| `screen-failed` | warning | `screens/<id>.slint failed (<n> errors); using the one from <ancestor>` |
| `compile-error` | error (warning in a screen) | the Slint message with `file:line:col` |
| `export-missing` | error | `the entry file does not export the global '<G>' (exported globals: [...])` |
| `wrong-type` | error | `<G>.<prop> has type <t>, expected <u>` |
| `function-missing` | error | `the root component must provide 'public function lco-focus()'` |
| `component-missing` | error | `the entry file must export 'component Theme inherits Window'` |
| `import-escape` | error | `import '<p>' leaves the theme folder, its extends chain and lco/` |
| `asset-escape` | error | `'<p>' points outside the theme folder` |
| `asset-missing` | warning (info if the path is under `optional/`) | `<p> not found` |
| `asset-too-large` | warning | `<p> is <n> MB; the limit is <m> MB` |
| `dead-override` | warning | `<file> replaces the file of '<ancestor>' only when a file of this theme imports it; nothing does, so it has no effect` |
| `font-license` | warning | `font '<f>' has no license entry in theme.toml` |
| `param-invalid` | warning | `param '<k>': <reason>; ignored` |
| `unknown-key` | info | `unknown key '<k>' ignored` |
| `slow-compile` | warning | `compile took <n> ms (budget 150)` |
| `instantiate-failed` | error | `creating the theme with mock data failed: <msg>` |
| `focus-failed` | error | `lco-focus() failed: <msg>` |
| `validator-timeout` | error | `validation did not finish in 5 s; the theme may hang` |
| `validator-crashed` | error | the child validator died or printed something unreadable |
| `theme-not-found` | error | `theme '<id>' is not installed` |
| `safe-screen-open` | error | a switch finished while the safe screen was open: it is refused and the safe screen stays (Retry and the picks on that screen leave it first) |
| `image-format` | warning | `<file> is a .<ext> file; this app loads PNG, JPEG and SVG images only` |
| `nav-root-unreachable` | warning | a `[[nav.roots]]` entry whose route the app cannot open today (open routes: home, library, hidden, search, settings, extensions, theme-picker); the host leaves it out of `Nav.roots` |

Slint's own info message about the missing edition is hidden; the loader sets it.

### 3.8 Runtime switching

`Themes.apply(id)`:

1. `Themes.busy = true`. Look up `id`; run validation (cached or child process). On errors: toast, keep the old theme, `Themes.diagnostics` filled. Stop.
2. Apply is two-phase: validate and compile on a worker thread (30 s limit), then show on the UI thread. Compile (done on the worker), then fade the scrim in (120 ms, `Motion`-scaled).
3. `lco-clear-focus()` on the old instance; build the new component; `wire()` (properties, callbacks, models); `lco-focus()`.
4. Restore route, layer and selection from Rust state (nothing was lost: Rust owns them). Theme-internal state (scroll, local properties) resets; no crossfade between two live themes. Fade the scrim out.
5. For a switch from the picker: Dialog "Keep this theme?" with Cancel (revert) and a 15 s countdown that reverts. The active theme id is saved to `ui.toml` (config folder) only after Keep (and for startup selections, after the first frame).
6. Fonts cannot be unloaded after a swap (harmless). Memory over many swaps is measured in M0 (acceptance: growth below 20 MB after 100 swaps, **[unverified]**).

**Boot guard.** `$XDG_STATE_HOME/lutris-console/theme-boot.json` records `{theme, attempts}` before a theme starts and is cleared after the theme has run for 120 s with its focus delivered, the loop heartbeat ticking and, where the renderer reports frames, a frame drawn since the theme was built (a start that dies sooner is counted at the next start), or at a clean exit. SIGTERM, SIGHUP and SIGINT (logout, shutdown, `kill`, Ctrl-C) quit through the normal exit path, so they clear it too. A watchdog thread aborts the app when the UI thread counts no frame (one tick a second) for 30 s, and the record then counts the failed start. Two unfinished attempts in a row start `base` instead and show "Theme X did not start". This catches a theme that hangs or crashes the app on its first frame. A crash after 2 minutes of uptime is not counted as a failed start.

_Note, 2026-11-28 (phase perf, after the install): the window above is **30 s** now, not 120 s, on the same conditions (focus delivered, the loop heartbeat ticking, a frame drawn since the theme was built where the renderer reports frames). With 120 s every start the user closed within two minutes counted as unfinished, so two quick closes in a row gave the safe screen. The rest stands: two unfinished starts in a row start `base`, the clean exit and the SIGTERM, SIGHUP and SIGINT paths clear the record, the 30 s watchdog aborts a stuck UI thread. A crash later than the first good tick (30 s at the earliest) is not counted as a failed start. The guard still looks every tick until the start is good, and the rule for a renderer that reports no frame (an occluded or powered-off output, three ticks in a row with focus and heartbeat) now takes 90 s instead of 6 minutes (`GOOD_AFTER` in `crates/lco-ui/src/app.rs`, `NO_FRAME_GOOD_TICKS` in `crates/lco-themes/src/host.rs`; docs/final-round.md Q-61)._ (these files do not exist any more, deleted 2026-12-19)

**Switching cost [from research]**: toy theme swap 2.5 ms; compile of a 1000-line UI about 20 ms; real themes and real GPU cost at 2560x1440@240 are **[unverified]** (M0 measures software and nested-session numbers; the live number needs the user's desktop and is queued for the final live round).

### 3.9 Live reload (authors)

**As built:** live reload is a feature of `lco-theme dev <dir>`, not of the app. It adds the folder as the theme under test, applies it, and watches the theme folder, its extends folders and `lco/` (inotify through `notify`, 100 ms debounce; it watches whole directories, not the exact list of files a compile read). On a change it validates and compiles; on failure it prints the diagnostics and keeps the running theme; on success it swaps and keeps route, layer and selection. Options: `--mock <N>` fills the library with N fake games, `--route <id>` and `--layer <id>` open a given screen, `--tour <ms>` steps through every route and every layer by itself, and `--exit-after-ms <ms>` quits (for hidden screenshot runs). There are no F5, F6 or F7 keys in the dev window. The app's own `lutris-console --theme-dev` takes no folder and does no reload: it only sets `Lco.dev-mode` and `Themes.dev-mode`, so a theme may draw its own debug outlines. A Settings > Developer page does not exist. Bounds drawing is not offered; `ElementHandle` (the testing backend, with debug info on, see 9.2 item 9) is the mechanism for conformance and lint.

### 3.10 `lco-theme` CLI

| Command | What |
|---|---|
| `lco-theme check <dir> [--json] [--strict] [--quick] [--mock <N>] [--timeout <s>]` | the pipeline of 3.7; `--quick` runs the normal case only (what the app's child process uses); exit codes are in `docs/themes/guide.md`; 0 = ok, 1 = errors, 3 = warnings with `--strict` |
| `lco-theme conformance [--bundled]` | the conformance run of 9.2 over a theme, or over every bundled theme |
| `lco-theme pack <dir> [-o file.lcotheme]` | validate then zip (no dotfiles, 20 MB cap) |
| `lco-theme new <id> [--extends base \| --standalone] [--into <dir>]` | scaffold: manifest, `theme.slint` importing every screen, a README (`--standalone`: your own empty screens, no parent) |
| `lco-theme install <file> [--into <dir>]` | unpack a `.lcotheme`, validate, rename into the user folder |
| `lco-theme dev <dir> [--mock N] [--route R] [--layer L] [--tour MS] [--exit-after-ms MS]` | a window with mock data that reloads on save (3.9) |
| `lco-theme list` | installed themes and status |
| `lco-theme screens` | print the vocabulary of section 4 |
| `lco-theme schema` | print the manifest schema |

### 3.11 Safe mode

A compiled screen in `host.slint`, independent of any theme: the error text (first 8 diagnostics), the installed theme list, **Retry**, **Use default theme**, and the log file path. It uses only arrows, A and B. It appears when `base` fails, when the interpreter cannot start, when started with `--safe-mode` (the flag opens the safe screen and does not touch the boot record), after the boot guard fires twice, and from the **panic combo**: hold Select and Start for 3 s on the pad, or Ctrl+Alt+Shift+F12 on the keyboard (handled in Rust before key dispatch, so a broken theme cannot swallow it). **Entering safe mode drops the theme instance, and Rust routes keys to `host.slint` from then on**, so a theme that swallows every key cannot keep the user out (the e2e script `tests/e2e/themes.sh` run 3 is exactly such a theme; live row T-5). Also host-level and theme-independent: holding B for 1.5 s runs `Nav.back()`/closes the top layer, so a theme that forgets Escape cannot trap the user.

### 3.12 Security

A `.slint` file has no process, network or file-write API; it can only call the callbacks the app wired, and the app offers **no generic exec or file callback**. Remaining risks and how they are handled: reading `.slint` and images outside the folder (confinement and scan, 3.3; a symbolic link in a theme folder is an `import-escape` error, and an inherited entry file keeps its relative images from the ancestor and its errors are named after the ancestor); fonts are a parser attack surface (only OFL fonts shipped, 4 MB cap per font, user fonts are the user's choice); binding loops and huge repeaters (child-process validation with a kill timeout; a 2 s budget for the first frame in mock mode); themes are **trusted UI code from user folders** with the full power of every callback the app wired: a theme can launch a game, save launch options or pre-launch scripts, with no key press, because the host does not gate those callbacks. It cannot answer a question for the user: `Dialog.respond(1)` counts only after an accept press the host saw (Enter, Space, pad A, a click or a touch) and after 300 ms, and the extension consent, removal, command-setting, open-link and run-command questions are drawn by the console's own window and answered only by keys that window receives (r3-RT-1, fixed in hardening round 2; the notice with the author on first use is phase 5). Your own themes are marked by the "yours" badge in the theme picker. A notice (a Dialog with Cancel as the default) on the first activation of a user theme is **planned, not built**. Landlock for the whole process is a later option.

### 3.13 Assets, fonts, sounds, media

- Static art uses relative `@image-url("...")` literals inside theme files; overridable art uses `Lco.asset(slot)` (3.1). `Lco.icon(name)` reads the `icons/` folders of the theme and its extends chain, then `lco/icons`; no built-in icon set exists yet, so an unknown icon gives the placeholder (a set with notices is phase 6).
- Per-game media comes from Rust (`MediaSet`), never from theme paths; the fallback order per role is the manifest `[media.fallback]`, else (as built, `crates/lco-api/src/media.rs`) tile, then cover, then hero, then banner, then a generated gradient; the blurred hero is made from the hero, else from the cover. The trailer is only `has_video`: a video kind belongs to the phase 5 trailer work. A game never has an empty `tile`. Art under 16 px on a side counts as not given; art over 2048 px is scaled down keeping its aspect; `hero-blur` is made by Rust at 48 px; `MediaSet.has-hero-blur` and `tile-generated` (also on `Game`) say whether they exist.
- Fonts are imported from the theme's `fonts/`; shipped themes use OFL or Apache fonts only (no console fonts). Sounds are silent unless supplied; shipped ones are original or CC0. Controller glyphs are the app's own lettered glyphs following the pad family; packs can be dropped into `user-assets`.
- Asset caps (warnings): image 4 MB, audio 3 MB per file, theme package 20 MB, video clip 12 MB.

## 4 Route and layer vocabulary

Closed for 1.x; minor versions may add entries (a theme that does not know one gets the base screen). `Nav.route` is a page; `Nav.layer` is the top of a stack above it. Every id has a file `screens/<id>.slint` (3.4).

| Id | Kind | What it shows | Data | Filled in |
|---|---|---|---|---|
| `home` | page | shelves of games, hero, status bar | `Library.shelves/recent/favourites`, `selected`, `Session`, `System` | 3 |
| `library` | page | tabs and a grid or list of the current view, sort and filters | `Library.*` | 3 |
| `collection` | page | one category or playlist (param = collection id) | `Library.games`, `view-*` | 3 |
| `hidden` | page | hidden games with Unhide | `Library.games` (view kind hidden) | 3 |
| `game` | page | selected-game view: art, title, buttons, headline fields, video slot | `Library.selected`, `Actions.game`, `Video` | 3 (fields grow in 5) |
| `details` | page | every field, description, screenshots, panels | `GameDetail`, `Panels.game` | 3 (basic), 5 |
| `search` | page | query and live results | `Search`, `TextEntry` | 3 |
| `settings` | page | the settings form (pages as tabs) | `Forms` (owner `settings`) | 3 |
| `theme-picker` | page | installed themes, variants, palettes, font scale, motion scale, diagnostics | `Themes` | 3 |
| `extensions` | page | extension list, state, enable, settings, consent | `Extensions` | 3 |
| `properties` | page | a game's editable properties | `Forms` (owner `properties:<key>`) | 3 (skeleton), 4 |
| `categories` | page | create, rename, delete, reorder categories and playlists | `Library.collections` and its callbacks | 4 |
| `discovery` | page | shelves of the Discovery Center | `Library.shelves` (kind discovery), `reroll` | 14 |
| `stats` | page | charts and sessions | `Stats` | 10 |
| `achievements` | page | one game's achievements | `Achievements` | 12 |
| `reader` | page | manuals and magazines | `Reader` | 13 |
| `attract` | page | screensaver | `Attract`, `Video` | 14 |
| `splash` | page | launch splash until the game window appears | `Session.splash` | 7 (basic text in 3) |
| `theme-builder` | page | live parameter editor | `Forms` (owner `theme:<id>`) | 6 |
| `credits` | page | assets and licences | `Panels.page` | 6 |
| `main-menu` | layer | system menu (Playing Now, Home, Library, Settings, Power, extension entries) | `Actions.main`, `Nav.roots` | 3 |
| `context-menu` | layer | actions for the selected item | `Actions.menu` | 3 |
| `submenu` | layer | second level (Add to category, extension groups) | `Actions.menu` (depth 2) | 3 |
| `add-to-category` | layer | pick categories (multi) | `Picker` (owner `add-to-category`) | 3 |
| `power` | layer | Exit, Sleep, Restart, Shut down, Log out | `Actions.power`, `Dialog` | 3 |
| `dialog` | layer | confirm, info, error, progress | `Dialog` | 3 |
| `picker` | layer | choose from a list (runner, extension prompts) | `Picker` | 3 |
| `osk` | layer | on-screen keyboard | `TextEntry` | 3 |
| `text-entry` | layer | one-line text field with the keyboard (rename, form text) | `TextEntry` | 3 |
| `filter` | layer | facet panel with chips | `Library.facets/filters` | 4 |
| `pause` | layer | pause overlay over a game | `Actions.pause` | 11 |
| `toast` | always on | notifications, never takes keys | `Toasts` | 3 |

**Phase 3 base theme must implement every row marked 3**, with mock-data cases for each, and the placeholders listed as "later" are not routes the app can reach yet (they are absent from `Nav.roots` and `Actions.main`). Theme builders see them in `lco-theme screens` so the four console themes plan for them. **The `panel` route is also unreachable until phase 10 (first planned for phase 4; moved, phase 4 spec 3.7):** no screen opens an extension panel yet and the route is wired to no entry point (the base panel page scrolls with the focused row, caps text at 12 lines, and B leaves it). `Nav.go` and `Nav.open-layer` refuse a route or layer outside the phase 3 set with "not available in this version"; `filter` (phase 4) and `pause` (phase 11) are refused. (Phase 4 fills the layer `filter` and the route `categories`; since then the app refuses only `pause` (phase 11) and the routes `discovery`, `stats`, `achievements`, `reader`, `attract`, `theme-builder` and `credits`.)

## 5 Theme API 1.0

### 5.1 Ownership

**Rust owns:** the route stack and the layer stack and which layer gets keys; every model and the selected game; sort, filters and search state; settings values and persistence; launch, stop and tracking; key repeat; asset resolution, sounds and video decoding; focus memory per screen (`Nav.remember`); toasts timing; every action's behaviour. **The theme owns:** the layout of every screen and layer, how roots are presented, where focus goes inside a screen, scrolling and pinning, animation and transitions, how many columns, what is a page and what is a panel, and the key handlers inside its focus scopes. A theme never writes state that must survive a swap, never opens a layer by itself (it asks Rust), and never reads files.

### 5.2 Models (all in `api.slint`)

Games are rows of `Game` (small), the selected one is a `GameDetail`. Read the file for exact fields; the rules that are not obvious from the types:

- **Identity**: every callback takes `Game.key`, never an index or Lutris id. Row order is the app's; selection by index is only `Library.select(i)` for the current `games` list, everything else is by key (`select-key`).
- **Unknown, loading, value**: `Field.state`. A field with no value from any source is `unknown` and is either not in the list or in it with `state = "unknown"`; the theme hides or shows an em dash and never reflows. Numbers are never defaulted. `stale` means shown from cache while the source is unreachable; `overridden` means the user set it; `provenance` is the display line ("Steam, 2 days ago").
- **Fields**: `group` places a field (`badges`, `stats`, `details`, `about`, `system`, `achievements`, `links`, or an extension's own). A theme renders the groups it knows and sends the rest to a generic details list, so a new field never breaks a theme. `kind` picks the widget (chip, bar, text...).
- **Core field table (decision r10-AD-4).** The user asked for some facts to show directly and others behind a Details button. The split is data, not a per-theme guess: it is this table. **Direct** = groups `badges`, `stats` and `achievements`, drawn on the selected-game view. **Behind Details** = groups `details`, `about`, `system` and `links`, drawn by the Details route. The extension host's registry (`lco-ext` `registry::core_fields`, with `order` and `direct()`) is this table, and a test (`manifest.rs the_core_field_registry_is_the_table_in_the_spec`) compares them. The lco-ui builders (`api/fields.rs`, `api/mock.rs`, which still use group `about` for genre and developer) and `themes/base/screens/details.slint` follow in phase 5; until then the base details screen draws every field in one list. A theme that wants another split changes only how it draws groups, not what is in them.

| Field id | kind | group | order | shown |
|---|---|---|---|---|
| `playtime` | duration | stats | 10 | direct |
| `last_played` | date | stats | 20 | direct |
| `disk_size` | number (formatted size, labelled install size) | stats | 30 | direct |
| `hltb_main`, `hltb_plus`, `hltb_complete` | duration | stats | 40, 41, 42 | direct |
| `protondb_tier` | tier | badges | 10 | direct |
| `controller_support` | chip | badges | 20 | direct |
| `maturity_rating` | chip | badges | 30 | direct |
| `edition` | text | badges | 40 | direct (hidden when unknown) |
| `genre` | list | badges | 50 | direct |
| `achievements` | progress | achievements | 10 | direct |
| `developer` | list | details | 10 | Details |
| `publisher` | list | details | 20 | Details |
| `franchise` | text | details | 30 | Details |
| `release_date` | date | details | 40 | Details |
| `short_description` | text | about | 10 | Details |
| `game_modes` | list | about | 20 | Details (PLAN decision: modes show by default and store features sit behind a second line; checked against the user's pictures in phase 5) |
| `features` | list | about | 30 | Details |
| extension fields `x.<ext>.<name>` | as declared | as declared, else `details` | after core fields | Details unless the group is one of the direct groups |

The test theme will draw a Details view from this table when the builders follow it (phase 5 test: the conformance theme asserts that no `details`-group field appears in the direct groups).
- **Actions**: core and extension actions arrive merged in one ordered list per scope (`Actions.game`, `menu`, `main`, `power`, `pause`). A new action therefore appears in every theme's menus with no theme change. `group = "primary"` marks what a theme should draw as buttons.
- **Media**: `MediaSet` roles are closed (`tile cover logo hero hero-blur banner icon`), with `has-*` flags and `credit`. `tile` always exists. The pre-blurred hero comes from Rust. (Slint 1.19.0 has `backdrop-blur` on a `Rectangle`: Skia and femtovg draw it, the software renderer does not, and it re-reads every pixel under the rectangle on each redraw; its cost on the real GPU is a phase 6 measurement. The base theme dims instead of blurring.)
- **Forms**: settings, properties, extension settings and theme parameters are all `Form`/`FormRow` (5.3).
- **Sections** serve Home shelves, grouped views, playlists and Discovery.
- **Badges**: `Badge.key/kind/tone` are open; an unknown badge is a generic pill with `label`. Which badges exist is decided by the app (and later by rules); the theme only decides how they look.
- **Late data**: rows are replaced in place. A theme must not cache a row or a field list. Rust guards late updates per game (8, K6): an update for game A never overwrites the row of game B, and an update older than the current generation is dropped.

### 5.3 Forms and text entry

`Forms.current` is one page-tabbed form chosen by the route (`settings`, `properties:<key>`, `ext:<id>`, `theme:<id>`). Row kinds: `section info readonly toggle choice multichoice number slider text secret path color button link`. Toggles, choices, numbers and sliders change through `Forms.set-*`, `choose`, `toggle-choice` and `step`; text, secret, path and colour rows call `Forms.activate(id)` and Rust opens the **TextEntry** layer with the right key layout. The theme draws the keyboard from `TextEntry.keys` (rows of keys with `label`, `action`, `wide`, `kind`) and calls `TextEntry.press(action)` for a key or `TextEntry.type(text)` for physical keyboard text. Layouts: `text email number url path hex password`; pages `alpha symbols numeric` (the **symbols page** is what launch options need: K4). Secrets are masked (`TextEntry.secret`) and never sent back to a theme (`FormRow.secret-set` only). Settings, the extension manager's consent screen, Properties and theme parameters therefore need no custom UI in any theme.

### 5.4 Key map

**One key path:** Rust owns the layer stack, the theme owns the zones, and only the top layer gets keys (checked by `lco_themes::conformance`). Rust converts pad and keyboard input into Slint key events (`KeyPressed/KeyReleased` with `text` = the `Key` constant; auto-repeat generated by Rust at 400 ms then 100 ms with `event.repeat = true`). Rust also normalises keyboard aliases first, so a theme sees only these:

| Input | Slint key | Meaning |
|---|---|---|
| D-pad, left stick | `Up Down Left Right` | move |
| A / Enter | `Return` | accept |
| B / Esc | `Escape` | back, close the top layer |
| X / F2 | `F2` | secondary: sort, favourite, backspace in the keyboard |
| Y / F3 | `F3` | search; space in the keyboard |
| Start (menu button) / Menu key / Shift+F10 / F10 | `Menu` | **context menu** of the selected item; "done" in the keyboard |
| Guide / F1 (Tab: see below) | `F1` | **main menu**; brings the console forward when a game is in front (Rust) |
| Select / View | `F4` | view options: filter panel, sort, details |
| LB / RB | `PageUp / PageDown` | tabs, pages, blades |
| LT / RT | `Home / End` | first / last, or a theme's own use |
| L3 / R3 | `F7 / F8` | free for themes |
| Printable keys | the character | typed into `TextEntry` when active; on Home and Library the theme calls `Search.begin(text)` (a typed letter starts a search) |
| Backspace | `Backspace` | delete in text entry |
| Right stick | no key | `Input.right-stick-x/y` (analog); the reader makes the events only while the console window is the active one, and the app feeds the two properties from them (zero when the pad goes away or the window loses the focus) |
| `/`, Ctrl+F | text `/` / Ctrl+F | the theme calls `Search.begin("")` |

Host-level (never reaches the theme): hold B for 1.5 s (back or close layer), hold Select+Start for 3 s (safe mode), Ctrl+Alt+Shift+F12 (safe mode). F5 to F7 have no host meaning (L3 and R3 send F7 and F8 to the theme).

**As built (r19-SR-8):** Tab is not normalised to `F1`; Rust passes `Tab` through and the base theme accepts `Key.F1` and `Key.Tab` (and `F10` for the context menu) itself. Select and Start arrive on the release of a tap under 600 ms with no Select+Start chord; LT and RT send `Home`/`End`, L3 and R3 send `F7`/`F8`.

Rules: while `TextEntry.active` no letter is a shortcut (F-keys still are); `Nav.close-layer()` on Escape in every layer; Start and Guide are never both "menu". Pad input drives the console only while its window is the active window (phase 2 behaviour, unchanged); the hint bar comes from `Input.hints`, built by Rust from the route, layer and `Nav.zone`. **The hints are Rust's labels** for the key map above; a theme that binds a key differently still shows Rust's label until a theme-supplied override exists (phase 6).

**Layers (r6-ST-8).** Rust owns the layer policy: `Nav.open-layer` from a theme is refused for every layer except `main-menu`, `context-menu` and `power`, and nothing opens over a modal layer. Who opens what and who answers:

| Layer | Opened by | Keys |
|---|---|---|
| `main-menu`, `context-menu`, `power` | the theme (`Nav.open-layer`) or the host | the theme draws and moves; Rust runs `Actions.invoke`; Escape and B close |
| `submenu` | host only (`Actions.open-sub`) | same |
| `dialog` | host only (a question) | the theme draws it; Rust gates the answer (minimum time on screen plus a host-seen key); B is Cancel |
| `picker`, `add-to-category` | host only (Picker data) | the theme draws; Rust takes pick, toggle, done and cancel |
| `osk`, `text-entry` | host only (a `TextEntry`) | Rust owns the text and the cursor |

**Who acts on a key, by layer (r6-ST-8).** The host (before any theme): hold B 1.5 s, hold Select+Start 3 s, Ctrl+Alt+Shift+F12, dev-mode F5 to F7. Rust policy (`THEME_LAYERS`, `MODAL_LAYERS` in `hub.rs`): a theme may open only `main-menu`, `context-menu` and `power`; nothing opens over a modal layer; `Dialog.respond` is gated (api.md, Safety). The theme: every other key, in every layer, including B on a layer it drew. The difference between the two text layers (`hub.rs`, `open_text`): `osk` is the layer for the search page's keyboard (owner `search`); `text-entry` is the layer for every other text field (a launch option, a category name, a setting). Both are modal and both set `TextEntry.active`.

### 5.5 Focus contract

Rust never inspects theme focus, with one exception: `Nav.zone` is an in-out property that Rust reads back. The read points are `ApiHost::zone()` (`crates/lco-api/src/host.rs`), called from the refresh that builds the hints (`fill.rs`, `h_zone_and_running`). So the hint bar follows the zone only after the next refresh, not in the same frame the theme changes it; a theme must set `Nav.zone` before the key press that causes the refresh. A theme-supplied hint override (a theme draws its own hint text) is optional and later (phase 6); until it exists the bar shows Rust's labels for theme-specific bindings. The theme keeps one active focus scope per layer, the top layer wins, and `lco-focus()` puts focus in the right place after any change (page, layer, swap, reload). Pointer clicks never steal focus from the zone model. A theme reports `Nav.zone` when the active zone changes (so hints follow) and calls `Nav.remember(screen, index)` and `Nav.recall(screen)` to restore a position when returning. Helper functions for row, grid and list focus math (clamp, wrap, pinned-slot scrolling) are in `@lco/nav.slint` and reuse the tested logic of `lco-input::nav`; they are optional.

### 5.6 Media and video

`Video` is the one host-wide decoder (trailer, micro-trailer or video snap) exposed as an image `frame` with a `fade` already computed from the slot's delay and fade settings. A theme draws it in its own rectangle and calls `Video.request(slot, key)` when the slot's game gets focus and `Video.release(slot)` when it loses it. The manifest `[media.slots.<name>]` holds sources order, `delay_ms` (default 1500), `fade_ms`, loop, audio policy and fit. Rust enforces: one playing video; stop when the window is inactive or hidden, when a game runs, when `Motion.reduced` (a still instead), when a modal layer is open; decode off the UI thread (a frame-rate cap for the decoder is chosen in phase 5; no cap is promised by the manifest, which has no `anim_hz_cap`). **Trailer rule (K8, also PLAN phase 5):** the trailer is behind a setting, off in test mode, paused while the window is inactive or a game runs, and it does not count in the idle-CPU rule (the idle target is measured with no video playing). **Test mode (`LCO_TEST_MODE=1`) never starts a decoder** so goldens stay deterministic and idle CPU stays near zero (K8). A looping video is a user setting "Background video" (default on once phase 5 lands). Phase 3 only provides the global and the host plumbing; frames arrive in phase 5. **Ambient animation rule (phase 6):** every ambient or looping animation in a theme (pulses, drifting backgrounds, marquees) is finite or stops when the host says the console is idle. `Motion.scale` and `Motion.reduced` exist; a host idle flag does not exist yet and is added (additively) in phase 6 before the console themes are built. The decoder, not the theme, decides the video frame rate.

### 5.7 Compatibility rules

- **Additive only inside major 1.** New struct fields are added at the end; new globals, callbacks, route and layer ids, field ids, badge keys, action ids and string values in open vocabularies are added in minor versions. Nothing is renamed, removed or retyped. Open vocabularies are strings so a new value cannot break an old theme.
- **Version numbers:** `Lco.api-major/api-minor` mirror `api.slint`. A theme written for a newer minor than the app gets `api-minor-newer` and, if it then fails to compile for a missing global or field, the error message says which version added it.
- **Golden theme per version:** `themes/_golden-api1/theme.slint` (touches every contract global) must compile and instantiate against every later 1.x `api.slint`; CI runs it through the normal loader. When 1.1 adds a global the golden for 1.0 stays unchanged and a golden for 1.1 is added.
- **Struct layouts** are not visible to introspection, so they are guaranteed by the single shared `api.slint`. The Rust side builds each struct from typed Rust mirrors in `crates/lco-api/src/mirror.rs`. **What the interpreter checks (slint-interpreter 1.19):** it fills struct fields that are missing from a value with their defaults (`fill_missing_struct_fields`), so a mirror that forgets a field is **not** rejected; it rejects only a key that is not a field of the struct or a value of the wrong type. The guard against a forgotten or renamed field is therefore the test `mirrors_match_api_slint` (`contract_tests.rs` of lco-api), which parses `api.slint` and compares field names and coarse types with the mirrors, plus the test that populates every global against the golden theme.
- **Bump rules:** minor bump = any addition; major bump (never planned) = anything else, with the two latest majors supported at once.
- **Single writer:** `api.slint`, `theme.schema.json`, `extension.schema.json` and `protocol.md` have one owner (the lead agent). Build agents propose changes in a short note to the lead; they never edit these files.

### 5.8 Widget library (`@lco/widgets.slint`, `nav.slint`, `glyphs.slint`)

Optional for themes, mandatory for the base theme (which is why they get tested). The widget agent writes them to these names (signatures are the agent's; additions stay additive). All widgets take colours, sizes and durations as `in` properties, never as a global, so any theme can restyle them.

`Focusable` and `RingFrame` (outline widths, two-colour double ring, optional pulse), `Tile` (tile image with fallback, badge slots, running dot, dim for hidden), `CoverArt` (cover-fit, centre-crop, letterbox, generated style), `HRow` (pinned-slot or free scroll, clipping, wrap, held-stick repeat), `VGrid`, `ListRow`, `Pill`, `Button`, `Toggle`, `Chip`, `FieldList` (renders `Field`s by kind and group, unknown fields into a generic list), `ActionList`, `FormList` (renders a `Form`), `PanelView` (renders `Panel`s), `ScrimGradient`, `HeroBackdrop` (crossfading hero with blur layer and scrim), `VideoSurface` (frame with fade-in and fallback to hero), `ProgressRing`, `RunnerBadge`, `HintBar` (renders `Input.hints` with `Glyph`), `Glyph` (own original button glyphs), `Marquee`, `ToastStack`, `DialogShell`, `OskGrid` and `Keycap`, `PageTransition` (opacity and translate, durations through `Motion.dur`), `Skeleton`. `nav.slint`: `clamp-step`, `grid-move`, `pinned-scroll`, zone helpers. `glyphs.slint`: glyph sets for xbox, playstation, nintendo, generic (original shapes: letters and simple geometry, no console trade dress).

### 5.9 The four console themes fit the API (no special-case code)

Checked against the console specs. "Rust change needed" is always none; a lint in CI fails any theme-id string in Rust.

| Console look | Layout and navigation in the theme | API used |
|---|---|---|
| Switch (`switch`): one row of large tiles with a ring, applet icons below, fifth tile clipped | `HRow` pinned-slot row over `Library.recent`; Left/Right moves; ring through `RingFrame`; Y (F3) opens search; applet row from `Nav.roots`; motion numbers in `[[param]]`s | `Library.recent/selected-index/select`, `Nav.roots`, `Search.begin`, `Params`, `Motion` |
| PS5 (`ps5`): top tabs, row of game tiles that expand into a hub with hero art, Control Center card | tabs = `Nav.roots` with LB/RB; hero and logo from `selected.media`; hub buttons from `Actions.game`; Control Center from `Actions.main` + `System` | `Library.shelves/selected`, `GameDetail.media`, `Video` slot `tile` |
| PS4 (`ps4`): one tile row, content strip below the focused tile, detail page opened by holding or pressing Down twice | the theme's own key handling decides; the page opens with `Nav.go("details", key)`; folders = `Collection` kind category | `Library.*`, `Nav.go`, `Panels` |
| Xbox 360 (`xbox360`): five vertical blades with rotated tab text, rows inside, LB/RB or Left/Right to change blade | blades = `Nav.roots`; PageUp/PageDown and Left/Right both switch; rows = `Library.shelves`; the Guide panel = the `main-menu` layer | `Nav.roots`, `Library.shelves`, `Actions.main` |

All four use `Library.selected`, `Actions`, `Forms`, `Toasts`, `Dialog` for the rest, and fall back to `base` screens for anything they do not implement. No console logos, sounds or fonts ship; the audit script (9.5) enforces it.

### 5.10 The pause layer and the in-game overlay (known gap until phase 11)

- The `pause` layer (4) is drawn by a theme **only when the console is the window on top**, for example when the console takes the focus back from a game. While a game is in front, nothing a theme draws is visible.
- The **in-game overlay** (the panel over a running game) is the separate Python/Qt process `the-earlier-overlay` until phase 11 (PLAN decision 11). It is themed only by the token set (`contracts/tokens.*.json`), not by the public theme format. **Known gap:** a theme's look does not reach the overlay. At 3e41f80 `lco-ui` does not write `tokens.json` either (nothing in the crates writes it), so the overlay shows the built-in defaults.
- **Reserved for phase 11 (additive API change, nothing exists yet):** an optional `[overlay]` table in `theme.toml` (which screens or tokens the theme offers the overlay) and an overlay token export written from the active palette. Both are additions inside theme API 1.x (5.7); no field is reserved in `theme.schema.json` today.

## 6 Extension host

Normative text is [docs/extensions/protocol.md](extensions/protocol.md) and the schema. This section gives the design reasons and the build structure.

### 6.1 Principles

Out of process (a crash, a hang or a leak cannot hurt the console); declarative first (settings, actions, fields, panels are data, so every theme draws them and a controller can drive them); host-owned secrets, cache, rate limits and offline behaviour; launching and listing never depend on an extension; no UI code from extensions; honest about what is not enforced. D-Bus is not the extension transport (no per-extension lifecycle or timeouts); it stays for the overlay and the app's own control interface. WASM (Extism, which pins wasmtime 49) is deferred until a real sandbox need appears and could not watch files anyway.

### 6.2 Crate `lco-ext` and modules

`manifest.rs` (parse, validate against the schema and the extra rules), `discover.rs` (folders, `.lcox`, watcher, id clashes), `supervisor.rs` (spawn in its own session and group, `PR_SET_PDEATHSIG`, kill group, idle stop, backoff, crash counter, stale-group sweep at start from a pid file in `$XDG_RUNTIME_DIR`), `rpc.rs` (line framing with a 4 MiB cap, id map, per-method timeouts, `$/cancel`, notification dispatch, one reader and one writer thread per extension), `broker.rs` (`host.http`, `host.exec`, `host.paths`), `secrets.rs` (Secret Service over zbus; opt-in 0600 file fallback), `settings.rs` (manifest settings to `Form`, config file, `visible_if`), `consent.rs`, `registry.rs` (field registry, action registry, `trait MetadataSource`; the planned `ActionProvider` and `LibrarySource` traits were not built; the process adapter is one more implementation, so merge, cache and UI never branch on built-in versus extension), `scheduler.rs` (dwell, priorities, cancel on selection change, per-extension concurrency, token bucket), `cache.rs` (`cache.db`, media files by sha256), `host.rs` (the host: lifecycle, reliable events through the queue in state.db, the calls the app makes), `metadata.rs`, `merge.rs` and `media.rs` (field merge and media downloads), `paths.rs`, and the `lco-ext` binary (`check`, `run`, `pack`, `install`, `remove`, `list`, `enable`, `disable`).

### 6.3 Built-in sources use the same traits

The Lutris-DB reader (playtime, last played, runner, platform) and the local disk-size scan are ported to `MetadataSource` in phase 3 and shown through the same merge and cache, as the proof that nothing special-cases extensions. Core actions (Play, Stop, Favourite, Hide, Properties, Add to category) are registered in the same `ActionRegistry` as extension actions.

**What this proves and what it does not (r6-SE-12).** The built-in Lutris source is a **trait test, not a protocol test**: the built-in readers call the Rust trait (`MetadataSource`; the `LibrarySource` and `ActionProvider` traits were planned but not built) directly and do **not** go through JSON-RPC, so they prove that merge, cache and UI do not branch on built-in versus extension, but not the wire protocol. **No trait exists yet** for achievements, panels and the event subscriber, so later phases must add the trait first and not write ad-hoc code in `lco-ui`. The protocol is proven only by the fake extensions (`extensions/tests/`) and the example (`extensions/examples/hello-metadata`) in the hidden tests. The traits `AchievementSource` and `PanelProvider` and the `ui_bridge` they need arrive with phases 12 and 11; until then achievements and panels are exercised through the protocol only.

**Playtime for Steam-runner games.** The Lutris reader reports Lutris's own playtime and last-played. Steam-runner games show **no playtime until the Steam source exists** (phase 5): Lutris does not know the time spent in Steam, and a 0 would be made up (5.2).

### 6.4 Things the research left open, decided here

- **Process-tree kill**: own session and group, parent-death signal, kill-on-exit, startup sweep (`feat-extension-api` "Missed").
- **Reliable `game.stopped`**: queued in state.db until acknowledged (Ludusavi must not miss a stop).
- **Merge precedence**: priority, then newest `as_of`, user override above all, provenance kept (protocol.md 11.4).
- **Brokered HTTP only protects extensions that use it**; redirects are re-checked per hop; the manifest says which hosts. An extension that opens its own sockets is outside the broker, and the consent text says so.
- **Secrets reach the process in clear text** once requested; stated in the consent screen; keys are never in `initialize`, logs or caches.
- **Play actions and launch actions** (Playnite's `GetPlayActions`) are a phase 7 contribution kind; the protocol reserves `launch` permission and `game.starting`, nothing more.
- **Declarative HTTP sources** (a manifest-only ProtonDB with no process) are **not** in 1.0; a process extension of 20 lines does the same and keeps one mechanism. Reserved key `[[http_source]]` for a later minor version.

### 6.5 What the planned extensions need (checked against protocol 1.0)

| Extension | Kinds | Needs | Fits? |
|---|---|---|---|
| ProtonDB, HowLongToBeat (metadata) | metadata | `network`, `x.*` or core fields, ttl, negative cache | yes |
| Steam store, SteamGridDB, IGDB, ScreenScraper (metadata and media) | metadata | `network`, secret keys, media roles, rate limits | yes for covers, logos, heroes and screenshots; trailers are only mp4 or webm files in 1.0 and the Steam store gives HLS, so its extension returns no trailer until the phase 5 media job (segment fetch or ffmpeg remux) |
| Steam local (library, importer) | library, events | `fs_read`, watch folders, `library.invalidate`, `process` kept alive (`idle_exit_s = 0`) | yes |
| Lutris services, Heroic backends | library | `spawn`/`exec`, long-running jobs | yes |
| Achievements (Steam, GOG, Epic, RA) | achievements | `fs_read` or `network`, secrets, `signin` state | yes |
| Ludusavi | actions, events | `spawn` (host.exec), reliable `game.stopped`, `long_running` actions with progress | yes |
| Manuals, media sources | metadata | media role `manual`, `network` | yes (an HLS trailer is refused, protocol.md 8.3: there is no segment fetch or clip job until phase 5) |
| Stats sources (MangoHud CSV...) | later minor | would add a `stats` kind; additive | yes (additive) |
| RetroArch pause adapter, emulator definitions | later minor | reserved; additive | yes (additive) |

## 7 state.db

### 7.1 Files and rules

`state.db` is opened and migrated only by the `lutris-console` process. `lco-ext run` and `check` use a throwaway state db, and `lco-theme` never opens it.

`$XDG_DATA_HOME/lutris-console/state.db` holds user-owned state; `$XDG_CACHE_HOME/lutris-console/cache.db` holds disposable answers. SQL: [0001_init](state-db/0001_init.sql) (migration bookkeeping, `game_identity`, `game_key_alias`, `kv`, `theme_store`), [0002_organizing](state-db/0002_organizing.sql) (statuses, tags, custom fields, merged fields, sessions skeleton and `play` view, achievement summary, filter presets, playlists, badges), [0003_extensions](state-db/0003_extensions.sql) (extension state, consent, reliable events, private kv, library records), [0004_hardening](state-db/0004_hardening.sql) (the `play` view returns NULL, never 0, when nothing is known), [cache-0001](state-db/cache-0001.sql). **[verified]** all the files apply cleanly in order with the sqlite3 CLI, the unique and foreign-key constraints reject the cases they are meant to, and the `play` view returns sessions.

- WAL, `foreign_keys = ON`, busy timeout 5 s on every connection; one connection per thread. The console is the main writer; `lco-ext install`, `remove`, `list`, `enable` and `disable` open the same file through the same code (same pragmas, same migration when the file is older) for short writes of extension rows, so an install while the console runs may migrate it and write a `state.db.bak-v<old>` copy (`lco-ext run` and `check` use a scratch folder; `lco-theme` never opens it).
- Migrations are numbered files embedded in the binary; each runs in one transaction; before a migration the file is copied to `state.db.bak-v<old>` (three kept); the database never goes down in version (a newer file than the app understands is opened read-only and the app says so).
- A corrupt or unreadable file is renamed `state.db.bad`, and its `-wal` and `-shm` files go with it (`state.db.bad-wal`, `state.db.bad-shm`), so commits that were only in the WAL can still be salvaged by opening the `.bad` file; the newest valid `state.db.daily-<YYYYMMDD>` or `state.db.bak-v<old>` copy is restored (changes since that copy are lost), and only if none is valid a fresh file is made. A toast at start says which, and what is lost, also when an `lco-ext` command opened the file first (it leaves the kv row `last_restore_notice`; the console shows it once and removes it). Lutris data is never touched.
- Lutris stays the source of truth for games, installed, runner, platform, favourite (`favorite` category) and hidden (`.hidden`) and user categories; they are written only through `lco_core::categories`. A user category named "Favorites" is not the favourite flag.
- pga.db is attached read-only (`mode=ro`) for queries; any write through it must fail (tested).
- Orphans: rows for identities that vanish from Lutris are kept; identities are marked `missing` after two consecutive scans without the game and `retired` only on identity reuse or by an explicit user "clean up" (never automatic deletion, never on a single failed read).

### 7.2 Stable game identity (finding K5)

`game_key` is minted once (`g1-` plus 16 hex characters from the OS random source) and stored in `game_identity`; every other table and every theme callback uses it. A reused Lutris id gets a **new** key; a game whose Lutris id changed keeps its key.

**Fingerprint** of a Lutris row: `svc:<service>:<service_id>` if `service_id` is non-empty, else `slug:<slug>`. The runner is not part of it (Lutris blanks it on uninstall); an older `slug:<slug>:<runner>` still matches and is rewritten at the next scan. The config name (`configpath`, `<slug>-<timestamp>`) is kept as `detail` and is only a tie-break: a reinstall with a new config name keeps the key. The scan computes the whole assignment first (shifted ids keep their keys), counts uninstalled rows as seen, and refuses a library root other than the stored one. A key minted for a reused id has `cats_stale = 1` until the old game's Lutris category rows are cleared; this is set only when slug and config name both differ (any runner), and more than 3 such ids (or over 5 % of the games) in one scan is another library, not reuse: nothing is deleted.

**Scan** (each time the library loads; pure function over `(rows, identities)`, unit-tested):

1. If the Lutris read failed or returned zero rows while identities were active: do nothing.
2. For each row: find the active identity with `(source = lutris, source_id = id)`.
   - Found, fingerprint equal: keep the key; update name, slug, `last_seen`; clear `missing_*`.
   - Found, fingerprint different (id reused or config replaced): mark that identity `retired`; look for a `missing` identity of the same source with the same fingerprint (the game moved to a new id) and re-bind it; otherwise mint a new key.
   - Not found by id: look for exactly one identity of the same source with the same fingerprint whose `source_id` is absent from this scan and re-bind it to the new id (database rebuilt, ids renumbered); otherwise mint a new key.
3. Active identities not seen: `missing_scans += 1`; at 2, `state = missing` (kept in the library UI as unavailable only if an extension library source says so; Lutris games that are gone simply disappear from lists, with their state kept).
4. Keys never change when a game is renamed.

`game_key_alias(old_key, new_key)` keeps old keys resolving after a merge or split (phase 8). Library-source games (extensions) get identities with `source = <source id>` and the same rules with the extension's stable `id` as `source_id` and a fingerprint of `id`. **Tests**: id reuse gives a new key and does not inherit tags; renumbered ids keep keys; a failed read changes nothing; two consecutive misses mark missing and a return restores the same key.

### 7.3 Where each later phase writes

Organizing (phase 4): `game_state`, `tag`, `game_tag`, `custom_field_*`, `filter_preset`, `playlist*`, `badge_def`. Metadata (5): `field_value` (merged, with `override`), plus `cache.db`. Sessions (10): `play_session`, `play_external`. Achievements (12): `achievement_summary`. Extensions (3): `ext_*`, `library_record`. The Lutris helper writes Lutris only.

### 7.4 Rule format (for phase 4; reserved here so migrations and the field registry do not change)

One JSON language for filters, presets, smart playlists, badges, discovery shelves and attract sources: `{"all"|"any"|"none": [node]}` or a leaf `{field, op, value}`. Fields live in namespaces `core.* lutris.category state.* play.* meta.* custom.<key> ach.*`; ops `eq ne lt le gt ge in contains starts_with between is_null age_gt age_lt in_playlist`. One Rust field registry (key, label, type, SQL fragment, ops) feeds the compiler, the filter UI, grouping and sorting; extensions add fields to it by id. The compiler emits one parameterised `SELECT` (field names looked up, never concatenated; depth and node caps). Unknown field means false; `play.*` is the only playtime source ("unknown means hidden, never 0").

## 8 Phase 2 findings: status against the code, and who fixes what

**Historical.** This section was the work split for the build that is finished. Do not read it as the current plan: the current state of every finding is in `docs/final-round.md` and `docs/hardening/`. The rows are kept so a reader can see what was asked. Note on 8.3 row K4: the risk named there is gone: M0 passed, the on-screen keyboard has a symbols page for launch options (`themes/base/screens/osk.slint`) and Start opens the actions menu (K3), both in 3e41f80 (README key table).

Method: every item of `LEDGER.json` (30 tracked) and the earlier notes in `review-notes.md` were checked against the code at `3804a9a` (reading the code, `git diff bf97005..246fe79`, and the test scripts; nothing was run unless stated). `242b44f` and `246fe79` fixed some; the ledger itself was last updated at `bf97005` and is out of date for those.

**Owners.** *fixes agent*: `crates/lco-core`, `crates/lco-desktop`, `crates/lco-input`, shell test infrastructure (`tests/integration-core`, `tests/golden/run.sh`, `tests/e2e/focus.sh`, `tests/install-test.sh`, `tests/fixture`, `Makefile`). It does not touch `crates/lco-ui` or `themes/`. *migration agent*: `crates/lco-ui` and `themes/base` (it is rewriting the state and controller code onto the API anyway, so UI findings are fixed there once, not twice).

### 8.1 Fixed already (verified by reading; re-check in the gate)

| Id | Finding | Evidence |
|---|---|---|
| K2 | Pad Start, X, Y reach the UI | `PadEvent::{Secondary, Search, Start}` in lco-input; router maps them (ledger: fixed) |
| CW-1 | broken `config.toml` silently overwritten | `Config::quarantine` (242b44f) called from `main.rs:246`; unit test `quarantine_keeps_the_broken_file` |
| SP-01 | Monitor row empty / clears the output | `output_list` keeps the configured value and refreshes when Settings opens (`ctl.rs:174, 619, 629`, test at `ctl.rs:2032`) (246fe79) |
| TS-3 | `check-all` cannot pass | gate runs `readback.sh` separately and `integration-core` skips the ignored round-trip test; confirm the hard-coded count of 42 is gone |
| (flags) | second Favourite/Hide press while one is in flight | test `a_second_flag_press_while_the_first_is_in_flight_is_ignored` (246fe79). Not the same as ST-1 |

### 8.2 To the **fixes agent**

| Id | Finding | Where | Done when |
|---|---|---|---|
| K1 | Stop refused for umu/Proton games: `STEAM_ENV_VARS` (`SteamAppId`, `SteamGameId`, `STEAM_COMPAT_*`) in any member's environ means "Steam", but umu sets them for every Proton game | `lco-core/src/tracker.rs` `looks_steam`, `STEAM_ENV_VARS` | A group is Steam's only when a Steam client ancestor exists (the `steam` client binary by `/proc/<pid>/exe` or comm, `reaper`, `steam-launch-wr`) or the game's runner is `steam`. `UMU_ID` in a member environ or an `umu-run` process in the group marks it non-Steam unless a Steam ancestor exists. Tests: fake `/proc` with umu env and no Steam ancestor is stoppable; with a Steam ancestor is not; `runner = steam` is not. The env vars alone never decide |
| ST-4 | the ancestor check can never match `steam-launch-wrapper` (comm is cut to 15 chars) | `tracker.rs:341`, `STEAM_ANCESTOR_COMMS` | compare `steam-launch-wr` or read `exe`/`cmdline`; the unit test uses the real truncated comm |
| ST-5 | the ancestor walk climbs through the console's own ancestry | `tracker.rs:333` | walk stops at the wrapper's parent boundary; ancestors at or above the console's pid are ignored; test: console started from Steam, a Lutris game is stoppable |
| ST-2 | no test for a Wine/Proton game that ignores SIGTERM under the real wrapper | `lco-core/tests/hidden_launch.rs` | integration scenario: fixture game traps SIGTERM, has a double-forked child; expect `killed` non-empty, `group_empty`, bystander alive |
| DK-1 | `WindowsRunner` fallback can never work (`Match` declared with `i32`, KWin returns `u32`) | `lco-desktop/src/activate.rs:246` | field is `u32`; the private-bus stand-in uses the real signature `a(sssuda{sv})`; `nested_activate.sh` run once and the runner line checked |
| SP-07 | idle CPU only partly fixed: SDL poll unchanged, `measure.sh` cannot see the causes | `lco-input/src/reader.rs` (wait loop), `tests/perf/measure.sh` | the SDL wait blocks on a wake-up or waits at least 1 s with a stop flag; `measure.sh` runs the real services on the fixture; before and after numbers recorded in `docs/` (target under 0.2 % of a core idle). Reader thread only: about 20 wake-ups/s idle and about 250/s while a pad is active. Measured in hardening round 2 on a release build: 0.12 % of one core idle (`tests/perf/script-measure.sh --bin target/release/lutris-console`) |
| K7 | fixture has no favourite and no Steam game; readback and `nested_activate.sh` outside the gate; `tests/golden/real.sh` has a hard-coded scenario list | `tests/fixture/seed_lutris.py`, `Makefile`, `tests/golden/real.sh` | fixture seeds a favourite, a hidden game and a Steam-runner game (ids 900000+); both scripts in `check-all`; scenario list derived from the directory |
| TS-4 | golden scripts ignore `run-hidden`'s exit status; `--only X --update` re-baselines stale renders | `tests/golden/run.sh` | non-zero exit fails; `$OUT` cleared first; `--update` copies only rendered scenarios and prints a diff summary |
| TS-7, r2-TE-1 | `focus.sh` can print PASS after only part of it ran and ignores `run-hidden`'s exit code; `nested_activate.sh` can pass on partial results | `tests/e2e/focus.sh:93`, `lco-desktop/tests/nested_activate.sh` | require rc 0 and an exact list of PASS labels with a final `PASS complete` line written only at the end of the inner script |
| r2-TE-2 | `check-all` runs `install-test` against a release binary nothing in the gate builds | `Makefile` | `release` is a prerequisite, or the test builds it, or takes `--binary` |
| r2-PR-4, r2-TE-5 | the focus test depended on an untracked test client outside the repo | `tests/e2e/focus.sh` | as built: the client is `tests/e2e/focus-client/`, built into `target/focus-client` (or `FOCUS_DIR`); `focus.sh` exits 2 with a clear message when it is missing |
| r2-TE-7, TS-9 | fixed sleeps and single-shot expectations made the e2e scripts load-sensitive | `tests/e2e/*.sh`, `crates/lco-ui/src/e2e.rs` | as built: polling `wait toast`, `wait log`, `wait file-has` and the other `wait` words; a few sleeps stay on purpose (the chord holds are real durations, and three pauses in `extensions.sh` that hide a timing race, see `docs/hardening/r2-tests.md` TS-9) | (these files do not exist any more, deleted 2026-12-19)

### 8.3 To the **migration agent**

| Id | Finding | Where (today) | Done when |
|---|---|---|---|
| K3 | Guide, Start, Tab and F1 all open the main menu; the game context menu has no key | `ctl.rs map_key`, `state.rs` | the key map of 5.4: Start = `Menu` = context menu, Guide/Tab/F1 = main menu; e2e covers both; README table updated |
| K4 | text entry only for search; global shortcuts hijack typing; OSK has no symbols page | `state.rs osk_layout`, `ctl.rs map_key` | `TextEntry` global with layouts and pages (5.3); typing never triggers a shortcut; a launch-options string with `-`, `/`, `%`, `=`, `"` can be entered; golden of the symbols page |
| K5 | console data keyed by Lutris id | everything keyed by `game.id` in lco-ui | `Game.key` from `lco-state` identity (7.2) is the only handle in models, callbacks, running-game mapping and the `started` set; no `HashMap<i64, ...>` of console data survives |
| K6 | late metadata has nowhere to land: `Ctl::sync` reruns only on key or dirty tick; text rows have no per-game guard | `ctl.rs sync` | a push path: `Hub::patch_game(key, generation, patch)` sets the row in the shared `VecModel` and, if that game is selected, the `GameDetail`; a stale generation or a different selected key is dropped; test with an update arriving after the selection moved |
| K8 | a looping trailer clashes with the idle-CPU rule and makes goldens non-deterministic | spec | `Video` plumbing honours 5.6: off in test mode, paused when inactive, behind a setting; closes fully in phase 5 when frames exist |
| ST-1 | no guard against a second Stop while one runs; a second SIGTERM makes lutris-wrapper kill the tree | `ctl.rs` `Action::Stop` | in-flight set by group uuid; the button shows "Stopping" and ignores presses; cleared from `Bg::Stop`; test |
| ST-3 | UI says "Stopped {name}" when nothing was stopped; `desktop::stop` re-implements the outcome mapping | `lco-ui/src/desktop.rs` | uses `StopResult::outcome()` and `StopOutcome::message()` |
| US-1 | B on Settings does nothing after Settings > menu > Playing Now > game > B | `state.rs open_game` | the return target is not overwritten when the current screen is Settings; test |
| US-2 | menu navigation leaves search and the OSK active on the wrong screen | `state.rs` menu handling | closing search/OSK on menu navigation; test |
| US-3 | Play can emit `Launch` twice | `state.rs` | Accept on Play ignored while a launch for that id is pending; repeat events for Accept dropped; test |
| UC-2 | focus return skipped in realistic cases: the input check resets at launch, and the launch timeout forgets the game | `ctl.rs` launch path | `input_since` resets when the game first appears running; the timeout does not drop `started`; clicks count |
| r2-PR-1 | Start opens the main menu over the on-screen keyboard instead of closing it | `state.rs handle` | with the new key map: Start in the keyboard layer = done (spec) |
| TS-1 | e2e Stop scenario passes even if Stop does nothing | `tests/e2e/run.sh` | uses a long sleeper so only Stop ends it, and asserts the marker shows signal 15 |
| TS-2 | second `expect log activate` is vacuous (cumulative log) | `tests/e2e/run.sh` | `expect log-count` or a log reset command |
| TS-6 | e2e masks the production wake-up path and the real focus logic | `crates/lco-ui/src/e2e.rs` | no drain in the script timer; pad events go through the `Router` | (these files do not exist any more, deleted 2026-12-19)

Also from `review-notes.md`: "Menu key clash" is K3. The remaining items of the 49 `low_untracked` entries are not carried; the migration agent reads the list while rewriting the touching code and fixes what it meets, noting each in its commit message.

## 9 Tests

### 9.1 Principles

All GUI runs are hidden (`tests/bench/run-hidden.sh`: nested `kwin_wayland --virtual`, private bus, private runtime folder, fixture HOME). No real power or session calls, no real Lutris data, no real games (fixture ids at 900000 and above), no input to the real desktop. Extension tests run only repo extensions under `extensions/` inside that harness; the network is a local mock server; no real key is ever used. `/tmp` is a 16 GB RAM disk: no cargo targets or worktrees there. Test mode (`LCO_TEST_MODE=1`) keeps fakes on, video off, secrets in a fake store.

### 9.2 Themes

1. **Golden screenshots** per theme, screen and variant at 1920x1080 and 2560x1440 with mock data (bundled fonts, fixed clock, frozen animation), in the nested session with `skia-software`, pixel tolerance as today.
2. **Conformance test** (`lco-theme conformance`: every route and every layer, at 1920x1080 and 1280x720, in four data cases: normal, empty, one game and long names; `make check` runs it on `base` only) for every theme. `lco-theme check` instantiates with mock data in these cases: normal (42 games), empty, 1 game, 5000 games, long names, right-to-left names, no art, one running, hidden games, no trailer, unknown fields; call a key sequence; assert no panic, no binding-loop warning, `lco-focus()` works after create, **every interactive element is reachable and B always leaves a layer or the page**, no text on any route or layer is smaller than the window height / 50, and no game name is given a box wider than half or taller than a third of the window (the conformance driver checks the keys, the text floor and the name boxes; the element-level reachability of item 9 is not built).
3. **Broken-theme fallback tests**: syntax error, missing global export, a contract global redeclared with another type, missing `lco-focus`, import escape, image escape, extends cycle, missing screen, failing screen, missing asset, API major mismatch, a binding loop in the first frame (validator timeout), a theme that hangs. Assert: previous theme stays, per-screen fallback works, diagnostics carry `file:line:col` and the right code, startup falls back to `base`, safe mode when `base` is broken, boot guard after two failed starts.
4. **API compatibility**: the golden theme per version loads against the current `api.slint`; the Rust mirrors populate every global without an error. The mock records the (global, property) pairs it sets, and the contract test lists its allow-list (`Params.*`, `Themes` palette items). The generated golden themes 1.0 and 1.1 with the `members-1.0.txt` snapshot are the contract check.
5. **Swap and reload**: 100 swaps among themes with route, layer and selection restored each time; live reload keeps state; memory growth bound (M0).
6. **Hosting**: container host and fallback host both pass the swap test (catches a Slint upgrade).
7. **Perf** (reported, not gating in CI; list rows are cheap but not free: `HRow` and `VGrid` make one Rectangle and one conditional repeater per game, and with 5000 games the debug interpreter build needed 1.09 s to set up and 0.34 s per key press): compile time, first frame after a swap, frame CPU in the nested session; the 240 Hz GPU number is a live-round item.
8. **Params**: resolution order golden files (manifest, variant, palette, overrides), clamping, bad target, switching variant is a property change with no recompile (counter on the compiler).
9. **Element-level mechanism (decision, not yet written at 3e41f80).** The check "every interactive element is reachable" and the theme lint use `i-slint-backend-testing` and its `ElementHandle` (find elements by type or id, read their state, send events). It works only when the compiled code carries element debug info (the crate's own docs say how to switch it on); whether the interpreter path can emit it was not tried. The conformance test at 3e41f80 drives key sequences and checks routes, layers and focus, not elements one by one.

### 9.3 Extension host (fake extensions in `extensions/tests/`)

Handshake; call; unknown method (-32601); per-call timeout kills and the host stays alive; crash isolation and the backoff schedule; auto-disable after 5 failures in 10 minutes; kill of grandchildren and kill-on-host-exit; stdout flooding; a line over 4 MiB; malformed JSON; `$/cancel`; api major refusal; unknown-field tolerance; `host.http` allowlist, redirect hop check, size and time caps, rate limit, cache hit while the mock server is down, never replacing a good cached body with an error; `host.exec` allowlist and option-injection guard (`-x` rejected in a positional placeholder); `host.secret.get` only for declared secrets; secrets absent from logs, caches and `initialize`; settings round trip and `visible_if`; consent required, re-asked when permissions change; reliable `game.stopped` after a crash and a restart; library source list, missing and returning records; metadata merge and override precedence; negative caching; offline: every screen model renders from the cache with the network blocked; the example extension installs, updates and is removed with the app running; manifest schema tests with the positive and negative samples used in this spec.

### 9.4 state.db

Migrations 1 to 4 on an empty file and on files made by the earlier migrations (phase 2 never wrote a `state.db`); backup copies; corrupt file recovery; identity scenarios of 7.2; `ATTACH mode=ro` write rejected; WAL with a concurrent reader; the `play` view.

### 9.5 Licence and trade-dress audit

`scripts/audit-assets.py` (written in the hardening pass, wired into `make theme-check` and `make audit-assets`; checks the notices, licences and names of every shipped theme, `themes/base/NOTICE.md` included): every theme asset, font and sound has a licence entry in `ASSETS-LICENSE`/`credits`; no file name or string from a forbidden list (console trademarks, store names) in shipped themes; no image or font whose hash is in a deny list; a lint over Rust sources failing on a theme-id string literal outside tests.

**What the gate really checks (r6-SF-13).** The idle-CPU cap is 900 ms of CPU per 60 s (`make check-slow`), not the 0.2 % target (that is tracked under r23-GP-6). There is no K8 trailer state-machine test until phase 5. There is no separate phase 2 golden set: the goldens were re-baselined against the theme-driven UI in phase 3 and the old ones cannot be recovered. Goldens grow with every theme; with the four console themes (phase 6) render all scenarios of a theme in one process, fix 1920x1080 as the golden size, and keep unshipped themes out of the gate.

### 9.6 Gate

`make check-all` runs unit tests, hidden e2e, the focus e2e, goldens, the theme and extension suites above, the integration tests, the install test and the strict docs check. It must pass before each merge; the lead runs it on the integration branch at the end. The long suites (60 s idle CPU, theme swap memory and its leak self-test) are not in it: they run in `make check-slow`, or as a last step with `SLOW=1 make check-all`.

## 10 Work split, order, done criteria

**Historical** (10.1 and 10.2). The agents, milestones and the M0 spike describe how phase 3 was built; they are not a plan for later phases. 10.3 is the done rule phase 3 was checked against.

### 10.1 Agents and ownership

| Agent | Owns | Delivers |
|---|---|---|
| **lead** (this spec) | `themes/lco/api.slint`, `themes/_golden-api1/`, `docs/phase3-spec.md`, `docs/themes/theme.schema.json`, `docs/extensions/*`, `docs/state-db/*`, `PLAN.md` | draft contracts (additive-only inside major 1), spec |
| **engine** | `crates/lco-themes/` (loader, validator, params, `host.rs`, `host.slint`, the mirrors in `crates/lco-api/src/mirror.rs`, `lco-theme` CLI, live reload, safe mode, boot guard) | 3.1 to 3.12, 5.7 tests |
| **widgets** | `themes/lco/{widgets,nav,glyphs}.slint`, `themes/lco/fonts/` (planned for phase 6, not in the tree at 3e41f80), `docs/themes/` authoring guide and API reference generated from `api.slint`, `lco-theme new` scaffold template | 5.8, guide |
| **migration** | `crates/lco-ui/`, `themes/base/` | Dracula rebuilt as `base` on the API, every row marked 3 in section 4, `wire()`, `Hub`, fixes of 8.3 |
| **state** | `crates/lco-state/` | 7.1 to 7.2 |
| **host** | `crates/lco-ext/`, `extensions/` | section 6, protocol tests, example |
| **fixes** | `crates/lco-core`, `lco-desktop`, `lco-input`, test infrastructure | 8.2 |

Directories are disjoint. Anyone needing a change in a contract file sends the lead a note. Worktrees under `.worktrees/<name>`, branches `phase3-<name>`; commits are small and logical; merges into `phase3` by the integrator after `make check-all`.

### 10.2 Milestones

- **M0 spike (engine, first, gates the rest, hidden nested session):** `host.slint` with `ComponentContainer` plus `create_embedded` on the real `lco-ui` window with monitor choice; focus after swap (`lco-focus`); real SDL key events with repeat and `KeyReleased` into an embedded theme; `PopupWindow` and `TextInput` inside it; frame cost of a heavy interpreted theme (60 images, shadows, a 1080p image as video frame) against the compiled one, software and Skia/wgpu in the nested session; 100 swaps and memory; relative font import warnings; `Lco.asset()` returning images; explicit edition; the fallback host; the child-process validator; `ComponentDefinition` `Send`-ness. **Go/no-go**: if hosting breaks or the interpreted cost is unacceptable, stop and re-plan (compiled themes plus the declarative path). Real-monitor 240 Hz numbers cannot be measured hidden and are queued for the live round.
  **What M0 used and measured (r6-SF-14).** No numeric pass/fail thresholds were written down before M0; "passed" meant that hosting, focus after a swap, real key events with repeat, popups and text input, 100 swaps and the fallback host all worked in the nested session without a crash or a hang. The numbers that exist: a 1052-line UI compiles in about 20 ms (research prototype); tiny test themes swap in about 2.5 ms in the same window; a 100-swap run prints the process memory after each swap (`crates/lco-themes/examples/hosted_swap.rs`), with the **acceptance bound of 3.8 (growth under 20 MB after 100 swaps)** never turned into an automatic assertion. A real theme, a heavy theme and the 240 Hz frame cost were not measured. (these files do not exist any more, deleted 2026-12-19)
  **Thresholds now fixed for the live check** (defaults, chosen here): on the real DP-2 (2560x1440, 240 Hz, HDR on, VRR automatic) with the `base` theme and then each console theme built in phase 6. **Frame time and swap memory decide the engine:** frame time p95 at or under 4.2 ms (one 240 Hz frame) while moving focus and while a theme swap fades; no more than 2 missed frames in a 60 s scroll; memory after 100 swaps at most 20 MB above the first swap. **Idle CPU is reported, not a gate for the engine:** it is compared with the 0.8 % measured at the phase 1 live check, with its own target of at most 0.2 % of a core (README Idle cost has the numbers), and a miss does not trigger the fallback. **Fallback if frame time or swap memory fails:** compiled themes plus the declarative path (manifest data) for the shipped console themes, keeping the interpreter for user themes. **When it is asked:** this check is a one-off exception to the one-round rule (like the pad-takeover spike): it is asked once, before phase 4 builds on the interpreted themes, so a failure re-plans after phase 3 and not after twelve phases. If the user declines (final-round question Q-3), the builder carries on, and a failure found in the final round re-plans every themed screen.
- **M1 engine** (after M0): loader, validator, params, swap, live reload, CLI, safe mode, tests 9.2 (1 to 3, 5, 6, 8).
- **M2 widgets and API mirrors** (parallel with M1): `widgets.slint`, `nav.slint`, `glyphs.slint`; the `api/mirror.rs` mirrors and the "populate every global" test (9.2 item 4).
- **M3 migration** (after M1 skeleton and M2 skeleton): `base` theme with every screen marked 3, `wire()`, Hub with push path, the 8.3 fixes. Goldens regenerated and reviewed by eye.
- **M4 state** (parallel from the start) then **host** (needs state for consent and events): section 6 build order: (1) traits and registries with the two built-in sources ported, (2) manifest parser and validator, (3) supervisor and rpc with the fake extensions, (4) broker, cache, scheduler, (5) settings, secrets, consent, (6) events and reliable queue, (7) extension manager screen in `base` and the CLI, (8) example installed live in the hidden run.
- **M5 fixes** (parallel from the start; merges first because it is small).
- **M6 integration** (lead or integrator): merge in the order fixes, state, engine, widgets, host, migration; run `make check-all`; fix conflicts; update README and `docs/api.md`.
- **M7 docs**: theme authoring guide, extension author guide (from protocol.md), README, PLAN update.

### 10.3 Done criteria for phase 3

1. `lutris-console` runs with the current look as the `base` theme through the interpreter, no special-case path; `make check-all` green.
2. A second theme (a test theme in `themes/` or a user folder) changes layout and navigation, is switched at run time from Settings with Keep/Revert, survives a restart, and a broken variant of it is rejected with clear messages and the app keeps the previous theme (hidden e2e).
3. The golden theme compiles and populates; `lco-theme check` passes on `base` and fails with the documented codes on each broken sample.
4. The example extension installs, shows consent, runs, supplies a field shown under Details, and survives uninstall and reinstall with the app running (hidden e2e); fake extensions pass the 9.3 suite; a source that is down serves cached values.
5. State.db migrations, identity tests and the 8.2 and 8.3 items pass; the ledger is updated by marking each item with the commit that fixed it.
6. Docs: authoring guide, extension guide, README, PLAN.

## 11 Unverified and open

- Real GPU cost of interpreted themes at 2560x1440@240 on the real monitor, and HDR behaviour: live round.
- Whether `ComponentDefinition` can compile on a worker thread (decides if in-process compile can move off the UI thread): M0.
- Memory growth over many swaps; relative font import deprecation warning; edition setting API: M0.
- The exact `create_embedded` signature in 1.19 and its stability across a minor Slint upgrade: pinned, wrapped, tested in CI.
- The Secret Service write/read on this KDE setup (ksecretd answers on the session bus per research; no read or write has been done): host agent in the hidden session with a private bus stand-in, live check later.
- Steam client binary detection for K1 (`exe` path) on the user's machine: fixes agent reads `/proc` in the fake tree; the real tree is only read by the live check.
- Console look numbers (PS5, PS4 entirely inferred; Switch only HOME measured): phase 6, calibrated with the user's own references.
- Navigation choices that may disagree with the user's expectations (Xbox Left/Right versus LB/RB, PS4 launch without detail, Y as search on Switch) become theme parameters in phase 6 and are confirmed in the final live round.
- **Safe-mode and escape paths, with the safe default of each (r6-SF-16).** None of these has been exercised on the real desktop with a pad; the hidden tests cover the unit parts only.
  - *Pad-only escape:* hold Select and Start for 3 s opens the safe-mode screen (`lco_themes::panic`, fed by `PadEvent::Held`; unit test for the timing). The screen is compiled in the host, uses only arrows, A and B, and its safe default is **Use default theme** (`base`). Not run in any hidden e2e at 3e41f80.
  - *Back escape:* holding B for 1.5 s closes the top layer or goes back, before any theme sees the key. Safe default: the layer closes.
  - *Keyboard chord:* Ctrl+Alt+Shift+F12 opens the same screen; read from raw winit events; the handler and the screen opening were not exercised in a hidden run.
  - *Theme switch and revert:* a switch from the picker asks "Keep this theme?" (buttons Keep and Revert) and reverts by itself after 15 s without an answer; the new id is saved to `ui.toml` only after Keep. Safe default: **revert**. Checked hidden (`make e2e-themes`); not checked on the real display at 240 Hz, HDR or VRR.
  - *Boot guard:* two unfinished starts in a row start `base` and say "Theme X did not start". Safe default: `base`. Cleared only when the theme answers `lco-focus()` (3e41f80).
  - Live checks for all of these are rows in `docs/final-round.md`.
- The meaning of "the user's three recent requests" in PLAN.md is the lead's reading of the briefs (the selected-game view, the theme system with four console themes, the LaunchBox and Playnite features with the extension API); correct it if the user means something else.

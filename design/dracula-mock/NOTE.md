# Dracula look, static mock (phase 2a)

Open the pages in any browser, or run `./render.sh` (headless Electron, offscreen, nothing shown) to rewrite `renders/*.png` at 2560x1440; `python3 -I compare.py` rebuilds `compare/*-vs-ogui.png`. `gen.py` writes the HTML from the Lutris library (read-only pga.db, covers copied to `assets/`). `tokens.css` holds all custom properties, `screens.css` the layouts. 1rem = 16 OGUI logical px and the root font size is 100vh/50, so everything scales like Godot's canvas_items stretch (factor 1.8 at 2560x1440).

## What each screen copies from OGUI
- **home**: hero over a #343646 card strip (hero 52% / strip 48%, measured from screenshot01), 200x300 cards at radius 26 with 30px gaps, focused card raised 40px and scaled 1.02 with ray overlay, search bar top-left (48px), bell/help/gear cluster top-right, 45px floating context bar (hints left, clock centre, quick-menu hint right).
- **library**: search + tab bar with LB/RB bumpers and pink 3px underline on the active tab, 6-column grid (30px column gap, 16px row gap, 100px top margin), second card focused and raised, third row cut off behind the context bar, thin scrollbar.
- **game** (derived from the scene file, no screenshot exists): hero on the top half at 0.667 opacity, #343646 lower half, big centred title as logo, PLAY NOW (gradient, focused) and the #444759 pill with controller profile, settings, more, 100px apart and centred across the seam.
- **menu**: 280px left panel, square except the bottom-right corner, inset 70px above the context bar; Playing Now gradient card, HOME / LIBRARY (focused, gradient fill) / SETTINGS / POWER over a blurred, scrimmed home screen.
- **quick**: 300px right panel, status row, icon row, Playing Now header, expandable cards (focused one has the 2px purple outline, toggles and sliders in purple), collapsed card at the bottom, over a blurred game.

## Deliberate deviations
- Centre of the context bar shows clock + controller icon and count instead of clock + battery %: this is a desktop PC.
- Cards: Lutris covers are 3:4 (264x352); they are cropped to 2:3 with object-fit cover.
- Library grid is centred in the wider 16:9 canvas (OGUI's screenshots are left-aligned in a 16:10 design); strip tab names are All / Recent / Wine / Steam / Native instead of Installed / All / Favorites / Collections.
- Focus shadow also gets a faint purple glow (0.22 alpha) so the god-ray focus reads on a 2560 screen; OGUI uses a plain grey shadow.
- Icons are Lucide-style outlines (ISC licence, redrawn inline); OGUI uses filled icons. Controller glyphs (A, B, guide) are my own drawings.
- Quick panel content is Linux-relevant (MangoHud, VRR, FPS limit, GPU power limit, Controllers with the GameSir G7 Pro) instead of OGUI's handheld power tools; the Playing Now icon is the game cover in a circle, not the red gamepad placeholder.
- Menu/quick over a blurred home or a blurred cover: a real in-game backdrop is not possible from Electron (see PLAN.md).
- **Game page extra line** (playtime, last played, runner) under the title is a deliberate addition: lutris-gamepad-ui shows playtime today. It is marked in game.html.
- Menu text sizes were tuned down to 0.9rem after comparing with the screenshots.

## What is faked
- **Hero art** is the game's Lutris cover scaled to full width, blurred and darkened with a gradient into the strip. Lutris banners are only 184x69 and unusable. It looks soft and pixelated by nature.
- **Logo** is the game title in large bold Open Sans (game page, Playing Now card). Real hero and logo art from SteamGridDB will replace both later.
- Library, playtime, last played and runner are real (pga.db); the clock (9:41pm), controller count and quick-panel values are placeholders.

## Known remaining differences
OGUI's real hero art is sharp and colourful, so the mock's top half is still softer (blurred cover fill). The god-ray overlay is subtle.

## Credits
Dracula palette (MIT). Design inspired by OpenGamepadUI (GPL-3.0); no OGUI image, icon or sound files are used. Open Sans (OFL). Icons after Lucide (ISC).

## Changes after review
Extra renders: `game-long`, `menu-long`, `quick-long` (worst-case title "eFootball PES 2021 SEASON UPDATE") and `game-pill` (pill button focused, tooltip, contextual hints). The library and home also show missing-art cards: "PES 2021 SETTINGS", The Witcher 3 and Uncharted have no cover in Lutris; eFootball and Vampire are forced to "no art" in the mock to test the fallback (gen.py, `cover=False`).

### Applied
- **Home**: strip scrolls so the focused card sits at 33% of the width with a partly visible previous card and a peeking trailing card (`--focus-index`, 250 ms ease-out transition). Hero darkening cut (left gradient only a small bottom-left scrim for the title, top 0.25, bottom fade 0.6), saturate 1.3, brightness 1.1. A crisp cover "poster" sits on the right of the blurred fill so the hero reads as art. Hero title block lower-left (fake logo: title, hours, runner badge). Search field: weight 400, 1rem, 20rem wide, lighter text. Icons: heavier (stroke 2.6, filled bell, help and gear), tighter cluster.
- **Library**: tabs 1.05rem, inactive 0.85 opacity, active bold with 0.25rem underline and no raise; bumpers unrotated; column gap 1.625rem; grid pushed down so the raised first row clears the tab bar; the grid viewport is clipped at the context bar so no half-hidden third row; scroll track with accent thumb and a "2 / 42" counter; focused card gets a 0.2rem gradient ring and a caption (title + runner badge); unfocused cards dimmed to 0.84 brightness.
- **Cards**: missing-art fallback (gradient, initial, title clamped to 4 lines). Covers use `object-position: center top`. Focus glow cut to 0.12.
- **Game**: title sized by length, 2-line clamp, max 70vw, letter-spacing dropped above 20 chars; logo 3.4rem, PLAY NOW 14x4rem, pill tighter with heavier icons; meta line replaced by three chips in `--text-dim-on-surface`; hero blur 1.6rem, opacity 0.85; pill focus ring + tooltip + "Open / Move / Back" hints in `game-pill`.
- **Menu**: playing card 7.5rem with clamped logo (font size by length), buttons 2.4rem/1rem, gap 0.9rem, status row 2.1rem; backdrop hides search and top-right icons, blur 0.5rem, scrim 0.3; backdrop and strip use the running game (Tekken 7) so it matches the Playing Now card.
- **Quick**: rows 1rem/500, header 1.3rem/500 with ellipsis (`min-width:0`), sub-label 1rem; open card border `--surface-raised` with a darker fill; focused row has a 22% gradient fill plus a 2px outline; toggles 3x1.4rem (off = `--surface-raised`, on = accent with dark knob); slider track `--surface-raised`; chevron 1.6rem; collapsed card padding 0.6rem.
- **Context bar**: hints 1rem/600, glyphs 1.6rem, bottom 1.2rem, side margin 0.9375rem; hints are different per screen (library has tabs and search, quick has toggle/adjust/close, game-pill has open/move/back); guide button is a ring glyph; A/B/X/Y letters are dark on the fills.
- **Contrast**: new `--text-dim-on-surface` (#98a6d8) for secondary text; `--text-dim` (#6272a4) kept for decoration. Focused button label is `--text-on-accent` (#15161b) on the gradient.
- **Tokens**: `--screen-margin` 0.9375rem, `--font-weight-bold` used by tabs, buttons, titles; new `--hero-blur*`, `--text-on-accent`, `--context-bar-bottom`, `--glyph-x/y`, `--font-size-hint`; `--scrim` 0.3.
- Status rows in the side panels no longer repeat the clock (it is in the context bar).

### Rejected or changed, with reasons
- **Hero blur 0.15rem (fidelity)** vs **1.6rem (usability)**: the cover is 264 px wide, scaled about 10x; sharp it is blocky noise. Used 1.2rem plus a crisp poster. Real hero art removes this.
- **Strip at 55% / bar bottom 1.5rem (fidelity)**: with 300 px cards the cards would run 1.5rem into the bar. Used a 50/50 split and bar bottom 1.2rem so cards clear the bar by about 1.2rem (usability asked for 0.9rem).
- **Context-bar text 0.8rem (fidelity)** vs 1rem (usability): took 1rem for couch legibility; this is a deliberate departure from OGUI's size.
- **Menu buttons 0.8rem / 2.1rem (fidelity)**: used 1rem / 2.4rem (usability floor).
- **Library grid top 8.5rem and a title line above the bar**: two rows would no longer fit above the bar. Grid starts at 7rem; the focused title is a caption on the card instead.
- **Fit-contain cover over blurred copy**: breaks the full-bleed OGUI look; only `object-position: center top` is used.
- **Game page "Inherited from Lutris" launch options**: marked "later" by the critic and not part of this static mock.
- **Gear focus ring on the top-right icons**: only one focus owner per mock; the focus-ring pattern is shown on the game page pill instead.
- **"Compact" density variable**: `--card-w` already drives it; not rendered.
- **Distinct "Guide" logo**: a plain ring glyph (own drawing), since the real Xbox logo is not drawn.
- Focus colour contrast: white label kept out; dark label used (small deviation from OGUI, which uses white).
- Kept deliberate deviations: clock/controller instead of battery, outline icon style, purple glow (reduced), fake hero and logo.
- Top-right icons in the app sit on a dark plate (readability on bright hero art and on grid cards scrolling under them) and the help icon is an outline circle; the mock has neither plate nor filled disc.

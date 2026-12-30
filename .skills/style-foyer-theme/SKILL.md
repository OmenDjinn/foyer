---
name: style-foyer-theme
description: Changes the colours, text sizes, shapes, widget looks and animations of a Foyer (lutris-console) theme, and gives the theme settings the user can change. Use it for recolouring, a light or dark look, focus rings, transitions, moving backgrounds, or when widgets show the wrong colours.
license: GPL-3.0-only
---

# Style and animate a Foyer theme

Colours, corners, text size and times are data in `theme.toml`. Screens read them from the globals `Tokens` and `Motion`, the ready-made
widgets through `Style.st`. So most of a new look is one table.

## You need

- A theme that passes the check (skill `start-foyer-theme`).
- The keys: `"tokens"` and `"motion"` in `docs/themes/theme.schema.json`.

## Steps

1. Change the colours in `[tokens]`: first `background`, `surface`, `surface-raised`, `text`, `text-dim`, `accent`, `text-on-accent`, then
   `ring-from` and `ring-to` (the frame around what has the cursor). Take the pictures again before you touch a `.slint` file.
2. Change shapes: `radius`, `radius-panel`, `radius-button`, `ring-width`, `lift` (how much a chosen cover grows; 1 is not at all), `font-size`. Small capsules
   (the tabs of the filter, `Pill`, `Chip`, `Toggle`) stay round: their shape is fixed in the widgets.
3. In your own elements use `Tokens.NAME`, never a colour written out.
4. Give the widgets `st: Style.st`. Without it a widget has its own purple default. The small ones, such as `ProgressBar` and `CoverArt`, have no
   `st` and take their colours one by one: `fill: Tokens.accent`.
5. Set the times in `[motion]`, and use them:

   ```slint
   animate x { duration: Motion.move; easing: ease-out; }
   ```

6. Fade a page or panel in with `opacity: root.shown;` (`Page` counts it from 0 to 1).
7. Set `[confirm]` too: the app's own question box takes those colours.
8. Check, take pictures, and look at a run with movement: `preview.sh MY-THEME --motion 1`.

## Example

`theme.toml`, a warm light look and a setting for the accent colour:

```toml
[tokens]
background = "#f4efe6"
surface = "#ffffff"
surface-raised = "#ece4d6"
text = "#2b2620"
text-dim = "#6d6459"
accent = "#b4532a"
text-on-accent = "#ffffff"
ring-from = "#b4532a"
ring-to = "#e09a5f"
radius = 6

[[param]]
key = "stripe"
label = "Colour of the stripe"
kind = "color"
default = "#b4532a"
section = "Dashboard"
```

A stripe that takes that colour, slides in and stands still for a user without movement:

```slint
import { Lco, Motion, Params } from "@lco/api.slint";

export component Stripe inherits Rectangle {
    in property <bool> open;
    height: 6 * Lco.px;
    width: root.open ? 400 * Lco.px : 0px;
    background: Params.color("stripe");
    animate width { duration: Motion.panel; easing: ease-out; }
}
```

## Settings of your theme

A `[[param]]` in `theme.toml` appears in Settings › Customization by itself. Kinds: `toggle slider select color text font image`. Read it with
`Params.flag(key)`, `Params.num(key)`, `Params.text(key)` or `Params.color(key)`. `section` chooses the page: `"Dashboard"`, `"Game page"`, `"Attract mode"`,
`"Movement"`, `"Profile"` or `"Accessibility"`. More in `docs/themes/guide.md`, "Parameters: from `theme.toml` to a screen".

## Movement that never stops

A drifting background keeps the graphics card busy. Use `Ambient` of `@lco/page.slint`: it stops when nobody has pressed anything for a while,
and for a user without movement.

```slint
import { Ambient } from "@lco/page.slint";
import { Tokens, Lco } from "@lco/api.slint";

export component Drift inherits Rectangle {
    clock := Ambient { }
    Rectangle {
        x: clock.phase(20s) * root.width - self.width;
        width: 300 * Lco.px;
        height: root.height;
        background: Tokens.accent.with-alpha(0.06);
        opacity: clock.strength;
    }
}
```

## Common mistakes

- **Purple widgets**: `st: Style.st` is missing.
- **Text too small on a television**: use `Math.max(Lco.min-text(), 24 * Lco.px)`, or `Look.size(24)` of the starter.
- **Fixed times such as `200ms`**: they ignore the user's setting. Use `Motion.dur(200)` or one of the ready times.
- **Text on a picture**: put a plate between them, as `screens/game.slint` of the starter does: `background: Tokens.surface.with-alpha(0.86);`. Look at the
  picture `game.png`, whose background is bright on purpose.
- **A light look in which menus are lost**: `scrim` is what lies between a page and a menu. Make it dark enough also in a light look, for example
  `"#2b262099"`, or give the panel a border with `Tokens.line`.
- **`token-unknown`**: the name under `[tokens]` is not one the app knows. Look in the schema.
- **`[[variant]]` and `[[palette]]`**: the schema has them, but `Themes.set-palette` is not answered in version 0.2.3. Use a `select` setting instead.
  How a dark mode switch is done shows `themes/iris/theme.toml` (`key = "dark"`) with `themes/iris/components/look.slint`.

## Check the result

- The check has no `token-unknown` and no `param-invalid`.
- In the pictures every text can be read, also over a bright picture, and it is always clear what has the cursor.
- `keys.txt` meets all expectations with `--motion 1` as well.

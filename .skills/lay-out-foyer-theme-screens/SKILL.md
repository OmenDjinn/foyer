---
name: lay-out-foyer-theme-screens
description: Adds or changes pages, menus and controller navigation in a Foyer (lutris-console) theme. Use it when a theme needs a new page, another layout for Home, the library or a game, when focus or a button does nothing, or when button prompts are missing or wrong.
license: GPL-3.0-only
---

# Lay out pages and navigation

The app decides which page (`Nav.route`) and which layer over it (`Nav.layer`) is open. The theme has one screen for each. The screen that
is in front has the keys. Every controller button arrives as a key.

`Page` in `@lco/page.slint` does the hard part: it takes the keys when its page comes to the front and turns them into callbacks. Make it
the root of every screen.

## You need

- A theme that passes the check (skill `start-foyer-theme`).
- [references/places-and-keys.md](references/places-and-keys.md): every page, layer, key and known zone.

## Steps

1. Make the file `screens/NAME.slint` or `layers/NAME.slint` with a component that inherits `Page`.
2. Give it its place: `route: "library"` for a page, `layer: "power"` for a layer, `route: "home"; page: "NAME"` for a page of your own.
3. Say where the cursor is with `zone`: a short word such as `"grid"` or `"list"`. The prompts follow it.
4. Answer the callbacks you need: `left right up down`, `activate` (A), `secondary` (X), `tertiary` (Y), `options` (Start), `view`
   (Select), `shoulder` (LB -1, RB 1), `trigger` (LT -1, RT 1). B leaves by itself.
5. If a widget should have the cursor, give it the keys: `focused => { grid.take-focus(); }`. The widget then calls back: `activated`,
   `menu`, `cancelled`, `edge`. Its `cancelled` must leave the page: `Nav.back()`. To take the keys back call `root.lco-focus()`.
6. Add one line to `theme.slint`, with the id written out:

   ```slint
   if Nav.route == "library" : LibraryScreen { route: "library"; width: root.width; height: root.height; }
   ```

7. Add the id to `[screens] implemented` in `theme.toml`, or a page of your own to `[screens] pages`.
8. Add prompts for the zone to `[hints]` in `theme.toml`: `"library/grid"` for a page, `"home/about/list"` for a page of your own. Without them the app
   uses its own words.
9. Check, take pictures, and test the keys (skill `test-foyer-theme`).

## Example: a page of your own

`screens/about.slint`, a list with a cursor that needs no widget:

```slint
import { Lco, Nav, Tokens } from "@lco/api.slint";
import { Page } from "@lco/page.slint";

export component Screen inherits Page {
    route: "home";
    page: "about";
    zone: "list";
    property <int> at: 0;
    property <[string]> rows: ["All games", "Settings"];
    up => { if (root.at > 0) { root.at -= 1; Lco.sound("move"); } }
    down => { if (root.at < root.rows.length - 1) { root.at += 1; Lco.sound("move"); } }
    activate => { Nav.go(root.at == 0 ? "library" : "settings", ""); }
    for row[i] in root.rows : Text {
        x: 80 * Lco.px;
        y: (200 + 70 * i) * Lco.px;
        text: row;
        color: i == root.at ? Tokens.accent : Tokens.text;
        font-size: 36 * Lco.px;
    }
}
```

In `theme.toml` `pages = ["about"]` under `[screens]`, in `theme.slint` the import and this line, and from anywhere `Nav.open-page("about")`:

```slint
if Nav.route == "home" && Nav.page == "about" : AboutScreen { width: root.width; height: root.height; }
```

With the starter theme also add `|| (Nav.route == "home" && Nav.page == "about")` to `known`, or its page "Not in this theme" lies over yours.

## Rules

- **Sizes** are design pixels times `Lco.px` (1920 x 1080 in the starter): `width: 400 * Lco.px`. Test other shapes with `--size 1280x800`.
- **Long lists** build only the rows one sees. `HRow` and `VGrid` do, and so does `RowList` of the starter. A `for` over 500 games is slow.
- **The cursor of the library** is kept by the app: `current <=> Library.selected-index`. Other lists forget it, because a page is made anew each time
  it opens. Keep it in a global of your own, as the starter does for Home: `current <=> Look.home-at`.
- **What a widget can do** stands in `docs/themes/api-reference.md` under its name, and which there are in
  [use-foyer-theme-api](../use-foyer-theme-api/references/globals.md#widgets).
- **Lists change while they are open.** Clamp the cursor: `NavMath.clamp-index(i, n)` of `@lco/nav.slint`.
- **The mouse works too.** Give what can be pressed a `TouchArea`. In a layer, a press beside the panel closes it.

## Common mistakes

- **No button works after a menu closed.** A line in `theme.slint` says `layer: Nav.layer` or `route: Nav.route`. When the menu closes, this
  turns into `"none"`: the menu that goes away thinks it is in front and takes the keys with it. Write one line for each id. A picture does
  not show this fault; the walk `keys.txt` finds it.
- **A page with `visible: false` has no keys.** Make it with `if` and leave out `visible`.
- **B does nothing in a grid.** The widget has the keys, so its `cancelled` needs `Nav.back()`.
- **A held key falls out of the list.** Do not change the zone while `root.repeating` is true.
- **`nav-zone` warning**: the zone's word is not known. Add a table for it in `[hints]`, or use a known word.
- **LB and RB do nothing**: that is normal. Set `own-shoulder: true` and answer `shoulder(d)`.

## Check the result

- `preview.sh MY-THEME` shows your page. A walk of your own opens it with `go home . about`.
- `preview.sh MY-THEME --steps .skills/test-foyer-theme/scripts/keys.txt` meets all expectations. If your menus have another order, change the
  number of `Down` steps in a copy of that file.

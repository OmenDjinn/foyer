---
name: use-foyer-theme-api
description: Explains the Theme API of Foyer (lutris-console), the Slint globals through which a theme gets games, settings, menus, search and questions and reports presses. Use it when a theme needs data or an action, when a value is empty or wrong, or when a property or callback name has to be looked up.
license: GPL-3.0-only
---

# Use the Foyer Theme API

Everything a theme knows comes from globals in `themes/lco/api.slint`, imported as `@lco/api.slint`. The app writes their properties. The
theme reads them and calls their callbacks. It never reads files, sorts games or starts programs itself.

## You need

- `docs/themes/api-reference.md`: every global, struct, callback and widget with its comment (generated from `api.slint`; large, so search it instead of reading it whole).
- [references/globals.md](references/globals.md): which global is for what, and which callbacks nobody answers.

## Steps

1. Find the global in [references/globals.md](references/globals.md).
2. Look up the exact names. Never guess one. In this repository:

   ```sh
   sed -n '/^export global Search {/,/^}/p' themes/lco/api.slint
   sed -n '/^export struct GameDetail {/,/^}/p' themes/lco/api.slint
   ```

   Do not search these two files with a bare `grep`: one line of each (the first of `api.slint`) is a version history of 26,000 characters and matches almost everything. Add
   `| cut -c1-200`.

3. Read the comment above the member. A number such as `1.39` is the API version that added it: `api` in your `theme.toml` must be at least that.
4. Bind the property where you draw. Call the callback where the button is pressed.
5. Run the check. `api-member-newer` means that step 3 was forgotten. A wrong name is a `compile-error` with its line.

## Example

A list of the last played games that opens a game's page and a game's menu:

```slint
import { Library, Nav, Tokens, Lco } from "@lco/api.slint";
import { Page } from "@lco/page.slint";
import { HRow } from "@lco/widgets.slint";
import { Style } from "@lco/style.slint";

export component Screen inherits Page {
    route: "home";
    zone: "shelf";
    focused => { row.take-focus(); }
    Text { x: 80 * Lco.px; y: 60 * Lco.px; text: Library.selected.game.name; color: Tokens.text; font-size: 48 * Lco.px; }
    row := HRow {
        y: 300 * Lco.px;
        width: root.width;
        games: Library.recent;
        pad-x: 80 * Lco.px;
        st: Style.st;
        moved(i) => { Library.select-key(Library.recent[i].key); }
        activated(i) => { Nav.go("game", Library.recent[i].key); }
        menu(i) => { Nav.open-layer("context-menu", Library.recent[i].key); }
    }
}
```

`Library.select-key` tells the app which game is in front. The app then fills `Library.selected` with its pictures and facts.

## Rules

- **Text comes ready.** Draw `Game.subtitle`, `Library.view-subtitle`, `FormRow.shown`, `ActionItem.label` as they are.
- **Pictures may be missing.** Test `has-hero`, `has-cover`, `has-logo` of `MediaSet` before you leave room for one.
- **Unknown stays unknown.** A `Field` has `state` `"value"`, `"loading"` or `"unknown"`; `Game.playtime-s` is -1 when unknown.
- **Words are open lists.** A newer app may send a `kind`, `group` or `state` you do not know. Draw it plainly, never fail.
- **An action's `id` is only handed back.** What a row is, its fields say: `group`, `danger`, `checked`, `enabled`, `has-submenu`, `quit`.

## Common mistakes

- **`Nav.layer == ""`**: no layer is the word `"none"`.
- **`Nav.go("search", "")`** opens the page without the keyboard. `Search.begin("")` opens both.
- **`GameDetail.description`** is always empty. The text is in `about`.
- **"More options" in a game's menu seems dead**: it opens a small menu in the same layer. While `GuideMenu.menu-id` is not `""`, draw
  `GuideMenu.menu-items` (see `layers/menu.slint` of the starter theme).
- **A callback that compiles and does nothing**: nobody answers it. The list is in [references/globals.md](references/globals.md).

## Check the result

The check has no `compile-error` and no `api-member-newer`. In a test walk (skill `test-foyer-theme`) `say` prints what the app
really gives, and `expect` compares it:

```text
500 say Library.view-subtitle,Nav.zone
100 expect Nav.route=home
```

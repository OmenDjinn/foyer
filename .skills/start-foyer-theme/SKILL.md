---
name: start-foyer-theme
description: Starts a new theme for Foyer (lutris-console) from a working starter theme and gets it through the check. Use it when someone asks for a new Foyer theme, look or skin, or when a theme needs a known good theme.toml, root file, page or menu to copy from.
license: GPL-3.0-only
---

# Start a Foyer theme

The starter theme in `assets/starter-theme/` draws every page and menu the app opens in normal use, and works with a controller. Copy it and change it. This is
faster and safer than `lco-theme new`, whose theme passes the check but draws an empty window.

## You need

- This repository, or the folder `assets/starter-theme/` and an installed Foyer.
- The checker `lco-theme` (how to build it: `AGENTS.md`, "Commands").

## Steps

1. Choose an id: 2 to 41 small letters, digits and single dashes, beginning with a letter. Not `nxe`, `lumen` or `iris`.
2. Copy the starter into a folder with exactly that name, outside this repository's `themes/`:

   ```sh
   mkdir -p ../foyer-themes
   cp -r .skills/start-foyer-theme/assets/starter-theme ../foyer-themes/my-theme
   ```

3. In `../foyer-themes/my-theme/theme.toml` change `id` (the folder's name), `name`, `summary`, `authors` and `license`. In `theme.slint` change
   `theme-name`. Write a `README.md` of your own.
4. Check it:

   ```sh
   LCO_USE_SOURCE_THEMES=1 target/release/lco-theme check ../foyer-themes/my-theme
   ```

5. Take pictures and look at them (skill `test-foyer-theme`).
6. Now change it, in this order: colours and sizes (`style-foyer-theme`), Home (`lay-out-foyer-theme-screens`), then the rest.

## What is in it

| File | What it draws |
|---|---|
| `theme.toml` | id, colours, times, button prompts, one setting |
| `theme.slint` | the root: one line for each page and each layer |
| `components/look.slint` | sizes, `Heading`, and `RowList`, a list with a cursor |
| `components/messages.slint` | the messages that come and go |
| `screens/home.slint` | the last played games in a row, and the ways to the other pages |
| `screens/library.slint` | all games, a collection, the hidden games |
| `screens/game.slint` | one game |
| `screens/search.slint` | what was found |
| `screens/form.slint` | the settings, and every other form of the app |
| `screens/theme-picker.slint` | choosing a theme |
| `screens/splash.slint` | a game that starts |
| `screens/other.slint` | "Not in this theme", for everything without a file |
| `layers/menu.slint` | main menu, the menu of a game, its submenus, power |
| `layers/dialog.slint` | questions and messages |
| `layers/typing.slint` | the keyboard on the screen |
| `layers/picker.slint` | choosing collections for a game |
| `layers/filter.slint` | sorting and filtering the library |

It has no page of its own for extensions, for choosing a game's pictures, and for the pages under Home (downloads, captures, save backups and others):
`screens/other.slint` stands in. `themes/lumen/pages/` and `themes/iris/pages/` show how those are done.

## The smallest root

What every root must have (the check refuses a theme without it). It draws only a word, so use it to understand, not to start from:

```slint
import { Lco, Tokens } from "@lco/api.slint";
export * from "@lco/api.slint";

export component Theme inherits Window {
    in property <string> theme-name: "My Theme";
    title: "Foyer";
    background: Tokens.background;
    public function lco-focus() { }
    public function lco-clear-focus() { }
    Text { text: root.theme-name; color: Tokens.text; font-size: 40 * Lco.px; }
}
```

## Common mistakes

- **`id` and folder name differ**: the check warns (`id-mismatch`). Rename one of them.
- **`extends = "..."` in `theme.toml`**: the check accepts it, but the app never offers such a theme. Leave it out.
- **The line `export * from "@lco/api.slint";` is missing**: `export-missing`. The app cannot fill the theme without it.
- **`parent` on the root element of a component**: "Cannot access id 'parent'". Use `root.width`, or set the size where the component is used.

## Check the result

- The check ends with `ok (0 errors, 0 warnings, ...)`. Lines with `[screen-missing]` are notes: they only say that no file
  `screens/<that name>.slint` exists. The starter has 15 of them because one file draws several pages.
- The picture `home.png` shows your theme's own colours.

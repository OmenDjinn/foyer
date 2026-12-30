---
name: draw-foyer-theme-game-guide
description: Gives a Foyer (lutris-console) theme its own guide, the panel that opens over a running game with the Guide button. Use it only when the user wants the in-game panel to look like the theme. Without it Foyer shows its standard panel, which works with every theme.
license: GPL-3.0-only
---

# Draw the guide over a running game

When the user presses Guide in a game, a process of its own draws a panel over it. A theme without this part gets Foyer's standard panel. So this
is optional: do it last.

## You need

- A finished theme.
- `docs/themes/guide.md`, the section "The guide over a running game", and in it "The least a guide over a game needs": eight files to copy.
- A game to look at the result. The hidden pictures of `preview.sh` do not show this panel.

## Steps

1. Copy the eight files from "The least a guide over a game needs" into your theme. Each code block begins with its path:
   `guide/guide-view.slint`, `components/look.slint`, `components/text.slint`, `components/calm.slint`, `components/overlay.slint`,
   `components/quit-ask.slint`, `components/keyboard.slint` and `screens/toast.slint`.

   The starter theme has a `components/look.slint` already: add the two globals of the example (`Clock` and `Test`) at its end instead of
   replacing it. They need no import.
2. Name the entry file in `theme.toml`:

   ```toml
   [overlay]
   file = "guide/guide-view.slint"
   ```

3. Check. `overlay-guide` names a file that is missing. `overlay-file` means that `[overlay] file` is wrong.
4. Now draw your own look in `guide/guide-view.slint`. Keep every property, callback and function of the example, with its name and type: the app calls them.
5. In it paint no background over the whole window, keep animations short, and read `Lco.overlay` if a file is used in both places.
6. If your main menu should look the same, draw it from `GuideView` as well. `themes/iris/screens/main-menu.slint` does.

## Example

The rows of the panel, inside `GuideView`:

```slint
for a[i] in root.sub == "" ? Actions.main : [] : Text {
    x: 80 * Lco.px;
    y: (200 + 60 * i) * Lco.px;
    font-size: 30 * Lco.px;
    color: i == root.cur-row ? #ffffff : #a0a0a0;
    text: a.label;
}
```

## Common mistakes

- **A file imported from a theme named in `extends`, or from outside the folder**: the panel process does not find it.
- **`Nav.route` is empty in the panel**: there is no page. Draw only the layer.
- **Rows chosen by their `id`**: rows differ from game to game. Read `group`, `enabled`, `checked` and `quit`.

## Check the result

- The check has no `overlay-guide` and no `overlay-file`.
- That the panel compiles in the app: start it by hand with a built app; the line "overlay guide compiled" says that all files fit together. It covers
  the user's screen, so ask first. Ctrl+C in the terminal ends it:

  ```sh
  RUST_LOG=info target/release/lutris-console --overlay --style MY-THEME/guide/guide-view.slint --lib themes/lco
  ```

- Ask the user to start a game, press Guide, move through all rows, and quit the game from there. **Not confirmed here**: how the smallest example
  looks over a real game. That it compiles is confirmed.

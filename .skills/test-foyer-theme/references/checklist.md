# Checklist for a finished theme

Tick what you have seen yourself, in a picture or on the screen. Say what you have not.

**Files**

- [ ] The check says `ok` with 0 errors, and you can explain each warning.
- [ ] `id`, folder name, `name`, `version`, `summary`, `authors`, `license` are the theme's own, not those of the starter.
- [ ] `[screens] implemented` names what is drawn, no more.
- [ ] Each font, picture and sound has a licence that allows passing it on.

**Pages**

- [ ] Home: with games, and what it shows with none. The made-up library always has games: for this one, put `[]` in place of the list in a copy of
      the theme, and take the picture `home.png` of the copy.
- [ ] After B from a game, Home's cursor stands where it was.
- [ ] Library: the cursor stays visible on the way through all games. A long name is cut, not drawn over others.
- [ ] A game: with and without a wide picture. Play stands first.
- [ ] Settings: list of pages, a page, the values of a row, typing a name.
- [ ] Search: typing, results, nothing found (`search-nothing.png`).
- [ ] Themes: can be reached with the controller, and another theme can be chosen.
- [ ] A game that starts, and B stops it.
- [ ] A page without a design of its own (`no-screen.png`): it says so, and B leaves.

**Layers**

- [ ] Main menu, menu of a game, "More options" in it, power.
- [ ] A question: the text can be read, Left and Right choose, the cursor begins on `default-index`.
- [ ] A question with a long text scrolls and keeps its buttons in sight.
- [ ] Messages stand over everything and hide nothing important.

**Controller**

- [ ] `keys.txt` meets all expectations.
- [ ] It is always clear what has the cursor.
- [ ] The prompts name what the buttons really do on that page.
- [ ] By hand, with a controller or keyboard: a held direction runs through a list and stops at its end. A walk cannot hold a button.

**Screen and user**

- [ ] `--size 1280x800` and `--size 2560x1080`: nothing is cut off.
- [ ] `--motion 1` and `--motion 0`: both work.
- [ ] Every text can be read from a sofa: never smaller than `Lco.min-text()`.

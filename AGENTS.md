# Making a theme for Foyer

Foyer is a console-style home screen for Linux games: it opens fullscreen, is used with a controller, and starts the games of a
[Lutris](https://lutris.net) library. This file and the skills in `.skills/` tell an AI coding agent or chatbot how to make a
**theme** for it. They cover themes only. For the program itself read [docs/building.md](docs/building.md).

A theme is a folder with a `theme.toml` and [Slint](https://slint.dev) files. The app compiles it when it starts, so a theme needs no
Rust and no build. The app (Rust) owns every game, page, setting and decision. The theme draws what the **Theme API** says and
reports what the user pressed.

The program is called `lutris-console` in commands, folders and crates (`lco-*`). It is the same program as Foyer.

## Start here

1. Read this file, then the skill of the step you are at (the table below).
2. Copy the working starter theme: `.skills/start-foyer-theme/assets/starter-theme/`. Do not begin with an empty file.
3. Change one thing, run the check, look at the pictures, go on.

If you cannot run commands or read this repository, go to [Without a computer to work on](#without-a-computer-to-work-on).

## Skills

Each skill is a folder with a `SKILL.md`. The files are in `.skills/`; `.agents/skills` and `.claude/skills` are links to it, for tools that look there. Change
only the files in `.skills/`. If your tool does not list the skills by itself, open the file when its row fits.

| Skill | Open it when |
|---|---|
| [start-foyer-theme](.skills/start-foyer-theme/SKILL.md) | you begin a new theme, or need a working file to copy from |
| [use-foyer-theme-api](.skills/use-foyer-theme-api/SKILL.md) | you need games, settings, menus or search, or want to do something when a button is pressed |
| [lay-out-foyer-theme-screens](.skills/lay-out-foyer-theme-screens/SKILL.md) | you add or change a page or a layer, or a button does nothing |
| [style-foyer-theme](.skills/style-foyer-theme/SKILL.md) | you change colours, text sizes, shapes or movement, or give the theme settings of its own |
| [add-foyer-theme-assets](.skills/add-foyer-theme-assets/SKILL.md) | you add fonts, pictures, icons, sounds or music |
| [draw-foyer-theme-game-guide](.skills/draw-foyer-theme-game-guide/SKILL.md) | the theme should have its own panel over a running game (optional) |
| [test-foyer-theme](.skills/test-foyer-theme/SKILL.md) | after every change, and before you say that something works |
| [share-foyer-theme](.skills/share-foyer-theme/SKILL.md) | the theme is ready to be packed, installed or given to others |

## The repository

| Path | What it is |
|---|---|
| `themes/lco/` | the library every theme imports as `@lco`: `api.slint` (the Theme API), `page.slint`, `widgets.slint`, `style.slint`, `nav.slint`, `motion.slint` |
| `themes/lumen/`, `themes/iris/` | two complete themes that ship with Foyer: look here for how a page is done |
| `themes/_test-widgets/` | a small theme that uses most widgets |
| `themes/_golden-api*/` | test data that freezes older API versions. Not examples |
| `nxe/` | the look the app starts with. It uses parts a theme cannot use. Not an example |
| `docs/themes/` | [guide.md](docs/themes/guide.md) (all rules, long), [api-reference.md](docs/themes/api-reference.md) (every property and callback), [theme.schema.json](docs/themes/theme.schema.json) (every key of `theme.toml`) |
| `crates/` | the program, in Rust. A theme never changes it |

When the documents and the code disagree, the code is right: `themes/lco/*.slint` for the API and
`docs/themes/theme.schema.json` for `theme.toml`. Known: `docs/themes/guide.md` still builds its first example on
`extends = "base"`. No theme `base` exists any more, and the app does not offer a theme that has `extends`.

## Rules a theme must follow

The checker finds the first five. The others you have to test (skill `test-foyer-theme`).

1. The entry file exports `component Theme inherits Window` with `in property <string> theme-name`, the functions `lco-focus()` and
   `lco-clear-focus()`, and has the line `export * from "@lco/api.slint";`.
2. The folder has the name of the `id` in `theme.toml`: small letters, digits and single dashes. `nxe`, `lumen` and `iris` are taken.
3. Import only from `@lco/...` and from inside the theme's folder. No links, no `..`.
4. `api = "1.N"` names a version that has everything the theme uses. It is 1.63 now (`api-minor` in `themes/lco/api.slint`).
5. Every font file has a `[[font]]` entry with its licence. Use only pictures, fonts and sounds you may pass on.
6. Write every page and layer out with its id (`route: "library"`). Never bind `route: Nav.route` or `layer: Nav.layer`: the screen that
   goes away then keeps the keys and no button works any more.
7. B leaves every page and closes every layer. A page or layer without a design of its own still shows something that B leaves.
8. A user can always reach the page `theme-picker`, to choose another theme.
9. No layer open is `Nav.layer == "none"`, not `""`.
10. Show what the API gives you as it is. Do not work out results, sort games or guess what an action does from its `id`. A
    value that is unknown is left out, never shown as 0.
11. Refer to a game by `Game.key`, not by its place in a list.
12. Text is never smaller than `Lco.min-text()`. Sizes are multiples of `Lco.px`, so that the theme fits every screen.
13. Times come from `Motion`, so that a user who switched movement off sees none.

## Commands

Run them in the folder of this repository. `MY-THEME` is the path of your theme's folder.

| To | Command |
|---|---|
| build the checker (about 5 minutes the first time) | `cargo build --release -p lco-themes --bin lco-theme` |
| check a theme | `LCO_USE_SOURCE_THEMES=1 target/release/lco-theme check MY-THEME` |
| build the app, for pictures | `cargo build --release -p lco-ui --bin lutris-console` |
| take pictures of every page, with no window | `.skills/test-foyer-theme/scripts/preview.sh MY-THEME` |
| test whether the buttons arrive | `.skills/test-foyer-theme/scripts/preview.sh MY-THEME --steps .skills/test-foyer-theme/scripts/keys.txt` |
| pack it into one file | `LCO_USE_SOURCE_THEMES=1 target/release/lco-theme pack MY-THEME -o MY-THEME.lcotheme` |

`LCO_USE_SOURCE_THEMES=1` makes the tools use `themes/lco` of this repository. Without it a freshly built checker says
"cannot read the shipped API". What building needs is in [docs/building.md](docs/building.md).

With Foyer installed there is nothing to build: use `lco-theme check MY-THEME`, or with the AppImage
`./Foyer-VERSION-x86_64.AppImage --theme-tool check MY-THEME`. Then the check is against the API of the installed version.

Checked means the check says `ok` with 0 errors **and** you looked at the pictures: a theme that draws nothing passes the check.

## Without a computer to work on

You are a chatbot that cannot run commands or open files. Do not write a theme from memory: Slint changes, and this API is too special to be
known. Ask the user for the following, and say why.

1. **What they want**: the mood or an example, the colours, how games should stand on Home (a row, a grid, one large), what it is called.
2. **The version** of their Foyer: on the page Settings › Updates, or what `lutris-console --version` prints.
3. **Files to paste or attach**, all from <https://github.com/OmenDjinn/foyer>. If you can open links, take them yourself from
   `https://raw.githubusercontent.com/OmenDjinn/foyer/main/` + path.

   | Always | |
   |---|---|
   | `AGENTS.md`, and the `SKILL.md` of the step | what to do |
   | `.skills/start-foyer-theme/assets/starter-theme/` | 18 small files, about 50 KB together: the theme you change |
   | `.skills/lay-out-foyer-theme-screens/references/places-and-keys.md` | pages, layers, buttons, prompts |
   | `.skills/use-foyer-theme-api/references/globals.md` | which global and which widget is for what |

   | When you need them | |
   |---|---|
   | `docs/themes/api-reference.md` | large: only the sections of the globals and widgets you use |
   | `docs/themes/theme.schema.json` | for a key of `theme.toml` that the starter does not have |
   | `.skills/test-foyer-theme/references/check-messages.md` | when the check complains |

4. **After each version of the theme**: the whole output of the check, and pictures or photos of the screen.

Then give whole files with their paths, a few at a time, starting from the starter theme. Fonts, pictures and sounds you cannot send as text: tell the
user which file to copy where, or leave them out. Tell the user what to do:

1. Put the folder at `~/.local/share/lutris-console/themes/MY-THEME/`.
2. Run the check of the installed Foyer and paste all it says:

   ```sh
   lco-theme check ~/.local/share/lutris-console/themes/MY-THEME
   ```

   With the AppImage: `./Foyer-VERSION-x86_64.AppImage --theme-tool check ~/.local/share/lutris-console/themes/MY-THEME`
3. Restart Foyer and choose the theme on the page Themes.
4. Go through [the checklist](.skills/test-foyer-theme/references/checklist.md) with the controller. A theme can pass the check and still be empty or answer
   no button. The quickest test: open the main menu, go to Settings, press B, open a game, press B. You must be back on Home.

If the theme does not compile, Foyer shows its safe screen with the reason, and the user can go back to another look there. Holding Select and Start
for 3 seconds opens that screen at any time. Say clearly that you have not run the theme yourself.

## Working in this repository

- Make your theme in a folder outside `themes/`, for example beside this repository. `themes/` is for what ships with Foyer.
- Do not change `themes/lco`, `themes/lumen`, `themes/iris`, `nxe` or `crates` to make a theme work. If the API lacks something, tell the
  user what is missing, and that they can ask for it in an [issue](https://github.com/OmenDjinn/foyer/issues).
- The code is under the GPL-3.0-only. What the name and the logo may be used for is in [TRADEMARK.md](TRADEMARK.md).

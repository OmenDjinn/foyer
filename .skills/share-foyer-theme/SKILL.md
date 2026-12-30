---
name: share-foyer-theme
description: Packs a finished Foyer (lutris-console) theme into one .lcotheme file, installs it, and prepares its licence, picture and description for others. Use it when someone wants to install, back up, send or publish a theme.
license: GPL-3.0-only
---

# Pack, install and share a Foyer theme

## You need

- A theme that has passed `test-foyer-theme`.
- `lco-theme` (built from this repository, or that of an installed Foyer; in the AppImage it is `./Foyer-VERSION-x86_64.AppImage --theme-tool`).

## Steps

1. Complete `theme.toml`: `version` (raise it for each release), `summary`, `authors`, `license`, `assets_license`, `[[credits]]`, `homepage` if there is one.
2. Add a picture of Home: copy `home.png` of the test pictures into the theme as `preview.png` and write `preview = "preview.png"`. The page Themes shows it. The
   shipped themes use 1280 x 720 pixels.
3. Write a `README.md`: what it looks like, how to install it, which parts are not drawn, which Foyer version it needs.
4. Check with warnings as errors, then pack:

   ```sh
   LCO_USE_SOURCE_THEMES=1 target/release/lco-theme check MY-THEME --strict
   LCO_USE_SOURCE_THEMES=1 target/release/lco-theme pack MY-THEME -o my-theme-1.0.0.lcotheme
   ```

   A `.lcotheme` is a zip file: at most 20 MB and 2000 files. Files whose name begins with a dot are left out.
5. Install it from that file, as others will:

   ```sh
   LCO_USE_SOURCE_THEMES=1 target/release/lco-theme install my-theme-1.0.0.lcotheme
   ```

   This puts it into `~/.local/share/lutris-console/themes/<id>/`. `--into DIR` chooses another folder. A theme that is there already is not replaced:
   the user has to move the old folder away first.
6. Foyer shows it on the page Themes after a restart.

Ask the user before you install into their folder, and before you publish anything.

## Example: the head of a finished `theme.toml`

```toml
id = "my-theme"
name = "My Theme"
version = "1.0.0"
api = "1.59"
entry = "theme.slint"
summary = "Warm paper colours and one large game."
authors = ["Name to show"]
license = "MIT"
assets_license = "Noto Sans: OFL-1.1. Pictures: own work, CC-BY-4.0."
tags = ["light", "calm"]
preview = "preview.png"
```

## Licence and name

- Your own files may have the licence you choose. What you copied from the starter theme, Lumen, Iris or `themes/lco` is under the GPL-3.0-only, and a theme
  with such parts has to be too. **Not confirmed**: whether a theme that only imports `@lco` has to be under the GPL. If it matters, the user should ask
  the project.
- "A theme for Foyer" is fine. Do not use Foyer's logo as the theme's, and no name or logo of a console, a store or a game. See `TRADEMARK.md`.

## Where to share it

The `.lcotheme` file can be put anywhere files can, for example on the release page of a repository of your own. Foyer has no store for themes. Whether
themes of others are taken into this repository is **not written down anywhere**: ask in an [issue](https://github.com/OmenDjinn/foyer/issues) before
you prepare a pull request.

## Common mistakes

- **The whole folder zipped by hand**: use `pack`. It checks the theme first and leaves out what does not belong.
- **`extends` or `shelved = true` is still in `theme.toml`**: the app never offers such a theme.
- **`api` higher than needed**: people with an older Foyer cannot use the theme. Take the lowest version without `api-member-newer`.

## Check the result

```sh
unzip -l my-theme-1.0.0.lcotheme
LCO_USE_SOURCE_THEMES=1 target/release/lco-theme list
```

The first shows only files of the theme. The second names the installed theme with `user` and `ok`. For a theme installed with `--into DIR` begin the
line with `LCO_THEMES_DIR=DIR`: it is then listed as `extra`.

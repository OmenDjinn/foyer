---
name: test-foyer-theme
description: Checks a Foyer (lutris-console) theme, takes pictures of every page without opening a window, and tests whether controller buttons arrive. Use it after every change to a theme, to find out why a theme is refused, shows an empty page or does not answer buttons, and before calling a theme finished.
license: GPL-3.0-only
compatibility: The check needs lco-theme. The pictures need Linux with bubblewrap, kwin_wayland, spectacle, python3 with Pillow and Lutris.
---

# Test a Foyer theme

Three tests, from quick to thorough. A theme that passes only the first can still be an empty window.

| Test | Finds | Time |
|---|---|---|
| the check | wrong names, missing files, licences, limits | a second |
| the pictures | empty or ugly pages, cut texts | about 50 seconds |
| the keys | pages in which no button works | about 35 seconds |

## You need

- `target/release/lco-theme` and, for pictures and keys, `target/release/lutris-console` (how to build them: `AGENTS.md`, "Commands").
- For pictures and keys: `bwrap`, `kwin_wayland`, `spectacle`, `python3` with Pillow, and Lutris. The script says what is missing. If they cannot be
  had, do the first test and ask the user to do the last section below, "By hand".

Nothing here touches the desktop, the user's games or the network. The app runs hidden with a made-up library.

## Steps

1. The check:

   ```sh
   LCO_USE_SOURCE_THEMES=1 target/release/lco-theme check MY-THEME
   ```

   Exit code 0 is fine, 1 means errors. Add `--strict` to get 3 for warnings, `--json` for a machine-readable answer. What the messages mean:
   [references/check-messages.md](references/check-messages.md).
2. The pictures:

   ```sh
   .skills/test-foyer-theme/scripts/preview.sh MY-THEME
   ```

   They are in `target/theme-preview/<id>/`. **Open and look at them**: `home.png`, `library.png`, `game.png`, `settings.png` and the rest. The walk
   presses Right and Down on Home for `home-next-game.png` and `home-below.png`. If your Home goes another way, copy `scripts/walk.txt`, change these
   lines, and give the copy with `--steps`.
3. The keys:

   ```sh
   .skills/test-foyer-theme/scripts/preview.sh MY-THEME --steps .skills/test-foyer-theme/scripts/keys.txt --out target/theme-preview/keys
   ```

   It ends with `28 of 28 expectations met`, or names each line that failed.
4. Go through [references/checklist.md](references/checklist.md).

The second and third may run at the same time, each with its own `--out`.

## Example: a walk of your own

A walk is a text file. Each line waits some milliseconds and then does one thing. This one opens a page of the theme, goes one row down, and
takes a picture:

```text
4000 go home . about
700 Down
400 shot about
100 expect Nav.page=about
100 B
500 expect Nav.page=
300 quit
```

```sh
.skills/test-foyer-theme/scripts/preview.sh MY-THEME --steps my-walk.txt --out target/theme-preview/about --size 1280x800
```

All words are explained at the top of `scripts/walk.txt`. `"."` stands for nothing. The last line must be `quit`.

## Reading a failure

- **`the theme has errors`**: the messages of the check stand above it.
- **`line 20: Nav.route is "settings", expected "home"`**: B did not leave the settings. Either the keys did not arrive, or your menus have another order than
  the starter's, so that the steps `Down` land on another row. Look at the pictures of the run to tell which.
- **`the console did not run to the end`**: read `console.log` in the output folder. Lines with `ERROR` name the file.
- **`compile-error` in `themes/lco/...`**: you gave a widget something of the wrong type.

## By hand

For a user without these tools:

1. Put the folder at `~/.local/share/lutris-console/themes/MY-THEME/` and restart Foyer.
2. Choose it on the page Themes. In Foyer's standard look, NXE, this is the tile Themes on Home; in Lumen and Iris the card Themes.
3. Go through the checklist with the controller and take pictures.

A theme that does not compile shows a safe screen with the reason and a way back. Holding Select and Start for 3 seconds opens it at any time.
On a computer where Foyer is running, a second one does not start: the user has to close the first.

## Common mistakes

- **Calling a theme finished after the check.** Look at the pictures, and say which tests you did not do.
- **`cannot read the shipped API`**: `LCO_USE_SOURCE_THEMES=1` is missing.
- **Pictures into a folder that holds others.** `--out` wants a folder of its own: the script removes its old pictures there.
- **Old pictures.** The script removes the old ones only after a run that ended. Look at its last line.

## Check the result

The check says `ok`, the script says `29 pictures in ...`, the keys meet all expectations, and every line of the checklist is answered.

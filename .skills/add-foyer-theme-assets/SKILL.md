---
name: add-foyer-theme-assets
description: Adds fonts, pictures, icons, sounds and music to a Foyer (lutris-console) theme, with the right formats, sizes and licence entries. Use it when a theme needs its own font, background, icon or sound, or when the check reports font-license, asset-missing, asset-too-large, image-format or audio-format.
license: GPL-3.0-only
---

# Add fonts, pictures and sounds

All files lie inside the theme's folder. Everything is named in `theme.toml` or by its place in `icons/` and `assets/`.

## You need

- A theme that passes the check (skill `start-foyer-theme`).
- Files you may pass on, with their licence. Say so if you cannot tell where a file comes from, and leave it out.

## What works

| Kind | Formats | Limits |
|---|---|---|
| picture | PNG, JPEG, SVG | 8192 pixels on a side, 40 million pixels each, 120 million in all. SVG up to 2 MB |
| font | TTF, OTF | needs a `[[font]]` entry |
| sound | WAV, Ogg Vorbis, FLAC, MP3 (not Opus) | longer than 3 seconds gives a warning |
| music | the same | |
| the whole theme | | 20 MB and 2000 files |

An SVG must have no DOCTYPE and no link to another file. WebP, GIF and BMP do not load.

## Steps

**A font**

1. Put the file and its licence text into `fonts/`.
2. Name it in `theme.toml`, once for each file:

   ```toml
   [[font]]
   family = "Noto Sans"
   file = "fonts/NotoSans-Regular.ttf"
   license = "OFL-1.1"
   ```

3. Import it at the top of `theme.slint`: `import "fonts/NotoSans-Regular.ttf";`
4. Use it: `font = "Noto Sans"` in `[tokens]` for the widgets, and `default-font-family: Tokens.font;` on the `Theme` window for your own texts.

**An icon**

1. Save it as `icons/NAME.svg`, in one colour.
2. Draw it: `Image { source: Lco.icon("NAME"); colorize: Tokens.text; }`

There is no built-in set of icons. A name without a file gives a small grey checker pattern.

**A picture**

1. A picture that never changes: `Image { source: @image-url("../assets/sky.jpg"); }`, seen from the `.slint` file.
2. A picture the user may replace with one of their own: save it as `assets/sky.jpg`, declare it, and draw it with `Lco.asset("sky")`:

   ```toml
   [[slot]]
   id = "sky"
   kind = "picture"
   label = "Background"
   size = "1920x1080"
   fallback = "assets/sky.jpg"
   ```

**Sounds**

1. Name the files. Most of them the app plays by itself, for example `accept`, `back`, `open`, `error` and `launch`:

   ```toml
   [sounds]
   move = "assets/sounds/move.wav"
   accept = "assets/sounds/accept.wav"
   back = "assets/sounds/back.wav"
   ```

   Names: `move scroll accept back open close error toast launch favourite`.
2. Call `Lco.sound("move")` where your cursor really moved. `Lco.sound("scroll")` is for a list that runs. Do not call the others: the app does.
   When a value in a form changes (`Forms.nudge`), the app plays `move` too.

**Music**

```toml
[audio.music]
default = "assets/music/calm.ogg"
splash = ""
```

The key is a route, `"route/zone"` or `default`. A folder in place of a file plays its songs. `""` is silence.

## Say where it comes from

- `license` in `theme.toml` is the licence of your code, `assets_license` that of the files.
- `[[credits]]` names what is not your own work: `name` and `license`, and `author`, `what`, `url` where you know them.
- Do not use logos, fonts, sounds, music or screenshots of consoles, stores or games. Lumen and Iris list the origin of each file in a
  `NOTICE.md` (`themes/iris/NOTICE.md`): do the same.

## Example: an icon, a sound and a font

`MY-THEME/icons/star.svg`:

```svg
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><path d="M12 2l3 7 7 .6-5.300 4.700 1.600 7.200L12 17.700 5.700 21.500l1.600-7.200L2 9.600 9 9z" fill="#ffffff"/></svg>
```

A short click made here, so there is no question whose it is, and the font of the theme Iris with its licence:

```sh
cd MY-THEME
mkdir -p assets/sounds fonts
python3 -c "
import wave, struct, math
w = wave.open('assets/sounds/move.wav', 'wb'); w.setparams((1, 2, 48000, 0, 'NONE', ''))
w.writeframes(b''.join(struct.pack('<h', int(6000 * math.exp(-i / 400) * math.sin(i * 0.12))) for i in range(2400)))"
cp FOYER-REPOSITORY/themes/iris/fonts/NotoSans-Regular.ttf FOYER-REPOSITORY/themes/iris/fonts/OFL.txt fonts/
```

`theme.toml` gets `[sounds]` with `move = "assets/sounds/move.wav"`, the `[[font]]` table from above and `font = "Noto Sans"` in the `[tokens]` that are there.
`theme.slint` gets the `import` and `default-font-family`. A screen that has `import { Lco, Tokens } from "@lco/api.slint";` draws the icon:

```slint
Image { width: 32 * Lco.px; height: 32 * Lco.px; source: Lco.icon("star"); colorize: Tokens.accent; }
```

## Common mistakes

- **`font-license`**: a font file without a `[[font]]` entry, also one you do not use. Add the entry or delete the file.
- **The font does not show**: the `import` in `theme.slint` is missing, or `family` is not the name inside the file (`fc-scan --format '%{family}\n' FILE`).
- **An icon is a checker pattern**: the name is wrong, or the file is not in `icons/`.
- **A sound is heard twice**: you play one that the app plays already.

## Check the result

- The check has no warning beginning with `font-`, `asset-`, `image-`, `audio-`, `sound-` or `slot-`.
- Icons and pictures are in the pictures. Sound cannot be tested there: ask the user to listen.

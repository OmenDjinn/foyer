# The built-in figure (avatar)

What this makes: the two bodies of the built-in avatar (`out/avatar-a.glb`, `out/avatar-b.glb`, 17.9 MB each, with all parts,
clips and face atlases), a small test body (`out/fig.glb`), the ready-made looks (`out/presets.json`) and the numbers about the
models (`out/check.txt`). The shape work is done by a Blender script (headless) with the slow loops in a Rust library (`fast/`).
`render/` is a small renderer used only for the proof pictures (stills, sheets).

## Commands (run in this folder)

    ./rebuild.sh models      models + presets (about 9 minutes); rewrites SHA256SUMS, see below
    ./rebuild.sh tests       check.py, numbers about the models -> out/check.txt (about 10 minutes)
    ./rebuild.sh pictures    stills/ and sheets/ (about 1 minute; needs the shallow clones named in render/Cargo.toml)
    ./rebuild.sh check       compares the files with SHA256SUMS
    ./rebuild.sh clean       deletes build folders, caches, Blender's home
    python3 ../take-figure.py out    copies the two glb and presets.json into crates/lco-avatar/assets/ and writes rows.json
                                     and SHA256SUMS there (`--check` compares what is there)

`rebuild.sh models` and `tests` overwrite SHA256SUMS with only the files they made. SHA256SUMS is a made file (not in git, it names ignored
files); the sums of what ships are in crates/lco-avatar/assets/SHA256SUMS. `SHA256SUMS.shipped` is what the figures that shipped before
this round had (avatar-a bf181b24..., avatar-b c96a551b...); it is only a record.

## Needs

- Flatpak Blender 5.3 (`org.blender.Blender`, the user install; its files are used read only, headless, with its own HOME in
  `blender/home`). The sources said 5.2; 5.3 gives the same bytes.
- python3 with numpy and Pillow
- rust (cargo, offline): `fast/` has no dependencies; `render/` needs the clones named in its Cargo.toml.
  Both have their own empty `[workspace]`, so they do not join the main cargo workspace.
- `$CAPPED`, a script that runs a command under a memory cap, is used by run.sh and the build scripts when it exists; without it they run uncapped.

## Time and RAM

About 9 minutes for `models` on two threads (fig 24 s, each avatar about 2.7 minutes of shape work plus Blender and post.py). Memory is capped
at 8 GB by capped.sh; nothing needs a window or a GPU (except `pictures`).

## Same bytes every time

Every run gives the same bytes. Checked 2026-12-21 from this folder: avatar-a.glb 7b008e2a..., avatar-b.glb
9147cb47..., fig.glb de28e38e..., presets.json 5143addb..., and take-figure.py then gives the same rows.json, presets.json and
SHA256SUMS as the assets of the 1.23 work. The wardrobe's figures (2026-12-22, second merge, one full run): avatar-a.glb 17da3915...,
avatar-b.glb 1eda6144..., fig.glb c811be03..., presets.json the same as before. Third merge (2026-12-23): avatar-a.glb 802a0257...,
avatar-b.glb 264135d2..., fig.glb 77f75cfa..., presets.json 2bb3e593....

## How heavy a dressed figure may be

`check.py` allows 56,000 triangles (54,000 until merge 3, raised for the panel jacket and the costumes) for a figure in the heaviest outfit the form offers (`LIMIT`). That is a number we chose, not a
limit of the engine. Measured on an RTX 5070 Ti at its full clock with effects on Full (`avatar_dressed_cost` in
crates/lco-avatar/tests/avatar_gpu.rs, an ignored test):

| picture | 33,000 triangles a figure | 53,900 (the heaviest outfit of merge 2) | 54,900 (the heaviest outfit now) |
|---|---|---|---|
| one figure, 1000 px high | 0.09 ms | 0.114 ms | 0.111 ms |
| line-up of ten, 1440 px screen | 0.76-0.82 ms | 1.00 ms | 1.09 ms |

The last column is the first of four rounds on 2026-12-23. A game started to prepare its shaders on ten cores at about the same time:
the light outfit still cost what it cost on a quiet machine in the first round, but not in the later ones (line-up 0.81-1.51 against
1.30-2.30 ms), so those are not used. Measure again on a quiet machine, in a release build (a debug build gives six times as much). The test draws a few hundred pictures first
so that the card is awake, then sends pictures one after the other. Waiting for each picture gives numbers two to seven times as high:
the card then idles while the processor prepares the next one, and clocks down. So ten figures that all wear the heaviest outfit are
a little over the 1 ms a picture that a line-up may cost; the ready-made looks (30,000 to 38,000 triangles) are well below it. New
clothes have to fit into what is there, or save it elsewhere.

The first place to save is what nobody can ever see. A piece may say where that is (`unseen=` of `wear.Piece`): the sole inside the
upper of a shoe, the skin inside the wall of the tank top, the inner side of the headphones' cups. `post.py` takes those triangles out
at the very end, after shade and sway, so nothing that stays is moved or looks different; `DROPPED` in its output says how many, and
`LCO_WHOLE=1` builds the same file with them, to compare the pictures. Only take what is buried in another piece of the same item in
every pose: what is merely covered at rest (the skin under the arm hole, the underside of a skirt) shows in some clip.

## Where the shipped assets come from

`crates/lco-avatar/assets/` is filled by take-figure.py from `out/` here. Nothing in the assets is edited by hand. To change a
look or a clip: edit the sources here (`blender/`), run `./rebuild.sh models`, run take-figure.py, then update the SHA256SUMS
here (`./rebuild.sh check` after a full run).

## Chest prints

`blender/prints.py` holds the pictures (one sheet of its own, texture `prints`, a cell each) and the patches they lie on: an item
`print:<top>` for every top that takes one (`CHEST`), all with the one material `print.chest`. Which cell is shown is chosen at run time
(row `print` in rows.json, written by `scripts/avatar/take-figure.py`; `Rows::printed` in crates/lco-avatar/src/choices.rs is the one
place that decides whether there is a print at all). The prints that some tops always had stay on `mark.png` in the zone
`<top>/own`, which a chosen print hides; "usual" leaves everything as the top was made. A new picture goes to the end of `PRINTS` (the
sheet's 20 cells are full: one row more in `ROWS`, take-figure.py works out the places); its id is for ever, saved looks hold it. A new
top that shall take prints gets a line in `CHEST`, and the row's `on` follows by itself.

## Ignored (see .gitignore)

`out/*.glb`, `out/build/`, `out/tex/`, `blender/cache/`, `blender/home/`, `fast/target/`, `fast/libfigfast.so`, `render/target/`,
`stills/`, `sheets/`. The one-off helper scripts of the work stay in the sandbox repo.

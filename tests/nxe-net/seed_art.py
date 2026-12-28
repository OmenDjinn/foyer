"""Puts the net's made-up wide pictures, wide covers and logos where the NXE host looks for them (the cache of the
fixture), for game 900003 only: no program of the SteamGrid mod runs in a hidden run, so a game has none otherwise.
Usage: seed_art.py FIXTURE ART_DIR. A wide cover is named after Lutris' banner of the game (its mark, which is
the banner's mtime and size, crates/lco-media/src/data.rs `mark`), so it is copied under that name."""
import os, shutil, sys

fx, art = sys.argv[1], sys.argv[2]
cache = os.path.join(fx, "cache", "lutris-console")
for kind in ("heroes", "logos"):
    src = os.path.join(art, kind)
    if os.path.isdir(src):
        os.makedirs(os.path.join(cache, kind), exist_ok=True)
        for f in sorted(os.listdir(src)):
            shutil.copyfile(os.path.join(src, f), os.path.join(cache, kind, f))
src = os.path.join(art, "wide")
if os.path.isdir(src):
    os.makedirs(os.path.join(cache, "wide"), exist_ok=True)
    for f in sorted(os.listdir(src)):
        stem, ext = os.path.splitext(f)
        slug = stem.split("-", 1)[1]
        st = os.stat(os.path.join(fx, "data", "lutris", "banners", slug + ".jpg"))
        mark = f"{st.st_mtime_ns:x}x{st.st_size:x}"
        shutil.copyfile(os.path.join(src, f), os.path.join(cache, "wide", f"{stem}-{mark}{ext}"))

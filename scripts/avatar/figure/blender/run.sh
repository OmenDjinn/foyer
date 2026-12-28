#!/bin/bash
C=${CAPPED:-}; [ -x "$C" ] && CAP="$C 8" || CAP=""   # the memory cap is used where it exists
# Blender 5.3 (the files of the user's Flatpak, read only), headless, in the memory cap, with every home folder moved into this folder
cd "$(dirname "$0")"
H=$PWD/home
B=$HOME/.local/share/flatpak/app/org.blender.Blender/current/active/files/blender/blender
mkdir -p $H
exec $CAP nice -n 19 timeout 1200 \
 env -u WAYLAND_DISPLAY -u DISPLAY HOME=$H XDG_CONFIG_HOME=$H/.config XDG_CACHE_HOME=$H/.cache XDG_DATA_HOME=$H/.local/share BLENDER_USER_RESOURCES=$H/blender \
 OMP_NUM_THREADS=2 OPENBLAS_NUM_THREADS=2 LANG=C.UTF-8 PYTHONDONTWRITEBYTECODE=1 "$B" --background --factory-startup -t 2 --python "$@"

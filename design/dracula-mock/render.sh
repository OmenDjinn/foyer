#!/bin/sh
# Headless render of all screens; nothing is shown on the desktop.
D=$(cd "$(dirname "$0")" && pwd)
env -u WAYLAND_DISPLAY -u DISPLAY /usr/lib/electron43/electron --ozone-platform=headless --disable-gpu --no-sandbox --force-device-scale-factor=1 --user-data-dir="$D/.userdata" "$D/render.cjs"

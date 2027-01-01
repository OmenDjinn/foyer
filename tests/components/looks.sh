#!/bin/bash
# The proof that Foyer shows a theme that was updated on its own, and that one which does not start goes back by itself
# (docs/components.md). A hidden desktop, a made-up library and folders of its own; run.sh has the rest of the themes.
#   tests/components/looks.sh BINARY [OUT]
# OUT: the folder of the pictures and logs
set -euo pipefail
ROOT=$(cd "$(dirname "$0")/../.." && pwd)
BIN=$(realpath "${1:?BINARY}"); T=$(mktemp -d); trap 'rm -rf --one-file-system -- "$T"' EXIT
OUT=${2:-$T/out}; mkdir -p "$OUT"; OUT=$(realpath "$OUT")
export FOYER_PARTS=${FOYER_PARTS:-$(dirname "$BIN")/foyer-parts}
n=0 bad=0
ok() { n=$((n + 1)); if eval "$2"; then echo "ok   $1"; else bad=$((bad + 1)); echo "FAIL $1"; fi; }
FX=$T/fixture SHIP=$T/fixture/data/lutris-console
python3 -I "$ROOT/tests/fixture/build_fixture.py" "$FX" --mode synthetic --games 12 --covers --epoch 1767225600 >/dev/null
mkdir -p "$SHIP/shipped-themes" "$SHIP/shipped-nxe/lib" "$FX/config/lutris-console" "$T/web" "$T/sheets"
cp -r "$ROOT"/themes/{lco,lumen} "$SHIP/shipped-themes/"; cp -r "$ROOT/nxe/nxe" "$ROOT/nxe/scene.slint" "$SHIP/shipped-nxe/"
cp -rL "$ROOT/nxe/lib/." "$SHIP/shipped-nxe/lib/"
KEY=$T/secret; PUB=$("$ROOT/scripts/component.sh" key "$KEY")
printf 'component_from = "%s"\ncomponent_key = "%s"\n' "$T/web" "$PUB" >"$FX/config/lutris-console/config.toml"
foyer() { env -i HOME="$T" XDG_DATA_HOME="$FX/data" XDG_CONFIG_HOME="$FX/config" XDG_STATE_HOME="$FX/state" PATH=/usr/bin "$BIN" --components "$@"; }
publish() { # ID VERSION: what lies in $T/ID-VERSION
  sed -i "s/^version = .*/version = \"$2\"/" "$T/$1-$2/theme.toml"
  sed "s/\"version\": \"[^\"]*\"/\"version\": \"$2\"/" "$ROOT/packaging/components/$1.json" >"$T/sheets/$1.json"
  COMPONENT_SHEETS=$T/sheets "$ROOT/scripts/component.sh" pack "$1" "$T/$1-$2" --out "$T/web" >/dev/null 2>&1
  "$ROOT/scripts/component.sh" list "$T/web/$1-$2.json" "$T/web/components.json" --key "$KEY" >/dev/null
  foyer look >/dev/null; foyer update "$1"
}
used() { readlink "$SHIP/components/$1/current" 2>/dev/null | sed 's#.*/##' || true; }
shown() { # NAME THEME: one picture of Home
  printf 'theme = "%s"\n' "$2" >"$FX/config/lutris-console/ui.toml"; mkdir -p "$OUT/$1.png.d"; printf '12000 B\n1200 shot home\n900 quit\n' >"$OUT/$1.png.d/steps"
  env -u WAYLAND_DISPLAY -u DISPLAY -u DBUS_SESSION_BUS_ADDRESS -u PULSE_SERVER -u PIPEWIRE_REMOTE \
    "$ROOT/tests/bench/run-hidden.sh" --out "$OUT/$1.png" --size 1280x720 --fixture "$FX" --path-mode clean --marker "$OUT/$1.png.d/never" --timeout 90 --clean-exit \
    --env "LCO_LUTRIS_DATA_DIR=$FX/data/lutris" --env LCO_E2E_NXE=1 --env "NXE_STEPS=$OUT/$1.png.d/steps" --env NXE_NO_PAD=1 --env NXE_TRIAL=1 --env LCO_ARIA2C=/bin/true \
    --env LANG=C.UTF-8 --env "RUST_LOG=warn,lutris_console=info,lco_nxe=info" -- "$BIN" >"$OUT/$1.log" 2>&1 || true
  [[ -s $OUT/$1.png.d/home.png ]]
}
# the part of the picture that is this colour, in thousandths
part_of() { python3 -I - "$OUT/$1.png.d/home.png" "$2" <<'P'
import sys
from PIL import Image
im = Image.open(sys.argv[1]).convert("RGB"); want = tuple(int(sys.argv[2][i:i + 2], 16) for i in (0, 2, 4))
b = im.tobytes(); near = sum(all(abs(b[i + c] - want[c]) < 12 for c in range(3)) for i in range(0, len(b), 3)); print(3000 * near // len(b))
P
}
band() { # FILE: a band of a colour no theme has, over everything of it
  sed -i '0,/^export component Theme inherits[^{]*{/s//&\n    Rectangle { z: 9999; y: 0; height: 200px; background: #ff00c8; }/' "$1"; grep -q ff00c8 "$1"
}
for id in lumen nxe; do
  at=$SHIP/shipped-themes/$id; [[ $id != nxe ]] || at=$SHIP/shipped-nxe/nxe
  shown "$id-old" $id; ok "$id as it came with Foyer starts" '[[ $(part_of $id-old ff00c8) == 0 ]]'
  cp -r "$at" "$T/$id-1.0.7"; band "$T/$id-1.0.7/theme.slint"; publish $id 1.0.7
  ok "a changed $id is installed" '[[ $(used $id) == 1.0.7 ]]'
  shown "$id-new" $id; ok "and is what Foyer shows after the next start" '(( $(part_of $id-new ff00c8) > 100 ))'
done
# it compiles alone, but Foyer's own scene misses something in it: only a start can tell
cp -r "$T/nxe-1.0.7" "$T/nxe-1.0.8"; find "$T/nxe-1.0.8" -name '*.slint' -exec sed -i 's/\bBehind\b/BehindIt/g' {} +
publish nxe 1.0.8 >"$OUT/nxe-1.0.8.txt" 2>&1 || true
ok "a version of nxe that cannot start with this Foyer is installed" '[[ $(used nxe) == 1.0.8 ]]'
shown nxe-back nxe; ok "Foyer goes back to the one before by itself, and comes up" '[[ $(used nxe) == 1.0.7 ]] && (( $(part_of nxe-back ff00c8) > 100 ))'
echo "$((n - bad)) of $n"; [[ $bad == 0 ]]

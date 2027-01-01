#!/bin/bash
# The proof that the files of the web browser are used by the real browser when they were updated on their own, and that a set whose
# add-on does not work goes back by itself (docs/components.md). Brave Origin runs in a hidden desktop without a network, with a
# profile of its own; the user's is not touched. run.sh has the rest.
#   tests/components/browser.sh BINARY [OUT]
# OUT: the folder of the pictures and logs
set -euo pipefail
ROOT=$(cd "$(dirname "$0")/../.." && pwd)
BIN=$(realpath "${1:?BINARY}"); T=$(mktemp -d); trap 'rm -rf --one-file-system -- "$T"' EXIT
command -v brave-origin >/dev/null || { echo "Brave Origin is not installed here"; exit 3; }
OUT=${2:-$T/out}; mkdir -p "$OUT"; OUT=$(realpath "$OUT")
export FOYER_PARTS=${FOYER_PARTS:-$(dirname "$BIN")/foyer-parts}
n=0 bad=0
ok() { n=$((n + 1)); if eval "$2"; then echo "ok   $1"; else bad=$((bad + 1)); echo "FAIL $1"; fi; }
FX=$T/fixture SHIP=$T/fixture/data/lutris-console
python3 -I "$ROOT/tests/fixture/build_fixture.py" "$FX" --mode synthetic --games 6 --covers --epoch 1767225600 >/dev/null
mkdir -p "$SHIP/shipped-themes" "$SHIP/shipped-nxe/lib" "$FX/config/lutris-console" "$T/web" "$T/sheets"
cp -r "$ROOT/themes/lco" "$SHIP/shipped-themes/"; cp -r "$ROOT/nxe/nxe" "$ROOT/nxe/scene.slint" "$SHIP/shipped-nxe/"
cp -rL "$ROOT/nxe/lib/." "$SHIP/shipped-nxe/lib/"
KEY=$T/secret; PUB=$("$ROOT/scripts/component.sh" key "$KEY")
printf 'component_from = "%s"\ncomponent_key = "%s"\n' "$T/web" "$PUB" >"$FX/config/lutris-console/config.toml"
foyer() { env -i HOME="$T" XDG_DATA_HOME="$FX/data" XDG_CONFIG_HOME="$FX/config" XDG_STATE_HOME="$FX/state" PATH=/usr/bin "$BIN" --components "$@"; }
publish() { # VERSION: what lies in $T/web-VERSION
  sed "s/\"version\": \"[^\"]*\"/\"version\": \"$1\"/" "$ROOT/packaging/components/browser.json" >"$T/sheets/browser.json"
  COMPONENT_SHEETS=$T/sheets "$ROOT/scripts/component.sh" pack browser "$T/web-$1" --out "$T/web" >/dev/null 2>&1
  "$ROOT/scripts/component.sh" list "$T/web/browser-$1.json" "$T/web/components.json" --key "$KEY" >/dev/null
  foyer look >/dev/null; foyer update browser
}
used() { readlink "$SHIP/components/browser/current" 2>/dev/null | sed 's#.*/##' || true; }
state() { python3 -I -c 'import json,sys; print(json.dumps(json.load(open(sys.argv[1]))["parts"].get("browser",{})))' "$SHIP/components/state.json" 2>/dev/null || cat "$SHIP/components/state.json"; }
start() { # NAME SECONDS: Foyer starts its web browser, which stays open for so long
  mkdir -p "$OUT/$1.png.d"
  printf '12000 B\n1500 call Session.launch app:browser .\n3000 shot start\n%s shot end\n900 quit\n' "$(($2 * 1000))" >"$OUT/$1.png.d/steps"
  # (on KDE it loads parts of Qt that find no screen here)
  env -u WAYLAND_DISPLAY -u DISPLAY -u DBUS_SESSION_BUS_ADDRESS -u PULSE_SERVER -u PIPEWIRE_REMOTE \
    "$ROOT/tests/bench/run-hidden.sh" --out "$OUT/$1.png" --size 1280x720 --fixture "$FX" --path-mode clean --marker "$OUT/$1.png.d/never" --timeout $(($2 + 60)) --clean-exit \
    --env "LCO_LUTRIS_DATA_DIR=$FX/data/lutris" --env LCO_E2E_NXE=1 --env "NXE_STEPS=$OUT/$1.png.d/steps" --env NXE_NO_PAD=1 --env LCO_ARIA2C=/bin/true --env XDG_CURRENT_DESKTOP=test \
    --env LANG=C.UTF-8 --env "RUST_LOG=warn,lutris_console=info,lco_nxe=info,lco_core=debug" -- env -u LGUI_FIXTURE "$BIN" >"$OUT/$1.log" 2>&1 || true
  sed -i 's/\x1b\[[0-9;]*m//g' "$OUT/$1.png.d/command.log"
}
said() { grep -q "$2" "$OUT/$1.png.d/command.log"; }
hello() { sed -n 's/.*browser helper: version //p' "$OUT/$1.png.d/command.log" | tail -1; }
make() { cp -r "$ROOT/crates/lco-web/browser" "$T/web-$1"; python3 -I - "$T/web-$1/browser.json" "$1" <<'P'
import json, sys
p, v = sys.argv[1:]; d = json.load(open(p))
# (a browser inside this sandbox cannot make its own: a start option that comes from the part)
d["version"] = v; d["args"] += ["--no-sandbox", "--disable-gpu"]
json.dump(d, open(p, "w"), indent=2)
P
}
make 1.0.7; echo "// changed" >>"$T/web-1.0.7/ext/bg.js"; publish 1.0.7
ok "a changed set of files is installed" '[[ $(used) == 1.0.7 ]]'
start good 25
ok "the browser starts with it, and its new add-on answers" 'said good "browser helper: connected" && [[ $(hello good) == 1.0.* ]]'
ok "Foyer notes that it works here" 'grep -q "\"worked\": *\"1.0.7\"" "$SHIP/components/state.json"'
make 1.0.8; echo 'this is no JavaScript (' >"$T/web-1.0.8/ext/bg.js"; publish 1.0.8
ok "a set whose add-on cannot run is installed: only the browser can tell" '[[ $(used) == 1.0.8 ]]'
start bad1 60
ok "its add-on says nothing: that is one failure" 'said bad1 "it did not come" && [[ $(used) == 1.0.8 ]]'
start bad2 60
ok "after the second one Foyer goes back to the one before by itself" '[[ $(used) == 1.0.7 ]]'
start again 25
ok "and the browser works again" 'said again "browser helper: connected" && [[ $(hello again) == $(hello good) ]]'
echo "$((n - bad)) of $n"; [[ $bad == 0 ]]

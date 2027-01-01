#!/bin/bash
# Install lutris-console for the current user. Touches only:
#   $HOME/.local/bin/lutris-console
#   $XDG_DATA_HOME/applications/org.lutrisconsole.Console.desktop
#   $XDG_DATA_HOME/icons/hicolor/scalable/apps/org.lutrisconsole.Console.svg
#   $XDG_DATA_HOME/lutris-console/shipped-themes/**   (the widget library lco/ and every folder of themes/ with a
#                                                     theme.toml not named _*: themes/lumen and themes/iris. NXE lives in
#                                                     shipped-nxe/)
#   $XDG_DATA_HOME/lutris-console/shipped-nxe/**   (the NXE theme and its library: nxe/)
#   $XDG_DATA_HOME/lutris-console/helper/**   (the Python helper of the Properties page: lco_lutris_helper.py and
#                                              lco_helper/, spec 4.4; the one path the binary looks in)
#   $HOME/.local/bin/lco-theme   (the theme checker, when built)
#   $HOME/.local/bin/lco-steam-env   (the Steam launch wrapper the lutris-console Millennium plugin puts in
#                                     front of a Steam game, when built; the plugin leaves it out when missing)
#   $HOME/.local/lib/lutris-console/gsr/gpu-screen-recorder   (the screen recorder of the Share tab, from $LCO_GSR_BUILD; a
#                                     warning and no file when it is not built)
#   $HOME/.local/lib/lutris-console/aria2c/aria2c   (the download engine of the Downloads page, our patched
#                                     aria2-next, from $LCO_ARIA2_BUILD; a warning and no file when it is not built)
#   $HOME/.local/lib/lutris-console/spotify/foyer-spotify   (the official extension Spotify, when built; it is used only where the
#                                     user has it, docs/components.md)
#   $XDG_DATA_HOME/lutris-console/manifest   (what this script installed, with checksums)
# It refuses to overwrite a file it did not install itself, refuses a test build (a binary whose --version
# ends in +e2e, spec 9), and never touches Lutris, KWin or any system setting. Everything else under
# $XDG_DATA_HOME/lutris-console (state.db, backups/, helper-cache/, extension data, user themes) is the user's
# and is never installed over or removed.
#   scripts/install.sh [--no-build] [--binary PATH] [--dry-run]
#   scripts/install.sh --helper-path   (prints where the helper is installed and exits; writes nothing)
set -eu
ROOT=$(cd "$(dirname "$0")/.." && pwd)
# the data home: $XDG_DATA_HOME when absolute, else ~/.local/share (the rule of the binary,
# lco_core::lutris_helper::data_home_with; core_helper_path_single_source holds the two equal)
case ${XDG_DATA_HOME:-} in /*) DATA=$XDG_DATA_HOME;; *) DATA=$HOME/.local/share;; esac
BIN_DIR=$HOME/.local/bin
BUILD=1; BINARY=$ROOT/target/release/lutris-console; DRY=0
HELPER_DIR=$DATA/lutris-console/helper
HELPER_FILE=$HELPER_DIR/lco_lutris_helper.py
while [[ $# -gt 0 ]]; do case $1 in
  --no-build) BUILD=0; shift;; --binary) BINARY=$2; BUILD=0; shift 2;; --dry-run) DRY=1; shift;;
  --helper-path) echo "$HELPER_FILE"; exit 0;;
  *) echo "unknown option $1" >&2; exit 2;; esac; done
MANIFEST=$DATA/lutris-console/manifest
declare -A SRC=(
  ["$BIN_DIR/lutris-console"]=$BINARY
  ["$DATA/applications/org.lutrisconsole.Console.desktop"]=$ROOT/packaging/org.lutrisconsole.Console.desktop
  ["$DATA/icons/hicolor/scalable/apps/org.lutrisconsole.Console.svg"]=$ROOT/packaging/org.lutrisconsole.Console.svg )
# the shipped themes: the library (lco/) and every theme folder with a theme.toml whose name does not start with _
# (Lumen and Iris); folders starting with _ are test themes
SHIPPED=$DATA/lutris-console/shipped-themes
THEME_DIRS=("$ROOT/themes/lco")
for d in "$ROOT"/themes/*/; do d=${d%/}; [[ ${d##*/} == _* || ! -f $d/theme.toml ]] || THEME_DIRS+=("$d"); done
while IFS= read -r -d '' f; do SRC["$SHIPPED/${f#"$ROOT"/themes/}"]=$f; done \
  < <(find "${THEME_DIRS[@]}" -type f -print0)
while IFS= read -r -d '' f; do SRC["$DATA/lutris-console/shipped-nxe/${f#"$ROOT"/nxe/}"]=$f; done \
  < <(find -L "$ROOT/nxe" -type f -print0)
# the helper (spec 4.4): its entry file and its package, never its tests, README or byte-code
SRC["$HELPER_FILE"]=$ROOT/helper/lco_lutris_helper.py
while IFS= read -r -d '' f; do SRC["$HELPER_DIR/${f#"$ROOT"/helper/}"]=$f; done \
  < <(find "$ROOT/helper/lco_helper" -name __pycache__ -prune -o -type f -name '*.py' -print0)
# No extension comes with Foyer. An older version of this script put Cyberpunk Mods here: it goes out below, as every file that is
# no longer shipped (scripts/cyberpunk-mods.sh puts it in as an extension of the user's own)
SHIPPED_EXT=$DATA/lutris-console/shipped-extensions
# what came with Foyer of the parts that are updated on their own (docs/components.md): added below, when they are found
SHIPPED_PARTS=$DATA/lutris-console/shipped-components/components.json
# a manifest line is only trusted for a path this script could have installed: absolute, no '..',
# under one of its install roots: the bin folder, shipped-themes/, shipped-nxe/, shipped-extensions/, shipped-components/, helper/, the manifest, the desktop entry and
# icons (never the rest of $DATA/lutris-console: state.db, backups, helper-cache, ext-data, extensions and the
# user themes are the user's data) (a hostile or damaged manifest must not make it delete elsewhere)
in_roots() {
  case $1 in /*) ;; *) return 1;; esac
  case $1 in */../*|*/..|*/./*|*/.) return 1;; esac
  case $1 in "$HOME/.local/lib/lutris-console/amethyst/"*|"$HOME/.local/lib/lutris-console/msvc-runtime/"*) return 1;; esac  # links to folders of the user
  case $1 in "$BIN_DIR"/*|"$DATA/lutris-console/shipped-themes/"*|"$DATA/lutris-console/shipped-nxe/"*|"$DATA/lutris-console/shipped-extensions/"*|"$DATA/lutris-console/shipped-components/"*|"$DATA/lutris-console/helper/"*|"$HOME/.local/lib/lutris-console/"*/*|"$DATA/lutris-console/manifest"|"$DATA/applications/"*|"$DATA/icons/"*) return 0;; esac
  return 1
}
sum() { sha256sum "$1" | cut -d' ' -f1; }
# an update of Foyer's own that was stopped half way (docs/updates.md): the manifest does not know yet which of its files are
# in, the lists of its two versions do
half() { [[ -f $DATA/lutris-console/updates/swap.json ]] && grep -qsF "\"$(sum "$1")\"" "$DATA"/lutris-console/updates/sets/*/release.json; }
ours() { { [[ -f $MANIFEST ]] && [[ "$(grep -F "  $1" "$MANIFEST" | cut -d' ' -f1)" == "$(sum "$1")" ]]; } || half "$1"; }

if [[ $BUILD == 1 ]]; then
  [[ $DRY == 1 ]] || (cd "$ROOT" && nice -n 15 cargo build --release -p lco-ui -p lco-themes -p lco-core -p lco-parts -p lco-spotify -j8)
fi
# the theme checker sits next to the binary (the app looks for it there); assigned AFTER the build,
# and a missing one is an error: the app refuses user themes without it
LCOTHEME=$(dirname "$BINARY")/lco-theme
if [[ $DRY == 1 ]]; then SRC["$BIN_DIR/lco-theme"]=$LCOTHEME
elif [[ -f $LCOTHEME ]]; then SRC["$BIN_DIR/lco-theme"]=$LCOTHEME
else echo "lco-theme not found at $LCOTHEME: build it (cargo build --release -p lco-themes); the app refuses user themes without it" >&2; exit 1; fi
# the Steam launch wrapper, from the same build: optional (the Steam plugin only uses an installed one)
STEAMENV=$(dirname "$BINARY")/lco-steam-env
if [[ $DRY == 1 || -f $STEAMENV ]]; then SRC["$BIN_DIR/lco-steam-env"]=$STEAMENV
else echo "note: lco-steam-env not found at $STEAMENV (cargo build --release -p lco-core): Steam games get no console launch options" >&2; fi
# the extension Spotify, from the same build: optional
SPOTIFY=$(dirname "$BINARY")/foyer-spotify
if [[ $DRY == 1 || -f $SPOTIFY ]]; then SRC["$HOME/.local/lib/lutris-console/spotify/foyer-spotify"]=$SPOTIFY
else echo "note: foyer-spotify not found at $SPOTIFY (cargo build --release -p lco-spotify): the extension Spotify has to be downloaded" >&2; fi
# the screen recorder of the Share tab (our patched gpu-screen-recorder), alone in its folder (it must use
# /usr/bin/gsr-kms-server, of any version from 6.1.7 to 6.2.5): optional, the Share rows are off without it
GSR_DIR=$HOME/.local/lib/lutris-console/gsr
GSR_BUILD=${LCO_GSR_BUILD:-$ROOT/../gpu-screen-recorder/build/gpu-screen-recorder}
if [[ -f $GSR_BUILD ]]; then SRC["$GSR_DIR/gpu-screen-recorder"]=$GSR_BUILD
else echo "warning: the screen recorder was not found at $GSR_BUILD (set LCO_GSR_BUILD): the Share tab has no recording" >&2; fi
# the download engine (our patched aria2-next, as Varia has it), alone in its folder: optional, the Downloads page says when it is missing
# (an aria2c on the PATH, or a Varia that runs, also serves)
ARIA2_DIR=$HOME/.local/lib/lutris-console/aria2c
ARIA2_BUILD=${LCO_ARIA2_BUILD:-$ROOT/../varia/bin/aria2-next}
if [[ -f $ARIA2_BUILD ]]; then SRC["$ARIA2_DIR/aria2c"]=$ARIA2_BUILD
else echo "warning: aria2c was not found at $ARIA2_BUILD (set LCO_ARIA2_BUILD): downloads need an aria2c on the PATH or a running Varia" >&2; fi
# which version of each part that is (docs/components.md): without it Foyer takes them for builds of the user's own and leaves them alone
PARTS_TOOL=${FOYER_PARTS:-$(dirname "$BINARY")/foyer-parts}
partslist=
if [[ $DRY == 1 ]]; then SRC["$SHIPPED_PARTS"]=$SHIPPED_PARTS
elif [[ -x $PARTS_TOOL ]]; then
  partslist=$(mktemp -d)
  for part in "recorder $GSR_BUILD" "downloads $ARIA2_BUILD"; do
    [[ ! -f ${part#* } ]] || "$PARTS_TOOL" shipped "$partslist/components.json" "$ROOT/packaging/components/${part%% *}.json" "${part#* }"
  done
  [[ ! -f $partslist/components.json ]] || SRC["$SHIPPED_PARTS"]=$partslist/components.json
elif [[ -f $GSR_BUILD || -f $ARIA2_BUILD ]]; then
  echo "warning: foyer-parts not found at $PARTS_TOOL (cargo build --release -p lco-parts): the recorder and aria2c count as builds of your own" >&2
fi
[[ $DRY == 1 || -f $BINARY ]] || { echo "binary not found: $BINARY" >&2; exit 1; }
if [[ -f $BINARY ]]; then
  # a test build (cargo feature e2e) is never installed (spec 9, review 3): its --version ends in +e2e
  VERSION=$("$BINARY" --version 2>/dev/null) || { echo "$BINARY --version failed: not installed" >&2; exit 1; }
  case $VERSION in
    *+e2e) echo "refusing to install $BINARY: it is a test build ($VERSION); build it with: cargo build --release -p lco-ui" >&2; exit 1;;
  esac
  # the binary looks for its helper in exactly one place; it must be the place this script installs it
  WANT=$(HOME=$HOME XDG_DATA_HOME=$DATA "$BINARY" --helper-path 2>/dev/null) || WANT="(no answer)"
  if [[ $WANT != "$HELPER_FILE" ]]; then
    echo "refusing to install: $BINARY looks for its helper at $WANT, this script installs it at $HELPER_FILE" >&2; exit 1
  fi
fi
done_n=0
for dst in "${!SRC[@]}"; do
  if [[ -e $dst || -L $dst ]] && ! ours "$dst"; then
    echo "refusing to overwrite $dst: it was not installed by this script (or was changed)" >&2; exit 1
  fi
done
new=$(mktemp); old=$(mktemp); gone=$(mktemp)
[[ $DRY == 1 || ! -f $MANIFEST ]] || cp "$MANIFEST" "$old"
# the manifest is rewritten on every way out, so an interrupted install still lists what it put
# there (the next run does not then refuse its own files); entries of the old manifest that were
# not replaced stay listed, except files this run removed or found already gone ($gone)
write_manifest() {
  [[ $DRY == 1 || ! -s $new ]] && return 0
  mkdir -p "$(dirname "$MANIFEST")"
  # whole-path compare: a path that is only the start of another (foo, foo.bak) is not "listed"
  local newp; newp=$(mktemp); sed 's/^[^ ]*  //' "$new" >"$newp"
  { cat "$new"; while read -r sm p; do grep -qxF -- "$p" "$newp" || grep -qxF -- "$p" "$gone" || echo "$sm  $p"; done <"$old"; } | sort -k2 >"$MANIFEST.tmp" && mv "$MANIFEST.tmp" "$MANIFEST"
  rm -f "$newp"
}
tmpdst=""
trap 'write_manifest; rm -f "$new" "$old" "$gone" ${tmpdst:+"$tmpdst"} ${partslist:+"$partslist/components.json"}; [[ -z $partslist ]] || rmdir "$partslist"' EXIT
for dst in "${!SRC[@]}"; do
  echo "install: $dst"
  [[ $DRY == 1 ]] && continue
  mkdir -p "$(dirname "$dst")"
  if [[ $dst == */bin/lutris-console || $dst == */bin/lco-theme || $dst == */bin/lco-steam-env || $dst == */gsr/gpu-screen-recorder || $dst == */aria2c/aria2c || $dst == */spotify/foyer-spotify ]]; then fmode=755; else fmode=644; fi
  # copied to a temp name beside it, then renamed over it: the path is never missing or half written (a Steam
  # game that starts during an install runs lco-steam-env). An interrupted run's temp file goes in the exit trap.
  tmpdst="$dst.new.$$"
  install -m "$fmode" "${SRC[$dst]}" "$tmpdst" && mv -f "$tmpdst" "$dst" || { rm -f "$tmpdst"; exit 1; }
  tmpdst=""
  echo "$(sum "$dst")  $dst" >>"$new"
  # test hook: stop after N files, as an interrupted install does (the exit trap still writes the manifest)
  if [[ -n ${LCO_INSTALL_STOP_AFTER:-} ]] && (( ++done_n >= LCO_INSTALL_STOP_AFTER )); then exit 1; fi
done
if [[ $DRY == 0 ]]; then
  # files of an older install that are no longer shipped: removed when unchanged, else left and named
  while read -r sm p; do
    [[ -n ${SRC[$p]+x} ]] && continue
    if ! in_roots "$p"; then echo "ignored (not an install path): $p" >&2; continue; fi
    if [[ ! -e $p ]]; then echo "$p" >>"$gone"
    elif [[ "$(sum "$p")" == "$sm" ]] || half "$p"; then rm -- "$p"; echo "$p" >>"$gone"; echo "removed (no longer shipped): $p"
    else echo "left alone (changed, no longer shipped): $p" >&2; echo "$sm  $p" >>"$new"; fi
  done <"$old"
  # the folders that the removals above emptied (an old theme's folder is no theme without its theme.toml, but it is
  # clutter): only under the install roots of themes and extensions, never the user's own
  for r in "$DATA/lutris-console/shipped-themes" "$DATA/lutris-console/shipped-nxe" "$SHIPPED_EXT" "${SHIPPED_PARTS%/*}"; do
    [[ -d $r ]] && find "$r" -xdev -mindepth 1 -type d -empty -delete
  done
  echo "install: $MANIFEST"; write_manifest
  command -v update-desktop-database >/dev/null && update-desktop-database "$DATA/applications" 2>/dev/null || true
fi
case ":$PATH:" in *":$BIN_DIR:"*) ;; *) echo "note: $BIN_DIR is not on PATH";; esac
echo "helper: $HELPER_FILE (check it with: lutris-console --check-helper)"
echo "done. Config (optional): ${XDG_CONFIG_HOME:-$HOME/.config}/lutris-console/config.toml"

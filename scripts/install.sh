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
#   $HOME/.local/lib/lutris-console/aria2c/aria2c   (the download engine of the Downloads page, the Varia fork's patched
#                                     aria2c, from $LCO_ARIA2_BUILD; a warning and no file when it is not built)
#   $XDG_DATA_HOME/lutris-console/shipped-extensions/**   (the extensions that come with the console, each in a folder
#                                     named by its id: extensions/cyberpunk-mods; off until the user turns it on)
#   $HOME/.local/lib/lutris-console/amethyst, msvc-runtime   (links to what the Cyberpunk mods extension reads: the
#                                     Amethyst Mod Manager's AppDir, from $LCO_AMETHYST_DIR, and the Windows runtime
#                                     files, from $LCO_MSVC_RUNTIME; a warning and no link when they are not there)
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
# the shipped extensions: each folder is named by the id in its extension.toml, never its byte-code
SHIPPED_EXT=$DATA/lutris-console/shipped-extensions
for d in "$ROOT/extensions/cyberpunk-mods"; do
  id=$(sed -n 's/^id *= *"\([A-Za-z0-9._-]*\)".*/\1/p' "$d/extension.toml" | head -1)
  [[ -n $id && $id != .* ]] || { echo "no id in $d/extension.toml" >&2; exit 1; }
  while IFS= read -r -d '' f; do SRC["$SHIPPED_EXT/$id/${f#"$d"/}"]=$f; done \
    < <(find "$d" -name __pycache__ -prune -o -type f -print0)
done
# a manifest line is only trusted for a path this script could have installed: absolute, no '..',
# under one of its install roots: the bin folder, shipped-themes/, shipped-nxe/, shipped-extensions/, helper/, the manifest, the desktop entry and
# icons (never the rest of $DATA/lutris-console: state.db, backups, helper-cache, ext-data, extensions and the
# user themes are the user's data) (a hostile or damaged manifest must not make it delete elsewhere)
in_roots() {
  case $1 in /*) ;; *) return 1;; esac
  case $1 in */../*|*/..|*/./*|*/.) return 1;; esac
  case $1 in "$BIN_DIR"/*|"$DATA/lutris-console/shipped-themes/"*|"$DATA/lutris-console/shipped-nxe/"*|"$DATA/lutris-console/shipped-extensions/"*|"$DATA/lutris-console/helper/"*|"$HOME/.local/lib/lutris-console/gsr/"*|"$HOME/.local/lib/lutris-console/aria2c/"*|"$DATA/lutris-console/manifest"|"$DATA/applications/"*|"$DATA/icons/"*) return 0;; esac
  return 1
}
sum() { sha256sum "$1" | cut -d' ' -f1; }
# an update of Foyer's own that was stopped half way (docs/updates.md): the manifest does not know yet which of its files are
# in, the lists of its two versions do
half() { [[ -f $DATA/lutris-console/updates/swap.json ]] && grep -qsF "\"$(sum "$1")\"" "$DATA"/lutris-console/updates/sets/*/release.json; }
ours() { { [[ -f $MANIFEST ]] && [[ "$(grep -F "  $1" "$MANIFEST" | cut -d' ' -f1)" == "$(sum "$1")" ]]; } || half "$1"; }

if [[ $BUILD == 1 ]]; then
  [[ $DRY == 1 ]] || (cd "$ROOT" && nice -n 15 cargo build --release -p lco-ui -p lco-themes -p lco-core -j8)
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
# the screen recorder of the Share tab (our patched gpu-screen-recorder), alone in its folder (it must use
# /usr/bin/gsr-kms-server): optional, the Share rows are off without it
GSR_DIR=$HOME/.local/lib/lutris-console/gsr
GSR_BUILD=${LCO_GSR_BUILD:-$ROOT/../gpu-screen-recorder/build/gpu-screen-recorder}
if [[ -f $GSR_BUILD ]]; then SRC["$GSR_DIR/gpu-screen-recorder"]=$GSR_BUILD
else echo "warning: the screen recorder was not found at $GSR_BUILD (set LCO_GSR_BUILD): the Share tab has no recording" >&2; fi
# the download engine (the Varia fork's patched aria2c), alone in its folder: optional, the Downloads page says when it is missing
# (an aria2c on the PATH, or a Varia that runs, also serves)
ARIA2_DIR=$HOME/.local/lib/lutris-console/aria2c
ARIA2_BUILD=${LCO_ARIA2_BUILD:-$ROOT/../varia/bin/aria2c}
if [[ -f $ARIA2_BUILD ]]; then SRC["$ARIA2_DIR/aria2c"]=$ARIA2_BUILD
else echo "warning: aria2c was not found at $ARIA2_BUILD (set LCO_ARIA2_BUILD): downloads need an aria2c on the PATH or a running Varia" >&2; fi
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
trap 'write_manifest; rm -f "$new" "$old" "$gone" ${tmpdst:+"$tmpdst"}' EXIT
for dst in "${!SRC[@]}"; do
  echo "install: $dst"
  [[ $DRY == 1 ]] && continue
  mkdir -p "$(dirname "$dst")"
  if [[ $dst == */bin/lutris-console || $dst == */bin/lco-theme || $dst == */bin/lco-steam-env || $dst == */gsr/gpu-screen-recorder || $dst == */aria2c/aria2c ]]; then fmode=755; else fmode=644; fi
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
  for r in "$DATA/lutris-console/shipped-themes" "$DATA/lutris-console/shipped-nxe" "$SHIPPED_EXT"; do
    [[ -d $r ]] && find "$r" -xdev -mindepth 1 -type d -empty -delete
  done
  echo "install: $MANIFEST"; write_manifest
  # what the Cyberpunk mods extension reads, as links (500 MB that stay where they are): only a missing or broken link is
  # written, or one whose target was named in the variable. A folder or another working link with that name is left alone
  link() { # NAME TARGET WHAT NAMED
    local at=$HOME/.local/lib/lutris-console/$1
    if [[ ! -e $2 ]]; then echo "warning: $3 not found at $2: the Cyberpunk mods extension says so when it is opened" >&2
    elif [[ -e $at && ! -L $at ]]; then echo "left alone (not a link): $at" >&2
    elif [[ -e $at && -z $4 && $(readlink "$at") != "$2" ]]; then echo "left alone (points to $(readlink "$at")): $at" >&2
    else mkdir -p "$(dirname "$at")"; ln -sfn "$2" "$at"; echo "link: $at -> $2"; fi
  }
  link amethyst "${LCO_AMETHYST_DIR:-$ROOT/../amethyst-mod-manager/2.6.6/AppDir}" "the mod engine (LCO_AMETHYST_DIR)" "${LCO_AMETHYST_DIR:-}"
  link msvc-runtime "${LCO_MSVC_RUNTIME:-$ROOT/../msvc-runtime-14.52}" "the Windows runtime files (LCO_MSVC_RUNTIME)" "${LCO_MSVC_RUNTIME:-}"
  command -v update-desktop-database >/dev/null && update-desktop-database "$DATA/applications" 2>/dev/null || true
fi
case ":$PATH:" in *":$BIN_DIR:"*) ;; *) echo "note: $BIN_DIR is not on PATH";; esac
echo "helper: $HELPER_FILE (check it with: lutris-console --check-helper)"
echo "done. Config (optional): ${XDG_CONFIG_HOME:-$HOME/.config}/lutris-console/config.toml"

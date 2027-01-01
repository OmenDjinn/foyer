#!/bin/bash
# Remove exactly the files scripts/install.sh installed (listed in its manifest), and the byte-code
# Python left beside the installed helper. A file that changed since the install is left alone and reported. Your data stays unless --purge: the
# config folder, state.db and extension data, the cache and the state folder (logs, theme
# cache) are each listed with what --purge would delete; backups of Lutris's pga.db are listed too.
# What Foyer's own updates keep (updates/: the version before, a download) goes with the program, except updates/changed:
# files of Foyer that were edited by hand. So do the parts that were updated or installed on their own (components/).
# --purge only lists those folders and deletes nothing until --yes is added.
# --purge --yes keeps backups/ (dated copies of Lutris's pga.db: after a purge they may be the only copy left);
# add --backups to delete those too.
#   scripts/uninstall.sh [--purge [--yes] [--backups]]
set -eu
DATA=${XDG_DATA_HOME:-$HOME/.local/share}
CONF=${XDG_CONFIG_HOME:-$HOME/.config}/lutris-console
MANIFEST=$DATA/lutris-console/manifest
PURGE=0; YES=0; WITHBK=0
for a in "$@"; do case $a in --purge) PURGE=1;; --yes) YES=1;; --backups) WITHBK=1;; *) echo "unknown option $a" >&2; exit 2;; esac; done
DATA_DIR=$DATA/lutris-console
CACHE_DIR=${XDG_CACHE_HOME:-$HOME/.cache}/lutris-console
STATE_DIR=${XDG_STATE_HOME:-$HOME/.local/state}/lutris-console
BACKUPS=$DATA_DIR/backups
BIN_DIR=$HOME/.local/bin
# only paths install.sh could have written: absolute, no '..', under its install roots
in_roots() {
  case $1 in /*) ;; *) return 1;; esac
  case $1 in */../*|*/..|*/./*|*/.) return 1;; esac
  case $1 in "$HOME/.local/lib/lutris-console/amethyst/"*|"$HOME/.local/lib/lutris-console/msvc-runtime/"*) return 1;; esac  # links to folders of the user
  case $1 in "$BIN_DIR"/*|"$DATA/lutris-console/shipped-themes/"*|"$DATA/lutris-console/shipped-nxe/"*|"$DATA/lutris-console/shipped-extensions/"*|"$DATA/lutris-console/shipped-components/"*|"$DATA/lutris-console/helper/"*|"$HOME/.local/lib/lutris-console/"*/*|"$DATA/lutris-console/manifest"|"$DATA/applications/"*|"$DATA/icons/"*) return 0;; esac
  return 1
}
# an update of Foyer's own that was stopped half way (docs/updates.md): the manifest does not know yet which of its files are
# in, the lists of its two versions do
UPDATES=$DATA/lutris-console/updates
half() { [[ -f $UPDATES/swap.json ]] && grep -qsF "\"$(sha256sum "$1" | cut -d' ' -f1)\"" "$UPDATES"/sets/*/release.json; }
# The parts that were updated or installed on their own (docs/components.md), unless another copy of Foyer goes on with them.
# Foyer takes them out itself, so it has to be there still: some put files into the folders of games, into Steam or into the
# settings of Vulkan.
parts_go() {
  local parts=$DATA/lutris-console/components layer=$DATA/vulkan/implicit_layer.d/VkLayer_presentmon.json rc=0
  [[ -d $parts && ! -L $parts ]] || return 0
  if [[ -e $HOME/Applications/Foyer.AppImage || -e ${LCO_SYSTEM_BIN:-/usr/bin}/lutris-console ]]; then
    echo "kept, another Foyer uses it: $parts"
    return 0
  fi
  [[ ! -x $BIN_DIR/lutris-console ]] || "$BIN_DIR/lutris-console" --components leave || rc=$?
  if [[ $rc == 3 ]]; then echo "Foyer stays until that is done. Then run this again." >&2; exit 1; fi
  [[ -d $parts ]] || return 0
  # it does not start. Vulkan reads PresentMon's layer from there; a file of the user's own from before comes back
  if grep -qsF "$parts/presentmon/" "$layer"; then
    rm -- "$layer"; echo "removed: $layer"
    if [[ -f $parts/presentmon/kept-VkLayer_presentmon.json ]]; then
      cp -- "$parts/presentmon/kept-VkLayer_presentmon.json" "$layer"; echo "put back, it was yours: $layer"
    fi
  fi
  rm -r -- "$parts"; echo "removed: $parts"
  if [[ -e /usr/local/lib/foyer-parts/remove ]]; then echo "still in your system: the controller service or the recorder's helper. This takes them out: sudo sh /usr/local/lib/foyer-parts/remove"; fi
}
if [[ ! -f $MANIFEST ]]; then echo "nothing to uninstall: $MANIFEST does not exist"; else
  parts_go
  while read -r sum path; do
    if ! in_roots "$path"; then echo "ignored (not an install path): $path" >&2
    elif [[ ! -e $path ]]; then echo "already gone: $path"
    elif [[ "$(sha256sum "$path" | cut -d' ' -f1)" != "$sum" ]] && ! half "$path"; then echo "left alone (changed since install): $path" >&2
    else rm -- "$path"; echo "removed: $path"; fi
  done <"$MANIFEST"
  rm -- "$MANIFEST"; echo "removed: $MANIFEST"
  # what such an update had put in already though no manifest lists it, and the copies that wait beside their places
  if [[ -f $UPDATES/swap.json ]]; then
    while IFS= read -r rel; do
      case $rel in bin/*) f=$BIN_DIR/${rel#bin/};; lib/*) f=$HOME/.local/$rel;; share/*) f=$DATA/${rel#share/};; *) continue;; esac
      in_roots "$f" || continue
      if [[ -f $f ]] && half "$f"; then rm -- "$f"; echo "removed: $f"; fi
      for w in "${f%/*}"/.lco-swap-*; do [[ ! -f $w ]] || rm -- "$w"; done
    done < <(sed -n 's/^    "\([^"]*\)": {$/\1/p' "$UPDATES"/sets/*/release.json 2>/dev/null | sort -u)
  fi
  [[ -d $DATA/lutris-console/shipped-nxe ]] && find "$DATA/lutris-console/shipped-nxe" -depth -type d -empty -delete 2>/dev/null || true
  [[ -d $DATA/lutris-console/shipped-themes ]] && find "$DATA/lutris-console/shipped-themes" -depth -type d -empty -delete 2>/dev/null || true
  # the shipped extensions, with the byte-code Python left beside them
  if [[ -d $DATA/lutris-console/shipped-extensions ]]; then
    find "$DATA/lutris-console/shipped-extensions" -depth -type d -name __pycache__ -exec rm -r -- {} + 2>/dev/null || true
    find "$DATA/lutris-console/shipped-extensions" -depth -type d -empty -delete 2>/dev/null || true
  fi
  [[ ! -d $DATA/lutris-console/shipped-components ]] || rmdir "$DATA/lutris-console/shipped-components" 2>/dev/null || true
  # the updater's own files
  if [[ -d $UPDATES && ! -L $UPDATES ]]; then
    find "$UPDATES" -mindepth 1 -maxdepth 1 ! -name changed -exec rm -r -- {} +
    if rmdir "$UPDATES" 2>/dev/null; then echo "removed: $UPDATES"
    else echo "removed: $UPDATES (except changed/, files of Foyer that were edited by hand)"; fi
  fi
  # the helper folder: Python's byte-code of the removed files (made by Python, not the user's), then the
  # empty folders; a file the user put there keeps its folder
  if [[ -d $DATA/lutris-console/helper ]]; then
    find "$DATA/lutris-console/helper" -depth -type d -name __pycache__ -exec rm -r -- {} + 2>/dev/null || true
    find "$DATA/lutris-console/helper" -depth -type d -empty -delete 2>/dev/null || true
  fi
  [[ -d $HOME/.local/lib/lutris-console ]] && find "$HOME/.local/lib/lutris-console" -depth -type d -empty -delete 2>/dev/null || true
  rmdir "$(dirname "$MANIFEST")" 2>/dev/null || true
  command -v update-desktop-database >/dev/null && update-desktop-database "$DATA/applications" 2>/dev/null || true
fi
# folders that hold the user's data: each is named, with what --purge would delete
describe() { # path, what
  [[ -d $1 ]] || return 0
  echo "  $1  ($(du -sh "$1" 2>/dev/null | cut -f1)): $2"
}
list_kept() {
  describe "$CONF" "settings, theme and extension settings"
  describe "$DATA_DIR" "state.db (identities, play records), extension data, user themes and extensions"
  if [[ $WITHBK == 1 ]]; then describe "$BACKUPS" "dated backups of Lutris's pga.db (deleted too: --backups)"
  else describe "$BACKUPS" "dated backups of Lutris's pga.db: KEPT by --purge --yes (add --backups to delete them)"; fi
  describe "$DATA_DIR/lutris" "the library, settings and Wine versions of Foyer's Lutris (deleted with the data folder; a Lutris of your system has its own)"
  describe "$DATA_DIR/helper-cache" "the Properties helper's own Lutris cache and log (deleted with the data folder)"
  describe "$STATE_DIR" "logs, theme validation cache, boot record"
  describe "$CACHE_DIR" "cache.db and downloaded art"
}
if [[ $PURGE == 1 && $YES == 1 ]]; then
  for d in "$CONF" "$STATE_DIR" "$CACHE_DIR"; do [[ -d $d ]] && { rm -r -- "$d"; echo "removed: $d"; }; done
  if [[ -d $DATA_DIR ]]; then
    if [[ $WITHBK == 1 || ! -d $BACKUPS ]]; then rm -r -- "$DATA_DIR"; echo "removed: $DATA_DIR"
    else
      find "$DATA_DIR" -mindepth 1 -maxdepth 1 ! -name backups -exec rm -r -- {} +
      echo "removed: $DATA_DIR (except backups/, the copies of Lutris's pga.db; --backups deletes them too)"
    fi
  fi
elif [[ $PURGE == 1 ]]; then
  echo "--purge would delete these folders (nothing deleted; add --yes to do it):"; list_kept
else
  echo "kept (your data; --purge --yes deletes it):"; list_kept
fi
exit 0

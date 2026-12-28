#!/bin/bash
# The way back of the live round (spec 11, L0): puts the L0 safety copy back, never by hand.
#
#   scripts/live-restore.sh <folder> [--yes]
#
# For categories use `lutris-console cats restore <snapshot>` first (4.8): it puts back only the links
# that are missing and reverts nothing else. This script is the last resort: it puts back WHOLE FILES
#   * pga.db: everything Lutris changed since the copy is lost (playtime, games added or removed,
#     settings saved in Lutris);
#   * state.db: every tag, status, note and preset made after the copy is lost (for the phase 4
#     migration alone, state.db.bak-v4 beside state.db is the finer way back);
#   * the game files (games/<name>.yml) that differ from the copy, file by file (never the folder); a
#     file made after the copy is listed and left alone.
# Without --yes it prints that plan and writes nothing. With --yes it moves any -wal, -shm and -journal
# file of pga.db and state.db aside as <name>.stale-<UTC> (a stale sidecar would be replayed, or a hot
# journal rolled back, into the restored file), copies the files and compares the sha256 of each with
# the copy's SHA256SUMS.
#
# It refuses, writes nothing and stops nothing while the data is in use (a lutris-console process, the
# app lock, the extension host lock, a running Lutris), when the copy changed since L0 (a sha256 differs),
# or when the copy was made from other folders than this environment's.
# Exit: 0 restored, or the plan printed; 1 refused or failed; 2 usage; 3 the data is in use.
set -u
LIVE_NAME=live-restore.sh
# shellcheck source=scripts/live-lib.sh
. "$(dirname "$(readlink -f "$0")")/live-lib.sh"

YES=0 F=
for a in "$@"; do
  case $a in
    --yes) YES=1 ;;
    -*) live_die "usage: scripts/live-restore.sh <folder> [--yes]" 2 ;;
    *) [[ -z $F ]] || live_die "usage: scripts/live-restore.sh <folder> [--yes]" 2; F=$a ;;
  esac
done
[[ -n $F ]] || live_die "usage: scripts/live-restore.sh <folder> [--yes]" 2
[[ -d $F ]] || live_die "$F: no such folder" 2
F=$(realpath -- "$F")
live_is_copy "$F" || live_die "$F is not a safety copy made by scripts/live-backup.sh (no marker with mode=copy keep=1, live-backup.info or SHA256SUMS)" 1
live_paths
[[ $(live_info "$F" lutris_dir) == "$LUTRIS_DIR" && $(live_info "$F" console_dir) == "$CONSOLE_DIR" ]] \
  || live_die "$F was made from $(live_info "$F" lutris_dir) and $(live_info "$F" console_dir), not from $LUTRIS_DIR and $CONSOLE_DIR" 1
# the copy must be the one L0 made, byte for byte
if ! bad=$(cd -- "$F" && sha256sum --quiet -c SHA256SUMS 2>&1); then
  printf '%s\n' "$bad" | sed "s/^/$LIVE_NAME: /" >&2
  live_die "the copy changed since L0 (the lines above); nothing restored" 1
fi
if ! why=$(live_busy); then
  printf '%s\n' "$why" | sed "s/^/$LIVE_NAME: /" >&2
  live_die "the data is in use: close the console and the Lutris windows, then run this again (nothing restored, nothing stopped)" 3
fi

made=$(live_info "$F" made)
has_state=$(live_info "$F" state_db)
mapfile -t ymls < <(live_yml_diff "$F/games" "$LUTRIS_DIR/games")
echo "safety copy: $F (made $made)"
echo "pga.db: the whole file goes back to the copy; everything Lutris changed since $made is lost (playtime, games added or removed, settings saved in Lutris). For categories, lutris-console cats restore is the finer way."
if [[ $has_state == yes ]]; then
  echo "state.db: the whole file goes back to the copy; every tag, status, note and preset made after $made is lost (state.db.bak-v4 is the finer way back for the migration alone)."
fi
n_put=0
for l in "${ymls[@]}"; do
  case ${l%% *} in
    changed | gone) echo "game file ${l#* }: put back (${l%% *} since the copy)"; n_put=$((n_put + 1)) ;;
    added) echo "game file ${l#* }: made after the copy, left alone" ;;
  esac
done
[[ $n_put -eq 0 ]] && echo "game files: none differ from the copy"
sidecars=()
for s in pga.db-wal pga.db-shm pga.db-journal; do [[ -e $LUTRIS_DIR/$s ]] && sidecars+=("$LUTRIS_DIR/$s"); done
for s in state.db-wal state.db-shm state.db-journal; do [[ -e $CONSOLE_DIR/$s ]] && sidecars+=("$CONSOLE_DIR/$s"); done
for s in "${sidecars[@]}"; do echo "sidecar $s: moved aside"; done
if [[ $YES -ne 1 ]]; then
  echo "dry run: nothing written (add --yes to restore)"
  exit 0
fi

stamp=$(date -u +%Y%m%dT%H%M%SZ)
for s in "${sidecars[@]}"; do
  mv -- "$s" "$s.stale-$stamp" || live_die "cannot move $s aside" 1
done
want() { # path in the copy -> its sha256 from SHA256SUMS
  awk -v p="$1" '{ sum = $1; $1 = ""; sub(/^ +\*?/, ""); if ($0 == p) print sum }' "$F/SHA256SUMS"
}
put() { # copy-relative path, destination
  local tmp=$2.lco-restore.tmp got
  cp -- "$F/$1" "$tmp" && mv -f -- "$tmp" "$2" || { rm -f -- "$tmp"; live_die "cannot put back $2" 1; }
  got=$(sha256sum -- "$2" | cut -d' ' -f1)
  [[ $got == "$(want "$1")" ]] || live_die "$2: sha256 $got after the restore, the copy's is $(want "$1")" 1
  echo "restored $2 (sha256 $got)"
}
put pga.db "$LUTRIS_DIR/pga.db"
[[ $has_state == yes ]] && put state.db "$CONSOLE_DIR/state.db"
for l in "${ymls[@]}"; do
  case ${l%% *} in changed | gone) put "games/${l#* }" "$LUTRIS_DIR/games/${l#* }" ;; esac
done
echo "done: the files above are the copy's again"

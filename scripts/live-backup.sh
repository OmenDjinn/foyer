#!/bin/bash
# L0 of the live round (spec 11, D87): the safety copy, made before anything of the round runs.
#
#   scripts/live-backup.sh <folder>      e.g. ~/Dev/sandbox/lco-live-$(date +%F)
#
# Into <folder> (absolute, new or empty, not inside your home): sqlite3 .backup copies of Lutris's pga.db
# and the console's state.db (not cp: a copy of an open database can be torn), the game files (games/),
# system.yml and the console's backups/ (as console-backups/). Never steamgrid/ (your API key). Then the
# marker .lco-fixture with the lines mode=copy and keep=1 (only in the copy: with it a test-mode console
# may write the copy, and build_fixture.py --force will not delete it), live-backup.info (where it came
# from, when) and SHA256SUMS, whose lines it prints.
#
# It refuses, writes nothing and stops nothing while the data is in use: a lutris-console process, the
# console's app lock, the extension host lock, or a running Lutris (close the Lutris windows first); and
# while a pga.db-journal or state.db-journal shows a write that stopped halfway.
# Exit: 0 copied; 1 a failed copy (what was copied stays, the message says what failed); 2 usage;
# 3 the data is in use.
set -u
LIVE_NAME=live-backup.sh
# shellcheck source=scripts/live-lib.sh
. "$(dirname "$(readlink -f "$0")")/live-lib.sh"

[[ $# -eq 1 && $1 != -* ]] || live_die "usage: scripts/live-backup.sh <folder>" 2
F=$1
[[ $F == /* ]] || live_die "the folder must be an absolute path: $F" 2
[[ $F != *[$'\n'"'"]* ]] || live_die "the folder name may not hold a quote or a line break" 2
live_paths
[[ -f $LUTRIS_DIR/pga.db ]] || live_die "no Lutris library at $LUTRIS_DIR/pga.db" 1
for inside in "$HOME" "$LUTRIS_DIR" "$CONSOLE_DIR"; do
  live_inside "$F" "$inside" && live_die "the copy may not lie inside $inside (choose a folder such as $HOME/Dev/sandbox/lco-live-<date>)" 2
done
if [[ -e $F ]]; then
  [[ -d $F ]] || live_die "$F exists and is not a folder" 2
  [[ -z $(ls -A -- "$F") ]] || live_die "$F is not empty: a safety copy is never written over" 2
fi
if ! why=$(live_busy); then
  printf '%s\n' "$why" | sed "s/^/$LIVE_NAME: /" >&2
  live_die "the data is in use: close the console and the Lutris windows, then run this again (nothing copied, nothing stopped)" 3
fi
# a write that stopped halfway leaves a rollback journal; a copy now would hold the half-written pages
for db in "$LUTRIS_DIR/pga.db" "$CONSOLE_DIR/state.db"; do
  if j=$(live_hot_journal "$db"); then
    live_die "$j exists: a write to ${db##*/} stopped halfway (or runs now). Start and close Lutris (for pga.db) or the console (for state.db) once, so SQLite rolls it back, then run this again (nothing copied)" 3
  fi
done

mkdir -p -- "$F" || live_die "cannot make $F" 1
made=$(date -u +%Y%m%dT%H%M%SZ)
backup_db() { # source dest
  sqlite3 -readonly "$(live_sqlite_uri "$1")" ".backup '$2'" || live_die "sqlite3 .backup of $1 failed" 1
  [[ $(sqlite3 -readonly "$(live_sqlite_uri "$2")" 'PRAGMA integrity_check') == ok ]] || live_die "the copy of $1 fails its integrity check" 1
}
backup_db "$LUTRIS_DIR/pga.db" "$F/pga.db"
state=no
if [[ -f $CONSOLE_DIR/state.db ]]; then
  backup_db "$CONSOLE_DIR/state.db" "$F/state.db"
  state=yes
fi
mkdir -p -- "$F/games"
if [[ -d $LUTRIS_DIR/games ]]; then
  cp -a -- "$LUTRIS_DIR/games/." "$F/games/" || live_die "copying $LUTRIS_DIR/games failed" 1
fi
if [[ -f $LUTRIS_DIR/system.yml ]]; then
  cp -a -- "$LUTRIS_DIR/system.yml" "$F/system.yml" || live_die "copying system.yml failed" 1
fi
if [[ -d $CONSOLE_DIR/backups ]]; then
  cp -a -- "$CONSOLE_DIR/backups" "$F/console-backups" || live_die "copying $CONSOLE_DIR/backups failed" 1
fi
printf 'mode=copy\nkeep=1\n' >"$F/.lco-fixture"
{
  echo "lutris_dir=$LUTRIS_DIR"
  echo "console_dir=$CONSOLE_DIR"
  echo "made=$made"
  echo "state_db=$state"
} >"$F/live-backup.info"
(cd -- "$F" && find . -type f ! -name SHA256SUMS ! -name .lco-fixture ! -name live-backup.info -printf '%P\0' \
  | sort -z | xargs -0 -r sha256sum --) >"$F/SHA256SUMS" || live_die "writing SHA256SUMS failed" 1
# the marker exists only in the copy
for real in "$LUTRIS_DIR" "$CONSOLE_DIR"; do
  [[ -e $real/.lco-fixture ]] && live_die "$real/.lco-fixture exists: a real folder must never hold the marker" 1
done
cat "$F/SHA256SUMS"
echo "safety copy: $F ($(wc -l <"$F/SHA256SUMS") files, made $made; state.db: $state)"

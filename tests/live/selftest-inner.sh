#!/bin/bash
# The body of tests/live/selftest.sh; runs ONLY inside tests/bench/isolate.sh (HOME, XDG_* and /proc are the
# sandbox's). Arguments: the ids to run. LCO_SELFTEST_ROOT is the checkout.
set -u
ROOT=${LCO_SELFTEST_ROOT:?}
FX=${LGUI_FIXTURE:?}
[[ $HOME == "$FX"/* && $XDG_DATA_HOME == "$FX"/* && -n ${DBUS_SESSION_BUS_ADDRESS:-} && $XDG_RUNTIME_DIR == /run/lgui/rt ]] \
  || { echo "selftest-inner.sh: not inside tests/bench/isolate.sh; refusing" >&2; exit 2; }
S=$ROOT/scripts
BIN=$ROOT/target/debug/lutris-console
LUTRIS_DIR=$XDG_DATA_HOME/lutris
CONSOLE_DIR=$XDG_DATA_HOME/lutris-console
PGA=$LUTRIS_DIR/pga.db
STATE=$CONSOLE_DIR/state.db
COPIES=$FX/copies
mkdir -p "$COPIES" "$FX/bin" "$XDG_RUNTIME_DIR/lutris-console"
cp /usr/bin/cat "$FX/bin/lutris-console"
cp /usr/bin/cat "$FX/bin/lutris"
mkdir -p "$FX/bin/wrap"
printf '#!/bin/bash\nread -r _\n' >"$FX/bin/wrap/lutris-console"
chmod +x "$FX/bin/wrap/lutris-console"

fail=0
ok() { echo "ok   $1"; }
bad() { echo "FAIL $1"; fail=1; }
finish() { # id
  if [[ $fail -eq 0 ]]; then echo "PASS $1"; else echo "FAIL $1"; RC=1; fi
  fail=0
}
RC=0
sha() { sha256sum "$1" | cut -d' ' -f1; }
# the "real" data of this sandbox: every database, sidecar and game file, with its sha256
fp() {
  (cd "$XDG_DATA_HOME" && find lutris lutris-console -path lutris/steamgrid -prune -o -type f \
    \( -name '*.db' -o -name '*.db-*' -o -name '*.yml' \) -print0 | sort -z | xargs -0 sha256sum)
}
wait_for() { # what command...
  local what=$1 end=$((SECONDS + 10))
  shift
  until "$@"; do
    [[ $SECONDS -lt $end ]] || { bad "timed out waiting for: $what"; return 1; }
    sleep 0.02
  done
}
comm_is() { [[ $(cat "/proc/$1/comm" 2>/dev/null) == "$2" ]]; }
q() { sqlite3 "$PGA" "$1"; }

cmdline_has() { tr '\0' ' ' <"/proc/$1/cmdline" 2>/dev/null | grep -qF -- "$2"; }
# a stand-in process that runs until standin_stop: a copy of cat named lutris-console or lutris, or a
# shell script named lutris-console (run itself, or by bash)
STANDIN_PID= STANDIN_FD=
standin() { # program
  standin_as "${1##*/}" "$1"
}
standin_as() { # the comm it will have, then the command (its last word is in its command line)
  local comm=$1 fifo
  shift
  fifo=$FX/standin-$BASHPID-$RANDOM.fifo
  mkfifo "$fifo"
  "$@" <"$fifo" >/dev/null &
  STANDIN_PID=$!
  exec {STANDIN_FD}>"$fifo"
  rm -f "$fifo"
  wait_for "the stand-in $comm runs" comm_is "$STANDIN_PID" "$comm" && wait_for "its command line" cmdline_has "$STANDIN_PID" "${!#}"
}
standin_stop() { exec {STANDIN_FD}>&-; wait "$STANDIN_PID"; }
# an flock holder (the console's app lock, the host lock), or a Lutris on the private bus
HOLD_PID= HOLD_FD=
hold() { # kind path
  local fifo ready
  fifo=$FX/hold-$RANDOM.fifo ready=$FX/hold-$RANDOM.ready
  mkfifo "$fifo"
  rm -f "$ready"
  case $1 in
    lock) python3 -I -c 'import fcntl, sys
f = open(sys.argv[1], "a"); fcntl.flock(f, fcntl.LOCK_EX); open(sys.argv[2], "w").close(); sys.stdin.read()' "$2" "$ready" <"$fifo" & ;;
    bus) /usr/bin/python3 -I -c 'import sys, gi
gi.require_version("Gio", "2.0")
from gi.repository import Gio
app = Gio.Application(application_id="net.lutris.Lutris", flags=Gio.ApplicationFlags.FLAGS_NONE)
if not app.register(None) or app.get_is_remote(): sys.exit("could not own net.lutris.Lutris")
open(sys.argv[1], "w").close(); sys.stdin.read()' "$ready" <"$fifo" & ;;
  esac
  HOLD_PID=$!
  exec {HOLD_FD}>"$fifo"
  rm -f "$fifo"
  wait_for "the $1 holder is ready" test -e "$ready"
  rm -f "$ready"
}
release() { exec {HOLD_FD}>&-; wait "$HOLD_PID"; }

# ---------------------------------------------------------------------------------------------------------
live_backup_script_roundtrip() {
  local F=$COPIES/roundtrip out r before
  rm -rf "$F"
  before=$(fp)
  out=$("$S/live-backup.sh" "$F" 2>&1); r=$?
  echo "$out" >"$F.log"
  [[ $r -eq 0 && $(tail -1 <<<"$out") == "safety copy: $F ("*"state.db: yes)" ]] && ok "live-backup.sh exits 0" || { bad "live-backup.sh exit $r (see $F.log)"; return; }
  [[ $(fp) == "$before" ]] && ok "the data folders are unchanged (no -wal or -shm made beside state.db)" || bad "the data folders changed"
  [[ $(sqlite3 "file:$PGA?immutable=1" .dump) == "$(sqlite3 "file:$F/pga.db?immutable=1" .dump)" ]] \
    && ok "pga.db: the copy holds the same rows" || bad "pga.db copy differs"
  [[ $(sqlite3 "file:$STATE?immutable=1" .dump) == "$(sqlite3 "file:$F/state.db?immutable=1" .dump)" ]] \
    && ok "state.db: the copy holds the same rows" || bad "state.db copy differs"
  diff -r "$LUTRIS_DIR/games" "$F/games" >/dev/null && cmp -s "$LUTRIS_DIR/system.yml" "$F/system.yml" \
    && diff -r "$CONSOLE_DIR/backups" "$F/console-backups" >/dev/null \
    && ok "games/, system.yml and the console's backups/ copied as they are" || bad "a copied folder differs"
  [[ ! -e $F/steamgrid ]] && ! grep -rq lco-selftest-not-a-key "$F" && ok "steamgrid/ is not copied" || bad "steamgrid reached the copy"
  [[ $(cat "$F/.lco-fixture") == $'mode=copy\nkeep=1' ]] && ok "the copy holds .lco-fixture with mode=copy and keep=1" || bad "marker: $(cat "$F/.lco-fixture")"
  [[ ! -e $LUTRIS_DIR/.lco-fixture && ! -e $CONSOLE_DIR/.lco-fixture ]] && ok "the real folders hold no marker" || bad "a real folder holds the marker"
  local nsum nfiles
  nsum=$(wc -l <"$F/SHA256SUMS")
  nfiles=$(find "$F" -type f ! -name SHA256SUMS ! -name .lco-fixture ! -name live-backup.info | wc -l)
  (cd "$F" && sha256sum --quiet -c SHA256SUMS) && [[ $nsum -eq $nfiles && $(head -n "$nsum" <<<"$out") == "$(cat "$F/SHA256SUMS")" ]] \
    && ok "it printed the sha256 of each of the $nsum files" || bad "SHA256SUMS ($nsum lines, $nfiles files) or the printed lines"
  # the copy is the L0b of L1: a test-mode console writes there under the Fixture policy and reads its state.db
  out=$(LCO_TEST_MODE=1 LCO_LUTRIS_DATA_DIR=$F "$BIN" cats restore "$F/pga.db" 2>&1); r=$?
  [[ $r -eq 0 && $(head -1 <<<"$out") == "state.db: $F/state.db ("* ]] && grep -qx 'missing links: 0' <<<"$out" \
    && (cd "$F" && sha256sum --quiet -c SHA256SUMS) \
    && ok "cats restore in test mode on the copy reads the copy's state.db" || bad "cats restore on the copy: exit $r: $out"
  # refusals, nothing written
  out=$("$S/live-backup.sh" "$F" 2>&1); r=$?
  [[ $r -eq 2 && $out == *"is not empty"* ]] && (cd "$F" && sha256sum --quiet -c SHA256SUMS) \
    && ok "a second run into the same folder is refused (exit 2)" || bad "same folder: exit $r: $out"
  out=$("$S/live-backup.sh" "$HOME/l0" 2>&1); r=$?
  [[ $r -eq 2 && $out == *"may not lie inside $HOME"* && ! -e $HOME/l0 ]] && ok "a folder inside the home is refused" || bad "home folder: exit $r: $out"
  out=$("$S/live-backup.sh" "$LUTRIS_DIR/l0" 2>&1); r=$?
  [[ $r -eq 2 && ! -e $LUTRIS_DIR/l0 ]] && ok "a folder inside Lutris's folder is refused" || bad "Lutris folder: exit $r: $out"
  out=$("$S/live-backup.sh" copies/rel 2>&1); r=$?
  [[ $r -eq 2 && $out == *"absolute"* ]] && ok "a relative folder is refused" || bad "relative: exit $r: $out"
  # a rollback journal left by a write that stopped halfway (Verification 1, p4-lutris-v1-defects-7): an
  # immutable read would copy the half-written file, so the copy is refused and nothing is touched
  local j G=$COPIES/journal
  for j in "$PGA-journal" "$STATE-journal"; do
    rm -rf "$G"
    printf 'hot journal bytes' >"$j"
    before=$(fp)
    out=$("$S/live-backup.sh" "$G" 2>&1); r=$?
    [[ $r -eq 3 && $out == *"$j exists"* && ! -e $G && $(fp) == "$before" ]] \
      && ok "a ${j##*/} beside the database: refused (exit 3), no copy, nothing changed" || bad "${j##*/}: exit $r: $out"
    [[ $(LIVE_NAME=t; . "$S/live-lib.sh"; live_sqlite_uri "${j%-journal}") != *immutable* ]] \
      && ok "with ${j##*/} the read is not immutable" || bad "live_sqlite_uri ignores ${j##*/}"
    rm -f "$j"
  done
  [[ $(LIVE_NAME=t; . "$S/live-lib.sh"; live_sqlite_uri "$PGA") == *immutable=1 ]] && ok "a closed database is read as immutable" || bad "live_sqlite_uri on a closed file"
}

# ---------------------------------------------------------------------------------------------------------
live_restore_script_roundtrip() {
  local F=$COPIES/restore out r yml_changed yml_gone
  rm -rf "$F"
  "$S/live-backup.sh" "$F" >"$F.log" 2>&1 || { bad "live-backup.sh failed (see $F.log)"; return; }
  # the round changes things
  yml_changed=$(basename "$(ls "$LUTRIS_DIR"/games/alpha-strike-*.yml)")
  yml_gone=$(basename "$(ls "$LUTRIS_DIR"/games/blue-harbor-*.yml)")
  q "UPDATE games SET playtime = 99 WHERE id = 900002"
  sqlite3 "$STATE" "INSERT INTO kv(key, value) VALUES ('lco-selftest-after-l0', '1')"
  echo "  args: --after-l0" >>"$LUTRIS_DIR/games/$yml_changed"
  rm "$LUTRIS_DIR/games/$yml_gone"
  echo "game: {}" >"$LUTRIS_DIR/games/added-after-l0-1795500000.yml"
  printf 'stale wal bytes' >"$STATE-wal"
  printf 'hot journal bytes' >"$PGA-journal"
  printf 'hot journal bytes' >"$STATE-journal"
  local changed
  changed=$(fp)
  # refusals while the data is in use: nothing written, nothing stopped
  hold lock "$CONSOLE_DIR/app.lock"
  out=$("$S/live-restore.sh" "$F" --yes 2>&1); r=$?
  [[ $r -eq 3 && $out == *"app lock is held"* && $(fp) == "$changed" ]] && kill -0 "$HOLD_PID" \
    && ok "refused while the app lock is held (exit 3, nothing written, the holder lives)" || bad "app lock: exit $r: $out"
  release
  standin "$FX/bin/lutris-console"
  out=$("$S/live-restore.sh" "$F" --yes 2>&1); r=$?
  [[ $r -eq 3 && $out == *"a lutris-console process runs (pid $STANDIN_PID"* && $(fp) == "$changed" ]] && kill -0 "$STANDIN_PID" \
    && ok "refused while a lutris-console that holds no app lock runs" || bad "console stand-in: exit $r: $out"
  standin_stop
  standin "$FX/bin/lutris"
  out=$("$S/live-restore.sh" "$F" --yes 2>&1); r=$?
  [[ $r -eq 3 && $out == *"Lutris runs (pid $STANDIN_PID"* && $(fp) == "$changed" ]] && ok "refused while Lutris runs" || bad "Lutris stand-in: exit $r: $out"
  standin_stop
  # the plan without --yes: the lines about what it loses, nothing written
  out=$("$S/live-restore.sh" "$F" 2>&1); r=$?
  echo "$out" >"$F.dry.log"
  local l_state l_ask
  l_state=$(grep -n 'every tag, status, note and preset made after' <<<"$out" | cut -d: -f1)
  l_ask=$(grep -n '^dry run: nothing written (add --yes to restore)$' <<<"$out" | cut -d: -f1)
  [[ $r -eq 0 && -n $l_state && -n $l_ask && $l_state -lt $l_ask && $(fp) == "$changed" ]] \
    && ok "without --yes it says what state.db loses, then asks for --yes, and writes nothing" || bad "dry run: exit $r (see $F.dry.log)"
  grep -qx "game file $yml_changed: put back (changed since the copy)" <<<"$out" \
    && grep -qx "game file $yml_gone: put back (gone since the copy)" <<<"$out" \
    && grep -qx "game file added-after-l0-1795500000.yml: made after the copy, left alone" <<<"$out" \
    && grep -qx "sidecar $STATE-wal: moved aside" <<<"$out" \
    && grep -qx "sidecar $PGA-journal: moved aside" <<<"$out" && grep -qx "sidecar $STATE-journal: moved aside" <<<"$out" \
    && ok "the plan names each game file and the sidecars (the -wal and both -journal files)" || bad "the plan (see $F.dry.log)"
  # --yes
  out=$("$S/live-restore.sh" "$F" --yes 2>&1); r=$?
  echo "$out" >"$F.yes.log"
  local want_pga want_state
  want_pga=$(awk '$2 == "pga.db" {print $1}' "$F/SHA256SUMS")
  want_state=$(awk '$2 == "state.db" {print $1}' "$F/SHA256SUMS")
  [[ $r -eq 0 && $(sha "$PGA") == "$want_pga" && $(sha "$STATE") == "$want_state" ]] \
    && [[ $(sha "$LUTRIS_DIR/games/$yml_changed") == "$(sha "$F/games/$yml_changed")" && $(sha "$LUTRIS_DIR/games/$yml_gone") == "$(sha "$F/games/$yml_gone")" ]] \
    && ok "--yes: pga.db, state.db and the two game files have L0's sha256" || bad "--yes: exit $r (see $F.yes.log)"
  [[ ! -e $STATE-wal && ! -e $STATE-shm && ! -e $PGA-wal && ! -e $PGA-shm ]] && ls "$STATE"-wal.stale-* >/dev/null 2>&1 \
    && ok "no sidecar is left beside the restored files (the stale one moved aside)" || bad "sidecars: $(ls "$CONSOLE_DIR")"
  [[ ! -e $PGA-journal && ! -e $STATE-journal ]] && ls "$PGA"-journal.stale-* "$STATE"-journal.stale-* >/dev/null 2>&1 \
    && [[ $(sqlite3 "$PGA" 'PRAGMA integrity_check') == ok && $(sha "$PGA") == "$want_pga" ]] \
    && ok "the hot -journal files were moved aside: the restored pga.db opens clean and keeps L0's sha256" || bad "journals: $(ls "$LUTRIS_DIR" "$CONSOLE_DIR")"
  [[ -f $LUTRIS_DIR/games/added-after-l0-1795500000.yml ]] && ok "a game file made after the copy is left alone" || bad "the added file is gone"
  [[ $(sqlite3 "$STATE" "SELECT COUNT(*) FROM kv WHERE key = 'lco-selftest-after-l0'") == 0 ]] && ok "the state.db row made after L0 is gone" || bad "state.db not restored"
  # a copy with a changed byte: refused before anything is written
  q "UPDATE games SET playtime = 7 WHERE id = 900002"
  changed=$(fp)
  printf 'X' | dd of="$F/games/$yml_changed" bs=1 seek=0 conv=notrunc status=none
  out=$("$S/live-restore.sh" "$F" --yes 2>&1); r=$?
  [[ $r -eq 1 && $out == *"the copy changed since L0"* && $(fp) == "$changed" ]] \
    && ok "a copy with a changed byte exits 1 and restores nothing" || bad "changed copy: exit $r: $out"
  rm -f "$STATE"-wal.stale-* "$PGA"-journal.stale-* "$STATE"-journal.stale-*
  rm -f "$LUTRIS_DIR/games/added-after-l0-1795500000.yml"
}

# ---------------------------------------------------------------------------------------------------------
live_backup_refuses_while_running() {
  local F=$COPIES/refuse out r before kind
  before=$(fp)
  try() { # what expected-text holder-pid
    rm -rf "$F"
    out=$("$S/live-backup.sh" "$F" 2>&1); r=$?
    [[ $r -eq 3 && $out == *"$2"* && ! -e $F && $(fp) == "$before" ]] && kill -0 "$3" \
      && ok "$1: refused (exit 3), no copy, nothing changed, nothing stopped" || bad "$1: exit $r: $out"
  }
  hold lock "$CONSOLE_DIR/app.lock"
  try "the app lock held" "the console's app lock is held ($CONSOLE_DIR/app.lock)" "$HOLD_PID"
  release
  out=$("$S/live-backup.sh" "$F" 2>&1); r=$?
  [[ $r -eq 0 && -f $F/pga.db && -f $F/.lco-fixture ]] && ok "after the lock is released the same call makes the copy" || bad "after release: exit $r: $out"
  hold lock "$XDG_RUNTIME_DIR/lutris-console/host.lock"
  try "the extension host lock held" "the extension host lock is held" "$HOLD_PID"
  release
  standin "$FX/bin/lutris-console"
  try "a lutris-console with no lock" "a lutris-console process runs (pid $STANDIN_PID" "$STANDIN_PID"
  standin_stop
  standin_as lutris-console "$FX/bin/wrap/lutris-console"
  try "a lutris-console shell wrapper" "a lutris-console process runs (pid $STANDIN_PID" "$STANDIN_PID"
  standin_stop
  standin_as bash /bin/bash "$FX/bin/wrap/lutris-console"
  try "a lutris-console script run by bash" "a lutris-console process runs (pid $STANDIN_PID" "$STANDIN_PID"
  standin_stop
  standin "$FX/bin/lutris"
  try "a Lutris process" "Lutris runs (pid $STANDIN_PID" "$STANDIN_PID"
  standin_stop
  hold bus
  try "Lutris on the session bus" "Lutris runs (the session bus name net.lutris.Lutris has an owner)" "$HOLD_PID"
  release
  rm -rf "$F"
  out=$("$S/live-backup.sh" "$F" 2>&1); r=$?
  [[ $r -eq 0 ]] && ok "with everything stopped the copy is made" || bad "final copy: exit $r: $out"
}

# ---------------------------------------------------------------------------------------------------------
live_run_sets_game_id() {
  local F=$COPIES/run out r
  rm -rf "$F"
  "$S/live-backup.sh" "$F" >"$F.log" 2>&1 || { bad "live-backup.sh failed (see $F.log)"; return; }
  cat >"$FX/bin/fake-console" <<'EOF'
#!/bin/sh
[ "$1" = --version ] && { echo "lutris-console 0.4.0"; exit 0; }
echo "LCO_LIVE_GAME_ID=${LCO_LIVE_GAME_ID-unset}"
echo "args: $*"
EOF
  sed 's/0.4.0"/0.4.0+e2e"/' "$FX/bin/fake-console" >"$FX/bin/fake-e2e"
  chmod +x "$FX/bin/fake-console" "$FX/bin/fake-e2e"
  run() { out=$(env "$@" 2>&1); r=$?; }
  run "$S/live-run.sh" "$F" --binary "$FX/bin/fake-console" --game-id 900002 -- --foo "b c"
  [[ $r -eq 0 ]] && grep -qx 'LCO_LIVE_GAME_ID=900002' <<<"$out" && grep -qx 'args: --foo b c' <<<"$out" \
    && ok "--game-id 900002: the console gets LCO_LIVE_GAME_ID=900002 and its own arguments" || bad "--game-id: exit $r: $out"
  run LCO_LIVE_GAME_ID=4 "$S/live-run.sh" "$F" --binary "$FX/bin/fake-console"
  [[ $r -eq 0 ]] && grep -qx 'LCO_LIVE_GAME_ID=none' <<<"$out" && ok "no --game-id: LCO_LIVE_GAME_ID=none (a value already set is replaced)" || bad "none: exit $r: $out"
  local bad_id
  for bad_id in abc 0 -5 +5 12x 007 ""; do
    run "$S/live-run.sh" "$F" --binary "$FX/bin/fake-console" --game-id "$bad_id"
    [[ $r -eq 2 && $out != *LCO_LIVE_GAME_ID=* ]] && ok "--game-id '$bad_id' is refused (exit 2), nothing started" || bad "--game-id '$bad_id': exit $r: $out"
  done
  standin "$FX/bin/lutris-console"
  run "$S/live-run.sh" "$F" --binary "$FX/bin/fake-console" --game-id 900002
  [[ $r -eq 3 && $out == *"another console runs"* && $out != *LCO_LIVE_GAME_ID=* ]] && kill -0 "$STANDIN_PID" \
    && ok "a second console is refused (exit 3), nothing started, nothing stopped" || bad "second console: exit $r: $out"
  standin_stop
  hold lock "$CONSOLE_DIR/app.lock"
  run "$S/live-run.sh" "$F" --binary "$FX/bin/fake-console"
  [[ $r -eq 3 && $out != *LCO_LIVE_GAME_ID=* ]] && ok "refused while the app lock is held" || bad "app lock: exit $r: $out"
  release
  standin "$FX/bin/lutris"
  run "$S/live-run.sh" "$F" --binary "$FX/bin/fake-console" --game-id 900002
  [[ $r -eq 0 ]] && grep -qx 'LCO_LIVE_GAME_ID=900002' <<<"$out" && ok "a running Lutris does not stop it (L1, L2 and L4 need Lutris)" || bad "with Lutris: exit $r: $out"
  standin_stop
  run "$S/live-run.sh" "$F" --binary "$FX/bin/fake-e2e"
  [[ $r -eq 1 && $out == *"is a test build"* && $out != *LCO_LIVE_GAME_ID=* ]] && ok "a +e2e build is refused" || bad "e2e: exit $r: $out"
  run "$S/live-run.sh" "$COPIES" --binary "$FX/bin/fake-console"
  [[ $r -eq 1 && $out == *"run scripts/live-backup.sh"* ]] && ok "a folder that is not a safety copy is refused (L0 first)" || bad "no copy: exit $r: $out"
}

# ---------------------------------------------------------------------------------------------------------
live_throwaway_script_writes_out() {
  local T=$FX/throwaway
  rm -rf "$T"
  mkdir -p "$T" "$FX/elsewhere"
  cp "$ROOT/tests/live/throwaway.sh" "$T/throwaway.sh"
  (cd "$FX/elsewhere" && LCO_PROP_TEST=hello "$T/throwaway.sh" --lco-arg "two words"); local r=$?
  [[ $r -eq 0 && $(cat "$T/throwaway.out") == $'args: 2\narg: --lco-arg\narg: two words\nLCO_PROP_TEST=hello' && ! -e $FX/elsewhere/throwaway.out ]] \
    && ok "throwaway.out beside the script holds --lco-arg, the second argument and hello" || bad "with args: exit $r: $(cat "$T/throwaway.out" 2>&1)"
  (cd "$FX/elsewhere" && env -u LCO_PROP_TEST "$T/throwaway.sh"); r=$?
  [[ $r -eq 0 && $(cat "$T/throwaway.out") == $'args: 0\nLCO_PROP_TEST unset' ]] \
    && ok "a run with no arguments and no variable says so" || bad "no args: exit $r: $(cat "$T/throwaway.out" 2>&1)"
  [[ $(find "$T" -name '*.tmp' | wc -l) -eq 0 ]] && ok "no temporary file is left" || bad "a .tmp file is left"
}

# ---------------------------------------------------------------------------------------------------------
live_check_undo_list() {
  local F=$COPIES/check out r before
  rm -rf "$F"
  "$S/live-backup.sh" "$F" >"$F.log" 2>&1 || { bad "live-backup.sh failed (see $F.log)"; return; }
  out=$("$S/live-check.sh" "$F" 2>&1); r=$?
  [[ $r -eq 0 && $(tail -1 <<<"$out") == "errors: 0" ]] && grep -qx '  none differ' <<<"$out" \
    && ok "right after the copy: nothing differs, exit 0" || bad "fresh copy: exit $r: $out"
  # what the round may change
  q "INSERT INTO games (name, slug, runner, configpath, installed, playtime) VALUES ('LCO Throwaway', 'lco-throwaway', 'linux', 'lco-throwaway-1795500100', 1, 0)"
  local tid
  tid=$(q "SELECT id FROM games WHERE name = 'LCO Throwaway'")
  echo "game: {exe: /x/throwaway.sh}" >"$LUTRIS_DIR/games/lco-throwaway-1795500000.yml"
  echo "game: {exe: /x/throwaway.sh}" >"$LUTRIS_DIR/games/lco-throwaway-1795500100.yml"
  q "INSERT INTO categories (name) VALUES ('LCO Round')"
  q "INSERT INTO games_categories (game_id, category_id) SELECT g, (SELECT id FROM categories WHERE name = 'LCO Round') FROM (SELECT 900002 AS g UNION SELECT 900003 UNION SELECT 900004)"
  q "INSERT INTO games_categories (game_id, category_id) VALUES (900006, (SELECT id FROM categories WHERE name = '.hidden'))"
  q "UPDATE games SET playtime = 1.5, lastplayed = 1795500000 WHERE id = 900003"
  sqlite3 "$STATE" "INSERT INTO kv(key, value) VALUES ('lco-selftest-check', '1')"
  before=$(fp)
  out=$("$S/live-check.sh" "$F" 2>&1); r=$?
  echo "$out" >"$F.round.log"
  local l
  for l in "  ok    added lco-throwaway-1795500000.yml (the throwaway's)" "  ok    added lco-throwaway-1795500100.yml (the throwaway's)" \
    "  ok    added $tid 'LCO Throwaway' (the throwaway)" "  ok    played 900003 'Blue Harbor': lastplayed, playtime" \
    "  ok    added 'LCO Round' (made by the round)" "  kv: 1" "  ok    'LCO Round': +3 (900002 900003 900004)" \
    "  ok    '.hidden': +1 (900006)" "  * delete 'LCO Throwaway' (ids $tid) in Lutris itself, not in the console" \
    "  * delete the category 'LCO Round'" "  * unhide game 900006 (Main menu > Hidden games)" "errors: 0"; do
    grep -qxF -- "$l" <<<"$out" || { bad "the round's changes: no line '$l' (exit $r, see $F.round.log)"; return; }
  done
  [[ $r -eq 0 ]] && ok "the round's own changes: (a) to (e) all ok, the undo list, exit 0" || bad "the round's changes: exit $r"
  [[ $(fp) == "$before" ]] && ok "live-check.sh wrote nothing (no -wal or -shm either)" || bad "live-check.sh changed the data"
  # stray changes, each an error
  q "INSERT INTO games_categories (game_id, category_id) VALUES (900004, (SELECT id FROM categories WHERE name = 'favorite'))"
  q "INSERT INTO games_categories (game_id, category_id) VALUES (900007, (SELECT id FROM categories WHERE name = '.hidden'))"
  q "UPDATE games SET runner = 'wine' WHERE id = 900008"
  local dq
  dq=$(basename "$(ls "$LUTRIS_DIR"/games/delta-quarry-*.yml)")
  echo "  args: -stray" >>"$LUTRIS_DIR/games/$dq"
  local bench_links
  bench_links=$(q "SELECT group_concat(game_id, ' ') FROM (SELECT gc.game_id FROM games_categories gc JOIN categories c ON c.id = gc.category_id WHERE c.name = 'Bench' ORDER BY gc.game_id)")
  q "DELETE FROM games_categories WHERE category_id = (SELECT id FROM categories WHERE name = 'Bench'); DELETE FROM categories WHERE name = 'Bench'"
  out=$("$S/live-check.sh" "$F" 2>&1); r=$?
  echo "$out" >"$F.stray.log"
  for l in "  ERROR 'favorite': +1 (900004)" "  ERROR '.hidden': +2 (900006 900007)" "  ERROR changed 900008 'Harbor Lights': runner" \
    "  ERROR changed $dq" "  ERROR removed 'Bench'" "  ERROR 'Bench': -$(wc -w <<<"$bench_links") ($bench_links)" "errors: 6"; do
    grep -qxF -- "$l" <<<"$out" || { bad "stray changes: no line '$l' (exit $r, see $F.stray.log)"; return; }
  done
  [[ $r -eq 1 ]] && ok "stray changes (a link in favorite, a second hidden game, a runner, a game file, a removed category) are errors, exit 1" || bad "stray: exit $r"
  # unhiding a game that was hidden before the round removes a .hidden link: an error, even next to the one hide
  q "DELETE FROM games_categories WHERE game_id IN (900005, 900007) AND category_id = (SELECT id FROM categories WHERE name = '.hidden')"
  out=$("$S/live-check.sh" "$F" 2>&1); r=$?
  grep -qxF "  ERROR '.hidden': +1 (900006), -1 (900005)" <<<"$out" && [[ $r -eq 1 ]] \
    && ok "a removed .hidden link (an unhide of a game hidden before the round) is an error" || bad "unhide: exit $r: $out"
  out=$("$S/live-check.sh" "$F" --expect-category "LCO Round Renamed" 2>&1); r=$?
  grep -qxF "  ERROR added 'LCO Round'" <<<"$out" && [[ $r -eq 1 ]] && ok "a category the round did not name is an error" || bad "--expect-category: exit $r"
  out=$("$S/live-check.sh" "$COPIES" 2>&1); r=$?
  [[ $r -eq 1 && $out == *"is not a safety copy"* ]] && ok "a folder that is not a safety copy is refused" || bad "not a copy: exit $r: $out"
}

# ---------------------------------------------------------------------------------------------------------
# scripts/live-frames.sh (phase perf spec 5, S-26), in the hidden session tests/live/selftest.sh starts: the release
# build without e2e runs run A of the frame bench on a copy of the 300-game fixture LCO_LF_SRC, one row per case
live_frames_script_reports() {
  local SRC=${LCO_LF_SRC:?} R=$ROOT/target/release/lutris-console out r c row
  [[ -n ${WAYLAND_DISPLAY:-} ]] || { bad "no display: live_frames_script_reports runs inside tests/bench/run-hidden.sh"; return; }
  mkdir -p "$CONSOLE_DIR" "$LUTRIS_DIR"
  printf '#!/bin/sh\n[ "$1" = --version ] && { echo "lutris-console 0.4.0+e2e"; exit 0; }\necho started >>"%s/lf-e2e-started"\n' "$FX" \
    >"$FX/bin/lf-e2e"
  chmod +x "$FX/bin/lf-e2e"
  out=$("$S/live-frames.sh" --binary "$R" --fixture "$SRC" --scratch "$FX/lf" 2>&1); r=$?
  echo "$out" >"$FX/lf.log"
  if [[ $r -eq 0 ]] && grep -q '^case  *cpu/frame  *fps  *missed  *longest gap  *240 Hz cost$' <<<"$out"; then
    ok "the release build ran run A on a copy of the fixture: exit 0 and the table header"
  else bad "the run: exit $r (see $FX/lf.log)"; fi
  for c in home_rest library_rest focus_moves scroll tab_switch; do
    row=$(grep "^$c " <<<"$out")
    [[ $row =~ ^$c\ +[0-9]+\.[0-9]{2}\ ms\ +[0-9]+\.[0-9]\ +[0-9]+\ +[0-9]+\ ms\ +at240=[0-9.]+\ cores\ fits240=(yes|no)$ ]] \
      && ok "a row for $c: CPU per frame, fps, missed frames, longest gap, 240 Hz cost" || bad "no full row for $c: '$row'"
  done
  [[ ! -e $FX/lf/fx ]] && ok "the fixture copy is gone after the run" || bad "the fixture copy is left in $FX/lf/fx"
  grep -q '^PASS expect frames-counted on$' "$FX/lf/run.script.result" 2>/dev/null && ok "frames were counted" || bad "frames were not counted"
  # refusals: nothing is started (the result of the run above stays as it was)
  c=$(sha "$FX/lf/run.script.result")
  standin "$FX/bin/lutris-console"
  out=$("$S/live-frames.sh" --binary "$R" --fixture "$SRC" --scratch "$FX/lf" 2>&1); r=$?
  [[ $r -eq 3 && $out == *"another console runs"* && $(sha "$FX/lf/run.script.result") == "$c" ]] && kill -0 "$STANDIN_PID" \
    && ok "refused while another console runs (exit 3), nothing started, nothing stopped" || bad "another console: exit $r: $out"
  standin_stop
  hold lock "$CONSOLE_DIR/app.lock"
  out=$("$S/live-frames.sh" --binary "$R" --fixture "$SRC" --scratch "$FX/lf" 2>&1); r=$?
  [[ $r -eq 3 && $(sha "$FX/lf/run.script.result") == "$c" ]] && ok "refused while the console's app lock is held (exit 3)" || bad "app lock: exit $r: $out"
  release
  standin "$FX/bin/lutris"
  out=$("$S/live-frames.sh" --binary "$FX/bin/lf-e2e" --fixture "$SRC" --scratch "$FX/lf" 2>&1); r=$?
  [[ $r -eq 1 && $out == *"is a test build"* && ! -e $FX/lf-e2e-started ]] \
    && ok "a running Lutris does not stop it; a +e2e build is refused (exit 1), not started" || bad "e2e: exit $r: $out"
  standin_stop
  out=$("$S/live-frames.sh" --binary "$R" --fixture "$FX/lf" --scratch "$FX/lf2" 2>&1); r=$?
  [[ $r -eq 2 && $out == *"is no fixture"* ]] && ok "a folder that is no fixture is refused (exit 2)" || bad "no fixture: exit $r: $out"
}

for id in "$@"; do
  "$id"
  finish "$id"
done
[[ $(find "$LUTRIS_DIR" "$CONSOLE_DIR" -name .lco-fixture | wc -l) -eq 0 ]] || { echo "FAIL a real folder holds .lco-fixture"; RC=1; }
exit $RC

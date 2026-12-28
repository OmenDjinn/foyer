#!/bin/bash
# it_cats_restore_cli (spec 10.1, 4.8): the real `lutris-console cats restore` on a scratch fixture, inside
# tests/bench/isolate.sh (fixture HOME, no session, no network; test mode through the sandbox marker).
#
#   tests/integration-core/cats-restore.sh      last line: PASS it_cats_restore_cli (exit 0) or FAIL ... (exit 1)
#
# Steps: the console's identity scan (`--identity-probe`) makes the state.db beside the fixture's pga.db; the
# console's own category writer (crates/lco-core/examples/cats_op.rs) puts 3 games in a category and deletes
# it (its snapshot is the one restored); then the command without --yes lists the 3 links and leaves pga.db
# byte-identical; with --yes it exits 0, takes a new snapshot and sqlite3 shows the 3 links; a second run says
# 0 missing; a wrong snapshot path exits 1 with a message and no panic; in test mode with no marker it refuses.
set -u
HERE=$(cd "$(dirname "$0")" && pwd)
ROOT=$(cd "$HERE/../.." && pwd)
cd "$ROOT" || exit 2
FX=$ROOT/target/it/cats-restore
REAL_LUTRIS_CONFIG=$(getent passwd "$(id -u)" | cut -d: -f6)/.config/lutris
[[ -e $REAL_LUTRIS_CONFIG ]] && { echo "cats-restore.sh: $REAL_LUTRIS_CONFIG exists before the run" >&2; exit 97; }
CAT="Restore Me"
fail=0
ok() { echo "ok   $1"; }
bad() { echo "FAIL $1"; fail=1; }

mkdir -p "$ROOT/target/it"
env -u WAYLAND_DISPLAY -u DISPLAY -u DBUS_SESSION_BUS_ADDRESS python3 -I tests/fixture/build_fixture.py "$FX" --mode synthetic --sleep 15 --force \
  >"$FX.build.log" 2>&1 || { echo "fixture failed, see $FX.build.log" >&2; exit 2; }
nice -n 15 cargo build -q -p lco-ui --bin lutris-console -j"${JOBS:-3}" || exit 2
nice -n 15 cargo build -q -p lco-core --example cats_op -j"${JOBS:-3}" || exit 2
BIN=$ROOT/target/debug/lutris-console
OP=$ROOT/target/debug/examples/cats_op
DATA=$FX/data/lutris
PGA=$DATA/pga.db
# in the sandbox: fixture HOME, LCO_LUTRIS_DATA_DIR at the fixture's Lutris folder (4.9)
box() { tests/bench/isolate.sh --env LCO_LUTRIS_DATA_DIR="$DATA" --env LCO_TEST_MODE=1 "$FX" clean -- "$@"; }
sha() { sha256sum "$1" | cut -d' ' -f1; }
links() { sqlite3 -readonly "$PGA" "SELECT gc.game_id FROM games_categories gc JOIN categories c ON c.id = gc.category_id WHERE c.name = '$CAT' ORDER BY gc.game_id" | tr '\n' ' '; }

# the identities: the console's own scan, into the state.db beside pga.db (what live-backup.sh's copy holds)
box "$BIN" --identity-probe "$PGA" --state-db "$DATA/state.db" >"$FX.probe.log" 2>&1 \
  && [[ $(grep -c '^game ' "$FX.probe.log") -ge 3 ]] && ok "the identity scan made $DATA/state.db" || bad "identity probe (see $FX.probe.log)"
# three games in a category, then the console's own delete
box "$OP" add "$CAT" 900001 900002 900003 >"$FX.op.log" 2>&1 || bad "cats_op add (see $FX.op.log)"
[[ $(links) == "900001 900002 900003 " ]] && ok "3 games in \"$CAT\"" || bad "3 games in \"$CAT\": got '$(links)'"
OUT=$(box "$OP" delete "$CAT" 2>>"$FX.op.log")
SNAP=$(sed -n 's/^snapshot //p' <<<"$OUT")
[[ -f $SNAP && -z $(links) ]] && ok "deleted through the console's writer; its snapshot is $SNAP" || bad "delete: '$OUT'"

# the dry run: the 3 links, pga.db byte-identical
before=$(sha "$PGA")
OUT=$(box "$BIN" cats restore "$SNAP" --category "$CAT" 2>"$FX.err"); RC=$?
echo "$OUT" >"$FX.dry.log"
[[ $RC -eq 0 && $(head -1 <<<"$OUT") == "state.db: $DATA/state.db ("*")" ]] && ok "dry run reads the state.db beside pga.db" || bad "dry run first line / exit $RC: $(head -1 <<<"$OUT")"
grep -q "^missing links: 3$" <<<"$OUT" && [[ $(grep -c '^  + game ' <<<"$OUT") -eq 3 ]] && ok "dry run lists 3 links" || bad "dry run plan: $OUT"
grep -q 'missing: created by name' <<<"$OUT" && ok "the gone category is created by name" || bad "the plan does not say the category is created"
[[ $(sha "$PGA") == "$before" ]] && ok "dry run: the sha256 of pga.db is unchanged" || bad "dry run changed pga.db"

# --yes: exit 0, a new snapshot, the 3 links
nsnaps() { find "$DATA/backups" -name 'pga-snap.*' ! -name '*.tmp' | wc -l; }
n0=$(nsnaps)
OUT=$(box "$BIN" cats restore "$SNAP" --category "$CAT" --yes 2>>"$FX.err"); RC=$?
echo "$OUT" >"$FX.yes.log"
NEW=$(sed -n 's/^snapshot before the restore: //p' <<<"$OUT")
[[ $RC -eq 0 ]] && ok "--yes exits 0" || bad "--yes exit $RC: $(cat "$FX.err")"
[[ -f $NEW && $(nsnaps) -eq $((n0 + 1)) ]] && ok "a new snapshot exists: $NEW" || bad "no new snapshot ($n0 -> $(nsnaps))"
[[ $(links) == "900001 900002 900003 " ]] && ok "sqlite3 shows the 3 links" || bad "links after --yes: '$(links)'"
grep -qx 'restored 3 links in 1 categories (1 created)' <<<"$OUT" && ok "it says the category was created by name" || bad "--yes summary: $OUT"
# a second run: 0 missing, nothing written
before=$(sha "$PGA")
OUT=$(box "$BIN" cats restore "$SNAP" --category "$CAT" --yes 2>>"$FX.err"); RC=$?
[[ $RC -eq 0 ]] && grep -q '^missing links: 0$' <<<"$OUT" && [[ $(sha "$PGA") == "$before" ]] \
  && ok "a second run says 0 missing and writes nothing" || bad "second run: exit $RC, $OUT"
# a wrong snapshot path: exit 1, a message, no panic
OUT=$(box "$BIN" cats restore "$FX/no-such-snapshot" --yes 2>&1); RC=$?
[[ $RC -eq 1 ]] && grep -q 'no-such-snapshot: no such file' <<<"$OUT" && ! grep -q panicked <<<"$OUT" \
  && ok "a wrong snapshot path exits 1 with a message" || bad "wrong snapshot: exit $RC, $OUT"
# test mode with no marker: refused, nothing written
before=$(sha "$PGA")
mv "$FX/.lco-fixture" "$FX/.lco-fixture.away"
OUT=$(box "$BIN" cats restore "$SNAP" --category "$CAT" --yes 2>&1); RC=$?
mv "$FX/.lco-fixture.away" "$FX/.lco-fixture"
[[ $RC -ne 0 ]] && grep -q 'not written: no .lco-fixture marker' <<<"$OUT" && [[ $(sha "$PGA") == "$before" ]] \
  && ok "with LCO_TEST_MODE and no marker it refuses" || bad "no marker: exit $RC, $OUT"

[[ -e $REAL_LUTRIS_CONFIG ]] && bad "$REAL_LUTRIS_CONFIG appeared"
if [[ $fail -eq 0 ]]; then echo "PASS it_cats_restore_cli"; else echo "FAIL it_cats_restore_cli"; fi
exit $fail

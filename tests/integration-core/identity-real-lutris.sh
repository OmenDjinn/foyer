#!/bin/bash
# it_identity_real_lutris (spec 11, "L6 is gone"; 10.8): real Lutris code makes the pga.db rows, the Rust
# identity scan reads them. Lutris's own Python runs inside tests/bench/isolate.sh on a scratch fixture
# (tests/integration-core/identity_real_lutris.py checks HOME and every XDG_* folder before it imports
# lutris); after each step `lutris-console --identity-probe <pga.db> --state-db <scratch>` applies the scan
# to the same scratch state.db, so the keys carry over, and writes nothing to the Lutris data.
#
#   tests/integration-core/identity-real-lutris.sh [basic|rename|all]     (default all)
#
#   basic   uninstall, runner change, delete, id reuse; last line PASS it_identity_real_lutris
#   rename  a rename keeps the key through the config suffix, also when a new game takes the old slug
#           before the next scan; last line PASS it_identity_real_lutris_rename (the data agent's part,
#           R3-2, D53, data DA-39)
#   all     both, in that order
#
# Exit 0 when every step of the parts asked for passed. Results: target/it/identity-real/*.log
set -u
HERE=$(cd "$(dirname "$0")" && pwd)
ROOT=$(cd "$HERE/../.." && pwd)
cd "$ROOT" || exit 2
PART=${1:-all}
case $PART in basic | rename | all) ;; *) echo "usage: $0 [basic|rename|all]" >&2; exit 2 ;; esac
REAL_LUTRIS_CONFIG=$(getent passwd "$(id -u)" | cut -d: -f6)/.config/lutris
[[ -e $REAL_LUTRIS_CONFIG ]] && { echo "identity-real-lutris.sh: $REAL_LUTRIS_CONFIG exists before the run" >&2; exit 97; }

FX=$ROOT/target/it/identity-real
PGA=$FX/data/lutris/pga.db
STATE=$FX/scratch/identity-state.db
BIN=$ROOT/target/debug/lutris-console
mkdir -p "$ROOT/target/it"
env -u WAYLAND_DISPLAY -u DISPLAY -u DBUS_SESSION_BUS_ADDRESS python3 -I tests/fixture/build_fixture.py "$FX" --mode synthetic --sleep 15 --force \
  >"$FX.build.log" 2>&1 || { echo "fixture failed, see $FX.build.log" >&2; exit 2; }
nice -n 15 cargo build -q -p lco-ui --bin lutris-console -j"${JOBS:-3}" || exit 2
mkdir -p "$FX/scratch"

box() { env -u WAYLAND_DISPLAY -u DISPLAY -u DBUS_SESSION_BUS_ADDRESS -u PULSE_SERVER -u PIPEWIRE_REMOTE \
  tests/bench/isolate.sh --env LCO_TEST_MODE=1 "$FX" clean -- "$@"; }
# Lutris's own code on the fixture; prints its JSON line
lut() { box /usr/bin/python3 -I "$HERE/identity_real_lutris.py" "$FX" "$@" 2>>"$FX/lutris.err"; }
sql() { sqlite3 -readonly "$PGA" "$1"; }
sha() { sha256sum "$1" | cut -d' ' -f1; }

fail=0
ok() { echo "ok   $1"; }
bad() { echo "FAIL $1"; fail=1; }

N=0
LOG=
# probe NAME: the console's scan on the fixture's pga.db; the log is $LOG; pga.db must stay byte-identical
probe() {
  N=$((N + 1))
  LOG=$FX/probe-$N-$1.log
  local before rc
  before=$(sha "$PGA")
  box "$BIN" --identity-probe "$PGA" --state-db "$STATE" >"$LOG" 2>"$LOG.err"
  rc=$?
  [[ $rc -eq 0 ]] || { bad "$1: --identity-probe exit $rc ($(cat "$LOG.err"))"; return 1; }
  [[ $(sha "$PGA") == "$before" ]] || { bad "$1: the probe changed pga.db"; return 1; }
}
# line ID: the probe's line of game ID; key ID: its key
line() { awk -v id="$1" '$1 == "game" && $2 == id' "$LOG"; }
key() { line "$1" | awk '{print $3}'; }
# others_kept STEP ID...: every game of the first scan except these has its first key, "kept"
declare -A K
others_kept() {
  local step=$1 id k bad_ids=()
  shift
  for id in "${!K[@]}"; do
    [[ " $* " == *" $id "* ]] && continue
    k=$(key "$id")
    [[ $k == "${K[$id]}" && $(line "$id" | awk '{print $4}') == kept ]] || bad_ids+=("$id")
  done
  [[ ${#bad_ids[@]} -eq 0 ]] && ok "$step: the other games keep their keys" || bad "$step: keys changed for ${bad_ids[*]} (see $LOG)"
}

part_basic() {
  rm -f "$STATE"
  # the driver's guard (safety-11c), inside the sandbox so a broken guard could only reach the sandbox's
  # own /tmp and the fixture: a HOME, an XDG_*_HOME outside the fixture and an XDG_*_DIRS variable each
  # exit 3 before Lutris runs, and game 900003 stays installed
  local out rc
  guard() { # what expected-text env-assignment
    out=$(box env "$3" /usr/bin/python3 -I "$HERE/identity_real_lutris.py" "$FX" uninstall 900003 2>&1); rc=$?
    [[ $rc -eq 3 && $out == *"$2"* && $(sql "SELECT installed FROM games WHERE id = 900003") == 1 ]] \
      && ok "the driver refuses $1 (exit 3, nothing written)" || bad "guard, $1: exit $rc, $out"
  }
  guard "a HOME outside the fixture" "HOME=/tmp/lco-elsewhere is not inside the fixture" HOME=/tmp/lco-elsewhere
  guard "an XDG_*_HOME outside the fixture" "XDG_CACHE_HOME=/tmp/lco-elsewhere-cache is not inside the fixture" XDG_CACHE_HOME=/tmp/lco-elsewhere-cache
  guard "an XDG_*_DIRS variable it cannot check" "XDG_DATA_DIRS is set" XDG_DATA_DIRS=/usr/share
  # 0. the first scan: every game a new key
  probe first-scan || return
  local id n=0
  for id in $(sql "SELECT id FROM games ORDER BY id"); do
    K[$id]=$(key "$id")
    [[ -n ${K[$id]} && $(line "$id" | awk '{print $4}') == minted ]] && n=$((n + 1))
  done
  [[ $n -eq 9 && ${#K[@]} -eq 9 ]] && ok "first scan: 9 games, each minted a key" || bad "first scan: $n of ${#K[@]} minted (see $LOG)"

  # 1. Game.uninstall: the row stays (installed=0, runner=""), the game keeps its key
  out=$(lut uninstall 900001)
  [[ $(sql "SELECT installed || '|' || runner || '|' || (configpath != '') FROM games WHERE id = 900001") == "0||1" ]] \
    && ok "Lutris's uninstall kept the row: installed=0, runner blank, configpath kept" || bad "uninstall: $out"
  probe uninstall || return
  [[ $(line 900001) == "game 900001 ${K[900001]} kept cats_stale=0 installed=0 \"Bench Sleeper\"" ]] \
    && ok "an uninstall leaves the game listed with its key" || bad "uninstall: '$(line 900001)', first key ${K[900001]}"
  others_kept uninstall 900001

  # 2. the Configure window's save after a runner change: a new runner and a new config name
  local old_cfg
  old_cfg=$(sql "SELECT configpath FROM games WHERE id = 900002")
  out=$(lut runner 900002 wine)
  local now_cfg
  now_cfg=$(sql "SELECT runner || '|' || configpath FROM games WHERE id = 900002")
  [[ ${now_cfg%%|*} == wine && ${now_cfg#*|} == alpha-strike-* && ${now_cfg#*|} != "$old_cfg" && -f $FX/data/lutris/games/${now_cfg#*|}.yml ]] \
    && ok "Lutris saved the runner change: wine, config $old_cfg -> ${now_cfg#*|}" || bad "runner change: $now_cfg ($out)"
  probe runner-change || return
  [[ $(line 900002) == "game 900002 ${K[900002]} kept cats_stale=0 installed=1 \"Alpha Strike\"" ]] \
    && ok "a runner change keeps the key" || bad "runner change: '$(line 900002)', first key ${K[900002]}"
  others_kept runner-change 900002

  # 3. Game.delete of a game that is not the newest: no id comes back; after two scans its key is missing
  out=$(lut delete 900005)
  [[ -z $(sql "SELECT id FROM games WHERE id = 900005") ]] && ok "Lutris deleted game 900005" || bad "delete: $out"
  probe delete || return
  [[ -z $(line 900005) ]] && ! grep -q "^missing ${K[900005]} " "$LOG" \
    && ok "one scan after the delete: not listed, its key not missing yet" || bad "delete, first scan: see $LOG"
  probe delete-again || return
  grep -qx "missing ${K[900005]} (was game 900005)" "$LOG" \
    && ok "a delete: the key is missing after the second scan" || bad "delete, second scan: see $LOG"
  others_kept delete 900005

  # 4. Lutris categories on the newest game (a Steam game)
  out=$(lut mark 900009 favorite Shooters)
  [[ $(sql "SELECT COUNT(*) FROM games_categories WHERE game_id = 900009") -eq 2 ]] \
    && ok "game 900009 is in favorite and Shooters" || bad "mark: $out"
  probe mark || return
  others_kept mark 900005

  # 5. delete the newest game and add another one: SQLite gives it the freed id
  lut delete 900009 >/dev/null
  out=$(lut add "New Thing" new-thing wine)
  local new_id
  new_id=$(python3 -c 'import json,sys; print(json.loads(sys.argv[1])["row"]["id"])' "$out" 2>/dev/null)
  [[ $new_id == 900009 ]] && ok "Lutris's add gave the new game the freed id 900009" \
    || { bad "the add did not reuse id 900009: $out"; return; }
  [[ $(sql "SELECT COUNT(*) FROM games_categories WHERE game_id = 900009") -eq 2 ]] \
    && ok "Lutris left the 2 category rows of the deleted game behind" || bad "category rows of 900009 after the reuse"
  probe id-reuse || return
  local l
  l=$(line 900009)
  [[ $l == "game 900009 "*" minted cats_stale=1 installed=1 \"New Thing\"" && $(key 900009) != "${K[900009]}" ]] \
    && ok "a delete and an add that reuses the id: a new key and cats_stale=1" || bad "id reuse: '$l', old key ${K[900009]}"
  grep -qx "retired ${K[900009]} (was game 900009)" "$LOG" && ok "the old game's key is retired" || bad "old key not retired (see $LOG)"
  grep -qx 'stale category ids: 1 (blocked 0)' "$LOG" && ok "the scan flags the one reused id for the clean-up" || bad "stale category ids (see $LOG)"
  # the scan only marks: the clean-up that deletes the rows is the app's, behind its switch (off by
  # default; ui's hub tests run it off and on). Here: the probe deleted nothing (Verification 1,
  # p4-lutris-v1-spec-6: this line used to claim the switch, which the probe never reads)
  [[ $(sql "SELECT COUNT(*) FROM games_categories WHERE game_id = 900009") -eq 2 ]] \
    && ok "the scan itself deletes nothing: the 2 rows Lutris left are still in pga.db" || bad "the category rows of 900009 changed"
  others_kept id-reuse 900005 900009
}

rename_steps() {
  # it_identity_real_lutris_rename (R3-2, D53; the data agent's part). Lutris's Configure save after an
  # identifier change calls rename_config, which keeps the timestamp of the config name
  # (`<slug>-<int(time)>`); Identity::scan_state passes the whole config name and lco-state compares the
  # part after the last dash, so the game keeps its key and nothing is flagged. Every synthetic game is
  # made in the same second, so that suffix alone names several games here, as after a Steam sync.
  rm -f "$STATE"
  K=()
  probe rename-first-scan || return 1
  local id n=0 out
  for id in $(sql "SELECT id FROM games ORDER BY id"); do
    K[$id]=$(key "$id")
    [[ -n ${K[$id]} ]] && n=$((n + 1))
  done
  [[ $n -ge 4 && $n -eq ${#K[@]} ]] && ok "rename, first scan: $n games, each with a key" || bad "rename, first scan: $n of ${#K[@]} keyed (see $LOG)"

  local a=900003 b=900004 cfg_a stamp
  cfg_a=$(sql "SELECT configpath FROM games WHERE id = $a")
  stamp=${cfg_a##*-}
  local same
  same=$(sql "SELECT COUNT(*) FROM games WHERE configpath LIKE '%-$stamp'")
  [[ $same -ge 3 ]] && ok "the config suffix $stamp is shared by $same games (made in one second)" \
    || bad "only $same games share the suffix $stamp; the fixture no longer makes games in one second"

  # 1. a Lutris category on game a, so a wrong 'another game' verdict would show as cats_stale=1
  out=$(lut mark "$a" Racing)
  [[ $(sql "SELECT COUNT(*) FROM games_categories WHERE game_id = $a") -eq 1 ]] && ok "game $a is in Racing" || bad "mark: $out"
  probe rename-mark || return 1
  others_kept rename-mark

  # 2. the Configure window's save after the identifier changed: rename_config keeps the timestamp
  local slug_a new_a
  slug_a=$(sql "SELECT slug FROM games WHERE id = $a")
  out=$(lut rename "$a" "$slug_a-remastered")
  new_a=$(sql "SELECT slug || '|' || configpath FROM games WHERE id = $a")
  [[ $new_a == "$slug_a-remastered|$slug_a-remastered-$stamp" && -f $FX/data/lutris/games/$slug_a-remastered-$stamp.yml \
    && ! -e $FX/data/lutris/games/$cfg_a.yml ]] \
    && ok "Lutris renamed the game: slug $slug_a-remastered, config $cfg_a -> $slug_a-remastered-$stamp" || bad "rename: $new_a ($out)"
  probe rename || return 1
  local name_a
  name_a=$(sql "SELECT name FROM games WHERE id = $a")
  [[ $(line "$a") == "game $a ${K[$a]} kept cats_stale=0 installed=1 \"$name_a\"" ]] \
    && ok "a rename in Lutris keeps the key, cats_stale=0" || bad "rename: '$(line "$a")', first key ${K[$a]} (see $LOG)"
  ! grep -qE '^(retired|missing) ' "$LOG" && grep -qx 'stale category ids: 0 (blocked 0)' "$LOG" \
    && ok "rename: nothing retired, missing or stale" || bad "rename: see $LOG"
  [[ $(sql "SELECT COUNT(*) FROM games_categories WHERE game_id = $a") -eq 1 ]] \
    && ok "rename: the category row of game $a is still in pga.db" || bad "rename: the category row of game $a changed"
  others_kept rename

  # 3. game b renamed and, before the next scan, a new game with b's old slug (its own timestamp): the
  #    new row carries b's old fingerprint but another suffix, so b keeps its key and the new game gets
  #    a new one (data DA-39; at 480d089 the new game took b's key)
  local slug_b new_id cfg_new
  slug_b=$(sql "SELECT slug FROM games WHERE id = $b")
  out=$(lut rename "$b" "$slug_b-gold")
  [[ $(sql "SELECT configpath FROM games WHERE id = $b") == "$slug_b-gold-$stamp" ]] \
    && ok "Lutris renamed game $b to $slug_b-gold" || bad "rename of $b: $out"
  out=$(lut add "Second Copy" "$slug_b" linux)
  new_id=$(python3 -c 'import json,sys; print(json.loads(sys.argv[1])["row"]["id"])' "$out" 2>/dev/null)
  cfg_new=$(sql "SELECT slug || '|' || configpath FROM games WHERE id = ${new_id:-0}")
  [[ -n $new_id && ${cfg_new%%|*} == "$slug_b" && ${cfg_new##*-} != "$stamp" ]] \
    && ok "Lutris added game $new_id with the old slug $slug_b and its own config ${cfg_new#*|}" \
    || { bad "the add with the old slug: $out ($cfg_new)"; return 1; }
  probe rename-and-old-slug || return 1
  local name_b
  name_b=$(sql "SELECT name FROM games WHERE id = $b")
  [[ $(line "$b") == "game $b ${K[$b]} kept cats_stale=0 installed=1 \"$name_b\"" ]] \
    && ok "the renamed game keeps its key next to a new game with its old slug" || bad "rename next to the old slug: '$(line "$b")', first key ${K[$b]} (see $LOG)"
  [[ $(line "$new_id") == "game $new_id "*" minted cats_stale=0 installed=1 \"Second Copy\"" ]] \
    && ok "the new game with the old slug gets a key of its own" || bad "the new game: '$(line "$new_id")' (see $LOG)"
  ! grep -qE '^(retired|missing) ' "$LOG" && ok "rename next to the old slug: nothing retired or missing" || bad "rename next to the old slug: see $LOG"
  others_kept rename-and-old-slug

}

part_rename() {
  fail=0 # basic's result is already printed
  rename_steps
  [[ -e $REAL_LUTRIS_CONFIG ]] && bad "$REAL_LUTRIS_CONFIG appeared"
  if [[ $fail -eq 0 ]]; then echo "PASS it_identity_real_lutris_rename"; return 0; fi
  echo "FAIL it_identity_real_lutris_rename"
  return 1
}

rc=0
if [[ $PART == basic || $PART == all ]]; then
  part_basic
  [[ -e $REAL_LUTRIS_CONFIG ]] && bad "$REAL_LUTRIS_CONFIG appeared"
  if [[ $fail -eq 0 ]]; then echo "PASS it_identity_real_lutris"; else echo "FAIL it_identity_real_lutris"; rc=1; fi
fi
if [[ $PART == rename || $PART == all ]]; then
  part_rename || rc=$?
fi
exit $rc

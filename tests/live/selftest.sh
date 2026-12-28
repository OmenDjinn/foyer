#!/bin/bash
# The hidden tests of the live-round scripts (spec 11, L0 and L2): scripts/live-backup.sh, live-restore.sh,
# live-check.sh, live-run.sh, tests/live/throwaway.sh and scripts/check-real-ymls.sh, on fixtures only; and
# scripts/live-frames.sh (phase perf spec 5, side check S-26).
#
#   tests/live/selftest.sh [ID]...        no ID: all of them
#
#   live_backup_script_roundtrip      live_restore_script_roundtrip    live_backup_refuses_while_running
#   live_run_sets_game_id             live_throwaway_script_writes_out
#   live_check_undo_list              check_real_ymls_shapes           (extra ids, not in the spec's list)
#   live_frames_script_reports        (phase perf spec 5: needs a display, so it runs inside tests/bench/run-hidden.sh,
#                                     with a 300-game fixture with covers and a release build without e2e)
#
# The live scripts run inside tests/bench/isolate.sh (tests/live/selftest-inner.sh): there HOME and every
# XDG_* folder are the fixture's, so the folders the scripts treat as "the real ones" are the fixture's
# Lutris and console folders, /proc shows only the sandbox's processes (the user's own console and Lutris
# are not seen, and the stand-ins the tests start are) and the session bus is a private one. The real
# Lutris and console data are never read. Each id prints its ok lines and then PASS <id> or FAIL <id>;
# exit 0 when every id asked for passed.
set -u
HERE=$(cd "$(dirname "$0")" && pwd)
ROOT=$(cd "$HERE/../.." && pwd)
cd "$ROOT" || exit 2
ALL=(live_backup_script_roundtrip live_restore_script_roundtrip live_backup_refuses_while_running
  live_run_sets_game_id live_throwaway_script_writes_out live_check_undo_list check_real_ymls_shapes
  live_frames_script_reports)
want=("$@")
[[ ${#want[@]} -gt 0 ]] || want=("${ALL[@]}")
for id in "${want[@]}"; do
  [[ " ${ALL[*]} " == *" $id "* ]] || { echo "unknown id $id (ids: ${ALL[*]})" >&2; exit 2; }
done
REAL_LUTRIS_CONFIG=$(getent passwd "$(id -u)" | cut -d: -f6)/.config/lutris
[[ -e $REAL_LUTRIS_CONFIG ]] && { echo "selftest.sh: $REAL_LUTRIS_CONFIG exists before the run" >&2; exit 97; }
SESSION_UNSET=(-u WAYLAND_DISPLAY -u DISPLAY -u PULSE_SERVER -u PIPEWIRE_REMOTE -u DBUS_SESSION_BUS_ADDRESS)
mkdir -p "$ROOT/target/it"
rc=0

inner=()
for id in "${want[@]}"; do [[ $id == check_real_ymls_shapes || $id == live_frames_script_reports ]] || inner+=("$id"); done
if [[ ${#inner[@]} -gt 0 ]]; then
  FX=$ROOT/target/it/live
  env "${SESSION_UNSET[@]}" python3 -I tests/fixture/build_fixture.py "$FX" --mode synthetic --sleep 15 --force \
    >"$FX.build.log" 2>&1 || { echo "fixture failed, see $FX.build.log" >&2; exit 2; }
  nice -n 15 cargo build -q -p lco-ui --bin lutris-console -j"${JOBS:-3}" || exit 2
  # the console's folder as a user has it: a state.db (the console's own identity scan makes it), backups/
  mkdir -p "$FX/data/lutris-console/backups"
  echo "an older pga snapshot" >"$FX/data/lutris-console/backups/pga-snap.selftest.20261101-000000.001"
  env "${SESSION_UNSET[@]}" tests/bench/isolate.sh --env LCO_TEST_MODE=1 "$FX" clean -- \
    "$ROOT/target/debug/lutris-console" --identity-probe "$FX/data/lutris/pga.db" --state-db "$FX/data/lutris-console/state.db" \
    >"$FX.probe.log" 2>&1 || { echo "the identity probe failed, see $FX.probe.log" >&2; exit 2; }
  # a steamgrid folder with a fake key: it must never reach a copy
  mkdir -p "$FX/data/lutris/steamgrid"
  echo '{"api_key": "lco-selftest-not-a-key"}' >"$FX/data/lutris/steamgrid/config.json"
  env "${SESSION_UNSET[@]}" tests/bench/isolate.sh --env LCO_TEST_MODE=1 --env "LCO_SELFTEST_ROOT=$ROOT" "$FX" clean -- \
    /bin/bash "$HERE/selftest-inner.sh" "${inner[@]}" || rc=1
fi

if [[ " ${want[*]} " == *" check_real_ymls_shapes "* ]]; then
  # scripts/check-real-ymls.sh on the synthetic game files of the helper tests (never the real ones)
  FY=$ROOT/target/it/live-ymls
  fail=0
  ok() { echo "ok   $1"; }
  bad() { echo "FAIL $1"; fail=1; }
  env "${SESSION_UNSET[@]}" python3 -I tests/fixture/build_fixture.py "$FY" --mode synthetic --sleep 15 --yml-shapes --force \
    >"$FY.build.log" 2>&1 || { echo "fixture failed, see $FY.build.log" >&2; exit 2; }
  n=$(find "$FY/data/lutris/games" -name '*.yml' | wc -l)
  comment=$(python3 -I -c 'import json,sys; print(json.load(open(sys.argv[1]))["comment"]["configpath"])' "$FY/yml-shapes/shapes.json")
  junk=$(python3 -I -c 'import json,sys; print(json.load(open(sys.argv[1]))["steam-junk"]["configpath"])' "$FY/yml-shapes/shapes.json")
  OUT=$(env "${SESSION_UNSET[@]}" scripts/check-real-ymls.sh --from-fixture "$FY" 2>&1); R=$?
  echo "$OUT" >"$FY.check-1.log"
  [[ $R -eq 1 ]] && grep -qx "found $n game files, checked $n" <<<"$OUT" && grep -qx "unexpected change: $comment.yml" <<<"$OUT" \
    && grep -qx "known removal: $junk.yml" <<<"$OUT" \
    && ok "all $n files checked; the comment shape fails it (exit 1), steam-junk is a known removal" || bad "the shapes run: exit $R (see $FY.check-1.log)"
  rm -f "$FY/data/lutris/games/$comment.yml"
  OUT=$(env "${SESSION_UNSET[@]}" scripts/check-real-ymls.sh --from-fixture "$FY" 2>&1); R=$?
  echo "$OUT" >"$FY.check-2.log"
  [[ $R -eq 0 ]] && grep -qx "found $((n - 1)) game files, checked $((n - 1))" <<<"$OUT" && ! grep -q '^unexpected' <<<"$OUT" \
    && ok "without the comment shape: exit 0, $((n - 1)) checked" || bad "without the comment shape: exit $R (see $FY.check-2.log)"
  echo "game: [unclosed" >"$FY/data/lutris/games/broken-1.yml"
  OUT=$(env "${SESSION_UNSET[@]}" scripts/check-real-ymls.sh --from-fixture "$FY" 2>&1); R=$?
  echo "$OUT" >"$FY.check-3.log"
  [[ $R -eq 1 ]] && grep -qx "found $n game files, checked $n" <<<"$OUT" && grep -qx 'unexpected change: broken-1.yml' <<<"$OUT" \
    && ok "a file Lutris cannot parse (it saves {}) is an unexpected change, exit 1" || bad "a broken file: exit $R (see $FY.check-3.log)"
  rm -f "$FY/data/lutris/games/broken-1.yml"
  echo "game: {}" >"$FY/data/lutris/games/unreadable-1.yml"
  chmod 000 "$FY/data/lutris/games/unreadable-1.yml"
  OUT=$(env "${SESSION_UNSET[@]}" scripts/check-real-ymls.sh --from-fixture "$FY" 2>&1); R=$?
  echo "$OUT" >"$FY.check-4.log"
  chmod 600 "$FY/data/lutris/games/unreadable-1.yml"
  [[ $R -eq 1 ]] && grep -qx "found $n game files, checked $((n - 1))" <<<"$OUT" && grep -q '^not checked: unreadable-1.yml' <<<"$OUT" \
    && ok "a file it cannot read: fewer checked than found, exit 1" || bad "an unreadable file: exit $R (see $FY.check-4.log)"
  rm -f "$FY/data/lutris/games/"*.yml
  OUT=$(env "${SESSION_UNSET[@]}" scripts/check-real-ymls.sh --from-fixture "$FY" 2>&1); R=$?
  [[ $R -eq 1 ]] && grep -qx "found 0 game files, checked 0" <<<"$OUT" && ok "no files: exit 1" || bad "no files: exit $R: $OUT"
  OUT=$(env "${SESSION_UNSET[@]}" scripts/check-real-ymls.sh --from-fixture "$ROOT/target" 2>&1); R=$?
  [[ $R -eq 2 && $OUT == *"no .lco-fixture"* ]] && ok "an unmarked folder is refused (exit 2)" || bad "unmarked folder: exit $R: $OUT"
  if [[ $fail -eq 0 ]]; then echo "PASS check_real_ymls_shapes"; else echo "FAIL check_real_ymls_shapes"; rc=1; fi
fi

if [[ " ${want[*]} " == *" live_frames_script_reports "* ]]; then
  # scripts/live-frames.sh in the hidden session (it opens a window): a 300-game fixture with covers to copy, a release
  # build without the e2e feature (target/release/lutris-console), the inner case of tests/live/selftest-inner.sh
  LF=$ROOT/target/it/live-frames
  SRC=$ROOT/target/it/live-frames-src
  env "${SESSION_UNSET[@]}" python3 -I tests/fixture/build_fixture.py "$SRC" --mode synthetic --games 300 --seed 4242 \
    --epoch 1795210000 --covers --force >"$SRC.build.log" 2>&1 || { echo "fixture failed, see $SRC.build.log" >&2; exit 2; }
  nice -n 15 cargo build -q --release -p lco-ui --bin lutris-console -j"${JOBS:-3}" || exit 2
  rm -rf "$LF" "$LF.png" "$LF.png.d"
  env "${SESSION_UNSET[@]}" tests/bench/run-hidden.sh --out "$LF.png" --fixture "$LF" --path-mode clean \
    --marker "$LF/.run-hidden-waits-for-the-exit" --timeout 400 --env LCO_TEST_MODE=1 --env "LCO_SELFTEST_ROOT=$ROOT" \
    --env "LCO_LF_SRC=$SRC" -- /bin/bash "$HERE/selftest-inner.sh" live_frames_script_reports >"$LF.run.log" 2>&1
  r=$?
  cat "$LF.png.d/command.log" 2>/dev/null
  if [[ $r != 0 ]]; then echo "FAIL live_frames_script_reports: run-hidden.sh exited $r (see $LF.run.log)"; rc=1
  elif ! grep -qx 'PASS live_frames_script_reports' "$LF.png.d/command.log" 2>/dev/null; then rc=1
  fi
fi

[[ -e $REAL_LUTRIS_CONFIG ]] && { echo "FATAL: $REAL_LUTRIS_CONFIG appeared" >&2; rc=1; }
exit $rc

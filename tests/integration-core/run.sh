#!/bin/bash
# Integration tests of lco-core against real Lutris, hidden (nested KWin in the isolate.sh
# sandbox, fixture HOME, private bus). Nothing touches the real desktop or the real Lutris.
#
#   tests/integration-core/run.sh [all|db|identity|helper|cats_restore|identity_real|cold|gui|stubborn|f5_cold|f5_gui|db_real]...
#
#   db       library + media tests on the synthetic fixture (no sandbox needed: they only read
#            fixture files; nothing reads the user's real library or Steam cache)
#   identity game identity against a library that Lutris's own code changed (uninstall,
#            reinstall, delete + add that reuses an id, a phase 2 state.db), the category
#            clean-up, tests/fixture/lutris_ops.py through the sandbox
#   helper   the binary's --helper-path and --check-helper against the real helper and the real
#            Lutris, inside isolate.sh with the helper copied where install.sh puts it in the fixture
#            HOME (the ok line; a missing file and a missing python give their cause and exit 1; the
#            import leaves the fixture's ~/.cache as it was and logs into helper-cache, which is 0700)
#   cats_restore   it_cats_restore_cli: the real `lutris-console cats restore` on a scratch fixture
#            (tests/integration-core/cats-restore.sh)
#   identity_real  it_identity_real_lutris: Lutris's own code changes the fixture, the console's
#            --identity-probe reads it after each step (tests/integration-core/identity-real-lutris.sh).
#            LCO_IT_PART picks the part (G-22): basic (the lutris merge on), rename (the data agent's,
#            it_identity_real_lutris_rename) or all (the default; the full gate from the data merge on)
#   db_real  OPT IN, not part of `all`: also reads a read-only copy of the user's real library
#            (copy-real fixture) for the count and timing check
#   cold     no Lutris GUI running: launch -> Running (<= 10 s) -> Idle (<= 3 s), stop_group
#   gui      same with a Lutris GUI instance already running (single-instance hand-off)
#   stubborn a game that ignores SIGTERM and leaves a double-forked child: SIGKILL path, bystander lives
#   f5_cold / f5_gui   global, runner and game launch options and a command prefix
#
# Fixtures are rebuilt in target/it/. Results: target/it/<scenario>/it-<scenario>.txt and
# screenshots/logs next to it.
set -u
HERE=$(cd "$(dirname "$0")" && pwd)
ROOT=$(cd "$HERE/../.." && pwd)
cd "$ROOT" || exit 2
IT=$ROOT/target/it
SESSION_UNSET=(-u WAYLAND_DISPLAY -u DISPLAY -u PULSE_SERVER -u PIPEWIRE_REMOTE -u DBUS_SESSION_BUS_ADDRESS)
REAL_LUTRIS_CONFIG=$(getent passwd "$(id -un)" | cut -d: -f6)/.config/lutris
want=("$@"); [[ ${#want[@]} -eq 0 || ${want[0]} == all ]] && want=(db identity helper cats_restore identity_real cold gui stubborn f5_cold f5_gui)
[[ -e $REAL_LUTRIS_CONFIG ]] && { echo "run.sh: $REAL_LUTRIS_CONFIG exists before the run" >&2; exit 97; }

fixture() { # name mode [extra...]
  local name=$1 mode=$2; shift 2
  env "${SESSION_UNSET[@]}" python3 tests/fixture/build_fixture.py "$IT/$name" --mode "$mode" --sleep 15 --force "$@" >"$IT/$name.build.log" 2>&1 \
    || { echo "fixture $name failed, see $IT/$name.build.log" >&2; return 1; }
}

f5_prepare() { # fixture dir
  local fx=$1 data=$1/data/lutris
  cp "$HERE/f5-prefix.sh" "$fx/bench/f5-prefix.sh"
  python3 - "$fx" "$data" <<'PY'
import glob, sys
fx, data = sys.argv[1:]
def edit(path, old, new):
    s = open(path).read()
    assert old in s, (path, old)
    open(path, "w").write(s.replace(old, new, 1))
edit(f"{data}/system.yml", "system:\n",
     "system:\n  env:\n    F5_GLOBAL: global\n    F5_RUNNER_OVER_GLOBAL: global\n"
     "    F5_GAME_OVER_GLOBAL: global\n    F5_ALL_THREE: global\n"
     f"  prefix_command: {fx}/bench/f5-prefix.sh\n")
open(f"{data}/runners/linux.yml", "w").write(
    "system:\n  env:\n    F5_RUNNER_ONLY: runner\n    F5_RUNNER_OVER_GLOBAL: runner\n"
    "    F5_GAME_OVER_RUNNER: runner\n    F5_ALL_THREE: runner\n")
g = glob.glob(f"{data}/games/bench-sleeper-*.yml")[0]
edit(g, "system:\n  disable_runtime: true\n",
     "system:\n  disable_runtime: true\n  env:\n    F5_GAME_ONLY: game\n    F5_GAME_OVER_GLOBAL: game\n"
     "    F5_GAME_OVER_RUNNER: game\n    F5_ALL_THREE: game\n")
PY
}

hidden() { # scenario fixture-dir
  local sc=$1 fx=$2 out
  out=$fx/../$sc.out
  rm -f "$fx/done"
  mkdir -p "$out"
  env "${SESSION_UNSET[@]}" nice -n 15 tests/bench/run-hidden.sh --out "$out/shot.png" --fixture "$fx" --path-mode session \
    --marker "$fx/done" --timeout 240 -- "$TESTBIN" --include-ignored --exact "$sc" --nocapture --test-threads=1 \
    >"$out/run.log" 2>&1
  local rc=$?
  echo "== $sc: run-hidden exit $rc (log $out/run.log)"
  cat "$fx/it-$sc.txt" 2>/dev/null | sed 's/^/   /'
  [[ $rc -eq 0 ]] || FAIL=1
  grep -q '^FAIL' "$fx/it-$sc.txt" 2>/dev/null && FAIL=1
  [[ -f $fx/it-$sc.txt ]] || { echo "   (no result file)"; FAIL=1; }
  cp "$out/shot.png" "$fx/../$sc.png" 2>/dev/null
}

helper_check() { # fixture dir: the helper where install.sh puts it, then the binary's two entries
  local fx=$1 bin=$ROOT/target/debug/lutris-console want got rc ok=0
  local dest=$fx/data/lutris-console/helper
  nice -n 15 cargo build -p lco-ui --bin lutris-console -j"${JOBS:-3}" -q || return 1
  rm -rf "$dest"; mkdir -p "$dest"
  cp helper/lco_lutris_helper.py "$dest/" && cp -r helper/lco_helper "$dest/" || return 1
  find "$dest" -name __pycache__ -prune -exec rm -rf {} +
  run_in() { tests/bench/isolate.sh "$fx" clean -- "$@" 2>>"$fx/../helper.err"; }
  check() { # what expected-output expected-exit
    if [[ $2 == "$got" && $3 == "$rc" ]]; then echo "   ok   $1: $got (exit $rc)"
    else echo "   FAIL $1: got '$got' exit $rc, expected '$2' exit $3"; ok=1; fi
  }
  local cache_before; cache_before=$(find "$fx/cache" -printf '%p %s %T@\n' 2>/dev/null | sort)
  got=$(run_in "$bin" --helper-path); rc=$?
  check "--helper-path" "$dest/lco_lutris_helper.py" 0
  want=$(python3 -I -c 'import sys; sys.path.insert(0, "helper"); from lco_helper import HELPER_VERSION as v; print(v)')
  got=$(run_in "$bin" --check-helper); rc=$?
  check "--check-helper" "ok helper $want lutris $(pacman -Q lutris | awk '{print $2}' | cut -d- -f1) python /usr/bin/python3" 0
  [[ $(stat -c %a "$fx/data/lutris-console/helper-cache") == 700 ]] && echo "   ok   helper-cache is 0700" \
    || { echo "   FAIL helper-cache is not 0700"; ok=1; }
  # the fixture build ran Lutris and made $fx/cache/lutris; the helper's import must leave it as it was
  [[ $(find "$fx/cache" -printf '%p %s %T@\n' 2>/dev/null | sort) == "$cache_before" ]] \
    && echo "   ok   the fixture's ~/.cache unchanged (its lutris.log not appended)" \
    || { echo "   FAIL the helper changed $fx/cache"; ok=1; }
  [[ -f $fx/data/lutris-console/helper-cache/lutris/lutris.log ]] && echo "   ok   Lutris logged into helper-cache" \
    || { echo "   FAIL no lutris.log in helper-cache"; ok=1; }
  got=$(run_in "$bin" --check-helper --python /usr/bin/lco-no-such-python); rc=$?
  check "--check-helper --python <missing>" "python /usr/bin/lco-no-such-python not found" 1
  rm -f "$dest/lco_lutris_helper.py"
  got=$(run_in "$bin" --check-helper); rc=$?
  check "--check-helper, no helper file" "helper file missing at $dest/lco_lutris_helper.py" 1
  return $ok
}

mkdir -p "$IT"
nice -n 15 cargo test -p lco-core --test hidden_launch --no-run -j"${JOBS:-3}" --message-format=json 2>/dev/null >"$IT/build.json"
TESTBIN=$(python3 -c '
import json,sys
for l in open(sys.argv[1]):
    try: m=json.loads(l)
    except Exception: continue
    if m.get("reason")=="compiler-artifact" and m.get("target",{}).get("name")=="hidden_launch" and m.get("executable"): print(m["executable"])
' "$IT/build.json" | tail -1)
[[ -x $TESTBIN ]] || { echo "could not find the hidden_launch test binary" >&2; exit 2; }
FAIL=0
for sc in "${want[@]}"; do
  case $sc in
    db)
      fixture synth synthetic || exit 2
      LCO_FIXTURE_SYNTH=$IT/synth \
        nice -n 15 cargo test -p lco-core --test fixture_db -j"${JOBS:-3}" -- --include-ignored --skip categories_roundtrip_with_lutris_api --skip core_cat_ --skip lutris_reads_console_writes --skip it_cat_lutris_readback --skip copy_real_library_counts --nocapture --test-threads=1 || FAIL=1 ;;
    db_real)
      fixture real copy-real --bench-games || exit 2
      LCO_FIXTURE_REAL=$IT/real \
        nice -n 15 cargo test -p lco-core --test fixture_db -j"${JOBS:-3}" -- --include-ignored --exact copy_real_library_counts --nocapture --test-threads=1 || FAIL=1 ;;
    identity)
      fixture identity synthetic || exit 2
      LCO_FIXTURE_IDENT=$IT/identity \
        nice -n 15 cargo test -p lco-ui --bin lutris-console -j"${JOBS:-3}" identity_with_real_lutris_operations -- --include-ignored --nocapture --test-threads=1 || FAIL=1 ;;
    helper)
      fixture helper synthetic || exit 2
      echo "== helper (log $IT/helper.err)"
      helper_check "$IT/helper" || FAIL=1 ;;
    cats_restore)
      echo "== cats_restore (tests/integration-core/cats-restore.sh)"
      env "${SESSION_UNSET[@]}" "$HERE/cats-restore.sh" | sed 's/^/   /'
      [[ ${PIPESTATUS[0]} -eq 0 ]] || FAIL=1 ;;
    identity_real)
      case ${LCO_IT_PART:-all} in basic | rename | all) ;; *) echo "LCO_IT_PART must be basic, rename or all" >&2; exit 2 ;; esac
      echo "== identity_real ${LCO_IT_PART:-all} (tests/integration-core/identity-real-lutris.sh)"
      env "${SESSION_UNSET[@]}" "$HERE/identity-real-lutris.sh" "${LCO_IT_PART:-all}" | sed 's/^/   /'
      [[ ${PIPESTATUS[0]} -eq 0 ]] || FAIL=1 ;;
    cold|gui|stubborn) fixture "$sc" synthetic || exit 2; hidden "$sc" "$IT/$sc" ;;
    f5_cold|f5_gui) fixture "$sc" synthetic || exit 2; f5_prepare "$IT/$sc"; hidden "$sc" "$IT/$sc" ;;
    *) echo "unknown scenario $sc" >&2; exit 2 ;;
  esac
done
[[ -e $REAL_LUTRIS_CONFIG ]] && { echo "FATAL: $REAL_LUTRIS_CONFIG appeared" >&2; FAIL=1; }
[[ $FAIL -eq 0 ]] && echo "ALL GREEN" || echo "FAILURES"
exit $FAIL

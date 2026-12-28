#!/bin/bash
# The helper tests' guard (spec 4.9, 10.7), tested by the real command, not by a unittest.
#
#   lint_helper_guard_import       every helper/tests/test_*.py has `import _guard` as its first import statement
#                                  (only `from __future__` may come before it) and no `def test_*` has a docstring
#                                  (a docstring makes unittest print two lines for one test). The checker is first
#                                  run on four files of its own, so it is shown to fail where it must.
#   helper_tests_refuse_real_home  the exact discover command of `make helper-test`, through tests/bench/isolate.sh
#                                  with HOME and every XDG_*_HOME in a scratch folder that has no .lco-fixture:
#                                  a non-zero exit and no `Ran` line; then inside a fixture: exit 0.
#                                  Before helper/lco_lutris_helper.py exists this part says so and prints no PASS.
#
#   tests/lint/helper_guard.sh               the self-test below, then the checks above; PASS <id> lines
#   tests/lint/helper_guard.sh --self-test   only the self-test: the guard check on stand-in suites (a suite with no
#                                            guard must FAIL it, a suite with a stand-in guard must pass it); a plain
#                                            run starts with it, so `make lint` shows the check can fail before the
#                                            helper exists (PASS helper-guard-self-test, a label, not a spec id)
# LCO_HELPER_ROOT=<dir> runs on another helper folder (the self-test uses it). Exit 1 on any FAIL.
set -u
ROOT=$(cd "$(dirname "$0")/../.." && pwd -P); cd "$ROOT" || exit 1
# canonical (G-42): the self-test's folders are handed to isolate.sh, whose sandbox has an empty home and /tmp, so a
# path through a link there (~/Dev) does not exist inside it
W=$(readlink -m "${LCO_SELFTEST_DIR:-$ROOT/target/gate-selftest}/helper-guard")
UNSET=(-u WAYLAND_DISPLAY -u DISPLAY -u DBUS_SESSION_BUS_ADDRESS -u PULSE_SERVER -u PIPEWIRE_REMOTE)

check_imports() { # folder -> prints one FAIL line per bad file, exit 1 if any
  python3 -I - "$1" <<'PY'
import ast, pathlib, sys
bad = 0
for f in sorted(pathlib.Path(sys.argv[1]).glob("test_*.py")):
    try:
        tree = ast.parse(f.read_text(encoding="utf-8"), str(f))
    except SyntaxError as e:
        print(f"FAIL {f}: does not parse: {e}"); bad = 1; continue
    first = None
    for node in tree.body:
        if isinstance(node, ast.ImportFrom) and node.module == "__future__":
            continue
        if isinstance(node, (ast.Import, ast.ImportFrom)):
            first = node; break
    if not (isinstance(first, ast.Import) and [a.name for a in first.names] == ["_guard"]):
        what = ast.unparse(first) if first is not None else "no import"
        print(f"FAIL {f}: the first import statement must be `import _guard`, it is `{what}`"); bad = 1
    for node in ast.walk(tree):
        if isinstance(node, (ast.FunctionDef, ast.AsyncFunctionDef)) and node.name.startswith("test_") \
                and ast.get_docstring(node) is not None:
            print(f"FAIL {f}:{node.lineno}: {node.name} has a docstring (unittest -v would print two lines)"); bad = 1
sys.exit(bad)
PY
}

guard_run() { # helper root, label -> exit 0 when the guard refuses a plain home and lets a fixture run
  local hroot=$1 label=$2 home fx out rc
  home=$W/$label-home; fx=$W/$label-fixture
  rm -rf "$home"; mkdir -p "$home"
  if [[ ! -f $fx/.lco-fixture ]]; then
    env "${UNSET[@]}" python3 -I tests/fixture/build_fixture.py "$fx" --mode synthetic --yml-shapes --epoch 1795210000 --force \
      >"$W/$label-fixture.log" 2>&1 || { echo "FAIL $label: fixture build failed ($W/$label-fixture.log)"; return 1; }
  fi
  local cmd=(python3 -I -m unittest discover -v -s "$hroot/tests")   # the command of tests/helper-test.sh
  out=$W/$label-home.out
  tests/bench/isolate.sh "$home" clean -- "${cmd[@]}" >"$out" 2>&1; rc=$?
  if [[ -e $home/.lco-fixture ]]; then echo "FAIL $label: the scratch home has a marker"; return 1; fi
  if [[ $rc -eq 0 ]] || grep -q '^Ran ' "$out"; then
    echo "FAIL $label: the suite ran outside a fixture (exit $rc, $(grep -c '^Ran ' "$out") Ran line; $out)"; return 1
  fi
  out=$W/$label-fixture.out
  tests/bench/isolate.sh "$fx" clean -- "${cmd[@]}" >"$out" 2>&1; rc=$?
  if [[ $rc -ne 0 ]] || ! grep -q '^Ran ' "$out"; then
    echo "FAIL $label: the suite did not pass inside a fixture (exit $rc; $out)"; return 1
  fi
  return 0
}

mkdir -p "$W"
self_test() {
  local bad=0
  for kind in noguard guarded; do
    d=$W/selftest-$kind; rm -rf "$d"; mkdir -p "$d/tests"; echo "# stand-in" >"$d/lco_lutris_helper.py"
    if [[ $kind == guarded ]]; then
      # a stand-in for helper/tests/_guard.py (the lutris agent writes the real one): it ends the process at import
      # with os._exit, because unittest's loader catches SystemExit from an import and goes on ("Ran 1 test")
      cat >"$d/tests/_guard.py" <<'PY'
import os, sys
def _marked(p):
    p = os.path.realpath(p)
    while True:
        if os.path.isfile(os.path.join(p, ".lco-fixture")):
            return True
        q = os.path.dirname(p)
        if q == p:
            return False
        p = q
for _v in ("HOME", "XDG_CONFIG_HOME", "XDG_DATA_HOME", "XDG_CACHE_HOME", "XDG_STATE_HOME"):
    if not _marked(os.environ.get(_v, "/")):
        sys.stderr.write(f"_guard: {_v} is not inside a fixture; refusing\n")
        os._exit(3)
PY
      printf 'import _guard\nimport unittest\n\n\nclass T(unittest.TestCase):\n    def test_helper_selftest_stand_in(self):\n        self.assertTrue(True)\n' >"$d/tests/test_stand_in.py"
    else
      printf 'import unittest\n\n\nclass T(unittest.TestCase):\n    def test_helper_selftest_stand_in(self):\n        self.assertTrue(True)\n' >"$d/tests/test_stand_in.py"
    fi
    guard_run "$d" "selftest-$kind" >"$W/selftest-$kind.verdict" 2>&1; rc=$?
    if [[ $kind == noguard && $rc -eq 0 ]]; then echo "FAIL helper-guard-self-test: a suite with no guard passed the guard check"; bad=1; fi
    if [[ $kind == guarded && $rc -ne 0 ]]; then echo "FAIL helper-guard-self-test: a guarded suite failed: $(cat "$W/selftest-$kind.verdict")"; bad=1; fi
  done
  [[ $bad == 0 ]] && echo "PASS helper-guard-self-test"
  return $bad
}
if [[ ${1:-} == --self-test ]]; then
  self_test; exit $?
fi

bad=0
self_test || bad=1
# ---- lint_helper_guard_import: the checker on its own four files, then on the real suite
C=$W/import-check; rm -rf "$C"; mkdir -p "$C"/{good,late,none,doc}
printf 'from __future__ import annotations\nimport _guard\nimport os\n' >"$C/good/test_a.py"
printf 'import os\nimport _guard\n' >"$C/late/test_a.py"
printf 'import unittest\n' >"$C/none/test_a.py"
printf 'import _guard\nimport unittest\n\n\nclass T(unittest.TestCase):\n    def test_x(self):\n        """doc"""\n' >"$C/doc/test_a.py"
sbad=0
check_imports "$C/good" >/dev/null || { echo "FAIL lint_helper_guard_import: the checker refused a good file"; sbad=1; }
for k in late none doc; do
  check_imports "$C/$k" >/dev/null && { echo "FAIL lint_helper_guard_import: the checker accepted the $k case"; sbad=1; }
done
HROOT=$(readlink -m "${LCO_HELPER_ROOT:-$ROOT/helper}")
if [[ -d $HROOT/tests ]]; then
  check_imports "$HROOT/tests" || sbad=1
  n=$(find "$HROOT/tests" -maxdepth 1 -name 'test_*.py' | wc -l)
else
  n=0
fi
if [[ $sbad == 0 ]]; then echo "helper_guard: $n test files checked"; echo "PASS lint_helper_guard_import"; else echo "FAIL lint_helper_guard_import"; bad=1; fi

# ---- helper_tests_refuse_real_home
if [[ ! -f $HROOT/lco_lutris_helper.py ]]; then
  echo "helper_guard: no helper yet, helper_tests_refuse_real_home not run (no PASS line until the lutris merge)"
elif guard_run "$HROOT" real; then
  echo "PASS helper_tests_refuse_real_home"
else
  bad=1
fi
exit $bad

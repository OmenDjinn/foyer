#!/bin/bash
# The fixture guard of isolate.sh refuses every folder inside the (fake) real home and creates nothing there.
set -u
HERE=$(cd "$(dirname "$0")" && pwd -P)
W=${1:-$HERE/../../target/isolate-guard}; rm -rf "$W"; mkdir -p "$W/home" "$W/ok"; W=$(cd "$W" && pwd -P)
bad=0
for p in "" .local/share/lutris-console .cache/lutris-console .local/state/lutris-console .config/lutris-console .ssh .gnupg .local/share/keyrings Documents .local/share/lutris; do
  fx=$W/home/$p
  LCO_REAL_HOME=$W/home "$HERE/isolate.sh" "$fx" clean -- true >"$W/out" 2>&1; rc=$?
  if [[ $rc -eq 0 ]] || ! grep -q "refusing fixture" "$W/out"; then echo "FAIL: accepted $fx (rc $rc)"; bad=1; fi
  if [[ -e $fx/home || -e $fx/config ]]; then echo "FAIL: created folders in $fx"; bad=1; fi
done
# a folder outside the home is accepted by the guard (the command then runs in the sandbox)
LCO_REAL_HOME=$W/home "$HERE/isolate.sh" "$W/ok" clean -- true >"$W/out" 2>&1 || { grep -q "refusing fixture" "$W/out" && { echo "FAIL: refused a fixture outside the home"; bad=1; }; }
# build_fixture.py --force deletes only a folder it made (marker file or the folders of an older run)
mkdir -p "$W/precious" "$W/old/data" "$W/new"; echo x >"$W/precious/file"; echo x >"$W/new/.lco-fixture"; echo x >"$W/new/anything"; mkdir -p "$W/keep"; printf 'mode=copy\nkeep=1\n' >"$W/keep/.lco-fixture"
FIXPY=$HERE/../fixture/build_fixture.py
python3 -I "$FIXPY" "$W/precious" --force >"$W/out" 2>&1; rc=$?
if [[ $rc -eq 0 || ! -f $W/precious/file ]] || ! grep -q "refusing to delete" "$W/out"; then echo "FAIL: build_fixture --force touched a folder it did not make (rc $rc)"; bad=1; fi
python3 -I - "$FIXPY" "$W/old" "$W/new" "$W/precious" "$W/keep" <<'PY' || bad=1
import importlib.util, pathlib, sys
spec = importlib.util.spec_from_file_location("bf", sys.argv[1]); m = importlib.util.module_from_spec(spec); spec.loader.exec_module(m)
ok = [m.is_our_fixture(pathlib.Path(p)) for p in sys.argv[2:]]
if ok != [True, True, False, False]:  # the last is a safety copy with keep=1: --force never deletes it
    print("FAIL: is_our_fixture gave", ok); sys.exit(1)
PY
[[ $bad == 0 ]] && echo "isolate guard: ok"; exit $bad

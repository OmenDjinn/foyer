#!/bin/bash
# Builds the test client of the focus e2e from this folder into OUT_DIR (nothing outside it):
#   fclient  a coloured window with an app id, driven by a command file (Rust, winit + softbuffer)
#   eiinj    injects keys into the nested KWin through its EIS socket (C, libei)
# usage: tests/e2e/focus-client/build.sh [OUT_DIR]   (default target/focus-client; prints the output folder)
set -eu
HERE=$(cd "$(dirname "$0")" && pwd); ROOT=$(cd "$HERE/../../.." && pwd); OUT=${1:-$ROOT/target/focus-client}
mkdir -p "$OUT"
nice -n 15 cargo build -j 4 --manifest-path "$HERE/fclient/Cargo.toml" --target-dir "$OUT/cargo" >"$OUT/build.log" 2>&1 || { tail -20 "$OUT/build.log" >&2; exit 2; }
cp "$OUT/cargo/debug/fclient" "$OUT/fclient"
cc -O1 -o "$OUT/eiinj" "$HERE/eiinj.c" $(pkg-config --cflags --libs libei-1.0) >>"$OUT/build.log" 2>&1 || { tail -20 "$OUT/build.log" >&2; exit 2; }
cp "$HERE/eistart.py" "$OUT/eistart.py"; chmod +x "$OUT/eistart.py"
echo "$OUT"

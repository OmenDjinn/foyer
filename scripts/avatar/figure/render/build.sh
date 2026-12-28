#!/bin/bash
C=${CAPPED:-}; [ -x "$C" ] && CAP="$C 8" || CAP=""   # the memory cap is used where it exists
# builds the proof renderer offline (needs the shallow clones named in Cargo.toml); target/ is deleted when the report is done
cd "$(dirname "$0")" && CARGO_TARGET_DIR=$PWD/target exec $CAP nice -n 19 cargo build --release --offline -j 2 "$@"

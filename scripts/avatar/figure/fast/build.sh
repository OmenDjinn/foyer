#!/bin/bash
C=${CAPPED:-}; [ -x "$C" ] && CAP="$C 8" || CAP=""   # the memory cap is used where it exists
# the inner loops of sdf.py as a shared library (no dependencies)
cd "$(dirname "$0")" && CARGO_TARGET_DIR=$PWD/target $CAP nice -n 19 cargo build --release --offline -j 2 "$@" && cp target/release/libfigfast.so ./libfigfast.so

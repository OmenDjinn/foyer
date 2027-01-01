#!/bin/bash
# Builds the download engine (our aria2-next) so that one file runs on every system Foyer runs on. Run it on Ubuntu 24.04, as
# packaging/appimage/build.sh: what it builds there needs glibc 2.38, and every library but the C and C++ runtime is in the program.
#   packaging/components/aria2-next.sh SOURCE OUT COMMIT
# SOURCE: the files of COMMIT (`git archive`), in a folder whose name may be in the program (/build/aria2-next).
# It leaves OUT/aria2c and OUT/commit. packaging/arch/build.sh makes a package of them with FOYER_ARIA2_BUILT=OUT.
# JOBS: how many at a time (8). Tools: cmake, ninja, g++, make, perl (build.sh --deps of the AppImage installs them).
set -euo pipefail
SRC=$(realpath "${1:?usage: aria2-next.sh SOURCE OUT COMMIT}"); OUT=$(realpath -m "${2:?OUT is missing}"); COMMIT=${3:?COMMIT is missing}
OLDEST_GLIBC=2.38 # as glibc_needed in packaging/appimage/AppRun
mkdir -p "$OUT/work"
export CFLAGS="-march=x86-64 -mtune=generic -O2 -fstack-clash-protection -fcf-protection -ffile-prefix-map=$SRC=. -ffile-prefix-map=$OUT/work=."
export CXXFLAGS=$CFLAGS LDFLAGS="-Wl,--as-needed -Wl,-z,relro -Wl,-z,now"
cmake -S "$SRC" -B "$OUT/work" -G Ninja -DCMAKE_BUILD_TYPE=Release
cmake --build "$OUT/work" -j "${JOBS:-8}"
ctest --test-dir "$OUT/work" --output-on-failure
strip --strip-all -o "$OUT/aria2c" "$OUT/work/aria2-next"
need=$(readelf -V "$OUT/aria2c" | grep -o 'GLIBC_[0-9.]*' | cut -d_ -f2 | sort -Vu | tail -1)
[[ $(printf '%s\n' "$need" "$OLDEST_GLIBC" | sort -V | tail -1) == "$OLDEST_GLIBC" ]] \
  || { echo "it needs glibc $need, newer than $OLDEST_GLIBC: build it on Ubuntu 24.04" >&2; exit 1; }
echo "$COMMIT" >"$OUT/commit"
echo "built: $("$OUT/aria2c" --version | head -1), glibc $need"

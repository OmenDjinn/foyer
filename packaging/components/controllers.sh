#!/bin/bash
# Builds the controller service of Foyer for every distribution. Runs in an Ubuntu 24.04 (glibc 2.39; only what 2.38 has may be asked for):
#   apt: clang libclang-dev libudev-dev libsystemd-dev pkg-config, and Rust as for the AppImage
#   controllers.sh SOURCE OUT
# SOURCE: the clone at the commit to build. OUT gets the tree of the Arch package (usr/...), as scripts/component.sh packs it, and VERSION.
# SPDX-License-Identifier: GPL-3.0-only
set -euo pipefail
HERE=$(cd "$(dirname "$0")" && pwd); P=$HERE/../arch/foyer-inputplumber
S=$(realpath "$1") O=$(realpath -m "$2") NEWEST=2.38
W=$(mktemp -d); trap 'rm -rf --one-file-system -- "${W:?}"' EXIT
cp -r "$S/." "$W/src"; cd "$W/src"
export CARGO_TARGET_DIR=${CARGO_TARGET_DIR:-$W/target}
export RUSTFLAGS="--remap-path-prefix=$W/src=/build --remap-path-prefix=${CARGO_HOME:-$HOME/.cargo}=/cargo"
cargo build --release --locked --bin inputplumber -j "${JOBS:-8}"
rm -rf --one-file-system -- "${O:?}/usr"; mkdir -p "$O/usr/bin"
install -m755 "$CARGO_TARGET_DIR/release/inputplumber" "$O/usr/bin/"; strip "$O/usr/bin/inputplumber"
# the same files as the package has (../arch/foyer-inputplumber/PKGBUILD)
cp -r rootfs/usr/{lib,share} "$O/usr/"; rm -r "$O/usr/share/dbus-1/system-services"
find "$O" -type d -exec chmod 755 {} +; find "$O/usr/lib" "$O/usr/share" -type f -exec chmod 644 {} +
install -Dm644 -t "$O/usr/lib/udev/rules.d" "$P/61-foyer-motion-uaccess.rules"
install -Dm644 -t "$O/usr/lib/systemd/system/inputplumber.service.d" "$P/foyer-manage.conf"
install -Dm644 -t "$O/usr/share/licenses/foyer-inputplumber" LICENSE "$P/third-party-licences.txt"
sed -n 's/^version = "\(.*\)"$/\1/p' Cargo.toml | head -1 | grep . >"$O/VERSION"
f=$O/usr/bin/inputplumber
need=$(readelf -V "$f" | sed -n 's/.*Name: GLIBC_\([0-9.]*\) *Flags: none.*/\1/p' | sort -uV | tail -1)
[[ $(printf '%s\n%s\n' "$need" "$NEWEST" | sort -V | tail -1) == "$NEWEST" ]] || { echo "controllers.sh: it needs glibc $need" >&2; exit 1; }
echo "inputplumber: $(du -h "$f" | cut -f1), glibc $need, $(objdump -p "$f" | awk '$1 == "NEEDED" {printf $2 " "}')"

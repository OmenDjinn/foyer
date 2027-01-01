#!/bin/bash
# Builds the recorder of Foyer for every distribution: with the ffmpeg of its own inside, so that neither another distribution nor a system
# update that brings another ffmpeg takes it away. Runs in an Ubuntu 24.04 (glibc 2.39; only what 2.38 has may be asked for):
#   apt: meson ninja-build nasm cmake perl pkg-config libva-dev libcap-dev libdrm-dev libwayland-dev libpipewire-0.3-dev libpulse-dev
#        libdbus-1-dev libx11-dev libxcomposite-dev libxrandr-dev libxdamage-dev libxfixes-dev
#   recorder.sh SOURCE VULKAN OUT
# SOURCE: the clone at the commit to build. VULKAN: Vulkan-Headers 1.4.317 to 1.4.369, unpacked (Ubuntu's are too old for ffmpeg 9.0, and
# newer ones left out a word that it uses).
# OUT gets the tree of the Arch package (usr/...), as scripts/component.sh packs it, VERSION, and OUT/sources: the archives that were built in.
# SPDX-License-Identifier: GPL-3.0-only
set -euo pipefail
S=$(realpath "$1") V=$(realpath "$2") O=$(realpath -m "$3") NEWEST=2.38
W=$(mktemp -d)
# what did not build says why in a file of its own
end() { r=$?; [[ $r == 0 ]] || for f in "$W"/build/extra/ffmpeg/*/{build.log,ffbuild/config.log}; do [[ ! -f $f ]] || { echo "== $f"; tail -n 25 "$f"; }; done >&2; rm -rf --one-file-system -- "${W:?}"; }
trap end EXIT
cp -r "$S/." "$W/src"; cd "$W/src"
[[ -z ${CACHE-} ]] || { mkdir -p "$CACHE" subprojects; ln -s "$CACHE" subprojects/packagecache; } # the archives of an earlier build
mkdir -p "$W/pc"
v=$(sed -n 's/^#define VK_HEADER_VERSION \([0-9]*\)$/\1/p' "$V/include/vulkan/vulkan_core.h"); [[ -n $v ]]
printf 'prefix=%s\nincludedir=${prefix}/include\nName: Vulkan-Headers\nDescription: headers\nVersion: 1.4.%s\nLibs:\nCflags: -I${includedir}\n' "$V" "$v" >"$W/pc/vulkan.pc"
export PKG_CONFIG_PATH=$W/pc CFLAGS="-ffile-prefix-map=$W=/build"
# lame has no pkg-config file: the compiler is told where the one built here lies
export LIBRARY_PATH=$W/build/extra/ffmpeg/deps/lib
meson setup "$W/build" --prefix /usr --buildtype release -Dstrip=true -Dffmpeg_static=true -Dsystemd=false -Dcapabilities=false -Dnvidia_suspend_fix=false
ninja -C "$W/build"
g=$O/usr/lib/lutris-console/gsr l=$O/usr/share/licenses/foyer-recorder
install -Dm755 -t "$g" "$W/build/gpu-screen-recorder" "$W/build/gsr-kms-server"; strip "$g"/*
install -Dm644 -t "$l" LICENSE external_licenses/*
install -Dm644 extra/gsr-nvidia.conf "$O/usr/lib/modprobe.d/foyer-recorder-nvidia.conf"
sed -n "s/^.* version : '\([0-9.]*\)'.*/\1/p" meson.build | head -1 | grep . >"$O/VERSION"
mkdir -p "$O/sources"
for p in ffmpeg x264 opus lame mbedtls srt nv-codec-headers; do
  d=subprojects/$(sed -n 's/^directory = //p' "subprojects/$p.wrap")
  n=0; for f in "$d"/{COPYING*,LICENSE*,LICENCE*}; do [[ -f $f ]] && install -Dm644 "$f" "$l/$p/$(basename "$f")" && n=1; done
  [[ $p == nv-codec-headers || $n == 1 ]] || { echo "recorder.sh: no licence of $p" >&2; exit 1; }
  cp -t "$O/sources" "subprojects/packagecache/$(sed -n 's/^source_filename = //p' "subprojects/$p.wrap")"
done
need=$(readelf -V "$g"/* | sed -n 's/.*Name: GLIBC_\([0-9.]*\) *Flags: none.*/\1/p' | sort -uV | tail -1)
[[ $(printf '%s\n%s\n' "$need" "$NEWEST" | sort -V | tail -1) == "$NEWEST" ]] || { echo "recorder.sh: it needs glibc $need" >&2; exit 1; }
for f in "$g"/*; do echo "$(basename "$f"): $(du -h "$f" | cut -f1), glibc $need, $(objdump -p "$f" | awk '$1 == "NEEDED" {printf $2 " "}')"; done

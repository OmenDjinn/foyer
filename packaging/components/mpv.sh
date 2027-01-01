#!/bin/bash
# Builds what Foyer plays, cuts and reads videos with: libmpv, ffmpeg and ffprobe, for every distribution. What they need is in the
# folder, but for the C library and the sound (PipeWire or PulseAudio), which every desktop has. Run it on Ubuntu 24.04:
#   mpv.sh --deps     install the Ubuntu packages it needs (as root)
#   mpv.sh OUT        OUT gets the tree of the part, VERSION, and OUT.sources: the archives that were built in
# CACHE: a folder with archives that were fetched before (mpv.sources). JOBS: how many at a time (8).
# It is made for what Foyer does: pictures into memory and sound, no window. Nothing in it is under the GPL (mpv -Dgpl=false).
# SPDX-License-Identifier: GPL-3.0-only
set -euo pipefail
HERE=$(cd "$(dirname "$0")" && pwd -P); NEWEST=2.38 # as glibc_needed in packaging/appimage/AppRun
if [[ ${1-} == --deps ]]; then export DEBIAN_FRONTEND=noninteractive; apt-get update -q; exec apt-get install -y -q --no-install-recommends build-essential meson ninja-build nasm cmake \
  perl pkg-config python3-jinja2 patchelf curl xz-utils bzip2 libpipewire-0.3-dev libpulse-dev zlib1g-dev; fi
O=$(realpath -m "${1:?usage: mpv.sh OUT | --deps}"); [[ ! -e $O ]] || { echo "mpv.sh: $O is there already" >&2; exit 1; }
W=$(mktemp -d); J=${JOBS:-8}; A=${CACHE:-$W/archives}; P=$W/deps; mkdir -p "$A" "$P" "$W/src" "$O"/{bin,lib,licences} "$O.sources"
LOG=$W/log
end() { r=$?; [[ $r == 0 ]] || tail -n 40 "$LOG" >&2; rm -rf --one-file-system -- "${W:?}"; }
trap end EXIT

declare -A at
while read -r f url sum; do
  [[ $f == \#* || -z $f ]] && continue
  [[ -f $A/$f ]] || { curl -fsSL --retry 3 -o "$A/$f.part" "$url"; mv "$A/$f.part" "$A/$f"; }
  echo "$sum  $A/$f" | sha256sum -c --quiet - || { echo "mpv.sh: $f is another file now" >&2; exit 1; }
  n=${f%.tar.*}; n=${n%-*}; at[$n]=$W/src/$n; mkdir "${at[$n]}"; tar xf "$A/$f" -C "${at[$n]}" --strip-components=1
  cp "$A/$f" "$O.sources/"
done <"$HERE/mpv.sources"

export CFLAGS="-O2 -fPIC -ffile-prefix-map=$W=/build" PKG_CONFIG_PATH=$P/lib/pkgconfig
export CXXFLAGS=$CFLAGS
say() { echo "  $(date +%T) $*"; }
auto() { say "$1"; (cd "${at[$1]}" && ./configure --prefix="$P" --libdir="$P/lib" --disable-shared --enable-static "${@:2}" && make -j"$J" && make install) >"$LOG" 2>&1; }
mes() { say "$1"; (meson setup "$W/b-$1" "${at[$1]}" --prefix="$P" --libdir=lib --buildtype=release --default-library=static -Db_staticpic=true --wrap-mode=nodownload "${@:2}" && meson install -C "$W/b-$1") >"$LOG" 2>&1; }

# what reads and writes sound and pictures, beside what ffmpeg can by itself
auto libogg
auto libvorbis --disable-docs --disable-examples --disable-oggtest
auto opus --disable-doc --disable-extra-programs
mes dav1d -Denable_tools=false -Denable_examples=false -Denable_tests=false
say mbedtls; (python3 "${at[mbedtls]}/scripts/config.py" -f "${at[mbedtls]}/include/mbedtls/mbedtls_config.h" set MBEDTLS_SSL_DTLS_SRTP
  cmake -S "${at[mbedtls]}" -B "$W/b-mbedtls" -G Ninja -DCMAKE_BUILD_TYPE=Release -DCMAKE_INSTALL_PREFIX="$P" -DCMAKE_INSTALL_LIBDIR=lib -DCMAKE_POSITION_INDEPENDENT_CODE=ON \
    -DENABLE_TESTING=OFF -DENABLE_PROGRAMS=OFF -DUSE_SHARED_MBEDTLS_LIBRARY=OFF && cmake --build "$W/b-mbedtls" -j"$J" && cmake --install "$W/b-mbedtls") >"$LOG" 2>&1
make -C "${at[nv-codec-headers]}" PREFIX="$P" install >"$LOG" 2>&1
V=${at[vulkan-headers]}; v=$(sed -n 's/^#define VK_HEADER_VERSION \([0-9]*\)$/\1/p' "$V/include/vulkan/vulkan_core.h"); [[ -n $v ]]
printf 'prefix=%s\nincludedir=${prefix}/include\nName: Vulkan-Headers\nDescription: headers\nVersion: 1.4.%s\nLibs:\nCflags: -I${includedir}\n' "$V" "$v" >"$P/lib/pkgconfig/vulkan.pc"

# ffmpeg: reads everything it knows, writes what Foyer asks for. The certificates are those of the system (the recorder has the same change)
say ffmpeg; patch -d "${at[ffmpeg]}" -p1 <"$HERE/mpv-ffmpeg-certificates.patch" >"$LOG"
(cd "${at[ffmpeg]}" && ./configure --prefix=/build/out --libdir=/build/out/lib --pkg-config-flags=--static --enable-shared --disable-static --enable-pic --disable-debug --disable-doc \
  --disable-autodetect --disable-avdevice --disable-ffplay --enable-version3 --enable-network --enable-zlib \
  --enable-mbedtls --enable-libdav1d --enable-libopus --enable-libvorbis --enable-vulkan --enable-ffnvcodec --enable-cuda --enable-nvdec --enable-cuvid \
  --disable-encoders --enable-encoder=hevc_vulkan,h264_vulkan,mjpeg,png,ppm,rawvideo,wrapped_avframe,aac,libopus,libvorbis,flac,pcm_s16le,pcm_f32le \
  --disable-muxers --enable-muxer=mp4,mov,ipod,tgp,mpegts,mp3,matroska,webm,ogg,opus,flac,wav,hevc,h264,ivf,mjpeg,image2,image2pipe,rawvideo,null,pcm_s16le,pcm_f32le,adts,ffmetadata \
  --disable-protocols --enable-protocol=file,pipe,fd,http,https,tcp,tls,crypto,data,httpproxy --disable-indevs --disable-outdevs \
  --extra-ldflags='-Wl,--exclude-libs,ALL -Wl,-z,relro -Wl,-z,now' && make -j"$J" && make install DESTDIR="$W/ff") >"$LOG" 2>&1
F=$W/ff/build/out; sed -i "s#^prefix=.*#prefix=$F#; s#^libdir=.*#libdir=$F/lib#; s#^includedir=.*#includedir=$F/include#" "$F"/lib/pkgconfig/*.pc
# (what the shared ones took in already is nobody else's business)
sed -i '/^Requires.private/d; /^Libs.private/d' "$F"/lib/pkgconfig/*.pc

# mpv, with what it cannot be built without
mes fribidi -Dbin=false -Ddocs=false -Dtests=false
mes freetype -Dharfbuzz=disabled -Dpng=disabled -Dbrotli=disabled -Dbzip2=disabled -Dzlib=disabled
mes harfbuzz -Dauto_features=disabled -Dfreetype=enabled -Dtests=disabled -Ddocs=disabled -Dutilities=disabled
mes libass -Dfontconfig=disabled -Drequire-system-font-provider=false -Dlibunibreak=disabled -Dtest=disabled -Dcompare=disabled -Dprofile=disabled
PKG_CONFIG_PATH=$P/lib/pkgconfig mes libplacebo -Dauto_features=disabled -Dvulkan=disabled -Dopengl=disabled -Dd3d11=disabled -Dshaderc=disabled -Dglslang=disabled -Dlcms=disabled \
  -Dlibdovi=disabled -Dunwind=disabled -Dxxhash=disabled -Ddemos=false -Dtests=false
export PKG_CONFIG_PATH=$F/lib/pkgconfig:$P/lib/pkgconfig
say mpv; (meson setup "$W/b-mpv" "${at[mpv]}" --prefix=/build/mpv --libdir=lib --buildtype=release --wrap-mode=nodownload --auto-features=disabled -Dgpl=false -Dcplayer=false -Dlibmpv=true \
  -Dbuild-date=false -Dgl=disabled -Dpipewire=enabled -Dpulse=enabled -Dzlib=enabled -Diconv=enabled -Dvector=enabled -Dcuda-hwaccel=enabled --prefer-static \
  -Dc_link_args='-Wl,--exclude-libs,ALL -Wl,--push-state,-Bstatic -lstdc++ -Wl,--pop-state -Wl,-z,defs' && DESTDIR="$W/mpv" meson install -C "$W/b-mpv") >"$LOG" 2>&1

# a small program that loads it all and says which version it is: how Foyer finds out whether it works on a PC
cat >"$W/says.c" <<'C'
#include <mpv/client.h>
#include <stdio.h>
int main(void) {
    mpv_handle *m = mpv_create();
    if (!m) return 1;
    mpv_set_option_string(m, "vo", "libmpv"); mpv_set_option_string(m, "ao", "null"); mpv_set_option_string(m, "terminal", "no");
    if (mpv_initialize(m) < 0) return 2;
    char *v = mpv_get_property_string(m, "mpv-version"), *f = mpv_get_property_string(m, "ffmpeg-version");
    if (!v || !f) return 3;
    printf("%s\nffmpeg %s\n", v, f);
    mpv_terminate_destroy(m);
    return 0;
}
C
L=$W/mpv/build/mpv/lib
cp -L "$L/libmpv.so.2" "$O/lib/"
for l in "$F"/lib/lib*.so; do n=$(objdump -p "$l" | awk '$1 == "SONAME" {print $2}'); cp -L "$l" "$O/lib/$n"; done
cc -O2 -o "$O/bin/foyer-mpv" "$W/says.c" -I"$W/mpv/build/mpv/include" "$O/lib/libmpv.so.2" -Wl,-rpath-link,"$O/lib"
cp "$F"/bin/{ffmpeg,ffprobe} "$O/bin/"
strip --strip-unneeded "$O"/lib/*.so* "$O"/bin/*
for f in "$O"/lib/*.so*; do patchelf --set-rpath '$ORIGIN' "$f"; done; for f in "$O"/bin/*; do patchelf --set-rpath '$ORIGIN/../lib' "$f"; done

# ---- licences, and the versions
for n in "${!at[@]}"; do
  [[ $n == nv-codec-headers || $n == vulkan-headers ]] && { mkdir -p "$O/licences/$n"; cp "${at[$n]}"/{LICENSE*,COPYING*,README} "$O/licences/$n/" 2>/dev/null || true; cp "$(grep -rl 'Permission is hereby granted' "${at[$n]}/include" | head -1)" "$O/licences/$n/" 2>/dev/null || true; continue; }
  k=0; for f in "${at[$n]}"/{COPYING*,LICENSE*,LICENCE*,Copyright,docs/FTL.TXT}; do [[ -f $f ]] && install -Dm644 "$f" "$O/licences/$n/$(basename "$f")" && k=1; done
  [[ $k == 1 ]] || { echo "mpv.sh: no licence of $n" >&2; exit 1; }
done
(cd "$O.sources" && ls) | sed 's/\.tar\..*//' >"$O/licences/versions.txt"
python3 -I -c 'import json,sys; print(json.load(open(sys.argv[1]))["version"])' "$HERE/mpv.json" >"$O/VERSION"

# ---- does everything resolve, without what a desktop may lack, and on a system as old as Foyer's oldest?
okay='^(libc|libm|libdl|librt|libpthread|libgcc_s|libz|libpipewire-0\.3|libpulse|ld-linux-x86-64)\.so'
for f in "$O"/lib/*.so* "$O"/bin/*; do
  while read -r n; do [[ -e $O/lib/$n || $n =~ $okay ]] || { echo "mpv.sh: $(basename "$f") asks for $n" >&2; exit 1; }; done < <(objdump -p "$f" | awk '$1 == "NEEDED" {print $2}')
done
need=$(readelf -V "$O"/lib/* "$O"/bin/* | sed -n 's/.*Name: GLIBC_\([0-9.]*\) *Flags: none.*/\1/p' | sort -uV | tail -1)
[[ $(printf '%s\n%s\n' "$need" "$NEWEST" | sort -V | tail -1) == "$NEWEST" ]] || { echo "mpv.sh: it needs glibc $need" >&2; exit 1; }
"$O/bin/foyer-mpv"; "$O/bin/ffmpeg" -hide_banner -version | head -1; "$O/bin/ffprobe" -hide_banner -version | head -1
echo "  $(du -sh "$O" | cut -f1), glibc $need"

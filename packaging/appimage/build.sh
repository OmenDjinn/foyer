#!/bin/bash
# Builds Foyer-<version>-x86_64.AppImage. Run it on Ubuntu 24.04 (a container, a virtual machine or a folder with
# systemd-nspawn): the program then runs on every system with glibc 2.38 or newer (AppRun's number). A build that needs
# more stops at the end.
#   packaging/appimage/build.sh OUT_DIR      the work goes to OUT_DIR/work, the AppImage to OUT_DIR
#   packaging/appimage/build.sh --deps       install the Ubuntu packages the build needs (as root)
# PARTS=DIR puts into the image what the setup wizard installs without a network: the two packages of DIR that need rights of the
# system, foyer-inputplumber and foyer-recorder, and DIR/components, the parts of Foyer that `scripts/component.sh image` put there.
# The official extensions are in neither: the wizard and Foyer fetch them.
# CHECK_WORDS="NAME ..." names what must be in no file of the image: the login and the name of the PC of whoever builds it
# (a container does not know them).
# JOBS sets how many jobs run at a time (default: one per 2 GB of memory). See README.md beside this file.
set -euo pipefail
ROOT=$(cd "$(dirname "$0")/../.." && pwd -P)
# the one AppRun tells an older system about
OLDEST_GLIBC=$(sed -n 's/^glibc_needed=//p' "$ROOT/packaging/appimage/AppRun")
# name, where from, SHA-256: a changed download stops the build
SDL=3.4.20   # the version the crate sdl3-sys is made for (Cargo.lock)
SDL_SUM=f3bb06f55bed9557227a700af2ea62e49497ebdf58037732a731a5fb3ef8581f
TOOL=1.9.1
TOOL_SUM=ed4ce84f0d9caff66f50bcca6ff6f35aae54ce8135408b3fa33abfc3cb384eb0
RUNTIME=20251108
RUNTIME_SUM=2fca8b443c92510f1483a883f60061ad09b46b978b2631c807cd873a47ec260d

if [[ ${1-} == --deps ]]; then
  export DEBIAN_FRONTEND=noninteractive
  apt-get update
  exec apt-get install -y --no-install-recommends build-essential ca-certificates clang cmake curl desktop-file-utils file git \
    libasound2-dev libclang-dev libdbus-1-dev libdrm-dev libegl-dev libfontconfig-dev libfreetype-dev libgbm-dev libgl-dev \
    libgles-dev libpipewire-0.3-dev libspa-0.2-dev libudev-dev libwayland-dev libx11-dev libxcursor-dev libxext-dev \
    libxfixes-dev libxi-dev libxkbcommon-dev libxrandr-dev libxss-dev libxtst-dev ninja-build patchelf pkg-config python3 \
    wayland-protocols \
    libgtk-4-dev libvte-2.91-gtk4-dev librsvg2-common libglib2.0-bin zstd
fi
PARTS=${PARTS:-}
read -ra words <<<"${CHECK_WORDS:-}"
[[ -z $PARTS ]] || PARTS=$(cd "$PARTS" && pwd -P)
OUT=$(mkdir -p "${1:?usage: build.sh OUT_DIR | --deps}" && cd "$1" && pwd -P)
W=$OUT/work; DL=$W/dl; mkdir -p "$DL"
GB=$(awk '/MemAvailable/ {print int($2 / 1048576)}' /proc/meminfo); N=$(nproc)
JOBS=${JOBS:-$(( GB / 2 < 1 ? 1 : GB / 2 < N ? GB / 2 : N ))}

# The parts are checked before the long build: each package is whole, is what its file name says, is for this kind of
# PC, and passes packaging/check-clean.sh (no .BUILDINFO, plain x86-64, no path of a PC).
packages=()
if [[ -n $PARTS ]]; then
  shopt -s nullglob
  declare -A names
  for f in "$PARTS"/foyer-{inputplumber,recorder}-[0-9]*.pkg.tar.zst; do
    zstd -tq "$f" || { echo "broken package: $f" >&2; exit 1; }
    info=$(tar -xOf "$f" .PKGINFO)
    field() { sed -n "s/^$1 = //p" <<<"$info" | head -1; }
    name=$(field pkgname); ver=$(field pkgver); arch=$(field arch)
    [[ ${f##*/} == "$name-$ver-$arch.pkg.tar.zst" ]] || { echo "$f says it is $name $ver $arch" >&2; exit 1; }
    [[ $arch == x86_64 || $arch == any ]] || { echo "$f is for $arch" >&2; exit 1; }
    [[ -z ${names[$name]-} ]] || { echo "two versions of $name in $PARTS" >&2; exit 1; }
    names[$name]=1
    x=$(mktemp -d "$DL/look.XXXXXX")
    tar -xf "$f" -C "$x"
    bash "$ROOT/packaging/check-clean.sh" "${f##*/}" "$x" "${words[@]}"
    rm -r --one-file-system "$x"
    packages+=("$f")
  done
  shopt -u nullglob
  (( ${#packages[@]} == 2 )) || { echo "foyer-inputplumber and foyer-recorder are not both in $PARTS" >&2; exit 1; }
  # what Foyer cannot do without on a new PC, and every file with the checksum its list names
  python3 -I - "$PARTS/components" lutris downloads pictures steaminput recorder <<'P'
import hashlib, json, os, sys
at, need = sys.argv[1], set(sys.argv[2:])
have = json.load(open(os.path.join(at, "components.json")))["components"]
named = {"components.json"}
for part in have.values():
    for b in (b for r in part["releases"] for b in r["builds"]):
        name = b["url"].rsplit("/", 1)[-1]
        named.add(name)
        if hashlib.sha256(open(os.path.join(at, name), "rb").read()).hexdigest() != b["sha256"]: sys.exit(f"{name} is not the file the list names")
if need - set(have): sys.exit(f"missing in {at}: {', '.join(sorted(need - set(have)))}")
if set(os.listdir(at)) - named: sys.exit(f"{at} holds more than its list names: {sorted(set(os.listdir(at)) - named)}")
P
fi

get() { # FILE URL SUM
  [[ -f $DL/$1 ]] || curl -fsSL --retry 3 -o "$DL/$1.part" "$2"
  [[ -f $DL/$1 ]] || mv "$DL/$1.part" "$DL/$1"
  echo "$3  $DL/$1" | sha256sum -c --quiet - || { rm -f "$DL/$1"; echo "wrong checksum: $2" >&2; exit 1; }
}
get "SDL3-$SDL.tar.gz" "https://github.com/libsdl-org/SDL/releases/download/release-$SDL/SDL3-$SDL.tar.gz" $SDL_SUM
get "appimagetool-$TOOL" "https://github.com/AppImage/appimagetool/releases/download/$TOOL/appimagetool-x86_64.AppImage" $TOOL_SUM
get "runtime-$RUNTIME" "https://github.com/AppImage/type2-runtime/releases/download/$RUNTIME/runtime-x86_64" $RUNTIME_SUM

echo "== SDL $SDL"
if [[ ! -f $W/sdl/lib/libSDL3.so.0 ]]; then
  rm -rf "$W/sdl-src" "$W/sdl-build"; mkdir -p "$W/sdl-src"
  tar -xzf "$DL/SDL3-$SDL.tar.gz" -C "$W/sdl-src" --strip-components=1
  cmake -S "$W/sdl-src" -B "$W/sdl-build" -G Ninja -DCMAKE_BUILD_TYPE=Release -DCMAKE_INSTALL_PREFIX="$W/sdl" \
    -DCMAKE_INSTALL_LIBDIR=lib -DSDL_SHARED=ON -DSDL_STATIC=OFF -DSDL_TEST_LIBRARY=OFF -DSDL_TESTS=OFF -DSDL_EXAMPLES=OFF \
    -DSDL_INSTALL_DOCS=OFF >"$W/sdl.log" 2>&1 &&
    cmake --build "$W/sdl-build" -j "$JOBS" >>"$W/sdl.log" 2>&1 && cmake --install "$W/sdl-build" >>"$W/sdl.log" 2>&1 ||
    { tail -30 "$W/sdl.log" >&2; exit 1; }
fi

echo "== Foyer ($JOBS jobs)"
export CARGO_TARGET_DIR=$W/target PKG_CONFIG_PATH=$W/sdl/lib/pkgconfig LD_LIBRARY_PATH=$W/sdl/lib
# no path of the building PC in the program
export RUSTFLAGS="--remap-path-prefix=$ROOT=/build --remap-path-prefix=$W=/build --remap-path-prefix=${CARGO_HOME:-$HOME/.cargo}=/cargo"
(cd "$ROOT" && cargo build --release --locked -j "$JOBS" -p lco-ui -p lco-themes -p lco-core -p lco-spotify)
# the setup wizard, in a run of its own so that it changes nothing in how Foyer's programs are built
(cd "$ROOT" && cargo build --release --locked -j "$JOBS" -p lco-setup --features gui)
VERSION=$("$CARGO_TARGET_DIR/release/lutris-console" --version)
VERSION=${VERSION#lutris-console }
# a test build is never packed (its version ends in +e2e)
[[ $VERSION =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]] || { echo "not packed: version '$VERSION'" >&2; exit 1; }

echo "== the image"
A=$W/AppDir; S=$A/usr/share/lutris-console
rm -rf "$A"; mkdir -p "$S"/{themes,helper,scripts,steam-plugin/lutris-console/.millennium}
install -Dm755 -t "$A/usr/bin" "$CARGO_TARGET_DIR"/release/{lutris-console,lco-theme,lco-steam-env}
# the official extension Spotify: used only where the user has it
install -Dm755 -t "$A/usr/lib/lutris-console/spotify" "$CARGO_TARGET_DIR/release/foyer-spotify"
install -Dm755 "$(readlink -f "$W/sdl/lib/libSDL3.so.0")" "$A/usr/lib/libSDL3.so.0"
strip --strip-unneeded "$A/usr/lib/libSDL3.so.0"
# the one library in the image is found by the program itself: a variable would reach the games too
patchelf --set-rpath "\$ORIGIN/../lib" "$A/usr/bin/lutris-console"
cp -rL "$ROOT/nxe" "$S/nxe"
cp -r "$ROOT/themes/lco" "$S/themes/lco"
# the themes that come with the app, beside NXE
cp -r "$ROOT/themes/lumen" "$S/themes/lumen"
cp -r "$ROOT/themes/iris" "$S/themes/iris"
install -Dm644 -t "$S/helper" "$ROOT/helper/lco_lutris_helper.py"
install -Dm644 -t "$S/helper/lco_helper" "$ROOT"/helper/lco_helper/*.py
cp -r "$ROOT"/steam-plugin/lutris-console/{backend,metadata.json,plugin.json} "$S/steam-plugin/lutris-console/"
cp -r "$ROOT/steam-plugin/lutris-console/.millennium/Dist" "$S/steam-plugin/lutris-console/.millennium/"
install -m755 "$ROOT/scripts/install-steam-plugin.sh" "$S/scripts/"
L=$A/usr/share/licenses/foyer
install -Dm644 -t "$L" "$ROOT"/{LICENSE,NOTICE.md,docs/third-party.md,docs/third-party-crates.md,docs/third-party-licences.txt,docs/sources.md}
# the AppImage's own start program (type2-runtime) and what is linked into it
install -Dm644 -t "$L/runtime" "$ROOT"/docs/licences/runtime/*.txt
install -Dm644 "$ROOT/crates/lco-gyro/NOTICE.md" "$L/crates/lco-gyro/NOTICE.md"
install -Dm644 "$W/sdl-src/LICENSE.txt" "$L/SDL3-LICENSE.txt"
D=org.lutrisconsole.Console
install -Dm644 "$ROOT/packaging/$D.desktop" "$A/usr/share/applications/$D.desktop"
install -Dm644 "$ROOT/packaging/$D.svg" "$A/usr/share/icons/hicolor/scalable/apps/$D.svg"
ln -s "usr/share/applications/$D.desktop" "$A/$D.desktop"
ln -s "usr/share/icons/hicolor/scalable/apps/$D.svg" "$A/$D.svg"
ln -s "$D.svg" "$A/.DirIcon"
install -m755 "$ROOT/packaging/appimage/AppRun" "$A/AppRun"
install -m755 "$CARGO_TARGET_DIR/release/foyer-setup" "$A/usr/bin/foyer-setup"
strip --strip-unneeded "$A/usr/bin/foyer-setup"
"$ROOT/packaging/appimage/bundle-gtk.sh" "$A"
WIZ=org.lutrisconsole.Setup
install -Dm644 "$ROOT/packaging/$WIZ.desktop" "$A/usr/share/applications/$WIZ.desktop"
install -Dm644 "$ROOT/packaging/$WIZ.svg" "$A/usr/share/icons/hicolor/scalable/apps/$WIZ.svg"
if [[ -n $PARTS ]]; then
  install -Dm644 -t "$A/usr/share/foyer-setup/packages" "${packages[@]}"
  mkdir -p "$S/components"; cp "$PARTS"/components/* "$S/components/"
  echo "  packages: ${#packages[@]}, parts: $(find "$S/components" -name '*.zip' | wc -l) files"
else
  echo "  NOT in the image: what the wizard installs without a network (no PARTS)"
fi
find "$A" -type d -name __pycache__ -prune -exec rm -r {} +
find "$A" -type d -exec chmod 755 {} +
find "$S" -type f ! -path '*/scripts/*' -exec chmod 644 {} +

echo "== checks"
bash "$ROOT/packaging/check-clean.sh" AppDir "$A" "${words[@]}"
desktop-file-validate "$A/$D.desktop" "$A/usr/share/applications/$WIZ.desktop"
! env -u LD_LIBRARY_PATH ldd "$A/usr/bin/foyer-setup" | grep 'not found' || { echo "foyer-setup misses a library" >&2; exit 1; }
for f in "$A"/usr/bin/* "$A"/usr/lib/*.so* "$A"/usr/lib/foyer-setup/*; do
  # a version marked weak is not asked for by the loader
  need=$(readelf -V "$f" | sed -n 's/.*Name: GLIBC_\([0-9.]*\) *Flags: none.*/\1/p' | sort -uV | tail -1 || true)
  [[ $f == */foyer-setup/* ]] || echo "  $(basename "$f"): glibc $need"
  [[ -n $need ]] || continue
  [[ $(printf '%s\n%s\n' "$need" $OLDEST_GLIBC | sort -V | tail -1) == "$OLDEST_GLIBC" ]] ||
    { echo "$f needs glibc $need, newer than $OLDEST_GLIBC: build on Ubuntu 24.04" >&2; exit 1; }
done
got=$(env -u LD_LIBRARY_PATH "$A/AppRun" --version)
[[ $got == "lutris-console $VERSION" ]] || { echo "the packed program says '$got'" >&2; exit 1; }
[[ $(env -u LD_LIBRARY_PATH "$A/AppRun" --helper-path) == "$S/helper/lco_lutris_helper.py" ]] ||
  { echo "the packed program does not find its files in the image" >&2; exit 1; }

F=$OUT/Foyer-$VERSION-x86_64.AppImage
chmod +x "$DL/appimagetool-$TOOL"; rm -f "$F"
# the tool is an AppImage too: unpacked, because a container has no FUSE
(cd "$W" && env -u LD_LIBRARY_PATH ARCH=x86_64 VERSION="$VERSION" "$DL/appimagetool-$TOOL" --appimage-extract-and-run --no-appstream \
  --runtime-file "$DL/runtime-$RUNTIME" "$A" "$F" >"$W/appimagetool.log" 2>&1) || { tail -20 "$W/appimagetool.log" >&2; exit 1; }
(cd "$OUT" && sha256sum "$(basename "$F")" | tee "$(basename "$F").sha256")
ls -lh "$F" | awk '{print $5, $9}'

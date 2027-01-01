#!/bin/bash
# Builds the packages of this folder on an Arch PC, without root and without touching the system.
#   packaging/arch/build.sh OUT_DIR [PACKAGE...]    (all of them when none is named)
# OUT_DIR gets work/ (kept, so a second build is quick) and the finished packages in pkgs/.
# Everything is built at /build inside a bubblewrap sandbox that sees the rest of the PC read-only and no home folder
# (but for cargo's store of downloaded crates, which it shares, writable, so nothing is downloaded twice),
# so no path or setting of this PC ends up in a package. What a build needs must be installed already; the script names what is missing.
# FOYER_ARIA2_BUILT=DIR: the download engine as ../components/aria2-next.sh built it on Ubuntu 24.04, for every system.
# FOYER_LUTRIS_CLONE, FOYER_RECORDER_CLONE, ... (the name of the package): a local clone of its source; without it the public one is fetched.
set -eu
HERE=$(cd "$(dirname "$0")" && pwd); ROOT=$(cd "$HERE/../.." && pwd)
OUT=$(realpath -m "$1"); shift; [[ $# -gt 0 ]] || set -- foyer-lutris foyer-recorder foyer-aria2 foyer-steamgrid foyer-inputplumber foyer-presentmon foyer-ludusavi foyer-steaminput foyer
mkdir -p "$OUT/work" "$OUT/pkgs" "$OUT/home" "$OUT/cargo/registry"; cp "$HERE/makepkg.conf" "$OUT/"
for p in "$@"; do
  mkdir -p "$OUT/work/$p"; cp "$HERE/$p/"* "$OUT/work/$p/"
  extra=()
  if [[ $p == foyer ]]; then
    v=$(sed -n 's/^pkgver=//p' "$HERE/foyer/PKGBUILD")
    # the working tree as git knows it, without what a program does not need (notes, mock-ups, personal research)
    (cd "$ROOT" && git ls-files -z -co --exclude-standard -- . ':!research' ':!design' ':!PLAN.md' ':!CLAUDE*' ':!*.log' \
      | while IFS= read -r -d '' f; do [[ -e $f || -L $f ]] && printf '%s\0' "$f"; done \
      | tar --null -T - --owner=0 --group=0 --sort=name --transform "s,^,foyer-$v/,S" -czf "$OUT/work/foyer/foyer-$v.tar.gz")
  fi
  if [[ $p == foyer-presentmon ]]; then
    # a working tree too, for its submodules: only what the build reads of them
    v=$(sed -n 's/^pkgver=//p' "$HERE/$p/PKGBUILD"); c=${FOYER_PRESENTMON_CLONE:?names the folder of presentmon-linux to build from}
    (cd "$c" && { git ls-files -z -co --exclude-standard -- . ':!third_party'; git ls-files -z --recurse-submodules -- third_party \
        | grep -zv '^third_party/pyrofling/Granite/'
      # the licences of the Vulkan headers lie beside them
      find third_party/pyrofling/Granite/third_party/{khronos/vulkan-headers/{include,LICENSE.md,LICENSES},stb} -name .git -prune -o -type f -print0; } \
      | tar --null -T - --owner=0 --group=0 --sort=name --transform "s,^,$p-$v/,S" -czf "$OUT/work/$p/$p-$v.tar.gz")
  fi
  if grep -q '^makedepends=(cargo' "$HERE/$p/PKGBUILD"; then
    # rustup keeps its compiler in the home folder, which the sandbox does not have
    [[ $(pacman -Qqo /usr/bin/cargo) != rustup ]] || { echo "the build needs Arch's rust package, not rustup" >&2; exit 1; }
    [[ -d ${CARGO_HOME:-$HOME/.cargo}/registry ]] && extra+=(--bind "${CARGO_HOME:-$HOME/.cargo}/registry" /build/cargo/registry)
  fi
  # foyer-lutris -> FOYER_LUTRIS_CLONE, handed to the build file as FOYER_LUTRIS_GIT
  var=${p^^}; var=${var//-/_}; clone=${var}_CLONE
  [[ $p != foyer-aria2 || -z ${FOYER_ARIA2_BUILT:-} ]] || extra+=(--ro-bind "$(realpath "$FOYER_ARIA2_BUILT")" /build/built --setenv FOYER_ARIA2_BUILT /build/built)
  if [[ $p != foyer && $p != foyer-presentmon && -n ${!clone:-} ]]; then
    common=$(git -C "${!clone}" rev-parse --path-format=absolute --git-common-dir)
    extra+=(--ro-bind "$common" /build/clone.git --setenv "${var}_GIT" file:///build/clone.git)
  fi
  # our own packages may be missing, and what a program only starts when it runs
  missing=$(pacman -T $(bash -c 'source "$1"; echo "${depends[@]}" "${makedepends[@]}"' _ "$HERE/$p/PKGBUILD") | grep -vE '^(foyer|yt-dlp|mpv)' || true)
  [[ -z $missing ]] || { echo "install these first:" $missing >&2; exit 1; }
  bwrap --ro-bind /usr /usr --ro-bind /etc /etc --ro-bind /var/lib/pacman /var/lib/pacman --symlink usr/bin /bin --symlink usr/bin /sbin \
    --symlink usr/lib /lib --symlink usr/lib /lib64 --dev /dev --proc /proc --tmpfs /tmp \
    --ro-bind-try /run/systemd/resolve /run/systemd/resolve --bind "$OUT" /build \
    --unshare-pid --unshare-ipc --die-with-parent --clearenv --setenv PATH /usr/bin --setenv LANG C.UTF-8 \
    --setenv HOME /build/home --setenv CARGO_HOME /build/cargo --setenv PKGDEST /build/pkgs --setenv FOYER_JOBS "${FOYER_JOBS:-8}" \
    --setenv SOURCE_DATE_EPOCH "$(git -C "$ROOT" log -1 --format=%ct)" --chdir "/build/work/$p" "${extra[@]}" \
    makepkg --config /build/makepkg.conf -d -f --noconfirm --skipinteg
done
# Each finished package: makepkg's list of every program of this PC (.BUILDINFO) comes out, then what strangers get is checked
for f in "$OUT/pkgs/"*.pkg.tar.zst; do
  name=${f##*/}; name=${name%.pkg.tar.zst}
  if tar -tf "$f" | grep -x .BUILDINFO >/dev/null; then
    (set -o pipefail; zstd -dcq "$f" | tar --delete -f - .BUILDINFO | zstd -qT0 -19 >"$f.new") && mv "$f.new" "$f"
  fi
  look=$(mktemp -d "$OUT/work/look.XXXXXX")
  tar -xf "$f" -C "$look"
  bash "$HERE/../check-clean.sh" "$name" "$look" "$HOME/" "$ROOT" "$(id -un)" "$(uname -n)" || { rm -rf "$look"; exit 1; }
  rm -rf "$look"
done
ls -l "$OUT/pkgs"

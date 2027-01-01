#!/bin/bash
# Make a release of Foyer: the package and the AppImage a running Foyer updates itself with and their index
# (docs/updates.md), and beside them what else the release holds, with their SHA256SUMS. Nothing is published here; the last
# lines say how that is done.
#   scripts/release.sh --notes FILE [--page FILE] [--appimage FILE] [--packages DIR] [--sources DIR] [--out DIR]
#                      [--url ADDRESS] [--binary PATH] [--pretend]
#   --notes FILE   what is new, in plain text ("- one thing" per line): Foyer shows it in its question and on its page
#   --page FILE    the text of the release's page on GitHub (default: the notes)
#   --appimage FILE   the AppImage of this version (packaging/appimage/build.sh); without it no AppImage is offered this version
#   --packages DIR the Arch packages, and components/, which the AppImage was built with (its PARTS). The recorder of the parts and aria2c
#                  of its package go into the download for home copies, and the AppImage is compared with components/
#   --sources DIR  the source archives of the changed programs (scripts/source-archives.py)
#   --out DIR      where the files go (default target/release-<version>)
#   --url ADDRESS  the folder the package will lie in (default: this version's release on GitHub; "" = beside the index)
#   --binary PATH  a program that is built already, with lco-theme, lco-steam-env and foyer-spotify beside it. Without it one is built in a
#                  room of its own (bubblewrap) that has no home folder, so that no path of this PC gets into it
#   --pretend      for a test: what a real release must not have is named, but does not stop the script
# Without --packages the recorder and aria2c come from $LCO_GSR_BUILD and $LCO_ARIA2_BUILD, as in scripts/install.sh.
set -euo pipefail
ROOT=$(cd "$(dirname "$0")/.." && pwd -P)
PROJECT=https://github.com/OmenDjinn/foyer
NOTES=; PAGE=; APPIMAGE=; PACKAGES=; SOURCES=; OUT=; URL=default; BINARY=; PRETEND=0
val() { [[ $# -ge 2 ]] || { echo "release.sh: $1 needs a value" >&2; exit 2; }; }
while [[ $# -gt 0 ]]; do case $1 in
  --notes) val "$@"; NOTES=$(readlink -f "$2"); shift 2;; --out) val "$@"; OUT=$(readlink -m "$2"); shift 2;;
  --page) val "$@"; PAGE=$(readlink -f "$2"); shift 2;; --appimage) val "$@"; APPIMAGE=$(readlink -f "$2"); shift 2;;
  --packages) val "$@"; PACKAGES=$(readlink -f "$2"); shift 2;;
  --sources) val "$@"; SOURCES=$(readlink -f "$2"); shift 2;; --url) val "$@"; URL=$2; shift 2;; --binary) val "$@"; BINARY=$(readlink -f "$2"); shift 2;;
  --pretend) PRETEND=1; shift;; *) echo "release.sh: unknown option $1" >&2; exit 2;; esac; done
[[ -f $NOTES ]] || { echo "release.sh: --notes FILE says what is new" >&2; exit 2; }
PAGE=${PAGE:-$NOTES}
[[ -f $PAGE ]] || { echo "release.sh: no such file: $PAGE" >&2; exit 2; }
[[ -z $APPIMAGE || -f $APPIMAGE ]] || { echo "release.sh: no such file: $APPIMAGE" >&2; exit 2; }
ARCH=$ROOT/packaging/arch
# the changed programs: the name of the source archive, and the package it is built from
# (the official extensions are releases of their own, with their own sources: docs/components.md)
PROGRAMS=(aria2-next:aria2 gpu-screen-recorder:recorder inputplumber:inputplumber lutris:lutris lutris-steamgrid:steamgrid
  steaminput-shim:steaminput)
# what is in the AppImage as a part and has no package: its archive holds the list of the files it is made of
PARTS=(mpv yt-dlp)
packages=()
if [[ -n $PACKAGES ]]; then
  for p in "${PROGRAMS[@]}"; do
    p=${p#*:}
    v=$(sed -n 's/^pkgver=//p;s/^pkgrel=/-/p' "$ARCH/foyer-$p/PKGBUILD" | tr -d '\n')
    a=("$PACKAGES/foyer-$p"-[0-9]*.pkg.tar.zst)
    [[ ${#a[@]} == 1 && -f ${a[0]} && ${a[0]##*/} == "foyer-$p-$v"-* ]] ||
      { echo "release.sh: foyer-$p $v is not the one package of that name in $PACKAGES" >&2; exit 2; }
    packages+=("${a[0]}")
  done
fi
archives=()
if [[ -n $SOURCES ]]; then
  for p in "${PROGRAMS[@]}"; do
    n=${p%:*}; p=${p#*:}
    a=("$SOURCES/foyer-source-$n"-[0-9]*.tar.gz)
    [[ ${#a[@]} == 1 && -f ${a[0]} ]] || { echo "release.sh: not one source archive of $n in $SOURCES" >&2; exit 2; }
    # it names the commit and holds the build file: with another build file than today's it is of another package
    of=PKGBUILD now=$ARCH/foyer-$p/PKGBUILD
    top=${a[0]##*/}; top=${top%.tar.gz}
    tar -xzOf "${a[0]}" "$top/foyer-packaging/$of" 2>/dev/null | cmp -s - "$now" ||
      { echo "release.sh: ${a[0]##*/} is older than $of: make it again (scripts/source-archives.py)" >&2; exit 2; }
    archives+=("${a[0]}")
  done
  for n in "${PARTS[@]}"; do
    v=$(python3 -I -c 'import json, sys; print(json.load(open(sys.argv[1]))["version"].rsplit("-", 1)[0])' "$ROOT/packaging/components/$n.json")
    a=$SOURCES/foyer-source-$n-$v.tar.gz; top=${a##*/}; top=${top%.tar.gz}
    [[ -f $a ]] || { echo "release.sh: the source archive of $n $v is not in $SOURCES" >&2; exit 2; }
    tar -xzOf "$a" "$top/foyer-packaging/$n.sources" 2>/dev/null | cmp -s - "$ROOT/packaging/components/$n.sources" ||
      { echo "release.sh: ${a##*/} is older than $n.sources: make it again (scripts/source-archives.py)" >&2; exit 2; }
    archives+=("$a")
  done
fi
command -v readelf > /dev/null || { echo "release.sh: readelf is needed (binutils)" >&2; exit 1; }
# something a real release must not have
wrong() { if [[ $PRETEND == 1 ]]; then echo "not for publishing: $1" >&2; else echo "release.sh: $1" >&2; exit 1; fi; }

# the licence asks for the source of exactly this program
if ! changes=$(git -C "$ROOT" status --porcelain 2>/dev/null); then wrong "this is no git checkout"
elif [[ -n $changes ]]; then wrong "there are changes that are not committed"; fi

if [[ -z $BINARY ]]; then
  CARGO=${CARGO_HOME:-$HOME/.cargo}; RUSTUP=${RUSTUP_HOME:-$HOME/.rustup}
  (cd "$ROOT" && cargo fetch --locked --quiet)
  mkdir -p "$ROOT/target/publish"
  room=(--unshare-all --die-with-parent --clearenv --ro-bind /usr /usr --symlink usr/bin /bin --symlink usr/bin /sbin
    --symlink usr/lib /lib --symlink usr/lib /lib64 --ro-bind /etc /etc --proc /proc --dev /dev --tmpfs /tmp
    --tmpfs /build --dir /build/home --bind "$ROOT" /build/foyer --bind "$CARGO" /build/cargo
    --setenv HOME /build/home --setenv CARGO_HOME /build/cargo --setenv PATH /build/cargo/bin:/usr/bin --setenv LANG C.UTF-8)
  [[ -d $RUSTUP ]] && room+=(--ro-bind "$RUSTUP" /build/rustup --setenv RUSTUP_HOME /build/rustup)
  # the skia crate downloads a ready-made part while it is built: the one an earlier build of this version of it has here is
  # taken instead, and without one the room gets the network for it
  SKIA=; ver=$(sed -n '/^name = "skia-bindings"$/{n;s/^version = "\(.*\)"$/\1/p}' "$ROOT/Cargo.lock")
  while IFS= read -r tag; do [[ $(<"$tag") != "$ver" ]] || SKIA=$(dirname "$tag"); done \
    < <(find "$ROOT"/target/{release,bench/release}/build -path '*skia-bindings*/out/skia/tag.txt' 2>/dev/null)
  if [[ -n $SKIA ]]; then
    PART=target/publish/skia-binaries-$(<"$SKIA/key.txt").tar.gz
    [[ -f $ROOT/$PART ]] || { tar -C "$SKIA" --exclude=./skia-binaries --transform 's#^\.#skia-binaries#' -czf "$ROOT/$PART.new" . &&
      mv "$ROOT/$PART.new" "$ROOT/$PART"; }
    room+=(--setenv SKIA_BINARIES_URL "file:///build/foyer/target/publish/skia-binaries-{key}.tar.gz")
  else room+=(--share-net --ro-bind-try /run/systemd/resolve /run/systemd/resolve); fi
  nice -n 15 bwrap "${room[@]}" --chdir /build/foyer cargo build --release --locked --offline --target-dir target/publish \
    -p lco-ui -p lco-themes -p lco-core -p lco-parts -p lco-spotify -j "${JOBS:-4}"
  BINARY=$ROOT/target/publish/release/lutris-console
fi
TOOL=$ROOT/target/release/lco-release
(cd "$ROOT" && cargo build --release --locked --quiet -p lco-update -p lco-parts --bin lco-release --bin foyer-parts -j "${JOBS:-4}")
export FOYER_PARTS=$ROOT/target/release/foyer-parts # it writes which versions the recorder and aria2c are; beside a built program it may be missing

SAYS=$("$BINARY" --version); VERSION=${SAYS#lutris-console }
[[ $VERSION =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]] || { echo "release.sh: \"$SAYS\" is not a version to publish" >&2; exit 1; }
# what is out there already: the last tag, and 0.1.0, which was installed by hand
LAST=$({ git -C "$ROOT" tag -l 'v[0-9]*' 2>/dev/null || true; echo v0.1.0; } | sed 's/^v//' | sort -V | tail -1)
[[ $VERSION != "$LAST" && $(printf '%s\n' "$LAST" "$VERSION" | sort -V | tail -1) == "$VERSION" ]] ||
  wrong "$VERSION is not newer than $LAST (raise it in Cargo.toml, then: cargo update --workspace)"
[[ $URL == default ]] && URL=$PROJECT/releases/download/v$VERSION
OUT=${OUT:-$ROOT/target/release-$VERSION}

# install it into a home of its own and take what the manifest lists: the same files install.sh gives a PC
mkdir -p "$ROOT/target"
WORK=$(mktemp -d "$ROOT/target/release-work.XXXXXX")
trap 'rm -rf --one-file-system -- "$WORK"' EXIT
mkdir -p "$WORK/home" "$WORK/tree"
if [[ -n $PACKAGES ]]; then
  mkdir "$WORK/parts"
  for f in "${packages[@]}"; do
    case ${f##*/} in foyer-aria2-*) tar -xf "$f" -C "$WORK/parts";; esac
  done
  # the one that runs on every distribution, as in the AppImage: the package for Arch uses the ffmpeg of the system
  unzip -q "$PACKAGES"/components/foyer-recorder-*-x86_64.zip -d "$WORK/parts/recorder"
  # what is written about the two has to be about these
  for part in recorder:recorder aria2:downloads; do
    is=$(tar -xOf "$(printf '%s\n' "${packages[@]}" | grep "/foyer-${part%:*}-")" .PKGINFO | sed -n 's/^pkgver = //p')
    grep -qF "\"version\": \"$is\"" "$ROOT/packaging/components/${part#*:}.json" ||
      { echo "release.sh: foyer-${part%:*} is $is, packaging/components/${part#*:}.json says another version" >&2; exit 1; }
  done
  export LCO_GSR_BUILD=$WORK/parts/recorder/tree/bin/gpu-screen-recorder
  export LCO_ARIA2_BUILD=$WORK/parts/usr/lib/lutris-console/aria2c/aria2c
fi
env -u XDG_CONFIG_HOME HOME="$WORK/home" XDG_DATA_HOME="$WORK/home/.local/share" \
  "$ROOT/scripts/install.sh" --binary "$BINARY" > "$WORK/install.log" 2>&1 || { cat "$WORK/install.log" >&2; exit 1; }
while IFS= read -r line; do
  rel=${line:66}; rel=${rel#"$WORK/home/.local/"}
  [[ $rel != /* ]] || { echo "release.sh: $rel is not below ~/.local" >&2; exit 1; }
  mkdir -p "$WORK/tree/$(dirname "$rel")"; cp -p "$WORK/home/.local/$rel" "$WORK/tree/$rel"
done < "$WORK/home/.local/share/lutris-console/manifest"
# with the list that says which versions of their own the recorder and aria2c are (docs/components.md)
for f in lib/lutris-console/gsr/gpu-screen-recorder lib/lutris-console/aria2c/aria2c lib/lutris-console/spotify/foyer-spotify bin/lco-steam-env \
  share/lutris-console/shipped-components/components.json; do
  [[ -f $WORK/tree/$f ]] || { grep -i 'warning\|note' "$WORK/install.log" >&2; echo "release.sh: $f is missing" >&2; exit 1; }
done

# every program has to start on any x86-64 PC. GNU ld writes down what the system files it links with were built for, and
# elsewhere the loader refuses the program: then link it with lld (docs/updates.md, "Making a release")
for f in "$WORK"/tree/bin/* "$WORK"/tree/lib/lutris-console/*/*; do
  if readelf -nW "$f" 2>/dev/null | grep -q 'ISA needed:.*x86-64-v[2-9]'; then
    wrong "${f#"$WORK/tree/"} does not start on every x86-64 processor: link it with lld"
  fi
done

# nothing of this PC or of the person who builds: the home folder, the source folder and the address in git
words=("$HOME/" "$ROOT" /tmp/claude-)
mail=$(git -C "$ROOT" config user.email || true); [[ -n $mail ]] && words+=("$mail")
mapfile -t told < <(cd "$WORK/tree" && grep -rlaF "${words[@]/#/-e}" . | sed 's#^\./##' | sort)
[[ ${#told[@]} == 0 ]] || wrong "paths of this PC are in ${told[*]}"
if grep -qaF "${words[@]/#/-e}" "$NOTES" "$PAGE"; then wrong "paths of this PC are in the notes"; fi
# and what every package and image is asked, with the login and the name of this PC
said=$(bash "$ROOT/packaging/check-clean.sh" "the package" "$WORK/tree" "$(id -un)" "$(uname -n)" 2>&1) || wrong "$said"

# the AppImage, before the index that names it. Unpacked to be asked, so that it also works without FUSE
image=()
if [[ -n $APPIMAGE ]]; then
  name=Foyer-$VERSION-x86_64.AppImage
  mkdir -p "$OUT"
  [[ $APPIMAGE -ef $OUT/$name ]] || cp "$APPIMAGE" "$OUT/$name"
  chmod 755 "$OUT/$name"
  says=$(env -u APPDIR -u APPIMAGE HOME="$WORK/home" "$OUT/$name" --appimage-extract-and-run --version) || says=
  [[ $says == "lutris-console $VERSION" ]] ||
    { rm -f "$OUT/$name"; echo "release.sh: $APPIMAGE is not version $VERSION (it says '$says')" >&2; exit 1; }
  if [[ -n $PACKAGES ]]; then
    mkdir "$WORK/image"
    (cd "$WORK/image" && "$OUT/$name" --appimage-extract 'usr/share/lutris-console/components/*' > /dev/null)
    diff -rq "$PACKAGES/components" "$WORK/image/squashfs-root/usr/share/lutris-console/components" >&2 ||
      { rm -f "$OUT/$name"; echo "release.sh: $APPIMAGE was not built with $PACKAGES/components" >&2; exit 1; }
  fi
  image=(--image "$OUT/$name")
else echo "note: no --appimage: the release is only for home copies that update themselves" >&2; fi

# the licence texts of what is in the package, for whoever opens it by hand
mkdir -p "$WORK/licences/lco-gyro"
cp "$ROOT/docs/third-party-licences.txt" "$WORK/licences/"
cp -r "$ROOT/docs/licences/aria2" "$ROOT/docs/licences/recorder" "$WORK/licences/"
cp "$ROOT/crates/lco-gyro/NOTICE.md" "$WORK/licences/lco-gyro/"
# the recorder of the parts has ffmpeg and more inside, and their texts beside it
[[ ! -d $WORK/parts/recorder/tree/licences ]] || cp -r "$WORK/parts/recorder/tree/licences/." "$WORK/licences/recorder/"
"$TOOL" pack --tree "$WORK/tree" --out "$OUT" --notes "$NOTES" --url "$URL" --with "$ROOT/LICENSE" --with "$ROOT/NOTICE.md" \
  --with "$ROOT/docs/third-party.md" --with "$ROOT/docs/third-party-crates.md" --with "$ROOT/docs/sources.md" \
  --with "$WORK/licences" "${image[@]}" > /dev/null
"$TOOL" check "$OUT"

files=(latest.json "Foyer-$VERSION-x86_64.zip")
[[ -z $APPIMAGE ]] || files+=("$name")
# into the output folder: FILE...
take() {
  local f
  for f; do
    [[ $f -ef $OUT/${f##*/} ]] || cp "$f" "$OUT/${f##*/}"
    files+=("${f##*/}")
  done
}
if [[ -n $SOURCES ]]; then take "${archives[@]}"
else echo "note: no --sources: the licences ask for the source of the changed programs beside the files" >&2; fi
(cd "$OUT" && sha256sum -- "${files[@]}" > SHA256SUMS)
files+=(SHA256SUMS)
echo
echo "made: $OUT"
if [[ $PRETEND == 1 ]]; then
  echo "This is a pretend release. To try it: update_from = \"$OUT\" in the config.toml of a test copy."
else
  REPO=${PROJECT#https://github.com/}
  upload=; for f in "${files[@]}"; do upload+=" \"$OUT/$f\""; done
  cat <<END
Nothing is published yet. In the checkout of the public repository, and only there, in this order:
  git push origin main
  git tag v$VERSION && git push origin v$VERSION
  gh release create v$VERSION --repo $REPO --verify-tag --draft --title "Foyer $VERSION" --notes-file "$PAGE"$upload
Read the draft on GitHub. This publishes it, and every Foyer that looks for updates then offers it:
  gh release edit v$VERSION --repo $REPO --draft=false
To take it back: gh release delete v$VERSION --repo $REPO (or mark it a pre-release); no Foyer is offered it then, and while there is no other release its look fails.
Copies already downloaded or updated keep it: only a higher version moves them, and the permission of the GPL cannot be taken back.
END
fi

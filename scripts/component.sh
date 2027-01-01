#!/bin/bash
# Makes a version of one of Foyer's parts, the ones that are updated without a new Foyer (docs/components.md has the whole way).
# It never publishes anything: what it makes lies in a folder, and `publish` only prints the commands.
#
#   scripts/component.sh pack ID PACKAGE... [--out DIR] [--url URL]
#       the package of a version, out of the Arch package of the same build (packaging/arch/build.sh), and its entry for the list.
#       For scskiller PACKAGE is the image that packaging/appimage/scskiller-image.sh made. For steam-addon it is its folder,
#       steam-plugin/lutris-console, and for a theme its folder too: themes/lumen, themes/iris, nxe/nxe;
#       for lutris-base, the recorder and the controllers the folder that packaging/components/ID.sh made, in an Ubuntu 24.04: it runs
#       on every distribution;
#       for the web browser crates/lco-web/browser; for the game details the program that "program lco-details" made;
#       its sheet is taken from beside it or from crates/lco-details;
#       for spotify the one that "program lco-spotify" made.
#       Several: the same version built for systems with other libraries, the one most people need first.
#       What stands in packaging/components/ID.json is written by hand: version, notes, needs. URL: the folder it will lie in,
#       without it: beside the list, as for a try on this PC
#   scripts/component.sh list ENTRY LIST --key SECRET [--test]
#       puts the entry into the plain list LIST (made when it is missing), raises its number and signs it: components.list, or
#       components-test.list with --test, beside it. A version that is in the list cannot be changed, except with --test
#   scripts/component.sh sign LIST SECRET
#       signs a list that was made elsewhere: components.list beside it. It changes nothing in the list and shows what is in it
#   scripts/component.sh block ID VERSION WHY LIST --key SECRET [--foyer VERSION] [--test]
#       calls a version back: no Foyer uses it from the next look on
#   scripts/component.sh publish ID VERSION OUT LIST [--alone]
#       checks what was made, writes the notes of its page beside it and prints the commands that publish it. The source archive
#       that the list names has to lie in OUT as well (source-archives.py OUT ID). With --alone the list stays out: for several
#       versions at once, because a list must not go out before every file it names (publish-list LIST comes last)
#   scripts/component.sh publish-list LIST
#       prints the command that publishes the list alone
#   scripts/component.sh image DIR ENTRY...
#       puts versions that were packed into the folder DIR, for the AppImage: a new PC installs them without a network. The same
#       files are published, so a Foyer that knows the list takes them for what they are
#   scripts/component.sh program CRATE
#       builds a program of this repository to be given to others: nothing of this PC is in it. Prints where it is
#   scripts/component.sh key FILE
#       a new key: the secret half goes into FILE, the public half is printed
#   scripts/component.sh upstream
#       what the projects our parts come from have released since
set -euo pipefail
ROOT=$(cd "$(dirname "$0")/.." && pwd)
SHEETS=${COMPONENT_SHEETS:-$ROOT/packaging/components}
die() { echo "component.sh: $*" >&2; exit 1; }
tool() {
  local t=${FOYER_PARTS:-$ROOT/target/release/foyer-parts}
  [[ -x $t ]] || (cd "$ROOT" && cargo build --release --locked --quiet -p lco-parts --bin foyer-parts -j "${JOBS:-4}") >&2
  "$t" "$@"
}
theme_says() { sed -n "s/^$2 = \"\(.*\)\"$/\1/p" "$1/theme.toml" | head -1; }
# a word that Foyer and a part must both have, out of Foyer's own source
rust_word() { sed -n "s/^pub const $1: &str = \"\(.*\)\";$/\1/p" "$ROOT/crates/lco-base/src/parts.rs" | grep . || die "no $1 in parts.rs"; }
say() { python3 -I -c 'import json,sys; print(json.load(open(sys.argv[1]))[sys.argv[2]])' "$1" "$2"; }

# umu, which starts Proton (GPL-3.0): the file of its makers, with its licences. UMU: that archive, when it was fetched before
UMU_VERSION=1.4.4 UMU_SHA=eb590691841f7fad3fc3ad8fd5db4ccb87849fe7948e62b28ece7a4ee48cc851
umu() {
  local to=$1 at=${UMU:-$ROOT/target/umu-launcher-$UMU_VERSION-zipapp.tar} d
  [[ -f $at ]] || { mkdir -p "$(dirname "$at")"; curl -fsSLo "$at" "https://github.com/Open-Wine-Components/umu-launcher/releases/download/$UMU_VERSION/umu-launcher-$UMU_VERSION-zipapp.tar"; }
  echo "$UMU_SHA  $at" | sha256sum -c --quiet || die "$at is not the umu $UMU_VERSION that was looked at"
  d=$(mktemp -d); tar xf "$at" -C "$d"; mkdir -p "$to/tools" "$to/licences/umu"
  { printf '%s\n' '#!/bin/sh' 'exec "$(dirname "$(readlink -f "$0")")/../bin/python3" "$0" "$@"'; tail -n +2 "$d/umu/umu-run"; } >"$to/tools/umu-run"
  chmod 755 "$to/tools/umu-run"
  python3 -I - "$d/umu/umu-run" "$to/licences/umu" <<'P'
import os, sys, zipfile
z = zipfile.ZipFile(sys.argv[1]); n = [x for x in z.namelist() if x.rsplit("/", 1)[-1].startswith("LICENSE")]
assert len(n) >= 5, n
for x in n: open(os.path.join(sys.argv[2], x.split("/")[0].split("-")[0] + ".txt"), "wb").write(z.read(x))
P
  rm -rf --one-file-system -- "${d:?}"
}

# the files of a part, from the Arch package of the same build: FROM (unpacked) TO
tree_of() {
  local id=$1 from=$2 to=$3 lic
  case $id in
    recorder)
      install -Dm755 -t "$to/bin" "$from/usr/lib/lutris-console/gsr/gpu-screen-recorder"
      # what only root can put in its place (crates/lco-parts/src/helper.sh)
      install -Dm755 -t "$to/system" "$from/usr/lib/lutris-console/gsr/gsr-kms-server"
      install -Dm644 -t "$to/system" "$from/usr/lib/modprobe.d/foyer-recorder-nvidia.conf"
      lic=foyer-recorder;;
    downloads)
      install -Dm755 -t "$to/bin" "$from/usr/lib/lutris-console/aria2c/aria2c"
      lic=foyer-aria2;;
    presentmon)
      # without its own window, which Foyer does not use and which needs KDE's libraries
      install -Dm755 -t "$to/bin" "$from/usr/bin/presentmon"
      install -Dm644 -t "$to/lib" "$from/usr/lib/libVkLayer_presentmon.so"
      install -Dm644 -t "$to/share/vulkan/implicit_layer.d" "$from/usr/share/vulkan/implicit_layer.d/VkLayer_presentmon.json"
      lic=foyer-presentmon;;
    lutris)
      # Python compiles it by itself, for its own version
      install -Dm755 -t "$to/bin" "$from/usr/bin/lutris"
      mkdir -p "$to/lib" "$to/share" "$to/helper"
      cp -r "$from/usr/lib/lutris" "$to/lib/"
      cp -r "$from/usr/share/lutris" "$from/usr/share/locale" "$to/share/"
      # the picture of its window, for a system without a Lutris of its own
      mkdir -p "$to/share/icons/hicolor"
      (cd "$from/usr/share/icons/hicolor" && find . -name 'net.lutris.Lutris.*' -exec cp --parents -t "$to/share/icons/hicolor" {} +)
      # Foyer's helper imports this Lutris: the two always go together
      cp -r "$ROOT/helper/lco_lutris_helper.py" "$ROOT/helper/lco_helper" "$to/helper/"
      find "$to" -name __pycache__ -prune -exec rm -r {} +
      # its words lie beside it, not in the system's folder
      sed -i '/^LOCALE_DIR = "\/usr\/share\/locale"$/c\import os\nLOCALE_DIR = os.path.normpath(os.path.join(os.path.dirname(__file__), "../../../share/locale"))' \
        "$to/lib/lutris/lutris/optional_settings.py"
      grep -q 'os.path.dirname(__file__)' "$to/lib/lutris/lutris/optional_settings.py" || die "optional_settings.py of Lutris is another one now"
      # a library, settings and a name on the bus of its own: crates/lco-base/src/parts.rs has the same words (docs/components.md)
      [[ -f $to/lib/lutris/lutris/build_profile.py ]] || die "this Lutris cannot keep its things apart from the system's"
      printf '\n# Where this Lutris keeps everything, apart from that of the system\nPROFILE_DIR = "%s"\nPROFILE_APP_ID = "%s"\nPROFILE_NAME = "Lutris (Foyer)"\nPROFILE_THEME = "dark"\n' \
        "$(rust_word OWN_LUTRIS)" "$(rust_word OWN_LUTRIS_NAME)" >>"$to/lib/lutris/lutris/optional_settings.py"
      # it runs on the Python of the part "lutris-base" and starts Proton with its own umu. A shell reads the first lines of both and hands
      # the file to that Python, for which they are a text in quotes, or something before the zip
      install -m755 "$SHEETS/lutris/python3" "$to/bin/python3"
      [[ $(head -1 "$from/usr/bin/lutris") == '#!/usr/bin/env python3' ]] || die "the starter of Lutris is another one now"
      { cat "$SHEETS/lutris/head"; tail -n +2 "$from/usr/bin/lutris"; } >"$to/bin/lutris"
      umu "$to"
      lic=foyer-lutris;;
    pictures)
      cp -r "$from/usr/lib/lutris-steamgrid/." "$to/"
      find "$to" -name __pycache__ -prune -exec rm -r {} +
      lic=foyer-steamgrid;;
    controllers)
      install -Dm755 -t "$to/bin" "$from/usr/bin/inputplumber"
      mkdir -p "$to/share"; cp -r "$from/usr/share/inputplumber" "$to/share/"
      # what its unit says beside the program: the installed one may be older (crates/lco-parts/src/root.sh)
      units=$from/usr/lib/systemd/system
      { printf 'ExecStartPost=\nExecStopPost=\n'
        sed -n '/^\[Service\]/,/^\[Install\]/p' "$units/inputplumber.service" | grep -vE '^(\[|Type=|BusName=|ExecStart=|Environment=)'
        grep '^ExecStartPost=' "$units/inputplumber.service.d/foyer-manage.conf"; } >"$to/service.conf"
      # and what it needs of a system without our package, where root.sh puts it: the folders of the administrator, never the
      # distribution's own
      s=$to/system; mkdir -p "$s"/etc/{systemd,dbus-1,polkit-1} "$s/usr/local/share"
      cp -r "$units" "$s/etc/systemd/"; cp -r "$from/usr/lib/udev" "$from/usr/lib/modules-load.d" "$s/etc/"
      cp -r "$from/usr/share/dbus-1/system.d" "$s/etc/dbus-1/"; cp -r "$from"/usr/share/polkit-1/{actions,rules.d} "$s/etc/polkit-1/"
      install -m644 "$SHEETS/controllers-sudo.rules" "$s/etc/polkit-1/rules.d/org.shadowblip.InputPlumber-sudo.rules"
      cp -r "$from/usr/share/wireplumber" "$s/usr/local/share/"
      left=$(cd "$from/usr" && find . -type f ! -path './bin/inputplumber' ! -path './share/inputplumber/*' ! -path './share/licenses/*' ! -path './lib/systemd/system/*' \
        ! -path './lib/udev/*' ! -path './lib/modules-load.d/*' ! -path './share/dbus-1/system*' ! -path './share/polkit-1/*' ! -path './share/wireplumber/*')
      [[ -z $left ]] || die "InputPlumber has files for the system that are not packed: $left"
      lic=foyer-inputplumber;;
    steaminput)
      install -Dm755 -t "$to/bin" "$from/usr/bin/steaminput-shim"
      mkdir -p "$to/share"; cp -r "$from/usr/share/steaminput-shim" "$to/share/"
      lic=foyer-steaminput;;
    ludusavi)
      install -Dm755 -t "$to/bin" "$from/usr/bin/ludusavi-smartsync"
      install -Dm644 -t "$to/share/applications" "$from/usr/share/applications/org.lutrisconsole.Ludusavi.desktop"
      install -Dm644 -t "$to/share/icons" "$from/usr/share/icons/hicolor/scalable/apps/org.lutrisconsole.Ludusavi.svg"
      lic=foyer-ludusavi;;
    scskiller)
      install -Dm755 -t "$to/bin" "$from/SCSKiller-x86_64.AppImage"
      # its own updater would replace our build with its makers'
      [[ -s $from/squashfs-root/usr/bin/.scskiller-package ]] || die "this image updates itself: make it with packaging/appimage/scskiller-image.sh"
      bash "$ROOT/packaging/check-clean.sh" SCSKiller "$from/squashfs-root" "$(id -un)" "$(uname -n)" >&2 || die "it is not clean"
      mkdir -p "$to/licences" && cp -r "$from"/squashfs-root/usr/bin/{LICENSE,LICENSE-EXCEPTION.txt,THIRD-PARTY-NOTICES.md,notices} "$to/licences/"
      return;;
    steam-addon)
      mkdir -p "$to/plugin/.millennium" "$to/licences"
      cp "$from"/{plugin.json,metadata.json} "$to/plugin/"; cp -r "$from/backend" "$to/plugin/"; cp -r "$from/.millennium/Dist" "$to/plugin/.millennium/"
      cp "$ROOT/LICENSE" "$to/licences/"
      return;;
    nxe|lumen|iris)
      mkdir -p "$to/$id" "$to/licences"; cp -r "$from/." "$to/$id/"; cp "$ROOT/LICENSE" "$to/licences/"
      [[ "theme $(theme_says "$from" api)" == "$(python3 -I -c 'import json,sys; print(json.load(open(sys.argv[1]))["needs"]["api"])' "$SHEETS/$id.json")" ]] \
        || die "theme.toml and $SHEETS/$id.json name another Theme API"
      return;;
    lutris-base|mpv|yt-dlp)
      cp -r "$from/." "$to/"
      return;;
    details)
      install -Dm755 -t "$to/bin" "$from/foyer-details"; install -m644 -t "$to" "$from/details.json"
      mkdir -p "$to/licences"; cp "$ROOT/LICENSE" "$to/licences/"
      return;;
    spotify)
      install -Dm755 -t "$to/bin" "$from/foyer-spotify"
      mkdir -p "$to/licences"; cp "$ROOT/LICENSE" "$to/licences/"
      return;;
    browser)
      mkdir -p "$to/browser" "$to/licences"; cp -r "$from/." "$to/browser/"; cp "$ROOT/LICENSE" "$to/licences/"
      return;;
    *) die "how $id is packed is not written down yet (tree_of)";;
  esac
  mkdir -p "$to/licences" && cp -r "$from/usr/share/licenses/$lic/." "$to/licences/"
}

# every program has to start on any x86-64 PC, and nothing of this PC may be in it (as scripts/release.sh asks)
clean() {
  local tree=$1 f words mail told
  while IFS= read -r -d '' f; do
    if readelf -nW "$f" 2>/dev/null | grep -q 'ISA needed:.*x86-64-v[2-9]'; then
      die "${f#"$tree/"} does not start on every x86-64 processor: link it with lld"
    fi
  done < <(find "$tree" -type f \( -perm -u+x -o -name '*.so*' \) -print0)
  words=("$HOME/" "$ROOT")
  mail=$(git -C "$ROOT" config user.email || true); [[ -n $mail ]] && words+=("$mail")
  told=$(grep -rlaF "${words[@]/#/-e}" "$tree" || true)
  [[ -z $told ]] || die "paths of this PC are in $told"
  bash "$ROOT/packaging/check-clean.sh" "the package" "$tree" "$(id -un)" "$(uname -n)" >&2 || die "it is not clean"
}

pack() {
  local id=${1:-} package sheet_of packages=() trees=() out='' url='' is n; shift || die "pack ID PACKAGE"
  while [[ $# -gt 0 ]]; do case $1 in --out) out=$2; shift 2;; --url) url=$2; shift 2;; -*) die "unknown option $1";; *) packages+=("$1"); shift;; esac; done
  [[ ${#packages[@]} -gt 0 ]] || die "pack ID PACKAGE"
  local sheet=$SHEETS/$id.json
  [[ -f $sheet ]] || die "there is no $sheet"
  local version; version=$(say "$sheet" version)
  out=${out:-$ROOT/target/components/$id-$version}
  WORK=$(mktemp -d); trap 'rm -rf --one-file-system -- "$WORK"' EXIT
  for package in "${packages[@]}"; do
    [[ -f $package || -f $package/plugin.json || -f $package/theme.toml || -f $package/browser.json || -f $package/VERSION ]] || die "there is no $package"
    n=${#trees[@]}; mkdir "$WORK/package$n" "$WORK/tree$n"
    # the package says which version it is: the sheet must not claim another
    if [[ -f $package/theme.toml ]]; then
      cp -r "$package/." "$WORK/package$n/"
      is=$(theme_says "$package" version)
    elif [[ -f $package/browser.json ]]; then
      cp -r "$package/." "$WORK/package$n/"
      is=$(say "$package/browser.json" version)
    elif [[ ${package##*/} == foyer-details ]]; then
      sheet_of=$(dirname "$package")/details.json; [[ -f $sheet_of ]] || sheet_of=$ROOT/crates/lco-details/details.json
      install -m755 "$package" "$WORK/package$n/foyer-details"; cp "$sheet_of" "$WORK/package$n/details.json"
      is=$(say "$sheet_of" version)
    elif [[ ${package##*/} == foyer-spotify ]]; then
      install -m755 "$package" "$WORK/package$n/"; is=$("$package" --version); is=${is#foyer-spotify }
    elif [[ -f $package/VERSION && -d $package/usr ]]; then
      cp -r "$package/usr" "$WORK/package$n/"
      is=$(<"$package/VERSION")-${version##*-}
    elif [[ -f $package/VERSION ]]; then
      cp -r "$package/." "$WORK/package$n/"
      is=$(<"$package/VERSION")
    elif [[ -d $package ]]; then
      cp -r "$package/." "$WORK/package$n/"
      is=$(say "$package/plugin.json" version)-${version##*-}
    elif [[ $package == *.AppImage ]]; then
      install -m755 "$package" "$WORK/package$n/SCSKiller-x86_64.AppImage"
      (cd "$WORK/package$n" && ./SCSKiller-x86_64.AppImage --appimage-extract >/dev/null)
      is=$("$WORK/package$n/SCSKiller-x86_64.AppImage" --cli --version)-${version##*-}
    else
      bsdtar -xf "$package" -C "$WORK/package$n"
      is=$(sed -n 's/^pkgver = //p' "$WORK/package$n/.PKGINFO")
    fi
    [[ $is == "$version" || $is == "$version"-* ]] || die "$package is $is, $sheet says $version"
    tree_of "$id" "$WORK/package$n" "$WORK/tree$n"
    clean "$WORK/tree$n"
    trees+=("$WORK/tree$n")
  done
  tool pack "$sheet" "$out" "${url:--}" "${trees[@]}"
}

signed() { local l=$1 test=$2; [[ $test == 1 ]] && echo "$(dirname "$l")/components-test.list" || echo "$(dirname "$l")/components.list"; }

list() {
  local entry=${1:-} list=${2:-} key='' test=0; shift 2 || die "list ENTRY LIST --key SECRET"
  while [[ $# -gt 0 ]]; do case $1 in --key) key=$2; shift 2;; --test) test=1; shift;; *) die "unknown option $1";; esac; done
  [[ -f $key ]] || die "--key SECRET is needed: the secret half of the key"
  local again=(); [[ $test == 1 ]] && again=(--again)
  cp "$list" "$list.before" 2>/dev/null || true
  tool add "$list" "$entry" "${again[@]}"
  tool sign "$list" "$key" "$(signed "$list" "$test")"
  echo "signed: $(signed "$list" "$test")"
}

# for a list that somebody else put together, with a made-up key: the owner signs it in one go, and sees what it names
sign() {
  local list=${1:-} key=${2:-}
  [[ -f $list ]] || die "sign LIST SECRET"
  [[ -f $key ]] || die "$key is missing: the secret half of the key"
  python3 -I -c 'import json,sys
for k, v in sorted(json.load(open(sys.argv[1]))["components"].items()): print(f"  {k:12} " + ", ".join(r["version"] for r in v["releases"]))' "$list"
  tool sign "$list" "$key" "$(signed "$list" 0)"
  echo "signed: $(signed "$list" 0)"
}

block() {
  local id=${1:-} version=${2:-} why=${3:-} list=${4:-} key='' foyer='' test=0; shift 4 || die "block ID VERSION WHY LIST --key SECRET"
  while [[ $# -gt 0 ]]; do case $1 in --key) key=$2; shift 2;; --foyer) foyer=$2; shift 2;; --test) test=1; shift;; *) die "unknown option $1";; esac; done
  [[ -f $key ]] || die "--key SECRET is needed: the secret half of the key"
  tool block "$list" "$id" "$version" "$why" ${foyer:+"$foyer"}
  tool sign "$list" "$key" "$(signed "$list" "$test")"
  echo "signed: $(signed "$list" "$test")"
}

publish() {
  local id=$1 version=$2 out=$3 list=$4 alone=${5:-} repo=OmenDjinn/foyer-components tag
  [[ -z $alone || $alone == --alone ]] || die "what is $alone?"
  tag=$id-$version
  [[ $id == presentmon ]] && { repo=OmenDjinn/presentmon-linux; tag=v$version; }
  local signed files; signed=$(dirname "$list")/components.list
  [[ -f $signed ]] || die "$signed is missing"
  # the list names each file with its checksum, and the address it is asked for at; and where the source of this version is
  files=$(python3 -I - "$list" "$id" "$version" "$out" "https://github.com/$repo/releases/download/$tag/" <<'P'
import hashlib, json, os, sys
at, id, version, out, url = sys.argv[1:]
part = json.load(open(at))["components"].get(id, {"releases": []})
r = next((r for r in part["releases"] if r["version"] == version), None)
if not r: sys.exit(f"{at} has no {id} {version}")
for p in r["builds"]:
    name = os.path.basename(p["url"])
    zip = os.path.join(out, name)
    if not os.path.isfile(zip): sys.exit(f"{zip} is missing")
    if p["sha256"] != hashlib.sha256(open(zip, "rb").read()).hexdigest(): sys.exit(f"{zip} is not the file the list names")
    if p["url"] != url + name: sys.exit(f"the list looks for it at {p['url']}, not at {url}: pack it with --url {url}")
    print(f"'{zip}'", end=" ")
if r["source"].startswith(url):
    source = os.path.join(out, os.path.basename(r["source"]))
    if not os.path.isfile(source): sys.exit(f"{source} is missing, and the list leads to it: scripts/source-archives.py {out} {id}")
    print(f"'{source}'", end=" ")
foyer = r["needs"].get("foyer", "")
with open(os.path.join(out, f"{id}-{version}.txt"), "w") as f:
    f.write(r["notes"].rstrip() + "\n\n" + (f"Works with Foyer {foyer} and newer. " if foyer else "") + "Foyer updates it under Settings, "
            + ("Extensions" if part["section"] == "extension" else "Updates") + f".\nSource: {r['source']}\n")
P
)
  echo "# read docs/components.md, \"Publishing\", first. Nothing below was run:"
  [[ $files == *-source.tar.gz* || $id == presentmon ]] ||
    echo "# its source is the public repository of Foyer: push the commit it was made from first"
  if [[ $id == presentmon ]]; then
    echo "gh release upload $tag --repo $repo ${files% }"
    [[ -n $alone ]] || publish_list "$list"
  elif [[ -n $alone ]]; then
    echo "gh release create $tag --repo $repo --latest=false --title '$(say "$SHEETS/$id.json" name) $version' --notes-file '$out/$id-$version.txt' ${files% }"
  else
    echo "gh release create $tag --repo $repo --latest --title '$(say "$SHEETS/$id.json" name) $version' --notes-file '$out/$id-$version.txt' ${files% } '$signed'"
  fi
}

publish_list() {
  local signed; signed=$(dirname "${1:?publish-list LIST}")/components.list
  [[ -f $signed ]] || die "$signed is missing"
  echo "gh release create list-\$(date +%Y%m%d%H%M) --repo OmenDjinn/foyer-components --latest --title 'List' --notes 'The list of versions.' '$signed'"
}

image() {
  local dir=${1:-} entry zip; shift || die "image DIR ENTRY..."
  [[ $# -gt 0 ]] || die "image DIR ENTRY..."
  mkdir -p "$dir"
  for entry; do
    [[ -f $entry ]] || die "there is no $entry"
    while IFS= read -r zip; do
      [[ -f $(dirname "$entry")/$zip ]] || die "$zip is not beside $entry"
      install -m644 "$(dirname "$entry")/$zip" "$dir/$zip"
    done < <(python3 -I -c 'import json,sys
for r in json.load(open(sys.argv[1]))[1]["releases"]:
    for b in r["builds"]: print(b["url"].rsplit("/", 1)[-1])' "$entry")
    tool add "$dir/components.json" "$entry"
  done
}

program() {
  local crate=${1:-} dir=${COMPONENT_TARGET:-$ROOT/target/components/build} f need oldest
  [[ -f $ROOT/crates/$crate/Cargo.toml ]] || die "there is no crate $crate"
  oldest=$(sed -n 's/^glibc_needed=//p' "$ROOT/packaging/appimage/AppRun")
  (cd "$ROOT" && RUSTFLAGS="-C link-arg=-fuse-ld=lld --remap-path-prefix=$ROOT=/build --remap-path-prefix=${CARGO_HOME:-$HOME/.cargo}=/cargo" \
    nice -n 15 cargo build --release --locked --quiet -p "$crate" --bins --target-dir "$dir" -j "${JOBS:-4}") >&2
  while IFS= read -r f; do
    # what the AppImage asks for, with the versions that a program can do without (marked weak) left out
    need=$(readelf -V "$f" | sed -n 's/.*Name: GLIBC_\([0-9.]*\) *Flags: none.*/\1/p' | sort -uV | tail -1)
    [[ $(printf '%s\n' "$need" "$oldest" | sort -V | tail -1) == "$oldest" ]] || echo "note: ${f##*/} needs glibc $need, the AppImage only $oldest: build it on Ubuntu 24.04 as well" >&2
    echo "$f"
  done < <(find "$dir/release" -maxdepth 1 -type f -perm -u+x -name 'foyer-*')
}

# the newest tag of a git address that looks like a version: 1.2.3, v1.2.3 or release-1.2.3
newest() { git ls-remote --tags --refs "$1" 2>/dev/null | sed -nE 's#.*refs/tags/(v|release-)?([0-9]+(\.[0-9]+)+)$#\2#p' | sort -V | tail -1; }
upstream() {
  local id url have new
  while read -r id url have; do
    new=$(newest "$url" || true)
    if [[ -z $new ]]; then echo "$id: no answer from $url"
    elif [[ $(printf '%s\n' "$have" "$new" | sort -V | tail -1) == "$have" ]]; then echo "$id: $have is the newest"
    else echo "$id: $new is out, ours is based on $have  ($url)"; fi
  done < "$SHEETS/upstream"
}

case ${1:-} in
  pack|list|sign|block|publish|image|program) c=$1; shift; "$c" "$@";;
  publish-list) publish_list "${2:-}";;
  key) [[ -d $(dirname "${2:?key FILE}") ]] || mkdir -p -m 700 "$(dirname "$2")"; tool key "$2";;
  upstream) upstream;;
  *) sed -n '2,/^set -/p' "$0" | sed '$d; s/^# \{0,1\}//'; exit 2;;
esac

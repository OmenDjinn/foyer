#!/bin/bash
# Puts the part "yt-dlp" together: the program as its makers publish it, a QuickJS that reads the player of YouTube for it, and the starter.
# Run it on Ubuntu 24.04, as mpv.sh:
#   yt-dlp.sh OUT      OUT gets the tree of the part, VERSION, and OUT.sources: what it was made of
# CACHE: a folder with files that were fetched before (yt-dlp.sources)
# A new version: its address and checksum in yt-dlp.sources, "version" in yt-dlp.json. SPDX-License-Identifier: GPL-3.0-only
set -euo pipefail
HERE=$(cd "$(dirname "$0")" && pwd -P); NEWEST=2.38 # as glibc_needed in packaging/appimage/AppRun
O=$(realpath -m "${1:?usage: yt-dlp.sh OUT}"); [[ ! -e $O ]] || { echo "yt-dlp.sh: $O is there already" >&2; exit 1; }
W=$(mktemp -d); trap 'rm -rf --one-file-system -- "${W:?}"' EXIT
A=${CACHE:-$W/files}; mkdir -p "$A" "$O"/{bin,lib,licences} "$O.sources"
declare -A at
while read -r f url sum; do
  [[ $f == \#* || -z $f ]] && continue
  [[ -f $A/$f ]] || { curl -fsSL --retry 3 -o "$A/$f.part" "$url"; mv "$A/$f.part" "$A/$f"; }
  echo "$sum  $A/$f" | sha256sum -c --quiet - || { echo "yt-dlp.sh: $f is another file now" >&2; exit 1; }
  cp "$A/$f" "$O.sources/"
  [[ $f != *.pyz ]] || { program=$A/$f; version=${f#yt-dlp-}; version=${version%.pyz}; continue; }
  n=${f%.tar.*}; n=${n%.tgz}; n=${n%%-[0-9]*}; at[$n]=$W/$n; mkdir "${at[$n]}"; tar xf "$A/$f" -C "${at[$n]}" --strip-components=1
done <"$HERE/yt-dlp.sources"

(cd "${at[quickjs]}" && make -j"${JOBS:-8}" qjs CONFIG_LTO=y) >"$W/log" 2>&1 || { tail -n 30 "$W/log" >&2; exit 1; }
install -Dm755 "${at[quickjs]}/qjs" "$O/bin/qjs"; strip --strip-all "$O/bin/qjs"
install -m644 "$program" "$O/lib/yt-dlp"; install -m755 "$HERE/yt-dlp/yt-dlp" "$O/bin/yt-dlp"
for n in "${!at[@]}"; do install -Dm644 -t "$O/licences/$n" "${at[$n]}"/LICENSE*; done
(cd "$O.sources" && ls) | sed 's/\.\(tar\..*\|tgz\|pyz\)$//' | sort -u >"$O/licences/versions.txt"
v=$(python3 -I -c 'import json,sys; print(json.load(open(sys.argv[1]))["version"])' "$HERE/yt-dlp.json"); echo "$v" >"$O/VERSION"
[[ ${v%-*} == "$version" ]] || { echo "yt-dlp.sh: the sheet says $v, the program is $version" >&2; exit 1; }

need=$(readelf -V "$O/bin/qjs" | sed -n 's/.*Name: GLIBC_\([0-9.]*\) *Flags: none.*/\1/p' | sort -uV | tail -1)
[[ $(printf '%s\n%s\n' "$need" "$NEWEST" | sort -V | tail -1) == "$NEWEST" ]] || { echo "yt-dlp.sh: qjs needs glibc $need" >&2; exit 1; }
[[ $("$O/bin/qjs" -e 'console.log(6*7)') == 42 ]] || { echo "yt-dlp.sh: qjs does not count" >&2; exit 1; }
[[ $("$O/bin/yt-dlp" --version) == "$version" ]] || { echo "yt-dlp.sh: it does not start" >&2; exit 1; }
echo "  yt-dlp $version, $(du -sh "$O" | cut -f1), glibc $need"

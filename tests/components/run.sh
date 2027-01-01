#!/bin/bash
# The proof that each part is updated on its own (docs/components.md): the real program of Foyer, real packages, a list signed with a key
# made for this run, and a home of its own. Foyer is not built again, and no step touches another part. Nothing of this PC's
# Foyer is read or written, and nothing is fetched from the network.
#   tests/components/run.sh BINARY PACKAGE... [--record]
# BINARY: lutris-console. PACKAGE: Arch packages of packaging/arch/build.sh, in any order: two versions of foyer-recorder, one or two of
# foyer-presentmon, and one or two of foyer-aria2. With one version of it the next one is made up here, the same program with a few bytes
# at its end; with two (aria2 1.37 and aria2-next) the older one came with Foyer. foyer-ludusavi, foyer-lutris,
# foyer-steamgrid, foyer-steaminput and SCSKiller-x86_64.AppImage may be among them, and are treated likewise. foyer-lutris needs the entry of
# the part it runs on beside it (lutris-base-VERSION.json, with its file in the same folder). So do the folders mpv and yt-dlp, as
# packaging/components/mpv.sh and yt-dlp.sh leave them. The controller service
# needs a system of its own: service.sh. --record: also records two seconds of the screen
set -euo pipefail
ROOT=$(cd "$(dirname "$0")/../.." && pwd)
RECORD=0; a=(); for x; do [[ $x == --record ]] && RECORD=1 || a+=("$(realpath "$x")"); done
[[ ${#a[@]} -ge 5 ]] || { sed -n '2,9p' "$0"; exit 2; }
BIN=${a[0]}
sheet_version() { python3 -I -c 'import json,sys; print(json.load(open(sys.argv[1]))["version"])' "$1"; }
version_of() {
  case $1 in
    */foyer-spotify) "$1" --version | sed 's/.* //';;
    */foyer-details) sheet_version "${1%/*}/details.json";;
    */next.[2-9].*) local x=${1##*/next.}; x=$(sheet_version "$ROOT/packaging/components/${x#*.}.json"); echo "${x%-*}-$(d=${1##*/next.}; echo "${d%%.*}")";;
    */mpv | */yt-dlp) sheet_version "$ROOT/packaging/components/${1##*/}.json";;
    */web-*) sheet_version "$1/browser.json";;
    */look-*) sed -n 's/^version = "\(.*\)"$/\1/p' "$1/theme.toml";;
    */plugin-*) echo "$(sed -n 's/.*"version": "\([^"]*\)".*/\1/p' "$1/plugin.json")-1";;
    */next.*.AppImage) echo "$("$1" --cli --version)-2";;
    *.AppImage) echo "$("$1" --cli --version)-1";;
    *) bsdtar -xOf "$1" .PKGINFO | sed -n 's/^pkgver = //p';;
  esac
}
# the packages of this name, the oldest first
of() { for x in "${a[@]:1}"; do [[ ${x##*/} != "$1"-* ]] || echo "$(version_of "$x") $x"; done | sort -sV -k1,1 | cut -d' ' -f2-; }
mapfile -t R < <(of foyer-recorder); mapfile -t P < <(of foyer-presentmon); mapfile -t A < <(of foyer-aria2)
L=$(of foyer-ludusavi) LU=$(of foyer-lutris) PI=$(of foyer-steamgrid) SI=$(of foyer-steaminput)
S=; for x in "${a[@]:1}"; do [[ ${x##*/} != SCSKiller-x86_64.AppImage ]] || S=$x; done
[[ ${#R[@]} == 2 && ${#P[@]} -ge 1 && ${#A[@]} -ge 1 ]] || { sed -n '5,8p' "$0"; exit 2; }
B=; for x in "${a[@]:1}"; do [[ ${x##*/} != lutris-base-*.json ]] || B=$x; done
M=; Y=; for x in "${a[@]:1}"; do [[ ${x##*/} != mpv ]] || M=$x; [[ ${x##*/} != yt-dlp ]] || Y=$x; done
[[ -z $Y || ( -n $M && -n $LU ) ]] || { echo "yt-dlp needs the folder mpv, and foyer-lutris" >&2; exit 2; }
[[ -z $LU || -n $B ]] || { echo "foyer-lutris needs lutris-base-VERSION.json" >&2; exit 2; }
R1=${R[0]} R2=${R[1]} P1=${P[0]} P2=${P[1]:-}
T=$(mktemp -d); trap 'rm -rf --one-file-system -- "$T"' EXIT
H=$T/home D=$T/home/.local/share C=$T/home/.local/share/lutris-console/components
mkdir -p "$H/.config/lutris-console" "$T/web" "$T/lists"; cp -r "$ROOT/packaging/components" "$T/sheets"
n=0 bad=0
ok() { n=$((n + 1)); if eval "$2"; then echo "ok   $1"; else bad=$((bad + 1)); echo "FAIL $1"; echo "     $out"; fi; }
foyer() { out=$(env -i HOME="$H" PATH=/usr/bin LANG=C.UTF-8 "$BIN" --components "$@" 2>&1) && rc=0 || rc=$?; }
# everything in the folder of a part: its files, their contents and its link. What Python compiles for itself when one runs is no change
state() { [[ -d $C/$1 ]] && (cd "$C/$1" && { find . -type f ! -path '*/__pycache__/*' -exec sha256sum {} + | sort -k2; readlink current || true; }) | sha256sum || echo none; }
# the same of all parts but this one
others() { local d; for d in "$C"/*/; do [[ -d $d ]] || continue; d=$(basename "$d"); [[ $d == "$1" || $d == download ]] || echo "$d $(state "$d")"; done; }
used() { readlink "$C/$1/current" 2>/dev/null | sed 's#.*/##' || true; }

# what the developer does: a sheet, a package and an entry for each version
export FOYER_PARTS=${FOYER_PARTS:-$(dirname "$BIN")/foyer-parts}
KEY=$T/secret; PUB=$("$ROOT/scripts/component.sh" key "$KEY")
make() { # ID PACKAGE...
  local v id=$1; shift; v=$(version_of "$1"); [[ $id == presentmon ]] && v=${v%-*}
  python3 -I - "$ROOT/packaging/components/$id.json" "$T/sheets/$id.json" "$v" <<'P'
import json, sys
d = json.load(open(sys.argv[1])); d["source"] = d["source"].replace(d["version"], sys.argv[3]); d["version"] = sys.argv[3]; d["notes"] = f"- The changes of {sys.argv[3]}."
json.dump(d, open(sys.argv[2], "w"))
P
  COMPONENT_SHEETS=$T/sheets "$ROOT/scripts/component.sh" pack "$id" "$@" --out "$T/web" >/dev/null 2>"$T/err" || { cat "$T/err" >&2; exit 1; }
  echo "$v"
}
# the next release of the package with another program, for a part that has one real version
next() { # PACKAGE OUT FILE
  local d v; d=$(mktemp -d "$T/next.XXXX"); bsdtar -xf "$1" -C "$d"; v=$(version_of "$1")
  printf 'the next one' >>"$d/$3"; sed -i "s/^pkgver = .*/pkgver = ${v%-*}-$((${v##*-} + 1))/" "$d/.PKGINFO"
  mkdir -p "$2"; (cd "$d" && bsdtar -cf "$2/${1##*/}" .PKGINFO usr); echo "$2/${1##*/}"
}
publish() { "$ROOT/scripts/component.sh" list "$T/web/$1-$2.json" "$T/web/components.json" --key "$KEY" >/dev/null; }

# a PC with an installed Foyer that brought the older recorder, and aria2
LIB=$H/.local/lib/lutris-console
brings() { # ID PACKAGE FILE
  mkdir -p "$T/x" "$LIB/$(dirname "$3")" "$D/lutris-console/shipped-components"
  bsdtar -xf "$2" -C "$T/x"; cp "$T/x/usr/lib/lutris-console/$3" "$LIB/$3"
  sed "s/\"version\": \"[^\"]*\"/\"version\": \"$(version_of "$2")\"/" "$ROOT/packaging/components/$1.json" >"$T/sheets/old.json"
  "$FOYER_PARTS" shipped "$D/lutris-console/shipped-components/components.json" "$T/sheets/old.json" "$LIB/$3"
}
r1=$(version_of "$R1"); brings recorder "$R1" gsr/gpu-screen-recorder
d1=$(version_of "${A[0]}"); brings downloads "${A[0]}" aria2c/aria2c
printf 'component_from = "%s"\ncomponent_key = "%s"\n' "$T/web" "$PUB" >"$H/.config/lutris-console/config.toml"
before=$(sha256sum "$BIN")

foyer check recorder; ok "a fresh install, no network, nothing published: the recorder $r1 that came with Foyer works" '[[ $rc == 0 && $out == *Ready* ]]'
foyer check downloads; ok "and so does the download engine $d1" '[[ $rc == 0 && $out == *Ready* ]]'
foyer list; ok "PresentMon is known although it is not there" '[[ $out == *presentmon*"Not installed"* ]]'

r2=$(make recorder "$R2"); publish recorder "$r2"
p1=$(make presentmon "$P1"); publish presentmon "$p1"
if [[ ${#A[@]} == 2 ]]; then next=${A[1]}; else next=$(next "${A[0]}" "$T/next" usr/lib/lutris-console/aria2c/aria2c); fi
d2=$(make downloads "$next"); publish downloads "$d2"
foyer look; foyer list
ok "the three new versions are seen" '[[ $out == *"new: $r2"* && $out == *"new: $d2"* && $out == *"new: $p1"* ]]'

s=$(others recorder); foyer update recorder
ok "the recorder is updated: $r1 to $r2" '[[ $rc == 0 && $(used recorder) == "$r2" ]]'
ok "no other part was touched by it" '[[ $(others recorder) == "$s" ]]'
foyer check recorder; ok "it is the right one, complete, and starts" '[[ $rc == 0 && $out == *Ready* ]]'

# the download engine, with a download under way
dd if=/dev/urandom of="$T/file" bs=1M count=6 status=none
engine() { python3 -I "$ROOT/tests/components/aria2.py" "$@"; }
python3 -I -u -m http.server --bind 127.0.0.1 --directory "$T" 0 >"$T/server" 2>&1 & server=$!
for _ in $(seq 50); do port=$(sed -n 's/.*port \([0-9]*\).*/\1/p' "$T/server"); [[ -z $port ]] || break; sleep 0.1; done
engine "$LIB/aria2c/aria2c" "http://127.0.0.1:$port/file" "$T/got1" 1M >"$T/old" 2>&1 & old=$!
for _ in $(seq 50); do [[ ! -s $T/got1/file ]] || break; sleep 0.1; done
s=$(others downloads); foyer update downloads
ok "the download engine is updated: $d1 to $d2, while $d1 downloads" '[[ $rc == 0 && $(used downloads) == "$d2" ]] && kill -0 $old'
foyer list; ok "it is said that the old one still runs" '[[ $out == *downloads*"The old one still runs"* ]]'
wait $old && rc=0 || rc=$?; out=$(cat "$T/old")
ok "that download was not interrupted, and is whole" '[[ $rc == 0 ]] && cmp -s "$T/file" "$T/got1/file"'
ok "no other part was touched by it" '[[ $(others downloads) == "$s" ]]'
foyer check downloads; ok "it is the right one, complete, and starts" '[[ $rc == 0 && $out == *Ready* ]]'
out=$(engine "$C/downloads/current/tree/bin/aria2c" "http://127.0.0.1:$port/file" "$T/got2" 0 2>&1) && rc=0 || rc=$?
ok "the updated engine downloads the way Foyer asks it to" '[[ $rc == 0 ]] && cmp -s "$T/file" "$T/got2/file"'
{ kill $server; wait $server; } 2>/dev/null || true
foyer back downloads; ok "and taken back to the $d1 of Foyer" '[[ $rc == 0 && -z $(used downloads) ]]'
foyer install downloads; ok "and forward again" '[[ $(used downloads) == "$d2" ]]'

s=$(others presentmon); foyer install presentmon
ok "PresentMon $p1 is installed" '[[ $rc == 0 && $(used presentmon) == "$p1" ]]'
ok "no other part was touched by it" '[[ $(others presentmon) == "$s" ]]'
foyer check presentmon; ok "it is the right one, complete, and starts" '[[ $rc == 0 && $out == *Ready* ]]'
if command -v vulkaninfo >/dev/null; then
  said=$(env HOME="$H" XDG_DATA_HOME="$D" PRESENTMON_LAYER=1 VK_LOADER_DEBUG=layer timeout 20 vulkaninfo --summary 2>&1 || true)
  ok "Vulkan loads its layer from there" '[[ $said == *"$C/presentmon/current/tree/lib/libVkLayer_presentmon.so"* ]]'
fi

if [[ -n $P2 ]]; then
  p2=$(make presentmon "$P2"); publish presentmon "$p2"
  s=$(others presentmon); foyer look; foyer update presentmon
  ok "PresentMon is updated: $p1 to $p2" '[[ $rc == 0 && $(used presentmon) == "$p2" ]]'
  ok "no other part was touched by it" '[[ $(others presentmon) == "$s" ]]'
  foyer back presentmon; ok "and taken back to $p1" '[[ $rc == 0 && $(used presentmon) == "$p1" ]]'
fi

s=$(others recorder); foyer back recorder
ok "the recorder goes back to the $r1 of Foyer" '[[ $rc == 0 && -z $(used recorder) ]]'
ok "no other part was touched by it" '[[ $(others recorder) == "$s" ]]'
foyer install recorder; ok "and forward again" '[[ $(used recorder) == "$r2" ]]'

f=$C/recorder/versions/$r2/tree/bin/gpu-screen-recorder; chmod u+w "$f"; printf x >>"$f"
foyer check recorder; ok "a changed file is found" '[[ $rc != 0 && $out == *Damaged* ]]'
foyer install recorder; foyer check recorder; ok "and repaired" '[[ $rc == 0 && $out == *Ready* ]]'

# what the developer reads before a release: the file is the one the list names, at the address it will have
said=$("$ROOT/scripts/component.sh" publish recorder "$r2" "$T/web" "$T/web/components.json" 2>&1 || true)
ok "a package without its address is not let out" '[[ $said == *"--url https://github.com/OmenDjinn/foyer-components/releases/download/recorder-$r2/"* && $said != *"gh release"* ]]'
mkdir "$T/pub"; env COMPONENT_SHEETS="$T/sheets" "$ROOT/scripts/component.sh" pack recorder "$R2" --out "$T/pub" \
  --url "https://github.com/OmenDjinn/foyer-components/releases/download/recorder-$r2" >/dev/null 2>&1
"$ROOT/scripts/component.sh" list "$T/pub/recorder-$r2.json" "$T/pub/components.json" --key "$KEY" >/dev/null
said=$("$ROOT/scripts/component.sh" publish recorder "$r2" "$T/pub" "$T/pub/components.json" 2>&1 || true)
ok "nor one whose source is not beside it" '[[ $said == *"recorder-$r2-source.tar.gz is missing"* && $said != *"gh release"* ]]'
touch "$T/pub/recorder-$r2-source.tar.gz"
said=$("$ROOT/scripts/component.sh" publish recorder "$r2" "$T/pub" "$T/pub/components.json" 2>&1 || true)
ok "with it the commands are printed, and nothing is run" '[[ $said == *"Nothing below was run"*"gh release create recorder-$r2 "* ]]'

mv "$T/web" "$T/away"; foyer look
ok "without a network: a sentence, and everything still works" '[[ $rc != 0 && -n $out ]]'
for x in recorder downloads presentmon; do foyer check $x; ok "($x checked)" '[[ $rc == 0 && $out == *Ready* ]]'; done
mv "$T/away" "$T/web"

cp "$T/web/components.list" "$T/good"; "$ROOT/scripts/component.sh" key "$T/new/other" >/dev/null; mv "$T/new/other" "$T/other"
"$FOYER_PARTS" sign "$T/web/components.json" "$T/other" "$T/web/components.list"
foyer look; ok "a list signed with another key is refused" '[[ $rc != 0 ]]'; cp "$T/good" "$T/web/components.list"

if [[ $RECORD == 1 ]]; then
  timeout --preserve-status -s INT 3 "$C/recorder/current/tree/bin/gpu-screen-recorder" -w screen -f 60 -c mp4 -k hevc -o "$T/clip.mp4" >"$T/gsr" 2>&1 || true
  out=$(tail -5 "$T/gsr"); ok "the updated recorder records the screen" '[[ $(ffprobe -v error -count_packets -select_streams v -show_entries stream=nb_read_packets -of csv=p=0 "$T/clip.mp4") -gt 30 ]]'
fi

s=$(others presentmon); foyer remove presentmon
ok "PresentMon is removed, with what pointed to it" '[[ $rc == 0 && -z $(used presentmon) && ! -e $D/vulkan/implicit_layer.d/VkLayer_presentmon.json ]]'
ok "no other part was touched by it" '[[ $(others presentmon) == "$s" ]]'
if [[ -n $S ]]; then
  k1=$(make scskiller "$S"); publish scskiller "$k1"
  s=$(others scskiller); foyer look; foyer install scskiller
  ok "SCSKiller $k1 is installed" '[[ $rc == 0 && $(used scskiller) == "$k1" ]]'
  foyer check scskiller; ok "it is the right one, complete, and starts" '[[ $rc == 0 && $out == *Ready* ]]'
  # it writes itself into the menu when its window opens
  menu=$D/applications/com.BlueHeisenberg.SCSKiller.desktop; mkdir -p "$D/applications"
  at=$C/scskiller/versions/$k1/tree/bin/SCSKiller-x86_64.AppImage
  printf 'Exec="%s"\nTryExec=%s\nX-SCSKiller-AppImage=true\n' "$at" "$at" >"$menu"
  mkdir "$T/next.scsk"; { cat "$S"; printf 'the next one'; } >"$T/next.scsk/SCSKiller.AppImage"; chmod +x "$T/next.scsk/SCSKiller.AppImage"
  k2=$(make scskiller "$T/next.scsk/SCSKiller.AppImage"); publish scskiller "$k2"
  foyer look; foyer update scskiller
  ok "SCSKiller is updated: $k1 to $k2" '[[ $rc == 0 && $(used scskiller) == "$k2" ]]'
  ok "its entry in the menu starts the new one" '[[ $(grep -c "versions/$k2/" "$menu") == 2 ]]'
  foyer back scskiller; ok "and taken back to $k1" '[[ $rc == 0 && $(used scskiller) == "$k1" ]]'
  ok "no other part was touched by it" '[[ $(others scskiller) == "$s" ]]'
  foyer remove scskiller
  ok "SCSKiller is removed, with its entry in the menu" '[[ $rc == 0 && ! -d $C/scskiller && ! -e $menu ]]'
fi
if [[ -n $L ]]; then
  l1=$(make ludusavi "$L"); publish ludusavi "$l1"
  s=$(others ludusavi); foyer look; foyer install ludusavi
  ok "Ludusavi $l1 is installed" '[[ $rc == 0 && $(used ludusavi) == "$l1" ]]'
  foyer check ludusavi; ok "it is the right one, complete, and starts" '[[ $rc == 0 && $out == *Ready* ]]'
  menu=$D/applications/org.lutrisconsole.Ludusavi.desktop
  ok "its window is in the menu" '[[ $(grep -c "$C/ludusavi/current/tree/" "$menu") == 3 ]]'
  # what Foyer asks of it: a game with a save, backed up and put back
  save() { env -i HOME="$H" PATH=/usr/bin LANG=C.UTF-8 "$C/ludusavi/current/tree/bin/ludusavi-smartsync" --no-manifest-update "$@"; }
  mkdir -p "$H/saves" "$H/.config/ludusavi"; echo one >"$H/saves/slot1"
  printf 'manifest:\n  enable: false\nbackup:\n  path: %s/backups\nrestore:\n  path: %s/backups\ncustomGames:\n  - name: A game\n    files: [%s/saves]\n    registry: []\n' "$H" "$H" "$H" >"$H/.config/ludusavi/config.yaml"
  out=$(save backup --force --api "A game" 2>&1) || true; echo two >"$H/saves/slot1"
  l2=$(make ludusavi "$(next "$L" "$T/next.ludusavi" usr/bin/ludusavi-smartsync)"); publish ludusavi "$l2"
  foyer look; foyer update ludusavi
  ok "Ludusavi is updated: $l1 to $l2" '[[ $rc == 0 && $(used ludusavi) == "$l2" ]]'
  out=$(save restore --force --api "A game" 2>&1) || true
  ok "it puts back the save that the version before had backed up" '[[ $(cat "$H/saves/slot1") == one ]]'
  foyer back ludusavi; ok "and taken back to $l1" '[[ $rc == 0 && $(used ludusavi) == "$l1" ]]'
  ok "no other part was touched by it" '[[ $(others ludusavi) == "$s" ]]'
  foyer remove ludusavi
  ok "Ludusavi is removed with its entry in the menu; the backups and its settings stay" '[[ $rc == 0 && ! -d $C/ludusavi && ! -e $menu && -d $H/backups && -f $H/.config/ludusavi/config.yaml ]]'
fi
if [[ -n $LU ]]; then
  # Lutris with a small game, on a screen nobody sees, without a network: what it wrote into the library stays
  J=$T/play LUTRIS=$C/lutris/current/tree/bin/lutris; mkdir -p "$J" "$H/run"; chmod 700 "$H/run"
  cat >"$J/play.sh" <<S
#!/bin/bash
timeout 40 "$LUTRIS" --list-games >"$J/list" 2>"$J/err" || exit
[[ -e $J/there ]] || python3 -I "$J/add.py" && touch "$J/there"
timeout 40 "$LUTRIS" lutris:rungameid/1 >>"$J/err" 2>&1
S
  cat >"$J/add.py" <<P
import os, sqlite3
d = "$D/lutris-console/lutris"
c = sqlite3.connect(d + "/pga.db")
c.execute("insert into games(name,slug,runner,directory,installed,configpath) values('A game','a-game','linux','$J',1,'a-game-1')")
c.commit()
os.makedirs(d + "/games", exist_ok=True)
open(d + "/games/a-game-1.yml", "w").write("game:\n  exe: $J/game.sh\nsystem: {}\nlinux: {}\n")
P
  printf '#!/bin/sh\necho played >>%s/played\nsleep 2\n' "$J" >"$J/game.sh"; chmod +x "$J"/*.sh
  play() {
    timeout 120 unshare -cn env -i HOME="$H" PATH=/usr/bin LANG=C.UTF-8 XDG_RUNTIME_DIR="$H/run" dbus-run-session -- \
      kwin_wayland --virtual --no-lockscreen --no-global-shortcuts --socket w-parts --exit-with-session "$J/play.sh" >"$J/kwin" 2>&1 || true
    out=$(tail -n 5 "$J/err"); played=$(wc -l 2>/dev/null <"$J/played" || echo 0)
  }
  cp "$B" "${B%/*}/foyer-$(basename "$B" .json)-x86_64.zip" "$T/web/"; "$ROOT/scripts/component.sh" list "$T/web/${B##*/}" "$T/web/components.json" --key "$KEY" >/dev/null
  foyer look; foyer install lutris-base; ok "what Lutris runs on is installed" '[[ $rc == 0 && -n $(used lutris-base) ]]'
  u1=$(make lutris "$LU"); publish lutris "$u1"
  s=$(others lutris); foyer look; foyer install lutris
  ok "Lutris $u1 is installed" '[[ $rc == 0 && $(used lutris) == "$u1" ]]'
  foyer check lutris; ok "it is the right one, complete, starts, and its helper uses it" '[[ $rc == 0 && $out == *Ready* ]]'
  helper=$(env -i HOME="$H" PATH=/usr/bin "$BIN" --helper-path)
  ok "Foyer uses the helper that came with it" '[[ $helper == "$C/lutris/current/tree/helper/lco_lutris_helper.py" ]]'
  hidden=0; [[ -n $(command -v kwin_wayland) && -n $(command -v dbus-run-session) ]] && hidden=1
  [[ $hidden == 0 ]] || { play; ok "it starts a game" '[[ $played == 1 ]]'; }
  u2=$(make lutris "$(next "$LU" "$T/next.lutris" usr/share/licenses/foyer-lutris/LICENSE)"); publish lutris "$u2"
  foyer look; foyer update lutris
  ok "Lutris is updated: $u1 to $u2" '[[ $rc == 0 && $(used lutris) == "$u2" ]]'
  ok "with a copy of the library from before" '[[ $hidden == 0 || -s $C/lutris/settings/$u1 ]]'
  [[ $hidden == 0 ]] || { play; ok "the new one starts the same game" '[[ $played == 2 ]]'; }
  foyer back lutris; ok "and taken back to $u1" '[[ $rc == 0 && $(used lutris) == "$u1" ]]'
  [[ $hidden == 0 ]] || { play; ok "which starts it too" '[[ $played == 3 ]]'; }
  foyer check lutris; ok "the files it compiled for itself are no damage" '[[ $rc == 0 && $out == *Ready* ]]'
  ok "no other part was touched by it" '[[ $(others lutris) == "$s" ]]'
  foyer remove lutris; ok "Lutris cannot be removed" '[[ $rc != 0 && $(used lutris) == "$u1" ]]'
fi
if [[ -n $M ]]; then
  # a film of three seconds, to play and to fetch
  mkdir "$T/films"; ffmpeg -nostdin -v error -f lavfi -i testsrc2=s=320x180:r=30:d=3 -f lavfi -i sine=d=3 -c:v libx264 -pix_fmt yuv420p -c:a aac -movflags +faststart "$T/films/a.mp4"
  play_film() { # says what Foyer read in the picture, and where its libmpv is from
    rm -f "$T"/ld.*; out=$(env -i HOME="$H" PATH=/usr/bin LD_DEBUG=files LD_DEBUG_OUTPUT="$T/ld" timeout 30 "$BIN" --fpv --selftest "$T/films/a.mp4" 2>&1 | tail -n 1) || true
    from=$(cat "$T"/ld.* | grep 'calling init: .*libmpv') || true
  }
  m1=$(make mpv "$M"); publish mpv "$m1"
  s=$(others mpv); foyer look; foyer install mpv
  ok "mpv $m1 is installed, with ffmpeg" '[[ $rc == 0 && $(used mpv) == "$m1" ]]'
  foyer check mpv; ok "it is the right one, complete, and starts" '[[ $rc == 0 && $out == *Ready* ]]'
  play_film; ok "Foyer plays a film with it" '[[ $out == "mean "* && $from == *"$C/mpv/"* ]]'
  cp -r "$M" "$T/next.2.mpv"; echo "${m1%-*}-2" >"$T/next.2.mpv/VERSION"; cp -r "$M" "$T/next.3.mpv"; echo "${m1%-*}-3" >"$T/next.3.mpv/VERSION"; echo broken >"$(readlink -f "$T"/next.3.mpv/lib/libavcodec.so.*)"
  m2=$(make mpv "$T/next.2.mpv"); publish mpv "$m2"; foyer look; foyer update mpv
  ok "mpv is updated: $m1 to $m2" '[[ $rc == 0 && $(used mpv) == "$m2" ]]'
  play_film; ok "the new one plays it" '[[ $out == "mean "* && $from == *"$C/mpv/"* ]]'
  m3=$(make mpv "$T/next.3.mpv"); publish mpv "$m3"; foyer look; foyer update mpv
  ok "a version that does not start is not taken, and $m2 stays" '[[ $rc != 0 && $(used mpv) == "$m2" ]]'
  foyer back mpv; ok "and taken back to $m1" '[[ $rc == 0 && $(used mpv) == "$m1" ]]'
  ok "no other part was touched by it" '[[ $(others mpv) == "$s" ]]'
  foyer remove mpv; ok "mpv cannot be removed" '[[ $rc != 0 && $(used mpv) == "$m1" ]]'
fi
if [[ -n $Y ]]; then
  # as Foyer asks for a trailer: a piece of a film, cut out by the ffmpeg of the other part. The address is on this PC
  python3 -I -u -m http.server --bind 127.0.0.1 --directory "$T/films" 0 >"$T/films.log" 2>&1 & server=$!
  for _ in $(seq 50); do port=$(sed -n 's/.*port \([0-9]*\).*/\1/p' "$T/films.log"); [[ -z $port ]] || break; sleep 0.1; done
  fetch() {
    rm -f "$T/piece.mp4"; out=$(env -i HOME="$H" PATH=/usr/bin "$C/yt-dlp/current/tree/bin/yt-dlp" --quiet --no-warnings --ffmpeg-location "$C/mpv/current/tree/bin" --download-sections '*1-2' \
      -o "$T/piece.%(ext)s" "http://127.0.0.1:$port/a.mp4" 2>&1) && rc=0 || rc=$?
  }
  y1=$(make yt-dlp "$Y"); publish yt-dlp "$y1"
  s=$(others yt-dlp); foyer look; foyer install yt-dlp
  ok "yt-dlp $y1 is installed" '[[ $rc == 0 && $(used yt-dlp) == "$y1" ]]'
  foyer check yt-dlp; ok "it is the right one, complete, and starts" '[[ $rc == 0 && $out == *Ready* ]]'
  fetch; ok "it fetches a piece of a film" '[[ $rc == 0 && -s $T/piece.mp4 ]]'
  cp -r "$Y" "$T/next.2.yt-dlp"; echo "${y1%-*}-2" >"$T/next.2.yt-dlp/VERSION"
  y2=$(make yt-dlp "$T/next.2.yt-dlp"); publish yt-dlp "$y2"; foyer look; foyer update yt-dlp
  ok "yt-dlp is updated: $y1 to $y2" '[[ $rc == 0 && $(used yt-dlp) == "$y2" ]]'
  fetch; ok "the new one fetches it, too" '[[ $rc == 0 && -s $T/piece.mp4 ]]'
  foyer back yt-dlp; ok "and taken back to $y1" '[[ $rc == 0 && $(used yt-dlp) == "$y1" ]]'
  ok "no other part was touched by it" '[[ $(others yt-dlp) == "$s" ]]'
  { kill $server; wait $server; } 2>/dev/null || true
fi
if [[ -n $PI ]]; then
  i1=$(make pictures "$PI"); publish pictures "$i1"
  s=$(others pictures); foyer look; foyer install pictures
  ok "the pictures program $i1 is installed" '[[ $rc == 0 && $(used pictures) == "$i1" ]]'
  foyer check pictures; ok "it is the right one, complete, and works with the Lutris in use" '[[ $rc == 0 && $out == *Ready* ]]'
  # what Foyer asks: a picture of a game. Without a key of SteamGridDB the answer is that the key is missing
  picture() {
    # (it ends when nobody can ask any more)
    out=$({ printf '{"id":"7","slug":"a-game","name":"A game"}\n'; sleep 4; } | env -i HOME="$H" PATH=/usr/bin PYTHONPATH="$C/lutris/current/tree/lib/lutris" \
      unshare -cn "$C/pictures/current/tree/bin/lutris-steamgrid-heroes" --out "$T/pictures" 2>&1) || true
  }
  picture; ok "it answers" '[[ $out == *\"7\"*key* ]]'
  i2=$(make pictures "$(next "$PI" "$T/next.pictures" usr/share/licenses/foyer-steamgrid/LICENSE)"); publish pictures "$i2"
  foyer look; foyer update pictures
  ok "the pictures program is updated: $i1 to $i2" '[[ $rc == 0 && $(used pictures) == "$i2" ]]'
  picture; ok "the new one answers" '[[ $out == *\"7\"*key* ]]'
  foyer back pictures; ok "and taken back to $i1" '[[ $rc == 0 && $(used pictures) == "$i1" ]]'
  ok "no other part was touched by it" '[[ $(others pictures) == "$s" ]]'
fi
if [[ -n $SI ]]; then
  t1=$(make steaminput "$SI"); publish steaminput "$t1"
  s=$(others steaminput); foyer look; foyer install steaminput
  ok "the Steam Input fix $t1 is installed" '[[ $rc == 0 && $(used steaminput) == "$t1" ]]'
  foyer check steaminput; ok "it is the right one, complete, and looks through the games" '[[ $rc == 0 && $out == *Ready* ]]'
  # what its timer starts, as it stands there
  timer() { local c; c=$(sed -n 's/^ExecStart=//p' "$H/.config/systemd/user/steaminput-shim.service"); out=$(env -i HOME="$H" PATH=/usr/bin bash -c "$c" 2>&1) && rc=0 || rc=$?; }
  timer; ok "its timer has something to start, and that works" '[[ $rc == 0 && -s $H/.config/systemd/user/steaminput-shim.timer ]]'
  t2=$(make steaminput "$(next "$SI" "$T/next.steaminput" usr/share/licenses/foyer-steaminput/LICENSE)"); publish steaminput "$t2"
  foyer look; foyer update steaminput
  ok "the Steam Input fix is updated: $t1 to $t2" '[[ $rc == 0 && $(used steaminput) == "$t2" ]]'
  timer; ok "the timer starts the new one" '[[ $rc == 0 ]]'
  foyer back steaminput; ok "and taken back to $t1" '[[ $rc == 0 && $(used steaminput) == "$t1" ]]'
  ok "no other part was touched by it" '[[ $(others steaminput) == "$s" ]]'
fi
# the themes are in this repository, too. Foyer brings all three; the next version of each is made up: another number, another line
SHIP=$D/lutris-console; mkdir -p "$SHIP/shipped-themes" "$SHIP/shipped-nxe/lib"
cp -r "$ROOT"/themes/{lco,lumen,iris} "$SHIP/shipped-themes/"; cp -r "$ROOT/nxe/nxe" "$ROOT/nxe/scene.slint" "$SHIP/shipped-nxe/"; cp -rL "$ROOT/nxe/lib/." "$SHIP/shipped-nxe/lib/"
themes() { env -i HOME="$H" PATH=/usr/bin "$(dirname "$BIN")/lco-theme" list 2>/dev/null; }
for id in lumen iris nxe; do
  at=$SHIP/shipped-themes/$id; [[ $id != nxe ]] || at=$SHIP/shipped-nxe/nxe
  foyer check $id; ok "the theme $id came with Foyer and is whole" '[[ $rc == 0 && $out == *Ready* ]]'
  u1=$(sed -n 's/^version = "\(.*\)"$/\1/p' "$at/theme.toml"); u2=${u1%.*}.$((${u1##*.} + 1)) u3=${u1%.*}.$((${u1##*.} + 2))
  for v in $u2 $u3; do cp -r "$at" "$T/look-$id-$v"; sed -i "s/^version = .*/version = \"$v\"/" "$T/look-$id-$v/theme.toml"; echo "// $v" >>"$T/look-$id-$v/theme.slint"; done
  echo 'this is no Slint' >>"$T/look-$id-$u3/theme.slint"
  v=$(make $id "$T/look-$id-$u2"); publish $id "$v"; s=$(others $id); b=$(cat "$at/theme.toml" | sha256sum)
  foyer look; foyer update $id
  ok "the theme $id is updated: $u1 to $u2 (made up)" '[[ $rc == 0 && $(used $id) == "$u2" ]]'
  [[ $id == nxe ]] || ok "Foyer reads the new one" 'grep -q "components/$id/versions/$u2/tree/$id" <<<"$(themes)"'
  v=$(make $id "$T/look-$id-$u3"); publish $id "$v"
  foyer look; foyer update $id
  ok "a version that does not compile is not taken, and $u2 stays" '[[ $rc != 0 && $out == *"does not compile"* && $(used $id) == "$u2" ]]'
  ok "no other part was touched by it, nor the one that came with Foyer" '[[ $(others $id) == "$s" && $(cat "$at/theme.toml" | sha256sum) == "$b" ]]'
  foyer back $id; ok "and back to the one that came with Foyer" '[[ $rc == 0 && -z $(used $id) ]]'
done
# the web browser: files of this repository that are built into Foyer as well. The next one has another address for YouTube
web=$ROOT/crates/lco-web/browser
foyer check browser; ok "the web browser is there without a download" '[[ $rc == 0 && $out == *Ready* ]]'
for v in 1.0.1 1.0.2; do cp -r "$web" "$T/web-$v"; sed -i "s/\"version\": \"[0-9.]*\"/\"version\": \"$v\"/; s#youtube.com/tv#youtube.com/tv?v=$v#" "$T/web-$v/browser.json"; done
sed -i 's/--kiosk/--class=mine/' "$T/web-1.0.2/browser.json"
v=$(make browser "$T/web-1.0.1"); publish browser "$v"; s=$(others browser)
foyer look; foyer update browser
ok "the web browser is updated: 1.0.0 to 1.0.1 (made up)" '[[ $rc == 0 && $(used browser) == 1.0.1 ]]'
v=$(make browser "$T/web-1.0.2"); publish browser "$v"; foyer look; foyer update browser
ok "a version that Foyer cannot work with is not taken, and 1.0.1 stays" '[[ $rc != 0 && $out == *"no start option"* && $(used browser) == 1.0.1 ]]'
ok "no other part was touched by it" '[[ $(others browser) == "$s" ]]'
foyer back browser; ok "and back to what is built in" '[[ $rc == 0 && -z $(used browser) ]]'
# the game details: a program that is built into Foyer as well, with a sheet. The next one looks for themes with other words
det=$("$ROOT/scripts/component.sh" program lco-details | grep /foyer-details)
if [[ -x $det ]]; then
  foyer check details; ok "the game details are there without a download" '[[ $rc == 0 && $out == *Ready* ]]'
  for v in 1.1.1 1.1.2; do
    mkdir "$T/details-$v"; cp "$det" "$T/details-$v/"
    sed "s/\"version\": \"[0-9.]*\"/\"version\": \"$v\"/; s/game main theme/game theme/" "$ROOT/crates/lco-details/details.json" >"$T/details-$v/details.json"
  done
  # a program that ends at once
  printf '#!/bin/sh\nexit 1\n' >"$T/details-1.1.2/foyer-details"
  v=$(make details "$T/details-1.1.1/foyer-details"); publish details "$v"; s=$(others details)
  foyer look; foyer update details
  ok "the game details are updated: 1.1.0 to 1.1.1 (made up)" '[[ $rc == 0 && $(used details) == 1.1.1 ]]'
  foyer check details; ok "its program greets as 1.1.1" '[[ $rc == 0 && $out == *Ready* && $out == *1.1.1* ]]'
  v=$(make details "$T/details-1.1.2/foyer-details"); publish details "$v"; foyer look; foyer update details
  ok "a version whose program does not greet is not taken, and 1.1.1 stays" '[[ $rc != 0 && $out == *"ended at once"* && $(used details) == 1.1.1 ]]'
  ok "no other part was touched by it" '[[ $(others details) == "$s" ]]'
  foyer back details; ok "and back to what is built in" '[[ $rc == 0 && -z $(used details) ]]'
fi
# Spotify: an extension that comes along with Foyer. This PC had no Foyer before, so it is off until somebody wants it. The next one is
# made up here: the same program with another number
sp=$("$ROOT/scripts/component.sh" program lco-spotify | grep /foyer-spotify)
if [[ -x $sp ]]; then
  foyer check spotify; ok "Spotify is not there on a new PC" '[[ $rc == 0 && $out == *"Not installed"* ]]'
  mkdir -p "$LIB/spotify"; cp "$sp" "$LIB/spotify/"
  foyer install spotify; ok "it is installed with the program that came with Foyer" '[[ $rc == 0 && $out == *"spotify 1.0.0 is used now"* && ! -e $C/spotify ]]'
  foyer check spotify; ok "its program greets as 1.0.0" '[[ $rc == 0 && $out == *Ready* && $out == *1.0.0* ]]'
  # the next one: its source with another number, built as a developer would
  mkdir -p "$T/src"; (cd "$ROOT" && git ls-files -z --cached --others --exclude-standard Cargo.toml Cargo.lock .cargo crates vendor scripts packaging/appimage/AppRun LICENSE | tar --null --ignore-failed-read -cf - -T - 2>/dev/null) | tar -xf - -C "$T/src"
  sed -i 's/^pub const VERSION: &str = "1.0.0";/pub const VERSION: \&str = "1.0.1";/' "$T/src/crates/lco-spotify/src/lib.rs"
  COMPONENT_TARGET=$ROOT/target/components/next "$T/src/scripts/component.sh" program lco-spotify >"$T/err" 2>&1 || cat "$T/err"
  mkdir "$T/spotify-1.0.1" "$T/spotify-1.0.2"; cp "$ROOT/target/components/next/release/foyer-spotify" "$T/spotify-1.0.1/"
  # and one that ends at once when it is used
  printf '#!/bin/sh
[ "$1" != --version ] || { echo "foyer-spotify 1.0.2"; exit; }
exit 1
' >"$T/spotify-1.0.2/foyer-spotify"; chmod +x "$T/spotify-1.0.2/foyer-spotify"
  v=$(make spotify "$T/spotify-1.0.1/foyer-spotify"); publish spotify "$v"; s=$(others spotify); f=$(sha256sum "$BIN" "$LIB/spotify/foyer-spotify")
  foyer look; foyer update spotify; ok "Spotify is updated: 1.0.0 to 1.0.1 (built from its own source)" '[[ $rc == 0 && $(used spotify) == 1.0.1 ]]'
  foyer check spotify; ok "its program greets as 1.0.1" '[[ $rc == 0 && $out == *Ready* && $out == *1.0.1* ]]'
  v=$(make spotify "$T/spotify-1.0.2/foyer-spotify"); publish spotify "$v"; foyer look; foyer update spotify
  ok "a version whose program does not greet is not taken, and 1.0.1 stays" '[[ $rc != 0 && $out == *"ended at once"* && $(used spotify) == 1.0.1 ]]'
  foyer back spotify; ok "back to the one that came with Foyer" '[[ $rc == 0 && -z $(used spotify) ]]'
  foyer check spotify; ok "which is ready" '[[ $rc == 0 && $out == *Ready* && $out == *1.0.0* ]]'
  ok "no other part was touched by it, nor Foyer" '[[ $(others spotify) == "$s" && $(sha256sum "$BIN" "$LIB/spotify/foyer-spotify") == "$f" ]]'
  foyer remove spotify; foyer check spotify; ok "removed: it is off, and nothing of it is left in the folder of the parts" '[[ $out == *"Not installed"* && ! -e $C/spotify ]]'
  mv "$T/web/components.json" "$T/away"; foyer install spotify; ok "and installed again without a network" '[[ $rc == 0 && $out == *"spotify 1.0.0 is used now"* ]]'; mv "$T/away" "$T/web/components.json"
fi
# the add-on in Steam is in this repository. It is read by Steam and Millennium, which this PC has to have; the Steam that runs here is not
# seen: this has processes of its own, and one called steam where it needs one
if [[ -x /usr/bin/steam && -n $(ls /usr/lib/millennium/libmillennium* 2>/dev/null) ]]; then
  cp -r "$ROOT/steam-plugin/lutris-console" "$T/plugin-1"; cp -r "$T/plugin-1" "$T/plugin-2"
  v=$(version_of "$T/plugin-1"); v=${v%-1}; w=${v%.*}.$((${v##*.} + 1))
  sed -i "s/\"$v\"/\"$w\"/" "$T/plugin-2/plugin.json" "$T/plugin-2/backend/main.lua"
  mkdir -p "$H/.config/millennium"; echo '{"plugins":{"enabledPlugins":["another"]},"general":{"x":1}}' >"$H/.config/millennium/config.json"
  IN=$D/millennium/plugins/lutris-console
  alone() { unshare -cpf --mount-proc "$@"; }
  # with a Steam that runs: ARGUMENTS as for foyer
  under() { out=$(cp /usr/bin/sleep "$T/steam"; alone env -i HOME="$H" PATH=/usr/bin LANG=C.UTF-8 bash -c '"$1" 60 & until [[ $(cat /proc/$!/comm) == steam ]]; do :; done; shift; "$@"' _ "$T/steam" "$BIN" --components "$@" 2>&1) && rc=0 || rc=$?; }
  foyer() { out=$(alone env -i HOME="$H" PATH=/usr/bin LANG=C.UTF-8 "$BIN" --components "$@" 2>&1) && rc=0 || rc=$?; }
  same() { diff -r "$IN" "$C/steam-addon/current/tree/plugin" >/dev/null; }
  t1=$(make steam-addon "$T/plugin-1"); publish steam-addon "$t1"
  s=$(others steam-addon); foyer look; foyer install steam-addon
  ok "the Steam add-on $t1 is installed where Steam reads it" '[[ $rc == 0 && $(used steam-addon) == "$t1" ]] && same'
  ok "it is switched on, and the other one of the user stays on" '[[ $(tr -d " \n" <"$H/.config/millennium/config.json") == *"[\"another\",\"lutris-console\"]"* ]]'
  foyer check steam-addon; ok "it is the right one, and complete" '[[ $rc == 0 && $out == *Ready* ]]'
  t2=$(make steam-addon "$T/plugin-2"); publish steam-addon "$t2"
  under look; under update steam-addon
  ok "it is updated while Steam runs: $t1 to $t2" '[[ $rc == 0 && $(used steam-addon) == "$t2" ]]'
  ok "Steam's own copy is not touched under it" 'grep -q "\"$v\"" "$IN/plugin.json" && ! same'
  under check steam-addon; ok "and that is said" '[[ $out == *"Waits for Steam"* ]]'
  under remove steam-addon; ok "it cannot be taken away under Steam" '[[ $rc != 0 && $out == *"Steam is running"* ]]'
  foyer check steam-addon; ok "Steam has ended: the new one is in place" '[[ $rc == 0 && $out == *Ready* ]] && same && grep -q "\"$w\"" "$IN/plugin.json"'
  foyer back steam-addon; ok "and taken back to $t1" '[[ $rc == 0 && $(used steam-addon) == "$t1" ]] && same'
  ok "no other part was touched by it" '[[ $(others steam-addon) == "$s" ]]'
  foyer remove steam-addon; ok "removed: nothing of it is left in Steam's folder" '[[ $rc == 0 && ! -e $IN && ! -e $C/steam-addon && $(<"$H/.config/millennium/config.json") != *lutris-console* ]]'
  foyer() { out=$(env -i HOME="$H" PATH=/usr/bin LANG=C.UTF-8 "$BIN" --components "$@" 2>&1) && rc=0 || rc=$?; }
fi
foyer remove recorder; ok "the recorder cannot be removed" '[[ $rc != 0 && $(used recorder) == "$r2" ]]'
foyer remove downloads; ok "nor can the download engine" '[[ $rc != 0 && $(used downloads) == "$d2" ]]'
foyer reset; ok "back to what came with Foyer" '[[ $rc == 0 && -z $(used recorder)$(used downloads) ]]'
foyer details; ok "the details name no folder and no person" '[[ $rc == 0 && $out != *"$HOME"* && $out != *"$(id -un)"* && $out != *"$T"* ]]'
ok "Foyer itself is the same file as at the start" '[[ $(sha256sum "$BIN") == "$before" ]]'
echo "$((n - bad)) of $n"
[[ $bad == 0 ]]

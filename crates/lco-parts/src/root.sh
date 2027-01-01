# Foyer: the controller service in another version. Runs as root, once, when somebody asked for it in Foyer (root.rs).
# $1: "" (the system), or the folder of a test   $2: the version; "" is the installed one   $3: its files
# $4: 1 when no package of ours is installed: then what the service needs of the system comes with the version too, and "" takes it out
#     again; "all" takes out everything of Foyer that root has   $5: how to do that without Foyer, for the file "remove"
# Nothing outside of /usr/local/lib/foyer-parts is ever deleted: what is taken out is moved into it, and goes with it.
# stdin: "SHA-256  file" of every file in $3
set -eu
umask 022
R=$1 V=$2 T=$3 OURS=$4 REMOVE=$5
AT=/usr/local/lib/foyer-parts/controllers
P=$R$AT
UNITS=$R/etc/systemd/system
DROP=$UNITS/inputplumber.service.d/zz-foyer-part.conf
BACK=$UNITS/foyer-controllers-back.service
FILES=$P/files WAS=$P/.was GONE=$P/.gone # what lies elsewhere, what lay there before, and what was taken out
say() { echo "$*" >&2; }
# a program of the system; one that is missing is nothing to worry about
run() {
  for d in usr/bin usr/sbin bin sbin; do
    [ ! -x "$R/$d/$1" ] || { c=$R/$d/$1; shift; "$c" "$@"; return; }
  done
}
ctl() { run systemctl "$@"; }

if [ -n "$V" ]; then
  case $V in *[!A-Za-z0-9.+-]* | .*) say "a bad version"; exit 2;; esac
  mkdir -p "$P"
  N=$P/.new; rm -rf "${N:?}"; mkdir -m 700 "$N"; trap 'rm -rf "${N:?}"' EXIT
  cat >"$N/sums"
  # the folder it comes from is not root's, so nothing is trusted that was not looked at here
  cp -R --no-dereference --preserve=mode "$T" "$N/tree"
  [ -z "$(find "$N/tree" ! -type f ! -type d)" ] || { say "it has something else than files"; exit 2; }
  (cd "$N/tree" && sha256sum --quiet --strict -c ../sums) >&2 || { say "a file was changed"; exit 2; }
  [ "$(find "$N/tree" -type f | wc -l)" -eq "$(wc -l <"$N/sums")" ] || { say "it has a file too many"; exit 2; }
  find "$N/tree" -type d -exec chmod 755 {} +
  find "$N/tree" -type f -exec chmod 644 {} +
  chmod 755 "$N/tree/bin/inputplumber"
  [ -n "$R" ] || chown -R 0:0 "$N/tree"
fi

# ---- what it needs of the system, when no package brought it: the version has it in "system", as etc/... and usr/local/share/...
# the system reads what is new
heed() {
  run systemd-hwdb update || :
  run udevadm control --reload || :
  cat "$R"/etc/modules-load.d/inputplumber*.conf 2>/dev/null | while read -r m; do run modprobe -q "$m" || :; done
  run udevadm trigger --action=change --subsystem-match=input --subsystem-match=hidraw || :
  run busctl call org.freedesktop.DBus /org/freedesktop/DBus org.freedesktop.DBus ReloadConfig >/dev/null || :
  ctl daemon-reload
}
# before polkit 125 it reads its actions in /usr/share only
old_polkit() {
  v=$(run pkaction --version 2>/dev/null | sed 's/.* //; s/[^0-9].*//')
  [ -n "$v" ] && [ "$v" -lt 125 ]
}
put() { # FILE PLACE
  to=$R/$2
  if [ -e "$to" ] && ! grep -qxF "$2" "$FILES" 2>/dev/null; then
    mkdir -p "$WAS/${2%/*}"; cp -p "$to" "$WAS/$2"
  fi
  # (the folders that were not there, the deepest first)
  d=$2; while d=$(dirname "$d") && [ ! -e "$R/$d" ]; do echo "$d"; done >>"$P/folders"
  mkdir -p "${to%/*}"; cp "$1" "$to.foyer"; mv "$to.foyer" "$to"
  echo "$2" >>"$FILES.new"
  run restorecon -F "$to" || :
}
put_back() { # PLACE
  [ -e "$R/$1" ] || return 0
  mkdir -p "$GONE/${1%/*}"; mv "$R/$1" "$GONE/$1"
  [ ! -e "$WAS/$1" ] || mv "$WAS/$1" "$R/$1"
}
place() { # the folder "system" of a version
  : >"$FILES.new"
  find "$1" -type f | sort >"$P/list"
  while IFS= read -r f; do
    at=${f#"$1"/}
    case $at in
      etc/systemd/system/* | etc/udev/* | etc/dbus-1/* | etc/modules-load.d/* | etc/polkit-1/rules.d/* | usr/local/share/wireplumber/*) put "$f" "$at";;
      etc/polkit-1/actions/*)
        put "$f" "$at"
        if old_polkit && [ -w "$R/usr/share/polkit-1/actions" ]; then put "$f" "usr/share/${at#etc/}"; fi;;
      *) say "it has a file for a place that is not its own: $at"; return 1;;
    esac
  done <"$P/list"
  rm -f "$P/list"
  # what only the version before had
  if [ -f "$FILES" ]; then
    while IFS= read -r at; do grep -qxF "$at" "$FILES.new" || put_back "$at"; done <"$FILES"
  fi
  mv "$FILES.new" "$FILES"
  printf '%s' "$REMOVE" >"${P%/*}/remove"
  heed
}
# all of it goes, and the service of the distribution is back as it was
away() {
  ctl disable --now inputplumber.service || :
  rm -f "$DROP" "$BACK"
  while IFS= read -r at; do put_back "$at"; done <"$FILES"
  # the folders that it made; one that is not empty stays
  sort -ru "$P/folders" | while IFS= read -r d; do rmdir "$R/$d" 2>/dev/null || :; done
  heed
  [ ! -f "$P/enabled" ] || ctl enable --now inputplumber.service || :
  rm -rf "${P:?}"
}

# the way to take it out stays as long as there is something
tidy() {
  rmdir "$P" 2>/dev/null || :
  [ -d "${P%/*}/recorder" ] || [ -d "$P" ] || rm -f "$R/usr/local/lib/foyer-parts/remove"
  rmdir "$R/usr/local/lib/foyer-parts" 2>/dev/null || :
}

ran=0; ctl is-active --quiet inputplumber.service && ran=1
was=; [ ! -f "$DROP" ] || was=$(cat "$DROP")
# write what systemd starts, "" is the installed one
write() {
  if [ -n "$1" ]; then
    mkdir -p "${DROP%/*}"; printf '%s\n' "$1" >"$DROP.new"; mv "$DROP.new" "$DROP"
    # one that keeps ending leaves its place to the installed one, also when Foyer does not run
    cat >"$BACK" <<E
[Unit]
Description=Use the installed controller service again (Foyer)
[Service]
Type=oneshot
ExecStart=/bin/sh -c 'sed -n "s#^ExecStart=$AT/\\\\([^/]*\\\\)/.*#\\\\1#p" $DROP >$P/failed; rm -f $DROP $BACK; systemctl daemon-reload; systemctl reset-failed inputplumber.service; systemctl --no-block start inputplumber.service'
E
  else
    rm -f "$DROP" "$BACK"; rmdir "${DROP%/*}" 2>/dev/null || :
  fi
  ctl daemon-reload
}
# and start it when it ran before
use() {
  write "$1"
  [ $ran = 0 ] || { ctl reset-failed inputplumber.service || :; ctl restart inputplumber.service; }
}
# does it answer, and in the right version?
answers() {
  [ $ran = 1 ] || return 0
  bus=$R/usr/bin/busctl; [ -x "$bus" ] || return 0
  i=0
  while [ $i -lt 40 ]; do
    said=$("$bus" get-property org.shadowblip.InputPlumber /org/shadowblip/InputPlumber/Manager org.shadowblip.InputManager Version 2>/dev/null || :)
    case $said in *"\"$1\""*) return 0;; esac
    i=$((i + 1)); sleep 0.25
  done
  return 1
}
# the versions in root's folder, but not this one
clear_but() {
  for d in "$P"/*/; do
    d=$(basename "$d"); [ "$d" = "*" ] || [ "$d" = "$1" ] || rm -rf "${P:?}/${d:?}"
  done
}

if [ -z "$V" ]; then
  if [ -f "$FILES" ] && [ -n "$OURS" ]; then
    away
  else
    use ""
    clear_but ""; rm -f "$P/failed"
  fi
  if [ "$OURS" = all ] && [ -d "$R/usr/local/lib/foyer-parts/recorder" ]; then
    [ ! -f "$R/etc/modprobe.d/foyer-recorder-nvidia.conf" ] || mv "$R/etc/modprobe.d/foyer-recorder-nvidia.conf" "$R/usr/local/lib/foyer-parts/recorder/"
    rm -rf "$R/usr/local/lib/foyer-parts/recorder"
  fi
  tidy
  exit 0
fi
first=0
if [ -n "$OURS" ]; then
  [ -d "$N/tree/system" ] || { say "this version needs the package of Foyer"; exit 2; }
  if [ ! -f "$FILES" ]; then
    # from now on it runs, because somebody asked for it
    first=1; ran=1
    if [ -x "$R/usr/bin/systemctl" ] && ctl is-enabled --quiet inputplumber.service 2>/dev/null; then : >"$P/enabled"; fi
  fi
fi
# the same version again is a repair: the copy from before stays until the new one answers
[ ! -d "$P/$V" ] || mv "$P/$V" "$N/before"
rm -f "$P/failed"; mv "$N/tree" "$P/$V"
run restorecon -RF "$P/$V" || :
new="# Foyer: the controller service in the version that its Updates installed. Without this file the installed one is used.
[Service]
ExecStart=
ExecStart=$AT/$V/bin/inputplumber
Environment=XDG_DATA_DIRS=$AT/$V/share:/usr/local/share:/usr/share
$(cat "$P/$V/service.conf")"
# for the try it is started once; only one that answered is started again when it ends, and gives up its place when that does not help
if { [ -z "$OURS" ] || place "$P/$V/system"; } && use "$new
Restart=no" && answers "${V%-*}"; then
  write "$new
[Unit]
OnFailure=foyer-controllers-back.service"
  [ $first = 0 ] || ctl enable inputplumber.service
  # the others are only in the way: Foyer has them in the home folder
  clear_but "$V"
  exit 0
fi
rm -rf "${P:?}/${V:?}"
[ ! -d "$N/before" ] || mv "$N/before" "$P/$V"
if [ $first = 1 ]; then
  [ -f "$FILES" ] || mv "$FILES.new" "$FILES"
  away
  tidy
else
  old=$(printf '%s\n' "$was" | sed -n "s#^ExecStart=$AT/\([^/]*\)/.*#\1#p")
  [ -z "$OURS" ] || [ -z "$old" ] || [ ! -d "$P/$old/system" ] || place "$P/$old/system" || :
  use "$was" || :
fi
say "it did not answer"
exit 3

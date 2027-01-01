# Foyer: the controller service in another version. Runs as root, once, when somebody asked for it in Foyer (root.rs).
# $1: "" (the system), or the folder of a test   $2: the version; "" is the installed one   $3: its files
# stdin: "SHA-256  file" of every file in $3
set -eu
umask 022
R=$1 V=$2 T=$3
AT=/usr/local/lib/foyer-parts/controllers
P=$R$AT
UNITS=$R/etc/systemd/system
DROP=$UNITS/inputplumber.service.d/zz-foyer-part.conf
BACK=$UNITS/foyer-controllers-back.service
ctl() { [ ! -x "$R/usr/bin/systemctl" ] || "$R/usr/bin/systemctl" "$@"; }
say() { echo "$*" >&2; }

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
  use ""
  clear_but ""; rm -f "$P/failed"; rmdir "$P" "$R/usr/local/lib/foyer-parts" 2>/dev/null || :
  exit 0
fi
# the same version again is a repair: the copy from before stays until the new one answers
[ ! -d "$P/$V" ] || mv "$P/$V" "$N/before"
rm -f "$P/failed"; mv "$N/tree" "$P/$V"
new="# Foyer: the controller service in the version that its Updates installed. Without this file the installed one is used.
[Service]
ExecStart=
ExecStart=$AT/$V/bin/inputplumber
Environment=XDG_DATA_DIRS=$AT/$V/share:/usr/local/share:/usr/share
$(cat "$P/$V/service.conf")"
# for the try it is started once; only one that answered is started again when it ends, and gives up its place when that does not help
if use "$new
Restart=no" && answers "${V%-*}"; then
  write "$new
[Unit]
OnFailure=foyer-controllers-back.service"
  # the others are only in the way: Foyer has them in the home folder
  clear_but "$V"
  exit 0
fi
rm -rf "${P:?}/${V:?}"
[ ! -d "$N/before" ] || mv "$N/before" "$P/$V"
use "$was" || :
say "it did not answer"
exit 3

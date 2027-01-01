#!/bin/bash
# The proof for the controller service (docs/components.md): the real program of Foyer, the real service, a real systemd, in a copy of this
# system that exists only in memory and is gone at the end. It has no network and none of this PC's devices. Needs an Arch system with
# systemd-nspawn, and sudo for the copy.
#   tests/components/service.sh BINARY foyer-inputplumber-VERSION.pkg.tar.zst
# BINARY: lutris-console. foyer-parts is taken from beside it. The next version, and one that does not start, are made up here from the package
set -euo pipefail
ROOT=$(cd "$(dirname "$0")/../.." && pwd)
[[ $# == 2 ]] || { sed -n '2,8p' "$0"; exit 2; }
BIN=$(realpath "$1") PKG=$(realpath "$2")
export FOYER_PARTS=${FOYER_PARTS:-$(dirname "$BIN")/foyer-parts}
T=$(mktemp -d); trap 'rm -rf --one-file-system -- "${T:?}"' EXIT
mkdir -p "$T"/{web,in}; cp -r "$ROOT/packaging/components" "$T/sheets"
KEY=$T/secret; PUB=$("$ROOT/scripts/component.sh" key "$KEY")
V=$(bsdtar -xOf "$PKG" .PKGINFO | sed -n 's/^pkgver = //p'); B=${V%-*} N=${V##*-}
# the next versions of the package: the same program with a few bytes at its end, or another one
version() { # NUMBER [PROGRAM]
  local d=$T/v$1 v=$B-$1; mkdir -p "$d"; bsdtar -xf "$PKG" -C "$d"
  if [[ -n ${2:-} ]]; then printf '%s\n' "$2" >"$d/usr/bin/inputplumber"; else printf 'version %s' "$1" >>"$d/usr/bin/inputplumber"; fi
  sed -i "s/^pkgver = .*/pkgver = $v/" "$d/.PKGINFO"; (cd "$d" && bsdtar -cf "$T/in/$v.pkg.tar.zst" .PKGINFO usr)
  python3 -I - "$ROOT/packaging/components/controllers.json" "$T/sheets/controllers.json" "$v" <<'P'
import json, sys
d = json.load(open(sys.argv[1])); d["version"] = sys.argv[3]
json.dump(d, open(sys.argv[2], "w"))
P
  COMPONENT_SHEETS=$T/sheets "$ROOT/scripts/component.sh" pack controllers "$T/in/$v.pkg.tar.zst" --out "$T/web" >/dev/null
  "$ROOT/scripts/component.sh" list "$T/web/controllers-$v.json" "$T/web/components.json" --key "$KEY" >/dev/null
  cp "$T/web/components.list" "$T/web/list-$1"
}
version $((N + 1)); version $((N + 2)) "#!/bin/sh
# LcoFeatures SetGyroGate StickCalibration
[ \"\$1\" = --version ] && exec echo inputplumber $B
exit 1"
printf 'component_from = "/in/web"\ncomponent_key = "%s"\n' "$PUB" >"$T/in/config.toml"
cp "$PKG" "$T/in/now.pkg.tar.zst"; cp "$BIN" "$T/in/lutris-console"; mv "$T/web" "$T/in/web"
cat >"$T/in/proof" <<'I'
#!/bin/bash
# inside, as root of the copy; Foyer runs as an ordinary user, who may use pkexec without a password here
B=$1 N=$2; V1=$B-$N V2=$B-$((N + 1)) V3=$B-$((N + 2)); n=0 bad=0
ok() { n=$((n + 1)); if eval "$2"; then echo "ok   $1"; else bad=$((bad + 1)); echo "FAIL $1"; echo "     $out"; fi; }
foyer() { out=$(runuser -u player -- env -i HOME=/home/player PATH=/usr/bin LANG=C.UTF-8 /in/lutris-console --components "$@" 2>&1) && rc=0 || rc=$?; }
runs() { readlink "/proc/$(systemctl show -P MainPID inputplumber)/exe"; }
answers() { local i; for i in {1..40}; do busctl get-property org.shadowblip.InputPlumber /org/shadowblip/InputPlumber/Manager org.shadowblip.InputManager Version >/dev/null 2>&1 && return 0; sleep .25; done; return 1; }
at=/usr/local/lib/foyer-parts/controllers drop=/etc/systemd/system/inputplumber.service.d/zz-foyer-part.conf
yes 2>/dev/null | pacman --disable-sandbox -U /in/now.pkg.tar.zst >/tmp/pacman 2>&1; pacman -Q foyer-inputplumber >/dev/null 2>&1 || cat /tmp/pacman
systemctl start inputplumber; package=$(find /usr/bin/inputplumber /usr/lib/systemd/system/inputplumber* /usr/share/inputplumber -type f -exec sha256sum {} + | sha256sum)
ok "the service of the package runs" '[[ $(runs) == /usr/bin/inputplumber ]] && answers'
foyer check controllers; ok "Foyer knows it: $V1" '[[ $rc == 0 && $out == *"$V1 Ready"* ]]'
cp /in/web/list-$((N + 1)) /in/web/components.list; chmod a+r /in/web/*
foyer look; foyer update controllers
ok "it is updated: $V1 to $V2" '[[ $rc == 0 && $(runs) == $at/$V2/bin/inputplumber ]]'
ok "it answers on the system bus" answers
ok "with the device files of its version" 'tr "\0" "\n" </proc/$(systemctl show -P MainPID inputplumber)/environ | grep -q "^XDG_DATA_DIRS=$at/$V2/share:"'
ok "its files are of root, and nobody else can write them" '[[ -z $(find $at ! -user root -o -perm /022 ! -type l) ]]'
ok "it takes care of all controllers, as the one of the package" '[[ $(busctl get-property org.shadowblip.InputPlumber /org/shadowblip/InputPlumber/Manager org.shadowblip.InputManager ManageAllDevices) == "b true" ]]'
ok "nothing of the package was touched" '[[ $(find /usr/bin/inputplumber /usr/lib/systemd/system/inputplumber* /usr/share/inputplumber -type f -exec sha256sum {} + | sha256sum) == "$package" ]]'
foyer check controllers; ok "it is the right one, complete, and in use" '[[ $rc == 0 && $out == *"$V2 Ready"* ]]'
foyer back controllers; ok "and taken back to $V1" '[[ $rc == 0 && $(runs) == /usr/bin/inputplumber && ! -e $drop && ! -e $at ]] && answers'
foyer install controllers; ok "and forward again" '[[ $rc == 0 && $(runs) == $at/$V2/bin/inputplumber ]]'
cp /in/web/list-$((N + 2)) /in/web/components.list; chmod a+r /in/web/*
foyer look; foyer update controllers
ok "a version that does not start: a sentence, and $V2 runs again" '[[ $rc != 0 && $out == *"did not answer"* && $(runs) == $at/$V2/bin/inputplumber ]] && answers'
foyer list; ok "it is not offered again" '[[ $out != *"new: $V3"* ]]'
# it runs for a while, and then ends again and again; Foyer is not there
for i in {1..12}; do p=$(systemctl show -P MainPID inputplumber); [[ $p == 0 || $(runs) == /usr/bin/* ]] || kill -9 "$p"; sleep 1.3; [[ -e $drop ]] || break; done; sleep 1
ok "one that keeps ending leaves its place to that of the package" '[[ $(runs) == /usr/bin/inputplumber && ! -e $drop ]] && answers'
foyer check controllers; ok "and Foyer knows it: $V1" '[[ $rc == 0 && $out == *"$V1 "* ]]'
foyer list; ok "$V2 is not offered again" '[[ $out != *"new: $V2"* ]]'
echo "$((n - bad)) of $n"; echo "$bad" >/out/bad
I
chmod +x "$T/in/proof"; mkdir "$T/out"
sudo -n unshare --mount --fork --propagation private bash -c '
set -eu; R=/srv; mount -t tmpfs -o mode=755 tmpfs $R
mkdir -p $R/{usr,etc,var/lib/pacman,var/cache/pacman/pkg,var/log,dev,proc,sys,tmp,run,home/player/.config/lutris-console,root,in,out,.o/{u,uw,p,pw}}; chmod 1777 $R/tmp
mount -t overlay overlay -o lowerdir=/usr,upperdir=$R/.o/u,workdir=$R/.o/uw $R/usr
mount -t overlay overlay -o lowerdir=/var/lib/pacman,upperdir=$R/.o/p,workdir=$R/.o/pw $R/var/lib/pacman
# none of what this PC has in /usr/local, and only what a system needs of /etc
# (the hooks of this PC make snapshots and the like)
mount -t tmpfs tmpfs $R/usr/share/libalpm/hooks; mount -t tmpfs -o mode=755 tmpfs $R/usr/local; mkdir -p $R/usr/local/{bin,lib,share}
for l in bin sbin; do ln -s usr/bin $R/$l; done; for l in lib lib64; do ln -s usr/lib $R/$l; done
cd /etc; cp -a --parents ld.so.cache ld.so.conf ld.so.conf.d pam.d nsswitch.conf dbus-1 security shells login.defs ssl ca-certificates $R/etc/ 2>/dev/null || :
printf "[options]\nArchitecture = auto\nSigLevel = Never\n" >$R/etc/pacman.conf
printf "root:x:0:0::/root:/bin/bash\nplayer:x:1000:1000::/home/player:/bin/bash\n" >$R/etc/passwd; printf "root:x:0:\nplayer:x:1000:\n" >$R/etc/group
printf "root:*:19000::::::\nplayer:*:19000::::::\n" >$R/etc/shadow; chmod 600 $R/etc/shadow
tr -d - </proc/sys/kernel/random/uuid >$R/etc/machine-id
mkdir -p $R/etc/polkit-1/rules.d $R/etc/systemd/system/multi-user.target.wants
echo "polkit.addRule(function(a, s) { if (a.id == \"org.freedesktop.policykit.exec\" && s.user == \"player\") return polkit.Result.YES; });" >$R/etc/polkit-1/rules.d/00-proof.rules
ln -s /usr/lib/systemd/system/multi-user.target $R/etc/systemd/system/default.target
printf "[Unit]\nAfter=dbus.service\n[Service]\nType=oneshot\nExecStart=/bin/bash -c \"/in/proof $3 $4 >/out/said 2>&1\"\nExecStopPost=/usr/bin/systemctl --no-block poweroff\n" >$R/etc/systemd/system/proof.service
ln -s ../proof.service $R/etc/systemd/system/multi-user.target.wants/proof.service
mount --bind "$1" $R/in; mount --bind "$2" $R/out; cp $R/in/config.toml $R/home/player/.config/lutris-console/; chown -R 1000:1000 $R/home/player
exec systemd-nspawn -q -D $R -M foyer-proof --register=no --private-network --boot --console=pipe </dev/null' _ "$T/in" "$T/out" "$B" "$N" >"$T/boot" 2>&1 || true
cat "$T/out/said" 2>/dev/null || { echo "the copy did not come up:"; tail -n 30 "$T/boot"; exit 1; }
[[ $(cat "$T/out/bad") == 0 ]]

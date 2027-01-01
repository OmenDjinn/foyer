#!/bin/bash
# The proof for what root puts into a system that has no package of Foyer (docs/components.md): the controller service and the recorder's
# helper, with a real systemd, in a copy of a system that exists only in memory and is gone at the end. It has no network and none of this
# PC's devices. Needs systemd-nspawn, and sudo for the copy.
#   tests/components/alone.sh CONTROLLERS.zip RECORDER.zip ROOT...
# ROOT: a folder with another distribution that can start, with systemd, polkit, sudo, libcap, pipewire, pulse, libva and a user "player" who
# may use sudo, as debootstrap or a container image with these packages gives it. Several: all at once.
# SPDX-License-Identifier: GPL-3.0-only
set -euo pipefail
ROOT=$(cd "$(dirname "$0")/../.." && pwd)
[[ $# -ge 3 ]] || { sed -n '2,8p' "$0"; exit 2; }
T=$(mktemp -d); trap 'rm -rf --one-file-system -- "${T:?}"' EXIT
mkdir "$T"/{c,r}; bsdtar -xf "$1" -C "$T/c"; bsdtar -xf "$2" -C "$T/r"; shift 2
cp "$ROOT"/crates/lco-parts/src/{root,helper}.sh "$ROOT/tests/components/alone/inside.sh" "$T/"
# the next version, and one that does not start
cp -r "$T/c" "$T/c2"; cp -r "$T/c" "$T/c3"
printf x >>"$T/c2/tree/bin/inputplumber"; echo '# only here' >"$T/c2/tree/system/etc/udev/rules.d/62-new.rules"
printf '#!/bin/sh\nexit 1\n' >"$T/c3/tree/bin/inputplumber"; echo '# never' >"$T/c3/tree/system/etc/udev/rules.d/63-never.rules"
one() { # ROOT OUT
  sudo -n timeout 100 unshare --mount --fork --propagation private bash -c '
set -eu; R=/srv; mount -t tmpfs -o mode=755 tmpfs $R; mkdir $R/{r,u,w}
mount -t overlay overlay -o lowerdir="$1",upperdir=$R/u,workdir=$R/w $R/r; R=$R/r; mkdir -p $R/in $R/out
printf "[Unit]\nAfter=dbus.service systemd-user-sessions.service\n[Service]\nType=oneshot\nStandardInput=null\nExecStart=/bin/bash -c \"/bin/bash /in/inside.sh >/out/said 2>&1\"\nExecStopPost=/usr/bin/systemctl --no-block poweroff\n" >$R/etc/systemd/system/proof.service
mkdir -p $R/etc/systemd/system/multi-user.target.wants; ln -s ../proof.service $R/etc/systemd/system/multi-user.target.wants/proof.service
ln -sf /usr/lib/systemd/system/multi-user.target $R/etc/systemd/system/default.target
tr -d - </proc/sys/kernel/random/uuid >$R/etc/machine-id
exec systemd-nspawn -q -D $R -M "$4" --register=no --private-network --boot --console=pipe --bind-ro="$2":/in --bind="$3":/out </dev/null' _ "$(realpath "$1")" "$T" "$2" "foyer-proof-$(basename "$2")" >"$2/boot" 2>&1 || true
}
n=0; for r in "$@"; do n=$((n + 1)); mkdir "$T/out$n"; one "$r" "$T/out$n" & done; wait
bad=0
for ((i = 1; i <= n; i++)); do
  cat "$T/out$i/said" 2>/dev/null || { echo "the copy did not come up:"; tail -n 25 "$T/out$i/boot"; }
  [[ $(cat "$T/out$i/bad" 2>/dev/null) == 0 ]] || bad=1
done
exit $bad

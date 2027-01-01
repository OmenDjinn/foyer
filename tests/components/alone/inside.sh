# Inside of the copy, as root: the two scripts of root on a system without any package of Foyer (../alone.sh)
# SPDX-License-Identifier: GPL-3.0-only
n=0 bad=0; S=/usr/local/lib/foyer-parts at=$S/controllers
ok() { n=$((n + 1)); if eval "$2"; then echo "ok   $1"; else bad=$((bad + 1)); echo "FAIL $1"; echo "${out-}" | sed 's/^/     /'; fi; }
sums() { (cd "$1" && find . -type f -printf '%P\0' | sort -z | xargs -0 sha256sum | sed 's/^\\//'); }
by_hand() { printf '#!/bin/sh\nset -- "" "" "" "${1:-all}" ""\n'; cat /in/root.sh; }
ip_() { out=$(sums "$2" | sh -c "$(cat /in/root.sh)" foyer-controllers "" "$1" "$2" 1 "$(by_hand)" 2>&1) && rc=0 || rc=$?; }
off() { out=$(sh -c "$(cat /in/root.sh)" foyer-controllers "" "" "" 1 "" 2>&1 </dev/null) && rc=0 || rc=$?; }
runs() { readlink "/proc/$(systemctl show -P MainPID inputplumber)/exe"; }
state() { { find /etc /usr/share /usr/local /usr/lib/systemd -xdev \( -type f -o -type l -o -type d \) ! -path '/etc/udev/hwdb.bin' ! -path '/etc/ld.so.cache' -printf '%p %y %m %u %l\n' | sort; } ; }
ask() { sudo -u player busctl --system "$@" 2>&1; }
. /etc/os-release; echo "$PRETTY_NAME, systemd $(systemctl --version | sed -n '1s/systemd \([^ ]*\).*/\1/p'), $(pkaction --version)"
state >/tmp/before
ip_ 0.85.0-6 /in/c/tree; ok "it is put in, in $SECONDS s" '[[ $rc == 0 && $(runs) == $at/0.85.0-6/bin/inputplumber ]]'
ok "it starts with the PC" '[[ $(systemctl is-enabled inputplumber) == enabled ]]'
ok "no unit is broken" '[[ -z $(systemctl list-units --failed --plain --no-legend | grep -i inputpl) ]] && systemd-analyze verify inputplumber.service 2>&1 | grep -i inputplumber | (! grep .)'
busctl tree org.shadowblip.InputPlumber >/dev/null 2>&1; ok "it answers on the system bus" '[[ $(busctl get-property org.shadowblip.InputPlumber /org/shadowblip/InputPlumber/Manager org.shadowblip.InputManager Version) == *0.85.0* ]]'
ok "it takes care of all controllers" '[[ $(busctl get-property org.shadowblip.InputPlumber /org/shadowblip/InputPlumber/Manager org.shadowblip.InputManager ManageAllDevices) == "b true" ]]'
ok "its files are of root, and nobody else can write them" '[[ -z $(find $at ! -user root -o -perm /022 ! -type l) ]]'
ok "the system knows its actions" 'pkaction --action-id org.shadowblip.InputManager.CreateCompositeDevice >/dev/null 2>&1 || [[ -n $(pkaction | grep shadowblip) ]]'
out=$(ask set-property org.shadowblip.InputPlumber /org/shadowblip/InputPlumber/Manager org.shadowblip.InputManager ManageAllDevices b false); ok "someone who may use sudo may set it up without a password" '[[ $(busctl get-property org.shadowblip.InputPlumber /org/shadowblip/InputPlumber/Manager org.shadowblip.InputManager ManageAllDevices) == "b false" ]]'
systemctl restart polkit; useradd -m guest 2>/dev/null; out=$(sudo -u guest busctl --system set-property org.shadowblip.InputPlumber /org/shadowblip/InputPlumber/Manager org.shadowblip.InputManager ManageAllDevices b true 2>&1)
ok "and somebody else not" '[[ $(busctl get-property org.shadowblip.InputPlumber /org/shadowblip/InputPlumber/Manager org.shadowblip.InputManager ManageAllDevices) == "b false" ]]'
ok "the rules for the devices are read" 'udevadm verify --no-summary $(grep "^etc/udev/rules" $at/files | sed "s#^#/#") >/tmp/v 2>&1 || ! grep -q error /tmp/v; systemd-hwdb query "inputplumber" >/dev/null; [[ -s /etc/udev/hwdb.bin ]]'
ip_ 0.85.0-7 /in/c2/tree; ok "the next one takes its place" '[[ $rc == 0 && $(runs) == $at/0.85.0-7/bin/inputplumber && -f /etc/udev/rules.d/62-new.rules && ! -e $at/0.85.0-6 ]]'
ip_ 0.85.0-8 /in/c3/tree; ok "one that does not start: the one before runs again" '[[ $rc == 3 && $(runs) == $at/0.85.0-7/bin/inputplumber && ! -e /etc/udev/rules.d/63-never.rules && -f /etc/udev/rules.d/62-new.rules ]]'
cp -r /in/c/tree /tmp/evil; echo x >>/tmp/evil/system/etc/udev/rules.d/55-8bitdo-u2-controller.rules
out=$(sums /in/c/tree | sh -c "$(cat /in/root.sh)" x "" 0.85.0-9 /tmp/evil 1 "" 2>&1) && rc=0 || rc=$?; ok "a changed file is refused" '[[ $rc == 2 && $(runs) == $at/0.85.0-7/bin/inputplumber ]]'
out=$(sums /in/r/tree/system | sh -c "$(cat /in/helper.sh)" x "" /in/r/tree/system "$(by_hand)" 2>&1) && rc=0 || rc=$?
ok "the recorder's helper has its right" '[[ $rc == 0 && $(getcap $S/recorder/bin/gsr-kms-server) == *cap_sys_admin*ep* && -f /etc/modprobe.d/foyer-recorder-nvidia.conf ]]'
out=$(sudo -u player /in/r/tree/bin/gpu-screen-recorder --version 2>&1); ok "the recorder starts: $out" '[[ $out == *6.2.2* ]]'
off; ok "the service is taken out" '[[ $rc == 0 && ! -e $at && -e $S/remove ]] && ! systemctl is-active -q inputplumber && ! systemctl is-enabled -q inputplumber 2>/dev/null'
ip_ 0.85.0-6 /in/c/tree; ok "and put in again" '[[ $rc == 0 && $(runs) == $at/0.85.0-6/bin/inputplumber ]]'
out=$(sh $S/remove 2>&1) && rc=0 || rc=$?; state >/tmp/after
ok "the file it leaves takes everything out, and the system is as it was" '[[ $rc == 0 && ! -e $S ]] && f() { grep -v "passwd\|shadow\|group\|subuid\|subgid\|guest" "$1"; }; comm -3 <(f /tmp/before) <(f /tmp/after) >/tmp/d; [[ ! -s /tmp/d ]]'
[[ ! -s /tmp/d ]] || cat /tmp/d
echo "$((n - bad)) of $n in $SECONDS s"; echo "$bad" >/out/bad

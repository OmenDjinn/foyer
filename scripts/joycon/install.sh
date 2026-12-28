#!/bin/bash
# Joy-Con pair support for lutris-console (EXPERIMENTAL, never run on real Joy-Cons yet).
# Run by the user, with sudo, once:  sudo scripts/joycon/install.sh [--no-polkit]
#
# What it does (undo with scripts/joycon/undo.sh):
#   1. links /etc/inputplumber/devices.d/61-lco-joycon.yaml to the Joy-Con pair device config of
#      InputPlumber (/usr/share/inputplumber/devices/61-nintendo_joycon_pair.yaml). If that file does
#      not exist the install stops: this InputPlumber has no Joy-Con pair config. Override the target
#      with JOYCON_CONFIG=/path/to/config.yaml.
#   2. writes the polkit rule /etc/polkit-1/rules.d/50-lco-inputplumber.rules, so members of wheel can
#      restart inputplumber.service without a password (the app asks systemd to restart it when the
#      Joy-Con row is switched). Skip with --no-polkit; the app then asks for a password each time.
#   3. writes the marker /etc/inputplumber/devices.d/.lco-joycon that the app reads.
# The app never runs sudo or pkexec; this script is the only privileged step. It does not restart
# InputPlumber: the app does that when the row is switched.
set -eu
DEVICES=${LCO_JOYCON_DEVICES:-/etc/inputplumber/devices.d}
RULES=${LCO_JOYCON_RULES:-/etc/polkit-1/rules.d}
TARGET=${JOYCON_CONFIG:-/usr/share/inputplumber/devices/61-nintendo_joycon_pair.yaml}
POLKIT=1
for a in "$@"; do
  case $a in
    --no-polkit) POLKIT=0 ;;
    *) echo "unknown option $a" >&2; exit 2 ;;
  esac
done
if [ "$(id -u)" -ne 0 ] && [ -z "${LCO_JOYCON_DEVICES:-}" ]; then
  echo "run with sudo (it writes to /etc)" >&2
  exit 1
fi
if [ ! -e "$TARGET" ]; then
  echo "no Joy-Con pair config at $TARGET: this InputPlumber does not have one, nothing installed" >&2
  exit 1
fi
mkdir -p "$DEVICES"
ln -sfn "$TARGET" "$DEVICES/61-lco-joycon.yaml"
if [ "$POLKIT" = 1 ]; then
  mkdir -p "$RULES"
  cat > "$RULES/50-lco-inputplumber.rules" <<'RULE'
// lutris-console: let the wheel group restart inputplumber.service (Joy-Con pairing toggle)
polkit.addRule(function(action, subject) {
    if (action.id == "org.freedesktop.systemd1.manage-units" &&
        action.lookup("unit") == "inputplumber.service" &&
        subject.isInGroup("wheel")) {
        return polkit.Result.YES;
    }
});
RULE
fi
printf 'installed=1\npolkit=%s\n' "$POLKIT" > "$DEVICES/.lco-joycon"
echo "installed: $DEVICES/61-lco-joycon.yaml -> $TARGET (polkit rule: $POLKIT)"
echo "InputPlumber reads it at its next restart; the app does that when you switch the row."

#!/bin/bash
# Removes exactly what scripts/joycon/install.sh made: the drop-in link, the marker and the polkit
# rule. Run with sudo:  sudo scripts/joycon/undo.sh
# Does not restart InputPlumber (switch the row off in the app first, or restart the unit yourself).
set -eu
DEVICES=${LCO_JOYCON_DEVICES:-/etc/inputplumber/devices.d}
RULES=${LCO_JOYCON_RULES:-/etc/polkit-1/rules.d}
if [ "$(id -u)" -ne 0 ] && [ -z "${LCO_JOYCON_DEVICES:-}" ]; then
  echo "run with sudo (it removes files from /etc)" >&2
  exit 1
fi
# the drop-in is removed only if it is a symlink (never a file somebody else wrote)
if [ -L "$DEVICES/61-lco-joycon.yaml" ]; then rm -f "$DEVICES/61-lco-joycon.yaml"; fi
rm -f "$DEVICES/.lco-joycon" "$RULES/50-lco-inputplumber.rules"
echo "removed the Joy-Con drop-in, its marker and the polkit rule"

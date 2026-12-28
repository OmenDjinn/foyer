#!/bin/bash
# Tests install-steam-plugin.sh --restart with a pretend Steam in throwaway homes; takes a second.
# SPDX-License-Identifier: GPL-3.0-only
# No real Steam is asked or started: pgrep, steam, systemd-run and setsid are stand-ins first on PATH.
# Every home is a new folder under one temp folder, which is left behind.
script=$(cd "$(dirname "$0")" && pwd -P)/install-steam-plugin.sh
T=$(mktemp -d "${TMPDIR:-/tmp}/steam-plugin-test.XXXXXX") || exit 1
echo "in $T"
fails=0 n=0
ok() { n=$((n + 1)); if eval "$2" >/dev/null 2>&1; then :; else fails=$((fails + 1)); echo "FAIL: $1"; fi; }

run() { # GAME-RUNNING(yes/no) [options]
  local game=$1; shift
  d=$(mktemp -d "$T/case.XXXXXX"); mkdir -p "$d/bin" "$d/home/.config/millennium"
  cfg=$d/home/.config/millennium/config.json
  echo '{"plugins":{"enabledPlugins":[]}}' >"$cfg"
  cat >"$d/bin/pgrep" <<E
#!/bin/sh
case "\$*" in *"reaper SteamLaunch"*) [ $game = yes ] ;; "-x steam") [ ! -e "$d/down" ] ;; *) exit 1 ;; esac
E
  printf '#!/bin/sh\necho "steam $*" >>"%s/calls"\n[ "$1" != -shutdown ] || : >"%s/down"\n' "$d" "$d" >"$d/bin/steam"
  printf '#!/bin/sh\nexit 0\n' >"$d/bin/systemd-run"
  cp "$d/bin/systemd-run" "$d/bin/setsid"
  chmod +x "$d"/bin/*
  out=$(env -i PATH="$d/bin:/usr/bin:/bin" HOME="$d/home" bash "$script" "$@" 2>&1); rc=$?
  calls=$(cat "$d/calls" 2>/dev/null)
}

run yes --restart
ok "a game runs: it says why and fails" '[[ $rc == 1 && $out == *"A game is running"* ]]'
ok "a game runs: Steam is not shut down" '[[ -z $calls ]]'
ok "a game runs: nothing is changed" '[[ $(cat "$cfg") == *"\"enabledPlugins\":[]"* && ! -e $d/home/.local ]]'
run yes --uninstall --restart
ok "a game runs: --uninstall leaves Steam alone too" '[[ $rc == 1 && -z $calls ]]'
run no --restart
ok "no game: Steam is restarted and the add-on installed" '[[ $rc == 0 && $calls == "steam -shutdown" && -f $d/home/.local/share/millennium/plugins/lutris-console/plugin.json ]]'

echo "$((n - fails)) of $n passed"
[ "$fails" -eq 0 ]

#!/usr/bin/env bash
# Installs (or removes) the "lutris-console" Millennium plugin that bridges Steam's launch prompts.
#
#   scripts/install-steam-plugin.sh              copy the plugin and enable it (Steam must not be running)
#   scripts/install-steam-plugin.sh --restart    shut Steam down, install, start Steam again (with its window)
#   scripts/install-steam-plugin.sh --uninstall  disable and remove it (also honours --restart)
#
# The plugin folder goes to ~/.local/share/millennium/plugins/lutris-console and the name is added to
# plugins.enabledPlugins in ~/.config/millennium/config.json. Millennium rewrites that file while Steam runs,
# so it is only edited while Steam is down, after a backup copy next to it.
#
# Installing also turns the "global_launch_options" plugin off (its folder stays): lutris-console puts the
# console's launch wrapper in front of every Steam game itself, and two plugins changing the launch options at
# the same step would undo each other. --uninstall leaves it off; turn it on again in Millennium's settings.
set -euo pipefail

here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
src="$here/../steam-plugin/lutris-console"
name="lutris-console"
replaced="global_launch_options"
data="${XDG_DATA_HOME:-$HOME/.local/share}"
conf="${XDG_CONFIG_HOME:-$HOME/.config}"
dest="$data/millennium/plugins/$name"
cfg="$conf/millennium/config.json"

restart=0
uninstall=0
for arg in "$@"; do
  case "$arg" in
    --restart) restart=1 ;;
    --uninstall) uninstall=1 ;;
    -h|--help)
      sed -n '2,14p' "${BASH_SOURCE[0]}" | sed 's/^# \{0,1\}//'
      exit 0
      ;;
    *)
      echo "unknown option: $arg" >&2
      exit 2
      ;;
  esac
done

command -v jq >/dev/null || { echo "jq is needed" >&2; exit 1; }

# While Steam only bootstraps or updates itself, its processes are 'bash /usr/lib/steam/steam', 'bash
# .../bin_steam.sh' and 'bash .../steam.sh' (the process NAME is bash). The pattern starts at the bash word and
# ends at one of those script names, so this installer and an editor with the word steam in its arguments do not
# match.
steam_running() {
  pgrep -x steam >/dev/null 2>&1 || pgrep -x steamwebhelper >/dev/null 2>&1 \
    || pgrep -f '^(/[^ ]*/)?bash( -[^ ]*)* [^ ]*/(bin_steam\.sh|steam\.sh|lib/steam/steam)( |$)' >/dev/null 2>&1
}

if [ "$uninstall" -eq 0 ]; then
  [ -f "$src/plugin.json" ] || { echo "plugin sources not found in $src" >&2; exit 1; }
  [ -f "$src/.millennium/Dist/index.js" ] || { echo "$src/.millennium/Dist/index.js is missing" >&2; exit 1; }
fi
[ -f "$cfg" ] || { echo "Millennium config not found: $cfg (is Millennium installed?)" >&2; exit 1; }

was_running=0
if steam_running; then
  was_running=1
  if [ "$restart" -eq 0 ]; then
    echo "Steam is running. Close it first, or pass --restart to let this script do it." >&2
    exit 1
  fi
  # every game Steam starts runs under "reaper SteamLaunch"; shutting Steam down would take it along
  if pgrep -f '(^|/)reaper SteamLaunch ' >/dev/null 2>&1; then
    echo "A game is running, and restarting Steam would close it. Quit the game, then try again. Nothing was changed." >&2
    exit 1
  fi
  echo "Shutting Steam down..."
  steam -shutdown >/dev/null 2>&1 || true
  for _ in $(seq 1 60); do
    steam_running || break
    sleep 1
  done
  if steam_running; then
    echo "Steam did not exit within 60 s; nothing was changed." >&2
    exit 1
  fi
fi

tmp="$(mktemp "$cfg.XXXXXX")"
trap 'rm -f -- "$tmp"' EXIT

# A backup only when the config really changes (every run used to leave a new copy). The two are compared as
# data, not as bytes: Millennium writes the file without a final newline and jq writes one, so the bytes always
# differ.
save_config() {
  jq -e . "$tmp" >/dev/null
  if [ "$(jq -S -c . "$tmp")" = "$(jq -S -c . "$cfg")" ]; then
    rm -f -- "$tmp"
    echo "The config needed no change."
    return 0
  fi
  # the process id makes the name unique: two changes in one second must not share (and overwrite) a backup
  local backup="$cfg.bak-$(date +%Y%m%d-%H%M%S)-$$"
  cp -p -- "$cfg" "$backup"
  echo "Backed up the config to $backup"
  mv -- "$tmp" "$cfg"
}

if [ "$uninstall" -eq 1 ]; then
  jq --arg n "$name" '.plugins.enabledPlugins = ((.plugins.enabledPlugins // []) | map(select(. != $n)))' "$cfg" >"$tmp"
  save_config
  rm -rf -- "${dest:?}"
  echo "Removed $dest and disabled $name."
  echo "Installing $name switches $replaced off when it was on; uninstalling does not switch it back on. To use it again, switch it on in Millennium's settings in Steam, or add \"$replaced\" to plugins.enabledPlugins in $cfg."
else
  had_replaced="$(jq -r --arg r "$replaced" '(.plugins.enabledPlugins // []) | index($r) != null' "$cfg")"
  jq --arg n "$name" --arg r "$replaced" \
    '.plugins.enabledPlugins = ((.plugins.enabledPlugins // []) | map(select(. != $r)) | if index($n) then . else . + [$n] end)' \
    "$cfg" >"$tmp"
  save_config
  [ "$had_replaced" = "true" ] && echo "Turned $replaced off (its folder stays; $name does its work now)."
  mkdir -p -- "$data/millennium/plugins"
  rm -rf -- "${dest:?}"
  mkdir -p -- "$dest"
  cp -a -- "$src/plugin.json" "$src/metadata.json" "$dest/"
  cp -a -- "$src/backend" "$dest/backend"
  mkdir -p -- "$dest/.millennium"
  cp -a -- "$src/.millennium/Dist" "$dest/.millennium/Dist"
  echo "Installed $name to $dest and enabled it."
fi

if [ "$restart" -eq 1 ] && [ "$was_running" -eq 1 ]; then
  # Not -silent: a silent start right after a shutdown came back with no login window and stayed
  # logged off for hours (2026-12-08 08:40 and 2026-12-11 08:09). Normal starts log in by themselves.
  echo "Starting Steam again..."
  if command -v systemd-run >/dev/null 2>&1; then
    systemd-run --user --quiet --collect steam >/dev/null 2>&1 \
      || setsid -f steam >/dev/null 2>&1 </dev/null
  else
    setsid -f steam >/dev/null 2>&1 </dev/null
  fi
elif [ "$was_running" -eq 0 ]; then
  echo "Steam is not running; the plugin loads at its next start."
fi

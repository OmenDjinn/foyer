#!/usr/bin/env bash
# Puts the Cyberpunk mods extension (extensions/cyberpunk-mods) into the user's own extensions folder. It does not come with Foyer:
# it is an extension like any other that the user adds, off until they turn it on, and Foyer's page Extensions can remove it.
# Usage: scripts/cyberpunk-mods.sh [--remove]
# Writes
#   $XDG_DATA_HOME/lutris-console/extensions/app.lutrisconsole.cyberpunk-mods/   (replaced as a whole)
#   $HOME/.local/lib/lutris-console/amethyst, msvc-runtime   (links to what it reads, 500 MB that stay where they are: the AppDir of
#                     Amethyst Mod Manager, from $LCO_AMETHYST_DIR, and the Windows runtime files, from $LCO_MSVC_RUNTIME. Only a
#                     missing or broken link is written, or one whose target was named in the variable)
# --remove takes out the folder and the links. The mods and the game are not touched: turn the mods off in Foyer first.
# SPDX-License-Identifier: GPL-3.0-only
set -euo pipefail
ROOT=$(cd "$(dirname "$0")/.." && pwd); FROM=$ROOT/extensions/cyberpunk-mods
ID=$(sed -n 's/^id *= *"\([A-Za-z0-9._-]*\)".*/\1/p' "$FROM/extension.toml" | head -1)
[[ -n $ID && $ID != .* ]] || { echo "no id in $FROM/extension.toml" >&2; exit 1; }
DIR=${XDG_DATA_HOME:-$HOME/.local/share}/lutris-console/extensions; LIB=$HOME/.local/lib/lutris-console
case ${1:-} in
  '') ;;
  --remove)
    [[ ! -d $DIR/$ID ]] || { rm -r -- "${DIR:?}/$ID"; echo "removed: $DIR/$ID"; }
    for l in amethyst msvc-runtime; do [[ ! -L $LIB/$l ]] || { rm -- "$LIB/$l"; echo "removed: $LIB/$l"; }; done
    exit 0;;
  *) echo "usage: $0 [--remove]" >&2; exit 2;;
esac
mkdir -p "$DIR"
# a hidden name beside its place: Foyer does not read it (never half a folder under the real name)
new=$DIR/.$ID.new.$$; trap 'rm -rf -- "${new:?}"' EXIT
mkdir "$new"; (cd "$FROM" && find . -name __pycache__ -prune -o -type f -exec install -Dm644 {} "$new/{}" \;)
[[ ! -e $DIR/$ID ]] || rm -r -- "${DIR:?}/$ID"
mv -T "$new" "$DIR/$ID"; echo "installed: $DIR/$ID"
link() { # NAME TARGET WHAT NAMED
  local at=$LIB/$1
  if [[ ! -e $2 ]]; then echo "warning: $3 not found at $2: the extension says so when it is opened" >&2
  elif [[ -e $at && ! -L $at ]]; then echo "left alone (not a link): $at" >&2
  elif [[ -e $at && -z $4 && $(readlink "$at") != "$2" ]]; then echo "left alone (points to $(readlink "$at")): $at" >&2
  else mkdir -p "$LIB"; ln -sfn "$2" "$at"; echo "link: $at -> $2"; fi
}
link amethyst "${LCO_AMETHYST_DIR:-$HOME/Dev/third-party/amethyst-mod-manager/2.6.6/AppDir}" "the mod engine (LCO_AMETHYST_DIR)" "${LCO_AMETHYST_DIR:-}"
link msvc-runtime "${LCO_MSVC_RUNTIME:-$HOME/Dev/third-party/framewarp-kit/msvc-runtime-14.52}" "the Windows runtime files (LCO_MSVC_RUNTIME)" "${LCO_MSVC_RUNTIME:-}"
echo "Foyer shows it in Settings, Extensions, Community, the next time it starts."

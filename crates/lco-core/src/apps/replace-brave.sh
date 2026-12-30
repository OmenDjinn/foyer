#!/bin/sh
# Puts Brave Origin, which Foyer's web browser and YouTube run in, in the place of the regular Brave.
# Foyer opens it in a terminal window after a question (crates/lco-core/src/apps/swap.rs). It can be run by hand, too.
#
#   sh replace-brave.sh          installs Brave Origin, then removes the regular Brave
#   sh replace-brave.sh --keep   installs Brave Origin and leaves the regular Brave
#
# Only packages change. What the two browsers keep in the home folder stays where it is.
# SPDX-License-Identifier: GPL-3.0-only
keep=
[ "${1-}" = --keep ] && keep=1

say() { printf '\n%s\n' "$*"; }
have() { command -v "$1" >/dev/null 2>&1; }
over() { # CODE TEXT
  say "$2"
  printf '\nPress Enter to close this window. '
  read -r _ || :
  exit "$1"
}
origin() { have brave-origin || have brave-origin-stable; }

# --- one kind of system each: put_in installs Brave Origin, old names the regular Brave's package, take_out removes it
if have pacman; then
  put_in() {
    if pacman -Si brave-origin-bin >/dev/null 2>&1; then
      sudo pacman -S --needed --noconfirm brave-origin-bin
    elif have paru; then
      paru -S --needed brave-origin-bin
    elif have yay; then
      yay -S --needed brave-origin-bin
    else
      say "Brave Origin comes from the AUR here. It is built in a folder of its own."
      sudo pacman -S --needed --noconfirm base-devel git &&
        dir=$(mktemp -d) &&
        git clone https://aur.archlinux.org/brave-origin-bin.git "$dir" &&
        (cd "$dir" && makepkg -si --needed)
    fi
  }
  # pacman also answers with the package that provides a name, so the same one may come twice
  old() { pacman -Qq brave-bin brave-browser 2>/dev/null | sort -u; }
  # no -s: what came with it may be needed by something else
  take_out() { sudo pacman -R --noconfirm "$@"; }
elif have apt-get; then
  put_in() { sudo apt-get update && sudo apt-get install -y brave-origin; }
  old() { dpkg-query -W -f='${db:Status-Status} ${Package}\n' brave-browser 2>/dev/null | sed -n 's/^installed //p'; }
  take_out() { sudo apt-get remove -y "$@"; }
elif have rpm-ostree; then
  over 1 "Foyer cannot change packages on this system. Install brave-origin and remove brave-browser with rpm-ostree."
elif have dnf; then
  put_in() { sudo dnf install -y brave-origin; }
  old() { rpm -q --qf '%{NAME}\n' brave-browser 2>/dev/null | grep -x brave-browser; }
  take_out() { sudo dnf remove -y "$@"; }
else
  over 1 "Foyer does not know this system's packages. Install Brave Origin from https://brave.com/origin/linux and remove the old Brave."
fi

echo "Foyer's web browser and YouTube now run in Brave Origin."
if origin; then
  say "Brave Origin is already here."
else
  say "Installing Brave Origin. If you are asked for your password, type it and press Enter; nothing shows while you type."
  put_in
  # judged by what is there, not by the exit code
  origin || over 1 "Brave Origin could not be installed, so nothing was removed. Update your system, then try again from Foyer."
fi
[ -z "$keep" ] || over 0 "Done. The regular Brave stays. You can go back to Foyer."

names=$(old)
[ -n "$names" ] || over 0 "Done. The old Brave is not here as a package of your system, so there was nothing to remove."
say "Removing the old Brave."
# shellcheck disable=SC2086 # package names, one word each
take_out $names
[ -z "$(old)" ] || over 1 "Brave Origin is ready, but the old Brave could not be removed. The lines above say why. Foyer works without it."
over 0 "Done. Brave Origin has taken the place of the old Brave. You can go back to Foyer."

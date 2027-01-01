#!/bin/bash
# Tests AppRun with a pretend image and throwaway homes; takes seconds.
#   packaging/appimage/test-apprun.sh          (SH=dash runs AppRun with another shell)
# SPDX-License-Identifier: GPL-3.0-only
# Every home is a new folder under one temp folder, which is left behind: nothing is deleted as a tree.
here=$(cd "$(dirname "$0")" && pwd -P)
T=$(mktemp -d "${TMPDIR:-/tmp}/apprun-test.XXXXXX") || exit 1
echo "in $T"
fails=0 n=0
ok() { n=$((n + 1)); if eval "$2" >/dev/null 2>&1; then :; else fails=$((fails + 1)); echo "FAIL: $1"; fi; }

I=$T/img
mkdir -p "$I/usr/bin" "$I/usr/share/applications" "$I/usr/share/icons/hicolor/scalable/apps" "$I/usr/share/lutris-console/scripts"
cp "$here/AppRun" "$I/AppRun"
cp "$here"/../org.lutrisconsole.{Console,Setup}.desktop "$I/usr/share/applications/"
cp "$here"/../org.lutrisconsole.{Console,Setup}.svg "$I/usr/share/icons/hicolor/scalable/apps/"
# every program of the pretend image says who it is, what it got and what it sees
for p in usr/bin/lutris-console usr/bin/foyer-setup usr/bin/lco-theme usr/share/lutris-console/scripts/install-steam-plugin.sh; do
  printf '#!/bin/sh\necho "%s $*"\nenv | grep -E "^(FOYER_SETUP_|APPDIR=|APPIMAGE=|ARGV0=|OWD=|LCO_)" | sort\nexit 0\n' "${p##*/}" >"$I/$p"
done
echo program >"$I/usr/bin/lco-steam-env"
chmod +x "$I"/AppRun "$I"/usr/bin/* "$I"/usr/share/lutris-console/scripts/*
image=$T/Foyer.AppImage; printf '#!/bin/sh\necho "$@" >"%s/started"\n' "$T" >"$image"; chmod +x "$image"

fresh() { H=$(mktemp -d "$T/home.XXXXXX"); }
# run [VAR=value...] -- [arguments]: AppRun with nothing of the real environment
run() {
  local v=()
  while [[ $1 != -- ]]; do v+=("$1"); shift; done; shift
  out=$(env -i PATH="$PATH" HOME="$H" "${v[@]}" ${SH:+"$SH"} "$I/AppRun" "$@" 2>&1); rc=$?
}
W=WAYLAND_DISPLAY=none
AI=(APPIMAGE="$image" APPDIR="$I" ARGV0=x OWD="$T")

fresh
run $W "${AI[@]}" --; ok "first start opens the wizard" '[[ $out == "foyer-setup "* ]]'
ok "the wizard gets the folder and the file" '[[ $out == *"FOYER_SETUP_IMAGE=$I"* && $out == *"FOYER_SETUP_APPIMAGE=$image"* ]]'
ok "the wizard gets no variable of the AppImage" '[[ $out != *$'"'"'\nAPPIMAGE='"'"'* && $out != *APPDIR=* && $out != *OWD=* && $out != *LCO_* ]]'
run $W "${AI[@]}" -- --foyer; ok "--foyer is Foyer on a first start" '[[ $out == "lutris-console "* ]]'
ok "Foyer gets the file under a name of its own, and nothing else" '[[ $out == "lutris-console "$'"'"'\n'"'"'"LCO_APPIMAGE=$image" ]]'
run $W LCO_APPIMAGE=/x -- --foyer; ok "not one that somebody else set" '[[ $out == "lutris-console " ]]'
run $W "${AI[@]}" FOYER_SETUP_IMAGE=/x FOYER_SETUP_APPIMAGE=/y -- --foyer; ok "Foyer gets no wizard variable" '[[ $out != *FOYER_SETUP_* ]]'
run $W -- --version; ok "options go to Foyer unchanged" '[[ $out == "lutris-console --version" ]]'
run $W -- --a "b c"; ok "other options never open the wizard" '[[ $out == "lutris-console --a b c" ]]'
mkdir -p "$H/.config/lutris-console"; : >"$H/.config/lutris-console/config.toml"
run $W --; ok "with settings: Foyer" '[[ $out == "lutris-console " ]]'
run $W -- --setup --x; ok "--setup opens the wizard" '[[ $out == "foyer-setup --x"* ]]'
fresh; mkdir -p "$H/.local/share/lutris-console"; : >"$H/.local/share/lutris-console/setup-done"
run $W --; ok "after the wizard: Foyer" '[[ $out == "lutris-console " ]]'
fresh; mkdir -p "$T/xc/lutris-console"; : >"$T/xc/lutris-console/config.toml"
run $W XDG_CONFIG_HOME="$T/xc" --; ok "XDG_CONFIG_HOME is followed" '[[ $out == "lutris-console " ]]'
# a wizard that opened by itself and was closed before the end
fresh; mkdir -p "$H/.config/lutris-console" "$H/.local/share/lutris-console"; : >"$H/.config/lutris-console/config.toml"
run $W --; ok "settings from before and no mark: Foyer" '[[ $out == "lutris-console " ]]'
run $W -- --setup; ok "asked for: the wizard is not told it opened by itself" '[[ $out == "foyer-setup "$'"'"'\n'"'"'* ]]'
K=$H/.local/share/lutris-console; : >"$K/setup-open"
run $W --; ok "unfinished: the wizard comes back" '[[ $out == "foyer-setup --by-itself"* ]]'
run $W -- --foyer; ok "unfinished: --foyer is Foyer" '[[ $out == "lutris-console " ]]'
run $W -- --setup; ok "unfinished: --setup as ever" '[[ $out == "foyer-setup "$'"'"'\n'"'"'* ]]'
run $W -- --version; ok "unfinished: options go to Foyer" '[[ $out == "lutris-console --version" ]]'
run --; ok "unfinished without a desktop: Foyer" '[[ $rc == 0 && $out == "lutris-console " ]]'
: >"$K/setup-done"
run $W --; ok "done, the mark left behind: Foyer" '[[ $out == "lutris-console " ]]'
fresh
run $W --; ok "the first start says it opened by itself" '[[ $out == "foyer-setup --by-itself"* ]]'
mkdir -p "$T/xd/lutris-console"; : >"$T/xd/lutris-console/setup-open"; mkdir -p "$H/.config/lutris-console"; : >"$H/.config/lutris-console/config.toml"
run $W XDG_DATA_HOME="$T/xd" --; ok "XDG_DATA_HOME is followed for the mark" '[[ $out == "foyer-setup --by-itself"* ]]'
run -- --setup; ok "no display: a sentence and no wizard" '[[ $rc == 1 && $out == "Foyer Setup needs a desktop"* && $out != *foyer-setup* ]]'
run DISPLAY=:9 -- --setup; ok "an X display is enough" '[[ $out == "foyer-setup "* ]]'

mkdir -p "$T/rel"; ln -s "$image" "$T/rel/link.AppImage"
run $W APPIMAGE=rel/link.AppImage OWD="$T" APPDIR="$I" -- --setup
ok "a relative path through a link is made absolute" '[[ $out == *"FOYER_SETUP_APPIMAGE=$image"* ]]'
ln -s "$I/AppRun" "$T/rel/AppRun"
out=$(env -i PATH="$PATH" HOME="$H" $W ${SH:+"$SH"} "$T/rel/AppRun" --setup 2>&1); ok "AppRun through a link finds the image" '[[ $out == *"FOYER_SETUP_IMAGE=$I"* ]]'
run $W APPIMAGE=/other.AppImage APPDIR=/elsewhere -- --setup
ok "another program's APPIMAGE is not taken" '[[ $out != *FOYER_SETUP_APPIMAGE* ]]'

run $W -- --theme-tool a; ok "--theme-tool" '[[ $out == "lco-theme a" ]]'
run $W -- --steam-addon --restart; ok "--steam-addon" '[[ $out == "install-steam-plugin.sh --restart"* && -x $H/.local/bin/lco-steam-env ]]'
run $W -- --steam-addon --uninstall; ok "--steam-addon --uninstall" '[[ ! -e $H/.local/bin/lco-steam-env ]]'

# --- the copy, in a home whose path has characters an Exec line must quote ---
# (not %: GLib looks for the program before it reads %% as %, so it starts no entry with one; see the check below)
odd() {
  H=$(mktemp -d "$T/odd.XXXXXX")/"ho me \$x \"q\" \\b \`t"; mkdir "$H"
  A=$H/.local/share/applications; C=$H/Applications/Foyer.AppImage
  S=$H/.local/share/icons/hicolor/scalable/apps
  all=("$A/org.lutrisconsole.Console.desktop" "$A/org.lutrisconsole.Setup.desktop" "$S/org.lutrisconsole.Console.svg" "$S/org.lutrisconsole.Setup.svg")
}
odd
run -- --install; ok "no AppImage: says so, writes nothing" '[[ $rc == 1 && $out == *"nothing to keep"* && ! -e $H/Applications && ! -e $H/.local ]]'
run "${AI[@]}" -- --install; ok "--install works" '[[ $rc == 0 ]] && cmp -s "$C" "$image" && [[ -x $C ]]'
ok "two entries and two icons, all marked" 'for f in "${all[@]}"; do grep -q X-Foyer-AppImage=true "$f" || exit 1; done'
ok "no half files left" '[[ -z $(find "$H" -name "*.new.*") ]]'
if command -v desktop-file-validate >/dev/null; then
  ok "the entries are valid" 'desktop-file-validate "${all[0]}" "${all[1]}"'
fi
ok "Foyer has the action Foyer Setup" 'grep -qx "Actions=Setup;" "${all[0]}" && grep -qx "\[Desktop Action Setup\]" "${all[0]}"'
ok "the window class is kept" 'grep -qx StartupWMClass=org.lutrisconsole.Console "${all[0]}"'
# GLib reads the Exec line as a launcher does, and starts the copy
if command -v gio >/dev/null; then
  for pair in 0:--foyer 1:--setup; do
    : >"$T/started"; env -i PATH="$PATH" HOME="$T" gio launch "${all[${pair%%:*}]}" >/dev/null 2>&1
    for _ in {1..30}; do [[ -s $T/started ]] && break; sleep 0.1; done
    ok "the menu entry starts the copy with ${pair#*:}" '[[ $(cat "$T/started") == "${pair#*:}" ]]'
  done
else
  echo "skipped: no gio, the Exec lines were not tried"
fi
run APPIMAGE="$C" APPDIR="$I" -- --install; ok "from the copy: only the entries" '[[ $rc == 0 && $out != *Copying* && $out == *Added:* ]]'
K=$H/.local/share/lutris-console; mkdir -p "$K/updates-appimage/0123456789abcdef/sets/x/tree" "$K/updates/sets"; : >"$K/updates-appimage/0123456789abcdef/sets/x/tree/f"; : >"$K/state.db"
run -- --uninstall; ok "--uninstall removes all of it" '[[ $rc == 0 && ! -e $C ]] && for f in "${all[@]}"; do [[ ! -e $f ]] || exit 1; done'
ok "and what its updates kept, but no data and nothing of a home copy" '[[ ! -e $K/updates-appimage && -e $K/state.db && -d $K/updates/sets ]]'
# the parts that were updated on their own: gone with the last Foyer, and what was the user's own comes back
P=$K/components/presentmon; V=$H/.local/share/vulkan/implicit_layer.d; L2=$V/VkLayer_presentmon.json
parts() { mkdir -p "$P/versions/1/tree" "$V"; : >"$P/versions/1/tree/f"; echo mine >"$P/kept-VkLayer_presentmon.json"; echo "{ \"library_path\": \"$P/current/tree/lib/x.so\" }" >"$L2"; echo other >"$V/other.json"; }
parts; run LCO_SYSTEM_BIN="$T/none" -- --uninstall; ok "--uninstall removes the parts and gives the user's file back" '[[ $rc == 0 && ! -e $K/components && $(cat "$L2") == mine && $(cat "$V/other.json") == other && -e $K/state.db ]]'
parts; mkdir -p "$T/sys"; : >"$T/sys/lutris-console"; run LCO_SYSTEM_BIN="$T/sys" -- --uninstall; ok "not while another Foyer uses them" '[[ $rc == 0 && -e $P/versions/1/tree/f && $(cat "$L2") != mine ]]'
# Foyer takes them out itself where it can; a part that has to stay keeps Foyer too
cp "$I/usr/bin/lutris-console" "$T/was"
prog() { printf '#!/bin/sh\n[ "$*" = "--components leave" ] || exit 9\n%s\n' "$1" >"$I/usr/bin/lutris-console"; }
: >"$C"; prog 'echo "SCSKiller: close your games."; exit 3'
run LCO_SYSTEM_BIN="$T/none" -- --uninstall; ok "a part that must stay keeps Foyer" '[[ $rc == 1 && -e $P/versions/1/tree/f && -e $C && $out == *"close your games"* && $out == *"run this again"* ]]'
prog "rm -r '${K//\'/}/components'"
run LCO_SYSTEM_BIN="$T/none" -- --uninstall; ok "and else they go" '[[ $rc == 0 && ! -e $K/components && ! -e $C && $(cat "$L2") != mine ]]'
cp "$T/was" "$I/usr/bin/lutris-console"
rm -r "$V"
mkdir "$H/theirs"; : >"$H/theirs/f"; ln -s "$H/theirs" "$K/updates-appimage"
run -- --uninstall; ok "a link there is left alone" '[[ -L $K/updates-appimage && -e $H/theirs/f ]]'

# a download that is started again after the copy has updated itself
says() { printf '#!/bin/sh\n[ "$1" = --version ] && echo "lutris-console %s"\nexit 0\n' "$1" >"$2"; chmod +x "$2"; }
keep=$T/lutris-console; mv "$I/usr/bin/lutris-console" "$keep"; says 0.9.0 "$I/usr/bin/lutris-console"
odd; mkdir -p "${C%/*}"; says 0.10.0 "$C"; before=$(cat "$C")
run "${AI[@]}" -- --install; ok "a newer copy stays, and its entries come" '[[ $rc == 0 && $(cat "$C") == "$before" && $out == *"newer Foyer already, 0.10.0"* && -f ${all[0]} && -f ${all[1]} ]]'
for v in 0.8.0 0.9.0 0.9 0.9.0-rc.1; do
  says $v "$C"; run "${AI[@]}" -- --install; ok "$v is replaced by 0.9.0" '[[ $rc == 0 ]] && cmp -s "$C" "$image"'
done
says 0.10.0-rc.1 "$C"; before=$(cat "$C")
run "${AI[@]}" -- --install; ok "a newer test version stays" '[[ $rc == 0 && $(cat "$C") == "$before" && $out == *"newer Foyer already, 0.10.0-rc.1"* ]]'
says 0.9.0-rc.2 "$I/usr/bin/lutris-console"
says 0.9.0-rc.10 "$C"; before=$(cat "$C")
run "${AI[@]}" -- --install; ok "so does a newer one of two test versions" '[[ $rc == 0 && $(cat "$C") == "$before" ]]'
says 0.9.0-rc.1 "$C"
run "${AI[@]}" -- --install; ok "the older one is replaced" '[[ $rc == 0 ]] && cmp -s "$C" "$image"'
says 0.9.0 "$I/usr/bin/lutris-console"
# where nothing can be mounted: the runtime says so on the standard output, and unpacks when it is told to
says 0.10.0 "$T/unpacked"
printf '#!/bin/sh\n[ -z "$APPIMAGE_EXTRACT_AND_RUN" ] || exec "%s" "$@"\necho "Cannot mount AppImage, please check your FUSE setup."\nexit 127\n' "$T/unpacked" >"$C"
before=$(cat "$C")
run "${AI[@]}" -- --install; ok "a newer copy stays where nothing can be mounted" '[[ $rc == 0 && $(cat "$C") == "$before" && $out == *"newer Foyer already, 0.10.0"* ]]'
printf '#!/bin/sh\nexit 1\n' >"$C"
run "${AI[@]}" -- --install; ok "a copy that says nothing is replaced" '[[ $rc == 0 ]] && cmp -s "$C" "$image"'
mv "$keep" "$I/usr/bin/lutris-console"

H=$(mktemp -d "$T/pc.XXXXXX")/'a %f b'; mkdir "$H"
run "${AI[@]}" -- --install; ok "a % is written as %%" 'grep -q "a %%f b/Applications" "$H/.local/share/applications/org.lutrisconsole.Setup.desktop"'

# somebody else's files of the same names (a user install of Foyer) stay
odd; mkdir -p "$A" "$S"; echo theirs >"${all[0]}"; echo theirs >"${all[2]}"
run "${AI[@]}" -- --install; ok "their entry and icon stay, and it says so" '[[ $rc == 0 && $(cat "${all[0]}") == theirs && $(cat "${all[2]}") == theirs && $out == *"Left as it is"* ]]'
ok "the rest is added" '[[ -x $C && -f ${all[1]} && -f ${all[3]} ]]'
run -- --uninstall; ok "--uninstall leaves their files" '[[ $(cat "${all[0]}") == theirs && $(cat "${all[2]}") == theirs && ! -e ${all[1]} && ! -e $C ]]'
odd; mkdir -p "$A"; ln -s /nowhere "${all[0]}"
run "${AI[@]}" -- --install; ok "a link there is left alone" '[[ -L ${all[0]} ]]'
# run by the wizard, which hands its programs no FOYER_SETUP_ variable
wizard_install() { # IMAGE the wizard says it is in
  env -i PATH="$PATH" HOME="$H" FOYER_SETUP_IMAGE="$1" FOYER_SETUP_APPIMAGE="$image" \
    bash -c 'env -u FOYER_SETUP_IMAGE -u FOYER_SETUP_APPIMAGE '"${SH:-}"' "$0" --install; exit $?' "$I/AppRun" >/dev/null 2>&1
}
odd; wizard_install "$I"; ok "--install from the wizard finds the AppImage" '[[ -x $C ]] && cmp -s "$C" "$image"'
odd; wizard_install /another; ok "a wizard of another image is not believed" '[[ ! -e $C ]]'

# --- the login entry the wizard wrote while running from the download ---
login() { # MARK-LINE
  odd; L=$H/.config/autostart/foyer.desktop; mkdir -p "${L%/*}"
  printf '[Desktop Entry]\nType=Application\nName=Foyer\nExec="/gone/Foyer-new.AppImage" --foyer\n%s' "$1" >"$L"
}
login $'X-Foyer-AppImage=true\n'
run "${AI[@]}" -- --install
ok "the login entry starts the copy" '[[ $rc == 0 && $(grep "^Exec=" "$L") == "$(grep -m1 "^Exec=" "${all[0]}")" ]] && grep -qx "Name=Foyer" "$L"'
ok "no half files by the login entry" '[[ -z $(find "$H" -name "*.new.*") ]]'
run -- --uninstall; ok "--uninstall removes the login entry" '[[ ! -e $L ]]'
login ""; before=$(cat "$L")
run "${AI[@]}" -- --install; ok "a hand-made login entry is left as it is" '[[ $(cat "$L") == "$before" ]]'
run -- --uninstall; ok "--uninstall leaves a hand-made login entry" '[[ $(cat "$L") == "$before" ]]'
login $'X-Foyer-AppImage=true\n'; before=$(cat "$L")
run -- --uninstall; ok "--uninstall leaves a login entry that starts another file" '[[ $(cat "$L") == "$before" ]]'
login $'X-Foyer-AppImage=true\n'; mv "$L" "$H/elsewhere"; ln -s "$H/elsewhere" "$L"; before=$(cat "$L")
run "${AI[@]}" -- --install; ok "a login entry that is a link is left alone" '[[ -L $L && $(cat "$L") == "$before" ]]'
login $'X-Foyer-AppImage=true\n'
run "${AI[@]}" XDG_CONFIG_HOME="$H/cfg" -- --install
ok "XDG_CONFIG_HOME is followed for the login entry" '[[ $(cat "$L") == *Foyer-new* ]]'

# --- a system that is too old: a stand-in says so, and stand-ins catch every window ---
old=$T/oldsys; mkdir "$old"
printf '#!/bin/sh\necho "glibc 2.36"\n' >"$old/getconf"
for p in kdialog zenity notify-send; do
  printf '#!/bin/sh\necho "$*" >>"%s/said.%s"\n' "$T" "$p" >"$old/$p"
done
chmod +x "$old"/*
O=(PATH="$old:$PATH")
fresh
run $W "${O[@]}" --; ok "too old: nothing of the image is started" '[[ $rc == 1 && $out != *foyer-setup* && $out != *lutris-console\ * ]]'
ok "too old: said on stderr, with both numbers" '[[ $out == *"KDE Plasma 6 and glibc 2.38 or newer"*"has glibc 2.36"*"Kubuntu 24.10"* ]]'
ok "too old: said in a window" 'grep -q "glibc 2.38" "$T/said.kdialog"'
ok "one window is enough" '[[ ! -e $T/said.zenity && ! -e $T/said.notify-send ]]'
printf '#!/bin/sh\nexit 1\n' >"$old/kdialog"
run $W "${O[@]}" -- --foyer; ok "without kdialog: zenity" 'grep -q "glibc 2.38" "$T/said.zenity"'
printf '#!/bin/sh\nexit 1\n' >"$old/zenity"
run $W "${O[@]}" -- --setup; ok "without both: a notice" 'grep -q "glibc 2.38" "$T/said.notify-send"'
run "${O[@]}" -- --install; ok "too old: nothing is kept" '[[ $rc == 1 && ! -e $H/Applications ]]'
run "${O[@]}" -- --uninstall; ok "too old: --uninstall still works" '[[ $rc == 0 ]]'
printf '#!/bin/sh\necho "glibc 2.38"\n' >"$old/getconf"
run $W "${O[@]}" -- --foyer; ok "just new enough" '[[ $out == "lutris-console "* ]]'

echo "$((n - fails)) of $n passed"
(( fails == 0 ))

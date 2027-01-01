#!/bin/bash
# Tests scripts/install.sh and uninstall.sh against a FAKE home (never the real one).
#   tests/install-test.sh   (builds the release binary first, so it always tests the current code)
set -u
ROOT=$(cd "$(dirname "$0")/.." && pwd)
REAL_HOME=$(getent passwd "$(id -un)" | cut -d: -f6)  # the real home, not a fixture HOME
# the installer needs the app AND the theme checker; a failed build stops here, its log tail is shown only then
LOG=$ROOT/target/install-test-build.log; mkdir -p "$ROOT/target"
(cd "$ROOT" && nice -n 15 cargo build --release -p lco-ui -p lco-themes -p lco-core -p lco-parts -p lco-spotify -j "${JOBS:-3}" >"$LOG" 2>&1) || { tail -20 "$LOG" >&2; echo "release build failed" >&2; exit 2; }
[[ -x $ROOT/target/release/lutris-console && -x $ROOT/target/release/lco-theme ]] || { echo "no release binary or lco-theme after the build" >&2; exit 2; }
T=$ROOT/target/install-test; rm -rf "$T"; mkdir -p "$T/data" "$T/config"
# canary: the caller's XDG state and cache folders (set to files of this test, never the user's real ones). The
# uninstaller must work in the fake home only, so these must survive `uninstall --purge --yes` (r22-AW-12)
CAN=$ROOT/target/install-canary; rm -rf "$CAN"; mkdir -p "$CAN/state/lutris-console" "$CAN/cache/lutris-console"
echo keep >"$CAN/state/lutris-console/canary"; echo keep >"$CAN/cache/lutris-console/canary"
export XDG_STATE_HOME=$CAN/state XDG_CACHE_HOME=$CAN/cache
run() { env HOME="$T" XDG_DATA_HOME="$T/data" XDG_CONFIG_HOME="$T/config" XDG_STATE_HOME="$T/state" XDG_CACHE_HOME="$T/cache" "$ROOT/scripts/$1" "${@:2}"; }
fail=0; chk() { if eval "$2"; then echo "ok   $1"; else echo "FAIL $1"; fail=1; fi; }
# checks that belong to a spec id (10.6: the step prints `PASS <id>` at the end when all of them passed)
declare -A ID_FAIL=([install_refuses_e2e_binary]=0 [install_test_helper_runs]=0)
chk_id() { # id what condition
  if eval "$3"; then echo "ok   $2"; else echo "FAIL $2"; fail=1; ID_FAIL[$1]=1; fi; }
run install.sh --no-build; chk "the widget library is installed" "[[ -f $T/data/lutris-console/shipped-themes/lco/api.slint ]]"
chk "lco-theme is installed next to the app and runs" "[[ -x $T/.local/bin/lco-theme ]] && $T/.local/bin/lco-theme list >/dev/null 2>&1"
SH=$T/data/lutris-console/shipped-themes
# no old console theme is shipped any more (deleted 2026-12-19): shipped-themes holds the library lco/ and the themes that come
# with the console, whole; a folder of themes/ whose name starts with _ is a test theme and stays out
WANT_THEMES="iris lumen"
chk "shipped-themes holds the library lco/ and $WANT_THEMES, nothing else" "[[ \$(cd $SH && LC_ALL=C ls | tr '\n' ' ') == 'iris lco lumen ' ]]"
for th in $WANT_THEMES; do chk "the theme $th is installed whole" "diff -rq $ROOT/themes/$th $SH/$th >/dev/null 2>&1"; done
chk "the NXE theme and its library are installed whole" "diff -rq $ROOT/nxe $T/data/lutris-console/shipped-nxe >/dev/null 2>&1"
mkdir -p "$T/data/lutris-console/nxe/avatars"; echo mine >"$T/data/lutris-console/nxe/avatars/look.toml"   # the user's own files of NXE
chk "install ok" "[[ -x $T/.local/bin/lutris-console && -f $T/data/applications/org.lutrisconsole.Console.desktop && -f $T/data/icons/hicolor/scalable/apps/org.lutrisconsole.Console.svg ]]"
chk "lco-theme is installed and runs" "[[ -x $T/.local/bin/lco-theme ]] && $T/.local/bin/lco-theme screens | grep -q home"
# the helper (spec 4.4, 12.1): its entry file and its package, exactly the shipped files, at the one path the
# binary looks in
HD=$T/data/lutris-console/helper
WANT_HELPER=$(cd "$ROOT/helper" && { echo lco_lutris_helper.py; find lco_helper -name __pycache__ -prune -o -type f -name '*.py' -print; } | sort)
GOT_HELPER=$(cd "$HD" 2>/dev/null && find . -type f | sed 's|^\./||' | sort)
chk_id install_test_helper_runs "the helper is installed: exactly its entry file and the lco_helper package" "[[ -f $HD/lco_lutris_helper.py && -f $HD/lco_helper/__init__.py && \"\$WANT_HELPER\" == \"\$GOT_HELPER\" ]]"
chk_id install_test_helper_runs "install.sh --helper-path names the installed helper" "[[ \$(run install.sh --helper-path) == $HD/lco_lutris_helper.py ]]"
chk_id install_test_helper_runs "the installed binary looks for it there (one path)" "[[ \$(env HOME=$T XDG_DATA_HOME=$T/data $T/.local/bin/lutris-console --helper-path) == $HD/lco_lutris_helper.py ]]"
chk_id install_test_helper_runs "the manifest lists the helper files" "[[ \$(grep -c '  $HD/' $T/data/lutris-console/manifest) -eq \$(wc -l <<<\"\$WANT_HELPER\") ]]"
# an installed checker reads /usr/share and shipped-themes only, never the source checkout
LISTED=$(env -i HOME="$T" XDG_DATA_HOME="$T/data" XDG_CONFIG_HOME="$T/config" "$T/.local/bin/lco-theme" list 2>&1)
for th in $WANT_THEMES; do
  chk "installed lco-theme finds $th in shipped-themes" "grep -q '^$th .*builtin.*ok.*shipped-themes' <<<\"\$LISTED\""
done
chk "installed lco-theme does not read the source checkout" "! grep -q '$ROOT/themes' <<<\"\$LISTED\""
# an upgrade (a changed binary) keeps every file of the user: state.db with its -wal, cache.db, config.toml, the
# user themes and extensions. Planted before the upgrade, compared by checksum, size and mtime after it.
U=$T/data/lutris-console; mkdir -p "$U/themes/mine" "$U/extensions/e" "$U/ext-data/e" "$T/config/lutris-console/themes" "$T/cache/lutris-console"
echo state >"$U/state.db"; echo wal >"$U/state.db-wal"; echo shm >"$U/state.db-shm"; echo cache >"$T/cache/lutris-console/cache.db"
# the helper's own data: its Lutris cache and log, its yml backups, journal and locks (spec 4.4, 4.8)
mkdir -p "$U/helper-cache/lutris" "$U/backups/games/g1-00000000000000aa" "$U/backups/journal" "$U/backups/locks"
echo log >"$U/helper-cache/lutris/lutris.log"; echo yml >"$U/backups/games/g1-00000000000000aa/20261124T000000Z-001__a-1.yml"
echo '{}' >"$U/backups/journal/g1-00000000000000aa.jsonl"; echo snap >"$U/backups/pga-snap.0000.20261124T000000Z.001"
echo cfg >"$T/config/lutris-console/config.toml"; echo th >"$T/config/lutris-console/themes/x.toml"; echo mine >"$U/themes/mine/theme.toml"
echo ext >"$U/extensions/e/extension.toml"; echo d >"$U/ext-data/e/store"
userdata() { find "$U" "$T/config/lutris-console" "$T/cache/lutris-console" -type f ! -path "$U/shipped-themes/*" ! -path "$U/shipped-nxe/*" ! -path "$U/shipped-extensions/*" ! -path "$U/shipped-components/*" ! -path "$U/helper/*" ! -path "$U/updates/*" ! -path "$U/manifest" -printf '%p %s %T@ ' -exec sha256sum {} \; | sort; }
BEFORE=$(userdata)
mkdir -p "$T/newbin"; cp "$ROOT/target/release/lutris-console" "$ROOT/target/release/lco-theme" "$T/newbin/"; echo "upgrade" >>"$T/newbin/lutris-console"
run install.sh --no-build --binary "$T/newbin/lutris-console" >/dev/null 2>&1; chk "an upgrade with a changed binary installs it" "cmp -s $T/newbin/lutris-console $T/.local/bin/lutris-console"
chk "the upgrade left state.db, cache.db, config.toml, the user themes and extensions as they were" "[[ -n \"\$BEFORE\" && \"\$(userdata)\" == \"\$BEFORE\" ]]"
chk "the upgrade left backups/ (snapshots, yml backups, journal) and helper-cache/ as they were" "grep -q helper-cache/lutris/lutris.log <<<\"\$BEFORE\" && grep -q backups/journal <<<\"\$BEFORE\""
# a plain uninstall keeps them too, and takes the helper with its byte-code
mkdir -p "$U/helper/lco_helper/__pycache__"; echo pyc >"$U/helper/lco_helper/__pycache__/wire.cpython-314.pyc"
chk "no extension comes with Foyer" "[[ ! -e $U/shipped-extensions ]] && ! grep -q -e shipped-extensions -e cyberpunk $U/manifest"
# one that an older install brought
old_ext() { local d=$U/shipped-extensions/app.old; mkdir -p "$d/__pycache__"; echo pyc >"$d/__pycache__/a.cpython-314.pyc"; echo old >"$d/main.py"
  echo "$(sha256sum "$d/main.py" | cut -d' ' -f1)  $d/main.py" >>"$U/manifest"; }
old_ext
# what Foyer's own updates keep: the version before, a download, its state
mkdir -p "$U/updates/sets/00112233445566aa/tree/bin"; echo old >"$U/updates/sets/00112233445566aa/tree/bin/lutris-console"; echo part >"$U/updates/x.part"; echo '{}' >"$U/updates/state.json"
# a folder there that is a link to one of the user's own: even a line with the right checksum does not make it Foyer's
mkdir -p "$T/away"; echo keep >"$T/away/f"; ln -sfn "$T/away" "$T/.local/lib/lutris-console/amethyst" # (-n: never into a folder that such a link points to)
echo "$(sha256sum "$T/away/f" | cut -d' ' -f1)  $T/.local/lib/lutris-console/amethyst/f" >>"$U/manifest"
run uninstall.sh >/dev/null 2>&1
chk "uninstall keeps state.db, backups/, helper-cache/ and the user's files" "[[ \"\$(userdata)\" == \"\$BEFORE\" ]]"
chk_id install_test_helper_runs "uninstall removes the helper folder, byte-code included" "[[ ! -e $U/helper ]]"
chk "uninstall removes the shipped extensions, byte-code included" "[[ ! -e $U/shipped-extensions ]]"
chk "uninstall removes the updater's folder" "[[ ! -e $U/updates ]]"
chk "uninstall removes the programs Foyer brings, and nothing in the folders that are links" "[[ -f $T/away/f && -z \$(find $T/.local/lib/lutris-console -type f) ]]"
rm "$T/.local/lib/lutris-console/amethyst"
run install.sh --no-build --binary "$T/newbin/lutris-console" >/dev/null 2>&1
chk_id install_test_helper_runs "a reinstall after the uninstall puts the helper back" "[[ -f $U/helper/lco_lutris_helper.py ]]"
# an update of Foyer's own that was stopped half way: some files are the new version's, one is new, copies wait beside their
# places. The manifest knows nothing of that, the list of the new version does (docs/updates.md)
half_update() {
  local d=$U/updates/sets/0011223344556677 n=$U/shipped-nxe/nxe f
  mkdir -p "$d"; echo '{"format":1}' >"$U/updates/swap.json"
  echo "of the update" >>"$n/theme.toml"; echo "only in the update" >"$n/only-new.slint"; echo waits >"$n/.lco-swap-7"
  { printf '{\n  "format": 1,\n  "files": {\n'
    for f in theme.toml only-new.slint; do
      printf '    "share/lutris-console/shipped-nxe/nxe/%s": {\n      "sha256": "%s",\n      "size": 1\n    },\n' "$f" "$(sha256sum "$n/$f" | cut -d' ' -f1)"; done
    printf '    "bin/lco-none": {\n      "sha256": "%064d",\n      "size": 1\n    }\n  }\n}\n' 0; } >"$d/release.json"
}
half_update; run install.sh --no-build --binary "$T/newbin/lutris-console" >/dev/null 2>&1; rc=$?
chk "an install over an update that was stopped half way is not refused" "[[ $rc -eq 0 ]] && cmp -s $U/shipped-nxe/nxe/theme.toml $ROOT/nxe/nxe/theme.toml"
rm -r -- "$U/updates"; echo "by hand" >>"$U/shipped-nxe/nxe/theme.toml"
run install.sh --no-build --binary "$T/newbin/lutris-console" >/dev/null 2>&1; rc=$?; chk "a file that somebody changed is still refused" "[[ $rc -ne 0 ]]"
cp "$ROOT/nxe/nxe/theme.toml" "$U/shipped-nxe/nxe/theme.toml"; rm -f "$U/shipped-nxe/nxe/only-new.slint" "$U/shipped-nxe/nxe/.lco-swap-7"
half_update; OUT=$(run uninstall.sh 2>&1)
chk "an uninstall after an update that was stopped half way leaves nothing of it" "[[ ! -e $U/shipped-nxe && ! -e $U/updates ]] && ! grep -q 'left alone' <<<\"\$OUT\""
run install.sh --no-build --binary "$T/newbin/lutris-console" >/dev/null 2>&1
run install.sh --no-build >/dev/null; chk "reinstall over own files ok" "[[ \$? -eq 0 ]]"
# a file of an older install that is no longer shipped is removed when unchanged
echo old >"$T/data/lutris-console/shipped-themes/lco/old-screen.slint"; echo "$(sha256sum "$T/data/lutris-console/shipped-themes/lco/old-screen.slint" | cut -d' ' -f1)  $T/data/lutris-console/shipped-themes/lco/old-screen.slint" >>"$T/data/lutris-console/manifest"
run install.sh --no-build >/dev/null; chk "stale shipped file removed" "[[ ! -e $T/data/lutris-console/shipped-themes/lco/old-screen.slint ]]"
chk "the manifest no longer names the removed file" "! grep -q old-screen.slint $T/data/lutris-console/manifest"
run install.sh --no-build >/dev/null; chk "a second reinstall keeps it out of the manifest" "! grep -q old-screen.slint $T/data/lutris-console/manifest"
old_ext; rm -r "$U/shipped-extensions/app.old/__pycache__"; run install.sh --no-build >/dev/null 2>&1
chk "an extension that an older install brought goes out at the next install" "[[ ! -e $U/shipped-extensions/app.old ]] && ! grep -q shipped-extensions $U/manifest"
# Cyberpunk Mods has a script of its own, and is then an extension of the user's: neither install.sh nor uninstall.sh touches it
CP=$U/extensions/app.lutrisconsole.cyberpunk-mods; mkdir -p "$T/engine" "$T/runtime"
cpm() { env LCO_AMETHYST_DIR="$T/engine" LCO_MSVC_RUNTIME="$T/runtime" HOME="$T" XDG_DATA_HOME="$T/data" "$ROOT/scripts/cyberpunk-mods.sh" "$@"; }
cpm >/dev/null; chk "cyberpunk-mods.sh puts it among the user's extensions, whole" "diff -r -x __pycache__ $ROOT/extensions/cyberpunk-mods $CP && [[ -d $T/.local/lib/lutris-console/amethyst/. && -d $T/.local/lib/lutris-console/msvc-runtime/. ]]"
echo mine >"$CP/main.py"; cpm >/dev/null 2>&1; chk "a second time it brings the newest files, and leaves nothing beside them" "cmp -s $ROOT/extensions/cyberpunk-mods/main.py $CP/main.py && [[ \$(ls -A $U/extensions | grep -c cyberpunk) == 1 ]]"
run install.sh --no-build >/dev/null 2>&1; chk "install.sh leaves it alone" "diff -r -x __pycache__ $ROOT/extensions/cyberpunk-mods $CP && [[ -L $T/.local/lib/lutris-console/amethyst ]]"
cpm --remove >/dev/null; chk "cyberpunk-mods.sh --remove takes it and its links out, not what they point to" "[[ ! -e $CP && ! -L $T/.local/lib/lutris-console/amethyst && ! -L $T/.local/lib/lutris-console/msvc-runtime && -d $T/engine && -d $T/runtime ]]"
# the same for a module of the helper an older install shipped (the helper folder is an install root)
echo old >"$U/helper/lco_helper/old_module.py"; echo "$(sha256sum "$U/helper/lco_helper/old_module.py" | cut -d' ' -f1)  $U/helper/lco_helper/old_module.py" >>"$T/data/lutris-console/manifest"
run install.sh --no-build >/dev/null 2>&1
chk_id install_test_helper_runs "a helper module an older install shipped is removed by the upgrade" "[[ ! -e $U/helper/lco_helper/old_module.py ]] && ! grep -q old_module.py $T/data/lutris-console/manifest"
# r22-AW-11: a hostile manifest line (a path outside the install roots, or with '..') with a
# matching hash is never deleted by install or uninstall
mkdir -p "$T/outside"; echo victim >"$T/outside/v1"; echo victim >"$T/outside/v2"
H=$(sha256sum "$T/outside/v1" | cut -d' ' -f1)
echo "$H  $T/outside/v1" >>"$T/data/lutris-console/manifest"
echo "$H  $T/data/lutris-console/../../outside/v2" >>"$T/data/lutris-console/manifest"
# the user's own files under the data folder are not install roots either, even with their real checksum
for f in state.db backups/pga-9.db ext-data/e/store extensions/e/extension.toml themes/mine/theme.toml; do
  mkdir -p "$(dirname "$U/$f")"; echo "mine $f" >"$U/$f"; echo "$(sha256sum "$U/$f" | cut -d' ' -f1)  $U/$f" >>"$T/data/lutris-console/manifest"
done
run install.sh --no-build >/dev/null 2>&1
chk "install does not delete a manifest path outside its roots or with '..'" "[[ -f $T/outside/v1 && -f $T/outside/v2 ]]"
chk "install does not delete the user's files under the data folder named by a manifest line" "[[ -f $U/state.db && -f $U/backups/pga-9.db && -f $U/ext-data/e/store && -f $U/extensions/e/extension.toml && -f $U/themes/mine/theme.toml ]]"
for f in state.db backups/pga-9.db ext-data/e/store extensions/e/extension.toml themes/mine/theme.toml; do echo "$(sha256sum "$U/$f" | cut -d' ' -f1)  $U/$f" >>"$T/data/lutris-console/manifest"; done
echo "$H  $T/outside/v1" >>"$T/data/lutris-console/manifest"
echo "$H  $T/data/lutris-console/../../outside/v2" >>"$T/data/lutris-console/manifest"
cp "$T/data/lutris-console/manifest" "$T/manifest.hostile"
run uninstall.sh >/dev/null 2>&1
chk "uninstall does not delete them either" "[[ -f $T/outside/v1 && -f $T/outside/v2 ]]"
chk "uninstall does not delete the user's files under the data folder either" "[[ -f $U/state.db && -f $U/backups/pga-9.db && -f $U/ext-data/e/store && -f $U/extensions/e/extension.toml && -f $U/themes/mine/theme.toml ]]"
rm -rf "$U/backups" "$U/ext-data" "$U/extensions" "$U/themes" "$U/state.db" "$U/state.db-wal" "$U/state.db-shm"
cp "$T/manifest.hostile" "$T/data/lutris-console/manifest"; run install.sh --no-build >/dev/null 2>&1
# r22-AW-10: an old manifest line whose path is only the START of a new path (foo, foo.bak) is not
# "listed": an interrupted install must keep it. Each shipped path minus its last character is
# planted, then an install stops one file short.
# the lines the hostile steps planted stay in the manifest (ignored, never trusted): drop them, so the
# count below is the shipped files and the interruption comes before the last one
grep -v -e "outside/" -e "$U/state.db" -e "$U/backups/" -e "$U/ext-data/" -e "$U/extensions/" -e "$U/themes/" "$T/data/lutris-console/manifest" >"$T/manifest.clean"
cp "$T/manifest.clean" "$T/data/lutris-console/manifest"
N=$(wc -l <"$T/data/lutris-console/manifest")
cp "$T/data/lutris-console/manifest" "$T/manifest.keep"
while read -r sm p; do echo "$sm  ${p%?}" >>"$T/data/lutris-console/manifest"; done <"$T/manifest.keep"
LCO_INSTALL_STOP_AFTER=$((N - 1)) run install.sh --no-build >/dev/null 2>&1
KEPT=0; while read -r sm p; do grep -qxF "$sm  ${p%?}" "$T/data/lutris-console/manifest" && KEPT=$((KEPT + 1)); done <"$T/manifest.keep"
chk "a prefix-named old manifest line survives an interrupted install ($KEPT of $N)" "[[ $KEPT -eq $N ]]"
cp "$T/manifest.keep" "$T/data/lutris-console/manifest"; run install.sh --no-build >/dev/null
echo x >>"$T/.local/bin/lutris-console"
run install.sh --no-build 2>/dev/null; chk "refuses changed file" "[[ \$? -ne 0 ]]"
run uninstall.sh 2>&1 | grep -q "left alone"; chk "uninstall leaves changed file" "[[ -f $T/.local/bin/lutris-console ]]"
rm "$T/.local/bin/lutris-console"; run install.sh --no-build >/dev/null
mkdir -p "$T/config/lutris-console"; echo a >"$T/config/lutris-console/config.toml"
mkdir -p "$T/data/lutris-console/backups"; echo b >"$T/data/lutris-console/backups/pga-1.db"
mkdir -p "$U/updates/changed/0.1.0/share" "$U/updates/sets"; echo mine >"$U/updates/changed/0.1.0/share/theme.toml"
# the parts that were updated on their own (docs/components.md)
chk "the list of what came with Foyer is installed, with the recorder that is" "[[ \$(grep -c \"\$(sha256sum $T/.local/lib/lutris-console/gsr/gpu-screen-recorder | cut -d' ' -f1)\" $U/shipped-components/components.json) == 1 ]]"
PM=$U/components/presentmon; VL=$T/data/vulkan/implicit_layer.d/VkLayer_presentmon.json
plant() { mkdir -p "$PM/versions/1/tree" "${VL%/*}"; echo x >"$PM/versions/1/tree/f"; echo mine >"$PM/kept-VkLayer_presentmon.json"
  echo "{ \"layer\": { \"library_path\": \"$PM/current/tree/lib/libVkLayer_presentmon.so\" } }" >"$VL"; }
plant
mkdir -p "$T/Applications"; : >"$T/Applications/Foyer.AppImage"
run uninstall.sh >/dev/null; chk "uninstall leaves the parts to another Foyer" "[[ -f $PM/versions/1/tree/f && \$(cat $VL) != mine ]]"
rm "$T/Applications/Foyer.AppImage"; run install.sh --no-build >/dev/null
# the same when Foyer does not start: then the script takes them out
chmod -x "$T/.local/bin/lutris-console"; run uninstall.sh >/dev/null 2>&1
chk "uninstall removes the parts although Foyer does not start, and the user's own file is back" "[[ ! -e $U/components && \$(cat $VL) == mine ]]"
run install.sh --no-build >/dev/null; plant
run uninstall.sh 2>&1 | grep -q "backups"; chk "uninstall names the pga.db backups it keeps" "[[ -f $T/data/lutris-console/backups/pga-1.db ]]"
chk "uninstall removes the parts, and the user's own file is back" "[[ ! -e $U/components && ! -e $U/shipped-components && \$(cat $VL) == mine ]]"
chk "uninstall keeps the files of Foyer that were edited by hand" "[[ \$(ls $U/updates) == changed && \$(cat $U/updates/changed/0.1.0/share/theme.toml) == mine ]]"
run uninstall.sh >/dev/null; chk "uninstall removes files" "[[ ! -e $T/.local/bin/lutris-console && ! -e $T/data/lutris-console/manifest && ! -e $T/data/lutris-console/shipped-themes && ! -e $T/data/lutris-console/shipped-nxe ]]"
chk "uninstall keeps the user's avatar" "[[ \$(cat $T/data/lutris-console/nxe/avatars/look.toml) == mine ]]"
chk "config kept" "[[ -f $T/config/lutris-console/config.toml ]]"
run uninstall.sh --purge >/dev/null; chk "purge alone deletes nothing" "[[ -d $T/config/lutris-console && -f $T/data/lutris-console/backups/pga-1.db ]]"
mkdir -p "$T/state/lutris-console" "$T/cache/lutris-console"; echo s >"$T/state/lutris-console/theme-cache"; echo c >"$T/cache/lutris-console/cache.db"; echo d >"$T/data/lutris-console/state.db"
mkdir -p "$T/data/lutris-console/helper-cache/lutris" "$T/data/lutris-console/backups/journal"; echo l >"$T/data/lutris-console/helper-cache/lutris/lutris.log"; echo j >"$T/data/lutris-console/backups/journal/g1-00000000000000aa.jsonl"
run uninstall.sh --purge --yes >/dev/null; chk "purge --yes removes config and data but keeps the pga.db backups" "[[ ! -d $T/config/lutris-console && ! -f $T/data/lutris-console/state.db && -f $T/data/lutris-console/backups/pga-1.db ]]"
chk "purge --yes keeps all of backups/ (the helper's journal too) and deletes helper-cache/" "[[ -f $T/data/lutris-console/backups/journal/g1-00000000000000aa.jsonl && ! -e $T/data/lutris-console/helper-cache ]]"
run uninstall.sh --purge --yes --backups >/dev/null; chk "purge --yes --backups removes the backups too" "[[ ! -d $T/data/lutris-console ]]"
chk "purge --yes removes the state and cache of the fake home" "[[ ! -d $T/state/lutris-console && ! -d $T/cache/lutris-console ]]"
chk "purge --yes leaves the caller's own XDG state and cache alone" "[[ -f $CAN/state/lutris-console/canary && -f $CAN/cache/lutris-console/canary ]]"
# a test build is never installed (spec 9, review 3): a stand-in binary whose --version ends in +e2e, with
# lco-theme beside it, so the suffix is the only reason; the same stand-in without the suffix installs
E=$ROOT/target/install-test-e2e; rm -rf "$E"; mkdir -p "$E/bin" "$E/home"
stub() { # version
  printf '#!/bin/sh\ncase "$1" in\n  --version) echo "%s";;\n  --helper-path) echo "${XDG_DATA_HOME:-$HOME/.local/share}/lutris-console/helper/lco_lutris_helper.py";;\nesac\n' "$1" >"$E/bin/lutris-console"
  chmod +x "$E/bin/lutris-console"; cp "$ROOT/target/release/lco-theme" "$E/bin/"; }
erun() { env HOME="$E/home" XDG_DATA_HOME="$E/home/data" XDG_CONFIG_HOME="$E/home/config" XDG_STATE_HOME="$E/home/state" XDG_CACHE_HOME="$E/home/cache" "$ROOT/scripts/install.sh" --no-build --binary "$E/bin/lutris-console"; }
stub "lutris-console 0.4.0+e2e"; erun >"$E/out" 2>"$E/err"; ERC=$?
chk_id install_refuses_e2e_binary "install refuses a binary whose --version ends in +e2e, and says why" "[[ $ERC -ne 0 ]] && grep -q 'is a test build (lutris-console 0.4.0+e2e)' $E/err"
chk_id install_refuses_e2e_binary "the refused install wrote nothing" "[[ -z \$(find $E/home -mindepth 1 -print -quit) ]]"
stub "lutris-console 0.4.0"; erun >"$E/out" 2>"$E/err"; ERC=$?
chk_id install_refuses_e2e_binary "control: the same stand-in without +e2e installs" "[[ $ERC -eq 0 && -x $E/home/.local/bin/lutris-console ]]"
# a binary that looks for its helper elsewhere is refused (the one path, 4.4)
rm -rf "$E/home"; mkdir -p "$E/home"
printf '#!/bin/sh\ncase "$1" in --version) echo "lutris-console 0.4.0";; --helper-path) echo /elsewhere/lco_lutris_helper.py;; esac\n' >"$E/bin/lutris-console"
erun >"$E/out" 2>"$E/err"; ERC=$?
chk "install refuses a binary whose helper path differs from the one it installs" "[[ $ERC -ne 0 ]] && grep -q 'looks for its helper at /elsewhere' $E/err && [[ ! -e $E/home/.local/bin/lutris-console ]]"
# a missing lco-theme fails the install
rm -rf "$T"; mkdir -p "$T/data" "$T/config" "$T/bin"; cp "$ROOT/target/release/lutris-console" "$T/bin/"
run install.sh --no-build --binary "$T/bin/lutris-console" 2>/dev/null; chk "install fails without lco-theme" "[[ \$? -ne 0 && ! -e $T/.local/bin/lutris-console ]]"
rm -rf "$T"; mkdir -p "$T/data/applications"; echo foreign >"$T/data/applications/org.lutrisconsole.Console.desktop"
run install.sh --no-build 2>/dev/null; chk "refuses foreign file" "[[ \$? -ne 0 && \$(cat $T/data/applications/org.lutrisconsole.Console.desktop) == foreign ]]"
# --- the production path: the INSTALLED binary, the INSTALLED themes (no repo path), child validation and
# the boot guard on, in a hidden session with a fixture HOME
FX=$T/fx; rm -rf "$FX"
env -u WAYLAND_DISPLAY -u DISPLAY python3 -I "$ROOT/tests/fixture/build_fixture.py" "$FX" --mode synthetic --epoch 1795210000 --force >"$T/fixture.log" 2>&1 || { echo "fixture failed"; exit 2; }
env HOME="$FX" XDG_DATA_HOME="$FX/data" XDG_CONFIG_HOME="$FX/config" "$ROOT/scripts/install.sh" --no-build >/dev/null 2>&1; chk "installed into the fixture home" "[[ -x $FX/.local/bin/lutris-console && -x $FX/.local/bin/lco-theme ]]"
# 10.5 item 8: the INSTALLED binary runs the INSTALLED helper with the real Lutris, in the sandbox (fixture HOME,
# no session, no network): `ok`, and ~/.config/lutris is not created; the negative control deletes the helper
FXH=$FX/data/lutris-console/helper/lco_lutris_helper.py
check_helper() { "$ROOT/tests/bench/isolate.sh" "$FX" clean -- "$FX/.local/bin/lutris-console" --check-helper 2>>"$T/check-helper.err"; }
HC=$(check_helper); HRC=$?
chk_id install_test_helper_runs "the installed lutris-console --check-helper says ok (got: $HC)" "[[ $HRC -eq 0 && \"\$HC\" == 'ok helper '* ]]"
chk_id install_test_helper_runs "~/.config/lutris was not created" "[[ ! -e $FX/config/lutris && ! -e $FX/home/.config/lutris && ! -e $REAL_HOME/.config/lutris ]]"
mv "$FXH" "$FXH.away"; HC=$(check_helper); HRC=$?; mv "$FXH.away" "$FXH"
chk_id install_test_helper_runs "negative control: with the helper deleted, exit 1 and helper file missing" "[[ $HRC -eq 1 && \"\$HC\" == 'helper file missing at $FXH' ]]"
# the installed themes: the one library folder, and none of the removed themes (the --script run of the old Hub is gone)
SHIPPED=$FX/data/lutris-console/shipped-themes
chk "the installed themes hold the API library (lco/api.slint)" "[[ -f $SHIPPED/lco/api.slint ]]"
chk "no removed theme (base, flow, handheld, orbit, silver-blades) is installed" "[[ ! -e $SHIPPED/base && ! -e $SHIPPED/flow && ! -e $SHIPPED/handheld && ! -e $SHIPPED/orbit && ! -e $SHIPPED/silver-blades ]]"
for id in install_refuses_e2e_binary install_test_helper_runs; do
  [[ ${ID_FAIL[$id]} == 0 ]] && echo "PASS $id" || echo "FAIL $id"
done
exit $fail

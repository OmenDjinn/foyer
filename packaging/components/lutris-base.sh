#!/bin/bash
# What our Lutris runs on: Python, GTK 3, WebKit (the sign-in windows) and the libraries they need, in one folder that works wherever it
# lies. With it Foyer's Lutris needs nothing of the system's package manager. Run it on Ubuntu 24.04, like packaging/appimage/build.sh.
#   lutris-base.sh OUT        makes the folder OUT (it must not be there)
#   lutris-base.sh --deps     install the Ubuntu packages it is made from (as root)
# Every library is either taken from the system (HOST) or put into the folder (lutris-base.libs). A name in neither stops the build, so a new
# dependency is decided by somebody and never slips in.
set -euo pipefail
HERE=$(cd "$(dirname "$0")" && pwd -P)
T=/usr/lib/x86_64-linux-gnu; PY=3.12
PACKAGES=(python3 python3-gi python3-gi-cairo python3-yaml python3-requests python3-pil python3-dbus python3-lxml python3-distro python3-evdev
  python3-setproctitle python3-certifi gir1.2-gtk-3.0 gir1.2-webkit2-4.1 gir1.2-gnomedesktop-3.0 gir1.2-notify-0.7 glib-networking
  librsvg2-common adwaita-icon-theme hicolor-icon-theme libglib2.0-bin cabextract unzip 7zip libmagic1t64 shared-mime-info patchelf binutils)
if [[ ${1-} == --deps ]]; then export DEBIAN_FRONTEND=noninteractive; apt-get update -q; exec apt-get install -y -q --no-install-recommends "${PACKAGES[@]}"; fi
O=${1:?usage: lutris-base.sh OUT | --deps}; [[ ! -e $O ]] || { echo "lutris-base.sh: $O is there already" >&2; exit 1; }
mkdir -p "$O"/{bin,lib/girepository-1.0,lib/gio-modules,lib/webkit2gtk-4.1,share/glib-2.0/schemas,share/icons,share/certs,tools,licences/common-licenses}
O=$(cd "$O" && pwd -P)

# The system's own, as in packaging/appimage/bundle-gtk.sh, which says why; what belongs to the graphics driver and the desktop.
HOST=(ld-linux-x86-64.so.2 libc.so.6 libm.so.6 libdl.so.2 librt.so.1 libpthread.so.0 libresolv.so.2 libstdc++.so.6 libgcc_s.so.1
  libwayland-client.so.0 libwayland-egl.so.1 libwayland-cursor.so.0 libxkbcommon.so.0 libEGL.so.1 libGL.so.1 libGLX.so.0
  libGLdispatch.so.0 libOpenGL.so.0 libgbm.so.1 libdrm.so.2
  libX11.so.6 libX11-xcb.so.1 libXi.so.6 libXext.so.6 libXcursor.so.1 libXdamage.so.1 libXfixes.so.3 libXrandr.so.2 libXinerama.so.1 libXrender.so.1 libxcb.so.1
  libfontconfig.so.1 libfreetype.so.6 libz.so.1 libpng16.so.16 libexpat.so.1 libffi.so.8 libmount.so.1 libsystemd.so.0 libudev.so.1
  liblz4.so.1 liblzma.so.5 libzstd.so.1 libdbus-1.so.3 libuuid.so.1)
# Used only where the system has none (own_base.py): it has to be the one of the graphics driver, and a desktop may lack it.
SPARE=(libwayland-server.so.0 libGLESv2.so.2)
declare -A host ours seen from
for n in "${HOST[@]}"; do host[$n]=1; done
while read -r n _; do [[ -z $n || $n == \#* ]] || ours[$n]=1; done <"$HERE/lutris-base.libs"

# ---- Python and its modules
install -m755 "$(readlink -f /usr/bin/python3)" "$O/bin/python3"
cp -rL "/usr/lib/python$PY" "$O/lib/python$PY"
(cd "$O/lib/python$PY" && rm -rf test idlelib tkinter turtledemo ensurepip lib2to3 pydoc_data config-* EXTERNALLY-MANAGED sitecustomize.py dist-packages __pycache__ turtle.py
  rm -f lib-dynload/{readline,_curses,_curses_panel,_dbm,_gdbm,_tkinter,_test*,_xx*,xx*,_ctypes_test,nis,ossaudiodev}*.so)
D=$O/lib/python3/dist-packages; mkdir -p "$D"
files() { dpkg -L "$1" | grep "^/usr/lib/python3/dist-packages/" || true; }
for p in python3-gi python3-gi-cairo python3-cairo python3-yaml python3-requests python3-urllib3 python3-chardet python3-idna python3-pil python3-dbus \
  python3-lxml python3-distro python3-evdev python3-setproctitle python3-certifi; do
  files "$p" | while read -r f; do [[ -f $f && $f != *.pyc ]] && install -Dm644 "$f" "$D/${f#/usr/lib/python3/dist-packages/}"; done; from[$p]=1
done
find "$D" "$O/lib/python$PY" \( -name __pycache__ -o -name tests -o -name '*.egg-info' -o -name '*.dist-info' -o -name isoschematron -o -name includes -o -name '*.pyi' -o -name '*.h' -o -name '*.a' \) -prune -exec rm -rf {} +
# no folder with modules of the user's: another Python put them there
sed -i 's/^ENABLE_USER_SITE = None$/ENABLE_USER_SITE = False/' "$O/lib/python$PY/site.py"; grep -q '^ENABLE_USER_SITE = False$' "$O/lib/python$PY/site.py"
# what Lutris and winetricks ask for, where the system has none (Ubuntu's 7zip comes without the part for RAR, which is not free)
install -m755 /usr/bin/cabextract /usr/bin/unzip /usr/lib/7zip/7za "$O/tools/"; from[cabextract]=1; from[unzip]=1; from[7zip]=1

# ---- they are told where their files are at the moment they look (lutris-own_base.py)
install -m644 "$HERE/lutris-own_base.py" "$D/own_base.py"
python3 -I -c 'import json,sys; print(json.load(open(sys.argv[1]))["version"])' "$HERE/lutris-base.json" >"$O/VERSION"
python3 - "$D" "$O/lib/python$PY" <<'P'
import sys
d, std = sys.argv[1:]
def change(path, old, new):
    t = open(path).read()
    assert t.count(old) == 1, (path, old)
    open(path, "w").write(t.replace(old, new))
change(f"{d}/gi/__init__.py", "from . import _gi\n", "import own_base\nfrom . import _gi\n")
change(f"{d}/gi/__init__.py", "from ._gi import Repository\n", "from ._gi import Repository\nwith own_base.typelibs():\n    Repository.get_default()\n")
open(f"{d}/gi/overrides/WebKit2.py", "w").write("import own_base\n\nown_base.web()\n")
for name, call in (("Gio", "own_base.gio(Gio)"), ("GdkPixbuf", "own_base.pixbuf(GdkPixbuf)"), ("Gtk", "own_base.icons(Gtk, Gdk.Screen.get_default())")):
    with open(f"{d}/gi/overrides/{name}.py", "a") as f:
        f.write("\nimport own_base  # noqa: E402\n" + ("from gi.repository import Gdk  # noqa: E402\n" if name == "Gtk" else "") + call + "\n")
# the certificates of the system, wherever it has them; Ubuntu's Python and certifi know only Ubuntu's places
open(f"{d}/certifi/core.py", "w").write('''"""The certificates of this system (own_base.py)."""

from own_base import certificates as where


def contents() -> str:
    with open(where(), encoding="ascii", errors="ignore") as data:
        return data.read()
''')
change(f"{std}/ssl.py", "        self.set_default_verify_paths()\n", '''        if "SSL_CERT_FILE" in os.environ or "SSL_CERT_DIR" in os.environ:
            self.set_default_verify_paths()
        else:
            import own_base
            self.load_verify_locations(own_base.certificates())
''')
P
cp -L /etc/ssl/certs/ca-certificates.crt "$O/share/certs/ca-certificates.crt"

# ---- what GTK and WebKit open at run time
for t in Gtk-3.0 Gdk-3.0 GdkPixbuf-2.0 GdkX11-3.0 Pango-1.0 PangoCairo-1.0 PangoFT2-1.0 Atk-1.0 cairo-1.0 HarfBuzz-0.0 freetype2-2.0 fontconfig-2.0 xlib-2.0 xrandr-1.3 \
  xfixes-4.0 xft-2.0 GLib-2.0 GObject-2.0 Gio-2.0 GModule-2.0 GIRepository-2.0 GioUnix-2.0 GLibUnix-2.0 WebKit2-4.1 JavaScriptCore-4.1 Soup-3.0 Notify-0.7 GnomeDesktop-3.0 \
  GDesktopEnums-3.0 cairo-1.0; do
  for d in $T /usr/lib; do [[ -f $d/girepository-1.0/$t.typelib ]] && install -m644 "$d/girepository-1.0/$t.typelib" "$O/lib/girepository-1.0/" && break; done || echo "  no $t.typelib here"
done
install -m644 $T/gio/modules/libgiognutls.so "$O/lib/gio-modules/"
install -m644 $T/gdk-pixbuf-2.0/2.10.0/loaders/libpixbufloader-svg.so "$O/lib/"
install -m755 $T/webkit2gtk-4.1/{WebKitNetworkProcess,WebKitWebProcess} "$O/lib/webkit2gtk-4.1/"
[[ ! -f $T/webkit2gtk-4.1/WebKitGPUProcess ]] || install -m755 $T/webkit2gtk-4.1/WebKitGPUProcess "$O/lib/webkit2gtk-4.1/"
install -Dm644 $T/webkit2gtk-4.1/injected-bundle/libwebkit2gtkinjectedbundle.so "$O/lib/webkit2gtk-4.1/injected-bundle/libwebkit2gtkinjectedbundle.so"

/usr/lib/x86_64-linux-gnu/glib-2.0/gio-querymodules "$O/lib/gio-modules" # its list: a module is opened only when it is asked for

# Lutris loads libmagic by itself (and libepoxy libGLESv2), to tell what kind of file something is
install -m644 "$(readlink -f /usr/share/misc/magic.mgc)" "$O/share/magic.mgc"

install -Dm644 /usr/share/mime/mime.cache "$O/share/mime/mime.cache"; from[shared-mime-info]=1

# ---- the libraries: from everything above and from what the typelibs name, down to what the system has
needed() { { objdump -p "$1" 2>/dev/null || true; } | awk '$1 == "NEEDED" {print $2}'; } # (a list among the modules is no program)
mapfile -t queue < <({ for f in "$O/bin/python3" "$O"/tools/* "$O"/lib/gio-modules/* "$O"/lib/*.so "$O"/lib/webkit2gtk-4.1/* "$O"/lib/webkit2gtk-4.1/injected-bundle/*; do [[ -d $f ]] || needed "$f"; done
  find "$O/lib/python$PY" "$O/lib/python3" -name '*.so' -print0 | while IFS= read -r -d '' f; do needed "$f"; done
  printf '%s\n' libmagic.so.1 libGLESv2.so.2; strings -a "$O"/lib/girepository-1.0/*.typelib | grep -oE 'lib[A-Za-z0-9_+.-]+\.so\.[0-9]+'; } | sort -u)
(( ${#queue[@]} > 40 )) || { echo "lutris-base.sh: only ${#queue[@]} libraries were found to start from" >&2; exit 1; }
i=0; unknown=()
while (( i < ${#queue[@]} )); do
  n=${queue[i]}; i=$((i + 1)); [[ ${seen[$n]-} ]] && continue; seen[$n]=1
  [[ ${host[$n]-} ]] && continue
  f=$T/$n; [[ -e $f ]] || f=/lib/x86_64-linux-gnu/$n
  [[ -e $f ]] || { echo "lutris-base.sh: $n is not on this system" >&2; exit 1; }
  [[ ${ours[$n]-} ]] || unknown+=("$n")
  to=$O/lib; [[ " ${SPARE[*]} " != *" $n "* ]] || to=$O/lib/spare
  install -Dm644 "$(readlink -f "$f")" "$to/$n"
  mapfile -t -O "${#queue[@]}" queue < <(needed "$to/$n")
done
(( ${#unknown[@]} == 0 )) || { printf 'in neither list: decide whether it is packed (lutris-base.libs):\n%s\n' "$(printf '%s\n' "${unknown[@]}" | sort)" >&2; [[ ${LIST_ONLY-} ]] || exit 1; }

# ---- each finds its neighbours by itself: no variable that the games would get too
find "$O/lib" -type f \( -name '*.so' -o -name '*.so.*' \) -exec strip --strip-unneeded {} + ; strip "$O"/bin/python3 "$O"/tools/* "$O"/lib/webkit2gtk-4.1/WebKit*
while IFS= read -r -d '' f; do
  d=$(dirname "$f"); up=$(realpath --relative-to="$d" "$O/lib"); [[ $up == . ]] && r='$ORIGIN' || r="\$ORIGIN/$up"
  patchelf --set-rpath "$r" "$f"
done < <(find "$O/bin" "$O/lib" "$O/tools" -type f \( -name '*.so' -o -name '*.so.*' -o -name 'WebKit*Process' -o -name python3 -o -name cabextract -o -name unzip -o -name 7za \) -print0)
# WebKit looks for its programs at a fixed place of Ubuntu, and GnuTLS for the certificates. They are told to look from where they stand
# instead: while a page of the web is open, Lutris stands in a folder that leads to both (own_base.Web). The new words are as long as the old.
python3 - "$O/lib" <<'P'
import sys
lib = sys.argv[1]
def change(name, old, tail, times):
    new = b"./" + b"/" * (len(old) - len(tail) - 2) + tail
    assert len(old) == len(new), (old, new)
    t = open(f"{lib}/{name}", "rb").read()
    assert t.count(old) == times, (name, old, t.count(old))
    open(f"{lib}/{name}", "wb").write(t.replace(old, new))
change("libwebkit2gtk-4.1.so.0", b"/usr/lib/x86_64-linux-gnu/webkit2gtk-4.1", b"webkit2gtk-4.1", 2)
change("libgnutls.so.30", b"/etc/ssl/certs/ca-certificates.crt\0", b"ca-certificates.crt\0", 1)
P
printf '"libpixbufloader-svg.so"\n"svg" 6 "gdk-pixbuf" "Scalable Vector Graphics" "LGPL"\n"image/svg+xml" "image/svg" "image/svg-xml" "image/vnd.adobe.svg+xml" "text/xml-svg" "image/svg+xml-compressed" ""\n"svg" "svgz" "svg.gz" ""\n" <svg" "*    " 100\n" <!DOCTYPE svg" "*             " 100\n\n' >"$O/lib/loaders.cache"
cp /usr/share/glib-2.0/schemas/{org.gtk.Settings.*,org.gtk.Demo*,org.gnome.desktop.{interface,privacy,sound,lockdown,enums,a11y,peripherals,wm.preferences,input-sources,background,thumbnailers,default-applications}*}.xml "$O/share/glib-2.0/schemas/" 2>/dev/null || true
glib-compile-schemas "$O/share/glib-2.0/schemas"; rm -f "$O"/share/glib-2.0/schemas/*.xml
# the signs GTK's own windows use, for a desktop without them
mkdir -p "$O/share/icons/Adwaita"; cp /usr/share/icons/Adwaita/index.theme "$O/share/icons/Adwaita/"; cp -rL /usr/share/icons/Adwaita/symbolic "$O/share/icons/Adwaita/"
mkdir -p "$O/share/icons/hicolor"; cp /usr/share/icons/hicolor/index.theme "$O/share/icons/hicolor/"

# ---- licences: Ubuntu's own file for each package, and the list with the versions (source: apt-get source NAME=VERSION)
declare -A pkg; for p in "${!from[@]}"; do pkg[$p]=modules; done; pkg[python$PY]=python3; pkg[python$PY-minimal]=python3; pkg[libpython$PY-stdlib]=modules; pkg[adwaita-icon-theme]=signs; pkg[ca-certificates]=certificates
for f in "$O"/lib/*.so* "$O"/lib/spare/*.so* "$O"/lib/gio-modules/*.so; do
  n=$(basename "$f"); s=$(find -L $T -maxdepth 4 -name "$n" -print -quit); r=$(readlink -f "$s")
  p=$({ dpkg -S "$r" 2>/dev/null || dpkg -S "${r#/usr}" 2>/dev/null; } | head -1); p=${p%%:*}; [[ -n $p ]] || { echo "lutris-base.sh: no package for $n" >&2; exit 1; }
  pkg[$p]="${pkg[$p]-}$n "
done
for p in "${!pkg[@]}"; do
  [[ -f /usr/share/doc/$p/copyright ]] || { echo "lutris-base.sh: no licence of $p" >&2; exit 1; }
  install -m644 "/usr/share/doc/$p/copyright" "$O/licences/$p.copyright"
  { grep -ohE '/usr/share/common-licenses/[A-Za-z0-9.+-]+' "$O/licences/$p.copyright" || true; } | sort -u | while read -r c; do c=${c%.}; [[ ! -f $c ]] || install -m644 "$c" "$O/licences/common-licenses/"; done
  printf '%s %s (source: %s): %s\n' "$p" "$(dpkg-query -W -f='${Version}' "$p")" "$(dpkg-query -W -f='${source:Package}' "$p")" "${pkg[$p]}"
done | sort >"$O/licences/packages.txt"

# ---- does everything resolve, and does anything need a newer system than Foyer itself?
bad=$(find "$O/bin" "$O/lib" "$O/tools" -type f \( -name '*.so' -o -name '*.so.*' -o -name 'WebKit*Process' -o -name python3 -o -name cabextract -o -name unzip -o -name 7za \) -exec sh -c 'for f; do readelf -V "$f" | sed -n "s/.*Name: GLIBC_\([0-9.]*\) *Flags: none.*/\1/p"; done' _ {} + | sort -uV | tail -1)
[[ $(printf '%s\n2.38\n' "$bad" | sort -V | tail -1) == 2.38 ]] || { echo "something needs glibc $bad" >&2; exit 1; }
echo "  Lutris' base: $(find "$O" -type f | wc -l) files, $(du -sh "$O" | cut -f1), glibc $bad"

#!/bin/bash
# Puts GTK 4, VTE and what they need into an AppDir, for the setup wizard. Run by build.sh on Ubuntu 24.04.
#   bundle-gtk.sh APPDIR      APPDIR/usr/bin/foyer-setup must be there
# Every library the program reaches is either taken from the system (HOST) or put into the image (OURS). A name in
# neither list stops the build, so a new dependency is decided by somebody and never slips in or out.
set -euo pipefail
A=${1:?usage: bundle-gtk.sh APPDIR}
B=$A/usr/bin/foyer-setup
L=$A/usr/lib/foyer-setup
S=$A/usr/share/foyer-setup
T=/usr/lib/x86_64-linux-gnu
[[ -x $B ]] || { echo "bundle-gtk.sh: no program at $B" >&2; exit 1; }

# The system's own, never packed. Their own dependencies are not followed: the system resolves them.
HOST=(
  # glibc and the C++ runtime: newer on the system than ours, and the graphics driver needs the newer one
  'ld-linux-x86-64.so.2' libc.so.6 libm.so.6 libdl.so.2 librt.so.1 libpthread.so.0 libresolv.so.2 libstdc++.so.6 libgcc_s.so.1
  # graphics, Wayland and X: they belong to the driver and the desktop (GTK opens EGL and GL itself)
  libvulkan.so.1 libwayland-client.so.0 libwayland-egl.so.1 libwayland-cursor.so.0 libxkbcommon.so.0
  libX11.so.6 libX11-xcb.so.1 libXi.so.6 libXext.so.6 libXcursor.so.1 libXdamage.so.1 libXfixes.so.3 libXrandr.so.2
  libXinerama.so.1 libXrender.so.1 libxcb.so.1 libxcb-render.so.0 libxcb-shm.so.0
  # the system's fonts and their settings; newer FreeType and fontconfig run our older cairo and pango
  libfontconfig.so.1 libfreetype.so.6
  # one soname for years, on every desktop, and the system libraries above load them too: two copies would be worse
  libz.so.1 libpng16.so.16 libexpat.so.1 libffi.so.8 libmount.so.1 libsystemd.so.0 liblz4.so.1 liblzma.so.5 libzstd.so.1
)
# Packed. Why each group:
OURS=(
  # GTK and the terminal: many systems have neither, or an older one
  libgtk-4.so.1 libvte-2.91-gtk4.so.0
  # one matching set of GLib: GTK 4.14 needs GLib 2.76+, and GLib, GObject and Gio must be of one build
  libglib-2.0.so.0 libgobject-2.0.so.0 libgio-2.0.so.0 libgmodule-2.0.so.0
  # what Gio and GLib link; Arch has no libselinux at all
  libselinux.so.1 libpcre2-8.so.0
  # the drawing and text stack GTK was built against, kept as one set
  libcairo.so.2 libcairo-gobject.so.2 libcairo-script-interpreter.so.2 liblzo2.so.2 libpixman-1.so.0
  libpango-1.0.so.0 libpangocairo-1.0.so.0 libpangoft2-1.0.so.0 libharfbuzz.so.0 libgraphite2.so.3 libfribidi.so.0
  libthai.so.0 libdatrie.so.1 libgraphene-1.0.so.0 libepoxy.so.0 libgdk_pixbuf-2.0.so.0
  # pictures: Fedora and others name libjpeg and libtiff's friends differently
  libjpeg.so.8 libtiff.so.6 libwebp.so.7 libsharpyuv.so.0 libLerc.so.4 libjbig.so.0 libdeflate.so.0
  # SVG (GTK 4.14 draws every SVG, its own icons too, through a gdk-pixbuf loader): librsvg and libxml2
  librsvg-2.so.2 libxml2.so.2
  # ICU: the soname is the version, so a system has another one (VTE and libxml2 need ours)
  libicuuc.so.74 libicudata.so.74
  # GnuTLS, which VTE links (it encrypts its scrollback), with all it needs
  libgnutls.so.30 libp11-kit.so.0 libidn2.so.0 libunistring.so.5 libtasn1.so.6 libnettle.so.8 libhogweed.so.6 libgmp.so.10
)
declare -A host ours seen
for n in "${HOST[@]}"; do host[$n]=1; done
for n in "${OURS[@]}"; do ours[$n]=1; done

needed() { objdump -p "$1" | awk '$1 == "NEEDED" {print $2}'; }
rm -rf "$L"; mkdir -p "$L" "$S"/{schemas,gio-modules}
# the SVG loader is opened at run time, so the walk starts there too
install -m644 "$T/gdk-pixbuf-2.0/2.10.0/loaders/libpixbufloader-svg.so" "$L/"
queue=()
mapfile -t queue < <(needed "$B"; needed "$L/libpixbufloader-svg.so")
i=0
while (( i < ${#queue[@]} )); do
  n=${queue[i]}; i=$((i + 1))
  [[ ${seen[$n]-} ]] && continue
  seen[$n]=1
  [[ ${host[$n]-} ]] && continue
  [[ ${ours[$n]-} ]] || { echo "bundle-gtk.sh: $n is in neither list: decide whether it is packed (bundle-gtk.sh)" >&2; exit 1; }
  install -m644 "$(readlink -f "$T/$n")" "$L/$n"
  mapfile -t -O "${#queue[@]}" queue < <(needed "$L/$n")
done

for f in "$L"/*; do
  strip --strip-unneeded "$f"
  # each library finds its neighbours; no LD_LIBRARY_PATH, which would reach the programs the wizard starts
  patchelf --set-rpath '$ORIGIN' "$f"
done
patchelf --set-rpath '$ORIGIN/../lib/foyer-setup' "$B"

# The SVG loader is named without a folder, because the image is at another place each run: GLib then asks the
# loader of the system, which looks beside the library that asks. The wizard points GDK_PIXBUF_MODULE_FILE here.
cat >"$S/loaders.cache" <<'END'
"libpixbufloader-svg.so"
"svg" 6 "gdk-pixbuf" "Scalable Vector Graphics" "LGPL"
"image/svg+xml" "image/svg" "image/svg-xml" "image/vnd.adobe.svg+xml" "text/xml-svg" "image/svg+xml-compressed" ""
"svg" "svgz" "svg.gz" ""
" <svg" "*    " 100
" <!DOCTYPE svg" "*             " 100

END

# GTK's own settings schemas; a system without GTK 4 has none, and GTK ends the program without them
cp /usr/share/glib-2.0/schemas/org.gtk.gtk4.*.gschema.xml "$S/schemas/"
glib-compile-schemas --strict "$S/schemas"
rm "$S"/schemas/*.gschema.xml

# Licences: Ubuntu's copyright file of each package something came from, the common licence texts they point to,
# and the list of packages and versions (their sources: apt-get source NAME=VERSION).
D=$A/usr/share/licenses/foyer/bundled
rm -rf "$D"; mkdir -p "$D/common-licenses"
declare -A pkg
for f in "$L"/*; do
  n=$(basename "$f")
  src=$T/$n; [[ $n == libpixbufloader-svg.so ]] && src=$T/gdk-pixbuf-2.0/2.10.0/loaders/$n
  p=$({ dpkg -S "$(readlink -f "$src")" 2>/dev/null || dpkg -S "/lib/${T#/usr/lib/}/$(basename "$(readlink -f "$src")")"; } | head -1)
  p=${p%%:*}
  [[ -n $p ]] || { echo "bundle-gtk.sh: no package for $n" >&2; exit 1; }
  pkg[$p]="${pkg[$p]-} $n"
done
for p in "${!pkg[@]}"; do
  install -m644 "/usr/share/doc/$p/copyright" "$D/$p.copyright"
  { grep -oE '/usr/share/common-licenses/[A-Za-z0-9.+-]+' "$D/$p.copyright" || true; } | while read -r c; do
    c=${c%.}; if [[ -f $c ]]; then install -m644 "$c" "$D/common-licenses/"; fi
  done
  printf '%s %s (source: %s):%s\n' "$p" "$(dpkg-query -W -f='${Version}' "$p")" \
    "$(dpkg-query -W -f='${source:Package}' "$p")" "${pkg[$p]}"
done | sort >"$D/packages.txt"

echo "  GTK for the wizard: $(find "$L" -type f | wc -l) files, $(du -sh "$L" | cut -f1)"

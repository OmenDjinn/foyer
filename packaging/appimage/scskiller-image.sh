#!/bin/bash
# Makes the SCSKiller image that goes into Foyer's, from a published SCSKiller AppImage:
#   packaging/appimage/scskiller-image.sh IN.AppImage OUT.AppImage
# FOYER_APPIMAGE_TOOLS names the folder with appimagetool-1.9.1 and runtime-20251108 (build.sh keeps them in OUT_DIR/work/dl).
# Nothing is downloaded. It adds the marker that stops SCSKiller's own updater (its makers' release would replace our build),
# the notices the publish step leaves out, and takes the builder's scratch folder out of the one library that names it.
set -euo pipefail
HERE=$(cd "$(dirname "$0")" && pwd)
TOOL=appimagetool-1.9.1
TOOL_SUM=ed4ce84f0d9caff66f50bcca6ff6f35aae54ce8135408b3fa33abfc3cb384eb0
RUNTIME=runtime-20251108
RUNTIME_SUM=2fca8b443c92510f1483a883f60061ad09b46b978b2631c807cd873a47ec260d
die() { echo "scskiller-image: $*" >&2; exit 1; }
[[ $# -eq 2 ]] || die "usage: scskiller-image.sh IN.AppImage OUT.AppImage"
T=${FOYER_APPIMAGE_TOOLS:?names the folder with $TOOL and $RUNTIME}
T=$(cd "$T" && pwd) || die "no such folder: FOYER_APPIMAGE_TOOLS"
[[ -x $T/$TOOL ]] || die "$TOOL is not in $T (or may not be run)"
[[ -f $T/$RUNTIME ]] || die "$RUNTIME is not in $T"
printf '%s  %s\n' $TOOL_SUM "$T/$TOOL" $RUNTIME_SUM "$T/$RUNTIME" | sha256sum -c --quiet - || die "wrong checksum in $T"
in=$(realpath -e "$1"); out=$(realpath -m "$2")
[[ $in != "$out" ]] || die "IN and OUT are the same file"
mkdir -p "$(dirname "$out")"
w=$(mktemp -d "${TMPDIR:-/tmp}/scskiller-image.XXXXXX")
trap 'rm -rf --one-file-system "$w"' EXIT
(cd "$w" && "$in" --appimage-extract >/dev/null)
bin=$w/squashfs-root/usr/bin
[[ -f $bin/THIRD-PARTY-NOTICES.md ]] || die "not a SCSKiller image: no THIRD-PARTY-NOTICES.md"
# what goes out as changed has to be changed: the sync of recordings is ours
grep -qa RemoteSync "$bin/SCSKiller.Core.dll" || die "this is the makers' own image, not a build of our source"

printf 'Foyer\n' >"$bin/.scskiller-package"

# build/publish.ps1 of SCSKiller adds this file; the Linux publish does not
v=$(grep -ohm1 'CommunityToolkit.HighPerformance/[0-9.]*' "$bin"/*.deps.json | head -1); v=${v#*/}
[[ -n $v ]] || die "no CommunityToolkit.HighPerformance in its list of parts"
notice=${NUGET_PACKAGES:-$HOME/.nuget/packages}/communitytoolkit.highperformance/$v/ThirdPartyNotices.txt
[[ -f $notice ]] || die "the NuGet package communitytoolkit.highperformance $v is not on this PC (NUGET_PACKAGES)"
install -Dm644 "$notice" "$bin/notices/CommunityToolkit-ThirdPartyNotices.txt"

# -I: nothing is loaded from the unpacked image or the folder this runs in
python3 -I - "$bin" <<'PY'
import pathlib, re, sys

bin_dir = pathlib.Path(sys.argv[1])

# GPL section 5a: a changed build says so, and when
note = b"This is a changed build of SCSKiller 1.4.10, changed for Foyer in December 2026. The source is in the release of Foyer.\n\n"
notices = bin_dir / "THIRD-PARTY-NOTICES.md"
text = notices.read_bytes()
bom = b"\xef\xbb\xbf" if text.startswith(b"\xef\xbb\xbf") else b""
if not text[len(bom):].startswith(note):
    notices.write_bytes(bom + note + text[len(bom):])

# The layer's source file names start with the folder it was built in. Each name is moved up to a neutral start and
# filled with NUL at its end, so the file keeps its length and every name its place
dll = bin_dir / "native" / "VkLayer_scskiller.dll"
old = dll.read_bytes()
new = bytearray(old)
# written in two pieces: the script goes out with the source, and nothing that goes out spells such a path
mark = b"/tmp/" b"claude-"
found = list(re.finditer(b"(" + mark + rb"[\x21-\x7e]*?/scratchpad/)([\x20-\x7e]*)(?=\x00)", old))
for m in found:
    start, end = m.span()
    new[start:end] = (b"/build/" + m.group(2)).ljust(end - start, b"\x00")
assert len(new) == len(old)
inside = {i for m in found for i in range(*m.span())}
assert all(i in inside for i, (a, b) in enumerate(zip(old, new)) if a != b)
assert mark not in new, "a path of another shape is left"
dll.write_bytes(new)
print(f"VkLayer_scskiller.dll: {len(found)} names shortened")
PY

# the check is in Foyer's source, not in the archive of SCSKiller's
[[ ! -f $HERE/../check-clean.sh ]] || bash "$HERE/../check-clean.sh" SCSKiller "$w/squashfs-root" "$(id -un)" "$(uname -n)"
rm -f "$out"
# the tool is an AppImage too: unpacked, so that no FUSE is needed
(cd "$w" && ARCH=x86_64 "$T/$TOOL" --appimage-extract-and-run -n --runtime-file "$T/$RUNTIME" squashfs-root "$out" >tool.log 2>&1) ||
  { tail -20 "$w/tool.log" >&2; exit 1; }
chmod 755 "$out"
echo "written: $out"

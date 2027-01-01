# Foyer: the recorder's helper, the only thing of it that root has to allow. It may read the picture of a screen, so that a recording
# begins without a question. Runs as root, once, when somebody asked for it (root.rs).
# $1: "" (the system), or the folder of a test   $2: the folder "system" of the recorder   $3: how to take it out without Foyer
# stdin: "SHA-256  file" of every file in $2
set -eu
umask 022
R=$1 T=$2 REMOVE=$3
P=$R/usr/local/lib/foyer-parts/recorder
say() { echo "$*" >&2; }
run() {
  for d in usr/bin usr/sbin bin sbin; do
    [ ! -x "$R/$d/$1" ] || { c=$R/$d/$1; shift; "$c" "$@"; return; }
  done
  return 1
}
mkdir -p "$P"
N=$P/.new; rm -rf "${N:?}"; mkdir -m 700 "$N"; trap 'rm -rf "${N:?}"; rmdir "$P" "${P%/*}" 2>/dev/null || :' EXIT
cat >"$N/sums"
# the folder it comes from is not root's, so nothing is trusted that was not looked at here
cp -R --no-dereference "$T" "$N/tree"
[ -z "$(find "$N/tree" ! -type f ! -type d)" ] || { say "it has something else than files"; exit 2; }
(cd "$N/tree" && sha256sum --quiet --strict -c ../sums) >&2 || { say "a file was changed"; exit 2; }
chmod 755 "$N/tree/gsr-kms-server"
[ -n "$R" ] || chown 0:0 "$N/tree/gsr-kms-server"
mkdir -p "$P/bin"; cp "$N/tree/gsr-kms-server" "$P/bin/gsr-kms-server.new"
# the right belongs to the file, so it is given before the file is in its place
run setcap cap_sys_admin+ep "$P/bin/gsr-kms-server.new" || { say "this system cannot give it the right (setcap)"; rm -f "$P/bin/gsr-kms-server.new"; rmdir "$P/bin" 2>/dev/null || :; exit 4; }
mv "$P/bin/gsr-kms-server.new" "$P/bin/gsr-kms-server"
# without it NVIDIA's encoder stops working after the PC slept
mkdir -p "$R/etc/modprobe.d"; cat "$N/tree/foyer-recorder-nvidia.conf" >"$R/etc/modprobe.d/foyer-recorder-nvidia.conf"
run restorecon -RF "$P" "$R/etc/modprobe.d/foyer-recorder-nvidia.conf" || :
printf '%s' "$REMOVE" >"${P%/*}/remove"

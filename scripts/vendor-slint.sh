#!/bin/bash
# vendor/slint: the four crates of Slint that the project changes (vendor/README.md says what and why).
#
#   scripts/vendor-slint.sh take [VERSION] [DIR]   make vendor/slint and vendor/slint.sha256 again: unpack the released
#                              .crate files (DIR, default cargo's cache), leave out what a build does not need, put
#                              vendor/slint.patch on top. Without VERSION the one of vendor/slint.sha256, and then
#                              the .crate files must be the ones it names. vendor/slint must not exist
#   scripts/vendor-slint.sh diff [DIR]             write vendor/slint.patch again from vendor/slint, after a change by
#                              hand (its head, the lines before the first `---`, stays)
#   scripts/vendor-slint.sh check                  vendor/slint without the patch is the release: every file has the
#                              SHA-256 of the list, none is missing, none is new (the cargo test
#                              vendor_is_patch_of_release checks the same; no network, no cargo)
#
# Nothing is downloaded. A .crate file that is not in cargo's cache: `cargo fetch` in a project without these [patch]
# lines, or https://static.crates.io/crates/<name>/<name>-<version>.crate, whose SHA-256 is the `cksum` of
# https://index.crates.io/i-/sl/<name>.
set -eu
set -o pipefail
ROOT=$(cd "$(dirname "$0")/.." && pwd -P)
V=$ROOT/vendor
CRATES=(i-slint-core i-slint-compiler i-slint-renderer-skia slint-interpreter)
# not needed for a build (the Cargo.toml of a crate stays as it is: cargo does not look for a test's file before it runs it)
LEFT_OUT=(tests benches Cargo.lock Cargo.toml.orig .cargo_vcs_info.json)

TMP=; trap '[[ -z $TMP ]] || rm -rf "$TMP"' EXIT
die() { echo "vendor-slint: $*" >&2; exit 1; }
sum() { sha256sum "$1" | cut -d' ' -f1; }
listed() { sed -n "s/^# $1 \([^ ]*\) .*/\1/p" "$V/slint.sha256"; }          # crate -> version
listed_sum() { sed -n "s/^# $1 [^ ]* .* \([0-9a-f]\{64\}\)$/\1/p" "$V/slint.sha256"; }  # crate -> SHA-256 of its .crate file
cache() { local d; for d in "${CARGO_HOME:-$HOME/.cargo}"/registry/cache/*/; do [[ ! -f $d/${CRATES[0]}-$1.crate ]] || { echo "$d"; return; }; done; }

unpack() { # version, folder of the .crate files, destination
  local c x=() f
  for c in "${CRATES[@]}"; do
    f=$2/$c-$1.crate
    [[ -f $f ]] || die "no $f (see the top of this script)"
    x=(); for p in "${LEFT_OUT[@]}"; do x+=(--exclude="$c-$1/$p"); done
    mkdir -p "$3/$c"
    tar -xzf "$f" -C "$3/$c" --strip-components=1 "${x[@]}"
    find "$3/$c" -type f -exec chmod 644 {} +
  done
}

write_list() { # version, folder of the .crate files, unpacked release -> vendor/slint.sha256
  {
    echo "# The released files of vendor/slint: vendor/slint with vendor/slint.patch taken out again has exactly these, with"
    echo "# these SHA-256 sums. Made by scripts/vendor-slint.sh take; left out of each crate: ${LEFT_OUT[*]}."
    echo "# crate, version, licence used, where, SHA-256 of the .crate file (the checksum of crates.io):"
    for c in "${CRATES[@]}"; do
      echo "# $c $1 GPL-3.0-only https://crates.io/crates/$c/$1 $(sum "$2/$c-$1.crate")"
    done
    (cd "$3" && find . -type f -print0 | LC_ALL=C sort -z | xargs -0 sha256sum | sed 's,  \./,  ,')
  } >"$V/slint.sha256"
}

take() {
  local ver=${1:-} dir=${2:-} c t
  if [[ -z $ver ]]; then
    ver=$(listed "${CRATES[0]}")
    [[ -n $ver ]] || die "vendor/slint.sha256 names no version: say which one to take"
  fi
  [[ -n $dir ]] || dir=$(cache "$ver")
  [[ -n $dir ]] || die "cargo's cache has no ${CRATES[0]}-$ver.crate (see the top of this script)"
  [[ ! -e $V/slint ]] || die "vendor/slint exists; move it away first (git brings it back)"
  if [[ -f $V/slint.sha256 && $(listed "${CRATES[0]}") == "$ver" ]]; then
    for c in "${CRATES[@]}"; do
      [[ $(sum "$dir/$c-$ver.crate") == "$(listed_sum "$c")" ]] || die "$dir/$c-$ver.crate is not the file vendor/slint.sha256 names"
    done
  fi
  mkdir -p "$V"
  TMP=$(mktemp -d "$V/.take.XXXXXX"); t=$TMP
  unpack "$ver" "$dir" "$t/slint"
  write_list "$ver" "$dir" "$t/slint"
  if ! patch -d "$t/slint" -p1 --no-backup-if-mismatch --fuzz=0 <"$V/slint.patch"; then
    mv "$t/slint" "$V/slint"
    die "the patch does not fit $ver as it is. vendor/slint is the release with the hunks that fit; the others lie beside their files as .rej: put them in by hand, remove the .rej files, then scripts/vendor-slint.sh diff"
  fi
  mv "$t/slint" "$V/slint"
  echo "vendor/slint: $(find "$V/slint" -type f | wc -l) files, $ver with vendor/slint.patch"
}

write_patch() {
  local ver dir t f head
  ver=$(listed "${CRATES[0]}"); [[ -n $ver ]] || die "vendor/slint.sha256 names no version"
  dir=${1:-$(cache "$ver")}; [[ -n $dir ]] || die "cargo's cache has no ${CRATES[0]}-$ver.crate"
  for c in "${CRATES[@]}"; do
    [[ $(sum "$dir/$c-$ver.crate") == "$(listed_sum "$c")" ]] || die "$dir/$c-$ver.crate is not the file vendor/slint.sha256 names"
  done
  TMP=$(mktemp -d "$V/.diff.XXXXXX"); t=$TMP
  unpack "$ver" "$dir" "$t/a"
  head=$(sed '/^--- a\//,$d' "$V/slint.patch")
  (cd "$t/a" && find . -type f | LC_ALL=C sort) >"$t/names"
  (cd "$V/slint" && find . -type f | LC_ALL=C sort) | diff "$t/names" - >"$t/new" \
    || { cat "$t/new" >&2; die "vendor/slint has other files than the release (a patch that makes or removes files is not planned for)"; }
  {
    printf '%s\n\n' "$head"
    while IFS= read -r f; do
      f=${f#./}
      cmp -s "$t/a/$f" "$V/slint/$f" || diff -u --label "a/$f" --label "b/$f" "$t/a/$f" "$V/slint/$f" || true
    done <"$t/names"
  } >"$t/patch"
  mv "$t/patch" "$V/slint.patch"
  local files plus minus
  files=$(grep -c '^+++ b/' "$V/slint.patch") plus=$(grep -c '^+' "$V/slint.patch") minus=$(grep -c '^-' "$V/slint.patch")
  echo "vendor/slint.patch: $files files, +$((plus - files)) -$((minus - files)) lines"
}

check() {
  local t; TMP=$(mktemp -d "${TMPDIR:-/tmp}/lco-vendor.XXXXXX"); t=$TMP
  cp -a "$V/slint" "$t/slint"
  patch -d "$t/slint" -R -p1 --force --fuzz=0 --no-backup-if-mismatch -s -r - <"$V/slint.patch" || die "vendor/slint.patch cannot be taken out again"
  (cd "$t/slint" && find . -type f -print0 | LC_ALL=C sort -z | xargs -0 sha256sum | sed 's,  \./,  ,') >"$t/got"
  grep -v '^#' "$V/slint.sha256" >"$t/want"
  diff "$t/want" "$t/got" || die "vendor/slint is not the release with vendor/slint.patch (< the list, > what is there)"
  echo "vendor/slint: $(wc -l <"$t/got") files, as released but for vendor/slint.patch"
}

case ${1:-} in
  take) shift; take "$@" ;;
  diff) shift; write_patch "$@" ;;
  check) check ;;
  *) sed -n '2,/^set -eu/{/^set -eu/d;s/^# \{0,1\}//;p}' "$0"; exit 2 ;;
esac

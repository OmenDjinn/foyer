#!/bin/bash
# What goes to strangers says nothing of the PC it was built on, and starts on any x86-64 PC.
#   packaging/check-clean.sh NAME FOLDER [WORD...]    (FOLDER: the unpacked package or image; WORD: must not be in it either:
#                                                      a path of this PC, or a name: the login, the name of the computer)
# It ends with a line that names what it found. Packed files inside FOLDER are not looked into: check each of them too.
set -euo pipefail
name=$1 dir=$2; shift 2
die() { printf 'check-clean: %s %s\n' "$name" "$1" >&2; exit 1; }
[[ -d $dir && -n $(find "$dir" -type f -print -quit) ]] || die "was not unpacked: $dir"

[[ -z $(find "$dir" -name .BUILDINFO) ]] || die "holds a .BUILDINFO (it lists every program of the builder's PC)"

command -v readelf strings >/dev/null || die "cannot be checked: readelf and strings are needed (binutils)"
while IFS= read -r -d '' f; do
  [[ $(head -c4 "$f" | od -An -tx1 | tr -d ' \n') == 7f454c46 ]] || continue
  # GNU ld copies the mark from the start files of the building system; lld does not
  if readelf -nW "$f" 2>/dev/null | grep -E 'ISA needed:[^:]*x86-64-v[234]' >/dev/null; then
    die "has a program that not every x86-64 processor runs: ${f#"$dir"/} (link it with lld)"
  fi
done < <(find "$dir" -type f -print0)

# What upstream code and our own sample data say, and no person of this PC: examples in Lutris (user, username, library,
# libraryz, playtron, /mnt/a), the theme checker's sample data (mock, /mnt/games), the folders of the makers inside GTK
# (jimmac, sam) and inside the ready-made libraries of SCSKiller (runner, kekekeks). Ludusavi asks whether it runs on a Steam Deck
# (/home/deck); the compiler puts that name into its code in two parts, and what follows the first one there reads as an H
allowed='/home/(user|username|library|libraryz|playtron|mock|jimmac|sam|runner|kekekeks|deck|deH)|/mnt/(a|games)?'
found=$({ grep -rhaoE '/home/[A-Za-z0-9._-]+|/mnt/[A-Za-z0-9._-]*|/tmp/claude-[0-9]*' "$dir" || true
  find "$dir" -type l -printf '%l\n'; } | { grep -E '^/(home|mnt)/|^/tmp/claude-' || true; } | { grep -vxE "$allowed" || true; } | sort -u)
[[ -z $found ]] || die "names paths of a PC: $(tr '\n' ' ' <<<"$found")"
names=()
for w in "$@"; do
  [[ $w == */* ]] || { names+=(-e "$w"); continue; }
  hit=$({ grep -rliaF -e "$w" "$dir" || true; } | sed -n 1,3p)
  [[ -z $hit ]] || die "names a path of this PC in: $(sed "s,^$dir/,," <<<"$hit" | tr '\n' ' ')"
done
if (( ${#names[@]} )); then
  # a short name turns up by chance in packed data: only as a whole word, in a run of 8 characters that can be read
  hit=$(find "$dir" -type f -print0 | while IFS= read -r -d '' f; do
    line=$({ strings -a -n 8 -- "$f"; strings -a -el -n 8 -- "$f"; } | { grep -iwF "${names[@]}" || true; } | sed -n 1p)
    [[ -z $line ]] || printf '%s: %s\n' "${f#"$dir"/}" "${line:0:160}"
  done | sed -n 1,3p)
  [[ -z $hit ]] || die "names the person or the PC it was built by: $hit"
fi

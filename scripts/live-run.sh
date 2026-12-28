#!/bin/bash
# Starts the console of a live-round step (spec 11, L0; review 1 safety-11e, review 3 safety-9).
#
#   scripts/live-run.sh <folder> [--game-id <Lutris id>] [--binary <path>] [-- <console args>...]
#
#   <folder>       the round's safety copy (scripts/live-backup.sh): the round does not start without it
#   --game-id ID   the only game whose Properties may be saved in this step (the throwaway of L2);
#                  without it no game's Properties may be saved (LCO_LIVE_GAME_ID=none, as in L1)
#   --binary PATH  the phase 4 console (default: target/release/lutris-console of this checkout)
#
# It refuses while another lutris-console runs (a process of that name, or the app lock held), refuses an
# id that is not a positive whole number and a test build (a --version ending in +e2e), then replaces
# itself with the console, LCO_LIVE_GAME_ID set in its environment. While that variable is set the Real
# policy refuses a Properties save for any other game (crates/lco-core/src/policy.rs, LiveGuard); a
# console started any other way has it unset. Exit (before the console starts): 1 refused, 2 usage,
# 3 another console runs.
set -u
LIVE_NAME=live-run.sh
SELF_DIR=$(dirname "$(readlink -f "$0")")
# shellcheck source=scripts/live-lib.sh
. "$SELF_DIR/live-lib.sh"

usage="usage: scripts/live-run.sh <folder> [--game-id <Lutris id>] [--binary <path>] [-- <console args>...]"
F= GAME=none BIN=$SELF_DIR/../target/release/lutris-console
while [[ $# -gt 0 ]]; do
  case $1 in
    --game-id)
      [[ $# -ge 2 ]] || live_die "$usage" 2
      [[ $2 =~ ^[1-9][0-9]{0,17}$ ]] || live_die "--game-id must be a Lutris game id (a positive whole number), not '$2'" 2
      GAME=$2; shift 2 ;;
    --binary) [[ $# -ge 2 ]] || live_die "$usage" 2; BIN=$2; shift 2 ;;
    --) shift; break ;;
    -*) live_die "$usage" 2 ;;
    *) [[ -z $F ]] || live_die "$usage" 2; F=$1; shift ;;
  esac
done
[[ -n $F ]] || live_die "$usage" 2
[[ -d $F ]] && live_is_copy "$F" || live_die "$F is not a safety copy: run scripts/live-backup.sh <folder> first (L0)" 1
live_paths
[[ -x $BIN ]] || live_die "no console at $BIN (build it, or pass --binary)" 1
version=$("$BIN" --version 2>/dev/null) || live_die "$BIN --version failed" 1
[[ $version == *+e2e ]] && live_die "$BIN is a test build ($version); the live round runs the real build" 1
if ! why=$(live_busy); then
  # a running Lutris is fine here (L1, L2 and L4 need it); another console is not
  console=$(grep -v '^Lutris runs' <<<"$why")
  if [[ -n $console ]]; then
    printf '%s\n' "$console" | sed "s/^/$LIVE_NAME: /" >&2
    live_die "another console runs: quit it first (nothing started, nothing stopped)" 3
  fi
fi
echo "$LIVE_NAME: starting $BIN with LCO_LIVE_GAME_ID=$GAME (safety copy $F)" >&2
export LCO_LIVE_GAME_ID=$GAME
exec "$BIN" "$@"

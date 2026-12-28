#!/bin/sh
# The throwaway game of the live round (spec 11, L2): Lutris runs it as the executable of "LCO Throwaway"
# (copied to ~/Dev/sandbox/lco-live-<date>/throwaway.sh). It writes throwaway.out beside itself
# with its arguments, one per line, and the value of LCO_PROP_TEST, then exits 0.
#
#   throwaway.out:   args: <count>
#                    arg: <each argument>
#                    LCO_PROP_TEST=<value>     (or LCO_PROP_TEST unset)
out=$(dirname "$0")/throwaway.out
{
  echo "args: $#"
  for a in "$@"; do printf 'arg: %s\n' "$a"; done
  if [ "${LCO_PROP_TEST+set}" = set ]; then printf 'LCO_PROP_TEST=%s\n' "$LCO_PROP_TEST"; else echo "LCO_PROP_TEST unset"; fi
} >"$out.tmp" && mv -f "$out.tmp" "$out"

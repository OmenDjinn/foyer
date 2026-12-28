# shellcheck shell=bash
# The load check of the benchmarks (phase 4 spec 9 "Release build and the load check"; phase perf spec 5.1), sourced
# by benchmark scripts so they wait and give up the same way (nothing sources it since bench.sh and frame-bench.sh
# were deleted in 10c; nxe-baseline.sh has its own quiet check). Never run.
#   load_check   waits while the 1-minute load is not below LCO_BENCH_MAX_LOAD (default 4), checking every 15 s and
#                printing the load, for up to LCO_BENCH_WAIT_S (default 300) seconds; returns 0 when it fell below,
#                75 "machine busy, not measured" when it did not
#   load_now     the 1-minute load now; load_below N: 0 when N is below the limit
# LCO_BENCH_LOADAVG=<file> reads the load from that file instead of /proc/loadavg (self-tests only); such a file of
# more than one line is a queue: each read takes its first line away, the last line stays (a stand-in run can leave
# one load for the check right after it and another for the next one). LOAD_WHO is the word the lines start with
# (default bench).
MAX_LOAD=${LCO_BENCH_MAX_LOAD:-4}
WAIT_S=${LCO_BENCH_WAIT_S:-300}
STEP_S=15
LOADAVG=${LCO_BENCH_LOADAVG:-/proc/loadavg}
LOAD_WHO=${LOAD_WHO:-bench}

load_now() {
  if [[ -n ${LCO_BENCH_LOADAVG:-} ]] && (($(wc -l <"$LOADAVG") > 1)); then
    head -1 "$LOADAVG" | cut -d' ' -f1
    sed -i 1d "$LOADAVG"
    return
  fi
  cut -d' ' -f1 "$LOADAVG"
}
load_below() { awk -v l="$1" -v m="$MAX_LOAD" 'BEGIN { exit !(l < m) }'; }
load_check() { # waits for the load to fall below MAX_LOAD; returns 75 when it does not within WAIT_S seconds
  local waited=0 l
  while :; do
    l=$(load_now)
    if load_below "$l"; then
      echo "$LOAD_WHO: load $l (below $MAX_LOAD)"; return 0
    fi
    if (( waited >= WAIT_S )); then
      echo "$LOAD_WHO: load $l is still not below $MAX_LOAD after ${WAIT_S} s: machine busy, not measured"; return 75
    fi
    echo "$LOAD_WHO: load $l is not below $MAX_LOAD, waiting (${waited}/${WAIT_S} s)"
    sleep "$STEP_S"; waited=$((waited + STEP_S))
  done
}

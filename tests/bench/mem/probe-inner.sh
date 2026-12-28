#!/bin/bash
# The inner half of tests/bench/nxe-mem-probe.sh (phase perf spec 8.4): runs INSIDE the hidden session, as the command
# of tests/bench/run-hidden.sh. Ported from the speed check's probe.sh (sandbox lco-perf-2026-11-26/scripts, our own).
#
#   probe-inner.sh OUT [--env K=V]... [--heaptrack] -- BIN [ARG...]
#
# Starts BIN with the extra variables (for BIN only, not for KWin), under `heaptrack --record-only` with --heaptrack
# (data in OUT/heaptrack.zst), and finds its process (under heaptrack: the child whose executable is BIN).
# Every 0.5 s it adds a line to OUT/proc.tsv: wall time, CPU ticks (utime + stime), VmRSS, RssAnon, RssFile,
# RssShmem, VmSwap (kB, /proc/PID/status). When the e2e script writes OUT/req-NAME it writes OUT/NAME/:
# smaps_rollup.txt, status.txt, maps.tsv (Rss, Pss, Anonymous, Swap in kB per mapping name, summed from
# /proc/PID/smaps, "[anon]" for mappings without a name), threads.txt (thread name, CPU ticks), time, meminfo.txt
# (the system's /proc/meminfo and memory pressure: other work can push the app into swap, so a resident
# number alone can fall without anything being freed), children.tsv (every process below the app: pid, RssAnon,
# VmSwap in kB, name; the app's own figures leave them out); then OUT/sampled-NAME, which the script
# waits for. When BIN (and heaptrack) ended: OUT/app.rc, then OUT/probe-done, the marker run-hidden.sh waits for.
# Reads only /proc of its own child; writes only into OUT.
set -u
OUT=$1; shift
ENVS=(); HT=0
while [[ $# -gt 0 ]]; do
  case $1 in
    --env) ENVS+=("$2"); shift 2 ;;
    --heaptrack) HT=1; shift ;;
    --) shift; break ;;
    *) echo "probe-inner: unknown option $1" >&2; exit 2 ;;
  esac
done
BIN=$1; shift
REAL=$(readlink -f "$BIN")
LOG=$OUT/probe.log
echo "$EPOCHREALTIME" > "$OUT/t0"
if [[ $HT == 1 ]]; then
  env "${ENVS[@]}" heaptrack --record-only -o "$OUT/heaptrack" "$BIN" "$@" > "$OUT/app.log" 2>&1 &
else
  env "${ENVS[@]}" "$BIN" "$@" > "$OUT/app.log" 2>&1 &
fi
TOP=$!
APP=
for _ in $(seq 1 400); do
  for p in $TOP $(pgrep -P "$TOP"); do
    [[ $(readlink -f "/proc/$p/exe" 2>/dev/null) == "$REAL" ]] && APP=$p
  done
  [[ -n $APP ]] && break
  kill -0 "$TOP" 2>/dev/null || break
  sleep 0.05
done
finish() { wait "$TOP"; echo $? > "$OUT/app.rc"; echo "probe-inner: done $(date +%T)" >> "$LOG"; : > "$OUT/probe-done"; }
if [[ -z $APP ]]; then
  echo "probe-inner: no process runs $REAL" >> "$LOG"
  finish; exit 1
fi
echo "$APP" > "$OUT/app.pid"
echo "probe-inner: app pid $APP (heaptrack $HT) $(date +%T)" >> "$LOG"

sample() { # NAME: one checkpoint
  local d=$OUT/$1
  mkdir -p "$d"
  cat "/proc/$APP/smaps_rollup" > "$d/smaps_rollup.txt" 2>/dev/null
  cat "/proc/$APP/status" > "$d/status.txt" 2>/dev/null
  awk '
    /^[0-9a-f]+-[0-9a-f]+ / { name = "[anon]"; if (NF >= 6) { name = $6; for (i = 7; i <= NF; i++) name = name " " $i }; seen[name] = 1; next }
    /^Rss:/ { rss[name] += $2 } /^Pss:/ { pss[name] += $2 } /^Anonymous:/ { anon[name] += $2 } /^Swap:/ { swap[name] += $2 }
    END { for (n in seen) printf "%d\t%d\t%d\t%d\t%s\n", rss[n], pss[n], anon[n], swap[n], n }
  ' "/proc/$APP/smaps" 2>/dev/null | sort -rn > "$d/maps.tsv"
  for t in /proc/"$APP"/task/*; do
    printf '%s %s\n' "$(tr ' ' '_' < "$t/comm" 2>/dev/null)" "$(awk '{print $14 + $15}' "$t/stat" 2>/dev/null)"
  done > "$d/threads.txt"
  echo "$EPOCHREALTIME" > "$d/time"
  { cat /proc/meminfo; echo "pressure:"; cat /proc/pressure/memory; } > "$d/meminfo.txt" 2>/dev/null
  local kids=() todo=("$APP") p q  # every process below the app (helpers it starts: lco-theme, players, ...)
  while [[ ${#todo[@]} -gt 0 ]]; do
    p=${todo[0]}; todo=("${todo[@]:1}")
    for q in $(pgrep -P "$p"); do kids+=("$q"); todo+=("$q"); done
  done
  for q in "${kids[@]}"; do
    awk -v pid="$q" '/^Name:/ { n = $2 } /^RssAnon:/ { a = $2 } /^VmSwap:/ { s = $2 }
      END { if (n != "") printf "%s\t%d\t%d\t%s\n", pid, a, s, n }' "/proc/$q/status" 2>/dev/null
  done > "$d/children.tsv"
  : > "$OUT/sampled-$1"
}

while kill -0 "$APP" 2>/dev/null; do
  for req in "$OUT"/req-*; do
    [[ -e $req ]] || continue
    n=${req##*/req-}
    rm -f "$req"
    sample "$n"
    echo "probe-inner: sampled $n $(date +%T)" >> "$LOG"
  done
  read -r ut st < <(awk '{print $14, $15}' "/proc/$APP/stat" 2>/dev/null)
  mem=$(awk '/^(VmRSS|RssAnon|RssFile|RssShmem|VmSwap):/ { printf " %s", $2 }' "/proc/$APP/status" 2>/dev/null)
  [[ -n ${ut:-} ]] && echo "$EPOCHREALTIME $((ut + st))$mem" >> "$OUT/proc.tsv"
  sleep 0.5
done
finish

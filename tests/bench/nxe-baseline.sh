#!/bin/bash
# nxe-baseline.sh: the NXE console's RAM and frame time, measured the same way each time (one-host stage 0, P5;
# research/one-host-routes.md). One run is one nxe-mem-probe.sh run with NXE_FRAMES=1: the fx3 test kit at 2560x1440,
# the nxe-steps walk (Home, the Games channel across 31 games, three game pages, 60 s rest), RAM sampled at four
# checkpoints and the cost of every frame logged. A figure is the mean of N runs, with its spread
# (tests/bench/mem/baseline.py says what each figure is and how the verdict is made).
#
#   nxe-baseline.sh save [NAME] [--runs N] [--bin BIN] [--force]
#       copies BIN (default target/bench/release/lutris-console; lco-theme must stand beside it) with this checkout's
#       themes/ and nxe/ to target/bench/baseline-NAME/, so a later check can measure that same build again beside a
#       new one, measures the copy and writes tests/bench/baselines/nxe-NAME.txt (NAME: today's date). Nothing is
#       replaced unless every run succeeds.
#   nxe-baseline.sh check BASELINE_FILE [--runs N] [--bin BIN] [--themes DIR --nxe DIR]
#       measures BIN (with themes/ and nxe/ of this checkout unless both are given). When the baseline's copy is still
#       in target/bench/ (and still the build the file names), it is measured too, the two taking turns (A B, B A,
#       A B ...) so both see the same machine, and BIN is judged against it. Otherwise against the runs saved in
#       BASELINE_FILE, which can only give "over" or "inconclusive". The stage 1 kill gate.
#   nxe-baseline.sh report RUN_DIR...
#       the figures of finished runs (target/bench/mem/<label>); nothing is run.
# Options for save and check: --env K=V (repeatable; given to the measured build only, never to the baseline's copy), --runs N (default 5; 3 gives a noise band of about +/-40 MB on the library checkpoint),
# --warmup N (default 1): throw-away runs of each build first (the first run of a sitting came out about 20 MB lighter on
# 2026-12-14), --max-load L (default 1.0): the 1-minute load must be under L before each run, --max-gpu P (default 30):
# the GPU under P % busy (nvidia-smi, the mean of 3 one-second samples; not checked without nvidia-smi). Each wait
# gives up after 15 min. A run takes about 2.6 min: a check at the defaults is 12 runs, about 32 min.
# Exit codes: 0 ok, 1 a gated figure over its limit, 2 bad use, 3 a run failed or the baseline does not match its copy,
# 4 the machine never got quiet, 5 inconclusive (baseline.py).
set -u
W=$(cd "$(dirname "$0")/../.." && pwd)
S=$W/tests/bench/mem
BASES=$W/tests/bench/baselines
KIT=${LCO_NXE_KIT:-$HOME/Dev/sandbox/lutris-console-nxe-test-kit/fx3}
die() { echo "nxe-baseline.sh: $1" >&2; exit "${2:-2}"; }
[[ $# -ge 1 ]] || die "save, check or report (see the top of $0)"
MODE=$1; shift
RUNS=5; WARM=1; BIN=$W/target/bench/release/lutris-console; THEMES=; NXE=; MAXLOAD=1.0; MAXGPU=30
FORCE=0; NAME=$(date +%F); FILE=; ARGS=(); USERENV=(); PENV=0
val() { [[ $# -ge 2 && -n $2 && $2 != --* ]] || die "$1 needs a value"; }
while [[ $# -gt 0 ]]; do
  case $1 in
    --runs|--warmup|--bin|--themes|--nxe|--max-load|--max-gpu)
      val "$@"
      case $1 in
        --runs) RUNS=$2 ;; --warmup) WARM=$2 ;; --bin) BIN=$2 ;; --themes) THEMES=$2 ;; --nxe) NXE=$2 ;;
        --max-load) MAXLOAD=$2 ;; --max-gpu) MAXGPU=$2 ;;
      esac
      shift 2 ;;
    --env) val "$@"; [[ $2 == *=* ]] || die "--env takes K=V"; USERENV+=("$2"); shift 2 ;;
    --force) FORCE=1; shift ;;
    -*) die "unknown option $1" ;;
    *) ARGS+=("$1"); shift ;;
  esac
done
[[ $RUNS =~ ^[1-9][0-9]?$ ]] || die "--runs takes 1 to 99"
[[ $WARM =~ ^[0-9]$ ]] || die "--warmup takes 0 to 9"
[[ $MAXGPU =~ ^[0-9]+$ ]] || die "--max-gpu takes a whole percent"
MAXGPU=$((10#$MAXGPU))  # 08 is 8, not an octal error
[[ $MAXLOAD =~ ^[0-9]+(\.[0-9]+)?$ ]] || die "--max-load takes a number"
[[ -n $THEMES && -z $NXE || -z $THEMES && -n $NXE ]] && die "--themes and --nxe go together (one build's pair)"
[[ -z $THEMES ]] && { THEMES=$W/themes; NXE=$W/nxe; }

if [[ $MODE == report ]]; then
  [[ ${#ARGS[@]} -ge 1 ]] || die "report RUN_DIR..."
  exec python3 -I "$S/baseline.py" show "${ARGS[@]}"
fi

gpu_busy() {  # the GPU's busy percent, the mean of 3 one-second samples; n/a without nvidia-smi
  command -v nvidia-smi > /dev/null || { echo n/a; return; }
  local s=0 k v
  for k in 1 2 3; do
    v=$(nvidia-smi --query-gpu=utilization.gpu --format=csv,noheader,nounits 2> /dev/null | head -1)
    [[ $v =~ ^[0-9]+$ ]] || { echo n/a; return; }
    s=$((s + 10#$v)); sleep 1
  done
  echo $((s / 3))
}
LOADS=()
quiet() {  # waits (up to 15 min) for the 1-minute load and the GPU to drop under their limits
  local i=0 load gpu end=$((SECONDS + 900))
  while ((SECONDS < end)); do
    load=$(cut -d' ' -f1 /proc/loadavg); gpu=$(gpu_busy)
    [[ $gpu == n/a ]] || gpu=$gpu%
    if awk -v l="$load" -v m="$MAXLOAD" 'BEGIN { exit !(l < m) }' && { [[ $gpu == n/a ]] || ((${gpu%\%} < MAXGPU)); }; then
      LOADS+=("load $load gpu $gpu"); return 0
    fi
    ((i++ % 6 == 0)) && echo "  waiting for a quiet machine: load $load (under $MAXLOAD), GPU $gpu (under $MAXGPU%)" >&2
    sleep 7
  done
  return 1
}
mounted_below() { awk -v p="$1" '$2 == p || index($2, p "/") == 1 { f = 1 } END { exit !f }' /proc/mounts; }
safe_rm() {  # PATH: removes a folder this script made, never across a mount (a test's runtime folder can hold one)
  [[ -e $1 || -L $1 ]] || return 0
  mounted_below "$1" && die "something is mounted at or below $1; not touching it" 3
  rm -rf --one-file-system -- "$1"
}
probe() {  # LABEL BIN THEMES NXE: one nxe-mem-probe.sh run into target/bench/mem/LABEL, checked
  local out=$W/target/bench/mem/$1
  mounted_below "$out" && die "something is mounted below $out; not touching it" 3  # nxe-mem-probe.sh empties $out
  quiet || die "the machine was not quiet for 15 min (load under $MAXLOAD, GPU under $MAXGPU%)" 4
  echo "run $1 ($(date +%T), ${LOADS[-1]})"
  local extra=() e
  [[ $PENV == 1 ]] && for e in "${USERENV[@]}"; do extra+=(--env "$e"); done  # --env: the measured build only
  "$W/tests/bench/nxe-mem-probe.sh" "$1" "$2" --env NXE_FRAMES=1 --env "LCO_BUILTIN_THEMES=$3" \
    --env "LCO_NXE_FILES=$4" "${extra[@]}" > "$W/target/bench/mem/$1.log" 2>&1
  python3 -I "$S/baseline.py" show "$out" > /dev/null || die "run $1 failed (see $out/ and $out.log)" 3
}
needbin() {
  BIN=$(readlink -f "$1") || die "no binary $1"
  [[ -f $BIN && -x $BIN ]] || die "no binary $1"
  [[ -x $(dirname "$BIN")/lco-theme ]] || die "lco-theme must stand beside $BIN"
}
treesum() { (cd "$1" && find . -type f -print0 | LC_ALL=C sort -z | xargs -0 sha256sum | sha256sum | cut -c1-16); }  # one order in every locale
sha() { sha256sum "$1" | cut -d' ' -f1; }
field() { sed -n "s/^$1 = //p" "$FILE" | head -1; }  # a "key = value" line of the baseline file
hostline() { echo "$(uname -r); $(nvidia-smi --query-gpu=name,driver_version --format=csv,noheader 2> /dev/null | head -1); $(nproc) threads"; }
walksum() { sha256sum "$S/nxe-steps" | cut -c1-16; }
mkdir -p "$W/target/bench/mem"

case $MODE in
save)
  [[ ${#ARGS[@]} -le 1 ]] || die "save [NAME]"
  [[ ${#ARGS[@]} -eq 1 ]] && NAME=${ARGS[0]}
  [[ $NAME =~ ^[A-Za-z0-9._-]+$ ]] || die "NAME: letters, digits, . _ -"
  needbin "$BIN"
  [[ -d $KIT ]] || die "no test kit at $KIT (LCO_NXE_KIT)"
  FILE=$BASES/nxe-$NAME.txt; COPY=$W/target/bench/baseline-$NAME; NEW=$COPY.new
  [[ -e $FILE && $FORCE == 0 ]] && die "$FILE is there already (--force to measure it again)"
  mounted_below "$COPY" && die "something is mounted below $COPY; not touching it" 3
  # everything is made beside the old copy and file and swapped in only when every run succeeded
  DONE=0
  trap '[[ $DONE == 1 ]] || { safe_rm "$NEW"; rm -f "$FILE.new"; }' EXIT
  safe_rm "$NEW"; mkdir -p "$NEW/share" "$BASES"
  cp "$BIN" "$NEW/lutris-console" && cp "$(dirname "$BIN")/lco-theme" "$NEW/lco-theme" &&
    cp -r "$THEMES" "$NEW/share/shipped-themes" &&
    cp -rL "$NXE" "$NEW/share/shipped-nxe" || die "could not copy the build to $NEW" 3  # nxe/lib/lco links into themes/
  META=$W/target/bench/mem/baseline-$NAME.meta
  {
    echo "# The NXE console's RAM and frame time on one build (tests/bench/nxe-baseline.sh; one-host stage 0, P5)."
    echo "# Each figure is the mean of the runs below, with its spread; tests/bench/mem/baseline.py says what each one"
    echo "# is. Measure a new build against it (the stage 1 kill gate):"
    echo "#   tests/bench/nxe-baseline.sh check tests/bench/baselines/nxe-$NAME.txt --bin <new lutris-console>"
    echo "name = $NAME"
    echo "measured = $(date '+%F %T %Z')"
    echo "git = $(git -C "$W" describe --always --dirty) ($(git -C "$W" status --porcelain | wc -l) paths changed or new in the worktree)"
    echo "binary = $BIN"
    echo "binary_sha256 = $(sha "$NEW/lutris-console")"
    echo "binary_built = $(date -r "$BIN" '+%F %T %Z')"
    echo "themes_sum = $(treesum "$NEW/share/shipped-themes")"
    echo "nxe_sum = $(treesum "$NEW/share/shipped-nxe")"
    echo "copy = target/bench/baseline-$NAME (the binary, lco-theme, themes/ and nxe/ as measured; not in git)"
    echo "kit = $KIT"
    echo "kit_sum = $(treesum "$KIT")"
    echo "walk = tests/bench/mem/nxe-steps ($(walksum)), 2560x1440, NXE_FRAMES=1"
    echo "host = $(hostline)"
    echo "warmup = $WARM"
  } > "$META"
  echo "baseline $NAME: $WARM warm-up and $RUNS measured runs of $BIN"
  for ((i = 1; i <= WARM; i++)); do
    probe "nxe-$NAME-warm$i" "$NEW/lutris-console" "$NEW/share/shipped-themes" "$NEW/share/shipped-nxe"
  done
  LOADS=(); LABELS=()
  for ((i = 1; i <= RUNS; i++)); do
    probe "nxe-$NAME-$i" "$NEW/lutris-console" "$NEW/share/shipped-themes" "$NEW/share/shipped-nxe"
    LABELS+=("$W/target/bench/mem/nxe-$NAME-$i")
  done
  printf 'quiet before each run = %s\n' "$(IFS=';'; echo "${LOADS[*]}")" >> "$META"
  python3 -I "$S/baseline.py" write "$FILE.new" "$META" "${LABELS[@]}" || exit 3
  safe_rm "$COPY"; mv "$NEW" "$COPY" && mv "$FILE.new" "$FILE" || die "could not move the new baseline into place" 3
  DONE=1
  echo "written: $FILE (the runs measured the copy at $NEW, now $COPY)"
  ;;
check)
  [[ ${#ARGS[@]} -eq 1 ]] || die "check BASELINE_FILE"
  FILE=$(readlink -f "${ARGS[0]}") && [[ -f $FILE ]] || die "no baseline ${ARGS[0]}"
  needbin "$BIN"; THEMES=$(readlink -f "$THEMES"); NXE=$(readlink -f "$NXE")
  [[ -d $THEMES && -d $NXE ]] || die "no themes/ or nxe/ at $THEMES, $NXE"
  NAME=$(field name); COPY=$W/target/bench/baseline-$NAME
  [[ -n $NAME ]] || die "$FILE has no name line" 3
  WARN=()
  # what is measured, and whether it is what the caller thinks
  BSHA=$(sha "$BIN")
  echo "new:      $BIN (built $(date -r "$BIN" '+%F %T'), sha256 ${BSHA:0:16}), themes $THEMES, nxe $NXE"
  NEWER=$(find "$W/crates" "$W/Cargo.lock" -newer "$BIN" \( -name '*.rs' -o -name '*.slint' -o -name 'Cargo.*' \) \
    -not -path '*/tests/*' -not -path '*/benches/*' -not -name 'tests.rs' -not -name '*_tests.rs' -not -name '*_tests_*.rs' -print -quit 2> /dev/null)
  [[ -n $NEWER ]] && WARN+=("sources changed after the new binary was built (${NEWER#"$W/"}, ...): is it the build you mean?")
  [[ $BSHA == "$(field binary_sha256)" ]] && WARN+=("the new binary is the baseline's own build: this is a self-check")
  [[ $(walksum) == "$(field walk | sed -n 's/.*(\([0-9a-f]*\)).*/\1/p')" ]] ||
    WARN+=("the walk (tests/bench/mem/nxe-steps) changed since the baseline: its saved runs walked another path")
  KS=$(field kit_sum)
  if [[ -z $KS ]]; then WARN+=("the baseline did not record the test kit's sum")
  elif [[ ${KS:0:16} != "$(treesum "$KIT")" ]]; then WARN+=("the test kit ($KIT) changed since the baseline")
  fi
  [[ $(field host) == "$(hostline)" ]] ||
    WARN+=("the machine changed since the baseline (then: $(field host); now: $(hostline)): its saved runs are from another setup")
  USE=0
  if [[ ! -x $COPY/lutris-console ]]; then
    echo "baseline: the copy ($COPY) is gone: judging against the runs saved in $FILE"
  elif [[ $(sha "$COPY/lutris-console") != "$(field binary_sha256)" ]]; then
    die "the copy's binary ($COPY/lutris-console) is not the build $FILE names (binary_sha256): save the baseline again" 3
  elif [[ $(treesum "$COPY/share/shipped-themes") != "$(field themes_sum)" || \
          $(treesum "$COPY/share/shipped-nxe") != "$(field nxe_sum)" ]]; then
    die "the copy's themes/ or nxe/ ($COPY/share) are not the ones $FILE names: save the baseline again" 3
  else
    USE=1
    echo "baseline: $COPY (the build $(basename "$FILE") names, sha256 $(field binary_sha256 | cut -c1-16))"
  fi
  for w in "${WARN[@]}"; do echo "WARNING: $w"; done
  a() { probe "check-$1" "$COPY/lutris-console" "$COPY/share/shipped-themes" "$COPY/share/shipped-nxe"; }
  b() { PENV=1; probe "check-$1" "$BIN" "$THEMES" "$NXE"; PENV=0; }
  for ((i = 1; i <= WARM; i++)); do
    ((USE)) && a "warm-a$i"
    b "warm-b$i"
  done
  A=(); B=()
  for ((i = 1; i <= RUNS; i++)); do
    if ((USE && i % 2 == 1)); then a "a$i"; b "b$i"
    elif ((USE)); then b "b$i"; a "a$i"
    else b "b$i"
    fi
    ((USE)) && A+=("$W/target/bench/mem/check-a$i")
    B+=("$W/target/bench/mem/check-b$i")
  done
  WARGS=(); for w in "${WARN[@]}"; do WARGS+=(--warn "$w"); done
  if ((USE)); then
    python3 -I "$S/baseline.py" compare "$FILE" --base "${A[@]}" --new "${B[@]}" "${WARGS[@]}"
  else
    python3 -I "$S/baseline.py" compare "$FILE" --new "${B[@]}" "${WARGS[@]}"
  fi
  ;;
*) die "save, check or report (see the top of $0)" ;;
esac

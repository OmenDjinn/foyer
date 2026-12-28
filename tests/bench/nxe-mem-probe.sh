#!/bin/bash
# nxe-mem-probe.sh LABEL BIN [--env K=V]... [--heaptrack]   -> target/bench/mem/LABEL/report.txt
# The memory probe for the NXE look: the same hidden run and sampler (mem/probe-inner.sh), but the app
# is driven by NXE_STEPS (mem/nxe-steps: Home, the Games channel, a scroll through 31 games, 60 s idle) and the four
# checkpoints are asked for on a timer (mem/nxe-inner.sh) since NXE has no e2e script. Needs the NXE test kit beside the
# repo (LCO_NXE_KIT, default the sandbox fx3) and lco-theme beside BIN. Used for the RAM work of 2026-12-09/10.
# --heaptrack needs a BIN built without jemalloc (cargo build --no-default-features -p lco-ui ...; crates/lco-ui/src/alloc.rs):
# heaptrack follows glibc's malloc and sees next to nothing of a jemalloc build. STEPS=FILE and INNER=FILE replace the walk
# and the checkpoint timer (the 'away' probe of research/ram-plan-2026-12-20.md does that).
set -u
W=$(cd "$(dirname "$0")/../.." && pwd)
S=$W/tests/bench/mem
KIT=${LCO_NXE_KIT:-$HOME/Dev/sandbox/lutris-console-nxe-test-kit/fx3}
LABEL=$1; BIN=$(readlink -m "$2"); shift 2
ENVS=(); HT=(); while [[ $# -gt 0 ]]; do case $1 in --env) ENVS+=(--env "$2"); shift 2;; --heaptrack) HT=(--heaptrack); shift;; *) echo "bad $1"; exit 2;; esac; done
# a folder of a hidden run is never deleted across a mount (a test's runtime folder can hold one; 2026-12-14)
safe_rm() { if awk -v p="$1" '$2 == p || index($2, p "/") == 1 { f = 1 } END { exit !f }' /proc/mounts; then
  echo "nxe-mem-probe: something is mounted at or below $1, not touching it" >&2; exit 3; fi; rm -rf --one-file-system -- "$1"; }
OUT=$W/target/bench/mem/$LABEL; safe_rm "$OUT"; mkdir -p "$OUT"; D=$OUT/run.png.d; FX=$OUT/fixture; mkdir -p "$D" "$FX"
for e in "$KIT"/* "$KIT"/.lco-fixture; do [[ -e $e ]] || continue; [[ $(basename "$e") == tools ]] && continue; cp -a "$e" "$FX/"; done
cp "${STEPS:-$S/nxe-steps}" "$D/steps"; cp "${INNER:-$S/nxe-inner.sh}" "$D/inner.sh"
VERSION=$(env -u WAYLAND_DISPLAY -u DISPLAY "$BIN" --version 2>/dev/null | head -1)
RLOG="warn,lutris_console=info,lutris_console::images=debug,lco_core=info,lco_input=info,lco_themes=info,lco_desktop=info,lco_state=info,lco_rules=info,lco_nxe=info,lco_media=info,lco_avatar=info,lco::theme=warn"
{ echo "label = $LABEL"; echo "binary = $BIN"; echo "version = ${VERSION:-unknown}"; echo "env = ${ENVS[*]:-(none)}"; echo "covers = yes"; echo "downs = nxe-steps"; echo "heaptrack = ${HT[0]:-no}"; echo "fixture = $KIT"; echo "load_start = $(cut -d' ' -f1-3 /proc/loadavg)"; echo "started = $(date '+%F %T')"; } > "$OUT/meta.txt"
cd "$W"
env -u WAYLAND_DISPLAY -u DISPLAY -u DBUS_SESSION_BUS_ADDRESS -u PULSE_SERVER -u PIPEWIRE_REMOTE \
  tests/bench/run-hidden.sh --out "$OUT/run.png" --size 2560x1440 --fixture "$FX" --path-mode clean --marker "$D/probe-done" --timeout 300 -- \
  "$D/inner.sh" "$D" "$W/tests/bench/mem/probe-inner.sh" "$D" --env "LCO_LUTRIS_DATA_DIR=$FX/data/lutris" --env LCO_E2E_NOW=1795210000 \
  --env "LCO_BUILTIN_THEMES=$W/themes" --env "LCO_NXE_FILES=$W/nxe" --env LCO_E2E_NXE=1 --env "NXE_STEPS=$D/steps" --env NXE_NO_PAD=1 \
  --env "RUST_LOG=$RLOG" "${ENVS[@]}" "${HT[@]}" -- "$BIN" > "$OUT/run-hidden.log" 2>&1
RH=$?
{ echo "load_end = $(cut -d' ' -f1-3 /proc/loadavg)"; echo "ended = $(date '+%F %T')"; echo "run_hidden_exit = $RH"; } >> "$OUT/meta.txt"
safe_rm "$FX"
grep -o "theme compiled in [0-9]* ms" "$D/app.log" | tee "$OUT/compile.txt"
ls "$D" | grep -c png | sed 's/^/shots: /'
python3 -I "$W/tests/bench/mem/report.py" "$OUT"
echo "run-hidden exit $RH"

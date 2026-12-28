#!/bin/bash
# isolate.sh: run a command so it cannot reach the real desktop session,
# real devices, the system bus, the user's Lutris/Steam data or the network.
#
# usage: isolate.sh [--net] [--rw DIR]... [--pidfile FILE] FIXTURE-DIR session|clean -- COMMAND [ARG...]
#
#   FIXTURE-DIR  absolute folder (created if missing). HOME and every XDG_*_HOME
#                point inside it. XDG_RUNTIME_DIR = /run/lgui/rt (mode 0700) on the
#                sandbox's private tmpfs /run (short path: Wayland socket names
#                must fit in 108 bytes, which a deep fixture path would not).
#   session|clean  PATH mode. session = the PATH apps started from the KDE menu
#                get (includes ~/.local/bin, so the lutris-steamgrid shell
#                wrapper shadows /usr/bin/lutris). clean = the same without
#                ~/.local/bin. In both, tests/bench/shims comes first.
#   --net        keep network access (default: new empty network namespace,
#                only loopback).
#   --rw DIR     bind DIR read-write into the sandbox (e.g. a screenshot folder).
#   --dev NODE   expose one host device node (e.g. /dev/dri/renderD128). Off by
#                default: Chromium opens every gamepad it finds in /dev/input.
#                Needed only by a nested KWin whose screenshots must go through
#                the GPU. Never pass /dev/input/*, /dev/hidraw*, /dev/i2c-*.
#   --pidfile F  write the PID of the sandbox's bwrap process to F.
#   --env K=V    pass one extra variable into the sandbox (e.g. SLINT_BACKEND=winit-skia-software,
#                LCO_LUTRIS_DATA_DIR=...). Real-session names (WAYLAND_DISPLAY, DISPLAY, DBUS_*,
#                PULSE_*, PIPEWIRE_*, XDG_RUNTIME_DIR) are refused by the preflight.
#
# Layers (outside in):
#   1. env -i: the child environment is built from a whitelist, so the real
#      WAYLAND_DISPLAY, DISPLAY, DBUS_SESSION_BUS_ADDRESS, XDG_RUNTIME_DIR,
#      PULSE_*, PIPEWIRE_* cannot leak by accident. Preflight still refuses to
#      run if the computed environment contains one of them.
#   2. bubblewrap: new PID/IPC/UTS/net namespaces, / read-only, a minimal /dev
#      (no /dev/input, hidraw, i2c, dri, snd: Chromium otherwise opens the real
#      gamepads), empty /run (no session bus, system bus, Wayland, PulseAudio,
#      PipeWire or udev sockets), empty /tmp (no X11 socket), empty ~
#      (no Lutris data, Steam, API keys), die-with-parent (every process inside
#      dies when this script or bwrap dies).
#   3. a private session bus (dbus-run-session + bus.conf, no service activation).
#   4. PATH shims for ddcutil, systemctl, loginctl, reboot, ... (tests/bench/shims).
# After the command: fails loudly (exit 97) if ~/.config/lutris appeared.
set -u

SELF=$(readlink -f "${BASH_SOURCE[0]}")
HERE=$(dirname "$SELF")
# the user's real home from the passwd entry, not from $HOME (which may be a fixture): LCO_REAL_HOME overrides
REAL_HOME=${LCO_REAL_HOME:-$(getent passwd "$(id -u)" | cut -d: -f6)}
[[ -n $REAL_HOME && -d $REAL_HOME ]] || { echo "isolate.sh: cannot find the real home (set LCO_REAL_HOME)" >&2; exit 2; }
REAL_LUTRIS_CONFIG=$REAL_HOME/.config/lutris
SESSION_PATH=$REAL_HOME/.rokit/bin:$REAL_HOME/.local/bin:/usr/local/bin:/usr/bin:/bin:/usr/local/sbin:/opt/cuda/bin:$REAL_HOME/.local/share/flatpak/exports/bin:/var/lib/flatpak/exports/bin:/usr/lib/jvm/default/bin:/usr/bin/site_perl:/usr/bin/vendor_perl:/usr/bin/core_perl

die() { echo "isolate.sh: $*" >&2; exit "${2:-2}"; }

# ---------------------------------------------------------------- inner stage
# Runs inside the sandbox (started by the outer stage below).
if [[ ${1:-} == --inner ]]; then
  shift
  [[ ${1:-} == -- ]] && shift
  # Re-check from inside: nothing of the real session is visible.
  for v in WAYLAND_DISPLAY DISPLAY DBUS_SESSION_BUS_ADDRESS PULSE_SERVER PIPEWIRE_REMOTE; do
    [[ -z ${!v:-} ]] || die "inner: $v is set ($v=${!v})" 3
  done
  [[ $XDG_RUNTIME_DIR == /run/lgui/rt ]] || die "inner: XDG_RUNTIME_DIR is $XDG_RUNTIME_DIR" 3
  mkdir -p -m 700 /run/lgui/rt && chmod 700 /run/lgui/rt || die "inner: cannot create private runtime dir" 3
  for p in /run/user /run/dbus /run/systemd /run/user/$(id -u) /tmp/.X11-unix /run/udev; do
    [[ ! -e $p ]] || die "inner: $p is visible inside the sandbox" 3
  done
  [[ ! -e /dev/input && ! -e /dev/hidraw0 && ! -e /dev/i2c-0 && ! -e /dev/dri/card1 ]] || die "inner: real device nodes visible" 3
  exec dbus-run-session --config-file="$HERE/bus.conf" -- "$@"
fi

# ---------------------------------------------------------------- outer stage
NET=0
RW=()
DEVS=()
PIDFILE=
EXTRA=()
while [[ ${1:-} == --* && ${1:-} != -- ]]; do
  case $1 in
    --net) NET=1; shift ;;
    --rw) [[ -n ${2:-} ]] || die "--rw needs a directory"; RW+=("$(readlink -f "$2")"); shift 2 ;;
    --dev)
      [[ -n ${2:-} ]] || die "--dev needs a device node"
      case $2 in /dev/input* | /dev/hidraw* | /dev/i2c* | /dev/snd* | /dev/dri/card*) die "refusing to expose $2" ;; esac
      DEVS+=("$2"); shift 2 ;;
    --env) [[ ${2:-} == *=* ]] || die "--env needs K=V"; EXTRA+=("$2"); shift 2 ;;
    --pidfile) [[ -n ${2:-} ]] || die "--pidfile needs a file"; PIDFILE=$2; shift 2 ;;
    *) die "unknown option $1" ;;
  esac
done
FIXTURE=${1:-}; MODE=${2:-}
[[ -n $FIXTURE && -n $MODE ]] || die "usage: isolate.sh [--net] [--rw DIR] [--pidfile F] FIXTURE-DIR session|clean -- COMMAND..."
shift 2
[[ ${1:-} == -- ]] || die "missing -- before the command"
shift
[[ $# -gt 0 ]] || die "no command given"
[[ $FIXTURE == /* ]] || die "fixture dir must be an absolute path: $FIXTURE"
[[ $MODE == session || $MODE == clean ]] || die "PATH mode must be session or clean, got: $MODE"

command -v bwrap >/dev/null || die "bwrap (bubblewrap) is required; refusing to run unsandboxed" 4
command -v dbus-run-session >/dev/null || die "dbus-run-session is required" 4

FIXTURE=$(readlink -m -- "$FIXTURE")
# Refuse fixtures that are, or sit inside, the user's real home (r2 final: the console's own folders, .ssh, keyrings
# and so on were accepted before). Only a work folder under $REAL_HOME/Dev (a link to the work drive) is allowed.
REAL_HOME_R=$(readlink -m -- "$REAL_HOME")
case $FIXTURE in
  "$REAL_HOME"/Dev/* | "$REAL_HOME_R"/Dev/* ) ;;
  "$REAL_HOME" | "$REAL_HOME"/* | "$REAL_HOME_R" | "$REAL_HOME_R"/* | /run/user/* | / )
    die "refusing fixture inside real user data: $FIXTURE" ;;
esac
mkdir -p "$FIXTURE" || die "cannot create $FIXTURE"

mkdir -p "$FIXTURE"/{home,config,data,cache,state}

# Real-session variables that must never reach the child.
REAL_RT=${XDG_RUNTIME_DIR:-/run/user/$(id -u)}

if [[ $MODE == session ]]; then
  CHILD_PATH="$HERE/shims:$SESSION_PATH"
else
  CHILD_PATH="$HERE/shims:${SESSION_PATH//"$REAL_HOME"\/.local\/bin:/}"
fi

ENVV=(
  "PATH=$CHILD_PATH"
  "HOME=$FIXTURE/home" "USER=${USER:-$(id -un)}" "LOGNAME=${USER:-$(id -un)}"
  "XDG_CONFIG_HOME=$FIXTURE/config" "XDG_DATA_HOME=$FIXTURE/data"
  "XDG_CACHE_HOME=$FIXTURE/cache" "XDG_STATE_HOME=$FIXTURE/state"
  "XDG_RUNTIME_DIR=/run/lgui/rt"
  "XDG_CURRENT_DESKTOP=KDE" "XDG_SESSION_TYPE=wayland"
  "LANG=${LANG:-en_US.UTF-8}"
  "LUTRIS_STEAMGRID_DISABLE=1"
  "SDL_JOYSTICK_HIDAPI=0" "SDL_HIDAPI_IGNORE_DEVICES=all"
  "LGUI_FIXTURE=$FIXTURE" "LGUI_SHIM_LOG=$FIXTURE/shim.log"
  "PYTHONDONTWRITEBYTECODE=1"
)
ENVV+=("${EXTRA[@]}")
# Preflight on the computed environment.
for kv in "${ENVV[@]}"; do
  case $kv in
    WAYLAND_DISPLAY=* | DISPLAY=* | DBUS_SESSION_BUS_ADDRESS=* | PULSE_SERVER=* | PIPEWIRE_REMOTE=* | WAYLAND_SOCKET=*)
      die "preflight: real session variable would leak: ${kv%%=*}" 3 ;;
    XDG_RUNTIME_DIR=*)
      [[ ${kv#*=} == /run/lgui/rt && ${kv#*=} != "$REAL_RT" ]] || die "preflight: XDG_RUNTIME_DIR would leak: $kv" 3 ;;
    HOME=* | XDG_*_HOME=*)
      [[ ${kv#*=} == "$FIXTURE"/* ]] || die "preflight: $kv is outside the fixture" 3 ;;
  esac
done

LUTRIS_BEFORE=absent
[[ -e $REAL_LUTRIS_CONFIG ]] && LUTRIS_BEFORE=present

BW=(
  bwrap --die-with-parent --unshare-pid --unshare-ipc --unshare-uts
  --ro-bind / / --dev /dev --proc /proc
  --tmpfs /tmp --tmpfs /run --tmpfs "$REAL_HOME"
)
[[ $NET == 1 ]] || BW+=(--unshare-net)
# session mode keeps the real ~/.local/bin and ~/.rokit/bin visible (read-only),
# because the stage-2 launch bug depends on them.
if [[ $MODE == session ]]; then
  for d in "$REAL_HOME/.local/bin" "$REAL_HOME/.rokit/bin"; do
    [[ -d $d ]] && BW+=(--ro-bind "$d" "$d")
  done
fi
for d in "${DEVS[@]}"; do BW+=(--dev-bind "$d" "$d"); done
BW+=(--bind "$FIXTURE" "$FIXTURE")
for d in "${RW[@]}"; do BW+=(--bind "$d" "$d"); done
BW+=(--chdir "$FIXTURE")

env -i "${ENVV[@]}" "${BW[@]}" /bin/bash "$SELF" --inner -- "$@" &
BP=$!
[[ -z $PIDFILE ]] || echo "$BP" > "$PIDFILE"
trap 'kill -TERM "$BP" 2>/dev/null' TERM INT HUP
wait "$BP"; RC=$?
# a trapped signal interrupts the first wait; wait again for the real exit status
while kill -0 "$BP" 2>/dev/null; do wait "$BP"; RC=$?; done

if [[ $LUTRIS_BEFORE == absent && -e $REAL_LUTRIS_CONFIG ]]; then
  echo "isolate.sh: FATAL: $REAL_LUTRIS_CONFIG appeared during the run (it did not exist before). This silently switches the real Lutris to an empty config. Remove it by hand after checking what created it." >&2
  exit 97
fi
exit "$RC"

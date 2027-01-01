# shellcheck shell=bash
# Shared parts of scripts/live-backup.sh, live-restore.sh, live-check.sh and live-run.sh (spec 11, L0;
# D87). Sourced, never run. Nothing here writes anything.
#
# The folders are the ones Lutris and the console use in this environment: XDG_DATA_HOME when it is
# absolute, else $HOME/.local/share (the rule of scripts/install.sh and of lco-ext's paths); the runtime
# folder of the extension host lock is $XDG_RUNTIME_DIR/lutris-console. In the user's session these are the
# real folders; the hidden tests (tests/live/selftest.sh) run the scripts inside tests/bench/isolate.sh,
# where HOME and every XDG_* folder are a fixture's and /proc shows only the sandbox's processes.

live_die() { # message [exit code]
  echo "$LIVE_NAME: $1" >&2
  exit "${2:-1}"
}

# LUTRIS_DIR, CONSOLE_DIR, RUNTIME_DIR of this environment
live_paths() {
  [[ ${HOME:-} == /* ]] || live_die "HOME is not an absolute path" 2
  local data config
  if [[ ${XDG_DATA_HOME:-} == /* ]]; then data=$XDG_DATA_HOME; else data=$HOME/.local/share; fi
  if [[ ${XDG_CONFIG_HOME:-} == /* ]]; then config=$XDG_CONFIG_HOME; else config=$HOME/.config; fi
  # the library Foyer uses: that of its own Lutris once there is one, else the system's (crates/lco-base/src/parts.rs)
  LUTRIS_DIR=$data/lutris
  LUTRIS_NAME=net.lutris.Lutris
  if [[ -f $data/lutris-console/lutris/pga.db ]]; then
    LUTRIS_DIR=$data/lutris-console/lutris
    LUTRIS_NAME=org.lutrisconsole.Lutris
  fi
  CONSOLE_DIR=$data/lutris-console
  if [[ ${XDG_RUNTIME_DIR:-} == /* ]]; then
    RUNTIME_DIR=$XDG_RUNTIME_DIR/lutris-console
  else
    RUNTIME_DIR=/tmp/lco-run-$(id -u)/lutris-console
  fi
  # Lutris keeps its game files in its data folder only while this folder does not exist (lutris.md
  # section 1); a layout these scripts do not know is refused, and the folder is never created
  [[ -e $config/lutris ]] && live_die "$config/lutris exists: Lutris then keeps its settings there, a layout these scripts do not handle" 2
  return 0
}

# A path inside a folder (or the folder itself)? Both made absolute without following a missing tail.
live_inside() { # path folder
  local p f
  p=$(realpath -m -- "$1") f=$(realpath -m -- "$2")
  [[ $p == "$f" || $p == "$f"/* ]]
}

# An sqlite3 URI that reads a database without writing anything beside it. A closed database (no -wal
# and no -journal file) is read as immutable: a plain read-only open of a WAL database would create -wal
# and -shm files next to it. With a -wal file the sidecars exist already and the normal read-only open
# reads them too; with a -journal file (a write in progress, or one that stopped halfway) an immutable
# read would see the half-written pages, so the normal open is used (live-backup.sh refuses first).
live_sqlite_uri() { # path
  local p=$1 enc
  enc=$(python3 -I -c 'import sys, urllib.parse; print(urllib.parse.quote(sys.argv[1], safe="/"))' "$p") || return 1
  if [[ -e $p-wal || -e $p-journal ]]; then echo "file:$enc?mode=ro"; else echo "file:$enc?mode=ro&immutable=1"; fi
}

# A rollback journal beside a database: Lutris or the console stopped in the middle of a write (or is
# writing now). Prints the file and returns 0 when there is one.
live_hot_journal() { # path
  [[ -e $1-journal ]] && echo "$1-journal"
}

# Is the data in use? Prints one line per reason and returns 1 when something holds it, 0 when it is free.
# It never stops anything. Checked: a lutris-console process of this user by exact name (the installed
# phase 3 console takes no app lock, so the scan is what sees it), the console's app lock and the
# extension host lock when their files exist (flock, released at once), and the Lutris probe of D55 (the
# session bus name of its window, and the /proc scan of crates/lco-core/src/procinfo.rs).
live_busy() {
  local out rc
  out=$(python3 -I - "$CONSOLE_DIR/app.lock" "$RUNTIME_DIR/host.lock" "$$" "$LUTRIS_NAME" <<'PY'
import fcntl, os, subprocess, sys

app_lock, host_lock, own, lutris = sys.argv[1], sys.argv[2], int(sys.argv[3]), sys.argv[4]
CONSOLE = "lutris-console"
LUTRIS = ("lutris", "lutris-steamgrid")
SHELLS = ("bash", "sh", "dash", "zsh", "fish")
skip = {os.getpid(), own, os.getppid()}
uid = os.getuid()
found = []


def base(arg):
    return os.path.basename(arg)


for name in os.listdir("/proc"):
    if not name.isdigit() or int(name) in skip:
        continue
    d = "/proc/" + name
    try:
        if os.stat(d).st_uid != uid:
            continue
        with open(d + "/comm", encoding="utf-8", errors="replace") as h:
            comm = h.read().strip()
        with open(d + "/cmdline", "rb") as h:
            argv = [a.decode("utf-8", "replace") for a in h.read().split(b"\0") if a]
    except OSError:
        continue
    if not argv:
        continue
    a0 = base(argv[0])
    interp = a0 in SHELLS or a0.startswith("python")
    if comm == CONSOLE or a0 == CONSOLE or (interp and len(argv) > 1 and base(argv[1]) == CONSOLE):
        found.append(f"a lutris-console process runs (pid {name}: {' '.join(argv)[:120]})")
    # crates/lco-core/src/procinfo.rs cmdline_is_lutris: the program is lutris or lutris-steamgrid, or
    # a Python interpreter running one of them
    elif a0 in LUTRIS or (a0.startswith("python") and any(base(a) in LUTRIS for a in argv[1:])):
        found.append(f"Lutris runs (pid {name}: {' '.join(argv)[:120]})")

for what, path in (("the console's app lock", app_lock), ("the extension host lock", host_lock)):
    if not os.path.exists(path):
        continue
    try:
        fd = os.open(path, os.O_RDONLY | os.O_NOFOLLOW)
    except OSError as e:
        found.append(f"{what} {path} cannot be checked: {e}")
        continue
    try:
        fcntl.flock(fd, fcntl.LOCK_EX | fcntl.LOCK_NB)
        fcntl.flock(fd, fcntl.LOCK_UN)
    except BlockingIOError:
        found.append(f"{what} is held ({path})")
    finally:
        os.close(fd)

# D55: the session bus name of a running Lutris (a read of the bus, no call to Lutris)
if os.environ.get("DBUS_SESSION_BUS_ADDRESS"):
    try:
        r = subprocess.run(["dbus-send", "--session", "--print-reply=literal", "--reply-timeout=2000",
                            "--dest=org.freedesktop.DBus", "/org/freedesktop/DBus",
                            "org.freedesktop.DBus.NameHasOwner", "string:" + lutris],
                           capture_output=True, text=True, timeout=5)
        if r.returncode == 0 and r.stdout.split() == ["boolean", "true"]:
            found.append(f"Lutris runs (the session bus name {lutris} has an owner)")
    except (OSError, subprocess.TimeoutExpired):
        pass

for line in found:
    print(line)
sys.exit(1 if found else 0)
PY
)
  rc=$?
  [[ -n $out ]] && printf '%s\n' "$out"
  return $rc
}

# The game files that differ between a safety copy and the live folder, one per line:
#   changed <name>   in both, other bytes
#   gone <name>      in the copy, not in the live folder
#   added <name>     in the live folder only (made after the copy)
live_yml_diff() { # copy-games-folder live-games-folder
  local copy=$1 live=$2 f n
  for f in "$copy"/*.yml; do
    [[ -e $f ]] || continue
    n=${f##*/}
    if [[ ! -e $live/$n ]]; then
      echo "gone $n"
    elif ! cmp -s -- "$f" "$live/$n"; then
      echo "changed $n"
    fi
  done
  for f in "$live"/*.yml; do
    [[ -e $f ]] || continue
    n=${f##*/}
    [[ -e $copy/$n ]] || echo "added $n"
  done
}

# Is this folder a safety copy made by live-backup.sh? (its marker has mode=copy and keep=1)
live_is_copy() { # folder
  [[ -f $1/.lco-fixture && -f $1/live-backup.info && -f $1/SHA256SUMS ]] || return 1
  local words
  words=$(tr -s ' \n' '\n\n' <"$1/.lco-fixture")
  grep -qx 'mode=copy' <<<"$words" && grep -qx 'keep=1' <<<"$words"
}

# A value of live-backup.info
live_info() { # folder key
  sed -n "s/^$2=//p" "$1/live-backup.info" | head -1
}

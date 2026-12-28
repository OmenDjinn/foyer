#!/bin/bash
# Build a dedicated writable synthetic fixture (in target/it/rw, on disk) and run the category tests
# that compare lco-core's writes with Lutris's own Game API (and the other way round): the flags
# round trip, the user's categories of spec 4.3 (core_cat_create_assign, core_cat_rename,
# core_cat_delete, core_cat_unassign) and lutris_reads_console_writes.py (Lutris's Game API, the window's
# query and the sidebar see the console's categories, hidden games and favourites; each puts the
# fixture's pga.db back when it ends, so they run first), and it_cat_lutris_readback (after each console
# write Lutris's Game.get_categories() reads the same and its remove_unused_categories finds nothing). Fixture only; the real Lutris is never touched.
set -eu
ROOT=$(cd "$(dirname "$0")/../../.." && pwd)
cd "$ROOT"
REAL_CFG=$(getent passwd "$(id -u)" | cut -d: -f6)/.config/lutris
[[ -e $REAL_CFG ]] && { echo "$REAL_CFG exists before the run" >&2; exit 97; }
FX=$ROOT/target/it/rw
JOBS=${JOBS:-3}
env -u WAYLAND_DISPLAY -u DISPLAY -u DBUS_SESSION_BUS_ADDRESS python3 tests/fixture/build_fixture.py "$FX" --force
env -u WAYLAND_DISPLAY -u DISPLAY -u DBUS_SESSION_BUS_ADDRESS LCO_FIXTURE_RW="$FX" \
  nice -n 15 cargo test -j "$JOBS" -p lco-core --test fixture_db -- --ignored --exact --test-threads=1 \
  core_cat_create_assign core_cat_rename core_cat_delete core_cat_unassign lutris_reads_console_writes it_cat_lutris_readback
env -u WAYLAND_DISPLAY -u DISPLAY -u DBUS_SESSION_BUS_ADDRESS LCO_FIXTURE_RW="$FX" \
  nice -n 15 cargo test -j "$JOBS" -p lco-core --test fixture_db -- --ignored --exact categories_roundtrip_with_lutris_api
[[ -e $REAL_CFG ]] && { echo "$REAL_CFG appeared" >&2; exit 97; }
echo "readback ok"

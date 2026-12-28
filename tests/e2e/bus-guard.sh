# Sourced by focus.sh --inner: the session bus must be the sandbox's own (r23-FK-5).
# lco_bus_guard [SYSTEM_SOCKET]: returns 1 when DBUS_SESSION_BUS_ADDRESS is unset, points into
# /run/user/, or when the system bus socket exists. The argument exists only so that
# tests/e2e/focus-guard-test.sh can tell the two clauses apart; callers use the default.
lco_bus_guard() {
  local sys=${1:-/run/dbus/system_bus_socket}
  [[ -n ${DBUS_SESSION_BUS_ADDRESS:-} && $DBUS_SESSION_BUS_ADDRESS != */run/user/* && ! -e $sys ]]
}

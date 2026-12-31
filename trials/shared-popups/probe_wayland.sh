#!/bin/sh
# usage: probe_wayland.sh APP OUT_DIR GTOUCH [CASE...]. Linux with GNOME Shell only.
set -eu
H=$(cd "$(dirname "$0")" && pwd)
mkdir -p "$2"; OUT=$(cd "$2" && pwd); APP=$1; GTOUCH=$3; shift 3
rm -rf "$OUT/runtime"; mkdir -m 700 "$OUT/runtime"
export XDG_RUNTIME_DIR="$OUT/runtime" GSETTINGS_BACKEND=memory
unset DISPLAY WAYLAND_DISPLAY DBUS_SESSION_BUS_ADDRESS
setsid timeout 300 dbus-run-session -- python3 "$H/probe_wayland.py" "$APP" "$OUT" "$GTOUCH" "$@" 2> "$OUT/session.err" &
group=$!
wait "$group" || true
kill -TERM -"$group" 2>/dev/null || true
fusermount3 -uz "$OUT/runtime/doc" 2>/dev/null || true

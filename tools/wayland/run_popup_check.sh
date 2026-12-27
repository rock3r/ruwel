#!/bin/sh
# Runs popup_check.py on a private headless GNOME Shell: its own session bus, XDG_RUNTIME_DIR and
# PipeWire, so nothing reaches a desktop session on the same machine. Linux only; any POSIX sh
# (dash included).
#
# usage: tools/wayland/run_popup_check.sh [popup_check.py options]
# Builds rune-intui's popup_check example first. See "Checking loops and text on a Linux host" in
# docs/POPUP_HOSTS.md.
#
# As run_touch_check.sh, each run works in a directory of its own, under $POPUP_CHECK_LOGS (default
# $TMPDIR, else /tmp). The script prints the directory. It removes it after a run that passes, and
# keeps the logs and the screenshots of a run that fails.
set -eu
H=$(cd "$(dirname "$0")/../.." && pwd)
BASE=${POPUP_CHECK_LOGS:-${TMPDIR:-/tmp}}
TARGET=${CARGO_TARGET_DIR:-$H/rune-intui/target}
(cd "$H/rune-intui" && cargo build --example popup_check)
mkdir -p "$BASE"
RUN=$(mktemp -d "$BASE/ruwel-popup-check.XXXXXX")
echo "popup check: working in $RUN"
group=
status=1
# Stops this run's own process group, and nothing else, on every way out (see run_touch_check.sh
# about `kill -SIG -PGID` and the document portal's mount).
cleanup() {
  if [ -n "$group" ] && kill -0 -"$group" 2>/dev/null; then
    kill -TERM -"$group" 2>/dev/null || true
    sleep 1
    kill -KILL -"$group" 2>/dev/null || true
  fi
  fusermount3 -uz "$RUN/runtime/doc" 2>/dev/null || true
  rm -rf "$RUN/runtime"
  if [ "$status" -eq 0 ]; then
    rm -rf "$RUN"
  else
    echo "popup check: failed (status $status); logs in $RUN"
  fi
}
trap cleanup EXIT
trap 'status=130; exit 130' INT
trap 'status=143; exit 143' TERM

# A copy of the app, so a build for another run cannot replace the binary this run executes.
cp "$TARGET/debug/examples/popup_check" "$RUN/popup_check"
mkdir -m 700 "$RUN/runtime"
export XDG_RUNTIME_DIR="$RUN/runtime"
unset DISPLAY WAYLAND_DISPLAY SWAYSOCK DBUS_SESSION_BUS_ADDRESS PIPEWIRE_REMOTE
# GNOME Shell's settings in memory: a run neither reads nor writes the user's dconf database.
export GSETTINGS_BACKEND=memory

# The run goes in a session and process group of its own, whose id is its leader's pid.
setsid timeout 240 dbus-run-session -- python3 "$H/tools/wayland/popup_check.py" \
  --app "$RUN/popup_check" --logs "$RUN" "$@" &
group=$!
status=0
wait "$group" || status=$?
exit "$status"

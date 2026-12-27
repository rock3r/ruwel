#!/bin/sh
# Runs touch_check.py on a private headless GNOME Shell: its own session bus, XDG_RUNTIME_DIR and
# PipeWire, so nothing reaches a desktop session on the same machine. Linux only; any POSIX sh
# (dash included).
#
# usage: tools/wayland/run_touch_check.sh [touch_check.py options]
# Builds rune-intui's popup_touch_probe first. See "Checking touch on a Linux host" in
# docs/POPUP_HOSTS.md.
#
# Each run works in a directory of its own, made by mktemp -d under $TOUCH_CHECK_LOGS (default
# $TMPDIR, else /tmp): the runtime directory with the compositor's sockets, the logs and a copy of
# the probe. So runs at the same time share nothing. The script prints the directory. It removes the
# whole directory after a run that passes, and keeps the logs of a run that fails.
set -eu
H=$(cd "$(dirname "$0")/../.." && pwd)
BASE=${TOUCH_CHECK_LOGS:-${TMPDIR:-/tmp}}
TARGET=${CARGO_TARGET_DIR:-$H/rune-intui/target}
(cd "$H/rune-intui" && cargo build --bin popup_touch_probe)
mkdir -p "$BASE"
RUN=$(mktemp -d "$BASE/ruwel-touch-check.XXXXXX")
echo "touch check: working in $RUN"
group=
status=1
# Stops what this run started, on every way out: the run's own process group only (setsid below),
# never another run's compositor or a probe someone started by hand. Then removes the sockets, and
# the logs too when the run passed. `kill -SIG -PGID`, with no `--`: dash reads `-- -PGID` as a
# bad number and `kill -s SIG -PGID` as a bad option.
cleanup() {
  if [ -n "$group" ] && kill -0 -"$group" 2>/dev/null; then
    kill -TERM -"$group" 2>/dev/null || true
    sleep 1
    kill -KILL -"$group" 2>/dev/null || true
  fi
  # The document portal mounts a FUSE file system here, which rm cannot remove. Unmounted without
  # looking first: once the portal is dead, `[ -e ]` fails on the mount too.
  fusermount3 -uz "$RUN/runtime/doc" 2>/dev/null || true
  rm -rf "$RUN/runtime"
  if [ "$status" -eq 0 ]; then
    rm -rf "$RUN"
  else
    echo "touch check: failed (status $status); logs in $RUN"
  fi
}
trap cleanup EXIT
trap 'status=130; exit 130' INT
trap 'status=143; exit 143' TERM

# A copy of the probe, so a build for another run cannot replace the binary this run executes.
cp "$TARGET/debug/popup_touch_probe" "$RUN/popup_touch_probe"
mkdir -m 700 "$RUN/runtime"
export XDG_RUNTIME_DIR="$RUN/runtime"
unset DISPLAY WAYLAND_DISPLAY SWAYSOCK DBUS_SESSION_BUS_ADDRESS PIPEWIRE_REMOTE
# GNOME Shell's settings in memory: a run neither reads nor writes the user's dconf database.
export GSETTINGS_BACKEND=memory

# The run goes in a session and process group of its own, whose id is its leader's pid.
setsid timeout 180 dbus-run-session -- python3 "$H/tools/wayland/touch_check.py" \
  --probe "$RUN/popup_touch_probe" --logs "$RUN" "$@" &
group=$!
status=0
wait "$group" || status=$?
exit "$status"

#!/usr/bin/env python3
"""Runs Rune's rune-dev for hot.sh, and restarts it after an edit that cannot patch in place.

rune-dev checks each saved file with rune-dev-guard before it patches. For a file outside --patch
it rebuilds and relaunches the app itself. For a file inside --patch that the guard rejects (a
signature, a struct, an impl method body), rune-dev at the pinned revision only prints the guard's
"restart needed: ..." line and keeps the old code running. This wrapper watches for that line,
stops rune-dev (which stops dx and the app), and starts it again. rune-dev then copies the current
sources and builds incrementally, so the restart takes a few seconds.

rune-dev builds a copy of rune-intui under ~/.cache/rune-dev, outside this repository. Rune no
longer vendors crates that an app must patch (no `[patch]` table, no repository `.cargo/config.toml`),
so the copy resolves the same crates as a build in the repository, and the wrapper changes no
Cargo command.

  hot_reload.py python3 vendor/rune/scripts/rune-dev --local ... [-- APP ARGS]
"""
import os
import pathlib
import signal
import subprocess
import sys

REPO = pathlib.Path(__file__).resolve().parent.parent

# rune-dev-guard prints this when an edit changes a declaration, a signature or startup code.
# rune-dev's own message for files outside --patch starts with "rune-dev: " and is not matched:
# rune-dev restarts those itself.
GUARD_RESTART = "restart needed:"


def needs_restart(line):
    """Whether a line of rune-dev's output is the guard rejecting an edit inside --patch."""
    return line.startswith(GUARD_RESTART)


def stop(process, timeout=20):
    """Stops rune-dev the way Ctrl+C does, so it stops dx and the app before it exits."""
    if process.poll() is not None:
        return
    try:
        os.killpg(process.pid, signal.SIGTERM)
        process.wait(timeout=timeout)
    except subprocess.TimeoutExpired:
        os.killpg(process.pid, signal.SIGKILL)
        process.wait()
    except ProcessLookupError:
        pass


def run(command, out=sys.stdout):
    """Runs `command` until it exits on its own; restarts it after each guard rejection."""
    process = None
    try:
        while True:
            # A session of its own, so stop() reaches rune-dev and nothing else.
            process = subprocess.Popen(command, stdout=subprocess.PIPE, stderr=subprocess.STDOUT,
                                       text=True, bufsize=1, start_new_session=True)
            restart = False
            for line in process.stdout:
                out.write(line)
                out.flush()
                if needs_restart(line):
                    restart = True
                    break
            if not restart:
                return process.wait()
            out.write("hot.sh: that edit cannot patch in place; restarting the showcase\n")
            out.flush()
            stop(process)
    finally:
        # Ctrl+C, SIGTERM or an error: never leave rune-dev, dx or the app running.
        if process is not None:
            stop(process)


def main(argv):
    def interrupted(signum, frame):
        raise KeyboardInterrupt()
    signal.signal(signal.SIGTERM, interrupted)
    signal.signal(signal.SIGHUP, interrupted)
    try:
        return run(argv)
    except KeyboardInterrupt:
        return 130


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))

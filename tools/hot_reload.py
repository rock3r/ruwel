#!/usr/bin/env python3
"""Runs Rune's rune-dev for hot.sh, and restarts it after an edit that cannot patch in place.

rune-dev checks each saved file with rune-dev-guard before it patches. For a file outside --patch
it rebuilds and relaunches the app itself. For a file inside --patch that the guard rejects (a
signature, a struct, an impl method body), rune-dev at the pinned revision only prints the guard's
"restart needed: ..." line and keeps the old code running. This wrapper watches for that line,
stops rune-dev (which stops dx and the app), and starts it again. rune-dev then copies the current
sources and builds incrementally, so the restart takes a few seconds.

rune-dev builds a copy of rune-intui under ~/.cache/rune-dev, outside this repository, so Cargo
does not read the repository's .cargo/config.toml there. That file patches in the winit that
setup.sh makes and the crates Rune vendors, and Rune does not build without them. The wrapper puts
a `cargo` first on PATH that passes that file with `--config`, so every Cargo command under
rune-dev and dx uses the same patches as a build in the repository.

  hot_reload.py python3 vendor/rune/scripts/rune-dev --local ... [-- APP ARGS]
"""
import os
import pathlib
import shlex
import shutil
import signal
import subprocess
import sys
import tempfile

REPO = pathlib.Path(__file__).resolve().parent.parent
CARGO_CONFIG = REPO / ".cargo/config.toml"

# rune-dev-guard prints this when an edit changes a declaration, a signature or startup code.
# rune-dev's own message for files outside --patch starts with "rune-dev: " and is not matched:
# rune-dev restarts those itself.
GUARD_RESTART = "restart needed:"


def needs_restart(line):
    """Whether a line of rune-dev's output is the guard rejecting an edit inside --patch."""
    return line.startswith(GUARD_RESTART)


def cargo_with_config(directory, config=CARGO_CONFIG, real=None):
    """Writes `directory/cargo`, which runs the real cargo with `--config CONFIG`. Cargo reads
    relative paths in that file against the directory that holds its .cargo, so the patches name
    the same crates from any working directory.

    The flag goes right after the subcommand. A `--config` after the subcommand replaces every
    `--config` before it, and dx passes its profile that way (`cargo rustc --config
    profile.rune-hot...`), so the flag before the subcommand would be lost. A `+toolchain`
    argument stays first. A call that starts with an option (`cargo --version`) gets the flag
    first."""
    real = real or shutil.which("cargo")
    if not real:
        raise SystemExit("hot.sh: no cargo on PATH")
    wrapper = pathlib.Path(directory) / "cargo"
    config = shlex.quote(str(config))
    wrapper.write_text(
        "#!/bin/sh\n"
        "t=\n"
        'case "${1-}" in +*) t=$1; shift ;; esac\n'
        'case "${1-}" in\n'
        f'  "" | -*) set -- --config {config} "$@" ;;\n'
        f'  *) s=$1; shift; set -- "$s" --config {config} "$@" ;;\n'
        "esac\n"
        f'exec {shlex.quote(str(real))} ${{t:+"$t"}} "$@"\n')
    wrapper.chmod(0o755)
    return wrapper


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
    with tempfile.TemporaryDirectory(prefix="ruwel-hot-cargo-") as bin_dir:
        cargo_with_config(bin_dir)
        os.environ["PATH"] = bin_dir + os.pathsep + os.environ.get("PATH", os.defpath)
        # Tools that honour $CARGO would skip the wrapper; without it they look on PATH.
        os.environ.pop("CARGO", None)
        try:
            return run(argv)
        except KeyboardInterrupt:
            return 130


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))

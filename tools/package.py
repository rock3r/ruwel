#!/usr/bin/env python3
"""Makes the showcase's packages for the system it runs on, with Rune's `rune bundle` (#413).

  python3 tools/package.py                              macOS: app and dmg. Linux: tar.gz and deb. Windows: zip and setup.exe
  python3 tools/package.py --sign-identity - ...        any option of `rune bundle` goes on to it

Run it after ./setup.sh. The packages go to rune-intui/target/bundle. The names that are the same on each
system are in rune-intui/showcase/Cargo.toml, and this file adds the ones that differ. docs/packaging.md
tells how an app does the same, how to sign, and which secrets that needs.
"""
import os
import pathlib
import subprocess
import sys

ROOT = pathlib.Path(__file__).resolve().parent.parent
SHOWCASE = ROOT / "rune-intui/showcase"
# `rune bundle` takes one icon and one category, copies the icon as it is, and each system reads other ones.
SYSTEMS = {
    "darwin": ("icons/ruwel.icns", "public.app-category.developer-tools", "app,dmg"),
    "linux": ("src/showcase/app-icons/ruwel.svg", "Development", "tar-gz,deb"),
    "win32": ("icons/ruwel.ico", None, "win-zip,win-setup"),
}


def options(system, extra):
    """The arguments after `rune bundle` on `system`. An option in `extra` wins."""
    if system not in SYSTEMS:
        raise SystemExit(f"no packages for {system}")
    icon, category, formats = SYSTEMS[system]
    args = ["--manifest-path", str(SHOWCASE / "Cargo.toml")]
    given = {e.split("=")[0] for e in extra}
    for name, value in (("--icon", str(SHOWCASE / icon)), ("--category", category), ("--format", formats)):
        if value and name not in given:
            args += [name, value]
    return args + extra


def main(extra):
    rune = ROOT / "vendor/rune"
    if not (rune / "Cargo.toml").exists():
        raise SystemExit("run ./setup.sh first")
    # A target folder of its own: vendor/rune is another workspace.
    target = ROOT / "rune-intui/target/rune-cli"
    env = {**os.environ, "CARGO_TARGET_DIR": str(target)}
    subprocess.run(["cargo", "build", "--quiet", "--release", "-p", "rune-cli"], cwd=rune, env=env, check=True)
    return subprocess.run([str(target / "release/rune"), "bundle", *options(sys.platform, extra)], cwd=ROOT).returncode


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))

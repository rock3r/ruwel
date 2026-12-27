"""The showcase still compiles for the web (wasm32-unknown-unknown) with the patched Rune.

Rune's native popup hosts and their offscreen surfaces exist only off the web. A Rune patch that
calls them from code the web build also compiles breaks ./web.sh. The nightly web build found it on
2026-11-23 to 11-25: rune-popup-headless.patch called popup_surface::render_offscreen, which is not
compiled for wasm32 (#619). This check finds such a break before a push: `cargo check` for wasm32
takes seconds once its build is warm, and a few minutes the first time.

It skips when setup.sh has not run, when the wasm32 target is not installed, or with
RUWEL_SKIP_WEB_CHECK=1 (the nightly's script tests: its web build runs in the next step).

Run: python3 -m unittest discover -s tools
"""
import os
import pathlib
import shutil
import subprocess
import unittest

REPO = pathlib.Path(__file__).resolve().parent.parent
TARGET = "wasm32-unknown-unknown"


def wasm_std_installed():
    """Whether the rustc that `cargo` runs in rune-intui has the wasm32 standard library.
    `rustup target list --installed` is not enough: on a host whose `cargo` comes from another
    install (Homebrew's, for example) it lists the target while the build fails with
    "can't find crate for `core`" (the gate on 2026-11-25, run 45631733276)."""
    rustc = subprocess.run(["cargo", "--version"], cwd=REPO / "rune-intui", capture_output=True, text=True)
    if rustc.returncode != 0:
        return False
    libdir = subprocess.run(["rustc", "--print", "target-libdir", "--target", TARGET], cwd=REPO / "rune-intui",
                            capture_output=True, text=True)
    if libdir.returncode != 0:
        return False
    d = pathlib.Path(libdir.stdout.strip())
    return d.is_dir() and any(d.glob("libcore-*.rlib"))


class WebCheck(unittest.TestCase):
    def test_the_showcase_compiles_for_the_web(self):
        if os.environ.get("RUWEL_SKIP_WEB_CHECK") == "1":
            self.skipTest("RUWEL_SKIP_WEB_CHECK=1")
        if not (REPO / "vendor/rune/crates/rune").is_dir() or not shutil.which("cargo"):
            self.skipTest("run ./setup.sh first")
        if not wasm_std_installed():
            self.skipTest(f"the {TARGET} standard library is not installed for the cargo on PATH")
        out = subprocess.run(["cargo", "check", "--quiet", "--target", TARGET, "--package", "ruwel-showcase"],
                             cwd=REPO / "rune-intui", capture_output=True, text=True)
        errors = [line for line in out.stderr.splitlines() if line.startswith("error")]
        self.assertEqual(out.returncode, 0, "\n".join(errors) or out.stderr[-2000:])


if __name__ == "__main__":
    unittest.main()

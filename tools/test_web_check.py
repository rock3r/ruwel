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


class WebCheck(unittest.TestCase):
    def test_the_showcase_compiles_for_the_web(self):
        if os.environ.get("RUWEL_SKIP_WEB_CHECK") == "1":
            self.skipTest("RUWEL_SKIP_WEB_CHECK=1")
        if not (REPO / "vendor/rune/crates/rune").is_dir() or not shutil.which("cargo"):
            self.skipTest("run ./setup.sh first")
        installed = subprocess.run(["rustup", "target", "list", "--installed"], cwd=REPO / "rune-intui",
                                   capture_output=True, text=True) if shutil.which("rustup") else None
        if installed is None or TARGET not in installed.stdout.split():
            self.skipTest(f"the {TARGET} target is not installed")
        out = subprocess.run(["cargo", "check", "--quiet", "--target", TARGET, "--bin", "showcase"],
                             cwd=REPO / "rune-intui", capture_output=True, text=True)
        errors = [line for line in out.stderr.splitlines() if line.startswith("error")]
        self.assertEqual(out.returncode, 0, "\n".join(errors) or out.stderr[-2000:])


if __name__ == "__main__":
    unittest.main()

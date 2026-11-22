"""Test that run_parity.sh finds the Rune binary in CARGO_TARGET_DIR (PR #535).

With a shared target directory, Cargo puts the binary in $CARGO_TARGET_DIR/debug, not in
rune-intui/target. The test runs the real script with a Cargo stand-in that succeeds, and an
external target directory that holds a stand-in binary. The stand-in writes a marker file when it
runs. With the old path (rune-intui/target/debug) the script cannot find it, and no marker appears.
No real Cargo, no network and no window.
"""

import pathlib
import shutil
import tempfile
import unittest

from test_focus_modes import Repo, executable

CARGO_OK = "#!/bin/sh\nexit 0\n"
# Records that the binary ran, then fails, so the script stops right after its first call.
BINARY = '#!/bin/sh\necho "$*" >> "$(dirname "$0")/ran.marker"\nexit 1\n'


class TargetDirTest(unittest.TestCase):
    def setUp(self):
        self.repo = Repo()
        executable(self.repo.root / "bin/cargo", CARGO_OK)
        self.target = pathlib.Path(tempfile.mkdtemp())
        self.spaced = pathlib.Path(tempfile.mkdtemp()) / "target dir with spaces"

    def tearDown(self):
        self.repo.close()
        shutil.rmtree(self.target, ignore_errors=True)
        shutil.rmtree(self.spaced.parent, ignore_errors=True)

    def test_the_binary_is_taken_from_cargo_target_dir(self):
        self.check(self.target)

    def test_a_target_dir_with_spaces_works(self):
        # An unquoted "$B" would split the path at the spaces.
        self.check(self.spaced)

    def check(self, target):
        executable(target / "debug/rune-intui", BINARY)
        # Nothing at rune-intui/target: only the external directory holds a binary.
        self.assertFalse((self.repo.root / "rune-intui/target").exists())
        self.repo.run("--headless", env={"CARGO_TARGET_DIR": str(target)})
        marker = target / "debug/ran.marker"
        self.assertTrue(marker.exists(), "run_parity.sh did not run the binary in CARGO_TARGET_DIR")
        self.assertIn("--perf-warn-canary", marker.read_text())


if __name__ == "__main__":
    unittest.main()

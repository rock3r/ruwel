"""Tests for mac_changes.py. Run: python3 -m unittest discover -s ci"""
import pathlib
import subprocess
import sys
import tempfile
import unittest

SCRIPT = pathlib.Path(__file__).with_name("mac_changes.py")


class MacChangesTest(unittest.TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.dir = pathlib.Path(folder.name)
        self.git("init", "-q")
        self.start = self.commit("README.md", "rune-intui/src/lib.rs")

    def git(self, *args):
        config = ["-c", "user.name=test", "-c", "user.email=test@localhost", "-c", "commit.gpgsign=false"]
        return subprocess.run(["git", *config, *args], cwd=self.dir, capture_output=True, text=True, check=True).stdout.strip()

    def commit(self, *files):
        for file in files:
            path = self.dir / file
            path.parent.mkdir(parents=True, exist_ok=True)
            with path.open("a") as f:
                f.write("x")
        self.git("add", "-A")
        self.git("commit", "-q", "-m", "change")
        return self.git("rev-parse", "HEAD")

    def runs(self, *last):
        done = subprocess.run([sys.executable, str(SCRIPT), *last], cwd=self.dir, capture_output=True, text=True, check=True)
        return done.stdout

    def test_nothing_new(self):
        self.assertEqual(self.runs(self.start), "false\n")

    def test_documents_and_other_systems_do_not_need_a_mac(self):
        self.commit("README.md", "docs/img/a.png", "plugins/ruwel/skills/ruwel/SKILL.md", "rune-popup-x11.patch")
        self.assertEqual(self.runs(self.start), "false\n")

    def test_code_and_unknown_files_do(self):
        for file in ["rune-intui/src/lib.rs", "rune-popup-macos.patch", "jewel-oracle/build.gradle.kts", ".github/workflows/nightly.yml", "new-folder/file"]:
            with self.subTest(file):
                last = self.git("rev-parse", "HEAD")
                self.commit(file, "README.md")
                self.assertEqual(self.runs(last), "true\n")

    def test_a_change_counts_until_a_mac_job_passes(self):
        self.commit("rune-intui/src/lib.rs")
        self.commit("README.md")
        self.assertEqual(self.runs(self.start), "true\n")

    def test_a_file_that_moves_to_the_documents_counts(self):
        self.git("mv", "rune-intui/src/lib.rs", "moved.md")
        self.git("commit", "-q", "-m", "move")
        self.assertEqual(self.runs(self.start), "true\n")

    def test_no_earlier_run(self):
        self.assertEqual(self.runs(), "true\n")
        self.assertEqual(self.runs(""), "true\n")
        self.assertEqual(self.runs("0" * 40), "true\n")


if __name__ == "__main__":
    unittest.main()

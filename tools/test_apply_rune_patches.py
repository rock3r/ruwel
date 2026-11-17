"""Tests for tools/apply_rune_patches.sh, the step of setup.sh that puts Ruwel's patches on Rune.

Each test builds a small Git repository that stands for Rune, and patches for it, in a temporary
directory. Run with: python3 -m unittest tools/test_apply_rune_patches.py
"""
import os
import subprocess
import tempfile
import unittest

SCRIPT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "apply_rune_patches.sh")


def git(cwd, *args):
    return subprocess.run(["git", *args], cwd=cwd, check=True, capture_output=True, text=True).stdout


class ApplyRunePatches(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.root = self.tmp.name
        self.rune = os.path.join(self.root, "vendor", "rune")
        os.makedirs(self.rune)
        git(self.rune, "init", "-q")
        git(self.rune, "config", "user.email", "test@example.com")
        git(self.rune, "config", "user.name", "Test")
        self.write("a.txt", "one\n")
        self.write("b.txt", "two\n")
        git(self.rune, "add", ".")
        git(self.rune, "commit", "-q", "-m", "base")
        self.rev = git(self.rune, "rev-parse", "HEAD").strip()
        # Patches are made in a clone at the base, never in the checkout the script patches.
        self.maker = os.path.join(self.root, "maker")
        git(self.root, "clone", "-q", self.rune, self.maker)

    def tearDown(self):
        self.tmp.cleanup()

    def write(self, name, text):
        with open(os.path.join(self.rune, name), "w") as f:
            f.write(text)

    def read(self, name):
        with open(os.path.join(self.rune, name)) as f:
            return f.read()

    def patch(self, name, file, text):
        """Writes <name>.patch in the repository root: `file` changed to `text` from the base."""
        with open(os.path.join(self.maker, file), "w") as f:
            f.write(text)
        diff = git(self.maker, "diff", "--", file)
        git(self.maker, "checkout", "-q", "--", file)
        with open(os.path.join(self.root, name + ".patch"), "w") as f:
            f.write(diff)

    def run_script(self, patches):
        env = dict(os.environ, REV=self.rev, PATCHES=" ".join(patches))
        return subprocess.run(["sh", SCRIPT, self.root], env=env, capture_output=True, text=True)

    def test_applies_each_patch_once(self):
        self.patch("rune-a", "a.txt", "one, patched\n")
        self.patch("rune-b", "b.txt", "two, patched\n")
        first = self.run_script(["rune-a", "rune-b"])
        self.assertEqual(first.returncode, 0, first.stderr)
        self.assertIn("applied rune-a.patch", first.stdout)
        again = self.run_script(["rune-a", "rune-b"])
        self.assertEqual(again.returncode, 0, again.stderr)
        self.assertIn("rune-b.patch is already applied", again.stdout)
        self.assertEqual((self.read("a.txt"), self.read("b.txt")), ("one, patched\n", "two, patched\n"))

    def test_a_patch_that_changed_takes_all_patches_off_and_on_again(self):
        self.patch("rune-a", "a.txt", "one, patched\n")
        self.patch("rune-b", "b.txt", "two, patched\n")
        self.assertEqual(self.run_script(["rune-a", "rune-b"]).returncode, 0)
        # rune-b grows, as a patch does when a request joins it: the old one is applied, the new one
        # neither applies nor comes off.
        self.patch("rune-b", "b.txt", "two, patched more\n")
        r = self.run_script(["rune-a", "rune-b"])
        self.assertEqual(r.returncode, 0, r.stderr)
        self.assertEqual((self.read("a.txt"), self.read("b.txt")), ("one, patched\n", "two, patched more\n"))

    def test_a_renamed_patch_takes_all_patches_off_and_on_again(self):
        self.patch("rune-a", "a.txt", "one, patched\n")
        self.patch("rune-b", "b.txt", "two, patched\n")
        self.assertEqual(self.run_script(["rune-a", "rune-b"]).returncode, 0)
        self.patch("rune-c", "b.txt", "two, patched as c\n")
        r = self.run_script(["rune-a", "rune-c"])
        self.assertEqual(r.returncode, 0, r.stderr)
        self.assertEqual(self.read("b.txt"), "two, patched as c\n")
        applied = sorted(os.listdir(os.path.join(self.rune, ".git", "ruwel-patches")))
        self.assertEqual(applied, ["1-rune-a.patch", "2-rune-c.patch"])

    def test_a_dropped_patch_comes_off(self):
        self.patch("rune-a", "a.txt", "one, patched\n")
        self.patch("rune-b", "b.txt", "two, patched\n")
        self.assertEqual(self.run_script(["rune-a", "rune-b"]).returncode, 0)
        r = self.run_script(["rune-a"])
        self.assertEqual(r.returncode, 0, r.stderr)
        self.assertEqual((self.read("a.txt"), self.read("b.txt")), ("one, patched\n", "two\n"))


    def test_a_checkout_that_is_a_git_worktree_works(self):
        # vendor/rune as a worktree of another clone: its .git is a file, not a directory.
        self.patch("rune-a", "a.txt", "one, patched\n")
        other = os.path.join(self.root, "other")
        git(self.root, "clone", "-q", self.rune, other)
        os.rename(self.rune, os.path.join(self.root, "old-rune"))
        git(other, "worktree", "add", "-q", "--detach", self.rune, self.rev)
        self.assertTrue(os.path.isfile(os.path.join(self.rune, ".git")))
        r = self.run_script(["rune-a"])
        self.assertEqual(r.returncode, 0, r.stderr)
        self.assertEqual(self.read("a.txt"), "one, patched\n")
        self.patch("rune-a", "a.txt", "one, patched again\n")
        r = self.run_script(["rune-a"])
        self.assertEqual(r.returncode, 0, r.stderr)
        self.assertEqual(self.read("a.txt"), "one, patched again\n")


    def test_copies_of_patches_that_a_reset_took_off_are_skipped(self):
        # The checkout is reset by hand after a run, while the copies of the applied patches stay.
        self.patch("rune-a", "a.txt", "one, patched\n")
        self.patch("rune-b", "b.txt", "two, patched\n")
        self.assertEqual(self.run_script(["rune-a", "rune-b"]).returncode, 0)
        git(self.rune, "checkout", "-q", "--", ".")
        self.patch("rune-b", "b.txt", "two, patched more\n")
        r = self.run_script(["rune-a", "rune-b"])
        self.assertEqual(r.returncode, 0, r.stderr)
        self.assertEqual((self.read("a.txt"), self.read("b.txt")), ("one, patched\n", "two, patched more\n"))


if __name__ == "__main__":
    unittest.main()

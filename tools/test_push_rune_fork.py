"""Tests for push_rune_fork.py, on a small repository in place of Rune.

Run with: python3 -m unittest discover -s tools
"""
import contextlib
import io
import pathlib
import sys
import tempfile
import unittest

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import push_rune_fork as fork  # noqa: E402

PATCH = "diff --git a/f b/f\n--- a/f\n+++ b/f\n@@ -1 +1 @@\n-{}\n+{}\n"


class Fork(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = pathlib.Path(tmp.name)
        self.vendor = self.root / "rune"
        self.vendor.mkdir()
        (self.vendor / "f").write_text("one\n")
        fork.git(self.vendor, "init", "-q")
        fork.git(self.vendor, "add", "f")
        fork.git(self.vendor, "-c", "user.name=a", "-c", "user.email=a@b", "-c", "commit.gpgsign=false", "commit", "-q", "-m", "base")
        (self.root / "rune-first-thing.patch").write_text(PATCH.format("one", "two"))
        (self.root / "rune-second.patch").write_text(PATCH.format("two", "three"))

    def build(self, *patches):
        return fork.build(self.root, self.vendor, self.root / "out/work", "HEAD", patches)

    def test_each_patch_is_a_commit_and_the_worktree_goes_away(self):
        commit = self.build("rune-first-thing", "rune-second")
        self.assertEqual(fork.git(self.vendor, "log", "--format=%s", commit).splitlines(), ["second", "first thing", "base"])
        self.assertEqual(fork.git(self.vendor, "show", f"{commit}:f"), "three")
        self.assertFalse((self.root / "out/work").exists())

    def test_the_same_patches_make_the_same_commit(self):
        first = self.build("rune-first-thing")
        self.assertEqual(first, self.build("rune-first-thing"))
        self.assertNotEqual(first, self.build("rune-first-thing", "rune-second"))

    def test_a_patch_that_names_the_repository_stops_it(self):
        (self.root / "rune-bad.patch").write_text(PATCH.format("one", "// for Ruwel"))
        for name in ("rune-bad", "rune-ruwel-x"):
            (self.root / "rune-ruwel-x.patch").write_text(PATCH.format("one", "two"))
            with self.assertRaisesRegex(fork.Stop, "the fork is public"):
                self.build(name)

    def test_a_patch_that_does_not_apply_stops_it(self):
        with self.assertRaisesRegex(fork.Stop, "rune-second.patch does not apply"):
            self.build("rune-second")
        self.assertFalse((self.root / "out/work").exists())

    def test_the_manifest_names_one_commit_of_the_fork(self):
        old, new = "a" * 40, "b" * 40
        text = f'x = 1\nrune = {{ git = "{fork.FORK}", rev = "{old}" }}\n'
        self.assertEqual(fork.pin(text), old)
        self.assertEqual(fork.pin(text, new), text.replace(old, new))
        with self.assertRaises(fork.Stop):
            fork.pin("x = 1\n")

    def test_all_packages_of_rune_name_the_same_commit(self):
        old, new = "a" * 40, "b" * 40
        text = f'rune = {{ git = "{fork.FORK}", rev = "{old}" }}\nrune-update = {{ git = "{fork.FORK}", rev = "{old}", default-features = false }}\n'
        self.assertEqual(fork.pin(text), old)
        self.assertEqual(fork.pin(text, new), text.replace(old, new))
        mixed = text.replace(old, new, 1)
        with self.assertRaisesRegex(fork.Stop, "different commits"):
            fork.pin(mixed)
        self.assertEqual(fork.pin(mixed, new), text.replace(old, new))


class Pinned(unittest.TestCase):
    def test_the_manifest_names_the_commit_that_the_patches_make(self):
        vendor = fork.ROOT / "vendor/rune"
        rev, _ = fork.read_setup((fork.ROOT / "setup.sh").read_text(encoding="utf-8"))
        if not vendor.exists() or fork.run(["git", "cat-file", "-e", f"{rev}^{{commit}}"], vendor, check=False).returncode:
            self.skipTest("run ./setup.sh first")
        out = io.StringIO()
        with contextlib.redirect_stdout(out):
            status = fork.main([])
        self.assertEqual(status, 0, out.getvalue())


if __name__ == "__main__":
    unittest.main()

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
        # Signing can wait for a person to approve it.
        git(self.rune, "config", "commit.gpgsign", "false")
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

    def patch_new(self, name, file, text):
        """Writes <name>.patch: `file`, not in the base, created with `text`."""
        path = os.path.join(self.maker, file)
        with open(path, "w") as f:
            f.write(text)
        git(self.maker, "add", "-N", "--", file)
        diff = git(self.maker, "diff", "--", file)
        git(self.maker, "rm", "-q", "--cached", "--", file)
        os.remove(path)
        with open(os.path.join(self.root, name + ".patch"), "w") as f:
            f.write(diff)

    def patch_on(self, name, file, before, text):
        """Writes <name>.patch: `file` changed from `before`, as an earlier patch leaves it, to `text`."""
        path = os.path.join(self.maker, file)
        with open(path, "w") as f:
            f.write(before)
        git(self.maker, "add", "--", file)
        with open(path, "w") as f:
            f.write(text)
        diff = git(self.maker, "diff", "--", file)
        git(self.maker, "reset", "-q", "--", file)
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
        self.assertIn("all patches are already applied", again.stdout)
        self.assertEqual((self.read("a.txt"), self.read("b.txt")), ("one, patched\n", "two, patched\n"))

    def test_the_checkout_keeps_crlf_whatever_the_persons_autocrlf(self):
        # A patch made under core.autocrlf=input would rewrite a CRLF file as LF, so the checkout
        # turns it off for itself, and a patch to a CRLF file keeps its CRs.
        glob = os.path.join(self.root, "gitconfig")
        with open(glob, "w") as f:
            f.write("[core]\n\tautocrlf = input\n")
        os.environ["GIT_CONFIG_GLOBAL"] = glob
        self.addCleanup(os.environ.pop, "GIT_CONFIG_GLOBAL", None)
        with open(os.path.join(self.root, "rune-a.patch"), "wb") as f:
            f.write(b"diff --git a/c.txt b/c.txt\nnew file mode 100644\n--- /dev/null\n+++ b/c.txt\n"
                    b"@@ -0,0 +1,2 @@\n+one\r\n+two\r\n")
        result = self.run_script(["rune-a"])
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(git(self.rune, "config", "core.autocrlf").strip(), "false")
        with open(os.path.join(self.rune, "c.txt"), "rb") as f:
            self.assertEqual(f.read(), b"one\r\ntwo\r\n")

    def test_patches_that_change_the_same_lines_apply_once(self):
        # rune-b changes the line rune-a changed, so rune-a can neither go on nor come off by itself
        # while rune-b is on: only the copies of the applied patches can tell it is on.
        self.patch("rune-a", "a.txt", "one, patched\n")
        self.patch_on("rune-b", "a.txt", "one, patched\n", "one, patched twice\n")
        first = self.run_script(["rune-a", "rune-b"])
        self.assertEqual(first.returncode, 0, first.stderr)
        again = self.run_script(["rune-a", "rune-b"])
        self.assertEqual(again.returncode, 0, again.stderr)
        self.assertEqual(self.read("a.txt"), "one, patched twice\n")
        # And they come off in reverse order when one of them changes.
        self.patch_on("rune-b", "a.txt", "one, patched\n", "one, patched thrice\n")
        changed = self.run_script(["rune-a", "rune-b"])
        self.assertEqual(changed.returncode, 0, changed.stderr)
        self.assertEqual(self.read("a.txt"), "one, patched thrice\n")

    def test_a_reset_by_hand_with_the_same_list_applies_the_patches_again(self):
        self.patch("rune-a", "a.txt", "one, patched\n")
        self.patch_on("rune-b", "a.txt", "one, patched\n", "one, patched twice\n")
        self.patch_new("rune-c", "c.txt", "new\n")  # a file the patch creates, untracked after a reset
        self.write("mine.txt", "not from a patch\n")
        self.assertEqual(self.run_script(["rune-a", "rune-b", "rune-c"]).returncode, 0)
        git(self.rune, "checkout", "-q", "--", ".")
        r = self.run_script(["rune-a", "rune-b", "rune-c"])
        self.assertEqual(r.returncode, 0, r.stderr)
        self.assertEqual((self.read("a.txt"), self.read("c.txt")), ("one, patched twice\n", "new\n"))
        self.assertEqual(self.read("mine.txt"), "not from a patch\n")

    def test_a_deleted_file_that_a_patch_created_comes_back(self):
        self.patch("rune-a", "a.txt", "one, patched\n")
        self.patch_new("rune-c", "c.txt", "new\n")
        self.assertEqual(self.run_script(["rune-a", "rune-c"]).returncode, 0)
        os.remove(os.path.join(self.rune, "c.txt"))
        r = self.run_script(["rune-a", "rune-c"])
        self.assertEqual(r.returncode, 0, r.stderr)
        self.assertEqual((self.read("a.txt"), self.read("c.txt")), ("one, patched\n", "new\n"))

    def test_cargo_taking_lines_out_of_cargo_lock_keeps_the_patches_on(self):
        # A build in the checkout removes the source and checksum lines of a crate that
        # .cargo/config.toml replaces. That is not a change to the patches.
        self.write("Cargo.lock", "[[package]]\nname = \"a\"\n\n[[package]]\nname = \"winit\"\nsource = \"registry\"\nchecksum = \"x\"\n")
        git(self.rune, "add", "Cargo.lock")
        git(self.rune, "commit", "-q", "-m", "lock")
        self.rev = git(self.rune, "rev-parse", "HEAD").strip()
        git(self.maker, "pull", "-q")
        self.patch("rune-a", "Cargo.lock", "[[package]]\nname = \"a\"\ndependencies = [\"b\"]\n\n[[package]]\nname = \"winit\"\nsource = \"registry\"\nchecksum = \"x\"\n")
        self.assertEqual(self.run_script(["rune-a"]).returncode, 0)
        built = "[[package]]\nname = \"a\"\ndependencies = [\"b\"]\n\n[[package]]\nname = \"winit\"\n"
        self.write("Cargo.lock", built)
        again = self.run_script(["rune-a"])
        self.assertEqual(again.returncode, 0, again.stderr)
        self.assertIn("all patches are already applied", again.stdout)
        self.assertEqual(self.read("Cargo.lock"), built)
        # A reset of the patch's own line still shows.
        self.write("Cargo.lock", "[[package]]\nname = \"a\"\n\n[[package]]\nname = \"winit\"\n")
        r = self.run_script(["rune-a"])
        self.assertEqual(r.returncode, 0, r.stderr)
        self.assertIn("applied rune-a.patch", r.stdout)
        self.assertIn("dependencies", self.read("Cargo.lock"))

    def test_ten_patches_or_more_come_off_in_reverse_order_of_their_numbers(self):
        # Ten patches, each on the line the one before it changed, so they come off only from the
        # last. The copies are numbered 1 to 10: in the names' text order, 10 sorts between 1 and 2,
        # so taking them off in that reverse order would start with 9 while 10 is still on.
        names = [f"rune-{n:02}" for n in range(1, 11)]
        texts = [f"one, patched {n}\n" for n in range(1, 11)]
        self.patch(names[0], "a.txt", texts[0])
        for n in range(1, 10):
            self.patch_on(names[n], "a.txt", texts[n - 1], texts[n])
        first = self.run_script(names)
        self.assertEqual(first.returncode, 0, first.stderr)
        self.assertEqual(self.read("a.txt"), texts[9])
        # The last one changes, so all of them come off and go on again.
        self.patch_on(names[9], "a.txt", texts[8], "one, patched 10 again\n")
        r = self.run_script(names)
        self.assertEqual(r.returncode, 0, r.stderr)
        self.assertEqual(self.read("a.txt"), "one, patched 10 again\n")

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

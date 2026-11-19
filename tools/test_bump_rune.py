"""Tests for tools/bump_rune.py: setup.sh editing, the failed-check list, and patch application
against a scratch git repository standing in for vendor/rune."""
import pathlib
import subprocess
import sys
import tempfile
import unittest

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import bump_rune  # noqa: E402

SETUP = 'set -eu\nREV=781e2b6\n# patches\nPATCHES="rune-a rune-b"\ncd vendor\n'


def git(cwd, *args):
    return subprocess.run(["git", *args], cwd=cwd, check=True, text=True, capture_output=True).stdout


class SetupTest(unittest.TestCase):
    def test_reads_and_moves_rev_and_patches(self):
        self.assertEqual(bump_rune.read_setup(SETUP), ("781e2b6", ["rune-a", "rune-b"]))
        moved = bump_rune.write_setup(SETUP, "ba5e7c80", ["rune-b"])
        self.assertEqual(bump_rune.read_setup(moved), ("ba5e7c80", ["rune-b"]))
        self.assertIn("cd vendor", moved)

    def test_patches_must_own_their_files(self):
        a = "--- a/x.rs\n+++ b/x.rs\n"
        b = "--- a/y.rs\n+++ b/y.rs\n--- a/x.rs\n+++ b/x.rs\n"
        self.assertEqual(bump_rune.patch_files(b), ["x.rs", "y.rs"])
        bump_rune.check_disjoint([("a", a), ("c", "--- a/z.rs\n+++ b/z.rs\n")])
        with self.assertRaises(bump_rune.Stop):
            bump_rune.check_disjoint([("a", a), ("b", b)])


class FailuresTest(unittest.TestCase):
    def test_names_each_failed_check_with_its_context(self):
        report = {
            "visual": [{"fixture": "links", "scene": "normal", "controls": [{"key": "lnk", "ok": False}, {"key": "xl", "ok": True}]}],
            "behaviour": [{"fixture": "sliders", "scenario": "pointer", "step": 3, "ok": False}],
            "lint": [{"fixture": "banners", "scene": "normal", "rule": "clip", "key": "body", "path": "root/body", "ok": False}],
            "allowed_differences": [{"id": "x", "ok": True}],
            "allowed_lint": [{"id": "stale-lint", "rule": "clip", "ok": False}],
        }
        self.assertEqual(bump_rune.failures(report), {
            "visual fixture=links scene=normal key=lnk",
            "behaviour fixture=sliders scenario=pointer step=3",
            "lint fixture=banners scene=normal rule=clip key=body path=root/body",
            "allowed_lint rule=clip id=stale-lint",
        })


class ApplyTest(unittest.TestCase):
    """Rune at an old commit with three patches, then upstream moves on."""

    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        base = pathlib.Path(self.tmp.name)
        self.root, self.vendor = base / "repo", base / "repo/vendor/rune"
        self.vendor.mkdir(parents=True)
        git(self.vendor, "init", "-q")
        git(self.vendor, "config", "user.email", "t@example.com")
        git(self.vendor, "config", "user.name", "t")
        # A global commit.gpgsign (for example SSH signing through an agent) must not reach the
        # scratch repository: a CI runner cannot sign.
        git(self.vendor, "config", "commit.gpgsign", "false")
        git(self.vendor, "config", "tag.gpgsign", "false")
        for name in ("a.rs", "b.rs", "c.rs"):
            (self.vendor / name).write_text("".join(f"line {i}\n" for i in range(20)))
        git(self.vendor, "add", ".")
        git(self.vendor, "commit", "-q", "-m", "old")
        # Three patches made at the old commit, each on its own file.
        for name, f, line in (("rune-moves", "a.rs", 5), ("rune-upstreamed", "b.rs", 5), ("rune-clashes", "c.rs", 5)):
            text = (self.vendor / f).read_text().replace(f"line {line}\n", f"line {line} patched\n")
            (self.vendor / f).write_text(text)
            (self.root / f"{name}.patch").write_text(git(self.vendor, "diff", "--full-index"))
            git(self.vendor, "checkout", "--", f)
        # Upstream: an unrelated change above the first patch, the second patch's change itself, and
        # a change to the very line the third patch changes.
        a = (self.vendor / "a.rs").read_text().replace("line 1\n", "line 1 upstream\n")
        (self.vendor / "a.rs").write_text(a)
        (self.vendor / "b.rs").write_text((self.vendor / "b.rs").read_text().replace("line 5\n", "line 5 patched\n"))
        (self.vendor / "c.rs").write_text((self.vendor / "c.rs").read_text().replace("line 5\n", "line 5 upstream\n"))
        git(self.vendor, "commit", "-qam", "new")

    def tearDown(self):
        self.tmp.cleanup()

    def test_take_off_leaves_out_cargos_change_to_cargo_lock(self):
        # A build in vendor/rune removes winit's source and checksum lines from Cargo.lock, for the
        # winit that .cargo/config.toml replaces. Taking the patches off must not stop on it.
        (self.vendor / "Cargo.lock").write_text('name = "winit"\nsource = "registry"\n')
        git(self.vendor, "add", "Cargo.lock")
        git(self.vendor, "commit", "-qm", "lock")
        (self.vendor / "a.rs").write_text((self.vendor / "a.rs").read_text().replace("line 9\n", "line 9 patched\n"))
        applied = self.vendor / ".git/ruwel-patches"
        applied.mkdir()
        (applied / "1-rune-a.patch").write_text(git(self.vendor, "diff", "--full-index", "--", "a.rs"))
        (self.vendor / "Cargo.lock").write_text('name = "winit"\n')
        bump_rune.take_off(self.vendor)
        self.assertEqual(git(self.vendor, "status", "--porcelain", "--untracked-files=no"), "")

    def test_applies_drops_the_upstreamed_patch_and_stops_on_a_clash(self):
        done, redundant = [], []
        with self.assertRaises(bump_rune.Stop) as stop:
            bump_rune.apply_patches(self.root, self.vendor, ["rune-moves", "rune-upstreamed", "rune-clashes"], done, redundant)
        self.assertIn("rune-clashes.patch does not apply", str(stop.exception))
        self.assertEqual(done, ["rune-moves", "rune-upstreamed"])
        # The upstreamed patch is known as such although the run stopped, so --continue skips it.
        self.assertEqual(redundant, ["rune-upstreamed"])
        a = (self.vendor / "a.rs").read_text()
        self.assertIn("line 1 upstream\n", a)
        self.assertIn("line 5 patched\n", a)
        # The clashing patch's file is left as upstream has it, for the person porting it.
        self.assertIn("line 5 upstream\n", (self.vendor / "c.rs").read_text())
        # The applied patch was written back against the new commit: it applies there again.
        git(self.vendor, "checkout", "--", "a.rs")
        git(self.vendor, "apply", "--check", str(self.root / "rune-moves.patch"))

    def test_a_patch_upstream_took_with_changes_around_it_is_removed_not_emptied(self):
        # Upstream has rune-moves' change, and changed a line of its context, so the patch no longer
        # reverses cleanly; the three-way merge then changes nothing.
        a = (self.vendor / "a.rs").read_text().replace("line 5\n", "line 5 patched\n").replace("line 8\n", "line 8 upstream\n")
        (self.vendor / "a.rs").write_text(a)
        git(self.vendor, "commit", "-qam", "upstream takes it")
        done, redundant = [], []
        bump_rune.apply_patches(self.root, self.vendor, ["rune-moves"], done, redundant)
        self.assertEqual((done, redundant), (["rune-moves"], ["rune-moves"]))
        self.assertNotEqual((self.root / "rune-moves.patch").read_text(), "")

    def test_continue_takes_the_ported_patch_from_the_working_tree(self):
        (self.vendor / "c.rs").write_text((self.vendor / "c.rs").read_text().replace("line 5 upstream\n", "line 5 upstream, ported\n"))
        ported = bump_rune.diff_of(self.vendor, ["c.rs"])
        self.assertIn("+line 5 upstream, ported", ported)
        self.assertNotIn("a.rs", ported)


class NoteTest(unittest.TestCase):
    def test_a_removed_patch_is_listed_under_removed_patches(self):
        with tempfile.TemporaryDirectory() as d:
            root = pathlib.Path(d)
            (root / "docs").mkdir()
            (root / "docs/RUNE_PATCHES.md").write_text("# Rune patches\n\n## Removed patches\n\nNone yet.\n")
            bump_rune.note_removed(root, ["rune-a"], "ba5e7c80")
            text = (root / "docs/RUNE_PATCHES.md").read_text()
            self.assertNotIn("None yet.", text)
            self.assertIn("- `rune-a.patch`: removed on ", text)
            self.assertIn("because Rune ba5e7c80 already has it.", text)


class HeadlessTest(unittest.TestCase):
    def test_a_run_that_stops_before_the_comparison_is_not_read_from_an_old_report(self):
        with tempfile.TemporaryDirectory() as d:
            root = pathlib.Path(d)
            (root / "out").mkdir()
            (root / "out/report.json").write_text('{"visual": []}')
            (root / "run_parity.sh").write_text("echo oracle failed >&2; exit 3\n")
            with self.assertRaises(bump_rune.Stop) as stop:
                bump_rune.headless_failures(root)
            self.assertIn("stopped before the comparison (exit 3)", str(stop.exception))

    def test_the_checks_after_the_comparison_count_as_failures(self):
        with tempfile.TemporaryDirectory() as d:
            root = pathlib.Path(d)
            (root / "tools").mkdir()
            (root / "tools/ring_ideal.py").write_text("import sys\nsys.exit(1)\n")
            (root / "rune-intui/target/debug").mkdir(parents=True)
            binary = root / "rune-intui/target/debug/rune-intui"
            binary.write_text("#!/bin/sh\nexit 0\n")
            binary.chmod(0o755)
            self.assertEqual(bump_rune.after_report_failures(root), {"ring_ideal --gate (out/jewel_screen/buttons, out/rune/buttons)"})
            binary.write_text("#!/bin/sh\nexit 1\n")
            self.assertEqual(len(bump_rune.after_report_failures(root)), 2)

    def test_old_report_is_not_reused(self):
        with tempfile.TemporaryDirectory() as d:
            root = pathlib.Path(d)
            (root / "out").mkdir()
            (root / "out/report.json").write_text('{"visual": []}')
            (root / "run_parity.sh").write_text("exit 3\n")
            with self.assertRaises(bump_rune.Stop) as stop:
                bump_rune.headless_failures(root)
            self.assertIn("stopped before the comparison (exit 3)", str(stop.exception))
            self.assertFalse((root / "out/report.json").exists())


class RemovalTest(unittest.TestCase):
    def test_a_second_run_after_a_failed_gate_neither_crashes_nor_notes_twice(self):
        with tempfile.TemporaryDirectory() as d:
            root = pathlib.Path(d)
            (root / "docs").mkdir()
            (root / "docs/RUNE_PATCHES.md").write_text("# Rune patches\n\n## Removed patches\n\nNone yet.\n")
            (root / "rune-a.patch").write_text("x")
            state = {"redundant": ["rune-a"]}
            bump_rune.finish_removal(root, state, "ba5e7c80")
            bump_rune.finish_removal(root, state, "ba5e7c80")
            self.assertFalse((root / "rune-a.patch").exists())
            self.assertEqual((root / "docs/RUNE_PATCHES.md").read_text().count("rune-a.patch"), 1)


class CommitFilesTest(unittest.TestCase):
    def test_a_continued_update_commits_the_patch_it_removed(self):
        # On --continue, setup.sh already lists only the kept patches.
        self.assertEqual(bump_rune.commit_files(["rune-b"], ["rune-a"]),
                         ["setup.sh", "docs/RUNE_PATCHES.md", "rune-intui", "rune-a.patch", "rune-b.patch"])


class PrBodyTest(unittest.TestCase):
    def test_lists_commits_removed_patches_and_new_failures(self):
        body = bump_rune.pr_body("781e2b6", "ba5e7c80", ["ba5e7c8 gpu: x", "1234567 text: y"], ["rune-a"],
                                 {"visual fixture=links key=lnk"}, set())
        self.assertIn("from 781e2b6 to ba5e7c80 (2 upstream commits)", body)
        self.assertIn("`rune-a.patch`", body)
        self.assertIn("- visual fixture=links key=lnk", body)
        self.assertIn("compare/781e2b6...ba5e7c80", body)
        self.assertIn("- 1234567 text: y", body)


if __name__ == "__main__":
    unittest.main()

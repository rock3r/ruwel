"""Tests for tools/bump_rune.py: setup.sh editing, the failed-check list, and whole bumps against a
scratch git repository standing in for upstream Rune, with patches that change the same file."""
import os
import pathlib
import shutil
import subprocess
import sys
import tempfile
import unittest

TOOLS = pathlib.Path(__file__).resolve().parent
sys.path.insert(0, str(TOOLS))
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


def lines(n=20, **changed):
    return "".join(changed.get(f"l{i}", f"line {i}") + "\n" for i in range(n))


def edit(path, old, new):
    text = path.read_text()
    assert old in text, (path, old)
    path.write_text(text.replace(old, new, 1))


class BumpTest(unittest.TestCase):
    """A Ruwel checkout with Rune vendored at an old commit and patches applied as setup.sh does;
    then upstream moves on and the tool bumps it. Patches change the same file, each made on top of
    the ones before it, as Ruwel's patches are."""

    PATCHES = ["rune-first", "rune-second", "rune-third", "rune-upstreamed", "rune-clash"]

    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        base = pathlib.Path(self.tmp.name)
        self.upstream, self.root = base / "upstream", base / "repo"
        self.vendor = self.root / "vendor/rune"
        self.upstream.mkdir()
        git(self.upstream, "init", "-q", "-b", "main")
        for k, v in (("user.email", "t@example.com"), ("user.name", "t"), ("commit.gpgsign", "false"), ("tag.gpgsign", "false")):
            git(self.upstream, "config", k, v)
        for name in ("a.rs", "b.rs", "c.rs"):
            (self.upstream / name).write_text(lines())
        git(self.upstream, "add", ".")
        git(self.upstream, "commit", "-q", "-m", "old")
        self.old = git(self.upstream, "rev-parse", "--short=8", "HEAD").strip()
        # Ruwel's side: the tool, the patch step and setup.sh.
        (self.root / "tools").mkdir(parents=True)
        shutil.copy(TOOLS / "apply_rune_patches.sh", self.root / "tools")
        (self.root / "docs").mkdir()
        (self.root / "docs/RUNE_PATCHES.md").write_text("# Rune patches\n\n## Removed patches\n\nNone yet.\n")
        git(self.root.parent, "clone", "-q", str(self.upstream), str(self.vendor))
        # Each patch is made where the ones before it are applied. rune-second's context holds
        # rune-first's line, so it applies only after it; rune-third changes the line after
        # rune-second's, and adds a file.
        work = self.vendor
        for name, f, old, new in (("rune-first", "a.rs", "line 5\n", "line 5 first\n"),
                                  ("rune-second", "a.rs", "line 8\n", "line 8 second\n"),
                                  ("rune-third", "a.rs", "line 9\n", "line 9 third\n"),
                                  ("rune-upstreamed", "b.rs", "line 5\n", "line 5 patched\n"),
                                  ("rune-clash", "c.rs", "line 3\n", "line 3 clash\n")):
            edit(work / f, old, new)
            if name == "rune-third":
                (work / "d.rs").write_text("new file\n")
                git(work, "add", "-N", "d.rs")
            (self.root / f"{name}.patch").write_text(git(work, "diff", "--full-index", "HEAD"))
            git(work, "add", "-A")
            git(work, "-c", "user.email=t@example.com", "-c", "user.name=t", "-c", "commit.gpgsign=false",
                "commit", "-q", "-m", name)
        git(work, "reset", "-q", "--hard", self.old)
        git(work, "clean", "-qfd")
        self.setup = f'set -eu\nREV={self.old}\nPATCHES="{" ".join(self.PATCHES)}"\n'
        (self.root / "setup.sh").write_text(self.setup)
        self.originals = {n: (self.root / f"{n}.patch").read_text() for n in self.PATCHES}
        self.setup_vendor()
        self.addCleanup(setattr, bump_rune, "ROOT", bump_rune.ROOT)
        bump_rune.ROOT = self.root

    def setup_vendor(self):
        subprocess.run(["sh", str(self.root / "tools/apply_rune_patches.sh"), str(self.root)], check=True,
                       capture_output=True, env={**os.environ, "REV": self.old, "PATCHES": " ".join(self.PATCHES)})

    def tearDown(self):
        self.tmp.cleanup()

    def upstream_moves(self, **changes):
        """Upstream's next commit: by default a change near every patch, which only a three-way merge
        takes, and rune-upstreamed's change itself, with an edit next to it."""
        a = dict(l0="line 0 upstream", l2="inserted\nline 2", l13="line 13 upstream")
        a.update(changes)
        (self.upstream / "a.rs").write_text(lines(**a))
        (self.upstream / "b.rs").write_text(lines(l5="line 5 patched", l7="line 7 upstream"))
        if "c" in changes:
            (self.upstream / "c.rs").write_text(changes["c"])
        git(self.upstream, "commit", "-qam", "new")
        git(self.vendor, "fetch", "-q", "origin")
        return git(self.upstream, "rev-parse", "--short=8", "HEAD").strip()

    def vendor_state(self):
        return (git(self.vendor, "rev-parse", "HEAD"), git(self.vendor, "status", "--porcelain"),
                (self.vendor / "a.rs").read_text(), git(self.vendor, "worktree", "list", "--porcelain"))

    def test_overlapping_patches_rebase_onto_the_new_commit(self):
        new = self.upstream_moves()
        self.assertEqual(bump_rune.main(["--rev", new, "--no-gate", "--no-pr"]), 0)
        self.assertEqual(bump_rune.read_setup((self.root / "setup.sh").read_text()),
                         (new, ["rune-first", "rune-second", "rune-third", "rune-clash"]))
        # Upstream took rune-upstreamed's change, with an edit around it: the patch is removed.
        self.assertFalse((self.root / "rune-upstreamed.patch").exists())
        self.assertIn("rune-upstreamed.patch`: removed", (self.root / "docs/RUNE_PATCHES.md").read_text())
        # vendor/rune is at the new commit with every patch, as setup.sh leaves it.
        self.assertEqual(git(self.vendor, "rev-parse", "--short=8", "HEAD").strip(), new)
        a = (self.vendor / "a.rs").read_text()
        for line in ("line 0 upstream", "inserted", "line 5 first", "line 8 second", "line 9 third", "line 13 upstream"):
            self.assertIn(line + "\n", a)
        self.assertEqual((self.vendor / "d.rs").read_text(), "new file\n")
        self.assertIn("Rune " + new + ": all patches are already applied.", self.rerun_setup(new))
        # Each patch is written against the new commit: its blob hashes changed, and the patches
        # apply there one after the other, as setup.sh applies them.
        for n in ("rune-first", "rune-second", "rune-third"):
            self.assertNotEqual((self.root / f"{n}.patch").read_text(), self.originals[n])
        self.assertIn("new file mode 100644", (self.root / "rune-third.patch").read_text())
        # The stack's worktree is gone.
        self.assertFalse((self.root / "out/rune-stack").exists())
        self.assertEqual(git(self.vendor, "worktree", "list", "--porcelain").count("worktree "), 1)

    def rerun_setup(self, rev):
        patches = bump_rune.read_setup((self.root / "setup.sh").read_text())[1]
        return subprocess.run(["sh", str(self.root / "tools/apply_rune_patches.sh"), str(self.root)], check=True, text=True,
                              capture_output=True, env={**os.environ, "REV": rev, "PATCHES": " ".join(patches)}).stdout

    def test_conflicts_are_all_reported_and_nothing_changes(self):
        # Upstream changes the lines that rune-second and rune-clash change.
        new = self.upstream_moves(l8="line 8 upstream", c=lines(l3="line 3 upstream"))
        before = self.vendor_state()
        with self.assertRaises(bump_rune.Stop) as stop:
            bump_rune.main(["--rev", new, "--no-gate", "--no-pr"])
        message = str(stop.exception)
        self.assertIn("rune-second.patch: a.rs", message)
        self.assertIn("rune-clash.patch: c.rs", message)
        # rune-third changes the line next to rune-second's, so without it rune-third conflicts too.
        self.assertIn("rune-third.patch: a.rs (tried without rune-second.patch, which it may need)", message)
        self.assertNotIn("rune-first.patch:", message)
        self.assertIn("Rebased cleanly: rune-first.patch.", message)
        self.assertIn("Upstream already has: rune-upstreamed.patch.", message)
        self.assertIn("Nothing was changed", message)
        self.assertEqual((self.root / "setup.sh").read_text(), self.setup)
        for n, text in self.originals.items():
            self.assertEqual((self.root / f"{n}.patch").read_text(), text, n)
        self.assertEqual((self.root / "docs/RUNE_PATCHES.md").read_text(), "# Rune patches\n\n## Removed patches\n\nNone yet.\n")
        self.assertEqual(self.vendor_state(), before)
        self.assertFalse((self.root / "out/rune-stack").exists())
        self.assertFalse((self.root / "out/bump_rune.json").exists())

    def test_port_stops_at_the_conflict_and_continue_takes_the_hand_fix(self):
        new = self.upstream_moves(l8="line 8 upstream")
        self.assertEqual(bump_rune.main(["--rev", new, "--port", "--no-gate", "--no-pr"]), 1)
        stack = self.root / "out/rune-stack"
        self.assertTrue(bump_rune.rebasing(stack))
        self.assertEqual(git(stack, "diff", "--name-only", "--diff-filter=U").split(), ["a.rs"])
        # Nothing in the repository moved yet.
        self.assertEqual((self.root / "setup.sh").read_text(), self.setup)
        # The hand fix: keep both changes on the line. The rebase stops again at rune-third, whose
        # line is next to it.
        resolve = dict(l0="line 0 upstream", l2="inserted\nline 2", l5="line 5 first", l8="line 8 upstream, second",
                       l13="line 13 upstream")
        env = {**os.environ, "GIT_EDITOR": "true", **bump_rune.STACK_ENV}
        for extra in ({}, {"l9": "line 9 third"}):
            (stack / "a.rs").write_text(lines(**resolve, **extra))
            git(stack, "add", "a.rs")
            subprocess.run(["git", "-c", "commit.gpgsign=false", "rebase", "--continue"], cwd=stack, check=False,
                           capture_output=True, env=env)
        self.assertFalse(bump_rune.rebasing(stack))
        self.assertEqual(bump_rune.main(["--continue", "--no-gate", "--no-pr"]), 0)
        self.assertIn("+line 8 upstream, second", (self.root / "rune-second.patch").read_text())
        self.assertIn("line 8 upstream, second\nline 9 third\n", (self.vendor / "a.rs").read_text())
        self.assertEqual(bump_rune.read_setup((self.root / "setup.sh").read_text())[0], new)
        self.assertFalse(stack.exists())

    def test_a_port_takes_the_baseline_at_the_old_pin(self):
        # At --continue, Ruwel may hold fixes that build only against the new Rune, so the baseline
        # cannot wait for it.
        seen = []
        self.addCleanup(setattr, bump_rune, "headless_failures", bump_rune.headless_failures)
        bump_rune.headless_failures = lambda root: seen.append(git(self.vendor, "rev-parse", "--short=8", "HEAD").strip()) or {"x"}
        new = self.upstream_moves(l8="line 8 upstream")
        self.assertEqual(bump_rune.main(["--rev", new, "--port", "--no-pr"]), 1)
        self.assertEqual(len(seen), 1)
        self.assertEqual(git(self.vendor, "rev-parse", seen[0] + "^{commit}"), git(self.vendor, "rev-parse", "HEAD"))
        self.assertNotEqual(git(self.vendor, "rev-parse", "HEAD").strip(), git(self.vendor, "rev-parse", new).strip())
        import json
        self.assertEqual(json.loads((self.root / "out/bump_rune.json").read_text())["baseline"], ["x"])

    def test_a_gated_continue_after_an_ungated_port_is_refused(self):
        # Its baseline would be empty, and every failure of the old pin would count as new.
        new = self.upstream_moves(l8="line 8 upstream")
        self.assertEqual(bump_rune.main(["--rev", new, "--port", "--no-gate", "--no-pr"]), 1)
        with self.assertRaises(bump_rune.Stop) as stop:
            bump_rune.main(["--continue", "--no-pr"])
        self.assertIn("no headless baseline", str(stop.exception))

    def test_a_patch_is_written_as_the_working_trees_diff_was(self):
        # The patches keep the form the tool wrote before #533 (git add -N; git diff --full-index
        # HEAD), byte for byte, with a changed and a new file, whatever the person's diff settings.
        git(self.vendor, "config", "diff.noprefix", "true")
        git(self.vendor, "config", "color.diff", "always")
        new = self.upstream_moves()
        stack = self.root / "out/rune-stack"
        bump_rune.build_stack(self.root, self.vendor, stack, self.old, self.PATCHES)
        self.assertEqual(bump_rune.rebase(stack, self.old, new), [])
        stacked = dict(bump_rune.read_stack(stack, new, self.PATCHES))
        self.assertEqual(list(stacked), ["rune-first", "rune-second", "rune-third", "rune-clash"])
        git(stack, "checkout", "-q", "--detach", "HEAD~2")
        (self.root / "out/third.patch").write_text(stacked["rune-third"])
        git(stack, "apply", str(self.root / "out/third.patch"))
        git(stack, "add", "-N", "--", ".")
        before_533 = subprocess.run(["git", "-c", "diff.noprefix=false", "-c", "color.diff=never", "diff", "--full-index",
                                     "HEAD"], cwd=stack, check=True, text=True, capture_output=True).stdout
        self.assertEqual(stacked["rune-third"], before_533)
        bump_rune.remove_stack(self.vendor, stack)

    def test_a_change_in_vendor_that_is_in_no_patch_stops_the_run(self):
        # A hand edit in vendor/rune survives the patches going off and on again; the gate would
        # test it, but the update would not contain it.
        edit(self.vendor / "c.rs", "line 15\n", "line 15 by hand\n")
        (self.vendor / "e.rs").write_text("by hand\n")
        new = self.upstream_moves()
        with self.assertRaises(bump_rune.Stop) as stop:
            bump_rune.main(["--rev", new, "--no-gate", "--no-pr"])
        self.assertIn("in no patch: c.rs, e.rs", str(stop.exception))
        # Undone in vendor/rune, the run goes on.
        edit(self.vendor / "c.rs", "line 15 by hand\n", "line 15\n")
        (self.vendor / "e.rs").unlink()
        self.assertEqual(bump_rune.main(["--continue", "--no-gate", "--no-pr"]), 0)

    def test_a_fix_not_in_a_commit_is_refused(self):
        # A new file left out of the commits would be lost when the stack is deleted.
        new = self.upstream_moves()
        stack = self.root / "out/rune-stack"
        bump_rune.build_stack(self.root, self.vendor, stack, self.old, self.PATCHES)
        bump_rune.rebase(stack, self.old, new)
        (stack / "hand_fix.rs").write_text("fn fix() {}\n")
        with self.assertRaises(bump_rune.Stop) as stop:
            bump_rune.read_stack(stack, new, self.PATCHES)
        self.assertIn("hand_fix.rs", str(stop.exception))
        # A build's change to Cargo.lock is not a fix, as in tools/apply_rune_patches.sh.
        (stack / "hand_fix.rs").unlink()
        (stack / "Cargo.lock").write_text("built\n")
        self.assertEqual(len(bump_rune.read_stack(stack, new, self.PATCHES)), 4)
        bump_rune.remove_stack(self.vendor, stack)

    def test_a_resolved_cargo_lock_left_out_of_the_commits_is_refused(self):
        # A patch that changes Cargo.lock can conflict there during --port. A build only takes
        # lines out of Cargo.lock (tools/apply_rune_patches.sh); a resolution that adds one and is
        # not committed would be lost with the stack (#616).
        new = self.upstream_moves()
        stack = self.root / "out/rune-stack"
        bump_rune.build_stack(self.root, self.vendor, stack, self.old, self.PATCHES)
        bump_rune.rebase(stack, self.old, new)
        (stack / "Cargo.lock").write_text('[[package]]\nname = "winit"\nsource = "registry"\n')
        git(stack, "add", "Cargo.lock")
        git(stack, "-c", "user.email=t@example.com", "-c", "user.name=t", "-c", "commit.gpgsign=false",
            "commit", "-q", "--amend", "--no-edit")
        # What a build leaves: the source line of a crate that .cargo/config.toml replaces, gone.
        (stack / "Cargo.lock").write_text('[[package]]\nname = "winit"\n')
        self.assertEqual(len(bump_rune.read_stack(stack, new, self.PATCHES)), 4)
        # A resolved conflict adds a line.
        (stack / "Cargo.lock").write_text('[[package]]\nname = "winit"\nversion = "0.30.9"\n')
        with self.assertRaises(bump_rune.Stop) as stop:
            bump_rune.read_stack(stack, new, self.PATCHES)
        self.assertIn("Cargo.lock", str(stop.exception))
        self.assertIn('+version = "0.30.9"', str(stop.exception))
        bump_rune.remove_stack(self.vendor, stack)

    def test_a_patch_after_a_left_out_one_is_tried_without_it_across_a_rename(self):
        # Upstream renames a.rs to a2.rs and changes rune-second's line there: rune-third, next to
        # it, conflicts at the new path, and was tried without rune-second (#616).
        (self.upstream / "a.rs").write_text(lines(l0="line 0 upstream", l8="line 8 upstream"))
        git(self.upstream, "mv", "a.rs", "a2.rs")
        git(self.upstream, "commit", "-qam", "rename")
        git(self.vendor, "fetch", "-q", "origin")
        new = git(self.upstream, "rev-parse", "--short=8", "HEAD").strip()
        with self.assertRaises(bump_rune.Stop) as stop:
            bump_rune.main(["--rev", new, "--no-gate", "--no-pr"])
        message = str(stop.exception)
        self.assertIn("rune-second.patch: a2.rs", message)
        self.assertIn("rune-third.patch: a2.rs (tried without rune-second.patch, which it may need)", message)

    def test_the_stack_finds_a_rename_that_changes_most_of_the_file(self):
        # Rune moves a file to another crate and rewrites most of it in the same commit. Git finds
        # the rename at its 50 % default only when the file stays close enough. Here about a quarter
        # of c.rs stays, and rune-clash's line sits in that part: the stack's lower threshold
        # carries the patch to c2.rs, and no conflict is left.
        (self.upstream / "c.rs").write_text("".join(f"line {i}\n" if i < 6 else f"x {i}\n" for i in range(20)))
        git(self.upstream, "mv", "c.rs", "c2.rs")
        git(self.upstream, "commit", "-qam", "move and rewrite")
        git(self.vendor, "fetch", "-q", "origin")
        new = git(self.upstream, "rev-parse", "--short=8", "HEAD").strip()
        stack = self.root / "out/rune-stack"
        bump_rune.build_stack(self.root, self.vendor, stack, self.old, self.PATCHES)
        self.assertEqual(bump_rune.rebase(stack, self.old, new), [])
        self.assertIn("line 3 clash", (stack / "c2.rs").read_text())
        bump_rune.remove_stack(self.vendor, stack)

    def test_the_stack_raises_git_s_rename_limits(self):
        # A rename limit that is too small makes git skip rename detection in a big commit, as
        # Rune's moves between crates are.
        config = " ".join(bump_rune.STACK_CONFIG)
        self.assertIn("merge.renameLimit=20000", config)
        self.assertIn("diff.renameLimit=20000", config)
        self.assertEqual(bump_rune.REBASE_OPTIONS, ["-X", "find-renames=15%"])

    def test_a_stack_out_of_order_is_refused(self):
        new = self.upstream_moves()
        stack = self.root / "out/rune-stack"
        bump_rune.build_stack(self.root, self.vendor, stack, self.old, self.PATCHES)
        bump_rune.rebase(stack, self.old, new)
        with self.assertRaises(bump_rune.Stop) as stop:
            bump_rune.read_stack(stack, new, ["rune-second", "rune-first", "rune-third"])
        self.assertIn("not the next patch", str(stop.exception))
        bump_rune.remove_stack(self.vendor, stack)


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
        # The fake binary is under the checkout's own target directory, not a shared one.
        old = os.environ.pop("CARGO_TARGET_DIR", None)
        if old is not None:
            self.addCleanup(os.environ.__setitem__, "CARGO_TARGET_DIR", old)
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
                         ["setup.sh", "docs", "parity", "plugins", "rune-intui", "rune-a.patch",
                          "rune-b.patch"])

    def test_the_fixes_for_the_new_rune_are_committed(self):
        # A port changes the documents, the allowed differences and the plugin's skills, besides
        # rune-intui.
        files = bump_rune.commit_files([], [])
        for f in ("docs", "parity", "plugins"):
            self.assertIn(f, files)


class TargetDirTest(unittest.TestCase):
    def test_the_binary_is_where_cargo_target_dir_says(self):
        with tempfile.TemporaryDirectory() as d:
            root = pathlib.Path(d)
            old = os.environ.pop("CARGO_TARGET_DIR", None)
            try:
                self.assertEqual(bump_rune.target_dir(root), root / "rune-intui/target")
                os.environ["CARGO_TARGET_DIR"] = "/shared/target"
                self.assertEqual(bump_rune.target_dir(root), pathlib.Path("/shared/target"))
                os.environ["CARGO_TARGET_DIR"] = "../t"
                self.assertEqual(bump_rune.target_dir(root), root / "rune-intui/../t")
            finally:
                os.environ.pop("CARGO_TARGET_DIR", None)
                if old is not None:
                    os.environ["CARGO_TARGET_DIR"] = old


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

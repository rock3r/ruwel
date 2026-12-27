"""Tests for hot_reload.py, the restart wrapper that hot.sh runs rune-dev under.

Run: python3 -m unittest discover -s tools
"""
import io
import os
import pathlib
import shutil
import subprocess
import sys
import tempfile
import tomllib
import textwrap
import unittest

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import hot_reload  # noqa: E402

# The line rune-dev-guard prints (vendor/rune/tools/rune-dev-guard/src/main.rs).
GUARD_LINE = "restart needed: declaration, state schema, signature, startup code or persistent macro changed\n"


class NeedsRestart(unittest.TestCase):
    def test_the_guard_rejection_restarts(self):
        self.assertTrue(hot_reload.needs_restart(GUARD_LINE))

    def test_rune_devs_own_restart_and_other_lines_do_not(self):
        # rune-dev restarts edits outside --patch itself; restarting again would build twice.
        for line in ["rune-dev: restart needed: external/rune-intui/src/lib.rs\n",
                     "rune-dev: accepted external/rune-intui/showcase/src/showcase/mod.rs\n",
                     "edit not ready: expected `;`\n",
                     "  1.10s  INFO Hot-patching: showcase/src/showcase/mod.rune-tmp took 1100ms\n"]:
            self.assertFalse(hot_reload.needs_restart(line), line)


class Run(unittest.TestCase):
    def test_a_guard_rejection_stops_the_command_and_starts_it_again(self):
        with tempfile.TemporaryDirectory() as tmp:
            runs = pathlib.Path(tmp, "runs")
            # The first run prints the guard line and then waits like rune-dev; the second exits.
            script = pathlib.Path(tmp, "fake_rune_dev.py")
            script.write_text(textwrap.dedent(f"""
                import pathlib, sys, time
                runs = pathlib.Path({str(runs)!r})
                n = int(runs.read_text()) + 1 if runs.exists() else 1
                runs.write_text(str(n))
                print("run", n, flush=True)
                if n == 1:
                    print({GUARD_LINE!r}, end="", flush=True)
                    time.sleep(60)
                sys.exit(7)
            """))
            out = io.StringIO()
            code = hot_reload.run([sys.executable, str(script)], out)
            self.assertEqual(code, 7)
            self.assertEqual(runs.read_text(), "2")
            text = out.getvalue()
            self.assertIn("run 1", text)
            self.assertIn("hot.sh: that edit cannot patch in place; restarting the showcase", text)
            self.assertIn("run 2", text)


def cold_registry(stderr):
    """Whether an offline resolve failed only because the local registry cache lacks a crate."""
    return "--offline" in stderr


def no_network(stderr):
    """Whether an online resolve failed because crates.io's index could not be reached."""
    return any(s in stderr for s in ("unable to update registry", "failed to query replaced source registry", "spurious network error",
                                     "Could not resolve host", "failed to download", "network failure"))


class Members(unittest.TestCase):
    def test_the_copy_leaves_every_member_out(self):
        # Dioxus CLI can't patch while its copy has a member that showcase_hot doesn't link.
        manifest = pathlib.Path(__file__).resolve().parent.parent / "rune-intui/Cargo.toml"
        workspace = tomllib.loads(manifest.read_text(encoding="utf-8"))["workspace"]
        self.assertEqual(sorted(workspace["members"]), sorted(workspace.get("exclude", [])))


class CopyOutsideRepository(unittest.TestCase):
    """rune-dev builds a copy of rune-intui outside the repository. Rune has no vendored crates
    that an app must patch any more, so the copy needs no Cargo configuration of the repository's."""

    def test_a_copy_outside_the_repository_resolves_as_the_repository_does(self):
        repo = hot_reload.REPO
        if not (repo / "vendor/rune/crates").is_dir() or not shutil.which("cargo"):
            self.skipTest("run ./setup.sh first")
        # Resolves the dependency graph from the local index, without downloads or a build.
        check = ["update", "--offline", "--workspace", "--config", 'profile.rune-hot.inherits="dev"']
        with tempfile.TemporaryDirectory() as tmp:
            # Laid out as rune-dev lays out its copy: external/rune-intui beside external/vendor.
            external = pathlib.Path(tmp, "external")
            crate = external / "rune-intui"
            crate.mkdir(parents=True)
            for name in ("Cargo.toml", "Cargo.lock"):
                shutil.copy(repo / "rune-intui" / name, crate)
            members = tomllib.loads((crate / "Cargo.toml").read_text(encoding="utf-8"))["workspace"]["members"]
            for name in ("src", "build.rs", "examples", "tests", "benches", *members):
                if (repo / "rune-intui" / name).exists():
                    (crate / name).symlink_to(repo / "rune-intui" / name)
            (external / "vendor").symlink_to(repo / "vendor")
            shutil.copy(repo / "rust-toolchain.toml", tmp)
            env = dict(os.environ)
            env.pop("CARGO", None)
            out = subprocess.run(["cargo", *check], cwd=crate, env=env, capture_output=True, text=True)
            if out.returncode != 0 and cold_registry(out.stderr):
                # The local registry cache lacks a crate that the lockfile names, as on a fresh CI
                # runner ("no matching package named `png` found ... (via `--offline`)"). The same
                # resolve online fetches the index entries it needs.
                online = [a for a in check if a != "--offline"]
                # No retries and a short HTTP timeout, so a machine with no network skips quickly.
                quick = dict(env, CARGO_NET_RETRY="0", CARGO_HTTP_TIMEOUT="20")
                try:
                    out = subprocess.run(["cargo", *online], cwd=crate, env=quick, capture_output=True, text=True, timeout=300)
                except subprocess.TimeoutExpired:
                    self.skipTest("the local registry cache lacks crates of Cargo.lock and the online resolve took over 5 minutes")
                if out.returncode != 0 and no_network(out.stderr):
                    self.skipTest("the local registry cache lacks crates of Cargo.lock and the crates.io index "
                                  "cannot be reached: build rune-intui once, or run with network access")
            self.assertEqual(out.returncode, 0, out.stderr)
            self.assertEqual((crate / "Cargo.lock").read_text(), (repo / "rune-intui/Cargo.lock").read_text(),
                             "the copy resolved to other crates than a build in the repository")


if __name__ == "__main__":
    unittest.main()

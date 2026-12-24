"""Tests for the focus modes of run_parity.sh and capture_goldens.sh (issue #97).

A default run must not run anything that takes the OS focus. --focus-tests runs those parts only
after a warning and a confirmation. These tests run the real scripts in a copy of the repository,
with stand-ins for Gradle, ImageMagick and Cargo that record how they were called. No window opens.
"""

import os
import pathlib
import shutil
import stat
import sys
import subprocess
import tempfile
import unittest

REPO = pathlib.Path(__file__).resolve().parent.parent

# The Gradle stand-in writes what run_parity.sh and tools/golden_cache.py read next: the headless
# record (for the inputs of this copy), the machine probe, and an on-screen record with the same
# machine facts.
MACHINE = '{"os": {"name": "Mac OS X", "version": "27.2.1", "arch": "aarch64"}, "display": {"scale": 2.0, "icc_sha256": "aa"}, "renderer": {"api": "METAL"}}'
GRADLEW = """#!/bin/sh
echo "$*" >> "$GRADLE_LOG"
root=$(cd .. && pwd)
case "$*" in
  *onScreenTest*) [ -z "${FOCUS_TESTS_FAIL:-}" ] || exit 1 ;;
  *" run --args="*)
    all="$*"; o=${all#*--args=}; o=${o%% *}; mkdir -p "$o"
    h=$(python3 "$root/tools/provenance.py" hash --root "$root" | tail -1)
    echo '{"kind": "headless", "fixtures": ["buttons"], "inputs_sha256": "'$h'", "versions": {"jewel": "0.43.0"}, "jdk": {"version": "25"}, "fonts": {}}' > "$o/provenance.json" ;;
esac
for a in "$@"; do
  case "$a" in
    -PoracleArgs=*) o=${a#-PoracleArgs=}; o=${o%% *}; mkdir -p "$o/buttons"; echo png > "$o/buttons/ok.png"
      echo '{"kind": "on_screen", "fixtures": ["buttons"], "os": {"name": "Mac OS X", "version": "27.2.1", "arch": "aarch64"}, "display": {"scale": 2.0, "icc_sha256": "aa"}, "renderer": {"api": "METAL"}}' > "$o/provenance.json" ;;
    -PprobeOut=*) echo '""" + MACHINE + """' > "${a#-PprobeOut=}" ;;
  esac
done
"""
MAGICK = "#!/bin/sh\necho 0 >&2\n"
# Stops run_parity.sh after the Jewel side: the Rune side is not part of these tests.
CARGO = "#!/bin/sh\necho cargo stand-in >&2\nexit 1\n"


def executable(path, text):
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(text)
    path.chmod(path.stat().st_mode | stat.S_IXUSR)


class Repo:
    def __init__(self):
        self.root = pathlib.Path(tempfile.mkdtemp())
        for rel in ("run_parity.sh", "capture_goldens.sh", "tools/front_app.py", "tools/focus_consent.sh", "tools/provenance.py", "tools/allowed_files.py",
                    "tools/golden_cache.py"):
            (self.root / rel).parent.mkdir(parents=True, exist_ok=True)
            shutil.copy(REPO / rel, self.root / rel)
        executable(self.root / "jewel-oracle/gradlew", GRADLEW)
        executable(self.root / "bin/magick", MAGICK)
        executable(self.root / "bin/cargo", CARGO)
        (self.root / "rune-intui").mkdir()
        self.log = self.root / "gradle.log"

    def run(self, *args, env=None):
        e = {"PATH": f"{self.root / 'bin'}:/usr/bin:/bin", "HOME": str(self.root), "JAVA_HOME": "/nonexistent",
             "RUWEL_GOLDEN_CACHE": str(self.root / "cache"),
             "GRADLE_LOG": str(self.log), "TMPDIR": os.environ.get("TMPDIR", "/tmp")}
        e.update(env or {})
        # stdin is not a terminal here, as in a CI job or an agent's shell.
        r = subprocess.run(["sh", str(self.root / "run_parity.sh"), *args], capture_output=True, text=True,
                           stdin=subprocess.DEVNULL, env=e, timeout=120)
        return r.returncode, r.stdout + r.stderr

    def gradle_calls(self):
        return self.log.read_text().splitlines() if self.log.exists() else []

    def close(self):
        shutil.rmtree(self.root, ignore_errors=True)


class FocusModesTest(unittest.TestCase):
    def setUp(self):
        self.repo = Repo()

    def tearDown(self):
        self.repo.close()

    def test_a_default_run_takes_no_focus(self):
        code, out = self.repo.run()
        calls = self.repo.gradle_calls()
        self.assertIn("cargo stand-in", out, out)  # it reached the Rune side
        self.assertFalse(any("onScreenTest" in c for c in calls), calls)
        self.assertFalse(any("focusTests" in c or "oracleFocus" in c for c in calls), calls)
        self.assertEqual(2, sum("onScreenOracle" in c for c in calls), calls)
        self.assertIn("golden capture a: no OS focus", out)
        self.assertIn("golden capture b: no OS focus", out)
        self.assertNotIn("WARNING", out)
        # The run watched the front app and reported on it.
        self.assertTrue((self.repo.root / "out/front_app.jsonl").exists())
        if sys.platform == "darwin":
            self.assertIn("front app at the start:", out)
            self.assertIn("front app check: passed", out)
        else:
            self.assertIn("front app check: skipped", out)

    def test_focus_tests_without_a_terminal_or_yes_refuse_before_anything_runs(self):
        for args in (["--focus-tests"], ["--interfere"]):
            code, out = self.repo.run(*args)
            self.assertEqual(1, code, out)
            self.assertIn("WARNING: ./run_parity.sh --focus-tests takes the OS focus", out)
            self.assertIn("Pass --yes", out)
            self.assertEqual([], self.repo.gradle_calls())

    def test_focus_tests_with_yes_run_the_focus_parts(self):
        code, out = self.repo.run("--focus-tests", "--yes")
        calls = self.repo.gradle_calls()
        self.assertIn("WARNING", out)
        self.assertIn("Going ahead", out)
        self.assertEqual(1, sum("onScreenTest -PfocusTests=yes" in c for c in calls), calls)
        oracle = [c for c in calls if "onScreenOracle" in c]
        self.assertEqual(2, len(oracle), calls)
        # Run a takes no focus, run b changes the real focus; both must give the same goldens.
        self.assertNotIn("oracleFocus", oracle[0])
        self.assertIn("-PoracleFocus=real -PfocusTests=yes", oracle[1])
        self.assertIn("-PoracleInterfere=", oracle[1])
        self.assertNotIn("-PoracleInterfere=true", oracle[1])
        self.assertIn("golden capture b: real OS focus", out)

    def test_a_failed_focus_test_does_not_stop_the_comparison_but_fails_the_run(self):
        # A Rune side where everything passes, so that only the focus tests can fail the run.
        root = self.repo.root
        executable(root / "bin/cargo", '#!/bin/sh\ncase "$*" in *parity*) echo "parity stand-in: passed" ;; esac\n')
        executable(root / "rune-intui/target/debug/rune-intui", "#!/bin/sh\n")
        (root / "tools/ring_ideal.py").write_text("")
        (root / "setup.sh").write_text('PATCHES=""\n')
        for mode, fail, want in (("--focus-tests", "", 0), ("--focus-tests", "1", 1), ("--interfere", "1", 1)):
            code, out = self.repo.run(mode, "--yes", env={"FOCUS_TESTS_FAIL": fail})
            self.assertIn("parity stand-in: passed", out)
            self.assertEqual(want, code, out)
            self.assertEqual(fail == "1", "FOCUS TESTS FAILED" in out, out)
            # Without working focus changes, the second capture takes no focus either.
            self.assertIn("golden capture b: no OS focus" if fail else "golden capture b: real OS focus", out)

    def test_the_consent_variable_is_the_same_as_yes(self):
        code, out = self.repo.run("--interfere", env={"RUWEL_FOCUS_CONSENT": "1"})
        oracle = [c for c in self.repo.gradle_calls() if "onScreenOracle" in c]
        self.assertIn("-PoracleInterfere=true", oracle[1], oracle)
        self.assertNotIn("-PoracleInterfere=true", oracle[0], oracle)

    def test_focus_tests_cannot_skip_jewel(self):
        code, out = self.repo.run("--focus-tests", "--skip-jewel", "--yes")
        self.assertEqual(2, code, out)
        self.assertEqual([], self.repo.gradle_calls())


if __name__ == "__main__":
    unittest.main()

"""Tests for front_app.py: the check that a default parity run leaves the frontmost app alone (issue #97)."""

import pathlib
import sys
import unittest

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import front_app  # noqa: E402

REPO = "/work/ruwel"
INFO = '''
"Terminal" ASN:0x0-0x1d01d: (in front)
    bundleID="com.apple.Terminal"
    bundle path="/System/Applications/Utilities/Terminal.app"
    pid = 812 type="Foreground" flavor=3 Version="455" fileType="APPL" creator="????" Arch=ARM64
'''


def s(t, name, pid, command=""):
    return {"t": t, "name": name, "pid": pid, "ours": bool(front_app.is_ours(command, REPO)), "command": command}


TERMINAL = "/System/Applications/Utilities/Terminal.app/Contents/MacOS/Terminal"
IDE = "/Applications/IDE.app/Contents/MacOS/ide /work/ruwel"
ORACLE ="/opt/jdk/bin/java -Dapple.awt.UIElement=true -cp /work/ruwel/jewel-oracle/build/classes/kotlin/main ring.OnScreenOracleKt"


class ParseTest(unittest.TestCase):
    def test_reads_the_name_and_pid_from_lsappinfo(self):
        self.assertEqual(("Terminal", 812), front_app.parse_info(INFO))

    def test_no_app(self):
        self.assertEqual((None, None), front_app.parse_info("[ NULL ]"))


class OursTest(unittest.TestCase):
    def test_processes_of_the_run(self):
        self.assertTrue(front_app.is_ours(ORACLE, REPO))
        self.assertTrue(front_app.is_ours("/work/ruwel/rune-intui/target/debug/rune-intui --snap a.png", REPO))
        # A helper started from another checkout still names its main class.
        self.assertTrue(front_app.is_ours("java -cp /elsewhere/x.jar ring.FocusHelperKt 10 10", REPO))

        # Gradle's test JVM for onScreenTest runs the oracle's test classes.
        self.assertTrue(front_app.is_ours("java -cp /work/ruwel/jewel-oracle/build/classes/kotlin/test:x.jar "
                                          "worker.org.gradle.process.internal.worker.GradleWorkerMain 'Gradle Test Executor 3'", REPO))

    def test_other_apps(self):
        self.assertFalse(front_app.is_ours(TERMINAL, REPO))
        self.assertFalse(front_app.is_ours("", REPO))

    def test_an_app_that_only_names_the_checkout_is_not_ours(self):
        self.assertFalse(front_app.is_ours(IDE, REPO))
        self.assertFalse(front_app.is_ours("/usr/bin/vim /work/ruwel/run_parity.sh", REPO))

    def test_a_descendant_of_the_harness_is_ours(self):
        self.assertTrue(front_app.is_ours("/opt/bin/some-tool", REPO, ancestors=[500, 300, 1], harness_pid=300))
        self.assertFalse(front_app.is_ours("/opt/bin/some-tool", REPO, ancestors=[500, 1], harness_pid=300))

    def test_a_sample_records_whether_the_front_app_is_ours(self):
        sample = front_app.sample(REPO, now=lambda: 5.0, front=lambda: ("java", 900), command=lambda pid: ORACLE)
        self.assertEqual({"t": 5.0, "name": "java", "pid": 900, "ours": True, "command": ORACLE}, sample)

    def test_a_sample_walks_the_parents_to_the_harness(self):
        sample = front_app.sample(REPO, harness_pid=300, now=lambda: 1.0, front=lambda: ("tool", 700),
                                  command=lambda pid: "/opt/bin/tool", ancestors=lambda pid: [650, 300, 1])
        self.assertTrue(sample["ours"])
        ide = front_app.sample(REPO, harness_pid=300, now=lambda: 1.0, front=lambda: ("IDE", 70),
                               command=lambda pid: IDE, ancestors=lambda pid: [1])
        self.assertFalse(ide["ours"])


class VerdictTest(unittest.TestCase):
    def test_an_unchanged_front_app_passes(self):
        code, lines = front_app.verdict([s(0, "Terminal", 812, TERMINAL), s(60, "Terminal", 812, TERMINAL)])
        self.assertEqual(0, code)
        self.assertIn("front app at the start: Terminal (pid 812)", lines)
        self.assertIn("front app check: passed, no app of this run came to the front", lines)

    def test_an_app_of_the_run_in_front_fails(self):
        code, lines = front_app.verdict([s(0, "Terminal", 812, TERMINAL), s(3.5, "java", 900, ORACLE), s(4, "Terminal", 812, TERMINAL)])
        self.assertEqual(1, code)
        text = "\n".join(lines)
        self.assertIn("FAIL: the run took the OS focus. java (pid 900) was the frontmost app 3.5 s after the start", text)
        self.assertIn("--focus-tests", text)

    def test_report_only_never_fails(self):
        code, lines = front_app.verdict([s(0, "Terminal", 812, TERMINAL), s(3, "java", 900, ORACLE)], report_only=True)
        self.assertEqual(0, code)
        self.assertNotIn("FAIL", "\n".join(lines))

    def test_a_person_switching_apps_is_not_the_run(self):
        code, lines = front_app.verdict([s(0, "Terminal", 812, TERMINAL), s(9, "Safari", 400, "/Applications/Safari.app")])
        self.assertEqual(0, code)
        self.assertIn("note: the frontmost app changed, but never to an app of this run, so a person switched apps", lines)

    def test_the_app_in_front_at_the_start_is_the_persons_own(self):
        code, _ = front_app.verdict([s(0, "IDE", 70, IDE), s(30, "IDE", 70, IDE)])
        self.assertEqual(0, code)

    def test_switching_to_an_ide_on_the_checkout_mid_run_passes(self):
        # An IDE opened on the repository names it on its command line, but it is the person's app.
        code, lines = front_app.verdict([s(0, "Terminal", 812, TERMINAL), s(20, "IDE", 70, IDE), s(40, "IDE", 70, IDE)])
        self.assertEqual(0, code, lines)
        self.assertIn("note: the frontmost app changed, but never to an app of this run, so a person switched apps", lines)

    def test_no_sample_fails_a_default_run(self):
        code, lines = front_app.verdict([{"t": 0, "error": "lsappinfo timed out"}])
        self.assertEqual(1, code)
        self.assertIn("could not check it (lsappinfo timed out)", lines[0])
        self.assertEqual(0, front_app.verdict([], report_only=True)[0])

    def test_no_lsappinfo_skips_the_check(self):
        code, lines = front_app.verdict([{"unavailable": "lsappinfo is not available here (not macOS)"}])
        self.assertEqual(0, code)
        self.assertIn("skipped", lines[0])


if __name__ == "__main__":
    unittest.main()

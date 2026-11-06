"""Tests for nightly_summary.py. Run: python3 -m unittest discover -s ci"""
import json
import pathlib
import subprocess
import sys
import tempfile
import unittest

SCRIPT = pathlib.Path(__file__).with_name("nightly_summary.py")


def run(out_dir, *status_files):
    return subprocess.run([sys.executable, str(SCRIPT), str(out_dir), *map(str, status_files)],
                          capture_output=True, text=True, check=True).stdout


class NightlySummaryTest(unittest.TestCase):
    def setUp(self):
        self.dir = pathlib.Path(tempfile.mkdtemp())

    def test_lists_every_failed_check_kind(self):
        (self.dir / "report.json").write_text(json.dumps({
            "tree": [{"key": "ok", "ok": True}, {"key": "cancel", "ok": False, "issues": ["bounds"]}],
            "visual": [{"scene": "normal", "controls": [
                {"key": "ok", "ok": True, "chrome_ratio": 0.0, "text_mean_delta": 0},
                {"key": "cancel", "ok": False, "chrome_ratio": 0.03, "text_mean_delta": 3}]}],
            "behaviour": [{"scenario": "click", "step": 2, "ok": False, "issues": ["focus"]}],
        }))
        s = run(self.dir)
        self.assertIn("Parity: 2 of 5 checks pass.", s)
        self.assertIn("tree `cancel`: bounds", s)
        self.assertIn("pixels `normal` / `cancel`", s)
        self.assertIn("behaviour `click` step 2: focus", s)

    def test_reports_failed_steps(self):
        st = self.dir / "status.txt"
        st.write_text("step=build status=0\nstep=parity-harness status=1\n")
        s = run(self.dir, st)
        self.assertIn("| build | pass |", s)
        self.assertIn("| parity-harness | FAIL (exit 1) |", s)

    def test_missing_report_is_not_a_pass(self):
        self.assertIn("no report.json", run(self.dir))


if __name__ == "__main__":
    unittest.main()

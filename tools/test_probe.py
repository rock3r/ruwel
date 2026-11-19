"""Tests for probe.py. Run: python3 -m unittest discover -s tools

The run tests start the headless oracle, so they are skipped when Java is not available.
"""
import json
import pathlib
import shutil
import subprocess
import sys
import tempfile
import unittest

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import probe  # noqa: E402

REPO = pathlib.Path(__file__).resolve().parent.parent
SCENARIO = REPO / "scenarios" / "buttons" / "press_and_hover.json"


class Format(unittest.TestCase):
    def test_a_line_shows_the_step_the_focus_and_the_pointer(self):
        obs = {"clicks_ok": 0, "focused": "ok", "window_active": True, "hovered": None}
        text = probe.line(3, {"op": "move", "at": [2, 2]}, obs)
        self.assertTrue(text.startswith(" 3 move at=2,2 "), text)
        self.assertTrue(text.endswith("| focus=ok  pointer=-  clicks_ok=0"), text)

    def test_a_difference_names_both_values(self):
        out = probe.diff_lines({"focused": "ok", "n": 1}, {"focused": None, "n": 1})
        self.assertEqual(out, ["     focus: jewel=ok  rune=-"])
        self.assertEqual(probe.diff_lines({"n": 1}, {"n": 1}), [])


@unittest.skipUnless(shutil.which("java") or probe.java_home(), "Java is not available")
class Run(unittest.TestCase):
    def probe(self, *args):
        return subprocess.run([str(REPO / "probe.sh"), "buttons", str(SCENARIO), *args], capture_output=True, text=True)

    def test_it_prints_one_line_per_step(self):
        r = self.probe()
        self.assertEqual(r.returncode, 0, r.stdout + r.stderr)
        lines = r.stdout.splitlines()
        steps = json.loads(SCENARIO.read_text())["steps"]
        self.assertEqual(len(lines), len(steps))
        self.assertIn("move ok", lines[0])
        self.assertIn("focus=-", lines[0])
        self.assertIn("pointer=ok", lines[0])
        self.assertIn("focus=ok", lines[1])
        self.assertIn("pointer=cancel", lines[4])

    def test_emit_writes_the_observations_as_expect(self):
        with tempfile.TemporaryDirectory() as t:
            out = pathlib.Path(t) / "out.json"
            r = self.probe("--emit", str(out))
            self.assertEqual(r.returncode, 0, r.stdout + r.stderr)
            sc = json.loads(out.read_text())
        self.assertEqual(sc["name"], "press_and_hover")
        self.assertEqual(sc["steps"][1]["expect"]["focused"], "ok")
        self.assertEqual(sc["steps"][4]["expect"]["hovered"], "cancel")
        self.assertEqual(sc["steps"][0]["op"], "move")


if __name__ == "__main__":
    unittest.main()

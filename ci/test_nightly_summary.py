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
            "lint": [
                {"fixture": "buttons", "scene": "normal", "ok": True, "issues": []},
                {"fixture": "banners", "scene": "normal", "rule": "text-overflow", "key": "body",
                 "path": "root/card/body", "ok": False, "issues": ["12.0pt past parent"]},
            ],
        }))
        s = run(self.dir)
        self.assertIn("Parity: 3 of 7 checks pass.", s)
        self.assertIn("tree `cancel`: bounds", s)
        self.assertIn("pixels `/normal` / `cancel`", s)
        self.assertIn("behaviour `click` step 2: focus", s)
        self.assertIn("lint `banners/normal` [text-overflow] `body` (root/card/body): 12.0pt past parent", s)

    def test_image_controls_report_their_mean_delta(self):
        (self.dir / "report.json").write_text(json.dumps({"visual": [{"fixture": "icons", "scene": "normal", "controls": [
            {"key": "light_add20", "rule": "image", "ok": False, "image_mean_delta": 7.25}]}]}))
        self.assertIn("pixels `icons/normal` / `light_add20`: image mean delta 7.25", run(self.dir))

    def test_text_controls_report_their_ink_and_glyph_deltas(self):
        (self.dir / "report.json").write_text(json.dumps({"visual": [{"fixture": "radios", "scene": "normal", "controls": [
            {"key": "dark_r_off_disabled", "rule": "glyph_chrome_and_text", "ok": False, "chrome_ratio": 0.0,
             "text_mean_delta": 6.5, "text_ink_delta": 23.0, "text_ink_jewel": [134, 138, 145],
             "text_ink_rune": [111, 115, 122], "glyph_mean_delta": 1.25}]}]}))
        self.assertIn(
            "pixels `radios/normal` / `dark_r_off_disabled`: chrome 0.00% over tolerance, text mean delta 6.5,"
            " text ink delta 23 (Jewel [134, 138, 145], Rune [111, 115, 122]), glyph mean delta 1.25",
            run(self.dir))

    def test_shows_the_markdown_stream_benchmark(self):
        one = lambda v: {"median": v, "min": v, "max": v}
        (self.dir / "stream.json").write_text(json.dumps({"documents": [{
            "name": "code_500_lines", "frame_ms": {"p50": one(52.84), "p95": one(98.71)}, "total_ms": one(6120.5),
            "heap_bytes": {"finished": one(9600000), "gone": one(9400000)}}]}))
        self.assertIn("| `code_500_lines` | 52.8 ms | 98.7 ms | 6.1 s | 10 MB |", run(self.dir))

    def test_a_benchmark_that_stopped_early_does_not_stop_the_summary(self):
        for text in ("", "{}", '{"documents": [{"name": "mixed"}]}'):
            (self.dir / "stream.json").write_text(text)
            self.assertNotIn("streams in", run(self.dir))

    def test_reports_failed_steps(self):
        st = self.dir / "status.txt"
        st.write_text("step=build status=0\nstep=parity-harness status=1\n")
        s = run(self.dir, st)
        self.assertIn("| build | pass |", s)
        self.assertIn("| parity-harness | FAIL (exit 1) |", s)

    def test_provenance_line(self):
        (self.dir / "report.json").write_text(json.dumps({"provenance": {
            "jewel": {"versions": {"jewel": "0.43.0", "jewel_source": "38b420a718f54c5cebcff747675051b7e3e1b9b3", "compose": "1.13.0-beta01"},
                      "git": {"commit": "0123456789abcdef", "dirty": False},
                      "jdk": {"version": "25.0.1+8"}, "os": {"name": "Mac OS X", "version": "15.1"}},
            "jewel_screen": {"renderer": {"api": "METAL"}, "display": {"scale": 2.0}},
            "rune": {"rune": {"revision": "781e2b6aaaa", "patch_applied": True},
                     "git": {"commit": "fedcba9876", "dirty": True},
                     "gpu": {"name": "Apple M2 Max", "backend": "Metal"}, "display": {"scale": 2.0}},
        }}))
        self.assertIn(
            "Provenance: Jewel 0.43.0 from 38b420a, Compose 1.13.0-beta01 (oracle 0123456, JDK 25.0.1+8, Mac OS X 15.1,"
            " on screen METAL at 2.0x) vs Rune 781e2b6 with patch (Ruwel fedcba9+dirty, Apple M2 Max Metal, 2.0x).",
            run(self.dir))

    def test_provenance_line_without_on_screen_record_or_gpu(self):
        (self.dir / "report.json").write_text(json.dumps({"provenance": {
            "jewel": {"versions": {"jewel": "0.42", "compose": "1.12"}, "git": {"commit": "abcdef0123", "dirty": True},
                      "jdk": {"version": "25"}, "os": {"name": "Linux", "version": "6.1"}},
            "jewel_screen": None,
            "rune": {"rune": {"revision": "781e2b6", "patch_applied": None}, "git": {"commit": "1234567"}, "gpu": None,
                     "display": {"scale": 2.0}},
        }}))
        self.assertIn(
            "Provenance: Jewel 0.42, Compose 1.12 (oracle abcdef0+dirty, JDK 25, Linux 6.1, no on-screen record)"
            " vs Rune 781e2b6 (Ruwel 1234567, GPU unknown, 2.0x).",
            run(self.dir))

    def test_provenance_not_recorded(self):
        (self.dir / "report.json").write_text(json.dumps({"tree": []}))
        self.assertIn("Provenance: not recorded.", run(self.dir))

    def test_missing_report_is_not_a_pass(self):
        self.assertIn("no report.json", run(self.dir))


if __name__ == "__main__":
    unittest.main()

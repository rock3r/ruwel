"""Tests for hot_smoke.py.

Run: python3 -m unittest discover -s tools
"""
import pathlib
import sys
import unittest

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import hot_smoke  # noqa: E402


class HotSmokeAnchorsTest(unittest.TestCase):
    # The nightly smoke test failed before it started when the showcase's App default no longer
    # held its impl anchor: a third checkbox state made it "checks: [true, false, false]".
    def test_each_edit_finds_exactly_one_place_in_the_showcase(self):
        showcase = hot_smoke.SHOWCASE.read_text()
        for old in (hot_smoke.BODY_OLD, hot_smoke.IMPL_OLD):
            self.assertEqual(showcase.count(old), 1, old)

    def test_the_edits_change_the_showcase(self):
        showcase = hot_smoke.SHOWCASE.read_text()
        edited = hot_smoke.replace(hot_smoke.replace(showcase, hot_smoke.BODY_OLD, hot_smoke.BODY_NEW),
                                   hot_smoke.IMPL_OLD, hot_smoke.IMPL_NEW)
        self.assertIn(hot_smoke.BODY_NEW, edited)
        self.assertIn(hot_smoke.IMPL_NEW, edited)


if __name__ == "__main__":
    unittest.main()

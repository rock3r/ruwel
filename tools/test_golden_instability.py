"""Tests for golden_instability.py. Run: python3 -m unittest discover -s tools"""
import contextlib
import datetime
import io
import json
import os
import pathlib
import sys
import tempfile
import unittest
from unittest import mock

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import golden_instability as gi  # noqa: E402

ROOT = pathlib.Path(__file__).resolve().parent.parent
NOW = datetime.datetime(2026, 11, 19, 2, 0, tzinfo=datetime.timezone.utc)

# Lines as capture_goldens.sh and tools/golden_cache.py print them, with harness noise around them.
PARITY_LOG = """\
goldens: 0 of 3 fixtures from the cache; capturing on screen: buttons, checkboxes, links
golden capture a: no OS focus
golden capture b: real OS focus
UNSTABLE buttons/real_ok_down.png (412 px differ)
UNSTABLE links/hover.png (1.23457e+06 px differ)
UNSTABLE links/focused.png (compare: px differ)
GOLDEN DRIFT checkboxes/normal.png: 37 pixels differ from the cached golden
GOLDEN DRIFT checkboxes/extra.png: in the fresh capture, but not in the cache
goldens buttons: fresh capture, key 0123456789abcdef, differs as the cache, stored
Parity: 900 of 901 checks pass
"""


def day(n):
    """NOW minus n days."""
    return NOW - datetime.timedelta(days=n)


def record(path, run, captured, events, when, workflow="nightly"):
    return gi.append(path, gi.make_lines(captured, events, run, 1, workflow, "abc", when), when)


def ev(fixture, scene="normal", pixels=10, kind="unstable"):
    return {"kind": kind, "fixture": fixture, "scene": scene, "pixels": pixels, "detail": ""}


class ParseTest(unittest.TestCase):
    def test_reads_unstable_drift_and_captured_lines(self):
        captured, events = gi.parse_parity_log(PARITY_LOG)
        self.assertEqual(captured, ["buttons", "checkboxes", "links"])
        self.assertEqual([(e["kind"], e["fixture"], e["scene"], e["pixels"]) for e in events], [
            ("unstable", "buttons", "real_ok_down", 412),
            ("unstable", "links", "hover", 1234570),
            ("unstable", "links", "focused", None),
            ("drift", "checkboxes", "normal", 37),
            ("drift", "checkboxes", "extra", None),
        ])
        self.assertIn("compare:", events[2]["detail"])
        self.assertEqual(events[4]["detail"], "in the fresh capture, but not in the cache")

    def test_a_run_from_the_cache_captures_nothing(self):
        self.assertEqual(gi.parse_parity_log("goldens: all 12 fixtures from the cache; no window opens\n"), ([], []))

    def test_a_failed_capture_does_not_count_as_a_stable_run(self):
        log = ("goldens: 0 of 3 fixtures from the cache; capturing on screen: buttons, links, tabs\n"
               "UNSTABLE links/hover.png (12 px differ)\n"
               "goldens: the on-screen capture failed\n")
        captured, events = gi.parse_parity_log(log)
        self.assertEqual(captured, ["links"])
        self.assertEqual([e["fixture"] for e in events], ["links"])

    def test_fixtures_the_capture_did_not_write_do_not_count(self):
        log = ("goldens: 1 of 4 fixtures from the cache; capturing on screen: buttons, links, tabs\n"
               "goldens: the capture did not write links, tabs\n")
        self.assertEqual(gi.parse_parity_log(log), (["buttons"], []))

    def test_the_harness_still_prints_the_lines_this_tool_reads(self):
        # If one of these formats changes, parse_parity_log must change with it.
        capture = (ROOT / "capture_goldens.sh").read_text()
        self.assertIn('echo "UNSTABLE $n ($d px differ)"', capture)
        cache = (ROOT / "tools/golden_cache.py").read_text()
        self.assertIn('log(f"GOLDEN DRIFT {i}")', cache)
        self.assertIn('f"{fx}/{n}: {d} pixels differ from the cached golden"', cache)
        self.assertIn('fixtures from the cache; capturing on screen: {\', \'.join(misses)}', cache)
        self.assertIn(f'log("{gi.CAPTURE_FAILED}")', cache)
        self.assertIn('log(f"goldens: the capture did not write {\', \'.join(missing)}")', cache)


class LogTest(unittest.TestCase):
    def setUp(self):
        self.dir = tempfile.TemporaryDirectory()
        self.log = pathlib.Path(self.dir.name) / "cache" / "instability.jsonl"

    def tearDown(self):
        self.dir.cleanup()

    def test_appends_a_run_line_and_one_line_per_event(self):
        captured, events = gi.parse_parity_log(PARITY_LOG)
        self.assertTrue(record(self.log, "7", captured, events, NOW))
        lines = [json.loads(x) for x in self.log.read_text().splitlines()]
        self.assertEqual(len(lines), 6)
        self.assertEqual(lines[0]["kind"], "run")
        self.assertEqual(lines[0]["captured"], ["buttons", "checkboxes", "links"])
        first = lines[1]
        self.assertEqual({k: first[k] for k in ("date", "run", "attempt", "workflow", "sha", "fixture", "scene", "pixels")},
                         {"date": "2026-11-19T02:00:00Z", "run": "7", "attempt": 1, "workflow": "nightly",
                          "sha": "abc", "fixture": "buttons", "scene": "real_ok_down", "pixels": 412})

    def test_grows_on_each_run_even_without_events(self):
        record(self.log, "1", ["buttons"], [], day(2))
        record(self.log, "2", ["buttons"], [ev("buttons")], day(1))
        record(self.log, "3", [], [], NOW, workflow="gate")
        self.assertEqual(len(gi.read_log(self.log)), 4)

    def test_does_not_record_the_same_run_twice(self):
        self.assertTrue(record(self.log, "1", ["buttons"], [ev("buttons")], NOW))
        self.assertFalse(record(self.log, "1", ["buttons"], [ev("buttons")], NOW))
        self.assertEqual(len(gi.read_log(self.log)), 2)
        # A second attempt of the same run is another run.
        self.assertTrue(gi.append(self.log, gi.make_lines(["buttons"], [], "1", 2, "nightly", "", NOW), NOW))

    def test_drops_old_lines_and_skips_broken_ones(self):
        record(self.log, "old", ["buttons"], [ev("buttons")], day(400))
        with open(self.log, "a") as f:
            f.write("not json\n")
        record(self.log, "new", ["buttons"], [], NOW)
        self.assertEqual([e["run"] for e in gi.read_log(self.log)], ["new"])

    def test_record_command_reads_the_parity_log_and_exports(self):
        parity = pathlib.Path(self.dir.name) / "out-parity.log"
        parity.write_text(PARITY_LOG)
        export = pathlib.Path(self.dir.name) / "out" / "golden_instability.jsonl"
        with contextlib.redirect_stdout(io.StringIO()) as out:
            self.assertEqual(gi.main(["record", "--parity-log", str(parity), "--run", "9", "--attempt", "2",
                                      "--workflow", "gate", "--sha", "f00", "--log", str(self.log),
                                      "--export", str(export)]), 0)
        self.assertIn("5 unstable or drifting goldens", out.getvalue())
        self.assertEqual(export.read_text(), self.log.read_text())
        self.assertEqual({e["attempt"] for e in gi.read_log(self.log)}, {2})

    def test_record_command_fails_without_a_parity_log(self):
        with contextlib.redirect_stderr(io.StringIO()):
            self.assertEqual(gi.main(["record", "--parity-log", str(pathlib.Path(self.dir.name) / "none"),
                                      "--run", "1", "--workflow", "nightly", "--log", str(self.log)]), 1)
        self.assertFalse(self.log.exists())

    def test_default_log_is_in_the_golden_cache(self):
        with mock.patch.dict(os.environ, {"RUWEL_GOLDEN_CACHE": "/x/goldens"}, clear=False):
            os.environ.pop("RUWEL_INSTABILITY_LOG", None)
            self.assertEqual(gi.default_log(), pathlib.Path("/x/goldens/instability.jsonl"))
        with mock.patch.dict(os.environ, {"RUWEL_INSTABILITY_LOG": "/y/log.jsonl"}):
            self.assertEqual(gi.default_log(), pathlib.Path("/y/log.jsonl"))


class HistoryTest(unittest.TestCase):
    def setUp(self):
        self.dir = tempfile.TemporaryDirectory()
        self.log = pathlib.Path(self.dir.name) / "instability.jsonl"
        # buttons: unstable in 2 of 4 earlier runs. links: unstable once, long ago (outside 30 days)
        # and once in the window. checkboxes: never unstable before.
        record(self.log, "1", ["buttons", "checkboxes", "links"], [ev("buttons", pixels=5), ev("links")], day(40))
        record(self.log, "2", ["buttons", "checkboxes", "links"], [ev("buttons", pixels=900), ev("buttons", "b", 3)], day(4))
        record(self.log, "3", ["buttons", "checkboxes", "links"], [ev("links")], day(3))
        record(self.log, "4", ["buttons"], [ev("buttons", pixels=None, kind="drift")], day(2))
        record(self.log, "5", [], [], day(1), workflow="gate")
        record(self.log, "6", ["buttons", "checkboxes", "links"],
               [ev("buttons", pixels=12), ev("checkboxes", pixels=40, kind="drift"), ev("links", pixels=7)], NOW)
        self.entries = gi.read_log(self.log)

    def tearDown(self):
        self.dir.cleanup()

    def test_counts_runs_that_captured_each_fixture(self):
        h = gi.history(self.entries, NOW)
        self.assertEqual(h["buttons"], {"runs": 4, "unstable_runs": 3, "events": 4, "max_pixels": 900,
                                        "last": "2026-11-19T02:00:00Z"})
        self.assertEqual((h["checkboxes"]["runs"], h["checkboxes"]["unstable_runs"]), (3, 1))
        self.assertEqual((h["links"]["runs"], h["links"]["unstable_runs"]), (3, 2))
        earlier = gi.history(self.entries, NOW, exclude=("6", 1))
        self.assertEqual((earlier["buttons"]["runs"], earlier["buttons"]["unstable_runs"]), (3, 2))
        self.assertEqual(earlier["checkboxes"]["unstable_runs"], 0)

    def test_separates_often_unstable_fixtures_from_new_failures(self):
        split = gi.classify(self.entries, ("6", 1), NOW)
        self.assertEqual([fx for fx, _, _ in split["often"]], ["buttons"])
        self.assertEqual([fx for fx, _, _ in split["before"]], ["links"])
        self.assertEqual([fx for fx, _, _ in split["new"]], ["checkboxes"])

    def test_summary_shows_the_split_and_the_recent_rates(self):
        text = "\n".join(gi.summary(self.entries, ("6", 1), NOW))
        often, new = text.index("**Often unstable"), text.index("**New:")
        self.assertLess(new, often)
        self.assertIn("- `checkboxes` (unstable in 0 of 2 earlier runs): `normal` drift from the cache, 40 px", text)
        self.assertIn("- `buttons` (unstable in 2 of 3 earlier runs): `normal` unstable, 12 px", text)
        self.assertIn("| `buttons` | 3 | 4 | 900 px | 2026-11-19 |", text)
        self.assertNotIn("not in the instability log", text)

    def test_summary_of_a_clean_run(self):
        text = "\n".join(gi.summary(self.entries, ("5", 1), NOW))
        self.assertIn("No unstable or drifting golden in this run.", text)
        self.assertIn("| `buttons` |", text)

    def test_summary_says_when_the_run_was_not_recorded(self):
        self.assertIn("This run is not in the instability log.", "\n".join(gi.summary(self.entries, ("99", 1), NOW)))

    def test_report_lines(self):
        self.assertEqual(gi.report_lines(self.entries, NOW, ["checkboxes", "nothing"]), [
            "  checkboxes: unstable in 1 of 3 runs, largest difference 40 px",
            "  nothing: not captured on screen in the last 30 days"])
        self.assertEqual(len(gi.report_lines(self.entries, NOW)), 3)

    def test_report_diff_shows_the_rates(self):
        import report_diff
        base = {"tree": [{"fixture": "checkboxes", "key": "box", "ok": True, "issues": []}]}
        head = {"tree": [{"fixture": "checkboxes", "key": "box", "ok": False, "issues": ["bounds"]}]}
        b, h = pathlib.Path(self.dir.name, "b.json"), pathlib.Path(self.dir.name, "h.json")
        b.write_text(json.dumps(base))
        h.write_text(json.dumps(head))
        # report_diff uses the current time, so move the log's dates to now.
        shifted = pathlib.Path(self.dir.name, "now.jsonl")
        shift = datetime.datetime.now(datetime.timezone.utc) - NOW
        shifted.write_text("".join(json.dumps(dict(e, date=gi.stamp(gi.parse_date(e["date"]) + shift))) + "\n"
                                   for e in self.entries))
        with contextlib.redirect_stdout(io.StringIO()) as out:
            report_diff.main([str(b), str(h), "--no-fail", "--instability-log", str(shifted)])
        text = out.getvalue()
        self.assertIn("## Golden instability in the last 30 days", text)
        self.assertIn("  buttons: unstable in 3 of 4 runs, largest difference 900 px", text)
        self.assertIn("Fixtures with a new failure:\n  checkboxes: unstable in 1 of 3 runs", text)
        with contextlib.redirect_stdout(io.StringIO()) as out:
            report_diff.main([str(b), str(h), "--no-fail", "--instability-log", str(pathlib.Path(self.dir.name, "none"))])
        self.assertNotIn("Golden instability", out.getvalue())

    def test_tool_is_executable(self):
        self.assertTrue((ROOT / "tools/golden_instability.py").stat().st_mode & 0o111)


if __name__ == "__main__":
    unittest.main()

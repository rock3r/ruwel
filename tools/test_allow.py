"""Tests for allow.py. Run: python3 -m unittest discover -s tools"""
import contextlib
import io
import json
import re
import pathlib
import shutil
import stat
import sys
import tempfile
import unittest
from unittest import mock

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import allow  # noqa: E402
import report_diff  # noqa: E402

REPO = pathlib.Path(__file__).resolve().parent.parent

# The tests' files of allowed differences: shared.json, and the file of fixture "x", which holds
# the entry of control "old". make_report's failing control b_blue is in fixture "buttons", which
# has no file yet.
SHARED = "parity/allowed/shared.json"
OLD = "parity/allowed/x.json"
BUTTONS = "parity/allowed/buttons.json"
SHARED_TEXT = '{\n  "version": 1,\n  "entries": [],\n  "shims": []\n}\n'

DIFFERENCES = """{
  "$comment": "test",
  "version": 1,
  "entries": [
    {
      "id": "old-pixel",
      "check": "pixels",
      "target": {
        "component": "old",
        "scene": "normal",
        "field": "chrome_ratio"
      },
      "allow": {
        "max": 0.03
      },
      "reason": "Existing.",
      "owner": "#1"
    }
  ],
  "shims": []
}
"""

ONE_LINE_DIFFERENCES = """{
  "version": 1,
  "entries": [
    {"id": "old-pixel", "check": "pixels", "target": {"component": "old", "scene": "normal", "field": "chrome_ratio"}, "allow": {"max": 0.03}, "reason": "Existing.", "owner": "#1"}
  ],
  "shims": []
}
"""

LINT = """{
  "$comment": "test",
  "version": 1,
  "entries": [
    {
      "id": "old-lint",
      "scope": "fixture",
      "rule": "clip",
      "target": {
        "fixture": "icons",
        "scene": "*",
        "key": "old_icon"
      },
      "allow": {
        "max_overflow_pt": 2.0
      },
      "reason": "Existing.",
      "owner": "#1"
    }
  ]
}
"""

REASON = "Ruwel draws the border one pixel wider than Jewel does."


def control(key, **values):
    c = {"key": key, "ok": False, "rule": "chrome_and_text", "allowed": []}
    c.update(values)
    return c


def lint_item(fixture, scene, rule, key, overflow=1.0, ok=False):
    return {"fixture": fixture, "scene": scene, "rule": rule, "key": key, "path": f"#0/{key}",
            "overflow_pt": overflow, "ok": ok, "issues": [] if ok else ["x"], "allowed": []}


def make_report(kind="on_screen", visual=None, lint=None, allowed_differences=None, allowed_lint=None, time="2026-11-19T10:00:00Z"):
    return {
        "provenance": {"jewel_screen": {"kind": kind, "time": time}, "rune": {"display": {"scale": 2.0}}},
        "budgets": {"chrome_budget": 0.02, "text_mean_budget": 12.0, "text_ink_tol": 4.0, "image_mean_budget": 1.0},
        "visual": visual if visual is not None else [
            {"fixture": "buttons", "scene": "hovered", "controls": [
                control("b_blue", chrome_ratio=0.0362, text_mean_delta=1.0),
                control("b_ok", ok=True, chrome_ratio=0.001, text_mean_delta=1.0)]}],
        "lint": lint if lint is not None else [],
        "allowed_differences": allowed_differences or [],
        "allowed_lint": allowed_lint or [],
    }


def in_x(**values):
    """A report where b_blue fails in fixture "x", whose file already exists."""
    return make_report(visual=[{"fixture": "x", "scene": "hovered", "controls": [
        control("b_blue", chrome_ratio=0.0362, text_mean_delta=1.0, **values)]}])


class AllowTest(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.root = pathlib.Path(self.tmp.name) / "root"
        (self.root / "parity").mkdir(parents=True)
        self.write_files(DIFFERENCES, LINT)
        self.n = 0

    def tearDown(self):
        self.tmp.cleanup()

    def write_files(self, differences, lint):
        (self.root / "parity/allowed").mkdir(exist_ok=True)
        (self.root / SHARED).write_text(SHARED_TEXT)
        (self.root / OLD).write_text(differences)
        (self.root / allow.LINT).write_text(lint)

    def read(self, name):
        return (self.root / name).read_text()

    def entries(self, name):
        return json.loads(self.read(name))["entries"]

    def report_file(self, report):
        self.n += 1
        path = pathlib.Path(self.tmp.name) / f"report{self.n}.json"
        path.write_text(json.dumps(report))
        return str(path)

    def run_tool(self, *argv, fetch=None):
        out = io.StringIO()
        err = io.StringIO()
        code = 0
        with contextlib.redirect_stderr(err):
            try:
                code = allow.main(["--root", str(self.root), *argv], fetch=fetch or open_issue, out=out)
            except SystemExit as e:
                code = e.code
        return code, out.getvalue(), err.getvalue()

    def snapshot(self):
        """Every file of allowed differences and the lint file, by name."""
        files = sorted((self.root / "parity/allowed").glob("*.json")) + [self.root / allow.LINT]
        return {f.name: f.read_text() for f in files}


def open_issue(path):
    return {"state": "open", "title": "x"}


class ListTest(AllowTest):
    def test_lists_uncovered_pixel_and_lint_failures_and_writes_nothing(self):
        before = self.snapshot()
        r = make_report(lint=[lint_item("icons", "normal", "escape", "new_icon", 3.0)])
        code, out, _ = self.run_tool(self.report_file(r))
        self.assertEqual(code, 0)
        self.assertIn("pixels b_blue / hovered chrome_ratio", out)
        self.assertIn("lint icons escape new_icon in normal", out)
        self.assertNotIn("b_ok", out)
        self.assertEqual(self.snapshot(), before)

    def test_covered_checks_are_not_listed(self):
        r = make_report(visual=[{"fixture": "x", "scene": "normal", "controls": [control("old", chrome_ratio=0.025)]}],
                        lint=[lint_item("icons", "scene_a", "clip", "old_icon", 1.5)])
        code, out, _ = self.run_tool(self.report_file(r))
        self.assertIn("## Failing checks without an entry\n  None.", out)
        self.assertIn("## Entries whose limit the check exceeds (insufficient)\n  None.", out)

    def test_insufficient_entries_of_other_kinds_are_listed(self):
        r = make_report(allowed_differences=[{"id": "tree-x", "check": "tree", "owner": "#9",
                                              "status": "insufficient: the check fails even with this entry"}])
        _, out, _ = self.run_tool(self.report_file(r))
        self.assertIn("tree-x (tree, owner #9): insufficient", out)

    def test_exceeded_entry_is_listed_with_its_raise(self):
        r = make_report(visual=[{"fixture": "x", "scene": "normal", "controls": [control("old", chrome_ratio=0.04)]}])
        _, out, _ = self.run_tool(self.report_file(r))
        self.assertIn("old-pixel: old normal chrome_ratio measures 0.04, limit 0.03; --raise would set 0.044", out)


class GuardTest(AllowTest):
    def propose(self, *extra, report=None):
        return self.run_tool(self.report_file(report or make_report()), *extra)

    def test_no_write_without_reason(self):
        before = self.snapshot()
        code, out, err = self.propose("--owner", "#7", "--write")
        self.assertEqual(code, 2)
        self.assertIn("--reason is required", err)
        self.assertEqual(self.snapshot(), before)

    def test_no_write_without_owner(self):
        before = self.snapshot()
        code, _, err = self.propose("--reason", REASON, "--write")
        self.assertEqual(code, 2)
        self.assertIn("--owner is required", err)
        self.assertEqual(self.snapshot(), before)

    def test_no_proposal_without_both(self):
        code, out, err = self.propose("--owner", "#7")
        self.assertEqual(code, 2)
        self.assertNotIn("+++", out)

    def test_closed_owner_is_refused(self):
        before = self.snapshot()
        code, _, err = self.run_tool(self.report_file(make_report()), "--owner", "#7", "--reason", REASON, "--write",
                                     fetch=lambda p: {"state": "closed"})
        self.assertEqual(code, 2)
        self.assertIn("closed issue", err)
        self.assertEqual(self.snapshot(), before)

    def test_missing_owner_issue_is_refused(self):
        code, _, err = self.run_tool(self.report_file(make_report()), "--owner", "#7", "--reason", REASON,
                                     fetch=lambda p: None)
        self.assertEqual(code, 2)
        self.assertIn("does not exist", err)

    def test_owner_format_is_checked(self):
        code, _, err = self.propose("--owner", "seven", "--reason", REASON)
        self.assertEqual(code, 2)
        self.assertIn("issue reference", err)

    def test_owner_lookup_asks_github_for_the_issue(self):
        asked = []
        self.run_tool(self.report_file(make_report()), "--owner", "other/repo#12", "--reason", REASON,
                      fetch=lambda p: asked.append(p) or {"state": "open"})
        self.assertEqual(asked, ["repos/other/repo/issues/12"])

    def test_offline_skips_only_the_lookup_and_says_so(self):
        def fail(path):
            raise AssertionError("must not ask GitHub")
        code, out, _ = self.run_tool(self.report_file(make_report()), "--owner", "#7", "--reason", REASON, "--offline",
                                     fetch=fail)
        self.assertEqual(code, 0)
        self.assertIn("NOT checked (--offline)", out)
        # The other guards still apply offline.
        code, _, err = self.run_tool(self.report_file(make_report()), "--owner", "#7", "--offline")
        self.assertEqual(code, 2)
        self.assertIn("--reason is required", err)

    def test_a_network_failure_is_not_a_pass(self):
        def broken(path):
            raise OSError("no network")
        before = self.snapshot()
        code, _, err = self.run_tool(self.report_file(make_report()), "--owner", "#7", "--reason", REASON, "--write",
                                     fetch=broken)
        self.assertEqual(code, 2)
        self.assertIn("--offline", err)
        self.assertEqual(self.snapshot(), before)

    def test_a_run_id_is_not_a_reason(self):
        for bad in ("gate run 44452824612", "44452824612", "run 123 report", "  "):
            code, _, err = self.propose("--owner", "#7", "--reason", bad)
            self.assertEqual(code, 2, bad)

    def test_reason_must_be_one_line(self):
        code, _, err = self.propose("--owner", "#7", "--reason", REASON + "\nSecond line here now.")
        self.assertEqual(code, 2)
        self.assertIn("one line", err)

    def test_run_id_goes_into_the_reason_as_provenance(self):
        report = make_report()
        with mock.patch.object(report_diff, "download_run", lambda run, dest: pathlib.Path(self.report_file(report))):
            code, out, _ = self.run_tool("--run", "4242", "--owner", "#7", "--reason", REASON, "--write")
        self.assertEqual(code, 0, out)
        entry = json.loads(self.read(BUTTONS))["entries"][-1]
        self.assertTrue(entry["reason"].startswith(REASON + " "))
        self.assertIn("in gate run 4242", entry["reason"])
        self.assertIn("on screen at 2x", entry["reason"])
        self.assertIn("chrome_ratio 0.0362", entry["reason"])
        self.assertEqual(entry["owner"], "#7")

    def test_a_report_path_records_when_it_was_made(self):
        self.propose("--owner", "#7", "--reason", REASON, "--write")
        entry = json.loads(self.read(BUTTONS))["entries"][-1]
        self.assertIn("in a report made 2026-11-19T10:00:00Z", entry["reason"])


class LimitTest(AllowTest):
    def test_limit_is_the_measured_value_times_the_factor(self):
        self.run_tool(self.report_file(make_report()), "--owner", "#7", "--reason", REASON, "--write")
        entry = json.loads(self.read(BUTTONS))["entries"][-1]
        self.assertEqual(entry["id"], "b-blue-hovered-chrome-ratio")
        self.assertEqual(entry["check"], "pixels")
        self.assertEqual(entry["target"], {"component": "b_blue", "scene": "hovered", "field": "chrome_ratio"})
        self.assertEqual(entry["allow"], {"max": 0.0399})

    def test_the_factor_keeps_the_entry_out_of_the_loose_rule(self):
        # The comparator fails an entry whose measured value is under 80% of its limit.
        self.assertGreater(allow.LIMIT_FACTOR, 1.0)
        self.assertLess(allow.LIMIT_FACTOR, 1.25)
        for measured in (0.0211, 0.0362, 1.86, 4.133, 11.169, 87.0, 150.0):
            limit = allow.pixel_limit(measured)
            self.assertGreaterEqual(limit, measured * allow.LIMIT_FACTOR - 1e-12)
            self.assertGreaterEqual(measured, limit * 0.8, measured)

    def test_lint_limit_allows_for_the_report_rounding(self):
        for reported in (0.01, 0.5, 2.0, 24.5):
            self.assertGreaterEqual(allow.lint_limit(reported), reported + 0.005 - 1e-12)

    def test_two_reports_use_the_larger_value(self):
        a = make_report(visual=[{"fixture": "f", "scene": "s", "controls": [control("c", chrome_ratio=0.05)]}])
        b = make_report(visual=[{"fixture": "f", "scene": "s", "controls": [control("c", chrome_ratio=0.0562)]}])
        self.run_tool(self.report_file(a), self.report_file(b), "--owner", "#7", "--reason", REASON, "--write")
        entry = self.entries("parity/allowed/f.json")[-1]
        self.assertEqual(entry["allow"], {"max": 0.0619})

    def test_lint_entry_has_a_limit_from_the_measured_overflow(self):
        r = make_report(lint=[lint_item("icons", "normal", "escape", "new_icon", 2.0)])
        self.run_tool(self.report_file(r), "--owner", "#7", "--reason", REASON, "--write")
        entry = json.loads(self.read(allow.LINT))["entries"][-1]
        self.assertEqual(entry["scope"], "fixture")
        self.assertEqual(entry["rule"], "escape")
        self.assertEqual(entry["target"], {"fixture": "icons", "scene": "normal", "key": "new_icon"})
        self.assertEqual(entry["allow"], {"max_overflow_pt": 2.2})

    def test_a_boolean_rule_has_no_limit(self):
        r = make_report(lint=[lint_item("icons", "normal", "a11y-unnamed-control", "k", 0.0)])
        self.run_tool(self.report_file(r), "--owner", "#7", "--reason", REASON, "--write")
        entry = json.loads(self.read(allow.LINT))["entries"][-1]
        self.assertEqual(entry["allow"], {})

    def test_the_boolean_rules_match_the_linter(self):
        source = (REPO / "rune-intui/src/ruwel/layout_lint.rs").read_text()
        rules = re.search(r"pub const BOOLEAN_RULES: &\[&str\] = &\[(.*?)\];", source, re.S)[1]
        # Only tests run the accessibility check, never the parity run, so its rules are in no report that allow.py reads.
        accessibility = {"low-text-contrast", "unnamed-control", "unnamed-image", "label-in-name-mismatch",
                         "pressable-group", "focus-trap", "unreachable-control"}
        self.assertEqual(allow.BOOLEAN_RULES | accessibility, set(re.findall(r'"([^"]+)"', rules)))


class RaiseTest(AllowTest):
    def exceeded(self):
        return self.report_file(make_report(
            visual=[{"fixture": "x", "scene": "normal", "controls": [control("old", chrome_ratio=0.04)]}]))

    def test_an_existing_limit_is_not_raised_without_the_flag(self):
        before = self.snapshot()
        code, out, _ = self.run_tool(self.exceeded(), "--owner", "#7", "--reason", REASON, "--write")
        self.assertEqual(code, 1)
        self.assertIn("Not raised (needs --raise): old-pixel", out)
        self.assertEqual(self.snapshot(), before)

    def test_with_the_flag_it_raises_and_prints_old_and_new(self):
        code, out, _ = self.run_tool(self.exceeded(), "--owner", "#7", "--reason", REASON, "--raise", "--write")
        self.assertEqual(code, 0)
        self.assertIn("old-pixel: max 0.03 -> 0.044 (measured 0.04)", out)
        entries = self.entries(OLD)
        self.assertEqual(len(entries), 1)
        self.assertEqual(entries[0]["allow"]["max"], 0.044)
        # Only the number changed, in the file that holds the entry.
        self.assertEqual(self.read(OLD), DIFFERENCES.replace('"max": 0.03', '"max": 0.044'))
        self.assertEqual(self.read(SHARED), SHARED_TEXT)

    def test_a_lint_limit_is_raised_with_the_flag(self):
        r = make_report(lint=[lint_item("icons", "a", "clip", "old_icon", 3.0)])
        code, out, _ = self.run_tool(self.report_file(r), "--owner", "#7", "--reason", REASON, "--raise", "--write")
        self.assertEqual(code, 0)
        self.assertIn("old-lint: max 2.0 -> 3.3 (measured 3)", out)
        self.assertEqual(self.read(allow.LINT), LINT.replace('"max_overflow_pt": 2.0', '"max_overflow_pt": 3.3'))

    def test_new_entries_and_raises_go_together_without_touching_others(self):
        report = make_report(visual=[{"fixture": "x", "scene": "normal", "controls": [
            control("old", chrome_ratio=0.04), control("fresh", chrome_ratio=0.05)]}])
        self.run_tool(self.report_file(report), "--owner", "#7", "--reason", REASON, "--raise", "--write")
        entries = self.entries(OLD)
        self.assertEqual([e["id"] for e in entries], ["old-pixel", "fresh-normal-chrome-ratio"])
        self.assertEqual(entries[0]["allow"]["max"], 0.044)
        self.assertEqual(entries[0]["reason"], "Existing.")


class WriteTest(AllowTest):
    def test_the_diff_adds_only_the_new_entry_and_writes_nothing_without_write(self):
        before = self.snapshot()
        code, out, _ = self.run_tool(self.report_file(make_report()), "--owner", "#7", "--reason", REASON)
        self.assertEqual(code, 0)
        self.assertEqual(self.snapshot(), before)
        self.assertIn("--- /dev/null\n+++ b/parity/allowed/buttons.json", out)
        self.assertIn("Nothing written. Add --write to apply.", out)
        removed = [l for l in out.splitlines() if l.startswith("-") and not l.startswith("---")]
        self.assertEqual(removed, [])

    def test_write_keeps_the_old_text_and_the_file_style(self):
        self.run_tool(self.report_file(in_x()), "--owner", "#7", "--reason", REASON, "--write")
        text = self.read(OLD)
        old_end = DIFFERENCES.index("    }\n  ],")
        self.assertTrue(text.startswith(DIFFERENCES[:old_end + len("    }")]))
        self.assertTrue(text.endswith('  ],\n  "shims": []\n}\n'))
        self.assertIn('    },\n    {\n      "id": "b-blue-hovered-chrome-ratio",\n      "check": "pixels",', text)
        json.loads(text)

    def test_a_file_with_one_line_entries_gets_a_one_line_entry(self):
        self.write_files(ONE_LINE_DIFFERENCES, LINT)
        self.run_tool(self.report_file(in_x()), "--owner", "#7", "--reason", REASON, "--write")
        text = self.read(OLD)
        lines = text.splitlines()
        self.assertTrue(lines[3].endswith("},"), lines[3])
        self.assertTrue(lines[4].startswith('    {"id": "b-blue-hovered-chrome-ratio", "check": "pixels"'), lines[4])
        self.assertEqual(json.loads(text)["entries"][-1]["id"], "b-blue-hovered-chrome-ratio")

    def test_a_clean_report_changes_nothing(self):
        r = make_report(visual=[{"fixture": "f", "scene": "s", "controls": [control("c", ok=True, chrome_ratio=0.001)]}])
        before = self.snapshot()
        code, out, _ = self.run_tool(self.report_file(r), "--owner", "#7", "--reason", REASON, "--write")
        self.assertEqual(code, 0)
        self.assertIn("Nothing to propose.", out)
        self.assertEqual(self.snapshot(), before)

    def test_ids_stay_unique(self):
        self.write_files(DIFFERENCES.replace("old-pixel", "b-blue-hovered-chrome-ratio"), LINT)
        self.run_tool(self.report_file(in_x()), "--owner", "#7", "--reason", REASON, "--write")
        ids = [e["id"] for e in self.entries(OLD)]
        self.assertEqual(ids, ["b-blue-hovered-chrome-ratio", "b-blue-hovered-chrome-ratio-2"])

    def test_ids_stay_unique_across_files(self):
        # The id is taken in fixture x's file; the new entry goes into buttons.json.
        self.write_files(DIFFERENCES.replace("old-pixel", "b-blue-hovered-chrome-ratio"), LINT)
        self.run_tool(self.report_file(make_report()), "--owner", "#7", "--reason", REASON, "--write")
        self.assertEqual([e["id"] for e in self.entries(BUTTONS)], ["b-blue-hovered-chrome-ratio-2"])

    def test_a_new_entry_goes_into_its_fixtures_new_file(self):
        before = self.snapshot()
        code, out, _ = self.run_tool(self.report_file(make_report()), "--owner", "#7", "--reason", REASON, "--write")
        self.assertEqual(code, 0, out)
        text = self.read(BUTTONS)
        data = json.loads(text)
        self.assertEqual(data["version"], 1)
        self.assertIn("buttons fixture", data["$comment"])
        self.assertEqual([e["id"] for e in data["entries"]], ["b-blue-hovered-chrome-ratio"])
        self.assertIn('  "entries": [\n    {\n      "id": "b-blue-hovered-chrome-ratio",', text)
        self.assertTrue(text.endswith("    }\n  ]\n}\n"), text)
        # The other files are as they were.
        after = self.snapshot()
        del after["buttons.json"]
        self.assertEqual(after, before)

    def test_a_control_without_one_fixture_is_refused(self):
        before = self.snapshot()
        for fixtures in (["a", "b"], [""]):
            r = make_report(visual=[{"fixture": f, "scene": "s", "controls": [control("c", chrome_ratio=0.05)]} for f in fixtures])
            code, out, _ = self.run_tool(self.report_file(r), "--owner", "#7", "--reason", REASON, "--write")
            self.assertEqual(code, 1, fixtures)
            self.assertIn("cannot tell whose file of allowed differences takes the entry", out)
            self.assertEqual(self.snapshot(), before)

    def test_without_shared_json_nothing_is_read(self):
        (self.root / SHARED).unlink()
        code, _, err = self.run_tool(self.report_file(make_report()))
        self.assertEqual(code, 2)
        self.assertIn("parity/allowed/shared.json is missing", err)

    def test_the_real_files_take_new_entries_in_their_style(self):
        # Copies of the repository's own files: the result parses and the old text stays.
        shutil.rmtree(self.root / "parity/allowed")
        shutil.copytree(REPO / "parity/allowed", self.root / "parity/allowed")
        shutil.copy(REPO / allow.LINT, self.root / allow.LINT)
        names = ("parity/allowed/icons.json", allow.LINT)
        before = [self.read(name) for name in names]
        r = make_report(visual=[{"fixture": "icons", "scene": "s", "controls": [control("zz_new", chrome_ratio=0.5)]}],
                        lint=[lint_item("icons", "n", "escape", "zz_icon", 2.0)])
        code, out, _ = self.run_tool(self.report_file(r), "--owner", "#7", "--reason", REASON, "--write")
        self.assertEqual(code, 0, out)
        for old, name in zip(before, names):
            new = self.read(name)
            data = json.loads(new)
            self.assertEqual(data["entries"][:-1], json.loads(old)["entries"])
            self.assertEqual(data["entries"][-1]["owner"], "#7")
            self.assertTrue(new.startswith(old[:old.rindex("}\n  ]") + 1]))


class HeadlessTest(AllowTest):
    def test_a_headless_pixel_check_is_refused_with_a_message(self):
        before = self.snapshot()
        r = make_report(kind="headless")
        code, out, _ = self.run_tool(self.report_file(r), "--owner", "#7", "--reason", REASON, "--write")
        self.assertEqual(code, 1)
        self.assertIn("headless frame", out)
        self.assertIn("on-screen", out)
        self.assertEqual(self.snapshot(), before)

    def test_a_headless_frame_of_an_on_screen_report_is_refused(self):
        before = self.snapshot()
        r = make_report(visual=[{"fixture": "buttons", "scene": "hovered", "golden": "headless",
                                 "controls": [control("b_blue", chrome_ratio=0.03)]}])
        code, out, _ = self.run_tool(self.report_file(r), "--owner", "#7", "--reason", REASON, "--write")
        self.assertEqual(code, 1)
        self.assertIn("headless frame", out)
        self.assertEqual(self.snapshot(), before)

    def test_a_jewel_internal_key_is_refused_and_nothing_is_written(self):
        before = self.snapshot()
        for key in ("Jewel.ComboBox.Popup", "SpeedSearchArea.Input"):
            r = make_report(visual=[{"fixture": "combo_boxes", "scene": "open",
                                     "controls": [control(key, chrome_ratio=0.05, text_mean_delta=1.0)]}])
            code, out, _ = self.run_tool(self.report_file(r), "--owner", "#7", "--reason", REASON, "--write")
            self.assertEqual(code, 1, key)
            self.assertIn("Jewel-internal key", out)
            self.assertEqual(self.snapshot(), before)

    def test_the_internal_keys_match_the_comparator(self):
        rs = (pathlib.Path(__file__).resolve().parent.parent / "rune-intui/parity/src/bin/parity/allowed.rs").read_text()
        self.assertIn(f'const JEWEL_INTERNAL: &str = "{allow.JEWEL_INTERNAL_PREFIX}";', rs)
        keys = re.search(r"const JEWEL_INTERNAL_KEYS: \[&str; \d+\] = \[(.*?)\];", rs).group(1)
        self.assertEqual(tuple(re.findall(r'"([^"]+)"', keys)), allow.JEWEL_INTERNAL_KEYS)

    def test_a_missing_kind_is_not_on_screen(self):
        r = make_report()
        del r["provenance"]
        code, out, _ = self.run_tool(self.report_file(r), "--owner", "#7", "--reason", REASON, "--write")
        self.assertEqual(code, 1)
        self.assertIn("Refused", out)

    def test_lint_is_proposed_from_a_headless_run(self):
        r = make_report(kind="headless", lint=[lint_item("icons", "normal", "escape", "new_icon", 2.0)])
        code, out, _ = self.run_tool(self.report_file(r), "--owner", "#7", "--reason", REASON, "--write")
        self.assertEqual(code, 1)  # the pixel check was refused
        entries = json.loads(self.read(allow.LINT))["entries"]
        self.assertEqual(entries[-1]["target"]["key"], "new_icon")
        self.assertEqual(len(self.entries(OLD)), 1)
        self.assertFalse((self.root / BUTTONS).exists())

    def test_an_on_screen_report_overrides_a_headless_one(self):
        headless = make_report(kind="headless")
        screen = make_report(visual=[{"fixture": "buttons", "scene": "hovered", "controls": [
            control("b_blue", chrome_ratio=0.03)]}])
        code, _, _ = self.run_tool(self.report_file(headless), self.report_file(screen),
                                   "--owner", "#7", "--reason", REASON, "--write")
        self.assertEqual(code, 0)
        entry = json.loads(self.read(BUTTONS))["entries"][-1]
        self.assertEqual(entry["allow"], {"max": 0.033})


class MergeTest(AllowTest):
    def hits(self, scenes, extra_scenes=()):
        items = [lint_item("icons", s, "escape", "wide_icon", 2.0) for s in scenes]
        items += [{"fixture": "icons", "scene": s, "ok": True, "issues": [], "allowed": []} for s in extra_scenes]
        return make_report(lint=items, visual=[])

    def lint_entries(self):
        return json.loads(self.read(allow.LINT))["entries"][1:]

    def test_scenes_become_one_entry_with_a_prefix_pattern(self):
        r = self.hits(["real_a", "real_b"], extra_scenes=["normal"])
        self.run_tool(self.report_file(r), "--owner", "#7", "--reason", REASON, "--write")
        entries = self.lint_entries()
        self.assertEqual(len(entries), 1)
        self.assertEqual(entries[0]["target"]["scene"], "real_*")

    def test_all_scenes_of_the_fixture_become_a_star(self):
        r = self.hits(["normal", "hovered"])
        self.run_tool(self.report_file(r), "--owner", "#7", "--reason", REASON, "--write")
        self.assertEqual(self.lint_entries()[0]["target"]["scene"], "*")

    def test_a_pattern_that_would_cover_more_scenes_is_not_used(self):
        r = self.hits(["real_a", "real_c"], extra_scenes=["real_b"])
        self.run_tool(self.report_file(r), "--owner", "#7", "--reason", REASON, "--write")
        entries = self.lint_entries()
        self.assertEqual([e["target"]["scene"] for e in entries], ["real_a", "real_c"])
        self.assertEqual(len({e["id"] for e in entries}), 2)

    def test_the_limit_covers_the_largest_scene(self):
        items = [lint_item("icons", "real_a", "escape", "wide_icon", 2.0),
                 lint_item("icons", "real_b", "escape", "wide_icon", 4.0)]
        self.run_tool(self.report_file(make_report(lint=items, visual=[])), "--owner", "#7", "--reason", REASON, "--write")
        self.assertEqual(self.lint_entries()[0]["allow"], {"max_overflow_pt": 4.4})

    def test_pixel_entries_are_one_per_scene(self):
        r = make_report(visual=[{"fixture": "f", "scene": "a", "controls": [control("c", chrome_ratio=0.05)]},
                                {"fixture": "f", "scene": "b", "controls": [control("c", chrome_ratio=0.05)]}])
        self.run_tool(self.report_file(r), "--owner", "#7", "--reason", REASON, "--write")
        entries = self.entries("parity/allowed/f.json")
        self.assertEqual([e["target"]["scene"] for e in entries], ["a", "b"])


class ToolTest(unittest.TestCase):
    def test_script_is_executable_with_a_shebang(self):
        path = REPO / "tools" / "allow.py"
        self.assertTrue(path.read_text().startswith("#!/usr/bin/env python3\n"))
        self.assertTrue(path.stat().st_mode & stat.S_IXUSR)

    def test_ceil_sig(self):
        self.assertEqual(allow.ceil_sig(0.03982), 0.0399)
        self.assertEqual(allow.ceil_sig(4.1), 4.1)
        self.assertEqual(allow.ceil_sig(12.341), 12.4)
        self.assertEqual(allow.ceil_sig(165.0), 165.0)

    def test_glob_matches_like_the_linter(self):
        self.assertTrue(allow.glob("real_*", "real_a"))
        self.assertTrue(allow.glob("*", ""))
        self.assertFalse(allow.glob("real_*", "normal"))
        self.assertFalse(allow.glob("a.c", "abc"))


if __name__ == "__main__":
    unittest.main()

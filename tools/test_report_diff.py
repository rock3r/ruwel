"""Tests for report_diff.py. Run: python3 -m unittest discover -s tools"""
import contextlib
import io
import json
import pathlib
import sys
import tempfile
import unittest

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import report_diff  # noqa: E402


def control(key, ok=True, chrome=0.001, image=None):
    c = {"key": key, "ok": ok, "rule": "chrome_and_text", "chrome_ratio": chrome, "text_mean_delta": 1.0,
         "allowed": []}
    if image is not None:
        c.update(rule="image", image_mean_delta=image)
    return c


def report(tree_ok=True, chrome=0.001, extra_tree=False):
    r = {
        "tree": [{"fixture": "buttons", "key": "ok", "ok": tree_ok, "issues": [] if tree_ok else ["bounds"]},
                 {"fixture": "badges", "key": "new", "ok": True, "issues": []}],
        "visual": [{"fixture": "buttons", "scene": "normal", "controls": [control("ok", chrome < 0.02, chrome)]},
                   {"fixture": "icons", "scene": "normal", "controls": [control("add", True, 0, image=0.5)]}],
        "behaviour": [{"fixture": "buttons", "scenario": "click", "step": 1, "ok": True, "issues": []}],
        "lint": [], "tokens": [{"theme": "light", "check": "tokens", "ok": True, "issues": []}],
        "allowed_differences": [
            {"id": "icons-add", "ok": True, "owner": "#1", "check": "pixels", "allow": {"max": 1.0},
             "target": {"component": "add", "scene": "normal", "field": "image_mean_delta"}},
            {"id": "buttons-ok", "ok": True, "owner": "#2", "check": "pixels", "allow": {"max": 0.0012},
             "target": {"component": "ok", "scene": "normal", "field": "chrome_ratio"}},
            {"id": "tree-only", "ok": True, "owner": "#3", "check": "tree", "allow": {"rune": "x"},
             "target": {"component": "ok", "field": "role"}},
        ],
        "allowed_lint": [{"id": "lint-a", "owner": "#4", "ok": True, "status": "applied"}],
        "shims": [{"id": "shim-a", "constant": "K", "file": "a.rs", "ok": True, "status": "applied"}],
    }
    if extra_tree:
        r["tree"].append({"fixture": "badges", "key": "extra", "ok": False, "issues": ["role"]})
    return r


def diff(base, head):
    return report_diff.compare(report_diff.read_checks(base), report_diff.read_checks(head),
                               report_diff.THRESHOLDS)


class ReportDiffTest(unittest.TestCase):
    def test_same_report_has_no_difference(self):
        d = diff(report(), report())
        self.assertEqual([len(v) for v in d.values()], [0] * len(d))

    def test_status_changes(self):
        d = diff(report(), report(tree_ok=False, chrome=0.05))
        new = sorted(c.label() for c, _ in d["new_failures"])
        self.assertEqual(new, ["pixels normal / ok", "tree ok"])
        d = diff(report(tree_ok=False), report())
        self.assertEqual([c.label() for c, _ in d["fixed"]], ["tree ok"])

    def test_failure_missing_from_base_is_new(self):
        d = diff(report(), report(extra_tree=True))
        self.assertEqual([(c.label(), b) for c, b in d["new_failures"]], [("tree extra", None)])
        text = "\n".join(report_diff.render(report(), report(extra_tree=True), d, commits=lambda f: ["abc1234 Fix"]))
        self.assertIn("NEW     tree extra: fails, and BASE has no such check (role)", text)

    def test_removed_and_added_checks(self):
        d = diff(report(extra_tree=True), report())
        self.assertEqual([c.label() for c, _ in d["removed"]], ["tree extra"])
        d = diff(report(), report() | {"behaviour": []})
        self.assertEqual([c.label() for c, _ in d["removed"]], ["behaviour click step 1"])

    def test_value_moves_use_thresholds(self):
        small = diff(report(chrome=0.001), report(chrome=0.003))
        self.assertEqual(small["moves"], [])
        big = diff(report(chrome=0.001), report(chrome=0.012))
        self.assertEqual([(m[1], m[2], m[3]) for m in big["moves"]], [("chrome_ratio", 0.001, 0.012)])
        tight = report_diff.compare(report_diff.read_checks(report(chrome=0.001)),
                                    report_diff.read_checks(report(chrome=0.003)),
                                    {**report_diff.THRESHOLDS, "chrome_ratio": 0.001})
        self.assertEqual(len(tight["moves"]), 1)

    def test_loose_allowance_is_more_than_20_percent_under_its_limit(self):
        loose = report_diff.loose_allowances(report())
        # icons-add measures 0.5 of 1.0 (50% under). buttons-ok measures 0.001 of 0.0012 (17% under).
        self.assertEqual([x[0] for x in loose], ["icons-add"])
        self.assertEqual(loose[0][3:], (0.5, 1.0))

    def test_recent_commits_cover_the_fixture_files(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = pathlib.Path(tmp)
            (root / "rune-intui/parity/src/fixtures").mkdir(parents=True)
            (root / "jewel-oracle/src/main/kotlin/fixtures").mkdir(parents=True)
            (root / "scenarios/got_it").mkdir(parents=True)
            (root / "rune-intui/parity/src/fixtures/got_it.rs").write_text("a")
            (root / "jewel-oracle/src/main/kotlin/fixtures/GotItFixture.kt").write_text("a")
            (root / "scenarios/got_it/s.json").write_text("a")
            self.assertEqual(sorted(map(str, report_diff.fixture_paths("got_it", root))), [
                "jewel-oracle/src/main/kotlin/fixtures/GotItFixture.kt",
                "rune-intui/parity/src/fixtures/got_it.rs", "scenarios/got_it"])
            self.assertIsNone(report_diff.recent_commits("unknown", root=root))

    def test_command_line_exit_codes_and_output(self):
        with tempfile.TemporaryDirectory() as tmp:
            base, head = pathlib.Path(tmp, "base.json"), pathlib.Path(tmp, "head.json")
            base.write_text(json.dumps(report()))
            head.write_text(json.dumps(report(tree_ok=False)))
            out = io.StringIO()
            with contextlib.redirect_stdout(out):
                self.assertEqual(report_diff.main([str(base), str(head)]), 1)
                self.assertEqual(report_diff.main([str(base), str(head), "--no-fail"]), 0)
                self.assertEqual(report_diff.main([str(base), str(base)]), 0)
            self.assertIn("NEW     tree ok: was passing, now fails (bounds)", out.getvalue())
            with self.assertRaises(SystemExit) as e:
                report_diff.main([str(base)])
            self.assertEqual(e.exception.code, 2)

    def test_tree_checks_of_one_node_in_two_frames_stay_apart(self):
        def popup(first_ok, last_ok):
            r = report()
            r["tree"] += [{"fixture": "menus", "frame": "open", "key": "menu", "ok": first_ok, "issues": ["bounds"]},
                          {"fixture": "menus", "frame": "closing", "key": "menu", "ok": last_ok, "issues": []}]
            return r
        d = diff(popup(True, True), popup(False, True))
        self.assertEqual([c.label() for c, _ in d["new_failures"]], ["tree menu (frame open)"])
        self.assertEqual(len(report_diff.read_checks(popup(True, True))), len(report_diff.read_checks(report())) + 2)

    def test_records_with_the_same_identity_are_all_kept(self):
        r = report()
        r["tree"] += [{"fixture": "tips", "frame": "shown", "key": "tip", "ok": True, "issues": []},
                      {"fixture": "tips", "frame": "shown", "key": "tip", "ok": False, "issues": ["bounds"]}]
        checks = report_diff.read_checks(r)
        self.assertEqual(len(checks), report_diff.count_entries(r))
        d = diff(report(), r)
        self.assertEqual([c.label() for c, _ in d["new_failures"]], ["tree tip (frame shown) #2"])

    def test_every_record_of_a_report_is_one_check(self):
        r = report()
        self.assertEqual(len(report_diff.read_checks(r)), report_diff.count_entries(r))

    def test_stale_allowance_and_failing_shim_are_new_failures(self):
        head = report()
        head["allowed_differences"][0].update(ok=False, status="stale: measured 0.0, allowed up to 1.0")
        head["allowed_lint"][0].update(ok=False, status="stale: nothing matched")
        head["shims"][0].update(ok=False, status="value changed")
        d = diff(report(), head)
        self.assertEqual(sorted(c.label() for c, _ in d["new_failures"]),
                         ["allowance icons-add", "allowed_lint lint-a", "shim shim-a"])
        text = "\n".join(report_diff.render(report(), head, d, commits=lambda f: []))
        self.assertIn("shim shim-a: was passing, now fails (value changed)", text)
        with tempfile.TemporaryDirectory() as tmp:
            b, h = pathlib.Path(tmp, "b.json"), pathlib.Path(tmp, "h.json")
            b.write_text(json.dumps(report()))
            h.write_text(json.dumps(head))
            with contextlib.redirect_stdout(io.StringIO()):
                self.assertEqual(report_diff.main([str(b), str(h)]), 1)

    def test_unrecorded_shim_is_keyed_by_constant_and_file(self):
        head = report()
        head["shims"].append({"constant": "NEW_SHIM", "file": "b.rs", "ok": False, "status": "not recorded"})
        d = diff(report(), head)
        self.assertEqual([c.label() for c, _ in d["new_failures"]], ["shim NEW_SHIM in b.rs"])

    def test_a_null_fixture_is_a_printable_group(self):
        head = report()
        head["tree"].append({"fixture": None, "key": "fixtures", "ok": False, "issues": ["no fixtures"]})
        text = "\n".join(report_diff.render(report(), head, diff(report(), head), commits=lambda f: []))
        self.assertIn("(no fixture):", text)

    def test_lint_headroom_uses_the_allowance_rule_only(self):
        r = report()
        at = "buttons/normal #0/ok"
        r["lint"] = [{"fixture": "buttons", "scene": "normal", "path": "#0/ok", "rule": "clip", "ok": True,
                      "overflow_pt": 8.0, "allowed": ["lint-clip"], "issues": []},
                     {"fixture": "buttons", "scene": "normal", "path": "#0/ok", "rule": "control-overlap",
                      "ok": True, "overflow_pt": 1.0, "allowed": [], "issues": []}]
        r["allowed_lint"] = [{"id": "lint-clip", "owner": "#4", "ok": True, "status": "applied", "rule": "clip",
                              "at": [at], "allow": {"max_overflow_pt": 8.0}}]
        self.assertNotIn("lint-clip", [x[0] for x in report_diff.loose_allowances(r)])
        r["lint"][0]["overflow_pt"] = 1.0
        self.assertIn("lint-clip", [x[0] for x in report_diff.loose_allowances(r)])

    def test_script_is_executable_with_a_shebang(self):
        path = pathlib.Path(report_diff.__file__)
        self.assertTrue(path.read_text().startswith("#!/usr/bin/env python3\n"))
        self.assertTrue(path.stat().st_mode & 0o111, "tools/report_diff.py must be executable")


if __name__ == "__main__":
    unittest.main()

"""Tests for check_owners.py (#260).

Run: python3 -m unittest discover -s tools
"""
import io
import json
import pathlib
import sys
import unittest
import urllib.error

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import check_owners  # noqa: E402

ALLOWED = {
    "entries": [
        {"id": "a", "owner": "#1"},
        {"id": "b", "owner": "#2"},
        {"id": "c", "owner": "#2"},
        {"id": "d", "owner": "anomalyco/rune#7"},
    ],
    "shims": [{"id": "s", "owner": "#3"}],
}


def fake(issues):
    """A fetch over `issues`: {"repo#n": issue, "repo#n/parent": parent}; anything else is a 404."""
    def fetch(path):
        repo, number = path.removeprefix("repos/").split("/issues/")
        return issues.get(f"{repo}#{number}")
    return fetch


class CheckOwnersTest(unittest.TestCase):
    def test_open_owners_pass(self):
        f = fake({f"rock3r/ruwel#{n}": {"state": "open"} for n in (1, 2, 3)} | {"anomalyco/rune#7": {"state": "open"}})
        self.assertEqual(check_owners.check(ALLOWED, f), [])

    def test_a_closed_owner_lists_its_entries_and_its_open_parent(self):
        f = fake({"rock3r/ruwel#1": {"state": "open"}, "rock3r/ruwel#3": {"state": "open"}, "anomalyco/rune#7": {"state": "open"},
                  "rock3r/ruwel#2": {"state": "closed", "title": "Radios"},
                  "rock3r/ruwel#2/parent": {"state": "open", "number": 5, "title": "Epic: buttons"}})
        self.assertEqual(check_owners.check(ALLOWED, f),
                         ["#2 (Radios) is closed; it owns: b, c. Its parent #5 (Epic: buttons) is open."])

    def test_a_closed_owner_in_another_repository_and_a_missing_one_fail(self):
        f = fake({"rock3r/ruwel#1": {"state": "open"}, "rock3r/ruwel#2": {"state": "open"},
                  "anomalyco/rune#7": {"state": "closed", "title": "Rune thing"}})
        self.assertEqual(check_owners.check(ALLOWED, f),
                         ["#3 does not exist; it owns: s", "anomalyco/rune#7 (Rune thing) is closed; it owns: d."])

    def test_references(self):
        self.assertEqual(check_owners.split("#12"), ("rock3r/ruwel", 12))
        self.assertEqual(check_owners.split("anomalyco/rune#107"), ("anomalyco/rune", 107))
        with self.assertRaises(ValueError):
            check_owners.split("12")

    def test_allowed_lint_entries_without_shims(self):
        allowed_lint = {"version": 1, "entries": [{"id": "peek-row", "owner": "#3"}]}
        f = fake({"rock3r/ruwel#3": {"state": "open"}})
        self.assertEqual(check_owners.check(allowed_lint, f), [])


class FakeResponse(io.BytesIO):
    def __enter__(self):
        return self

    def __exit__(self, *args):
        self.close()


def opener(answers, seen):
    """An urlopen that answers each request in turn from `answers` (an HTTP code or a JSON object)
    and records whether each request carried a token."""
    def urlopen(req, timeout):
        seen.append(req.has_header("Authorization"))
        answer = answers.pop(0)
        if isinstance(answer, int):
            body = io.BytesIO(b'{"message": "Resource not accessible by integration"}')
            raise urllib.error.HTTPError(req.full_url, answer, "refused", {}, body)
        return FakeResponse(json.dumps(answer).encode())
    return urlopen


class GithubTest(unittest.TestCase):
    # The nightly owners job failed with 403 on every run: its token had no `issues: read`.
    def test_a_refused_token_is_retried_without_it(self):
        seen = []
        issue = check_owners.github("repos/anomalyco/rune/issues/107", "tok", opener([403, {"state": "open"}], seen))
        self.assertEqual(issue, {"state": "open"})
        self.assertEqual(seen, [True, False])

    def test_a_missing_issue_is_none(self):
        self.assertIsNone(check_owners.github("repos/rock3r/ruwel/issues/9999", None, opener([404], [])))

    def test_a_refusal_without_a_token_names_the_path_and_the_reason(self):
        with self.assertRaisesRegex(RuntimeError, "403 .*repos/rock3r/ruwel/issues/1.*not accessible"):
            check_owners.github("repos/rock3r/ruwel/issues/1", "tok", opener([403, 403], []))


if __name__ == "__main__":
    unittest.main()

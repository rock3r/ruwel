"""Tests for check_owners.py (#260).

Run: python3 -m unittest discover -s tools
"""
import pathlib
import sys
import unittest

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


if __name__ == "__main__":
    unittest.main()

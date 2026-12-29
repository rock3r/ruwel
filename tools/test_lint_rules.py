"""The guide for apps explains every rule of the layout linter and of the accessibility check (#410)."""
import pathlib
import re
import unittest

REPO = pathlib.Path(__file__).resolve().parent.parent


class LintRulesTest(unittest.TestCase):
    def test_the_guide_has_a_row_for_each_rule(self):
        source = (REPO / "rune-intui/src/ruwel/layout_lint.rs").read_text()
        rules = re.findall(r'"([^"]+)"', re.search(r"pub const RULES: &\[&str\] = &\[(.*?)\];", source, re.S)[1])
        guide = (REPO / "docs/testing-apps.md").read_text()
        tables = re.findall(r"^\| Rule \|.*\n((?:\|.*\n)+)", guide, re.M)
        explained = [rule for table in tables for rule in re.findall(r"^\| `([^`]+)` \|", table, re.M)]
        self.assertEqual(sorted(rules), sorted(explained))


if __name__ == "__main__":
    unittest.main()

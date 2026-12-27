import contextlib
import io
import json
import pathlib
import tempfile
import unittest

import check_complete as cc


def write(root, rel, text=""):
    p = root / rel
    p.parent.mkdir(parents=True, exist_ok=True)
    p.write_text(text)


def layout(root, kotlin=("Chips",), rune=("chips",), scenarios=("chips",), showcase="chip(t)", docs=None, images=("img/chips.png",)):
    """A small repository: every fixture in `kotlin` and `rune` is a component named like its file."""
    write(root, cc.ORACLE_REGISTRY, "val FIXTURES = listOf(\n" + "".join(f"    {k}Fixture,\n" for k in kotlin) + ")\n")
    for k in kotlin:
        snake = "".join("_" + c.lower() if c.isupper() else c for c in k).lstrip("_")
        write(root, f"{cc.ORACLE_FIXTURES}/{k}Fixture.kt", f'object {k}Fixture : Fixture {{\n    override val name = "{snake}"\n}}\n')
    write(root, cc.RUNE_REGISTRY, "registry! {\n" + "".join(f"    {r},\n" for r in rune) + "}\n")
    for r in rune:
        write(root, f"{cc.RUNE_FIXTURES}/{r}.rs", f'impl Spec for State {{\n    const NAME: &\'static str = "{r}";\n}}\n')
    for s in scenarios:
        write(root, f"scenarios/{s}/a.json", "{}")
    write(root, cc.SHOWCASE[0], showcase)
    write(root, "docs/controls.md", docs if docs is not None else "# Controls\n\n## Chips\n\n![Chips](img/chips.png)\n")
    for i in images:
        write(root, f"docs/{i}", "png")


class CheckCompleteTest(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.root = pathlib.Path(self.tmp.name)

    def tearDown(self):
        self.tmp.cleanup()

    def run_check(self, allowed=None):
        return cc.check(self.root, allowed or {})

    def test_a_complete_repository_passes(self):
        layout(self.root)
        self.assertEqual(self.run_check(), [])

    def test_a_fixture_missing_from_the_rune_registry_fails(self):
        layout(self.root, rune=())
        out = self.run_check()
        self.assertEqual(len(out), 1)
        self.assertIn("rune: not in the Rune registry", out[0])
        self.assertIn("ChipsFixture.kt", out[0])

    def test_a_fixture_missing_from_the_oracle_registry_fails(self):
        layout(self.root, kotlin=())
        out = self.run_check()
        self.assertEqual(len(out), 1)
        self.assertIn("oracle: not in the oracle registry", out[0])
        self.assertIn("rune-intui/parity/src/fixtures/chips.rs", out[0])

    def test_missing_scenarios_fail(self):
        layout(self.root, scenarios=())
        self.assertIn("scenarios: no scenarios/chips/*.json", self.run_check()[0])

    def test_an_empty_scenario_folder_fails(self):
        layout(self.root, scenarios=())
        (self.root / "scenarios/chips").mkdir(parents=True)
        self.assertEqual(len(self.run_check()), 1)

    def test_a_point_between_two_whole_numbers_fails(self):
        layout(self.root)
        write(self.root, "scenarios/chips/a.json", '{"steps": [{"op": "move", "at": [2, 2]}, {"op": "up", "at": [273, 309.5]}]}')
        out = self.run_check()
        self.assertEqual(len(out), 1)
        self.assertIn("scenarios/chips/a.json: step 2", out[0])
        self.assertIn("[273, 309.5]", out[0])

    def test_missing_showcase_fails(self):
        layout(self.root, showcase="button(t)")
        out = self.run_check()
        self.assertEqual(len(out), 1)
        self.assertIn("showcase:", out[0])

    def test_missing_docs_fail(self):
        layout(self.root, docs="# Controls\n\n## Buttons\n")
        self.assertIn("docs: no docs/*.md heading names it", self.run_check()[0])

    def test_a_docs_image_that_does_not_exist_fails(self):
        layout(self.root, images=())
        out = self.run_check()
        self.assertEqual(len(out), 1)
        self.assertIn("image: no image that exists", out[0])
        self.assertIn("docs/controls.md: Chips", out[0])

    def test_a_docs_section_without_an_image_fails(self):
        layout(self.root, docs="# Controls\n\n## Chips\n\ntext\n\n## Buttons\n\n![B](img/chips.png)\n")
        self.assertIn("image:", self.run_check()[0])

    def test_an_image_in_a_subsection_counts(self):
        layout(self.root, docs="# Controls\n\n## Chips\n\n### What a chip draws\n\n![Chips](img/chips.png)\n")
        self.assertEqual(self.run_check(), [])

    def test_a_heading_in_a_code_block_is_not_a_heading(self):
        layout(self.root, docs="# Controls\n\n```\n## Chips\n```\n")
        self.assertIn("docs:", self.run_check()[0])

    def test_findings_docs_do_not_count(self):
        layout(self.root, docs="# Controls\n")
        write(self.root, "docs/JEWEL_FINDINGS.md", "## Chips\n\n![x](img/chips.png)\n")
        write(self.root, "docs/FINDING-x.md", "## Chips\n\n![x](img/chips.png)\n")
        self.assertIn("docs:", self.run_check()[0])

    def test_a_remote_image_does_not_count(self):
        layout(self.root, docs="# Controls\n\n## Chips\n\n![x](https://example.com/a.png)\n")
        self.assertIn("image:", self.run_check()[0])

    def test_name_forms(self):
        for text in ["IconButton", "icon_button", "icon-buttons", "Icon buttons", "icon button"]:
            self.assertTrue(cc.names(text, cc.forms("icon_buttons")), text)
            self.assertTrue(cc.names(text, cc.forms("icon_button")), text)
        self.assertFalse(cc.names("icon", cc.forms("icon_buttons")))
        self.assertFalse(cc.names("silicon buttons", cc.forms("icon_buttons")))
        self.assertTrue(cc.names("Progress bars", cc.forms("progress_bars")))
        self.assertTrue(cc.names("ProgressBar", cc.forms("progress_bars")))

    def test_plurals_in_es_and_ies_match_their_singular(self):
        for fixture, texts in {"checkboxes": ["Checkbox", "checkbox(t)", "Checkboxes"],
                               "combo_boxes": ["ComboBox", "combo box", "Combo boxes"],
                               "entries": ["Entry", "entries"],
                               "box": ["boxes", "Box"]}.items():
            for text in texts:
                self.assertTrue(cc.names(text, cc.forms(fixture)), (fixture, text))
        self.assertFalse(cc.names("checkboxe", cc.forms("checkbox")))

    def test_an_alias_names_a_variant_fixture(self):
        layout(self.root, kotlin=("ChipsWide",), rune=("chips_wide",), scenarios=("chips_wide",))
        self.assertEqual(len(self.run_check()), 2)
        self.assertEqual(self.run_check({"aliases": {"chips_wide": ["chip"]}}), [])

    def test_a_harness_only_fixture_needs_no_docs_or_showcase(self):
        layout(self.root, kotlin=("Scale",), rune=("scale",), scenarios=("scale",), showcase="", docs="")
        self.assertEqual(len(self.run_check()), 2)
        self.assertEqual(self.run_check({"harness_only": {"scale": "scale test"}}), [])

    def test_a_listed_gap_passes(self):
        layout(self.root, images=())
        self.assertEqual(self.run_check({"gaps": [{"fixture": "chips", "part": "image", "issue": "#5"}]}), [])

    def test_a_gap_that_is_complete_now_fails(self):
        layout(self.root)
        out = self.run_check({"gaps": [{"fixture": "chips", "part": "image", "issue": "#5"}]})
        self.assertEqual(len(out), 1)
        self.assertIn("is complete now", out[0])

    def test_a_gap_needs_an_issue(self):
        layout(self.root, images=())
        out = self.run_check({"gaps": [{"fixture": "chips", "part": "image", "issue": "soon"}]})
        self.assertTrue(any("needs an issue" in line for line in out))

    def test_a_gap_for_another_part_does_not_hide_a_failure(self):
        layout(self.root, images=(), scenarios=())
        out = self.run_check({"gaps": [{"fixture": "chips", "part": "image", "issue": "#5"}]})
        self.assertEqual(len(out), 1)
        self.assertIn("scenarios:", out[0])

    def test_an_unknown_fixture_in_the_allow_list_fails(self):
        layout(self.root)
        out = self.run_check({"aliases": {"gone": ["x"]}})
        self.assertIn("'gone' is not a fixture", out[0])

    def test_a_gap_with_a_closed_issue_fails(self):
        layout(self.root, images=())
        gap = {"gaps": [{"fixture": "chips", "part": "image", "issue": "#5"}]}
        self.assertEqual(cc.check(self.root, gap, lambda issue: True), [])
        self.assertIn("is closed", cc.check(self.root, gap, lambda issue: False)[0])

    def main(self, argv):
        """`cc.main(argv)` and what it printed. The output stays out of the test log: a nightly log
        that showed this test's made-up gap ("fixture 'chips': scenarios: no scenarios/chips/*.json")
        read as a real one (#619)."""
        out = io.StringIO()
        with contextlib.redirect_stdout(out):
            code = cc.main(argv)
        return code, out.getvalue()

    def test_main_exit_codes(self):
        layout(self.root)
        code, out = self.main(["--root", str(self.root)])
        self.assertEqual(code, 0)
        self.assertIn("complete: every fixture ships all its parts", out)
        (self.root / "scenarios/chips/a.json").unlink()
        code, out = self.main(["--root", str(self.root)])
        self.assertEqual(code, 1)
        self.assertIn("scenarios: no scenarios/chips/*.json", out)
        self.assertIn("1 problem(s).", out)

    def test_the_repository_itself_is_complete(self):
        code, out = self.main([])
        self.assertEqual(code, 0, out)

    def test_the_allow_list_is_valid_json(self):
        data = json.loads((cc.ROOT / cc.ALLOWED).read_text())
        for gap in data["gaps"]:
            self.assertIn(gap["part"], cc.PARTS)
            self.assertRegex(gap["issue"], r"^#\d+$")


if __name__ == "__main__":
    unittest.main()

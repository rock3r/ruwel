import json
import os
import pathlib
import shutil
import subprocess
import sys
import tempfile
import unittest
from unittest import mock

import check_plugin as cp

REPO = cp.ROOT


class CheckPluginTest(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.root = pathlib.Path(self.tmp.name)
        for rel in (cp.PLUGIN, cp.EVALS, cp.RUNE_EVALS):
            shutil.copytree(REPO / rel, self.root / rel, symlinks=True)
        for rel in (cp.CLAUDE_MARKETPLACE, cp.CODEX_MARKETPLACE):
            (self.root / rel).parent.mkdir(parents=True, exist_ok=True)
            shutil.copy(REPO / rel, self.root / rel)
        (self.root / ".agents/skills").mkdir(parents=True, exist_ok=True)
        os.symlink("../../plugins/ruwel/skills/ruwel", self.root / cp.AGENTS_LINK)
        os.symlink("../../plugins/ruwel/skills/rune", self.root / cp.RUNE_AGENTS_LINK)
        (self.root / ".claude").mkdir()
        os.symlink("../.agents/skills", self.root / cp.CLAUDE_LINK)

    def tearDown(self):
        self.tmp.cleanup()

    def edit_json(self, rel, change):
        path = self.root / rel
        data = json.loads(path.read_text())
        change(data)
        path.write_text(json.dumps(data))

    def assertProblem(self, text):
        problems = cp.check(self.root)
        self.assertTrue(any(text in p for p in problems), problems)

    def test_repository_is_consistent(self):
        self.assertEqual(cp.check(REPO), [])

    def test_copy_is_consistent(self):
        self.assertEqual(cp.check(self.root), [])
        self.assertEqual(cp.main(["--root", str(self.root)]), 0)

    def test_agents_skill_must_be_a_link(self):
        os.remove(self.root / cp.AGENTS_LINK)
        shutil.copytree(self.root / cp.SKILL, self.root / cp.AGENTS_LINK)
        self.assertProblem("must be a relative symbolic link")

    def test_agents_link_must_point_at_the_plugin_skill(self):
        os.remove(self.root / cp.AGENTS_LINK)
        os.symlink("../../plugins/ruwel/skills", self.root / cp.AGENTS_LINK)
        self.assertProblem("expected ../../plugins/ruwel/skills/ruwel")

    def test_rune_agents_link_must_point_at_the_plugin_skill(self):
        os.remove(self.root / cp.RUNE_AGENTS_LINK)
        os.symlink("../../plugins/ruwel/skills", self.root / cp.RUNE_AGENTS_LINK)
        self.assertProblem("expected ../../plugins/ruwel/skills/rune")

    def test_claude_skills_must_be_a_link(self):
        os.remove(self.root / cp.CLAUDE_LINK)
        self.assertProblem(".claude/skills: must be a relative symbolic link")

    def test_a_link_read_back_with_windows_separators_passes(self):
        # Windows gives `..\.agents\skills` for the link that git checks out as `../.agents/skills`.
        class WindowsOs:
            def __getattr__(self, name):
                return getattr(os, name)

            def readlink(self, path):
                return os.readlink(path).replace("/", "\\")

        with mock.patch.object(cp, "os", WindowsOs()):
            self.assertEqual(cp.check(self.root), [])

    def test_the_checks_read_files_as_utf8(self):
        # Windows opens text files in the locale's code page unless told otherwise. With
        # warn_default_encoding, every open without an encoding is an EncodingWarning, here an error.
        tools = pathlib.Path(__file__).resolve().parent
        for script in ("check_plugin.py", "check_complete.py"):
            run = subprocess.run(
                [sys.executable, "-X", "warn_default_encoding", "-W", "error::EncodingWarning",
                 str(tools / script), "--root", str(REPO)],
                capture_output=True, text=True, encoding="utf-8")
            self.assertNotIn("EncodingWarning", run.stderr, script)

    def test_evals_must_not_ship(self):
        (self.root / cp.SKILL / "evals").mkdir()
        self.assertProblem("evals: must not ship in the plugin")

    def test_internal_skill_must_not_ship(self):
        (self.root / cp.PLUGIN / "skills/babysit-pr").mkdir()
        (self.root / cp.PLUGIN / "skills/babysit-pr/SKILL.md").write_text("---\nname: babysit-pr\n---\n")
        self.assertProblem("babysit-pr: must not ship in the plugin")
        self.assertProblem("expected ['rune', 'ruwel']")

    def test_skill_name_must_match_folder(self):
        path = self.root / cp.RUNE_SKILL / "SKILL.md"
        path.write_text(path.read_text().replace("name: rune", "name: other", 1))
        self.assertProblem("name is 'other'")

    def test_links_must_stay_in_the_plugin_skills(self):
        path = self.root / cp.SKILL / "SKILL.md"
        self.assertEqual(cp.check(self.root), [])
        path.write_text(path.read_text() + "\nSee [the guide](../../../../docs/THEME.md).\n")
        self.assertProblem("does not point to a file in the skill")

    def test_manifest_descriptions_must_agree(self):
        self.edit_json(cp.CLAUDE_MANIFEST, lambda d: d.update(description="something else"))
        self.assertProblem("descriptions differ")

    def test_marketplaces_must_point_at_the_plugin(self):
        self.edit_json(cp.CLAUDE_MARKETPLACE, lambda d: d["plugins"][0].update(source="./plugins/other"))
        self.edit_json(cp.CODEX_MARKETPLACE, lambda d: d["plugins"][0]["source"].update(path="./"))
        self.assertProblem(f"{cp.CLAUDE_MARKETPLACE}: plugin source")
        self.assertProblem(f"{cp.CODEX_MARKETPLACE}: plugin source")

    def test_eval_files_must_exist(self):
        os.remove(self.root / cp.EVALS / "files/action_pill.rs")
        self.assertProblem("names files/action_pill.rs, which does not exist")

    def test_rune_eval_files_must_exist(self):
        os.remove(self.root / cp.RUNE_EVALS / "files/dual_filter_popups.rs")
        self.assertProblem("names files/dual_filter_popups.rs, which does not exist")

    def test_ruwel_paths_must_exist(self):
        os.symlink(REPO / "rune-intui", self.root / "rune-intui")
        path = self.root / cp.SKILL / "SKILL.md"
        text = path.read_text()
        # A re-export through `pub use theme::*`, a generated name and a generic call all resolve.
        path.write_text(text + "\n`ruwel::theme::ButtonStyle`, `ruwel::fonts::JEWEL_FONTS`, `ruwel::link::<S>`.\n")
        self.assertEqual(cp.check(self.root), [])
        path.write_text(text + "\n`ruwel::dropdown_link` and `ruwel::inspector::{attach, nope}`.\n")
        self.assertProblem("ruwel::dropdown_link names dropdown_link")
        self.assertProblem("ruwel::inspector::{attach, nope} names nope")

    def test_paths_of_the_other_crates_must_exist(self):
        os.symlink(REPO / "rune-intui", self.root / "rune-intui")
        path = self.root / cp.SKILL / "SKILL.md"
        text = path.read_text()
        # `self` and a path in the braces resolve too.
        path.write_text(text + "\n`ruwel_app::tasks::{self, TaskList}`, `ruwel_app_core::{tasks::connect, keys::Keys}`, `ruwel_test::TestWindow`.\n")
        self.assertEqual(cp.check(self.root), [])
        path.write_text(text + "\n`ruwel_app::Toast`, `ruwel_app_core::{tasks::no_task, keys::Keys}`, `ruwel_test::nope`.\n")
        self.assertProblem("ruwel_app::Toast names Toast")
        self.assertProblem("ruwel_app_core::{tasks::no_task, keys::Keys} names no_task")
        self.assertProblem("ruwel_test::nope names nope")

    def test_each_component_is_in_the_catalogue(self):
        os.symlink(REPO / "rune-intui", self.root / "rune-intui")
        path = self.root / cp.SKILL / "references" / cp.CATALOGUE[0]
        # A function and a type with a `view`.
        path.write_text(path.read_text().replace("on_off_button", "").replace("SearchTextField", ""))
        self.assertProblem("does not name the component on_off_button of ruwel")
        self.assertProblem("does not name the component SearchTextField of ruwel")
        with mock.patch.dict(cp.NOT_IN_CATALOGUE, {"on_off_button": "a reason", "gone": "a reason"}):
            problems = cp.check(self.root)
        self.assertFalse(any("on_off_button" in p for p in problems), problems)
        self.assertIn("NOT_IN_CATALOGUE: gone is not a component", problems)

    def test_ruwel_paths_are_skipped_without_sources(self):
        path = self.root / cp.SKILL / "SKILL.md"
        path.write_text(path.read_text() + "\n`ruwel::no_such_item`\n")
        self.assertEqual(cp.check(self.root), [])

    @unittest.skipUnless((REPO / cp.RUNE_SOURCES / "lib.rs").is_file(), "vendor/rune is not set up")
    def test_rune_paths_must_exist(self):
        os.symlink(REPO / "vendor", self.root / "vendor")
        path = self.root / cp.RUNE_SKILL / "SKILL.md"
        text = path.read_text()
        # Re-exports, submodules, patched APIs and #[path = "..."] modules all resolve.
        path.write_text(
            text
            + "\n`rune::App::new`, `rune::Spring::NONE`, `rune::InlineAlign`, "
            + "`rune::color::{hex, srgb_decode}`, `rune::runtime::{popup_api, popup_surface}`, "
            + "`rune::native_popup_probe`.\n"
        )
        self.assertEqual(cp.check(self.root), [])
        # Missing items, private modules (`mod app;`) and `pub(crate)` items all fail.
        path.write_text(
            text
            + "\n`rune::srgb_decode`, `rune::color::{hex, nope}`, `rune::app::App`, `rune::with_scene_clock`.\n"
        )
        self.assertProblem("rune::srgb_decode names srgb_decode")
        self.assertProblem("rune::color::{hex, nope} names nope")
        self.assertProblem("rune::app::App names app")
        self.assertProblem("rune::with_scene_clock names with_scene_clock")

    @unittest.skipUnless((REPO / cp.RUNE_SOURCES / "lib.rs").is_file(), "vendor/rune is not set up")
    def test_rune_paths_follow_glob_reexports_into_sibling_crates(self):
        os.symlink(REPO / "vendor", self.root / "vendor")
        path = self.root / cp.RUNE_SKILL / "SKILL.md"
        text = path.read_text()
        # `pub use rune_host::render::*;`, `pub use rune_el::el::*;` and `pub use rune_runtime::runtime::*;`.
        path.write_text(
            text
            + "\n`rune::render::{Offscreen, OFFSCREEN_FORMAT, Renderer}`, `rune::el::PointerEvent`, "
            + "`rune::runtime::{popup_surface, popup_api}`.\n"
        )
        self.assertEqual(cp.check(self.root), [])
        # A name that the sibling crate does not declare still fails.
        path.write_text(text + "\n`rune::render::NoSuchRenderer`, `rune::el::NoSuchPress`, `rune::runtime::no_such`.\n")
        self.assertProblem("rune::render::NoSuchRenderer names NoSuchRenderer")
        self.assertProblem("rune::el::NoSuchPress names NoSuchPress")
        self.assertProblem("rune::runtime::no_such names no_such")

    def test_glob_reexports_follow_a_sibling_crate_in_a_fake_tree(self):
        src = self.root / cp.RUNE_SOURCES
        host = self.root / "vendor/rune/crates/rune-host/src"
        src.mkdir(parents=True)
        host.mkdir(parents=True)
        (src / "lib.rs").write_text("pub mod render;\n")
        (src / "render.rs").write_text("pub use rune_host::render::*;\n")
        (host / "lib.rs").write_text("pub mod render;\n")
        (host / "render.rs").write_text("pub struct Renderer;\nstruct Hidden;\npub(crate) struct Crate;\n")
        self.assertIsNone(cp.missing_rust_item(self.root, "render::Renderer", f"{cp.RUNE_SOURCES}/lib.rs"))
        self.assertEqual(cp.missing_rust_item(self.root, "render::Hidden", f"{cp.RUNE_SOURCES}/lib.rs"), "Hidden")
        self.assertEqual(cp.missing_rust_item(self.root, "render::Crate", f"{cp.RUNE_SOURCES}/lib.rs"), "Crate")
        # A glob into a crate that does not exist re-exports nothing.
        (src / "render.rs").write_text("pub use rune_gone::render::*;\n")
        self.assertEqual(cp.missing_rust_item(self.root, "render::Renderer", f"{cp.RUNE_SOURCES}/lib.rs"), "Renderer")

    def test_brace_and_alias_reexports_follow_a_sibling_crate_in_a_fake_tree(self):
        src = self.root / cp.RUNE_SOURCES
        crates = self.root / "vendor/rune/crates"
        for crate in ("rune-core", "rune-shape"):
            (crates / crate / "src").mkdir(parents=True)
        src.mkdir(parents=True)
        (src / "lib.rs").write_text("pub use rune_core::{Other, color};\npub use rune_shape as shape;\n")
        (crates / "rune-core/src/lib.rs").write_text("pub mod color;\n")
        (crates / "rune-core/src/color.rs").write_text("pub fn hex() {}\n")
        (crates / "rune-shape/src/lib.rs").write_text("pub struct LiveShape;\n")
        entry = f"{cp.RUNE_SOURCES}/lib.rs"
        self.assertIsNone(cp.missing_rust_item(self.root, "color::hex", entry))
        self.assertEqual(cp.missing_rust_item(self.root, "color::nope", entry), "nope")
        self.assertEqual(cp.missing_rust_item(self.root, "shape::Gone", entry), "Gone")

    def test_rune_paths_are_skipped_without_vendor(self):
        path = self.root / cp.RUNE_SKILL / "SKILL.md"
        path.write_text(path.read_text() + "\n`rune::no_such_item`\n")
        self.assertEqual(cp.check(self.root), [])


if __name__ == "__main__":
    unittest.main()

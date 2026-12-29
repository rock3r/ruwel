"""`ruwel-app-core` works for any Rune app, so it must not depend on Ruwel, and `ruwel-update` for any app at all.

Run with: python3 -m unittest discover -s tools
"""
import pathlib
import tomllib
import unittest

RUNE_INTUI = pathlib.Path(__file__).resolve().parent.parent / "rune-intui"
# Every package here that has Ruwel's components in it or depends on them.
RUWEL = {"rune-intui", "ruwel-agent-pack", "ruwel-app", "ruwel-parity", "ruwel-showcase", "ruwel-test"}


def dependencies(manifest):
    """[(package name, whether it is optional)] of every dependency table except dev-dependencies."""
    doc = tomllib.loads(manifest.read_text(encoding="utf-8"))
    tables = [doc, *doc.get("target", {}).values()]
    return [(spec.get("package", name), spec.get("optional", False)) if isinstance(spec, dict) else (name, False)
            for table in tables for kind in ("dependencies", "build-dependencies")
            for name, spec in table.get(kind, {}).items()]


class AppCrates(unittest.TestCase):
    def test_the_core_does_not_depend_on_ruwel_and_needs_rune_only_on_request(self):
        found = dependencies(RUNE_INTUI / "app-core/Cargo.toml")
        self.assertEqual([name for name, _ in found if name in RUWEL], [])
        self.assertEqual([name for name, optional in found if name == "rune" and not optional], [])

    def test_the_updates_need_neither_rune_nor_ruwel(self):
        found = {name for name, _ in dependencies(RUNE_INTUI / "update/Cargo.toml")}
        self.assertIn("ring", found)
        self.assertEqual(found & (RUWEL | {"rune", "ruwel-app-core"}), set())

    def test_a_renamed_dependency_counts(self):
        # `ruwel = { package = "rune-intui", … }` is how the other crates name the library.
        self.assertIn("rune-intui", [name for name, _ in dependencies(RUNE_INTUI / "app/Cargo.toml")])


if __name__ == "__main__":
    unittest.main()

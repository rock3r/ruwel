"""Tests for package.py.

Run with: python3 -m unittest discover -s tools
"""
import pathlib
import sys
import tomllib
import unittest

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import package  # noqa: E402


class Package(unittest.TestCase):
    def value(self, args, name):
        return args[args.index(name) + 1]

    def test_each_system_gets_an_icon_that_it_can_read(self):
        kinds = {"darwin": (".icns", b"icns"), "linux": (".svg", b"<svg"), "win32": (".ico", b"\0\0\1\0")}
        self.assertEqual(kinds.keys(), package.SYSTEMS.keys())
        for system, (suffix, start) in kinds.items():
            icon = pathlib.Path(self.value(package.options(system, []), "--icon"))
            self.assertEqual(icon.suffix, suffix)
            self.assertTrue(icon.read_bytes().startswith(start), icon)

    def test_an_option_of_the_caller_wins(self):
        args = package.options("darwin", ["--format=app", "--sign-identity", "-"])
        self.assertNotIn("--format", args)
        self.assertEqual(args[-3:], ["--format=app", "--sign-identity", "-"])
        self.assertEqual(self.value(args, "--category"), "public.app-category.developer-tools")

    def test_the_package_has_the_id_that_the_app_gives_its_window(self):
        # Linux finds the icon of a window by this ID.
        with open(package.SHOWCASE / "Cargo.toml", "rb") as f:
            app_id = tomllib.load(f)["package"]["metadata"]["rune"]["bundle"]["id"]
        source = (package.SHOWCASE / "src/showcase/mod.rs").read_text(encoding="utf-8")
        self.assertIn(f'rune::set_app_id("{app_id}");', source)

    def test_an_unknown_system_stops(self):
        with self.assertRaises(SystemExit):
            package.options("sunos5", [])


if __name__ == "__main__":
    unittest.main()

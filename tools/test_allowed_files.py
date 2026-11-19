"""Tests for allowed_files.py. Run: python3 -m unittest discover -s tools"""
import json
import pathlib
import sys
import tempfile
import unittest

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import allowed_files  # noqa: E402

REPO = pathlib.Path(__file__).resolve().parent.parent


class AllowedFilesTest(unittest.TestCase):
    def test_shared_comes_first_then_the_fixtures_in_name_order(self):
        with tempfile.TemporaryDirectory() as tmp:
            d = pathlib.Path(tmp) / allowed_files.DIR
            d.mkdir(parents=True)
            for name, ids in (("trees.json", ["t"]), ("shared.json", []), ("buttons.json", ["b1", "b2"])):
                (d / name).write_text(json.dumps({"version": 1, "entries": [{"id": i} for i in ids]}))
            (d / "notes.txt").write_text("not read")
            self.assertEqual(allowed_files.paths(tmp), ["parity/allowed/shared.json", "parity/allowed/buttons.json",
                                                        "parity/allowed/trees.json"])
            self.assertEqual([e["id"] for e in allowed_files.entries(tmp)], ["b1", "b2", "t"])

    def test_a_missing_directory_has_no_files(self):
        with tempfile.TemporaryDirectory() as tmp:
            self.assertEqual(allowed_files.paths(tmp), [])
            self.assertEqual(allowed_files.entries(tmp), [])

    def test_the_repository_has_shared_json_and_no_single_file(self):
        self.assertEqual(allowed_files.paths(REPO)[0], allowed_files.SHARED)
        self.assertFalse((REPO / "parity/allowed_differences.json").exists())
        self.assertEqual(allowed_files.fixture_file("icons"), "parity/allowed/icons.json")


if __name__ == "__main__":
    unittest.main()

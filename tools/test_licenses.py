"""Tests for tools/licenses.py. Run with: python3 -m unittest discover -s tools"""
import contextlib
import io
import json
import pathlib
import tempfile
import unittest
import unittest.mock

import licenses


def package(name, license):
    return {"id": name, "name": name, "version": "1.0.0", "license": license, "repository": None}


def metadata(license):
    """`ruwel` needs `a`, `a` needs `b` to build, and `ruwel` needs `only-tests` in its tests."""
    def dep(name, kind=None):
        return {"pkg": name, "dep_kinds": [{"kind": kind}]}
    return {
        "packages": [package("ruwel", "Apache-2.0"), package("a", "MIT"), package("b", license),
                     package("only-tests", "GPL-3.0-only")],
        "workspace_members": ["ruwel"],
        "resolve": {"nodes": [
            {"id": "ruwel", "deps": [dep("a"), dep("only-tests", "dev")]},
            {"id": "a", "deps": [dep("b", "build")]},
            {"id": "b", "deps": []},
            {"id": "only-tests", "deps": []},
        ]},
    }


def run(license, *args):
    with tempfile.TemporaryDirectory() as folder:
        file = pathlib.Path(folder) / "metadata.json"
        file.write_text(json.dumps(metadata(license)), encoding="utf-8")
        out = io.StringIO()
        with contextlib.redirect_stdout(out):
            code = licenses.main(["--metadata", str(file), *args])
        return code, out.getvalue()


class Expressions(unittest.TestCase):
    def test_or_needs_one_and_and_needs_all(self):
        for good in ("MIT", "MIT/GPL-3.0-only", "MIT OR LGPL-2.1-or-later", "ISC AND (GPL-2.0-only OR MIT)",
                     "Apache-2.0 WITH LLVM-exception"):
            self.assertTrue(licenses.allowed(good), good)
        # AND binds tighter than OR.
        self.assertTrue(licenses.allowed("MIT OR ISC AND GPL-3.0-only"))
        for bad in (None, "", "GPL-3.0-only", "MIT AND GPL-3.0-only", "(MIT OR ISC) AND GPL-3.0-only"):
            self.assertFalse(licenses.allowed(bad), bad)

    def test_a_broken_expression_is_an_error(self):
        for broken in ("MIT OR", "(MIT", "MIT ISC", "AND MIT"):
            with self.assertRaises(ValueError, msg=broken):
                licenses.allowed(broken)


class Lists(unittest.TestCase):
    def test_the_check_names_a_license_that_is_not_allowed(self):
        self.assertEqual(run("ISC", "--check")[0], 0)
        code, out = run("GPL-3.0-only", "--check")
        self.assertEqual(code, 1)
        self.assertIn("b 1.0.0: GPL-3.0-only", out)
        self.assertIn("b 1.0.0: no license", run(None, "--check")[1])

    def test_the_crates_of_an_optional_feature_are_in(self):
        # The default features leave out what `self-update` needs, for example.
        done = unittest.mock.Mock(stdout=json.dumps(metadata("ISC")))
        with unittest.mock.patch.object(licenses.subprocess, "run", return_value=done) as cargo, \
                contextlib.redirect_stdout(io.StringIO()):
            licenses.main(["--check"])
        self.assertIn("--all-features", cargo.call_args.args[0])

    def test_the_list_has_what_ships_and_nothing_else(self):
        _, out = run("ISC")
        names = [line.split(" | ")[0].strip("| ") for line in out.splitlines()[4:]]
        self.assertEqual(names, ["a", "b"])


if __name__ == "__main__":
    unittest.main()

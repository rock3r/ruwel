"""Tests for embed_assets.py, and that rune-intui/embedded/ matches the JARs.

Run with: python3 -m unittest discover -s tools
"""
import contextlib
import io
import pathlib
import sys
import unittest

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import embed_assets  # noqa: E402

JAVA = """package a;
/**
 * Generated.
 */
@GeneratedFromIntelliJSources
public final class AllIconsKeys {
    public static final class General {
        /** 16x16 */
        public static final @NotNull IntelliJIconKey Settings = new IntelliJIconKey("general/s.svg", "expui/s.svg", AllIconsKeys.class);
        /** @deprecated use Settings */
        @Deprecated
        public static final @NotNull IntelliJIconKey Old = new IntelliJIconKey("o.svg", "n.svg", AllIconsKeys.class);
    }
}
"""


class Variants(unittest.TestCase):
    def test_only_the_files_of_the_same_icon_are_variants(self):
        for name in ("run.svg", "run_dark.svg", "run@20x20.svg", "run@20x20_dark.svg", "run@2x_dark.svg", "run_stroke.svg", "runSelected_dark.svg"):
            self.assertTrue(embed_assets.is_variant(name, "run", "svg"), name)
        for name in ("runAll.svg", "run.png", "run_light.svg", "run@x20.svg", "rerun.svg"):
            self.assertFalse(embed_assets.is_variant(name, "run", "svg"), name)


class Keys(unittest.TestCase):
    def test_each_key_becomes_a_constant_in_a_module(self):
        out = embed_assets.keys(JAVA)
        self.assertIn("pub mod General {", out)
        self.assertIn('        /// 16x16\n        #[allow(non_upper_case_globals)]\n', out)
        self.assertIn('pub const Settings: super::super::IconKey = super::super::IconKey::intellij("general/s.svg", "expui/s.svg");', out)
        self.assertIn('#[deprecated(note = "use Settings")]', out)
        self.assertIn('("General.Old", super::IconKey::intellij("o.svg", "n.svg")),', out)

    def test_a_line_of_another_form_is_an_error(self):
        with self.assertRaisesRegex(SystemExit, "unexpected line"):
            embed_assets.keys(JAVA.replace("@NotNull", "@Nullable", 1))


class Embedded(unittest.TestCase):
    def test_a_changed_missing_or_extra_file_is_found(self):
        self.assertEqual(embed_assets.differences({"a": b"1", "b": b"1"}, {"b": b"2", "c": b"1"}), ["missing: a", "not needed: c", "different: b"])

    def test_the_folder_matches_the_jars(self):
        if not all(p.is_file() for p in (embed_assets.icons_jar(), embed_assets.JEWEL, embed_assets.JEWEL_SOURCES)):
            self.skipTest("run ./setup.sh first")
        out = io.StringIO()
        with contextlib.redirect_stdout(out):
            status = embed_assets.main(["--check"])
        self.assertEqual(status, 0, out.getvalue())


if __name__ == "__main__":
    unittest.main()

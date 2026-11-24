"""Tests for provenance.py and the --skip-jewel check in run_parity.sh.

Run: python3 -m unittest discover -s tools
"""
import io
import json
import pathlib
import shutil
import subprocess
import sys
import tempfile
import unittest

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import provenance  # noqa: E402

REPO = pathlib.Path(__file__).resolve().parent.parent


class Repo:
    """A small copy of the repository layout: oracle sources, scenarios, the tool and run_parity.sh."""

    def __init__(self):
        self.root = pathlib.Path(tempfile.mkdtemp())
        for rel, text in {
            "jewel-oracle/build.gradle.kts": "plugins {}\n",
            "jewel-oracle/settings.gradle.kts": "rootProject.name = \"jewel-oracle\"\n",
            "jewel-oracle/jewel.properties": "jewel.version=0.43.0\njewel.source.commit=38b420a718f54c5cebcff747675051b7e3e1b9b3\n",
            "jewel-oracle/src/main/kotlin/Main.kt": "fun main() {}\n",
            "jewel-oracle/src/main/kotlin/fixtures/ButtonsFixture.kt": "object ButtonsFixture\n",
            "jewel-oracle/src/test/kotlin/SomeTest.kt": "class SomeTest\n",
            "scenarios/buttons/press_and_hover.json": "{\"steps\": []}\n",
            "scenarios/to_rune_script.py": "# Rune side\n",
        }.items():
            self.write(rel, text)
        (self.root / "tools").mkdir()
        shutil.copy(REPO / "tools/provenance.py", self.root / "tools/provenance.py")
        shutil.copy(REPO / "tools/allowed_files.py", self.root / "tools/allowed_files.py")
        shutil.copy(REPO / "tools/front_app.py", self.root / "tools/front_app.py")
        shutil.copy(REPO / "run_parity.sh", self.root / "run_parity.sh")

    def write(self, rel, text):
        p = self.root / rel
        p.parent.mkdir(parents=True, exist_ok=True)
        p.write_text(text)

    def record_run(self, *dirs):
        """Writes the provenance an oracle run would write now, into out/<dir>/provenance.json."""
        inputs = provenance.oracle_inputs(self.root)
        for d in dirs or ("jewel", "jewel_screen"):
            (self.root / f"out/{d}/buttons").mkdir(parents=True, exist_ok=True)
            rec = {"side": "jewel", "kind": "headless" if d == "jewel" else "on_screen", "time": "2026-11-06T12:00:00Z",
                   "fixtures": ["buttons"],
                   "versions": {"jewel": "0.43.0", "jewel_source": "38b420a718f54c5cebcff747675051b7e3e1b9b3", "compose": "1.13.0-beta01"},
                   "git": {"commit": "0123456789abcdef", "dirty": False},
                   "inputs_sha256": provenance.combined(inputs), "inputs": inputs,
                   "jdk": {"version": "25.0.1"}, "os": {"name": "Mac OS X", "version": "15.1", "arch": "aarch64"},
                   "display": {"scale": 2.0}, "renderer": {"api": "METAL"}, "fonts": {"a.jar!/fonts/inter/Inter-Regular.ttf": "00"}}
            if d != "jewel":
                # The on-screen oracle records the headless semantics trees it took positions from.
                tree = self.root / "out/jewel/buttons/normal.tree.json"
                if not tree.exists():
                    self.write("out/jewel/buttons/normal.tree.json", '{"key": "ok"}')
                rec["consumed"] = {"jewel/buttons/normal.tree.json": provenance.sha256(tree)}
                # And the behaviour entries its observation check read (#210).
                rec["observation_entries"] = {"buttons": provenance.observation_entries(self.root, "buttons") or []}
            self.write(f"out/{d}/provenance.json", json.dumps(rec))
            if d == "jewel":
                # The styling dump: its own record next to the oracle run's, pinning the files it wrote.
                self.write("out/jewel/styling_light.json", '{"values": {}}')
                styling = dict(rec, kind="styling", fixtures=[],
                               outputs={"styling_light.json": provenance.sha256(self.root / "out/jewel/styling_light.json")})
                self.write("out/jewel/styling.provenance.json", json.dumps(styling))

    def check(self, d="jewel"):
        buf = io.StringIO()
        code = provenance.check(self.root / f"out/{d}/provenance.json", self.root, out=buf)
        return code, buf.getvalue()

    def skip_jewel(self):
        """./run_parity.sh --skip-jewel. In this copy it can only stop at the provenance check: there is no
        rune-intui to build, so an exit code from the check is the check's verdict."""
        r = subprocess.run(["sh", str(self.root / "run_parity.sh"), "--skip-jewel"], capture_output=True, text=True,
                           env={"PATH": "/usr/bin:/bin", "JAVA_HOME": "/nonexistent", "HOME": str(self.root)})
        return r.returncode, r.stdout + r.stderr


class CheckTest(unittest.TestCase):
    def setUp(self):
        self.repo = Repo()
        self.repo.record_run()

    def test_unchanged_inputs_pass_and_print_the_provenance(self):
        code, out = self.repo.check()
        self.assertEqual(0, code, out)
        self.assertIn("Jewel 0.43.0 built from intellij-community 38b420a718f5, Compose 1.13.0-beta01, JDK 25.0.1", out)
        self.assertIn("Mac OS X 15.1 aarch64, scale 2.0, renderer METAL", out)
        self.assertIn("oracle commit 0123456789ab", out)
        self.assertIn("fixtures: buttons", out)
        self.assertIn("unchanged since that run", out)

    def test_skip_jewel_refuses_headless_frames_in_place_of_the_goldens(self):
        # What ./run_parity.sh --headless leaves: out/jewel_screen is a copy of out/jewel, record included.
        shutil.copy(self.repo.root / "out/jewel/provenance.json", self.repo.root / "out/jewel_screen/provenance.json")
        code, out = self.repo.skip_jewel()
        self.assertNotEqual(0, code, out)
        self.assertIn("holds headless outputs, not on_screen ones", out)

    def test_an_edited_oracle_source_fails(self):
        self.repo.write("jewel-oracle/src/main/kotlin/fixtures/ButtonsFixture.kt", "object ButtonsFixture { }\n")
        code, out = self.repo.check()
        self.assertEqual(1, code)
        self.assertIn("ERROR: the oracle sources or scenarios changed since that run", out)
        self.assertIn("changed: jewel-oracle/src/main/kotlin/fixtures/ButtonsFixture.kt", out)

    def test_a_jewel_from_maven_prints_its_version_alone(self):
        rec = json.loads((self.repo.root / "out/jewel/provenance.json").read_text())
        rec["versions"] = {"jewel": "0.43.0-263.1", "jewel_source": None, "compose": "1.13.0"}
        self.repo.write("out/jewel/provenance.json", json.dumps(rec))
        code, out = self.repo.check()
        self.assertEqual(0, code, out)
        self.assertIn("Jewel 0.43.0-263.1, Compose 1.13.0,", out)

    def test_another_jewel_fails(self):
        # jewel.properties names the Jewel the oracle runs on: another version or commit is another oracle.
        self.repo.write("jewel-oracle/jewel.properties", "jewel.version=0.43.0\njewel.source.commit=0123\n")
        code, out = self.repo.check()
        self.assertEqual(1, code)
        self.assertIn("changed: jewel-oracle/jewel.properties", out)

    def test_an_edited_build_file_fails(self):
        self.repo.write("jewel-oracle/build.gradle.kts", "plugins { application }\n")
        code, out = self.repo.check()
        self.assertEqual(1, code)
        self.assertIn("changed: jewel-oracle/build.gradle.kts", out)

    def test_added_and_removed_scenarios_fail(self):
        self.repo.write("scenarios/buttons/new.json", "{}")
        (self.repo.root / "scenarios/buttons/press_and_hover.json").unlink()
        code, out = self.repo.check()
        self.assertEqual(1, code)
        self.assertIn("added:   scenarios/buttons/new.json", out)
        self.assertIn("removed: scenarios/buttons/press_and_hover.json", out)

    def test_files_that_do_not_feed_the_oracle_are_ignored(self):
        self.repo.write("scenarios/to_rune_script.py", "# changed\n")
        self.repo.write("jewel-oracle/src/test/kotlin/SomeTest.kt", "class SomeTest { }\n")
        self.repo.write("jewel-oracle/src/main/kotlin/.DS_Store", "finder")
        self.repo.write("scenarios/buttons/.DS_Store", "finder")
        self.assertEqual(0, self.repo.check()[0])

    def test_outputs_of_a_fixture_the_recorded_run_did_not_write_fail(self):
        # As after `gradlew run --args="<out> <scenarios> buttons"` over an older checkboxes output.
        (self.repo.root / "out/jewel/checkboxes").mkdir()
        code, out = self.repo.check()
        self.assertEqual(1, code)
        self.assertIn("holds outputs that the recorded run did not write", out)
        self.assertIn(": checkboxes. The recorded run wrote only: buttons.", out)

    def test_a_record_without_a_fixture_list_fails(self):
        p = self.repo.root / "out/jewel/provenance.json"
        rec = json.loads(p.read_text())
        del rec["fixtures"]
        p.write_text(json.dumps(rec))
        code, out = self.repo.check()
        self.assertEqual(1, code)
        self.assertIn("did not write", out)

    def test_a_changed_semantics_tree_the_on_screen_run_read_fails(self):
        self.repo.write("out/jewel/buttons/normal.tree.json", '{"key": "ok"}')
        p = self.repo.root / "out/jewel_screen/provenance.json"
        rec = json.loads(p.read_text())
        rec["consumed"] = {"jewel/buttons/normal.tree.json": provenance.sha256(self.repo.root / "out/jewel/buttons/normal.tree.json")}
        p.write_text(json.dumps(rec))
        self.assertEqual(0, self.repo.check("jewel_screen")[0])
        # A later headless run with another layout: the goldens used the old control positions.
        self.repo.write("out/jewel/buttons/normal.tree.json", '{"key": "ok", "bounds": [1, 2, 3, 4]}')
        code, out = self.repo.check("jewel_screen")
        self.assertEqual(1, code)
        self.assertIn("other oracle outputs that changed or disappeared since: jewel/buttons/normal.tree.json", out)

    def test_an_on_screen_record_without_tree_hashes_fails(self):
        # A record from before the on-screen oracle recorded the trees it read (#22).
        p = self.repo.root / "out/jewel_screen/provenance.json"
        rec = json.loads(p.read_text())
        self.assertEqual(0, self.repo.check("jewel_screen")[0])
        del rec["consumed"]
        p.write_text(json.dumps(rec))
        code, out = self.repo.check("jewel_screen")
        self.assertEqual(1, code, out)
        self.assertIn("does not hold the hash of the headless semantics tree of: buttons", out)
        # Hashes of other files only, such as the headless observations, are not enough.
        rec["consumed"] = {"jewel/buttons/steps_press_and_hover.json": "00"}
        p.write_text(json.dumps(rec))
        self.assertEqual(1, self.repo.check("jewel_screen")[0])

    def test_a_changed_or_removed_observation_entry_fails(self):
        entry = {"id": "buttons-ok-focus", "check": "behaviour", "allow": {"rune": "cancel"},
                 "target": {"fixture": "buttons", "scenario": "press_and_hover", "step": 1, "field": "focused"},
                 "reason": "test", "owner": "#210"}
        other = {"id": "links-focus", "check": "behaviour", "allow": {"rune": None},
                 "target": {"fixture": "links", "scenario": "keys", "step": 1, "field": "focused"}, "reason": "test", "owner": "#210"}
        self.repo.write("parity/allowed/shared.json", json.dumps({"entries": []}))
        self.repo.write("parity/allowed/buttons.json", json.dumps({"entries": [entry]}))
        self.repo.write("parity/allowed/links.json", json.dumps({"entries": [other]}))
        self.repo.record_run("jewel_screen")
        self.assertEqual(0, self.repo.check("jewel_screen")[0])
        # Another fixture's entry, or the file's formatting, changes nothing.
        self.repo.write("parity/allowed/links.json", json.dumps({"entries": []}))
        self.repo.write("parity/allowed/buttons.json", json.dumps({"entries": [entry]}, indent=2))
        self.assertEqual(0, self.repo.check("jewel_screen")[0])
        self.repo.write("parity/allowed/buttons.json", json.dumps({"entries": [dict(entry, allow={"rune": "ok"})]}))
        code, out = self.repo.check("jewel_screen")
        self.assertEqual(1, code, out)
        self.assertIn("changed since, for: buttons", out)
        self.repo.write("parity/allowed/buttons.json", json.dumps({"entries": []}))
        code, out = self.repo.check("jewel_screen")
        self.assertEqual(1, code, out)
        self.assertIn("changed since, for: buttons", out)

    def test_an_on_screen_record_without_observation_entries_fails(self):
        p = self.repo.root / "out/jewel_screen/provenance.json"
        rec = json.loads(p.read_text())
        del rec["observation_entries"]
        p.write_text(json.dumps(rec))
        code, out = self.repo.check("jewel_screen")
        self.assertEqual(1, code, out)
        self.assertIn("does not hold the behaviour entries", out)

    def test_consumed_paths_may_leave_the_output_parent(self):
        # The on-screen oracle read trees from a directory that is not a sibling of its output.
        self.repo.write("reference/jewel/buttons/normal.tree.json", '{"key": "ok"}')
        p = self.repo.root / "out/jewel_screen/provenance.json"
        rec = json.loads(p.read_text())
        rec["consumed"] = {"../reference/jewel/buttons/normal.tree.json":
                           provenance.sha256(self.repo.root / "reference/jewel/buttons/normal.tree.json")}
        p.write_text(json.dumps(rec))
        self.assertEqual(0, self.repo.check("jewel_screen")[0])
        self.repo.write("reference/jewel/buttons/normal.tree.json", '{"key": "cancel"}')
        self.assertEqual(1, self.repo.check("jewel_screen")[0])

    def test_a_missing_record_fails(self):
        (self.repo.root / "out/jewel/provenance.json").unlink()
        code, out = self.repo.check()
        self.assertEqual(1, code)
        self.assertIn("no provenance record", out)

    def test_a_record_without_a_file_list_is_checked_by_its_hash(self):
        p = self.repo.root / "out/jewel/provenance.json"
        rec = json.loads(p.read_text())
        del rec["inputs"]
        p.write_text(json.dumps(rec))
        self.assertEqual(0, self.repo.check()[0])
        self.repo.write("scenarios/buttons/press_and_hover.json", "{\"steps\": [1]}")
        code, out = self.repo.check()
        self.assertEqual(1, code)
        self.assertIn("the stored hash does not match", out)


class SkipJewelTest(unittest.TestCase):
    """The whole path: ./run_parity.sh --skip-jewel after a run, then an edit."""

    def setUp(self):
        self.repo = Repo()
        self.repo.record_run()

    def test_an_oracle_source_edited_after_the_run_stops_skip_jewel(self):
        self.repo.write("jewel-oracle/src/main/kotlin/Main.kt", "fun main() { println() }\n")
        code, out = self.repo.skip_jewel()
        self.assertEqual(1, code, out)
        self.assertIn("changed: jewel-oracle/src/main/kotlin/Main.kt", out)
        self.assertIn("Run ./run_parity.sh without --skip-jewel", out)
        # Both reused output sets are checked and reported.
        self.assertIn("out/jewel are stale", out)
        self.assertIn("out/jewel_screen are stale", out)

    def test_a_scenario_edited_after_the_run_stops_skip_jewel(self):
        self.repo.write("scenarios/buttons/press_and_hover.json", "{\"steps\": [{\"op\": \"click\"}]}")
        code, out = self.repo.skip_jewel()
        self.assertEqual(1, code, out)
        self.assertIn("changed: scenarios/buttons/press_and_hover.json", out)

    def test_a_styling_dump_source_edited_after_the_run_stops_skip_jewel(self):
        # As after a headless rerun without dumpStyling: the oracle record is current, the styling one is not.
        self.repo.write("jewel-oracle/src/main/kotlin/styling/StylingDump.kt", "fun main() {}\n")
        self.repo.record_run("jewel_screen")
        p = self.repo.root / "out/jewel/provenance.json"
        rec = json.loads(p.read_text())
        rec["inputs"] = provenance.oracle_inputs(self.repo.root)
        rec["inputs_sha256"] = provenance.combined(rec["inputs"])
        p.write_text(json.dumps(rec))
        code, out = self.repo.skip_jewel()
        self.assertEqual(1, code, out)
        self.assertIn("(styling.provenance.json)", out)
        self.assertIn("added:   jewel-oracle/src/main/kotlin/styling/StylingDump.kt", out)
        self.assertEqual(1, out.count("are stale"), out)

    def test_an_edited_styling_output_stops_skip_jewel(self):
        self.repo.write("out/jewel/styling_light.json", '{"values": {"a": 1}}')
        code, out = self.repo.skip_jewel()
        self.assertEqual(1, code, out)
        self.assertIn("changed or disappeared since the run that made them: styling_light.json", out)

    def test_missing_styling_provenance_stops_skip_jewel(self):
        (self.repo.root / "out/jewel/styling.provenance.json").unlink()
        code, out = self.repo.skip_jewel()
        self.assertEqual(1, code, out)
        self.assertIn("styling.provenance.json: no provenance record", out)

    def test_an_observation_entry_removed_after_the_capture_stops_skip_jewel(self):
        entry = {"id": "buttons-ok-focus", "check": "behaviour", "allow": {"rune": "cancel"},
                 "target": {"fixture": "buttons", "scenario": "press_and_hover", "step": 1, "field": "focused"},
                 "reason": "test", "owner": "#210"}
        self.repo.write("parity/allowed/shared.json", json.dumps({"entries": []}))
        self.repo.write("parity/allowed/buttons.json", json.dumps({"entries": [entry]}))
        self.repo.record_run()
        self.repo.write("parity/allowed/buttons.json", json.dumps({"entries": []}))
        code, out = self.repo.skip_jewel()
        self.assertNotEqual(0, code, out)
        self.assertIn("changed since, for: buttons", out)

    def test_missing_on_screen_provenance_stops_skip_jewel(self):
        (self.repo.root / "out/jewel_screen/provenance.json").unlink()
        code, out = self.repo.skip_jewel()
        self.assertEqual(1, code, out)
        self.assertIn("jewel_screen/provenance.json: no provenance record", out)

    def test_current_outputs_pass_the_check(self):
        code, out = self.repo.skip_jewel()
        # Past the check, this copy has no rune-intui to build, so the script stops there instead.
        self.assertNotIn("stale", out)
        self.assertEqual(3, out.count("unchanged since that run"), out)


class HashTest(unittest.TestCase):
    def test_the_combined_hash_matches_sha256sum_lines(self):
        inputs = {"b": "2" * 64, "a": "1" * 64}
        import hashlib
        expected = hashlib.sha256(f"{'1' * 64}  a\n{'2' * 64}  b\n".encode()).hexdigest()
        self.assertEqual(expected, provenance.combined(inputs))

    def test_the_real_repository_has_oracle_inputs(self):
        inputs = provenance.oracle_inputs(REPO)
        self.assertIn("jewel-oracle/src/main/kotlin/Main.kt", inputs)
        self.assertTrue(any(p.startswith("scenarios/") for p in inputs))
        self.assertFalse(any(p.startswith("jewel-oracle/build/") for p in inputs))
        self.assertIn("assets/got_it_image.png", inputs)


class PatchTest(unittest.TestCase):
    """The Rune record names each patch setup.sh applies and whether it is applied."""

    ROOT = REPO

    def test_the_patches_are_setup_shs_in_order(self):
        names = provenance.patches(self.ROOT)
        self.assertTrue(names)
        for name in names:
            self.assertTrue((self.ROOT / name).is_file(), name)

    def test_the_reported_patch_is_one_setup_sh_applies(self):
        # PATCH is the patch whose state `rune.patch_applied` reports. It is not the first patch:
        # setup.sh may apply others before it (#581 put rune-windows-sys-061 first, #610).
        self.assertIn(provenance.PATCH, provenance.patches(self.ROOT))

    def test_the_reported_patch_does_not_depend_on_the_order(self):
        with tempfile.TemporaryDirectory() as d:
            root = pathlib.Path(d)
            other = "rune-something-else"
            (root / "setup.sh").write_text(f'PATCHES="{other} {provenance.PATCH[:-len(".patch")]}"\n')
            self.assertEqual(provenance.patches(root), [f"{other}.patch", provenance.PATCH])
            record = provenance.rune_record(root)["rune"]
            self.assertEqual(record["patch"], provenance.PATCH)
            self.assertEqual(record["patch_applied"], record["patches"][provenance.PATCH])

    def test_the_provenance_guide_names_the_reported_patch(self):
        text = (self.ROOT / "docs/PROVENANCE.md").read_text()
        self.assertIn(f"`rune.patch_applied` (whether `{provenance.PATCH}` is applied", text)

    def test_a_patch_is_unknown_without_a_rune_checkout(self):
        with tempfile.TemporaryDirectory() as d:
            root = pathlib.Path(d)
            (root / "setup.sh").write_text('REV=abc\nPATCHES="one two"\n')
            self.assertEqual(provenance.patches(root), ["one.patch", "two.patch"])
            for name in provenance.patches(root):
                (root / name).write_text("")
                self.assertIsNone(provenance.patch_applied(root, name))


if __name__ == "__main__":
    unittest.main()

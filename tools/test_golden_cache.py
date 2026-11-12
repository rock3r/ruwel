"""Tests for golden_cache.py: the cache of on-screen Jewel goldens (issue #190).

The on-screen capture is faked by a script that writes PNGs and a provenance record, so these tests
need no display. Run: python3 -m unittest discover -s tools
"""
import copy
import io
import json
import os
import pathlib
import shutil
import struct
import subprocess
import sys
import tempfile
import unittest
import zlib

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import golden_cache  # noqa: E402
import provenance  # noqa: E402

REPO = pathlib.Path(__file__).resolve().parent.parent
FIX = "jewel-oracle/src/main/kotlin/fixtures"

MACHINE = {"os": {"name": "Mac OS X", "version": "27.2.1", "arch": "aarch64"},
           "display": {"scale": 2.0, "icc_sha256": "aa" * 32}, "renderer": {"api": "METAL"},
           "scrollbars": {"overlay": False, "jump_to_spot": True}}


def png(path, w, h, rgba):
    """Writes a w x h PNG of one RGBA colour."""
    def chunk(kind, body):
        return struct.pack(">I", len(body)) + kind + body + struct.pack(">I", zlib.crc32(kind + body) & 0xFFFFFFFF)
    raw = b"".join(b"\x00" + bytes(rgba) * w for _ in range(h))
    pathlib.Path(path).write_bytes(b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", w, h, 8, 6, 0, 0, 0))
                                   + chunk(b"IDAT", zlib.compress(raw)) + chunk(b"IEND", b""))


# A fake capture_goldens.sh: like the real one, it replaces out/jewel_screen with the fixtures in
# ORACLE_ONLY (or every fixture), two frames each with JSON sidecars, and an on-screen record. The
# record's machine facts come from FAKE_MACHINE; FAKE_COLOUR sets the colour of the frames.
FAKE_CAPTURE = r'''#!/usr/bin/env python3
import json, os, pathlib, shutil, sys
sys.path.insert(0, os.environ["FAKE_TESTS"])
from test_golden_cache import png
out = pathlib.Path(os.environ["FAKE_OUT"])
all_fx = json.loads((out / "jewel/provenance.json").read_text())["fixtures"]
only = [f for f in os.environ.get("ORACLE_ONLY", "").split(",") if f] or all_fx
with open(os.environ["FAKE_LOG"], "a") as log:
    log.write(",".join(only) + "\n")
if os.environ.get("FAKE_FAIL"):
    sys.exit(1)
screen = out / "jewel_screen"
shutil.rmtree(screen, ignore_errors=True)
colour = [int(x) for x in os.environ.get("FAKE_COLOUR", "10,20,30,255").split(",")]
for fx in only:
    (screen / fx).mkdir(parents=True)
    for frame in ("normal", "ok_hovered"):
        png(screen / fx / f"{frame}.png", 4, 3, colour)
        (screen / fx / f"{frame}.json").write_text('{"renderApi":"METAL"}')
machine = json.loads(os.environ["FAKE_MACHINE"])
rec = {"side": "jewel", "kind": "on_screen", "time": "2026-11-11T01:00:00Z", "fixtures": only,
       "versions": {"jewel": "0.42.0"}, "git": {"commit": "abc", "dirty": False}, "os": machine["os"],
       "display": dict(machine["display"], source="screen transform"), "renderer": dict(machine["renderer"], info="gpu"),
       "scrollbars": machine["scrollbars"],
       "inputs_sha256": "old", "inputs": {}, "consumed": {}}
(screen / "provenance.json").write_text(json.dumps(rec))
'''


class Repo:
    """A small repository: two fixtures (buttons, links), the shared oracle code, a Ruwel module,
    and a headless run in out/jewel."""

    def __init__(self):
        self.root = pathlib.Path(tempfile.mkdtemp())
        files = {
            "jewel-oracle/build.gradle.kts": "plugins {}\n",
            "jewel-oracle/settings.gradle.kts": "rootProject.name = \"jewel-oracle\"\n",
            "jewel-oracle/gradle/wrapper/gradle-wrapper.properties": "distributionUrl=x\n",
            "jewel-oracle/src/main/kotlin/Main.kt": "fun main() {}\n",
            "jewel-oracle/src/main/kotlin/ring/OnScreenOracle.kt": "fun main() {}\n",
            "jewel-oracle/src/main/kotlin/styling/StylingDump.kt": "fun main() {}\n",
            f"{FIX}/Fixture.kt": "interface Fixture { val name: String }\n",
            f"{FIX}/ControlStates.kt": "class ControlStates\n",
            f"{FIX}/Registry.kt": "val FIXTURES = listOf(ButtonsFixture, LinksFixture, IconsFixture)\n",
            f"{FIX}/ButtonsFixture.kt": 'object ButtonsFixture : Fixture {\n    override val name = "buttons"\n}\nval OK_COLOUR = 1\n',
            # Links uses a name from the buttons fixture; icons only mentions it in a comment.
            f"{FIX}/LinksFixture.kt": 'object LinksFixture : Fixture {\n    override val name = "links"\n    val c = OK_COLOUR\n}\n',
            f"{FIX}/IconsFixture.kt": 'object IconsFixture : Fixture {\n    override val name = "icons" // not OK_COLOUR\n}\n',
            "scenarios/buttons/press.json": '{"steps": []}\n',
            "scenarios/links/press.json": '{"steps": []}\n',
            "scenarios/icons/press.json": '{"steps": []}\n',
            "capture_goldens.sh": "#!/bin/sh\n",
            "rune-intui/src/ruwel/button.rs": "pub fn button() {}\n",
        }
        for rel, text in files.items():
            self.write(rel, text)
        self.fixtures = ["buttons", "icons", "links"]
        for fx in self.fixtures:
            self.write(f"out/jewel/{fx}/normal.tree.json", '{"key": null}\n')
            self.write(f"out/jewel/{fx}/steps_press.json", "[]\n")
            self.write(f"out/jewel/{fx}/fixture.json", "{}\n")
        self.headless()
        self.cache = golden_cache.Cache(self.root / "cache")
        self.log = self.root / "capture.log"
        self.capture = self.root / "fake_capture.py"
        self.capture.write_text(FAKE_CAPTURE)
        self.capture.chmod(0o755)

    def write(self, rel, text):
        p = self.root / rel
        p.parent.mkdir(parents=True, exist_ok=True)
        p.write_text(text)

    def headless(self, **changes):
        """Writes the headless record for the current oracle inputs."""
        inputs = provenance.oracle_inputs(self.root)
        rec = {"kind": "headless", "fixtures": self.fixtures, "inputs_sha256": provenance.combined(inputs), "inputs": inputs,
               "versions": {"jewel": "0.42.0", "compose": "1.12.1", "skiko": "0.150.1", "kotlin_stdlib": "2.3.0"},
               "jdk": {"version": "25.0.1"}, "fonts": {"a.jar!/fonts/inter/Inter.ttf": "00"}}
        rec.update(changes)
        self.write("out/jewel/provenance.json", json.dumps(rec))

    def keys(self, machine=MACHINE):
        return {fx: golden_cache.key_of(m) for fx, m in golden_cache.key_material(self.root, self.root / "out", machine).items()}

    def run(self, fresh=False, machine=MACHINE, captured_machine=None, colour=None, fail=False):
        """Runs the cache with the fake capture. Returns (status, captures made, log lines)."""
        if self.log.exists():
            self.log.unlink()
        env = {"FAKE_TESTS": str(pathlib.Path(__file__).resolve().parent), "FAKE_OUT": str(self.root / "out"),
               "FAKE_LOG": str(self.log), "FAKE_MACHINE": json.dumps(captured_machine or machine)}
        if colour:
            env["FAKE_COLOUR"] = colour
        if fail:
            env["FAKE_FAIL"] = "1"
        old = {k: os.environ.get(k) for k in [*env, "FAKE_COLOUR", "FAKE_FAIL"]}
        os.environ.update(env)
        lines = []
        try:
            status = golden_cache.run(self.root, self.root / "out", machine, self.capture, self.cache, fresh, lines.append)
        finally:
            for k, v in old.items():
                if v is None:
                    os.environ.pop(k, None)
                else:
                    os.environ[k] = v
        captures = self.log.read_text().split() if self.log.exists() else []
        return status, captures, lines

    def record(self):
        return json.loads((self.root / "out/jewel_screen/provenance.json").read_text())


class KeyTest(unittest.TestCase):
    def setUp(self):
        self.repo = Repo()
        self.before = self.repo.keys()

    def tearDown(self):
        shutil.rmtree(self.repo.root)

    def changed(self, machine=MACHINE):
        after = self.repo.keys(machine)
        return sorted(fx for fx in after if after[fx] != self.before[fx])

    def edit(self, rel, text="// changed\n"):
        self.repo.write(rel, (self.repo.root / rel).read_text() + text if (self.repo.root / rel).exists() else text)
        self.repo.headless()

    def test_every_fixture_has_its_own_key(self):
        self.assertEqual(3, len(set(self.before.values())))

    def test_shared_capture_code_changes_every_key(self):
        for rel in ["jewel-oracle/build.gradle.kts", "jewel-oracle/settings.gradle.kts",
                    "jewel-oracle/gradle/wrapper/gradle-wrapper.properties", "jewel-oracle/src/main/kotlin/Main.kt",
                    "jewel-oracle/src/main/kotlin/ring/OnScreenOracle.kt", "jewel-oracle/src/main/kotlin/ring/New.kt",
                    f"{FIX}/Fixture.kt", f"{FIX}/ControlStates.kt", "capture_goldens.sh"]:
            with self.subTest(rel):
                self.edit(rel)
                self.assertEqual(self.repo.fixtures, self.changed())
                self.before = self.repo.keys()

    def test_the_versions_in_the_headless_record_change_every_key(self):
        for change in [{"versions": {"jewel": "0.43.0", "compose": "1.12.1", "skiko": "0.150.1", "kotlin_stdlib": "2.3.0"}},
                       {"versions": {"jewel": "0.42.0", "compose": "1.13.0", "skiko": "0.150.1", "kotlin_stdlib": "2.3.0"}},
                       {"versions": {"jewel": "0.42.0", "compose": "1.12.1", "skiko": "0.151.0", "kotlin_stdlib": "2.3.0"}},
                       {"jdk": {"version": "25.0.2"}}, {"fonts": {"a.jar!/fonts/inter/Inter.ttf": "01"}}]:
            with self.subTest(change):
                self.repo.headless(**change)
                self.assertEqual(self.repo.fixtures, self.changed())
                self.repo.headless()

    def test_a_fixtures_own_files_change_only_its_key(self):
        self.edit("scenarios/icons/press.json", "\n")
        self.assertEqual(["icons"], self.changed())
        self.before = self.repo.keys()
        self.edit(f"{FIX}/IconsFixture.kt")
        self.assertEqual(["icons"], self.changed())
        self.before = self.repo.keys()
        self.repo.write("out/jewel/icons/normal.tree.json", '{"key": "moved"}\n')
        self.assertEqual(["icons"], self.changed())

    def test_snapshot_trees_change_no_key(self):
        # The comparator reads a snap's tree (#214); the on-screen oracle places controls by
        # normal.tree.json only, so a snap's tree does not change what it captures.
        self.repo.write("out/jewel/icons/real_press.tree.json", '{"key": "moved"}\n')
        self.assertEqual([], self.changed())

    def test_a_fixture_that_uses_another_fixtures_names_takes_its_file_too(self):
        self.edit(f"{FIX}/ButtonsFixture.kt")
        self.assertEqual(["buttons", "links"], self.changed())

    def test_each_machine_fact_changes_every_key(self):
        for path, value in [(("os", "version"), "27.3"), (("os", "name"), "Linux"), (("os", "arch"), "x86_64"),
                            (("display", "scale"), 1.0), (("display", "icc_sha256"), "bb" * 32), (("renderer", "api"), "OPENGL"),
                            (("scrollbars", "overlay"), True), (("scrollbars", "jump_to_spot"), False)]:
            with self.subTest(path):
                m = copy.deepcopy(MACHINE)
                m[path[0]][path[1]] = value
                self.assertEqual(self.repo.fixtures, self.changed(m))

    def test_ruwel_code_and_files_off_the_capture_path_change_no_key(self):
        for rel in ["rune-intui/src/ruwel/button.rs", "rune-intui/src/ruwel/new.rs", f"{FIX}/Registry.kt",
                    "jewel-oracle/src/main/kotlin/styling/StylingDump.kt", "README.md", "run_parity.sh"]:
            with self.subTest(rel):
                self.edit(rel)
                self.assertEqual([], self.changed())

    def test_a_stale_headless_run_is_refused(self):
        self.repo.write("scenarios/icons/press.json", '{"steps": [1]}\n')
        with self.assertRaises(SystemExit) as e:
            self.repo.keys()
        self.assertIn("stale", str(e.exception))


class RunTest(unittest.TestCase):
    def setUp(self):
        self.repo = Repo()

    def tearDown(self):
        shutil.rmtree(self.repo.root)

    def sources(self):
        return {fx: g["source"] for fx, g in self.repo.record()["goldens"].items()}

    def test_an_empty_cache_captures_every_fixture_once_and_stores_them(self):
        status, captures, _ = self.repo.run()
        self.assertEqual(0, status)
        # Every fixture is a miss: the capture runs once, without a fixture filter.
        self.assertEqual(["buttons,icons,links"], captures)
        self.assertEqual({"buttons": "capture", "icons": "capture", "links": "capture"}, self.sources())
        keys = self.repo.keys()
        for fx in self.repo.fixtures:
            e = self.repo.cache.entry(fx, keys[fx])
            self.assertTrue((e / "files/normal.png").is_file())
            self.assertTrue((e / "files/normal.json").is_file())
            self.assertEqual(keys[fx], golden_cache.key_of(json.loads((e / "key.json").read_text())))
            self.assertEqual(keys[fx], self.repo.record()["goldens"][fx]["key"])

    def test_a_full_hit_opens_no_window_and_restores_the_goldens(self):
        self.repo.run()
        shutil.rmtree(self.repo.root / "out/jewel_screen")
        status, captures, lines = self.repo.run()
        self.assertEqual(0, status)
        self.assertEqual([], captures)
        self.assertIn("goldens: all 3 fixtures from the cache; no window opens", lines)
        self.assertEqual({"buttons": "cache", "icons": "cache", "links": "cache"}, self.sources())
        for fx in self.repo.fixtures:
            self.assertTrue((self.repo.root / f"out/jewel_screen/{fx}/ok_hovered.png").is_file())
        # The record covers every fixture and passes the check that --skip-jewel runs.
        rec = self.repo.record()
        self.assertEqual(self.repo.fixtures, rec["fixtures"])
        self.assertEqual("on_screen", rec["kind"])
        self.assertEqual(0, provenance.check(self.repo.root / "out/jewel_screen/provenance.json", self.repo.root,
                                             out=io.StringIO(), kind="on_screen"))

    def test_a_miss_captures_only_that_fixture(self):
        self.repo.run()
        self.repo.write("scenarios/icons/press.json", '{"steps": [1]}\n')
        self.repo.headless()
        status, captures, _ = self.repo.run()
        self.assertEqual(0, status)
        self.assertEqual(["icons"], captures)
        self.assertEqual({"buttons": "cache", "icons": "capture", "links": "cache"}, self.sources())
        # The capture replaced out/jewel_screen; the hits were copied in after it.
        for fx in self.repo.fixtures:
            self.assertTrue((self.repo.root / f"out/jewel_screen/{fx}/normal.png").is_file())

    def test_a_ruwel_change_captures_nothing(self):
        self.repo.run()
        self.repo.write("rune-intui/src/ruwel/button.rs", "pub fn button() { changed() }\n")
        _, captures, _ = self.repo.run()
        self.assertEqual([], captures)

    def test_the_cache_is_never_used_on_another_machine(self):
        self.repo.run()
        other = copy.deepcopy(MACHINE)
        other["display"]["icc_sha256"] = "cc" * 32
        _, captures, _ = self.repo.run(machine=other)
        self.assertEqual(["buttons,icons,links"], captures)

    def test_a_changed_scrollbar_setting_is_never_a_hit(self):
        for setting, value in [("overlay", True), ("jump_to_spot", False)]:
            with self.subTest(setting):
                self.repo.run()
                other = copy.deepcopy(MACHINE)
                other["scrollbars"][setting] = value
                self.assertTrue(all(self.repo.cache.lookup(fx, k, other) is None for fx, k in self.repo.keys(other).items()))
                _, captures, _ = self.repo.run(machine=other)
                self.assertEqual(["buttons,icons,links"], captures)

    def test_an_entry_recorded_without_scrollbar_settings_is_not_used(self):
        self.repo.run()
        keys = self.repo.keys()
        rec_path = self.repo.cache.entry("icons", keys["icons"]) / "record.json"
        rec = json.loads(rec_path.read_text())
        del rec["scrollbars"]
        rec_path.write_text(json.dumps(rec))
        self.assertIsNone(self.repo.cache.lookup("icons", keys["icons"], MACHINE))

    def test_an_entry_whose_record_shows_another_machine_is_not_used(self):
        self.repo.run()
        keys = self.repo.keys()
        rec_path = self.repo.cache.entry("icons", keys["icons"]) / "record.json"
        rec = json.loads(rec_path.read_text())
        rec["display"]["scale"] = 1.0
        rec_path.write_text(json.dumps(rec))
        self.assertIsNone(self.repo.cache.lookup("icons", keys["icons"], MACHINE))
        _, captures, _ = self.repo.run()
        self.assertEqual(["icons"], captures)

    def test_a_capture_on_other_machine_facts_than_the_probe_is_not_stored(self):
        other = copy.deepcopy(MACHINE)
        other["renderer"]["api"] = "OPENGL"
        status, _, lines = self.repo.run(captured_machine=other)
        self.assertEqual(0, status)
        self.assertTrue(any(line.startswith("goldens: NOT STORED") for line in lines), lines)
        self.assertFalse((self.repo.root / "cache").exists() and any((self.repo.root / "cache").rglob("record.json")))

    def test_fresh_captures_everything_and_passes_when_the_cache_agrees(self):
        self.repo.run()
        status, captures, lines = self.repo.run(fresh=True)
        self.assertEqual(0, status)
        self.assertEqual(["buttons,icons,links"], captures)
        self.assertEqual({"buttons": "capture", "icons": "capture", "links": "capture"}, self.sources())
        self.assertEqual("same", self.repo.record()["goldens"]["icons"]["cache_check"])
        self.assertFalse(any("DRIFT" in line for line in lines))

    def test_fresh_fails_on_drift_and_names_the_fixture_and_frame(self):
        self.repo.run()
        status, _, lines = self.repo.run(fresh=True, colour="10,20,31,255")
        self.assertEqual(golden_cache.DRIFT, status)
        self.assertIn("GOLDEN DRIFT buttons/normal.png: 12 pixels differ from the cached golden", lines)
        self.assertIn("GOLDEN DRIFT links/ok_hovered.png: 12 pixels differ from the cached golden", lines)
        self.assertEqual("differs", self.repo.record()["goldens"]["buttons"]["cache_check"])

    def test_fresh_without_a_cache_entry_stores_it(self):
        status, _, _ = self.repo.run(fresh=True)
        self.assertEqual(0, status)
        self.assertEqual("no entry", self.repo.record()["goldens"]["buttons"]["cache_check"])
        _, captures, _ = self.repo.run()
        self.assertEqual([], captures)

    def test_a_failed_capture_fails_and_stores_nothing(self):
        status, _, _ = self.repo.run(fail=True)
        self.assertEqual(1, status)
        self.assertFalse((self.repo.root / "cache").exists())


class PixelTest(unittest.TestCase):
    def test_counts_differing_pixels(self):
        d = pathlib.Path(tempfile.mkdtemp())
        try:
            png(d / "a.png", 5, 2, [1, 2, 3, 255])
            png(d / "b.png", 5, 2, [1, 2, 3, 255])
            png(d / "c.png", 5, 2, [1, 2, 4, 255])
            png(d / "e.png", 4, 2, [1, 2, 3, 255])
            self.assertEqual(0, golden_cache.differing_pixels(d / "a.png", d / "b.png"))
            self.assertEqual(10, golden_cache.differing_pixels(d / "a.png", d / "c.png"))
            self.assertIsNone(golden_cache.differing_pixels(d / "a.png", d / "e.png"))
        finally:
            shutil.rmtree(d)

    def test_decodes_a_real_golden(self):
        # A PNG written by Java's ImageIO, with its filters, if a local run left one.
        found = sorted((REPO / "out/jewel_screen").glob("*/*.png"))[:1]
        if not found:
            self.skipTest("no golden in out/jewel_screen")
        w, h, rows = golden_cache.png_pixels(found[0])
        self.assertEqual(h, len(rows))
        self.assertEqual(w * 4, len(rows[0]))
        self.assertEqual(0, golden_cache.differing_pixels(found[0], found[0]))


class ShellTest(unittest.TestCase):
    """run_parity.sh with the cache, in a copy of the repository with stand-ins for Gradle,
    ImageMagick and Cargo (test_focus_modes.py). No window opens."""

    def test_a_second_run_captures_nothing_and_fresh_captures_again(self):
        import test_focus_modes
        repo = test_focus_modes.Repo()
        try:
            _, out = repo.run()
            calls = repo.gradle_calls()
            self.assertEqual(1, sum("machineProbe" in c for c in calls), calls)
            self.assertEqual(2, sum("onScreenOracle" in c for c in calls), out)
            self.assertIn("goldens buttons: fresh capture", out)
            repo.log.unlink()
            _, out = repo.run()
            self.assertEqual(0, sum("onScreenOracle" in c for c in repo.gradle_calls()), out)
            self.assertIn("no window opens", out)
            self.assertIn("goldens buttons: from the cache", out)
            self.assertTrue((repo.root / "out/jewel_screen/buttons/ok.png").is_file())
            repo.log.unlink()
            _, out = repo.run("--fresh")
            self.assertEqual(2, sum("onScreenOracle" in c for c in repo.gradle_calls()), out)
            self.assertIn("same as the cache", out)
        finally:
            repo.close()

    def test_run_parity_refuses_fresh_with_headless_or_skip_jewel(self):
        for args in (["--headless", "--fresh"], ["--skip-jewel", "--fresh"]):
            r = subprocess.run([str(REPO / "run_parity.sh"), *args], capture_output=True, text=True)
            self.assertEqual(2, r.returncode, r.stderr)


if __name__ == "__main__":
    unittest.main()

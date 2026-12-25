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
import unittest.mock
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
# FAKE_UNSTABLE lists fixtures that differ between the two runs: the fake names them in
# unstable.json and exits 4, as the real one does, but leaves their frames in place, so the cache
# must not rely on their absence. FAKE_UNSTABLE=- exits 4 with no list.
FAKE_CAPTURE = r'''#!/usr/bin/env python3
import json, os, pathlib, shutil, sys
sys.path.insert(0, os.environ["FAKE_TESTS"])
from test_golden_cache import png
out = pathlib.Path(os.environ["FAKE_OUT"])
all_fx = json.loads((out / "jewel/provenance.json").read_text())["fixtures"]
only = [f for f in os.environ.get("ORACLE_ONLY", "").split(",") if f] or all_fx
with open(os.environ["FAKE_LOG"], "a") as log:
    log.write(",".join(only) + "\n")
(out / "capture_a.log").write_text(f"log of {','.join(only)}\n")
if os.environ.get("FAKE_FAIL") in ("1", *only):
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
unstable = os.environ.get("FAKE_UNSTABLE")
# A name in `only:` is unstable in the group that it is in, and not in the others.
if unstable and unstable.startswith("only:"):
    unstable = unstable[5:] if unstable[5:] in only else None
if unstable:
    (out / "unstable" / only[0]).mkdir(parents=True, exist_ok=True)
    if unstable != "-":
        (screen / "unstable.json").write_text(json.dumps(unstable.split(",")))
    sys.exit(4)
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
            f"{FIX}/Registry.kt": "package fixtures\n\n// Every fixture.\nval FIXTURES: List<Fixture> = listOf(\n    ButtonsFixture,\n    LinksFixture,\n    IconsFixture,\n)\n",
            "jewel-oracle/src/main/kotlin/ring/StateCheck.kt": "fun check() {}\n",
            "jewel-oracle/src/main/kotlin/search/SpeedSearchDump.kt": "fun main() {}\n",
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
               "versions": {"jewel": "0.43.0", "jewel_source": "38b420a718f54c5cebcff747675051b7e3e1b9b3", "compose": "1.13.0-beta01",
                            "skiko": "0.156.0", "kotlin_stdlib": "2.3.0"},
               "jdk": {"version": "25.0.1"}, "fonts": {"a.jar!/fonts/inter/Inter.ttf": "00"}}
        rec.update(changes)
        self.write("out/jewel/provenance.json", json.dumps(rec))

    def keys(self, machine=MACHINE, log=None):
        material = golden_cache.key_material(self.root, self.root / "out", machine, log=log or (lambda m: None))
        return {fx: golden_cache.key_of(m) for fx, m in material.items()}

    def capture_inputs(self, uses=None, classpath=None, task=None, **changes):
        """Writes out/capture_inputs.json as `gradlew captureInputs` would for the current files.
        `uses` replaces the graph of source files (each reached file: the files it uses)."""
        o, f = "jewel-oracle/src/main/kotlin", FIX
        uses = uses or {
            f"{o}/ring/OnScreenOracle.kt": [f"{o}/Main.kt", f"{o}/ring/StateCheck.kt", f"{f}/Registry.kt", f"{f}/Fixture.kt"],
            f"{o}/Main.kt": [f"{f}/Registry.kt", f"{f}/Fixture.kt", f"{f}/ControlStates.kt"],
            f"{o}/ring/StateCheck.kt": [f"{f}/ControlStates.kt"],
            f"{f}/Registry.kt": [f"{f}/ButtonsFixture.kt", f"{f}/LinksFixture.kt", f"{f}/IconsFixture.kt", f"{f}/Fixture.kt"],
            f"{f}/Fixture.kt": [f"{f}/ControlStates.kt"], f"{f}/ControlStates.kt": [],
            f"{f}/ButtonsFixture.kt": [f"{f}/Fixture.kt"], f"{f}/LinksFixture.kt": [f"{f}/Fixture.kt", f"{f}/ButtonsFixture.kt"],
            f"{f}/IconsFixture.kt": [f"{f}/Fixture.kt"],
        }
        checked = {p: h for p, h in provenance.oracle_inputs(self.root).items() if not p.startswith("scenarios/")}
        ci = {"format": 1, "entries": ["ring.OnScreenOracleKt"],
              "sources": {p: {"sha256": checked[p], "uses": sorted(u)} for p, u in uses.items()},
              "classpath": classpath or ["org.jetbrains.jewel:jewel-ui:0.42.0 jewel-ui-0.42.0.jar", "file icons.jar sha256=00"],
              "task": task or {"mainClass": "ring.OnScreenOracleKt", "jvmArgs": ["--enable-native-access=ALL-UNNAMED"],
                               "systemProperties": {"oracle.focus": "none", "oracle.repoRoot": "<repo>"},
                               "launcher": {"version": "25.0.1", "vendor": "JetBrains"}},
              "checked": checked}
        ci.update(changes)
        self.write("out/capture_inputs.json", json.dumps(ci))

    def run(self, fresh=False, machine=MACHINE, captured_machine=None, colour=None, fail=False, unstable=None):
        """Runs the cache with the fake capture. Returns (status, captures made, log lines)."""
        if self.log.exists():
            self.log.unlink()
        env = {"FAKE_TESTS": str(pathlib.Path(__file__).resolve().parent), "FAKE_OUT": str(self.root / "out"),
               "FAKE_LOG": str(self.log), "FAKE_MACHINE": json.dumps(captured_machine or machine)}
        if colour:
            env["FAKE_COLOUR"] = colour
        if fail:
            env["FAKE_FAIL"] = "1" if fail is True else fail
        if unstable:
            env["FAKE_UNSTABLE"] = unstable
        old = {k: os.environ.get(k) for k in [*env, "FAKE_COLOUR", "FAKE_FAIL", "FAKE_UNSTABLE"]}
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
                    "jewel-oracle/jewel.properties", "jewel-oracle/gradle.properties",
                    "jewel-oracle/gradle/wrapper/gradle-wrapper.properties", "jewel-oracle/src/main/kotlin/Main.kt",
                    "jewel-oracle/src/main/kotlin/ring/OnScreenOracle.kt", "jewel-oracle/src/main/kotlin/ring/New.kt",
                    f"{FIX}/Fixture.kt", f"{FIX}/ControlStates.kt", "capture_goldens.sh"]:
            with self.subTest(rel):
                self.edit(rel)
                self.assertEqual(self.repo.fixtures, self.changed())
                self.before = self.repo.keys()

    def test_the_versions_in_the_headless_record_change_every_key(self):
        base = {"jewel": "0.43.0", "jewel_source": "38b420a718f54c5cebcff747675051b7e3e1b9b3", "compose": "1.13.0-beta01", "skiko": "0.156.0", "kotlin_stdlib": "2.3.0"}
        for change in [{"versions": dict(base, jewel="0.44.0")},
                       # Jewel built from another commit, at the same version.
                       {"versions": dict(base, jewel_source="0123456789abcdef0123456789abcdef01234567")},
                       # Jewel from Maven Central instead of from source.
                       {"versions": dict(base, jewel_source=None)},
                       {"versions": dict(base, compose="1.13.0")},
                       {"versions": dict(base, skiko="0.157.0")},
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

    def test_a_fixtures_observation_entries_change_only_its_key(self):
        # The on-screen check reads the behaviour entries with Ruwel's value (#210): changing one
        # recaptures its fixture; other entries change no key.
        def entries(*es):
            # Each entry in its fixture's file of parity/allowed/; the pixel entry's "ok" is a buttons control.
            files = {"shared": []}
            for e in es:
                files.setdefault(e["target"].get("fixture", "buttons"), []).append(e)
            for fx, group in files.items():
                self.repo.write(f"parity/allowed/{fx}.json", json.dumps({"version": 1, "entries": group}))
        tab = {"id": "tab", "check": "behaviour", "target": {"fixture": "links", "scenario": "s", "step": 1, "field": "f"}, "allow": {"rune": []}}
        entries(tab)
        before = self.repo.keys()
        entries(dict(tab, allow={"rune": [1]}))
        after = self.repo.keys()
        self.assertNotEqual(before["links"], after["links"])
        self.assertEqual((before["buttons"], before["icons"]), (after["buttons"], after["icons"]))
        entries(dict(tab, allow={"rune": [1]}), {"id": "px", "check": "pixels", "target": {"component": "ok", "scene": "n", "field": "chrome_ratio"}, "allow": {"max": 0.1}},
                {"id": "exact", "check": "behaviour", "target": {"fixture": "buttons", "scenario": "s", "step": 1, "field": "f"}, "allow": {"max": 1}})
        self.assertEqual(after, self.repo.keys())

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


class ReachableKeyTest(unittest.TestCase):
    """The shared part from `gradlew captureInputs` (issue #226): only what the on-screen oracle reaches."""

    def setUp(self):
        self.repo = Repo()
        self.repo.capture_inputs()
        self.before = self.repo.keys()

    def tearDown(self):
        shutil.rmtree(self.repo.root)

    def changed(self, **capture_inputs):
        self.repo.capture_inputs(**capture_inputs)
        after = self.repo.keys()
        return sorted(fx for fx in after if after[fx] != self.before[fx])

    def edit(self, rel, text="// changed\n"):
        self.repo.write(rel, (self.repo.root / rel).read_text() + text if (self.repo.root / rel).exists() else text)
        self.repo.headless()

    def test_the_shared_part_is_what_the_capture_reaches(self):
        m = golden_cache.key_material(self.repo.root, self.repo.root / "out", MACHINE, log=lambda m: None)["buttons"]
        self.assertEqual("reachable", m["shared"]["mode"])
        self.assertEqual(["jewel-oracle/src/main/kotlin/Main.kt", f"{FIX}/ControlStates.kt", f"{FIX}/Fixture.kt",
                          "jewel-oracle/src/main/kotlin/ring/OnScreenOracle.kt", "jewel-oracle/src/main/kotlin/ring/StateCheck.kt"],
                         list(m["shared"]["sources"]))

    def test_files_the_capture_does_not_reach_change_no_key(self):
        for rel in ["jewel-oracle/src/main/kotlin/search/SpeedSearchDump.kt", "jewel-oracle/src/main/kotlin/styling/StylingDump.kt",
                    "jewel-oracle/src/main/kotlin/ring/MachineProbe.kt", "jewel-oracle/build.gradle.kts",
                    "jewel-oracle/settings.gradle.kts", "jewel-oracle/gradle/wrapper/gradle-wrapper.properties",
                    "rune-intui/src/ruwel/button.rs", "README.md"]:
            with self.subTest(rel):
                self.edit(rel)
                self.assertEqual([], self.changed())

    def test_a_change_to_a_reached_file_changes_every_key(self):
        for rel in ["jewel-oracle/src/main/kotlin/ring/StateCheck.kt", "jewel-oracle/src/main/kotlin/ring/OnScreenOracle.kt",
                    "jewel-oracle/src/main/kotlin/Main.kt", f"{FIX}/Fixture.kt", f"{FIX}/ControlStates.kt", "capture_goldens.sh"]:
            with self.subTest(rel):
                self.edit(rel)
                self.assertEqual(self.repo.fixtures, self.changed())
                self.before = self.repo.keys()

    def test_an_image_in_assets_changes_every_key(self):
        # The oracle loads assets/ from its classpath (GotItImage), which the class graph does not show.
        for text in ["image one", "image two"]:
            with self.subTest(text):
                self.edit("assets/got_it_image.png", text)
                self.assertEqual(self.repo.fixtures, self.changed())
                self.before = self.repo.keys()

    def test_a_newly_reached_file_changes_every_key(self):
        o = "jewel-oracle/src/main/kotlin"
        self.edit(f"{o}/ring/New.kt", "fun helper() {}\n")
        self.assertEqual([], self.changed())
        self.repo.capture_inputs()
        uses = json.loads((self.repo.root / "out/capture_inputs.json").read_text())["sources"]
        graph = {p: s["uses"] for p, s in uses.items()}
        graph[f"{o}/ring/StateCheck.kt"] = graph[f"{o}/ring/StateCheck.kt"] + [f"{o}/ring/New.kt"]
        graph[f"{o}/ring/New.kt"] = []
        self.assertEqual(self.repo.fixtures, self.changed(uses=graph))

    def test_the_classpath_and_the_task_change_every_key(self):
        task = {"mainClass": "ring.OnScreenOracleKt", "jvmArgs": ["--enable-native-access=ALL-UNNAMED"],
                "systemProperties": {"oracle.focus": "none", "oracle.repoRoot": "<repo>"}, "launcher": {"version": "25.0.1", "vendor": "JetBrains"}}
        for name, change in [
            ("dependency version", {"classpath": ["org.jetbrains.jewel:jewel-ui:0.43.0 jewel-ui-0.43.0.jar", "file icons.jar sha256=00"]}),
            ("file dependency", {"classpath": ["org.jetbrains.jewel:jewel-ui:0.42.0 jewel-ui-0.42.0.jar", "file icons.jar sha256=01"]}),
            ("JVM argument", {"task": dict(task, jvmArgs=["--enable-native-access=ALL-UNNAMED", "-Xmx2g"])}),
            ("system property", {"task": dict(task, systemProperties={"oracle.focus": "none", "oracle.repoRoot": "<repo>", "skiko.renderApi": "SOFTWARE"})}),
            ("launcher", {"task": dict(task, launcher={"version": "25.0.2", "vendor": "JetBrains"})}),
            ("Compose compiler setting", {"task": dict(task, kotlinCompiler={"compose": {"featureFlags": ["StrongSkipping"]}})}),
        ]:
            with self.subTest(name):
                self.assertEqual(self.repo.fixtures, self.changed(**change))

    def test_a_fixtures_own_files_change_only_its_key_and_its_users(self):
        self.edit(f"{FIX}/IconsFixture.kt")
        self.assertEqual(["icons"], self.changed())
        self.before = self.repo.keys()
        # Links uses the buttons fixture (in the class graph and in the source).
        self.edit(f"{FIX}/ButtonsFixture.kt")
        self.assertEqual(["buttons", "links"], self.changed())

    def test_a_fixture_that_uses_another_only_in_the_class_graph_takes_its_file(self):
        # Icons names nothing of links in its source, but its classes use the links fixture.
        uses = json.loads((self.repo.root / "out/capture_inputs.json").read_text())["sources"]
        graph = {p: s["uses"] for p, s in uses.items()}
        graph[f"{FIX}/IconsFixture.kt"] = graph[f"{FIX}/IconsFixture.kt"] + [f"{FIX}/LinksFixture.kt"]
        self.repo.capture_inputs(uses=graph)
        self.before = self.repo.keys()
        self.edit(f"{FIX}/LinksFixture.kt")
        self.assertEqual(["icons", "links"], self.changed(uses=graph))

    def test_a_fixture_file_that_shared_code_uses_is_shared(self):
        o = "jewel-oracle/src/main/kotlin"
        uses = json.loads((self.repo.root / "out/capture_inputs.json").read_text())["sources"]
        graph = {p: s["uses"] for p, s in uses.items()}
        graph[f"{o}/Main.kt"] = graph[f"{o}/Main.kt"] + [f"{FIX}/IconsFixture.kt"]
        self.repo.capture_inputs(uses=graph)
        self.before = self.repo.keys()
        self.edit(f"{FIX}/IconsFixture.kt")
        self.assertEqual(self.repo.fixtures, self.changed(uses=graph))

    def test_adding_a_fixture_to_the_registry_changes_no_other_key(self):
        self.edit(f"{FIX}/Registry.kt", "")
        self.repo.write(f"{FIX}/Registry.kt", (self.repo.root / f"{FIX}/Registry.kt").read_text().replace("IconsFixture,", "IconsFixture,\n    NewFixture,"))
        self.repo.write(f"{FIX}/NewFixture.kt", 'object NewFixture : Fixture {\n    override val name = "new"\n}\n')
        self.repo.headless()
        self.assertEqual([], self.changed())

    def test_a_registry_with_more_than_the_list_is_shared(self):
        self.edit(f"{FIX}/Registry.kt", "fun helper() = 1\n")
        self.assertEqual(self.repo.fixtures, self.changed())
        # It uses every fixture file, so those are shared now too.
        self.before = self.repo.keys()
        self.edit(f"{FIX}/IconsFixture.kt")
        self.assertEqual(self.repo.fixtures, self.changed())

    def test_a_registry_that_names_an_unknown_object_is_shared(self):
        text = (self.repo.root / f"{FIX}/Registry.kt").read_text()
        self.repo.write(f"{FIX}/Registry.kt", text.replace("IconsFixture,", "IconsFixture,\n    Helper,"))
        self.repo.headless()
        self.assertEqual(self.repo.fixtures, self.changed())


class FallbackTest(unittest.TestCase):
    """Without usable capture inputs the shared part is every shared oracle input, never less."""

    def setUp(self):
        self.repo = Repo()

    def tearDown(self):
        shutil.rmtree(self.repo.root)

    def material(self):
        lines = []
        m = golden_cache.key_material(self.repo.root, self.repo.root / "out", MACHINE, log=lines.append)["buttons"]
        return m, lines

    def assert_broad(self, reason):
        m, lines = self.material()
        self.assertEqual("broad", m["shared"]["mode"])
        self.assertEqual(1, len(lines), lines)
        self.assertIn("falls back to every shared oracle input", lines[0])
        self.assertIn(reason, lines[0])
        # Every oracle input that is not a fixture's own file, a scenario, the registry or styling/.
        files = m["shared"]["files"]
        for rel in ["jewel-oracle/build.gradle.kts", "jewel-oracle/src/main/kotlin/Main.kt", "jewel-oracle/src/main/kotlin/ring/StateCheck.kt",
                    "jewel-oracle/src/main/kotlin/search/SpeedSearchDump.kt", f"{FIX}/Fixture.kt", "capture_goldens.sh"]:
            self.assertIn(rel, files)
        return m

    def test_missing(self):
        self.assert_broad("is missing")

    def test_stale(self):
        self.repo.capture_inputs()
        self.repo.write("jewel-oracle/src/main/kotlin/ring/StateCheck.kt", "fun check() { changed() }\n")
        self.repo.headless()
        self.assert_broad("is stale: changed since it was made: jewel-oracle/src/main/kotlin/ring/StateCheck.kt")

    def test_a_new_file_makes_it_stale(self):
        self.repo.capture_inputs()
        self.repo.write("jewel-oracle/src/main/kotlin/ring/New.kt", "fun helper() {}\n")
        self.repo.headless()
        self.assert_broad("is stale")

    def test_broken(self):
        for name, write in [("cannot be read", lambda: self.repo.write("out/capture_inputs.json", "{")),
                            ("another format", lambda: self.repo.capture_inputs(format=0)),
                            ("incomplete", lambda: self.repo.capture_inputs(classpath=[], sources={})),
                            ("inconsistent", lambda: self.repo.capture_inputs(uses={"jewel-oracle/src/main/kotlin/Main.kt": ["nowhere.kt"]}))]:
            with self.subTest(name):
                write()
                self.assert_broad(name)

    def test_the_fallback_key_differs_from_the_reachable_key(self):
        broad = self.repo.keys()
        self.repo.capture_inputs()
        self.assertTrue(all(broad[fx] != k for fx, k in self.repo.keys().items()))

    def test_a_run_says_that_it_falls_back(self):
        _, _, lines = self.repo.run()
        self.assertTrue(any("falls back to every shared oracle input" in line for line in lines), lines)


class RealCaptureInputsTest(unittest.TestCase):
    """The file that `./gradlew captureInputs` wrote in this checkout, if a run left one."""

    def test_lists_the_capture_code_and_not_the_headless_tools(self):
        ci, why = golden_cache.capture_inputs(REPO, REPO / "out/capture_inputs.json")
        if not ci:
            self.skipTest(why)
        o = "jewel-oracle/src/main/kotlin"
        for rel in ["ring/OnScreenOracle.kt", "ring/StateCheck.kt", "ring/ScreenCapture.kt", "ring/FocusHelper.kt",
                    "Popups.kt", "DerivedKeys.kt", "Main.kt", "fixtures/Fixture.kt", "fixtures/ControlStates.kt"]:
            self.assertIn(f"{o}/{rel}", ci["sources"])
        for rel in ["styling/StylingDump.kt", "ring/MachineProbe.kt", "ring/RasterEvidence.kt", "ring/RingProbe.kt"]:
            self.assertNotIn(f"{o}/{rel}", ci["sources"])
        self.assertEqual(["ring.OnScreenOracleKt"], ci["entries"])
        self.assertIn("--enable-native-access=ALL-UNNAMED", ci["task"]["jvmArgs"])
        # A Maven coordinate when Jewel comes from Maven, a jar's name and hash when it is built from source.
        jewel = ("org.jetbrains.jewel:jewel-int-ui-standalone:", "file int-ui-standalone-0")
        self.assertTrue(any(c.startswith(jewel) for c in ci["classpath"]), ci["classpath"])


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

    def test_a_clocked_fixture_is_captured_and_marked_as_a_scene_on_screen(self):
        # Clocked fixtures (#247) are captured on screen like the others, as a paused test's scene
        # on the window's canvas, and the record says so.
        self.repo.write("out/jewel/icons/fixture.json", '{"clocked": true}\n')
        self.assertEqual(["buttons", "icons", "links"], sorted(self.repo.keys()))
        status, captures, _ = self.repo.run()
        self.assertEqual(0, status)
        self.assertEqual(["buttons,icons,links"], captures)
        self.assertEqual({"buttons": "capture", "icons": "capture", "links": "capture"}, self.sources())
        goldens = self.repo.record()["goldens"]
        self.assertEqual("on_screen_scene", goldens["icons"]["method"])
        self.assertNotIn("method", goldens["buttons"])
        # From the cache too.
        status, captures, _ = self.repo.run()
        self.assertEqual(([], "on_screen_scene"), (captures, self.repo.record()["goldens"]["icons"]["method"]))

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

    def test_a_change_the_capture_does_not_reach_captures_nothing(self):
        self.repo.capture_inputs()
        self.repo.run()
        self.repo.write("jewel-oracle/src/main/kotlin/search/SpeedSearchDump.kt", "fun main() { dump() }\n")
        self.repo.headless()
        self.repo.capture_inputs()
        _, captures, _ = self.repo.run()
        self.assertEqual([], captures)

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

    def test_a_failed_capture_loses_only_its_group(self):
        with unittest.mock.patch.object(golden_cache, "GROUP", 1):
            status, captures, lines = self.repo.run(fail="icons")
            self.assertEqual((1, ["buttons", "icons"]), (status, captures))
            self.assertIn("goldens: 2 of 3 captures are left", lines)
            self.assertEqual("log of buttons\nlog of icons\n", (self.repo.root / "out/capture_a.log").read_text())
            status, captures, _ = self.repo.run()
        self.assertEqual((0, ["icons", "links"]), (status, captures))
        self.assertEqual({"buttons": "cache", "icons": "capture", "links": "capture"}, self.sources())
        self.assertEqual(["buttons", "icons", "links"], sorted(d.name for d in (self.repo.root / "out/jewel_screen").iterdir() if d.is_dir()))

    def test_an_unstable_fixture_does_not_stop_the_groups_after_it(self):
        with unittest.mock.patch.object(golden_cache, "GROUP", 1):
            status, captures, _ = self.repo.run(unstable="only:buttons")
            self.assertEqual((1, ["buttons", "icons", "links"]), (status, captures))
            self.assertTrue((self.repo.root / "out/unstable/buttons").is_dir())
            shutil.rmtree(self.repo.root / "cache")
            shutil.rmtree(self.repo.root / "out/unstable")
            self.assertEqual(1, self.repo.run(unstable="only:buttons", fail="icons")[0])
            self.assertTrue((self.repo.root / "out/unstable/buttons").is_dir(), "also when a later group fails")
            status, captures, _ = self.repo.run()
        self.assertEqual((0, ["buttons", "icons", "links"]), (status, captures))

    def test_an_unstable_fixture_fails_the_run_and_is_never_stored(self):
        # #690: the stable fixtures of the same capture are stored, so the next run captures only
        # the unstable one. Its frames are still on disk, and must not reach the cache.
        status, captures, lines = self.repo.run(unstable="icons")
        self.assertEqual(1, status)
        self.assertEqual(["buttons,icons,links"], captures)
        keys = self.repo.keys()
        self.assertFalse(self.repo.cache.entry("icons", keys["icons"]).exists())
        self.assertFalse((self.repo.root / "out/jewel_screen/icons").exists())
        for fx in ("buttons", "links"):
            self.assertTrue((self.repo.cache.entry(fx, keys[fx]) / "files/normal.png").is_file())
        self.assertTrue(self.repo.record()["goldens"]["icons"]["unstable"])
        self.assertFalse(self.repo.record()["goldens"]["icons"]["stored"])
        self.assertIn("goldens icons: UNSTABLE, not stored, key " + keys["icons"][:16], lines)
        # The record lists only the fixtures that have goldens.
        self.assertEqual(["buttons", "links"], self.repo.record()["fixtures"])
        status, captures, _ = self.repo.run()
        self.assertEqual(0, status)
        self.assertEqual(["icons"], captures)

    def test_an_unstable_fixture_is_not_stored_by_a_fresh_run_either(self):
        status, _, _ = self.repo.run(fresh=True, unstable="buttons,links")
        self.assertEqual(1, status)
        keys = self.repo.keys()
        self.assertFalse(self.repo.cache.entry("buttons", keys["buttons"]).exists())
        self.assertFalse(self.repo.cache.entry("links", keys["links"]).exists())
        self.assertTrue(self.repo.cache.entry("icons", keys["icons"]).exists())

    def test_an_unstable_fresh_capture_drops_the_cached_entry_so_the_next_run_captures_it(self):
        # A fresh run that finds a cached fixture unstable must not leave the old entry usable:
        # the next ordinary run would restore it and pass without capturing it again.
        self.repo.run()
        keys = self.repo.keys()
        self.assertTrue(self.repo.cache.entry("icons", keys["icons"]).exists())
        status, _, lines = self.repo.run(fresh=True, unstable="icons")
        self.assertEqual(1, status)
        self.assertFalse(self.repo.cache.entry("icons", keys["icons"]).exists())
        self.assertIn("goldens icons: UNSTABLE, dropped the cached entry at key " + keys["icons"][:16], lines)
        status, captures, _ = self.repo.run()
        self.assertEqual(0, status)
        self.assertEqual(["icons"], captures)

    def test_an_unstable_capture_that_names_no_fixture_stores_nothing(self):
        status, _, lines = self.repo.run(unstable="-")
        self.assertEqual(1, status)
        self.assertFalse((self.repo.root / "cache").exists())
        self.assertIn("goldens: the on-screen capture reported unstable fixtures, but not which ones it captured", lines)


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

    def test_capture_goldens_keeps_the_stable_fixtures_and_names_the_unstable_ones(self):
        # #690: capture_goldens.sh itself, with a Gradle stand-in that captures two fixtures and an
        # ImageMagick stand-in that finds a difference in one frame of `icons`.
        import test_focus_modes
        root = pathlib.Path(tempfile.mkdtemp())
        try:
            shutil.copy(REPO / "capture_goldens.sh", root)
            test_focus_modes.executable(root / "jewel-oracle/gradlew", """#!/bin/sh
for a in "$@"; do case "$a" in -PoracleArgs=*) o=${a#-PoracleArgs=}; o=${o%% *}
  for fx in buttons icons; do mkdir -p "$o/$fx"; echo png > "$o/$fx/ok.png"; echo "$o" > "$o/$fx/hover.png"; done
  echo '{"fixtures": ["buttons", "icons"]}' > "$o/provenance.json" ;; esac; done
""")
            test_focus_modes.executable(root / "bin/magick", """#!/bin/sh
case "$4" in */icons/hover.png) echo 7 >&2 ;; *) echo 0 >&2 ;; esac
""")
            env = {"PATH": f"{root / 'bin'}:/usr/bin:/bin", "HOME": str(root), "JAVA_HOME": "/nonexistent"}
            r = subprocess.run(["sh", str(root / "capture_goldens.sh")], capture_output=True, text=True, env=env, timeout=60)
            self.assertEqual(4, r.returncode, r.stdout + r.stderr)
            self.assertIn("UNSTABLE icons/hover.png (7 px differ)", r.stdout)
            screen = root / "out/jewel_screen"
            self.assertEqual(["icons"], json.loads((screen / "unstable.json").read_text()))
            self.assertTrue((screen / "buttons/ok.png").is_file())
            self.assertFalse((screen / "icons").exists())
            self.assertTrue((screen / "provenance.json").is_file())
            # Both captures of the frame that differs stay, and nothing else.
            kept = root / "out/unstable"
            self.assertEqual(["icons/hover-a.png", "icons/hover-b.png"], sorted(str(f.relative_to(kept)) for f in kept.rglob("*.png")))
            for run in "ab":
                self.assertTrue((kept / f"icons/hover-{run}.png").read_text().endswith(f"jewel_screen_{run}\n"))
            # The next capture starts without them.
            test_focus_modes.executable(root / "bin/magick", "#!/bin/sh\necho 0 >&2\n")
            r = subprocess.run(["sh", str(root / "capture_goldens.sh")], capture_output=True, text=True, env=env, timeout=60)
            self.assertEqual(0, r.returncode, r.stdout + r.stderr)
            self.assertFalse(kept.exists())
            self.assertFalse((root / "out/jewel_screen_a").exists() or (root / "out/jewel_screen_b").exists())
        finally:
            shutil.rmtree(root, ignore_errors=True)

    def test_capture_goldens_flags_a_frame_that_only_run_b_wrote(self):
        # Review of #738: run b wrote a frame that run a did not, so there is nothing to compare it
        # with, and its fixture must not count as stable.
        import test_focus_modes
        root = pathlib.Path(tempfile.mkdtemp())
        try:
            shutil.copy(REPO / "capture_goldens.sh", root)
            test_focus_modes.executable(root / "jewel-oracle/gradlew", """#!/bin/sh
for a in "$@"; do case "$a" in -PoracleArgs=*) o=${a#-PoracleArgs=}; o=${o%% *}
  for fx in buttons icons; do mkdir -p "$o/$fx"; echo png > "$o/$fx/ok.png"; done
  case "$o" in *_b) echo png > "$o/icons/extra.png" ;; esac
  echo '{"fixtures": ["buttons", "icons"]}' > "$o/provenance.json" ;; esac; done
""")
            test_focus_modes.executable(root / "bin/magick", "#!/bin/sh\necho 0 >&2\n")
            env = {"PATH": f"{root / 'bin'}:/usr/bin:/bin", "HOME": str(root), "JAVA_HOME": "/nonexistent"}
            r = subprocess.run(["sh", str(root / "capture_goldens.sh")], capture_output=True, text=True, env=env, timeout=60)
            self.assertEqual(4, r.returncode, r.stdout + r.stderr)
            self.assertIn("UNSTABLE icons/extra.png (only in run b px differ)", r.stdout)
            self.assertEqual(["icons"], json.loads((root / "out/jewel_screen/unstable.json").read_text()))
            self.assertTrue((root / "out/jewel_screen/buttons/ok.png").is_file())
            self.assertEqual(["extra-b.png"], [f.name for f in (root / "out/unstable").rglob("*.png")])
        finally:
            shutil.rmtree(root, ignore_errors=True)

    def test_run_parity_refuses_fresh_with_headless_or_skip_jewel(self):
        for args in (["--headless", "--fresh"], ["--skip-jewel", "--fresh"]):
            r = subprocess.run([str(REPO / "run_parity.sh"), *args], capture_output=True, text=True)
            self.assertEqual(2, r.returncode, r.stderr)


if __name__ == "__main__":
    unittest.main()

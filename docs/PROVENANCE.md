# Provenance of parity runs

Every run that writes parity outputs also writes a `provenance.json` next to them. The record says
which sources, which versions and which machine made the outputs. With it, `./run_parity.sh
--skip-jewel` can refuse to reuse Jewel outputs that no longer match the oracle sources, and the
report says what was compared with what.

```mermaid
flowchart LR
  subgraph full["./run_parity.sh"]
    G["Gradle run<br/>(headless oracle)"] --> PJ["out/jewel/provenance.json"]
    C["capture_goldens.sh<br/>(on-screen oracle)"] --> PS["out/jewel_screen/provenance.json"]
  end
  subgraph skip["./run_parity.sh --skip-jewel"]
    K["tools/provenance.py check<br/>prints both records, hashes the inputs again"]
  end
  PJ --> K
  PS --> K
  R["Rune renders"] --> PR["out/rune/provenance.json<br/>(tools/provenance.py rune)"]
  PJ & PS & PR --> P["parity comparator"] --> RJ["report.json: provenance"] --> N["ci/nightly_summary.py<br/>one line"]
```

## Where the records come from

| Record | Written by | When |
| --- | --- | --- |
| `out/jewel/provenance.json` | `jewel-oracle/src/main/kotlin/Provenance.kt`, called by `Main.kt` | at the end of the Gradle `run` (the headless oracle) |
| `out/jewel/styling.provenance.json` | `styling/StylingDump.kt`, the `dumpStyling` task | after the styling dump; it also pins the `styling_*.json` files it wrote (`outputs`) |
| `out/jewel_screen/provenance.json` | the same code, called by `ring/OnScreenOracle.kt`, then `tools/golden_cache.py` | when the last on-screen window closes; `capture_goldens.sh` keeps the record of the first of its two captures. `tools/golden_cache.py` then rewrites it to cover every fixture, captured or taken from the golden cache (see below) |
| `out/rune/provenance.json` | `tools/provenance.py rune`, called by `run_parity.sh` | after the Rune renders |

An oracle run deletes its old record first and writes the new one last. A run that fails part way
therefore leaves no record, and `--skip-jewel` refuses to reuse its outputs.

## What a Jewel record holds

| Field | Content |
| --- | --- |
| `kind` | `headless` (the Compose test runner) or `on_screen` (real windows) |
| `time` | when the run finished, in UTC |
| `fixtures` | the fixtures the run wrote |
| `scenario_root` | the scenario directory the run read |
| `consumed` | other oracle outputs the run read, with their sha256: for the on-screen oracle, the headless `normal.tree.json` files it takes control positions from, and the `steps_*.json` files it takes the expected focus from |
| `outputs` | files the run wrote that the check pins, with their sha256: for the styling dump, its `styling_*.json` files |
| `observation_entries` | on-screen oracle only: by fixture, the behaviour entries of the allowed differences (every file in `parity/allowed/`) that give Ruwel's value, sorted by id. These are the entries the observation check read (#210): one of them can explain why Jewel on screen observes what the headless run doesn't |
| `versions` | Jewel, Compose (`ui-desktop`), Skiko and the Kotlin standard library, read from the jars on the oracle's classpath (see below). `jewel_source` is the intellij-community commit that Jewel was built from, or `null` when Jewel came from Maven Central (see "Which Jewel") |
| `git` | the repository commit, and `dirty`: whether the oracle sources or scenarios had uncommitted changes |
| `inputs`, `inputs_sha256` | the sha256 of every oracle input, and one hash over all of them (see below) |
| `jdk`, `os` | JDK version, vendor and VM; OS name, version and architecture |
| `display` | the scale the pixels were made at, and where that number comes from; for the on-screen oracle also `icc_sha256`, the sha256 of the screen's ICC profile |
| `scrollbars` | on-screen oracle only: the two macOS settings that Jewel's theme follows for its scrollbar style. `overlay` is true when the system's preferred scroller style is overlay ("Show scroll bars" resolved by the system, which can depend on the pointing device). `jump_to_spot` is true when "Click in the scroll bar to" is "Jump to the spot that's clicked". The oracle reads both through Jewel's `ScrollbarHelper`, so they are the values that Jewel uses |
| `popups` | how Jewel drew its popups (#388, [NATIVE_POPUPS.md](NATIVE_POPUPS.md)): `mode` is `native` when `JewelFlags.useCustomPopupRenderer` was on (each popup a window of its own) and `in_window` when it was off; `renderer` says what drew them (the headless oracle: Compose's in-window popup, placed as the native one; the on-screen oracle: Jewel's `JDialogRenderer`); `interop_blending` is the `compose.interop.blending` property, which `JDialogRenderer` needs on this JDK |
| `renderer` | `api`: `SOFTWARE` for the headless runner, Compose's render API (`METAL` on macOS) for the on-screen oracle; `info`: Skiko's description of the GPU and backend, when the window offers one; `capture` (on-screen oracle only): how the pixels were read from the screen (see `docs/ON_SCREEN_CAPTURE.md`) |
| `fonts` | the sha256 of every font file in the jars on the classpath, Jewel's Inter and JetBrains Mono (`fonts/inter/`, `fonts/jetbrains-mono/`) |

The oracle finds these jars in two ways. It reads `java.class.path`, and it also asks its class
loader: for the jars of one Jewel, one Compose and one Skiko class, and for every jar with a
manifest. Under Gradle's `test` task, `java.class.path` may not list the dependency jars, so the
class loader alone must find them. `ProvenanceTest` checks this with an empty `java.class.path`.

The Rune record holds the same kind of facts: `git`, `rune.revision` (the `vendor/rune` commit),
`rune.patch_applied` (whether `rune-on_focus_change.patch` is applied: `true`, `false` or `null` when
unknown), `rune.patches` (the same for every patch `setup.sh` applies, by file name), `rustc`, `os`, `gpu` (the adapter Rune's headless renderer picks, from `rune-intui
--gpu-info`; `null` without a usable GPU), `display.scale` and `fonts` (Rune's bundled fonts in
`vendor/rune/crates/rune/assets/`).

### Fields only the on-screen oracle on macOS fills

The headless oracle and the Rune side run anywhere. These fields have their real value only in
`out/jewel_screen/provenance.json`, written on macOS with a display, so only the nightly run on the
Mac runner checks them:

- `renderer.api` = `METAL` and `renderer.info` (the GPU Skiko renders on);
- `display.scale` from the window's screen transform (2.0 on a Retina display), not from a setting;
- `os` for the machine the goldens come from.

### The golden cache

`./run_parity.sh` takes most on-screen goldens from a cache (`tools/golden_cache.py`, see
[GOLDEN_CACHE.md](GOLDEN_CACHE.md)). After the cache step, `out/jewel_screen/provenance.json` lists every
fixture. It keeps the machine facts and versions of the capture, or of a cache entry when nothing
was captured (the key makes them the same). It holds the current oracle inputs and the hashes of
every fixture's headless tree and steps, so `--skip-jewel` checks it as before. It also has
`goldens`: for each fixture, `source` (`cache` or `capture`), the cache `key`, and `captured` (the
time of the cached capture) or `stored` and, with `--fresh`, `cache_check` (`same`, `differs` or
`no entry`).

The shared capture code in the key comes from `./gradlew captureInputs`, which writes
`out/capture_inputs.json`. It holds:

- `entries`: the main class of `onScreenOracle`, where the search starts;
- `sources`: each oracle source file that the on-screen oracle reaches, with its `sha256` and the
  files it `uses`. The task finds the references with `jdeps` (from the JDK of the task), the inline
  functions in Kotlin's `SourceDebugExtension` attribute, class names in string constants, and the
  names of `const val` constants in the source text. It maps a class to its file by its package and
  its `SourceFile` attribute; a nested class goes with its top-level class;
- `classpath`: the resolved classpath of the task, one line per entry: the module coordinates and
  version with the file name, or the sha256 of a file or directory that is not a module;
- `task`: the main class, JVM arguments, system properties, heap sizes, encoding, working directory
  and Java launcher (version and vendor) of `onScreenOracle`, and in `kotlinCompiler` the options of
  `compileKotlin`, its compiler plugins (such as the Compose compiler) and the Compose compiler
  settings. The repository path is written as
  `<repo>`, so every checkout of the same commit has the same key;
- `checked`: the sha256 of every file the result was made from (the oracle inputs without the
  scenarios). `tools/golden_cache.py` uses the file only when these match the current files.
  Otherwise it falls back to every shared oracle input and says why.

`tools/golden_cache.py keys` prints, for each fixture, the key and everything it holds.

The machine facts in the key come from `./gradlew machineProbe` (`ring/MachineProbe.kt`). It reads
`os` with the same code as the records, the scale of AWT's default screen, the sha256 of that
screen's ICC profile (`ScreenCapture.primaryScreenIcc`), Skiko's render API and `scrollbars` with
the same code as the on-screen record (`scrollbarsRecord` in `Provenance.kt`). It opens no window.

## Which Jewel

The oracle runs on Jewel 0.43.0, built from source at intellij-community commit
`38b420a718f54c5cebcff747675051b7e3e1b9b3`. This is an unreleased build. JetBrains had not published
0.43 on Maven Central (or on any JetBrains repository) when Ruwel moved to it; the latest published
version was 0.42.0-263.7307.200. Ruwel moved early because 0.43 fixes and changes behaviour that Ruwel
copies (#472).

`jewel-oracle/jewel.properties` is the only file that names the Jewel. It has two modes:

| Mode | `jewel.properties` | What `setup.sh` does | What the oracle runs on |
| --- | --- | --- | --- |
| Source (now) | `jewel.source.commit` is a commit | fetches only the paths that Jewel's Gradle build reads, at that commit, and builds the Int UI standalone JAR and the jewel-ui sources JAR into `vendor/jewel` | the same sources, as a Gradle included build (`jewel-oracle/settings.gradle.kts`) |
| Maven | `jewel.source.commit` is empty | downloads the two JARs of `jewel.version` from Maven Central and checks them against the two `jewel.maven.sha256.*` values | `jewel.version` from Maven Central |

In source mode, `setup.sh` makes a sparse, blob-less fetch of `jewel.source.repo` into
`${RUWEL_JEWEL_SRC:-~/.cache/ruwel-jewel}/<commit>`, outside the repository, and fails unless the
checkout is at the pinned commit and its `jewel.release.version` is `jewel.version`. The oracle's
`settings.gradle.kts` finds the same directory, and replaces the Maven modules `jewel-foundation`,
`jewel-ui`, `jewel-decorated-window`, `jewel-int-ui-standalone` and `jewel-int-ui-decorated-window`
with the Gradle projects that build them. So the oracle, the icons and fonts that Ruwel embeds, and
Ruwel's icon keys all come from the same commit. `jewel-oracle/gradle.properties` makes the included
build use `jewel.release.version` for its JARs, as `setup.sh` does, instead of `1.0.0-SNAPSHOT`.

To go back to a published Jewel (for example when 0.43 is on Maven Central), set `jewel.version` to
the Maven version, empty `jewel.source.commit`, and fill in the two checksums. Nothing else changes.

A build from source is not the same as the published JARs, in three ways that matter here:

- JetBrains publishes Jewel from its Bazel build. Ruwel uses Jewel's Gradle build, the one Jewel's
  developers use. The classes come from the same sources, but the JARs hold other files (for
  example, no `__index__`, and Compose resources under `composeResources/`).
- The published POMs name the IntelliJ Platform artifacts (such as `icons-api`) by version. The
  Gradle build compiles those modules from the same commit instead. One effect: the published
  `icons-api` depends on IntelliJ's coroutines fork, the source build does not, so the coroutines
  finding in `docs/JEWEL_FINDINGS.md` cannot show on this classpath.
- Jewel 0.43 builds against Compose Multiplatform 1.13.0-beta01, so the oracle uses that version too
  (it used 1.12.1 with Jewel 0.42).

## The oracle inputs

The oracle inputs are the files that decide what the oracle writes:

- `jewel-oracle/build.gradle.kts`, `jewel-oracle/settings.gradle.kts`,
  `jewel-oracle/jewel.properties`, `jewel-oracle/gradle.properties` and
  `jewel-oracle/gradle/wrapper/gradle-wrapper.properties`;
- every file in `jewel-oracle/src/main/`;
- every `scenarios/**/*.json`.

Hidden files (such as `.DS_Store`), the oracle's tests and `scenarios/to_rune_script.py` (Rune side
only) are not inputs. `inputs_sha256` is the sha256 of the `sha256sum`-style lines
`<sha256>  <path>\n`, sorted by path, so you can check it by hand.

The Kotlin oracle and `tools/provenance.py` both list these files. `ORACLE_INPUTS` in the two files
must stay the same; the oracle's test `ProvenanceTest` fails if their hashes differ.

## Reusing Jewel outputs

`./run_parity.sh --skip-jewel` runs `tools/provenance.py check` on the three Jewel records (oracle
run, styling dump, on-screen oracle) before it does anything else. For each one it prints where the outputs came from, hashes the inputs again and
compares:

```
Reusing out/jewel:
  made 2026-11-06T12:00:00Z by the headless oracle: Jewel 0.43.0 built from intellij-community 38b420a718f5, Compose 1.13.0-beta01, JDK 25.0.1
  on Mac OS X 15.1 aarch64, scale 2.0, renderer SOFTWARE (Skia CPU raster in runSkikoComposeUiTest, no GPU)
  oracle commit 0123456789ab, 34 font files hashed
ERROR: the oracle sources or scenarios changed since that run, so the Jewel outputs in out/jewel are stale:
  changed: scenarios/buttons/press_and_hover.json
Run ./run_parity.sh without --skip-jewel to make them again.
```

The script stops with exit code 1 if a record is missing or any input was changed, added or removed.
Commits alone do not matter: only the content of the inputs is compared.

More cases fail the check:

- **A run on other scenarios.** The oracle hashes the scenario directory it was given, under the
  `scenarios/` names. If that directory differs from the repository's `scenarios/`, the check lists
  the files that differ.
- **Changed semantics trees.** The on-screen oracle clicks and hovers at control positions from
  `out/jewel/<fixture>/normal.tree.json`, and checks focus against the headless
  `steps_*.json` observations. Its record hashes those files, and the check fails if a later
  headless run changed them. An on-screen record without the hash of every fixture's
  `normal.tree.json` also fails: it can be from before these hashes were recorded. The on-screen
  oracle also refuses to start when the headless outputs are missing, were made from other oracle
  sources or scenarios, or come from a run that did not write every fixture in the registry (a run
  with a fixture filter).
- **Changed observation entries.** The on-screen oracle checks each step's observations against
  the headless run's, and a behaviour entry with Ruwel's value can explain a difference (#210).
  Its record holds those entries by fixture, as does the record the golden cache writes for goldens
  taken from it, and the check fails if a fixture's entries were changed, added or removed since:
  the goldens may rest on an entry that no longer says the same. Entries of other fixtures, and the
  file's formatting, don't count. An on-screen record without the entries fails too.
- **A stale styling dump.** `dumpStyling` is a separate task, so rerunning only the headless oracle
  would leave old `styling_*.json` files beside a current record. The styling dump has its own
  record, which fails when its inputs changed; it also fails when a `styling_*.json` file it wrote
  was changed or removed.
- **A run with a fixture filter** (`gradlew run --args="<out> <scenarios> buttons"`). It rewrites
  the record, but leaves the other fixtures' outputs as they were. The check fails if the output
  directory holds a fixture directory that the record's `fixtures` does not list.

To see the current hash and the file list:

```sh
python3 tools/provenance.py hash --files
python3 tools/provenance.py check out/jewel/provenance.json
```

## In the report and the nightly summary

The comparator copies the four records into `report.json` under `provenance.jewel`,
`provenance.jewel_styling`, `provenance.jewel_screen` and `provenance.rune` (`null` when a record is
missing).
`ci/nightly_summary.py` prints them as one line, for example:

```
Provenance: Jewel 0.43.0 from 38b420a, Compose 1.13.0-beta01 (oracle 0123456, JDK 25.0.1, Mac OS X 15.1, on screen METAL at 2.0x) vs Rune 781e2b6 with patch (Ruwel fedcba9, Apple M2 Max Metal, 2.0x).
```

## Tests

- `tools/test_provenance.py`: the check passes on unchanged inputs and fails on an edited oracle
  source, build file, `jewel.properties` or scenario, on added and removed scenarios, on a missing record and on an
  on-screen record without tree hashes, and on a fixture's observation entry changed or removed
  after the capture, or a record without them. It also runs the real `run_parity.sh --skip-jewel` in a
  copy of the repository and edits an input after a run. Run it with `python3 -m unittest discover -s tools`.
- `jewel-oracle/src/test/kotlin/oracle/ProvenanceTest.kt`: the oracle hashes its inputs exactly as
  `tools/provenance.py` does, and writes every field (`./gradlew test`).
- `ci/test_nightly_summary.py`: the one-line summary.

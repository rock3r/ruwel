# The golden cache

This page is part of the [parity harness](PARITY_HARNESS.md) guide.

A full on-screen capture takes long: 83 minutes on a Mac with 10 cores. `./run_parity.sh` therefore keeps
the on-screen goldens in a cache, one entry per fixture, and captures only the fixtures whose
goldens can have changed (issue #190). A PR that changes only Ruwel (`rune-intui/`) normally
captures nothing on screen, and no window opens.

Each fixture has a cache key. The key is a hash of everything that decides the fixture's
on-screen goldens:

| Part of the key | Read from |
| --- | --- |
| The Jewel, Compose, Skiko and Kotlin versions, the JDK and the font files | The headless oracle's record, `out/jewel/provenance.json` |
| The shared capture code: the oracle source files that the on-screen oracle runs; the classpath of the `onScreenOracle` task (each library and its version); the task's JVM arguments, system properties and JDK; the Kotlin and Compose compiler settings; and `capture_goldens.sh` | `./gradlew captureInputs` (see below) and `capture_goldens.sh` |
| The fixture's own oracle source, the oracle sources of other fixtures it uses, and `scenarios/<fixture>/*.json` | The files |
| The headless semantics tree and steps of the fixture, which the on-screen oracle takes positions and focus from | `out/jewel/<fixture>/` |
| The machine: OS name, version and architecture, display scale, the sha256 of the screen's ICC profile without its creation date (macOS writes the same profile again with a new date when a display connects again), the render API, and two macOS scrollbar settings: the scroller style ("Show scroll bars", as the system resolves it) and "Click in the scroll bar to" | `./gradlew machineProbe`, which reads them as the on-screen record does and opens no window. It reads the scrollbar settings through Jewel's own helper, so they are the values that Jewel's theme uses |

Ruwel's code is not in the key.

The shared capture code is what the on-screen capture really runs (issue #226). Before the cache
step, `./run_parity.sh` runs `./gradlew captureInputs`, which writes `out/capture_inputs.json`.
The task starts at the main class of `onScreenOracle` and follows the references between the
compiled oracle classes. It uses `jdeps` from the task's JDK for this. It also follows the inline
functions that the Kotlin compiler copied into a class, and class names in string constants (the
oracle starts its focus helper app by name). It maps each class it reaches to its source file.
The compiler copies a `const val` into the classes that use it, with no reference that `jdeps` can
see. So a file also uses every file whose constant names appear in its text.
A file that the capture does not reach is not in the key. So a change to a dump tool (for example
the styling dump in `styling/`), to another Gradle task, or to a build-file line that does not change
the classpath or the `onScreenOracle` task captures nothing again.

The key holds the source files, not the compiled classes. The Compose compiler writes different
classes for the same source after an incremental build than after a clean build, so a hash of the
classes would capture fixtures again for no reason. The settings that change how the source is
compiled (the Kotlin compiler plugins, compiler options and Compose compiler settings) are in the
key instead.

Some reached files are not in the shared part:

- A fixture's own source file is in that fixture's part of the key, unless shared code uses it.
- `fixtures/Registry.kt` is left out while it only lists the fixture objects
  (`val FIXTURES: List<Fixture> = listOf(...)`, each name an object in a fixture's own file). So
  adding a fixture does not capture the others again. This is safe because the list decides which
  fixtures run, not how a fixture is drawn. The cache already captures a fixture alone or together
  with others, so a fixture's goldens must not depend on the other fixtures in the run anyway. If
  `Registry.kt` holds anything more, it is shared code, with every fixture file it uses.

If `captureInputs` fails, or its file is stale (an oracle file changed after it ran), the shared
part falls back to every oracle input that is not a fixture's own file or scenario. That key is
safe but wide: every fixture is captured again. The log then has a line that starts with
`goldens: the key falls back to every shared oracle input`, with the reason.

For each fixture, the run looks up the key:

- **Hit:** the run copies the cached goldens into `out/jewel_screen/<fixture>/`.
- **Miss:** the fixture goes through the on-screen capture, twice as before, with the check that
  both captures agree. Then the run stores its goldens under the key.

The run captures the missing fixtures in groups of 12 and stores each group before the next one starts.
So a capture that fails, for example because someone clicks in its window, loses one group. The next run
goes on from there. A capture with `--focus-tests` is one group.

The check is per fixture (issue #690). A fixture with a frame that differs between the two
captures is unstable: the run never stores it, leaves it out of `out/jewel_screen`, and fails. The
other fixtures of the same capture are stable, so the run still stores them. The next run then
captures only the unstable fixture again, instead of every fixture. If the cache already had an
entry for an unstable fixture under the same key (a `--fresh` run), the run removes it, so that the
next run captures the fixture again instead of restoring it. `capture_goldens.sh` names the
unstable fixtures in `out/jewel_screen/unstable.json` and exits with status 4. It keeps both
captures of each frame that differs, as `out/unstable/<fixture>/<scene>-a.png` and `-b.png`, until
the next capture. Compare the two to see what changed.

The capture logs each fixture's start time, number of snaps and duration, as
`fixture <name>: start <time>` and `fixture <name>: <N> snaps in <S> s` in `out/capture_a.log`
and `out/capture_b.log`, so a slow fixture shows there.

If every fixture is a hit, no window opens. The cache never serves goldens made on another machine
setup: the machine facts are part of the key, and the run also compares them with the record that
is stored with each entry. If the record of a new capture shows other machine facts than the probe
(for example, the window opened on another screen), the run uses the goldens but does not store them.

The log says for each fixture where its goldens came from, with the key. `out/report.json` has the
same in `goldens`, for example `"buttons": {"source": "cache", "key": "...", "captured": "..."}`, and
`out/jewel_screen/provenance.json` holds it too.

The cache is outside the repository, in `~/Library/Caches/ruwel/goldens/<fixture>/<key>/`, or in
`$RUWEL_GOLDEN_CACHE` if set. Never commit goldens. You can delete the cache at any time; the next
run captures every fixture again. `python3 tools/golden_cache.py keys --out out --machine
out/machine.json` prints each key and what it holds.

`./run_parity.sh --fresh` ignores the cache. It captures every fixture, compares each capture with
the cache entry under the same key, and stores the new capture. Any difference fails the run, with
one `GOLDEN DRIFT` line per frame that names the fixture and the frame. A difference means that
something outside the key changed what Jewel draws. `--focus-tests` implies `--fresh`. The nightly
run on `main` uses `--fresh`, so it finds such drift within a day.

## The instability log

The nightly and the gate workflows keep a log of goldens that were not stable (issue #369). After
`./run_parity.sh`, each run calls `tools/golden_instability.py record`, which reads the run's output
and appends to the log:

- one `run` line, with the date, the run ID and attempt, the workflow, the commit, and the fixtures
  that the run captured on screen;
- one line for each `UNSTABLE` frame (the two captures of the run do not agree, from
  `capture_goldens.sh`) and each `GOLDEN DRIFT` frame (a fresh capture differs from the cache, from
  `--fresh`). The line gives the date, the run ID, the fixture, the scene and the size of the
  difference in pixels. The size is `null` when the frames cannot be compared, for example when
  they have different sizes.

The log is `instability.jsonl` in the golden cache, one JSON object per line, or the file in
`$RUWEL_INSTABILITY_LOG`. The tool drops lines older than a year. A run that is already in the log
is not added again.

The log lives in the golden cache, and not in a CI artefact, because the cache is the one place
that both workflows already share and that stays on the test Mac between runs. An artefact would
need each run to find and download the artefact of the last run of either workflow. Artefacts
also expire after 14 or 30 days, and a run that fails before its upload would break the chain.
The cost is that the log exists on one machine only: deleting the cache, or setting up the runner
again, also deletes it. So each run also uploads a copy of the whole log as
`out/golden_instability.jsonl` in its artefacts.

Only a fixture that a run captures on screen can be unstable in that run. A gate run captures only
the fixtures that miss the cache, and a nightly run captures every fixture. So the rate of a
fixture is "unstable in N of the M runs that captured it".

`tools/golden_instability.py summary` adds a part to the run summary. It splits the fixtures that
are unstable in this run into three groups, by the earlier runs of the last 30 days:

| Group | Earlier runs in which the fixture was unstable |
| --- | --- |
| New | none |
| Unstable once before | one |
| Often unstable | two or more |

A new failure most likely has a cause in the change under test. An often unstable fixture is
most likely flaky. After the groups, a table lists every fixture that was unstable in the last 30
days, with the number of unstable runs, the number of runs that captured it, the largest
difference and the date of the last one.

`python3 tools/golden_instability.py show` prints the same counts. `tools/report_diff.py` adds them
too, with a separate line for each fixture that has a new failure. It reads the copy of the log in
the artefact of a `--head-run`, or the log given with `--instability-log`, or the log in the local
golden cache.

## Results

Results go to `out/`, one directory per fixture under `out/jewel`, `out/jewel_screen` and `out/rune`:
`report.json` holds every check and the provenance of both sides, and `diff_*.png` are per-state
heatmaps. Each of `out/jewel`, `out/jewel_screen` and `out/rune` has a `provenance.json`.

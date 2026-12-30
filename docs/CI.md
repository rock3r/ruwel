# Continuous integration

Ruwel has one CI workflow: a full pass over `main` once a night. It does not run on PRs or on
pushes. Two agents push all day, and the full pass is expensive, so PRs rely on the local quality
gate in `AGENTS.md` instead.

## What the nightly run does

The workflow is `.github/workflows/nightly.yml`. It starts at 01:00 UTC, or by hand from the
Actions tab. A scheduled run stops early when `main` is at the same commit as the last successful
nightly run.

| Job | Runner | Steps |
| --- | --- | --- |
| `gate` | GitHub-hosted Ubuntu | Decides whether to run, as above. |
| `linux-and-web` | GitHub-hosted Ubuntu | Tests for the CI scripts, `tools/` and `scenarios/to_rune_script.py`. The Jewel oracle's own tests, headless. The web build, with its size in the summary. |
| `linux-native` | GitHub-hosted Ubuntu | The native Linux build and unit tests, for information only until epic #15. It also runs the tests of `rune-linux-video.patch`, which live in `rune-media-av`, with GStreamer installed. The job has `continue-on-error`, so it does not fail the nightly. It is apart from `linux-and-web` because a lost runner fails its whole job: the runner was lost in this build on four nights from 2026-11-21, most likely out of memory. The job adds 8 GB of swap. Its limit is 90 minutes: with a cold cargo cache the build and tests took more than 49. |
| `macos-parity` | the test Mac, in a logged-in desktop session | Its limit is 150 minutes: a night that recaptures every golden needs about 105. `cargo clippy --all-targets -- -D warnings`, which also rejects direct calls to Rune's memo (see `docs/memo.md`). Then `./run_parity.sh --focus-tests --yes`: the parity harness against real Jewel (tree, behaviour and pixels, with on-screen goldens captured twice: once with no OS focus and once with real focus changes, which must agree), plus the on-screen focus tests. It runs Clippy again, builds Ruwel and runs its unit tests as part of the harness, and fails on unexpected Rune performance warnings in `out/rune/perf_warn.log` (see `docs/memo.md`). After it, `./gradlew renderJsvg` draws the patched icon cells through the IDE's Swing renderer, and `RUWEL_REQUIRE_JSVG=1 cargo test --test jsvg_patched` compares Ruwel's with them (#56). Then `cargo check --bin showcase --features hot`, and `tools/hot_smoke.py`, which runs `./hot.sh` headless and checks that a body edit patches with the state kept and an `impl` edit restarts (see `docs/HOT_RELOAD.md`). The next step tests that each value of a theme reaches the screen (see `docs/THEME.md`). Last, `markdown_stream_bench` measures Markdown that streams in. The summary shows its numbers, and `out/stream.json` in the artefacts has all of them. Only a crash fails it (see `docs/MARKDOWN_STREAM_BENCH.md`). |

The self-hosted Mac runner runs only what GitHub's runners cannot: the harness with on-screen Jewel
goldens. Everything else runs on GitHub's hosted Ubuntu runners.

The nightly run passes `--fresh`. A local run takes the on-screen goldens of most fixtures from
a cache (see [GOLDEN_CACHE.md](GOLDEN_CACHE.md)). The nightly run captures every fixture instead,
and fails if a capture differs from the cached goldens under the same key. Such a difference means
that something outside the cache key changed what Jewel draws. The run then stores the new
captures, so the Mac runner's cache stays current.

The local gate, `./run_parity.sh` without flags, takes no OS focus, so it can run while someone
uses the Mac. The checks that change the real OS focus (issue #97) run only with `--focus-tests`.
The nightly run always passes it. Nobody uses the test Mac's desktop at night, so `--yes` skips the
confirmation that `--focus-tests` asks for. `out/front_app.jsonl` in the artefacts records the
frontmost app during the run. See "The OS focus" in `docs/ADDING_A_COMPONENT.md`. A failed focus test
does not stop the comparison with Jewel. The run fails at the end, and its log says `FOCUS TESTS FAILED`.

After the harness, `tools/golden_instability.py record` appends each unstable or drifting golden
of the run to the instability log in the golden cache (issue #369). The run summary then says which
of this run's unstable fixtures are new failures and which are often unstable, and how often each
fixture was unstable in the last 30 days. See "The instability log" in
[GOLDEN_CACHE.md](GOLDEN_CACHE.md). The log is bookkeeping only. If the record step fails, the step
shows a warning, and neither the nightly run nor the gate run fails because of it.

Each step records its exit code and lets the job continue, so a failure still produces every
artefact. The last step of each job fails the job if any step failed.

## The gate workflow

The gate is a quick sanity check for a PR, not its proof. Each PR carries its own proof that the
change works: tests that fail without it, and screenshots, recordings, logs or measurements in the
description. The reviewing agent and Codex check that proof. The nightly run on `main` does the
heavy on-screen checks, and what it finds is fixed on `main`.

The workflow is `.github/workflows/gate.yml`, on the test Mac's `ruwel-gui` runner. Start it with:

```sh
gh workflow run gate.yml -R rock3r/ruwel -f sha=<full commit SHA> [-f merge_main=true] [-f full=true]
```

By default it runs the quick check, which should take under 10 minutes:

- `cargo test` and Clippy;
- the oracle's tests, which Gradle skips when nothing they read changed;
- the tests in `tools/` and `scenarios/`, without the web build (the nightly's `linux-and-web` job
  builds it);
- `tools/check_complete.py`;
- `tools/licenses.py --check`: each crate that an app with Ruwel ships has a license on the tool's list.

It runs no parity: the parity allowances are written for the on-screen goldens, so a headless-only
run reports hundreds of expected differences and takes about 16 minutes. The quick check keeps its
cargo build in `~/.cache/ruwel-gate-target` on the runner, because restoring the actions cache took
about 10 minutes.

With `full=true` it runs the whole local gate from `AGENTS.md` instead, with the on-screen goldens
and no OS focus. That takes about two hours when the shared capture code changes, because every
fixture is captured again, and about 45 minutes when every golden is in the cache. Its limit is
180 minutes. Use it only for a risky change that needs an on-screen answer before it merges.
The golden cache on the test Mac is the same one the nightly run refreshes. With `merge_main`, the
commit is merged with the current `main` first, on the runner only.

The runner is a persistent desktop session, and the nightly run never runs branch code on it. The
gate workflow is the one exception, with two limits: only people with write access to
`rock3r/ruwel` can start it, and it refuses a commit that is on no branch of `rock3r/ruwel` (for
example a commit from a fork).

A full gate run also appends its unstable goldens to the instability log, which it shares with the
nightly run, and shows the same instability part in its summary.

The run summary shows each step's exit code, the parity result and the golden instability. The
artefacts hold `report.json`, the logs, the diff images and a copy of the instability log.

## What a failed run leaves

- **The run summary** lists every step with pass or fail, the number of parity checks that pass,
  each failed check (tree, pixels or behaviour) in one line, and one line on which Jewel and Rune
  runs made the outputs (see `docs/PROVENANCE.md`).
- **The golden instability part** of the summary: this run's unstable or drifting goldens, split
  into new failures, fixtures unstable once before and fixtures that are often unstable, then how
  often each fixture was unstable in the last 30 days. Start with the new failures: an often
  unstable fixture is most likely flaky.
- **Artefacts**, kept for 30 days: `report.json`, the `diff_*.png` heatmaps, the trees, the Jewel
  and Rune renders, the on-screen goldens, the build, harness and capture logs, and
  `out/golden_instability.jsonl`, a copy of the instability log.

Each morning, or when asked, the coordinator reads the latest nightly result, opens an issue for
each failure, and the failures are fixed like any other issue.

## Caching

- `vendor/` (the Rune checkout and the icons JAR), keyed on `setup.sh` and the Rune patch.
- Cargo registry, git dependencies and `target/`, through `Swatinem/rust-cache`. On Ubuntu this also
  keeps `wasm-bindgen-cli`.
- Gradle caches and the JDK 25 that Gradle provisions, through `gradle/actions/setup-gradle`.

## Runners

Two kinds of runner run the nightly workflow:

- **GitHub-hosted `ubuntu-latest`** for every job that does not need a desktop.
- **One self-hosted Mac runner** with the labels `self-hosted, macOS, ARM64, ruwel-gui`, on
  the test Mac. It is registered only for `rock3r/ruwel` and is separate from any runner that other
  repositories use.

**The Mac runner cannot be a background service.** The pixel goldens are captures of real Jewel
windows, drawn by Metal. A launchd daemon has no window server session, so it can neither open those
windows nor capture them. The runner runs as a LaunchAgent in the desktop session of a user who
stays logged in, and that user's runner has the Screen Recording permission, granted once in System
Settings.

### Set up the Mac runner

1. On the Mac, logged in at the desktop as the user who stays logged in, run
   `./ci/setup-mac-runner.sh` from a checkout of this repository. It needs `gh` with admin rights on
   `rock3r/ruwel`. It installs the runner in `~/actions-runner-ruwel` and a LaunchAgent that starts
   it with the desktop session.
2. Start the Nightly workflow by hand from the Actions tab while you are at the Mac. The first
   on-screen capture makes macOS ask for the Screen Recording permission. Allow it. If no prompt
   appears and the capture fails, add the process that the capture log names in System Settings >
   Privacy & Security > Screen & System Audio Recording, then run the workflow again.

This has not been tried yet: which process macOS asks about (the runner, Java or the terminal) is
not checked.

Only `main` runs on the Mac runner: the workflow has no `pull_request` trigger, so code from a PR
never runs on it.

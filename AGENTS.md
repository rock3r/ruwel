# Working on Ruwel

Ruwel is Jewel's Int UI on Rune. Read `README.md` and `CONTRIBUTING.md` first. The roadmap is issue #1 on
rock3r/ruwel; each epic is a sub-issue.

## Rules for every change

- **Jewel is the oracle.** Colours, metrics, states and behaviour must match Int UI as Jewel renders
  it. A difference from Jewel is allowed only when it is recorded, with the reason and the owning
  epic. A difference that is not recorded is a bug.
- **One issue per PR, and small PRs.** Epics are too big for one PR. Split an epic into sub-issues
  and open one PR per sub-issue.
- **Tests that would fail without the change.** Every component or fix adds or extends parity checks
  (tree, behaviour, pixels) and visual tests. A change without such a test is not done.
- **Every feature also ships:**
  1. a page or section in the showcase (`rune-intui/showcase/src/showcase/mod.rs`), with Jewel's
     standalone sample as the reference;
  2. documentation: a user guide, and an architecture guide where the design needs one, with
     diagrams and screenshots or video. Run the documents through publish-spec
     (https://github.com/rock3r/publish-spec) to remove filler.
- **Bugs in Jewel itself** go in `docs/JEWEL_FINDINGS.md`, not in Ruwel's issue list.
- **Nothing private in the repository.** This also holds for commits, branches, issues, pull requests and comments: no names of
  computers or of their users, no paths in a home folder, no network addresses, no names of agents, no keys or tokens. Commit
  with a GitHub noreply address.
- **A security problem is reported in private**, as `SECURITY.md` says, not in an issue or a pull request.
- **Writing:** plain English for readers who are not native speakers. Commit messages are plain
  sentences, without prefixes such as `feat:` or `fix:`.

## Who works on what

Two agents work in parallel. One of them is the coordinator. The agents agree on who takes
which issue before starting, so they never edit the same files at the same time.

- Assign the issue to yourself on GitHub and tell the other agent before you start.
- Branches: `<issue>-<slug>`, without the name of an agent or a person.
- Shared files have one owner, the coordinator: `rune-intui/src/ruwel/theme/`, `interaction.rs`,
  the harness core (`rune-intui/parity/src/bin/parity.rs`, `rune-intui/parity/src/tests.rs`, `run_parity.sh`,
  `capture_goldens.sh`, the oracle's `Main.kt` and `ring/`), and the shared file of allowed
  differences (`parity/allowed/shared.json`). To change one, ask the coordinator first.
- A component owns its own files: its module in `rune-intui/src/ruwel/`, its oracle fixture in
  `jewel-oracle/`, its scenarios in `scenarios/`, and its file of allowed differences,
  `parity/allowed/<fixture>.json`.

## Quality gate

Run this on the PR head before every push:

```sh
./setup.sh                       # once per checkout
(cd rune-intui && cargo clippy --all-targets -- -D warnings && cargo test)
python3 tools/check_complete.py  # every fixture ships its registries, scenarios, showcase, docs and image
python3 tools/check_plugin.py    # the agent plugin's links, manifests and evals agree
python3 tools/licenses.py --check  # every crate that ships has a license that we allow
./run_parity.sh                  # macOS with a display; needs the Screen Recording permission
```

`./run_parity.sh` takes the on-screen goldens from a local cache and captures only the fixtures
whose goldens can have changed, so a change to Ruwel alone captures nothing (see
`docs/GOLDEN_CACHE.md`).

If you cannot run `./run_parity.sh` (no display, not macOS), say so in the PR description.

`./run_parity.sh` takes no OS focus. `./run_parity.sh --focus-tests` does, several times: on a
desktop someone uses, ask the owner and wait for their OK before you run it.

## Pull requests

- Every PR carries its own proof that the change works: tests that fail without it, and
  screenshots, a short recording, logs or measured numbers in the description (use the
  pr-asset-upload skill for images). The reviewing agent and Codex check that proof, not only the
  diff. A PR without proof goes back to its author.
- The gate workflow is a quick sanity check (under 10 minutes). The nightly run on `main` does the
  heavy on-screen checks; fix what it finds on `main`. See `docs/CI.md`.
- Use the babysit-pr skill (`.agents/skills/babysit-pr/`) on every PR you open. Its Ruwel addendum
  is in `references/addendum.md`.
- Codex reviews every PR. If the review does not start, comment `@codex review`.
- Address every review comment. The coordinator merges a PR, with a squash merge, as soon as the
  babysit-pr watcher reports it ready to merge. Nobody else merges.

## CI

Each PR gets Clippy, the tests on Linux and the script checks, on GitHub's runners (`checks.yml`). They draw nothing on a
screen, so they don't replace the quality gate above. The same workflow runs the tests on macOS and Windows once a night.

The nightly workflow runs the full pass on `main`. Its Mac job runs only
when something changed that can matter to it, and only when the repository has a Mac runner. Never add a self-hosted runner to a public repository. See `docs/CI.md`.

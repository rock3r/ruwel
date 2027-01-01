# Ruwel addendum

Follow this after resolving the PR and before the first watcher `--once`.

- **CI on PRs.** Each PR runs `.github/workflows/checks.yml`: Clippy, the tests on Linux and the script
  checks. Wait for them. They don't replace the local quality gate in `AGENTS.md`. The tests on macOS and
  Windows, and the nightly workflow, run only on `main`.
- **The quality gate is local.** Before every push, run the gate from `AGENTS.md` on the PR head:
  `cd rune-intui && cargo test`, then `./run_parity.sh` on a Mac with a display. If you cannot run
  the parity harness where you are (no display, or not macOS), say so in the PR description and ask
  the coordinator to run it on the test Mac before merge.
- **The default gate takes no OS focus; focus tests need an OK.** `./run_parity.sh` leaves the app in
  front alone and fails if it took the focus. `./run_parity.sh --focus-tests` (and `--interfere`)
  takes the focus several times. On a desktop someone uses, tell the owner what you will run and
  for how long, and wait for their OK before you run it with `--yes`. Run the focus tests when a PR
  changes the on-screen oracle's focus handling (`ring/`, `capture_goldens.sh`) or a scenario with
  a `window` step; the nightly run covers them for everything else.
- **Codex review is required.** If Codex has not started reviewing (no 👀 reaction and no review)
  a few minutes after the PR opens, post one comment with exactly `@codex review`. Do this once per
  push that needs a new review, not more.
- **Only the coordinator merges.** If you are the coordinator, squash-merge the PR and delete its
  branch as soon as the watcher reports `stop_ready_to_merge`; you do not need to ask the owner.
  Anyone else never merges: when the watcher reports the PR ready, tell the coordinator, with the
  PR link.
- **One issue per PR.** If a review asks for work outside the PR's issue, open a new issue for it
  and link it, instead of growing the PR.

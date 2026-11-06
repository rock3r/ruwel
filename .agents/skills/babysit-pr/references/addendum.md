# Ruwel addendum

Follow this after resolving the PR and before the first watcher `--once`.

- **No PR CI.** Ruwel runs one nightly workflow on `main` (`.github/workflows/nightly.yml`) and
  nothing on PRs. A PR with no checks is normal. Do not wait for checks that will never start.
- **The quality gate is local.** Before every push, run the gate from `AGENTS.md` on the PR head:
  `cd rune-intui && cargo test`, then `./run_parity.sh` on a Mac with a display. If you cannot run
  the parity harness where you are (no display, or not macOS), say so in the PR description and ask
  the coordinator to run it on the test Mac before merge.
- **Codex review is required.** If Codex has not started reviewing (no 👀 reaction and no review)
  a few minutes after the PR opens, post one comment with exactly `@codex review`. Do this once per
  push that needs a new review, not more.
- **Merging needs the owner.** Never merge. When the watcher reports the PR ready, tell the issue
  that it is ready for the owner, with the PR link.
- **One issue per PR.** If a review asks for work outside the PR's issue, open a new issue for it
  and link it, instead of growing the PR.

#!/usr/bin/env python3
"""Says whether the Mac job of the nightly run has something new to check: `true` or `false`.

    python3 ci/mac_changes.py <commit of the last Mac job that passed>

It compares that commit with HEAD. The answer is `false` only when each changed file is on the list below, of files that
can't change what the job finds. So a new kind of file counts as a change, and so does a commit that git doesn't know.
"""
import fnmatch
import subprocess
import sys

# On this list, but the Mac job reads them: a test compares the keyboard table, and `ruwel-agent-pack` contains the references.
READ = ["docs/actions.md", "plugins/ruwel/skills/ruwel/references/*"]

# `*` also matches `/`. The documents in the root of the repository are ignored too.
IGNORED = [
    "docs/*", "LICENSE", "NOTICE", "AUTHORS", ".gitignore",
    ".agents/*", ".claude/*", ".claude-plugin/*", "plugins/*",
    ".github/ISSUE_TEMPLATE/*", ".github/workflows/gate.yml", "ci/setup-mac-runner.sh", "ci/test_*.py",
    "web.sh",
    # Rune's hosts for the other systems.
    "rune-popup-windows.patch", "rune-popup-x11.patch", "rune-popup-wayland.patch", "rune-linux-video.patch",
]


def relevant(files):
    """The files that can change what the Mac job finds."""
    def on(patterns, file):
        return any(fnmatch.fnmatchcase(file, pattern) for pattern in patterns)

    return [f for f in files if on(READ, f) or not (on(IGNORED, f) or ("/" not in f and f.endswith(".md")))]


def main(last):
    diff = subprocess.run(["git", "diff", "--name-only", "--no-renames", last, "HEAD", "--"], capture_output=True, text=True) if last else None
    if diff is None or diff.returncode != 0:
        print("The Mac job runs: no earlier run to compare with.", file=sys.stderr)
        return print("true")
    files = relevant(diff.stdout.splitlines())
    if files:
        print(f"The Mac job runs: {len(files)} changed files can matter to it, such as {files[0]}.", file=sys.stderr)
    else:
        print(f"The Mac job is skipped: nothing since {last} can matter to it.", file=sys.stderr)
    print("true" if files else "false")


if __name__ == "__main__":
    main(sys.argv[1] if len(sys.argv) > 1 else "")

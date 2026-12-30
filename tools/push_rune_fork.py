#!/usr/bin/env python3
"""Pushes the patched Rune to its fork, so an app can use Ruwel without setup.sh (#391).

  python3 tools/push_rune_fork.py           exit with status 1 when rune-intui/Cargo.toml names another commit
  python3 tools/push_rune_fork.py --push    push the commit to the fork and write it in rune-intui/Cargo.toml

Run it after ./setup.sh. It applies the patches in setup.sh's PATCHES to Rune at REV, one commit for each,
in a worktree of vendor/rune (out/rune-fork). The commits have a fixed author and the date of REV, so the
same patches always make the same commit. The tag is `patched-` and the first 12 digits of the commit.
Tags stay when a later one comes, so an app that pins an older commit still builds.

tools/bump_rune.py runs it with --push. Run it yourself after a change to a patch.

The fork is public and this repository is not. So the tool stops when a patch, or its file name, names this
project or what it compares itself with.
"""
import argparse
import os
import pathlib
import re
import shutil
import sys

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
from bump_rune import Stop, git, read_setup, run  # noqa: E402

ROOT = pathlib.Path(__file__).resolve().parent.parent
FORK = "https://github.com/rock3r/rune.git"
PRIVATE = re.compile(r"ruwel|jewel|\boracle", re.I)


def private_words(name, patch):
    """The added lines of `patch` (and its name) that must not go to a public repository."""
    added = [line[1:] for line in patch.splitlines() if line.startswith("+")]
    return [text.strip() for text in [name, *added] if PRIVATE.search(text)]


def build(root, vendor, work, rev, patches):
    """Commits each patch on `rev` in the worktree `work` and returns the last commit."""
    for name in patches:
        found = private_words(name, (root / f"{name}.patch").read_text(encoding="utf-8", errors="replace"))
        if found:
            raise Stop(f"{name}.patch names this project or its work, and the fork is public: {found[0]!r}")
    remove(vendor, work)
    work.parent.mkdir(parents=True, exist_ok=True)
    git(vendor, "worktree", "add", "-q", "--detach", str(work), rev)
    try:
        date = git(work, "log", "-1", "--format=%cI")
        who = {f"GIT_{role}_{key}": value for role in ("AUTHOR", "COMMITTER")
               for key, value in (("NAME", "Rune patches"), ("EMAIL", "patches@localhost"), ("DATE", date))}
        for name in patches:
            r = run(["git", "apply", "--index", str(root / f"{name}.patch")], work, check=False)
            if r.returncode != 0:
                raise Stop(f"{name}.patch does not apply at {rev}:\n{r.stderr.rstrip()}")
            message = name.removeprefix("rune-").replace("-", " ").replace("_", " ")
            run(["git", "-c", "commit.gpgsign=false", "-c", "core.hooksPath=/dev/null", "commit", "-q", "--allow-empty", "-m", message],
                work, env={**os.environ, **who})
        return git(work, "rev-parse", "HEAD")
    finally:
        remove(vendor, work)


def remove(vendor, work):
    shutil.rmtree(work, ignore_errors=True)
    git(vendor, "worktree", "prune", check=False)


def pin(manifest, commit=None):
    """The commit of the fork that each line for a package of Rune in `manifest` (the text of rune-intui/Cargo.toml)
    names. With `commit`, the text that names that one instead."""
    line = re.compile(r'^(rune(?:-\w+)* = \{ git = "' + re.escape(FORK) + r'", rev = ")([0-9a-f]{40})(")', re.M)
    named = {found[1] for found in line.findall(manifest)}
    if not named:
        raise Stop("rune-intui/Cargo.toml has no line that names a commit of the fork")
    if len(named) > 1 and commit is None:
        raise Stop("the lines in rune-intui/Cargo.toml name different commits of the fork")
    return named.pop() if commit is None else line.sub(lambda m: m[1] + commit + m[3], manifest)


def tag_of(commit):
    return f"patched-{commit[:12]}"


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--push", action="store_true", help="push the commit to the fork and write it in rune-intui/Cargo.toml")
    args = parser.parse_args(argv)
    vendor = ROOT / "vendor/rune"
    if not vendor.exists():
        raise Stop("run ./setup.sh first, there is no vendor/rune")
    rev, patches = read_setup((ROOT / "setup.sh").read_text(encoding="utf-8"))
    commit = build(ROOT, vendor, ROOT / "out/rune-fork", rev, patches)
    tag = tag_of(commit)
    print(f"Rune {rev} with {len(patches)} patches: {commit}, tag {tag}")
    if args.push:
        run(["git", "push", "-q", FORK, f"{commit}:refs/tags/{tag}"], vendor)
        manifest = ROOT / "rune-intui/Cargo.toml"
        manifest.write_text(pin(manifest.read_text(encoding="utf-8"), commit), encoding="utf-8")
        print(f"pushed {tag} to {FORK}, and rune-intui/Cargo.toml names it")
        return 0
    named = pin((ROOT / "rune-intui/Cargo.toml").read_text(encoding="utf-8"))
    if named != commit:
        print(f"rune-intui/Cargo.toml names {named}: run python3 tools/push_rune_fork.py --push")
        return 1
    return 0


if __name__ == "__main__":
    try:
        sys.exit(main())
    except Stop as stop:
        sys.exit(f"push_rune_fork: {stop}")

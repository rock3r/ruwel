#!/usr/bin/env python3
"""Moves the vendored Rune to a newer commit and re-applies Ruwel's patches (#145, #533).

Usage: tools/bump_rune.py [--rev REV] [--port] [--no-gate] [--no-pr]
       tools/bump_rune.py --continue [--no-gate] [--no-pr]

Run it from the repository, on a clean main, after ./setup.sh. It:

1. makes a git worktree of vendor/rune at the current pin, out/rune-stack, with each patch in
   setup.sh's PATCHES applied as one commit, named after the patch;
2. rebases that stack of commits onto REV (Rune's latest commit by default) with three-way merges.
   Patches may change the same files: each commit merges on top of the ones before it, as when the
   patches were made. A commit that becomes empty is a patch that upstream already has: it is
   removed, with a note in docs/RUNE_PATCHES.md. If any commit conflicts, the run lists every
   patch that needs a hand fix, with its conflicting files, and changes nothing. With --port it
   stops at the first conflict in out/rune-stack instead; finish the rebase there by hand, then
   run with --continue;
3. writes each commit back as its patch, so its blob hashes match the new commit, moves REV in
   setup.sh and applies the patches to vendor/rune as setup.sh does;
4. runs clippy, cargo test and the headless parity run, and reports the checks that fail now but
   did not at the old pin (the baseline, run before vendor/rune moves);
5. pushes the patched Rune to its fork (tools/push_rune_fork.py), commits on a branch rune/<commit>, pushes it and opens a PR "Update Rune to <commit>" that lists
   the upstream commits. The on-screen gate is run on that PR, as on any other.

See docs/RUNE_PATCHES.md for the daily routine.
"""
import argparse
import datetime
import json
import os
import pathlib
import re
import shutil
import subprocess
import sys

ROOT = pathlib.Path(__file__).resolve().parent.parent
UPSTREAM = "https://github.com/anomalyco/rune"


class Stop(Exception):
    """Ends the run with a message for the person running it."""


def run(args, cwd, check=True, capture=True, env=None):
    r = subprocess.run(args, cwd=cwd, text=True, capture_output=capture, env=env)
    if check and r.returncode != 0:
        raise Stop(f"`{' '.join(map(str, args))}` failed in {cwd}:\n{(r.stderr or '') + (r.stdout or '')}".rstrip())
    return r


def git(cwd, *args, check=True):
    return run(["git", *args], cwd, check=check).stdout.strip()


# setup.sh ------------------------------------------------------------------------------------------

def read_setup(text):
    """REV and the patch names from setup.sh's text."""
    rev = re.search(r'^REV=(\S+)$', text, re.M)
    patches = re.search(r'^PATCHES="([^"]*)"$', text, re.M)
    if not rev or not patches:
        raise Stop("setup.sh has no REV=... or PATCHES=\"...\" line")
    return rev.group(1), patches.group(1).split()


def write_setup(text, rev, patches):
    text = re.sub(r'^REV=\S+$', f"REV={rev}", text, count=1, flags=re.M)
    return re.sub(r'^PATCHES="[^"]*"$', f'PATCHES="{" ".join(patches)}"', text, count=1, flags=re.M)


# The parity report ----------------------------------------------------------------------------------

IDENTITY = ("fixture", "scenario", "step", "scene", "rule", "key", "path", "theme", "check", "id", "constant", "field")


def failures(report):
    """Every failed check in out/report.json, as a stable one-line name, so two runs compare."""
    out = set()

    def walk(v, section, context):
        if isinstance(v, dict):
            ctx = dict(context)
            ctx.update({k: v[k] for k in IDENTITY if k in v and not isinstance(v[k], (dict, list))})
            if v.get("ok") is False:
                out.add(section + " " + " ".join(f"{k}={ctx[k]}" for k in IDENTITY if k in ctx))
            for k, x in v.items():
                if isinstance(x, (dict, list)):
                    walk(x, section, ctx)
        elif isinstance(v, list):
            for x in v:
                walk(x, section, context)

    for section in ("tree", "visual", "behaviour", "tokens", "lint", "allowed_differences", "allowed_lint", "shims"):
        walk(report.get(section, []), section, {})
    return out


def headless_failures(root):
    """Runs the headless parity run and returns its failed checks."""
    print("headless parity run (./run_parity.sh --headless) ...", flush=True)
    # The run exits non-zero for failed checks, which is expected; a report it did not write itself
    # is not. Delete the last one, so a run that stops early cannot pass for a finished one.
    report = root / "out/report.json"
    report.unlink(missing_ok=True)
    r = run(["sh", "run_parity.sh", "--headless"], root, check=False, capture=True)
    if not report.exists():
        raise Stop(f"the headless parity run stopped before the comparison (exit {r.returncode}):\n{(r.stderr or '')[-2000:]}")
    return failures(json.loads(report.read_text())) | after_report_failures(root)


def target_dir(root):
    """Where cargo builds rune-intui: CARGO_TARGET_DIR when it is set (a relative one is taken from
    rune-intui, where cargo runs), else rune-intui/target. run_parity.sh looks in the same place."""
    target = os.environ.get("CARGO_TARGET_DIR")
    return (root / "rune-intui" / target) if target else root / "rune-intui/target"


def after_report_failures(root):
    """The checks run_parity.sh runs after the comparator, which report.json does not hold: the
    focus ring's geometry and Rune's debug warnings. Each failing one is one name."""
    out = set()
    ring = ["out/jewel_screen/buttons/real_ok_down.png", "out/rune/buttons/real_ok_down.png",
            "out/jewel_screen/buttons/ok_pressed.png", "out/rune/buttons/ok_pressed.png"]
    if run(["python3", "tools/ring_ideal.py", "--gate", *ring], root, check=False).returncode != 0:
        out.add("ring_ideal --gate (out/jewel_screen/buttons, out/rune/buttons)")
    binary = target_dir(root) / "debug/rune-intui"
    if run([str(binary), "--check-perf-warnings", "out/rune/perf_warn.log"], root, check=False).returncode != 0:
        out.add("rune-intui --check-perf-warnings (out/rune/perf_warn.log)")
    return out


# The stack of patches -------------------------------------------------------------------------------

# The stack's commits are the tool's own: a fixed identity, no signing and no hooks, so a person's
# git settings can neither stop them nor change them.
STACK_ENV = {"GIT_AUTHOR_NAME": "bump_rune", "GIT_AUTHOR_EMAIL": "bump_rune@localhost",
             "GIT_COMMITTER_NAME": "bump_rune", "GIT_COMMITTER_EMAIL": "bump_rune@localhost"}
# Rune moves files between crates, and a moved file often changes a lot at the same time. Git
# finds such a rename only with a large rename limit and a low similarity threshold (see
# REBASE_OPTIONS), and without the rename a patch conflicts in a file that no longer exists.
STACK_CONFIG = ["-c", "commit.gpgsign=false", "-c", "core.hooksPath=/dev/null", "-c", "rebase.autoSquash=false",
                "-c", "rebase.updateRefs=false", "-c", "rebase.autoStash=false",
                "-c", "merge.renameLimit=20000", "-c", "diff.renameLimit=20000"]
REBASE_OPTIONS = ["-X", "find-renames=15%"]


def stack_git(stack, *args, check=True):
    return run(["git", *STACK_CONFIG, *args], stack, check=check, env={**os.environ, **STACK_ENV})


def remove_stack(vendor, stack):
    """Deletes the stack's worktree and its record in vendor/rune's git directory."""
    shutil.rmtree(stack, ignore_errors=True)
    git(vendor, "worktree", "prune", check=False)


def build_stack(root, vendor, stack, old, patches):
    """A worktree of vendor/rune at `old` with each patch applied as one commit, named after it. The
    patches go on as setup.sh applies them, so a later patch's lines sit on the earlier ones."""
    remove_stack(vendor, stack)
    stack.parent.mkdir(parents=True, exist_ok=True)
    git(vendor, "worktree", "add", "-q", "--detach", str(stack), old)
    for name in patches:
        r = run(["git", "apply", "--index", str(root / f"{name}.patch")], stack, check=False)
        if r.returncode != 0:
            remove_stack(vendor, stack)
            raise Stop(f"{name}.patch does not apply at {old}, where setup.sh applies it:\n{r.stderr.rstrip()}")
        stack_git(stack, "commit", "-q", "--allow-empty", "-m", name)


def rebasing(stack):
    return (stack / git(stack, "rev-parse", "--git-path", "rebase-merge")).exists()


def changed_files(stack, commit):
    return git(stack, "diff-tree", "--no-commit-id", "--name-only", "-r", commit).splitlines()


def rebase(stack, old, new, stop_at_first=False):
    """Rebases the stack from `old` onto `new` with three-way merges. Returns, for each commit that
    conflicts, (patch name, conflicting files, earlier left-out patches that changed those files).
    Each conflicting commit is left out and the rebase goes on, so every patch is tried; a patch
    that comes after a left-out one is tried without it. With `stop_at_first` the rebase stops at
    the first conflict, for a person to resolve."""
    conflicts, left_out = [], {}
    r = stack_git(stack, "rebase", "-q", "--merge", "--empty=drop", *REBASE_OPTIONS, "--onto", new, old, check=False)
    while rebasing(stack):
        name = git(stack, "log", "-1", "--format=%s", "REBASE_HEAD")
        files = git(stack, "diff", "--name-only", "--diff-filter=U").splitlines()
        if not files:
            raise Stop(f"the rebase stopped at {name}.patch without a conflict:\n{(r.stderr or r.stdout).rstrip()}")
        own = changed_files(stack, "REBASE_HEAD")
        after = sorted(n for n, fs in left_out.items() if fs & (set(files) | set(own)))
        conflicts.append((name, files, after))
        if stop_at_first:
            return conflicts
        left_out[name] = set(own)
        r = stack_git(stack, "rebase", "--skip", check=False)
    if r.returncode != 0:
        raise Stop(f"the rebase onto {new} failed:\n{(r.stderr or r.stdout).rstrip()}")
    return conflicts


def stack_names(stack, new):
    return git(stack, "log", "--reverse", "--format=%s", f"{new}..HEAD").splitlines()


def conflict_report(conflicts, patches, rebased, new):
    """What a rebase that left out conflicting patches found, patch by patch."""
    out = []
    clean = [n for n in patches if n in rebased]
    if clean:
        out.append(f"Rebased cleanly: {', '.join(f'{n}.patch' for n in clean)}.")
    taken = [n for n in patches if n not in rebased and n not in {c[0] for c in conflicts}]
    if taken:
        out.append(f"Upstream already has: {', '.join(f'{n}.patch' for n in taken)}.")
    out.append(f"{len(conflicts)} patch{'es' if len(conflicts) > 1 else ''} need a hand fix to go on Rune {new}:")
    for name, files, after in conflicts:
        note = f" (tried without {', '.join(f'{n}.patch' for n in after)}, which it may need)" if after else ""
        out.append(f"- {name}.patch: {', '.join(files)}{note}")
    return "\n".join(out)


def diff_commit(stack, commit):
    """A commit's change as a patch, in the form the patches have always had: `git diff
    --full-index` against the commit before it, with a/ and b/ prefixes whatever the person's git
    settings, and a moved file as a deletion and a new file, which `git apply --summary` reports as
    created (tools/apply_rune_patches.sh)."""
    return run(["git", "diff", "--full-index", "--no-color", "--no-ext-diff", "--no-renames", "--src-prefix=a/",
                "--dst-prefix=b/", f"{commit}^", commit], stack).stdout


def read_stack(stack, new, patches):
    """The stack's commits after `new` as [(patch name, patch text)], in order. Stops when the stack
    is not a finished rebase of the patches onto `new`."""
    if rebasing(stack):
        raise Stop(f"the rebase in {stack} is not finished: resolve it (git rebase --continue), then run --continue again")
    if run(["git", "merge-base", "--is-ancestor", new, "HEAD"], stack, check=False).returncode != 0:
        raise Stop(f"{stack} is not on Rune {new}")
    dirty = git(stack, "status", "--porcelain", "--untracked-files=all", "--", ".", ":(exclude)Cargo.lock")
    if dirty:
        # A change left in Cargo.lock is a build's (tools/apply_rune_patches.sh); anything else,
        # a new file too, is a fix that is not in a commit yet, and would be lost with the stack.
        raise Stop(f"{stack} has changes that are not committed; commit each into its patch's commit:\n{dirty}")
    # A build only takes lines out of Cargo.lock; a line it gains is a resolved conflict (#616).
    added = [l for l in git(stack, "diff", "HEAD", "-U0", "--", "Cargo.lock", check=False).splitlines()
             if l.startswith("+") and not l.startswith("+++")]
    if added:
        raise Stop(f"{stack}'s Cargo.lock has lines that are not committed, more than a build's change; commit "
                   "them into the commit of the patch whose conflict they resolve:\n" + "\n".join(added))
    out = []
    for c in git(stack, "rev-list", "--reverse", f"{new}..HEAD").splitlines():
        name = git(stack, "log", "-1", "--format=%s", c)
        if name not in patches or name in [n for n, _ in out] or \
                (out and patches.index(name) < patches.index(out[-1][0])):
            raise Stop(f"commit {c[:8]} in {stack} is named {name!r}, which is not the next patch in setup.sh's PATCHES; "
                       "each commit must be one patch, named after it, in that order")
        out.append((name, diff_commit(stack, c)))
    return out


def write_patches(root, stacked, patches):
    """Writes each stacked commit back as its patch. Returns the patches that upstream already has:
    those whose commit the rebase dropped as empty."""
    texts = dict(stacked)
    for name in patches:
        path = root / f"{name}.patch"
        if name not in texts:
            print(f"{name}.patch: upstream already has it; removing it")
        elif path.read_text() != texts[name]:
            path.write_text(texts[name])
            print(f"{name}.patch: rebased")
        else:
            print(f"{name}.patch: unchanged")
    return [n for n in patches if n not in texts]


def vendor_differences(vendor, stack):
    """The files where vendor/rune's working tree, untracked files included, differs from the
    stack's last commit. A change to Cargo.lock is a build's, as in tools/apply_rune_patches.sh."""
    index = pathlib.Path(git(vendor, "rev-parse", "--absolute-git-dir")) / "bump_rune.index"
    env = {**os.environ, "GIT_INDEX_FILE": str(index)}
    try:
        run(["git", "read-tree", "HEAD"], vendor, env=env)
        run(["git", "add", "-A", "--", ".", ":(exclude)Cargo.lock"], vendor, env=env)
        tree = run(["git", "write-tree"], vendor, env=env).stdout.strip()
    finally:
        index.unlink(missing_ok=True)
    head = git(stack, "rev-parse", "HEAD")
    return git(vendor, "diff", "--name-only", tree, head, "--", ".", ":(exclude)Cargo.lock").splitlines()


def apply_to_vendor(root, rev, patches):
    """Puts vendor/rune at `rev` with the patches applied, as setup.sh does: it takes the old ones
    off, resets a build's change to Cargo.lock and records what it applied."""
    run(["sh", str(root / "tools/apply_rune_patches.sh"), str(root)], root,
        env={**os.environ, "REV": rev, "PATCHES": " ".join(patches)})


def note_removed(root, names, new):
    doc = root / "docs/RUNE_PATCHES.md"
    text = doc.read_text()
    day = datetime.date.today().isoformat()
    lines = "".join(f"- `{n}.patch`: removed on {day}, because Rune {new} already has it.\n" for n in names)
    marker = "## Removed patches\n\n"
    text = text.replace(marker + "None yet.\n", marker)
    text = text.replace(marker, marker + lines) if marker in text else text.rstrip("\n") + "\n\n" + marker + lines
    doc.write_text(text)


def commit_files(patches, redundant):
    """What the update commits. rune-intui comes too: its Cargo.lock follows Rune, and a fix to
    Ruwel for the new Rune (made before --continue) goes in the same update, with the documents,
    the allowed differences and the plugin's skills that such a fix changes. The removed patches
    come as well, also on a --continue, whose setup.sh no longer lists them."""
    return ["setup.sh", "docs", "parity", "plugins", "rune-intui",
            *sorted({f"{n}.patch" for n in [*patches, *redundant]})]


def finish_removal(root, state, new):
    """Deletes the patches upstream already has and notes them, once: a --continue after the gate
    failed finds them deleted and noted already."""
    for n in state["redundant"]:
        (root / f"{n}.patch").unlink(missing_ok=True)
    if state["redundant"] and not state.get("noted"):
        note_removed(root, state["redundant"], new)
        state["noted"] = True


# The run ------------------------------------------------------------------------------------------------

def pr_body(old, new, commits, removed, new_failures, fixed):
    lines = [f"Moves the vendored Rune from {old} to {new} ({len(commits)} upstream commits) and re-applies Ruwel's "
             "patches, as tools/bump_rune.py does every day (#145).", ""]
    if removed:
        lines += ["Patches removed because upstream has them: " + ", ".join(f"`{n}.patch`" for n in removed) + ".", ""]
    if new_failures is None:
        lines += ["The headless parity run was skipped (--no-gate).", ""]
    elif new_failures:
        lines += ["Headless checks that fail now and did not before:", *[f"- {f}" for f in sorted(new_failures)], ""]
    else:
        lines += ["The headless parity run fails no check that it did not fail before." +
                  (f" {len(fixed)} checks that failed before pass now." if fixed else ""), ""]
    lines += [f"Upstream commits ({UPSTREAM}/compare/{old}...{new}):", ""]
    shown = commits[:300]
    lines += [f"- {c}" for c in shown]
    if len(commits) > len(shown):
        lines.append(f"- … and {len(commits) - len(shown)} more")
    return "\n".join(lines) + "\n"


def main(argv=None):
    ap = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    ap.add_argument("--rev", help="the Rune commit to move to (default: origin/HEAD)")
    ap.add_argument("--port", action="store_true",
                    help="on a conflict, leave the rebase stopped in out/rune-stack for a hand fix")
    ap.add_argument("--continue", dest="cont", action="store_true",
                    help="take the patches from out/rune-stack after a hand fix, and go on")
    ap.add_argument("--no-gate", action="store_true", help="skip clippy, tests and the headless parity runs")
    ap.add_argument("--no-pr", action="store_true", help="stop before committing and opening the PR")
    a = ap.parse_args(argv)
    vendor, stack, state_file = ROOT / "vendor/rune", ROOT / "out/rune-stack", ROOT / "out/bump_rune.json"
    setup = (ROOT / "setup.sh").read_text()
    pinned, listed = read_setup(setup)
    if a.cont:
        if not state_file.exists():
            raise Stop("nothing to continue: out/bump_rune.json is missing")
        state = json.loads(state_file.read_text())
        new = state["new"]
        if state.get("baseline", "missing") == "missing":
            state["baseline"] = None if a.no_gate else sorted(headless_failures(ROOT))
        elif state["baseline"] is None and not a.no_gate:
            # Without the old pin's failures, every one of them would count as new.
            raise Stop("the port ran with --no-gate, so it has no headless baseline from the old pin. Run "
                       "--continue with --no-gate too, or start the update again without --no-gate.")
    else:
        if stack.exists():
            raise Stop(f"{stack} holds the stack of an earlier run. Finish it with --continue, or delete it "
                       "(rm -rf out/rune-stack out/bump_rune.json; git -C vendor/rune worktree prune) to start again.")
        git(vendor, "fetch", "-q", "origin")
        new = git(vendor, "rev-parse", "--short=8", f"{a.rev or 'origin/HEAD'}^{{commit}}")
        if git(vendor, "rev-parse", f"{new}^{{commit}}") == git(vendor, "rev-parse", f"{pinned}^{{commit}}"):
            print(f"Rune is already at {new}")
            return 0
        # Until the state is written, a stack left behind could only stop the next run.
        try:
            build_stack(ROOT, vendor, stack, pinned, listed)
            conflicts = rebase(stack, pinned, new, stop_at_first=a.port)
            if conflicts and not a.port:
                raise Stop(conflict_report(conflicts, listed, stack_names(stack, new), new) + "\nNothing was changed. To port them, run tools/bump_rune.py "
                           f"--rev {new} --port: it stops the rebase in out/rune-stack at the first conflict. Resolve "
                           "each conflict there as in any git rebase, then run tools/bump_rune.py --continue.")
            state = {"old": pinned, "new": new, "patches": listed, "redundant": []}
            state_file.parent.mkdir(exist_ok=True)
            if conflicts:
                # vendor/rune is still at the old pin and Ruwel has no fix for the new Rune yet, so the
                # baseline is taken now. At --continue, Ruwel may hold fixes that need the new Rune.
                state["baseline"] = None if a.no_gate else sorted(headless_failures(ROOT))
                state_file.write_text(json.dumps(state, indent=2))
                name, files, _ = conflicts[0]
                print(f"{name}.patch conflicts with Rune {new} in {', '.join(files)}. The rebase is stopped in {stack}: "
                      "resolve the conflicts there, `git add` the files and run `git rebase --continue`, as often as it "
                      "stops. For a patch that upstream already has, run `git rebase --skip` instead: the patch is then "
                      "removed. Then run tools/bump_rune.py --continue.")
                return 1
            state["baseline"] = None if a.no_gate else sorted(headless_failures(ROOT))
            state_file.write_text(json.dumps(state, indent=2))
        except BaseException:
            remove_stack(vendor, stack)
            raise

    patches = state["patches"]
    stacked = read_stack(stack, new, patches)
    state["redundant"] = write_patches(ROOT, stacked, patches)
    kept = [n for n, _ in stacked]
    finish_removal(ROOT, state, new)
    state_file.write_text(json.dumps(state, indent=2))
    (ROOT / "setup.sh").write_text(write_setup(setup, new, kept))
    apply_to_vendor(ROOT, new, kept)
    # The gate must test what the patches hold: a change made in vendor/rune by hand would survive
    # the patches going off and on again, and be in no patch.
    differ = vendor_differences(vendor, stack)
    if differ:
        raise Stop(f"vendor/rune has changes that are in no patch: {', '.join(differ)}. Move each into its patch's "
                   f"commit in {stack}, or undo it in vendor/rune, then run tools/bump_rune.py --continue.")
    print(f"Rune {new}: {len(kept)} patches applied; setup.sh moved from {state['old']}")

    new_failures = fixed = None
    if not a.no_gate:
        intui = ROOT / "rune-intui"
        print("cargo clippy, cargo test ...", flush=True)
        try:
            run(["cargo", "clippy", "-q", "--all-targets", "--", "-D", "warnings"], intui)
            run(["cargo", "test", "-q"], intui)
        except Stop as e:
            raise Stop(f"{e}\nRune {new} with the patches does not build or pass. Fix each patch in its commit in "
                       f"{stack} (for example `git commit --fixup=<commit>`, then `git -c sequence.editor=: rebase -i "
                       f"--autosquash {new}`), then run tools/bump_rune.py --continue, which takes the patches from "
                       "there. A fix to Ruwel itself goes under rune-intui.") from None
        after = headless_failures(ROOT)
        before = set(state["baseline"] or [])
        new_failures, fixed = after - before, before - after
        for f in sorted(new_failures):
            print(f"new failure: {f}")
        print(f"headless: {len(new_failures)} new failures, {len(fixed)} fixed")
    commits = git(vendor, "log", "--format=%h %s", f"{state['old']}..{new}").splitlines()
    body = pr_body(state["old"], new, commits, state["redundant"], new_failures, fixed or set())
    (ROOT / "out/bump_rune_pr.md").write_text(body)
    remove_stack(vendor, stack)
    if a.no_pr:
        state_file.unlink()
        print("--no-pr: the PR description is in out/bump_rune_pr.md")
        return 0
    # An app that depends on Ruwel gets Rune from the fork (docs/RUNE_PATCHES.md, "The fork").
    print(run([sys.executable, str(ROOT / "tools/push_rune_fork.py"), "--push"], ROOT).stdout.strip())
    branch = f"rune/{new}"
    git(ROOT, "switch", "-c", branch)
    files = commit_files(patches, state["redundant"])
    # A path that the checkout does not have and git does not track would stop `git add`.
    files = [f for f in files if (ROOT / f).exists() or git(ROOT, "ls-files", "--", f)]
    git(ROOT, "add", "-A", "--", *files)
    git(ROOT, "commit", "-q", "-m", f"Update Rune to {new}\n\nMoves the vendored Rune from {state['old']} to {new} "
                                     f"({len(commits)} upstream commits) and re-applies Ruwel's patches.")
    git(ROOT, "push", "-q", "-u", "origin", branch)
    url = run(["gh", "pr", "create", "--base", "main", "--title", f"Update Rune to {new}", "--body-file",
               str(ROOT / "out/bump_rune_pr.md")], ROOT).stdout.strip()
    state_file.unlink()
    print(url)
    return 0


if __name__ == "__main__":
    try:
        sys.exit(main())
    except Stop as e:
        print(f"bump_rune: {e}", file=sys.stderr)
        sys.exit(1)

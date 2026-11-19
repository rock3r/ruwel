#!/usr/bin/env python3
"""Moves the vendored Rune to a newer commit and re-applies Ruwel's patches (#145).

Usage: tools/bump_rune.py [--rev REV] [--no-gate] [--no-pr]
       tools/bump_rune.py --continue [--no-gate] [--no-pr]

Run it from the repository, on a clean main, after ./setup.sh. It:

1. records which checks the headless parity run fails at the current pin (the baseline);
2. takes the applied patches off vendor/rune and checks out REV (Rune's latest commit by default);
3. applies each patch in setup.sh's PATCHES with a three-way merge and writes it back, so its blob
   hashes match the new commit. A patch that upstream already contains is removed, with a note in
   docs/RUNE_PATCHES.md. A patch that does not apply stops the run: port it in vendor/rune, where
   the patches before it are applied, then run with --continue;
4. moves REV in setup.sh, then runs clippy, cargo test and the headless parity run, and reports
   the checks that fail now but did not before;
5. commits on a branch rune/<commit>, pushes it and opens a PR "Update Rune to <commit>" that lists
   the upstream commits. The on-screen gate is run on that PR, as on any other.

Each patch must own its files: no two patches change the same file, so a ported patch is the
working tree's diff of its own files. See docs/RUNE_PATCHES.md for the daily routine.
"""
import argparse
import datetime
import json
import pathlib
import re
import subprocess
import sys

ROOT = pathlib.Path(__file__).resolve().parent.parent
UPSTREAM = "https://github.com/anomalyco/rune"


class Stop(Exception):
    """Ends the run with a message for the person running it."""


def run(args, cwd, check=True, capture=True):
    r = subprocess.run(args, cwd=cwd, text=True, capture_output=capture)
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


def patch_files(patch_text):
    """The files a patch changes, from its headers."""
    return sorted(set(re.findall(r'^\+\+\+ b/(\S+)$', patch_text, re.M)) | set(re.findall(r'^--- a/(\S+)$', patch_text, re.M)))


def check_disjoint(named_texts):
    """Raises if two patches change the same file."""
    owner = {}
    for name, text in named_texts:
        for f in patch_files(text):
            if f in owner:
                raise Stop(f"{name}.patch and {owner[f]}.patch both change {f}; each patch must own its files")
            owner[f] = name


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


def after_report_failures(root):
    """The checks run_parity.sh runs after the comparator, which report.json does not hold: the
    focus ring's geometry and Rune's debug warnings. Each failing one is one name."""
    out = set()
    ring = ["out/jewel_screen/buttons/real_ok_down.png", "out/rune/buttons/real_ok_down.png",
            "out/jewel_screen/buttons/ok_pressed.png", "out/rune/buttons/ok_pressed.png"]
    if run(["python3", "tools/ring_ideal.py", "--gate", *ring], root, check=False).returncode != 0:
        out.add("ring_ideal --gate (out/jewel_screen/buttons, out/rune/buttons)")
    binary = root / "rune-intui/target/debug/rune-intui"
    if run([str(binary), "--check-perf-warnings", "out/rune/perf_warn.log"], root, check=False).returncode != 0:
        out.add("rune-intui --check-perf-warnings (out/rune/perf_warn.log)")
    return out


# Patches ----------------------------------------------------------------------------------------------

def take_off(vendor):
    """Reverses the patches setup.sh recorded as applied, newest first, so the tree is clean."""
    applied = vendor / ".git/ruwel-patches"
    if applied.is_dir():
        for p in sorted(applied.iterdir(), reverse=True):
            git(vendor, "apply", "-R", str(p))
            p.unlink()
    # With the patches off, a change left in Cargo.lock is Cargo's, for the winit that
    # .cargo/config.toml replaces (setup.sh); the next build makes it again.
    git(vendor, "checkout", "-q", "--", "Cargo.lock", check=False)
    if git(vendor, "status", "--porcelain", "--untracked-files=no"):
        raise Stop("vendor/rune has changes that are not recorded patches; delete vendor/rune and run ./setup.sh")


def record_applied(root, vendor, patches):
    """Records the applied patches as setup.sh does, so its next run can take them off."""
    applied = vendor / ".git/ruwel-patches"
    applied.mkdir(exist_ok=True)
    for p in applied.iterdir():
        p.unlink()
    for i, name in enumerate(patches, 1):
        (applied / f"{i}-{name}.patch").write_text((root / f"{name}.patch").read_text())


def diff_of(vendor, files):
    """The working tree's diff of `files` against HEAD, with full blob hashes."""
    git(vendor, "add", "-N", "--", *files)
    return run(["git", "diff", "--full-index", "HEAD", "--", *files], vendor).stdout


def apply_patches(root, vendor, patches, done, redundant):
    """Applies each patch not in `done`, adding it to `done`, and to `redundant` when upstream
    already has it. Stops on one that does not apply; both lists then hold the run so far."""
    for name in patches:
        if name in done:
            continue
        path = root / f"{name}.patch"
        if run(["git", "apply", "-R", "--check", str(path)], vendor, check=False).returncode == 0:
            print(f"{name}.patch: upstream already has it; removing it")
            redundant.append(name)
            done.append(name)
            continue
        if run(["git", "apply", "--3way", str(path)], vendor, check=False).returncode != 0 \
                or git(vendor, "diff", "--name-only", "--diff-filter=U"):
            # Leave the tree as it was before this patch, for the person porting it.
            files = patch_files(path.read_text())
            git(vendor, "checkout", "HEAD", "--", *[f for f in files if git(vendor, "ls-files", "--", f)], check=False)
            raise Stop(f"{name}.patch does not apply. The patches before it are applied in vendor/rune. Port it there by "
                       f"hand (its files: {', '.join(files)}), build, then run tools/bump_rune.py --continue.")
        git(vendor, "reset", "-q")
        merged = diff_of(vendor, patch_files(path.read_text()))
        if not merged:
            # The merge changed nothing: upstream has the change, with other edits around it that
            # kept the patch from reversing cleanly.
            print(f"{name}.patch: upstream already has it; removing it")
            redundant.append(name)
        else:
            path.write_text(merged)
            print(f"{name}.patch: applied")
        done.append(name)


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
    Ruwel for the new Rune (made before --continue) goes in the same update. The removed patches
    come as well, also on a --continue, whose setup.sh no longer lists them."""
    return ["setup.sh", "docs/RUNE_PATCHES.md", "rune-intui", *sorted({f"{n}.patch" for n in [*patches, *redundant]})]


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
    ap.add_argument("--continue", dest="cont", action="store_true", help="resume after porting a patch by hand")
    ap.add_argument("--no-gate", action="store_true", help="skip clippy, tests and the headless parity runs")
    ap.add_argument("--no-pr", action="store_true", help="stop before committing and opening the PR")
    a = ap.parse_args(argv)
    vendor, state_file = ROOT / "vendor/rune", ROOT / "out/bump_rune.json"
    setup = (ROOT / "setup.sh").read_text()
    old, patches = read_setup(setup)
    check_disjoint([(n, (ROOT / f"{n}.patch").read_text()) for n in patches])
    if a.cont:
        if not state_file.exists():
            raise Stop("nothing to continue: out/bump_rune.json is missing")
        state = json.loads(state_file.read_text())
        new, done = state["new"], state["done"]
        # Every applied patch, and the one that stopped the run, is now what vendor/rune holds in its
        # files: that takes in a port by hand and a fix to a patch that applied but did not build.
        failed = next((n for n in patches if n not in done), None)
        for name in [n for n in done if n not in state["redundant"]] + ([failed] if failed else []):
            path = ROOT / f"{name}.patch"
            ported = diff_of(vendor, patch_files(path.read_text()))
            if not ported:
                raise Stop(f"vendor/rune has no changes in {name}.patch's files; port it first")
            if ported != path.read_text():
                path.write_text(ported)
                print(f"{name}.patch: taken from vendor/rune")
        if failed:
            done.append(failed)
    else:
        git(vendor, "fetch", "-q", "origin")
        new = git(vendor, "rev-parse", "--short=8", f"{a.rev or 'origin/HEAD'}^{{commit}}")
        if git(vendor, "rev-parse", f"{new}^{{commit}}") == git(vendor, "rev-parse", f"{old}^{{commit}}"):
            print(f"Rune is already at {new}")
            return 0
        baseline = None if a.no_gate else sorted(headless_failures(ROOT))
        state = {"old": old, "new": new, "done": [], "redundant": [], "baseline": baseline}
        take_off(vendor)
        git(vendor, "checkout", "-q", new)
        done = state["done"]
    state_file.parent.mkdir(exist_ok=True)
    try:
        apply_patches(ROOT, vendor, patches, done, state["redundant"])
    finally:
        state_file.write_text(json.dumps(state, indent=2))
    kept = [n for n in patches if n not in state["redundant"]]
    finish_removal(ROOT, state, new)
    state_file.write_text(json.dumps(state, indent=2))
    (ROOT / "setup.sh").write_text(write_setup(setup, new, kept))
    record_applied(ROOT, vendor, kept)
    print(f"Rune {new}: {len(kept)} patches applied; setup.sh moved from {state['old']}")

    new_failures = fixed = None
    if not a.no_gate:
        intui = ROOT / "rune-intui"
        print("cargo clippy, cargo test ...", flush=True)
        try:
            run(["cargo", "clippy", "-q", "--all-targets", "--", "-D", "warnings"], intui)
            run(["cargo", "test", "-q"], intui)
        except Stop as e:
            raise Stop(f"{e}\nRune {new} with the patches does not build or pass. Fix the patches in vendor/rune, then run "
                       "tools/bump_rune.py --continue, which takes them from there.") from None
        after = headless_failures(ROOT)
        before = set(state["baseline"] or [])
        new_failures, fixed = after - before, before - after
        for f in sorted(new_failures):
            print(f"new failure: {f}")
        print(f"headless: {len(new_failures)} new failures, {len(fixed)} fixed")
    commits = git(vendor, "log", "--format=%h %s", f"{state['old']}..{new}").splitlines()
    body = pr_body(state["old"], new, commits, state["redundant"], new_failures, fixed or set())
    (ROOT / "out/bump_rune_pr.md").write_text(body)
    if a.no_pr:
        print("--no-pr: the PR description is in out/bump_rune_pr.md")
        return 0
    branch = f"rune/{new}"
    git(ROOT, "switch", "-c", branch)
    files = commit_files(patches, state["redundant"])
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

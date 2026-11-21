#!/usr/bin/env python3
"""Provenance of parity runs: which inputs and which machine made a set of outputs.

Usage:
  provenance.py hash  [--root DIR]               print the hash of the oracle inputs
  provenance.py check PROVENANCE_JSON [--root DIR]
      Print where a set of Jewel outputs came from. Exit 1 if the record is missing, or if the
      oracle sources or scenarios changed since that run.
  provenance.py rune --out FILE [--bin RUNE_INTUI] [--scale S] [--root DIR]
      Write the provenance of the Rune outputs.

The oracle inputs are the files that decide what the Jewel oracle writes: its build files, its
sources (jewel-oracle/src/main), the scenarios (scenarios/**/*.json) and the images the fixtures
load from the classpath (assets/). The oracle writes the same
hash into its own provenance.json (jewel-oracle/src/main/kotlin/Provenance.kt); the two must use the
same rules, and the oracle's tests check that they agree.
"""
import argparse
import datetime
import hashlib
import json
import re
import pathlib
import platform
import shutil
import subprocess
import sys

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import allowed_files  # noqa: E402

ROOT = pathlib.Path(__file__).resolve().parent.parent

# (path relative to the repository root, file suffix a directory keeps; None keeps every file).
# Keep in step with ORACLE_INPUTS in jewel-oracle/src/main/kotlin/Provenance.kt.
ORACLE_INPUTS = [
    ("jewel-oracle/build.gradle.kts", None),
    ("jewel-oracle/settings.gradle.kts", None),
    # Which Jewel: the version, and the source commit when Jewel is built from source.
    ("jewel-oracle/jewel.properties", None),
    ("jewel-oracle/gradle.properties", None),
    ("jewel-oracle/gradle/wrapper/gradle-wrapper.properties", None),
    ("jewel-oracle/src/main", None),
    ("scenarios", ".json"),
    ("assets", None),
]

PATCH = "rune-on_focus_change.patch"


def patches(root):
    """The patch files setup.sh applies to vendor/rune, in order, from its PATCHES line."""
    m = re.search(r'^PATCHES="([^"]*)"', (root / "setup.sh").read_text(), re.M)
    return [f"{name}.patch" for name in m.group(1).split()] if m else []


def sha256(path):
    h = hashlib.sha256()
    with open(path, "rb") as f:
        for block in iter(lambda: f.read(1 << 16), b""):
            h.update(block)
    return h.hexdigest()


def oracle_inputs(root=ROOT):
    """{relative path: sha256} of every oracle input. Hidden files (such as .DS_Store) are skipped."""
    root = pathlib.Path(root)
    out = {}
    for rel, suffix in ORACLE_INPUTS:
        p = root / rel
        if p.is_file():
            out[rel] = sha256(p)
        elif p.is_dir():
            for f in p.rglob("*"):
                parts = f.relative_to(root).parts
                if not f.is_file() or any(x.startswith(".") for x in parts):
                    continue
                if suffix and not f.name.endswith(suffix):
                    continue
                out["/".join(parts)] = sha256(f)
    return dict(sorted(out.items()))


def combined(inputs):
    """One hash for all inputs: the sha256 of `sha256sum`-style lines, sorted by path."""
    return hashlib.sha256("".join(f"{h}  {p}\n" for p, h in sorted(inputs.items())).encode()).hexdigest()


def jewel_version(versions):
    """The Jewel of a record's `versions`: "0.43.0 built from intellij-community 38b420a718f5" when
    Jewel was built from source (`jewel_source`, the commit), else the version alone."""
    source = versions.get("jewel_source")
    return f"{versions.get('jewel', '?')}" + (f" built from intellij-community {str(source)[:12]}" if source else "")


def describe(rec):
    """Two or three lines that say which run made a set of outputs."""
    v, jdk, os_, disp, rend, git = (rec.get(k) or {} for k in ("versions", "jdk", "os", "display", "renderer", "git"))
    lines = [
        f"made {rec.get('time', '?')} by the {str(rec.get('kind', '?')).replace('_', '-')} oracle: Jewel {jewel_version(v)},"
        f" Compose {v.get('compose', '?')}, JDK {jdk.get('version', '?')}",
        f"on {os_.get('name', '?')} {os_.get('version', '?')} {os_.get('arch', '')}".rstrip()
        + f", scale {disp.get('scale', '?')}, renderer {rend.get('api', '?')}"
        + (f" ({rend['info']})" if rend.get("info") else ""),
        f"oracle commit {str(git.get('commit') or '?')[:12]}{' with uncommitted changes' if git.get('dirty') else ''},"
        f" {len(rec.get('fonts') or {})} font files hashed, fixtures: {', '.join(rec.get('fixtures') or []) or 'none'}",
    ]
    return lines


def diff(stored, fresh):
    out = []
    for p in sorted(set(stored) | set(fresh)):
        if p not in fresh:
            out.append(f"removed: {p}")
        elif p not in stored:
            out.append(f"added:   {p}")
        elif stored[p] != fresh[p]:
            out.append(f"changed: {p}")
    return out


def observation_entries(root, fx):
    """The behaviour entries of the allowed differences (every file in parity/allowed/) for fixture
    `fx` that give Ruwel's value, which the on-screen observation check reads (#210, jewel-oracle
    ring/ObservationCheck.kt), sorted by id. None when there are no such files."""
    if not allowed_files.paths(root):
        return None
    entries = allowed_files.entries(root)
    return sorted((e for e in entries if e.get("check") == "behaviour" and "rune" in (e.get("allow") or {})
                   and (e.get("target") or {}).get("fixture") == fx), key=lambda e: e.get("id", ""))


def check(path, root=ROOT, out=sys.stdout, kind=None):
    """Prints the provenance of a set of Jewel outputs. Returns 0 if they are still current, else 1.
    With `kind`, the record must also be of that kind: on-screen goldens must not be headless frames
    that `./run_parity.sh --headless` copied in their place."""
    path = pathlib.Path(path)
    if not path.exists():
        print(f"{path}: no provenance record. These Jewel outputs were made before provenance was"
              " recorded, or by hand, so nothing says which oracle sources made them.\n"
              "Run ./run_parity.sh without --skip-jewel to make them again.", file=out)
        return 1
    rec = json.loads(path.read_text())
    if kind is not None and rec.get("kind") != kind:
        print(f"ERROR: {path.parent} holds {rec.get('kind')} outputs, not {kind} ones: a headless run"
              f" (./run_parity.sh --headless) copied the headless frames there.\n"
              "Run ./run_parity.sh without --skip-jewel to capture the goldens again.", file=out)
        return 1
    print(f"Reusing {path.parent} ({path.name}):", file=out)
    for line in describe(rec):
        print(f"  {line}", file=out)
    # A run with a fixture filter rewrites the record but leaves other fixtures' outputs as they were.
    # The styling dump (styling.provenance.json) writes values, not fixture directories.
    written = set(rec.get("fixtures") or [])
    unrecorded = [] if rec.get("kind") == "styling" else sorted(
        d.name for d in path.parent.iterdir() if d.is_dir() and d.name not in written)
    if unrecorded:
        print(f"ERROR: {path.parent} holds outputs that the recorded run did not write, so nothing says"
              f" which oracle sources made them: {', '.join(unrecorded)}. The recorded run wrote only:"
              f" {', '.join(sorted(written)) or 'nothing'}.", file=out)
        print("Run ./run_parity.sh without --skip-jewel to make them again.", file=out)
        return 1
    fresh = oracle_inputs(root)
    stored = rec.get("inputs")
    changes = diff(stored, fresh) if stored is not None else []
    if changes or rec.get("inputs_sha256") != combined(fresh):
        print(f"ERROR: the oracle sources or scenarios changed since that run, so the Jewel outputs in"
              f" {path.parent} are stale:", file=out)
        for c in changes or ["(the stored hash does not match; the record has no file list)"]:
            print(f"  {c}", file=out)
        print("Run ./run_parity.sh without --skip-jewel to make them again.", file=out)
        return 1
    # Other oracle outputs the run read, such as the headless semantics trees the on-screen oracle
    # takes control positions from. Paths are relative to the parent of the output directory.
    consumed = rec.get("consumed") or {}
    if rec.get("kind") == "on_screen":
        # An on-screen record from before the trees were recorded cannot show that its goldens used
        # the current control positions.
        untracked = [f for f in sorted(written)
                     if not any(rel == f"{f}/normal.tree.json" or rel.endswith(f"/{f}/normal.tree.json") for rel in consumed)]
        if untracked:
            print(f"ERROR: the on-screen record {path} does not hold the hash of the headless semantics tree"
                  f" of: {', '.join(untracked)}. It may be from before these hashes were recorded, so nothing"
                  " says which control positions the goldens used.", file=out)
            print("Run ./run_parity.sh without --skip-jewel to make them again.", file=out)
            return 1
        # The behaviour entries that the observation check of each fixture's goldens read (#210): an
        # entry changed or removed since may no longer explain a difference those goldens showed.
        recorded = rec.get("observation_entries")
        if recorded is None:
            print(f"ERROR: the on-screen record {path} does not hold the behaviour entries its observation"
                  " check read (parity/allowed/). It may be from before they were recorded,"
                  " so nothing says which entries explained the goldens' observations.", file=out)
            print("Run ./run_parity.sh without --skip-jewel to make them again.", file=out)
            return 1
        stale = [f for f in sorted(written) if recorded.get(f) != (observation_entries(root, f) or [])]
        if stale:
            print(f"ERROR: the behaviour entries of parity/allowed/ that the observation check"
                  f" of the goldens in {path.parent} read changed since, for: {', '.join(stale)}. An entry that"
                  " changed or went may no longer explain what Jewel showed on screen.", file=out)
            print("Run ./run_parity.sh without --skip-jewel to make them again.", file=out)
            return 1
    moved = [rel for rel, h in sorted(consumed.items()) if not same(path.parent.parent / rel, h)]
    if moved:
        print(f"ERROR: the outputs in {path.parent} were made from other oracle outputs that changed or"
              f" disappeared since: {', '.join(moved)}.", file=out)
        print("Run ./run_parity.sh without --skip-jewel to make them again.", file=out)
        return 1
    # Files the run wrote and pinned in its record, such as the styling dump's styling_*.json.
    edited = [rel for rel, h in sorted((rec.get("outputs") or {}).items()) if not same(path.parent / rel, h)]
    if edited:
        print(f"ERROR: outputs in {path.parent} changed or disappeared since the run that made them:"
              f" {', '.join(edited)}.", file=out)
        print("Run ./run_parity.sh without --skip-jewel to make them again.", file=out)
        return 1
    print(f"  oracle sources and scenarios unchanged since that run (sha256 {combined(fresh)[:12]})", file=out)
    return 0


def same(f, h):
    return f.is_file() and sha256(f) == h


def git(root, *args):
    try:
        r = subprocess.run(["git", "-C", str(root), *args], capture_output=True, text=True, timeout=30)
        return r.stdout.strip() if r.returncode == 0 else None
    except (OSError, subprocess.SubprocessError):
        return None


def os_info():
    name, version = platform.system(), platform.release()
    if name == "Darwin" and platform.mac_ver()[0]:
        name, version = "macOS", platform.mac_ver()[0]
    return {"name": name, "version": version, "arch": platform.machine()}


def patch_applied(root, name=PATCH):
    """True if the Rune patch `name` is applied in vendor/rune, False if it is not, None if unknown."""
    rune, patch = root / "vendor/rune", root / name
    if not (rune / ".git").exists() or not patch.exists():
        return None
    if git(rune, "apply", "--reverse", "--check", str(patch)) is not None:
        return True
    if git(rune, "apply", "--check", str(patch)) is not None:
        return False
    return None


def gpu_info(binary):
    """The adapter Rune's headless renderer picks, from `rune-intui --gpu-info`, or None."""
    if not binary:
        return None
    try:
        r = subprocess.run([str(binary), "--gpu-info"], capture_output=True, text=True, timeout=120)
        return json.loads(r.stdout) if r.returncode == 0 else None
    except (OSError, subprocess.SubprocessError, ValueError):
        return None


def rune_record(root=ROOT, binary=None, scale=2.0):
    root = pathlib.Path(root)
    rune = root / "vendor/rune"
    rustc = subprocess.run(["rustc", "-V"], capture_output=True, text=True).stdout.strip() if shutil.which("rustc") else None
    fonts = {str(f.relative_to(root)): sha256(f) for f in sorted((rune / "crates/rune/assets").glob("*.tt[fc]"))}
    return {
        "side": "rune",
        "time": datetime.datetime.now(datetime.timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ"),
        "git": {"commit": git(root, "rev-parse", "HEAD"),
                "dirty": bool(git(root, "status", "--porcelain", "--", "rune-intui", "scenarios", *patches(root)))},
        "rune": {"revision": git(rune, "rev-parse", "HEAD"), "patch": PATCH, "patch_applied": patch_applied(root),
                 "patches": {name: patch_applied(root, name) for name in patches(root)}},
        "rustc": rustc,
        "os": os_info(),
        "gpu": gpu_info(binary),
        "display": {"scale": scale, "source": "rune-intui --scale (headless)"},
        "fonts": fonts,
    }


def main(argv=None):
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    sub = ap.add_subparsers(dest="cmd", required=True)
    h = sub.add_parser("hash")
    h.add_argument("--root", default=ROOT, type=pathlib.Path)
    h.add_argument("--files", action="store_true", help="print every input with its hash")
    c = sub.add_parser("check")
    c.add_argument("provenance")
    c.add_argument("--root", default=ROOT, type=pathlib.Path)
    c.add_argument("--kind", help="the kind the record must have, such as on_screen")
    r = sub.add_parser("rune")
    r.add_argument("--out", required=True, type=pathlib.Path)
    r.add_argument("--bin")
    r.add_argument("--scale", type=float, default=2.0)
    r.add_argument("--root", default=ROOT, type=pathlib.Path)
    a = ap.parse_args(argv)
    if a.cmd == "hash":
        inputs = oracle_inputs(a.root)
        if a.files:
            for p, s in inputs.items():
                print(f"{s}  {p}")
        print(combined(inputs))
        return 0
    if a.cmd == "check":
        return check(a.provenance, a.root, kind=a.kind)
    a.out.parent.mkdir(parents=True, exist_ok=True)
    a.out.write_text(json.dumps(rune_record(a.root, a.bin, a.scale), indent=2) + "\n")
    return 0


if __name__ == "__main__":
    sys.exit(main())

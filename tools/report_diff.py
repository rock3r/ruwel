#!/usr/bin/env python3
"""Compares two parity reports (report.json) and prints what changed, grouped by fixture.

Usage:
  tools/report_diff.py BASE HEAD
  tools/report_diff.py --base-run ID HEAD
  tools/report_diff.py BASE --head-run ID
  tools/report_diff.py --base-run ID --head-run ID

BASE and HEAD are paths to a report.json (or to a directory that holds one). A run ID is the ID of
a gate or nightly workflow run: the tool downloads its artefact with `gh run download` and reads
the report.json inside. Python 3 standard library only.

It prints:
  * checks that changed status (new failures, fixed checks, checks that only one report has),
  * measured values that moved more than a threshold,
  * allowed-difference entries with a `max` whose measured value is more than 20% under the limit,
  * for each new failure, the last commits that touched the files of its fixture,
  * how often each fixture was unstable in the on-screen captures of the last 30 days, from the log
    of tools/golden_instability.py (--instability-log, or the log in the golden cache, or the copy
    in a downloaded run artefact). The section is left out when no log is found.

The exit code is 0 when HEAD has no new failure, and 1 when it has one. Use --no-fail to always
exit 0. Bad input exits 2.
"""
import argparse
import json
import pathlib
import re
import subprocess
import sys
import tempfile

ROOT = pathlib.Path(__file__).resolve().parent.parent

# A measured value is "moved" when it changes by more than this. Each field has its own unit.
THRESHOLDS = {
    "chrome_ratio": 0.005,
    "text_mean_delta": 0.5,
    "text_ink_delta": 1.0,
    "glyph_mean_delta": 0.5,
    "image_mean_delta": 0.1,
    "overflow_pt": 0.1,
}

# An allowed difference is "loose" when its measured value is more than this share under its limit.
HEADROOM = 0.20

# The visual checks hold one record per control. These fields are the measured values.
VISUAL_FIELDS = ("chrome_ratio", "text_mean_delta", "text_ink_delta", "glyph_mean_delta",
                 "image_mean_delta")


class Check:
    """One check of a report: an identity, a status and its measured values."""

    def __init__(self, kind, fixture, name, ok, values, detail=""):
        self.kind = kind
        # A report written when the oracle produced no fixtures has a check with a null fixture.
        self.fixture = fixture if fixture else "(no fixture)"
        self.name = name
        self.ok = ok
        self.values = values
        self.detail = detail

    @property
    def ident(self):
        return (self.kind, self.fixture, self.name)

    def label(self):
        return f"{self.kind} {self.name}"


def issues_text(item):
    return "; ".join(item.get("issues") or [])


def read_checks(report):
    """Every check of `report` as {identity: Check}."""
    out = {}

    def add(check):
        # Two records can share an identity (a key that appears twice in one frame). Keep both: the
        # later ones get a number, in report order, so no check is lost.
        base_name, n = check.name, 1
        while check.ident in out:
            n += 1
            check.name = f"{base_name} #{n}"
        out[check.ident] = check

    for t in report.get("tree", []):
        # A popup node is checked once per snapshot (`frame`), so the frame is part of the identity.
        name = t.get("key", "")
        if t.get("frame"):
            name += f" (frame {t['frame']})"
        add(Check("tree", t.get("fixture", ""), name, bool(t.get("ok")), {}, issues_text(t)))
    for v in report.get("visual", []):
        for c in v.get("controls", []):
            values = {f: c[f] for f in VISUAL_FIELDS if isinstance(c.get(f), (int, float))}
            name = f"{v.get('scene', '')} / {c.get('key', '')}"
            detail = ", ".join(f"{f} {values[f]:.4g}" for f in values if f != "image_mean_delta")
            add(Check("pixels", v.get("fixture", ""), name, bool(c.get("ok")), values, detail))
    for b in report.get("behaviour", []):
        name = f"{b.get('scenario', '')} step {b.get('step', '')}"
        add(Check("behaviour", b.get("fixture", ""), name, bool(b.get("ok")), {}, issues_text(b)))
    for item in report.get("lint", []):
        name = f"{item.get('scene', '')}"
        if item.get("rule"):
            name += f" [{item['rule']}]"
        if item.get("path") or item.get("key"):
            name += f" {item.get('path') or item.get('key')}"
        values = {}
        if isinstance(item.get("overflow_pt"), (int, float)):
            values["overflow_pt"] = item["overflow_pt"]
        add(Check("lint", item.get("fixture", ""), name, bool(item.get("ok")), values, issues_text(item)))
    for t in report.get("tokens", []):
        name = f"{t.get('theme', '')} {t.get('check', 'tokens')}"
        add(Check("tokens", "(theme)", name, bool(t.get("ok")), {}, issues_text(t)))
    # Allowances and shims: parity.rs fails the run when an allowed difference is stale or a shim
    # no longer validates, so these sections are checks too. Keyed by allowance ID or shim identity.
    for kind, section in (("allowance", "allowed_differences"), ("allowed_lint", "allowed_lint")):
        for e in report.get(section, []):
            add(Check(kind, "(allowances)", e.get("id", "?"), bool(e.get("ok")), {}, str(e.get("status") or "")))
    for e in report.get("shims", []):
        name = e.get("id") or f"{e.get('constant', '?')} in {e.get('file', '?')}"
        add(Check("shim", "(allowances)", name, bool(e.get("ok")), {}, str(e.get("status") or "")))
    return out


def count_entries(report):
    """How many records of `report` read_checks() must turn into a check, one each."""
    visual = sum(len(v.get("controls", [])) for v in report.get("visual", []))
    plain = sum(len(report.get(k, [])) for k in
                ("tree", "behaviour", "lint", "tokens", "allowed_differences", "allowed_lint", "shims"))
    return visual + plain


def moved(field, base, head, thresholds):
    return abs(head - base) > thresholds.get(field, 0.0)


def compare(base_checks, head_checks, thresholds):
    """The differences between two {identity: Check} maps."""
    d = {"new_failures": [], "fixed": [], "added": [], "removed": [], "moves": []}
    for ident, h in head_checks.items():
        b = base_checks.get(ident)
        if b is None:
            (d["added"] if h.ok else d["new_failures"]).append((h, None))
            continue
        if b.ok and not h.ok:
            d["new_failures"].append((h, b))
        elif not b.ok and h.ok:
            d["fixed"].append((h, b))
        for field, hv in h.values.items():
            bv = b.values.get(field)
            if bv is not None and moved(field, bv, hv, thresholds):
                d["moves"].append((h, field, bv, hv))
    for ident, b in base_checks.items():
        if ident not in head_checks:
            d["removed"].append((b, None))
    return d


def loose_allowances(report):
    """Allowed-difference entries with a `max` whose measured value is over HEADROOM under it.

    Returns [(id, owner, field or "overflow", measured, limit)]. The measured value is the largest
    one among the checks the entry covers. An entry that covers no measured value is skipped.
    """
    visual = {}
    for v in report.get("visual", []):
        for c in v.get("controls", []):
            for f in VISUAL_FIELDS:
                if isinstance(c.get(f), (int, float)):
                    visual.setdefault((c.get("key"), v.get("scene"), f), []).append(c[f])
    # Keyed by place and rule, as the linter matches an allowance by both: one control can have a
    # clip and an overlap at the same path, and an allowance covers only its own rule.
    lint = {}
    for item in report.get("lint", []):
        if isinstance(item.get("overflow_pt"), (int, float)):
            at = (f"{item.get('fixture')}/{item.get('scene')} {item.get('path')}", item.get("rule"))
            lint[at] = max(lint.get(at, item["overflow_pt"]), item["overflow_pt"])
    out = []
    for e in report.get("allowed_differences", []):
        limit = (e.get("allow") or {}).get("max")
        t = e.get("target") or {}
        if limit is None or e.get("check") != "pixels":
            continue
        found = visual.get((t.get("component"), t.get("scene"), t.get("field")))
        if found:
            out.append((e.get("id", "?"), e.get("owner", "?"), t.get("field"), max(found), limit))
    for e in report.get("allowed_lint", []):
        limit = (e.get("allow") or {}).get("max_overflow_pt")
        found = [lint[(a, e.get("rule"))] for a in e.get("at", []) if (a, e.get("rule")) in lint]
        if limit is not None and found:
            out.append((e.get("id", "?"), e.get("owner", "?"), "overflow_pt", max(found), limit))
    return [x for x in out if x[4] > 0 and x[3] < x[4] * (1 - HEADROOM)]


def camel(fixture):
    return fixture.replace("_", "").lower()


def fixture_paths(fixture, root=ROOT):
    """The repository files of a fixture: its Rune module, its oracle fixture and its scenarios."""
    paths = []
    rune = root / "rune-intui" / "parity" / "src" / "fixtures" / f"{fixture}.rs"
    if rune.exists():
        paths.append(rune)
    oracle = root / "jewel-oracle" / "src" / "main" / "kotlin" / "fixtures"
    if oracle.is_dir():
        paths += [p for p in oracle.glob("*Fixture.kt") if camel(p.stem[: -len("Fixture")]) == camel(fixture)]
    scenarios = root / "scenarios" / fixture
    if scenarios.is_dir():
        paths.append(scenarios)
    return [p.relative_to(root) for p in paths]


def recent_commits(fixture, count=3, root=ROOT):
    """The last `count` commits that touched the fixture's files, as "sha subject" lines."""
    paths = fixture_paths(fixture, root)
    if not paths:
        return None
    try:
        out = subprocess.run(["git", "log", f"-n{count}", "--format=%h %s", "--", *map(str, paths)],
                             cwd=root, capture_output=True, text=True, check=True).stdout
    except (OSError, subprocess.CalledProcessError):
        return None
    return out.splitlines()


def render(base_report, head_report, d, commits=recent_commits):
    """The text of the comparison, as a list of lines."""
    lines = []
    base_n, head_n = len(read_checks(base_report)), len(read_checks(head_report))
    lines.append(f"BASE has {base_n} checks, HEAD has {head_n}.")
    lines.append(f"New failures: {len(d['new_failures'])}. Fixed: {len(d['fixed'])}. "
                 f"Only in HEAD: {len(d['added'])}. Only in BASE: {len(d['removed'])}. "
                 f"Values moved: {len(d['moves'])}.")

    def by_fixture(rows, key):
        groups = {}
        for row in rows:
            groups.setdefault(key(row), []).append(row)
        return dict(sorted(groups.items()))

    sections = (
        ("Checks that changed status", [("NEW", r) for r in d["new_failures"]]
         + [("FIXED", r) for r in d["fixed"]]
         + [("ADDED", r) for r in d["added"]] + [("REMOVED", r) for r in d["removed"]]),
    )
    for title, tagged in sections:
        lines += ["", f"## {title}"]
        if not tagged:
            lines.append("None.")
        for fixture, rows in by_fixture(tagged, lambda tr: tr[1][0].fixture).items():
            lines.append(f"{fixture}:")
            for tag, (c, before) in rows:
                what = {"NEW": "was passing, now fails" if before else "fails, and BASE has no such check",
                        "FIXED": "failed, now passes", "ADDED": "only in HEAD (passes)",
                        "REMOVED": "only in BASE"}[tag]
                extra = f" ({c.detail})" if c.detail and tag == "NEW" else ""
                lines.append(f"  {tag:7} {c.label()}: {what}{extra}")

    lines += ["", "## Measured values that moved"]
    if not d["moves"]:
        lines.append("None.")
    for fixture, rows in by_fixture(d["moves"], lambda r: r[0].fixture).items():
        lines.append(f"{fixture}:")
        for c, field, bv, hv in rows:
            lines.append(f"  {c.label()}: {field} {bv:.4g} -> {hv:.4g} ({hv - bv:+.4g})")

    lines += ["", "## Allowed differences with room to tighten"]
    loose = loose_allowances(head_report)
    if not loose:
        lines.append("None.")
    for ident, owner, field, measured, limit in sorted(loose):
        lines.append(f"  {ident} ({owner}): {field} measures {measured:.4g}, limit {limit:.4g} "
                     f"({1 - measured / limit:.0%} under)")

    new_fixtures = sorted({r[0].fixture for r in d["new_failures"] if r[0].fixture and not r[0].fixture.startswith("(")})
    if new_fixtures:
        lines += ["", "## Recent commits for fixtures with a new failure"]
        for fixture in new_fixtures:
            found = commits(fixture)
            lines.append(f"{fixture}:")
            if found is None:
                lines.append("  (no files found for this fixture, or git is not available)")
            for line in found or []:
                lines.append(f"  {line}")
    return lines


def load_report(path):
    p = pathlib.Path(path)
    if p.is_dir():
        p = p / "report.json"
    try:
        return json.loads(p.read_text())
    except (OSError, ValueError) as e:
        raise SystemExit(f"report_diff: cannot read {p}: {e}")


def download_run(run_id, dest):
    """Downloads the artefact of a gate or nightly run and returns the path of its report.json."""
    cmd = ["gh", "run", "download", str(run_id), "-D", str(dest),
           "--pattern", "gate-*", "--pattern", "macos-parity-*"]
    try:
        subprocess.run(cmd, check=True, capture_output=True, text=True)
    except (OSError, subprocess.CalledProcessError) as e:
        err = getattr(e, "stderr", "") or str(e)
        raise SystemExit(f"report_diff: `gh run download {run_id}` failed: {err.strip()}")
    found = sorted(pathlib.Path(dest).rglob("report.json"))
    if not found:
        raise SystemExit(f"report_diff: run {run_id} has no report.json in its gate or nightly artefact")
    return found[0]


def parse_threshold(text):
    m = re.fullmatch(r"([a-z_]+)=([0-9.]+)", text)
    if not m or m.group(1) not in THRESHOLDS:
        raise argparse.ArgumentTypeError(f"expected FIELD=VALUE with FIELD one of {', '.join(THRESHOLDS)}")
    return m.group(1), float(m.group(2))


def instability_entries(path, head_report_path):
    """The entries of the golden instability log (#369): `path` if given, else the copy in the
    artefact of the HEAD run, else the log in the golden cache. Empty when there is none."""
    import golden_instability
    if path is None and head_report_path is not None:
        found = sorted(pathlib.Path(head_report_path).parent.rglob("golden_instability.jsonl"))
        path = found[0] if found else None
    return golden_instability.read_log(path or golden_instability.default_log())


def instability_section(entries, d):
    """How often each fixture was unstable recently, and the same for fixtures with a new failure."""
    import datetime
    import golden_instability
    now = datetime.datetime.now(datetime.timezone.utc)
    lines = ["", f"## Golden instability in the last {golden_instability.DAYS} days"]
    lines += golden_instability.report_lines(entries, now) or ["None."]
    new = sorted({r[0].fixture for r in d["new_failures"] if not r[0].fixture.startswith("(")})
    if new:
        lines += ["Fixtures with a new failure:"] + golden_instability.report_lines(entries, now, new)
    return lines


def main(argv=None):
    ap = argparse.ArgumentParser(description="Compare two parity reports.")
    ap.add_argument("base", nargs="?", help="BASE report.json (or its directory)")
    ap.add_argument("head", nargs="?", help="HEAD report.json (or its directory)")
    ap.add_argument("--base-run", metavar="ID", help="use the report of this gate or nightly run as BASE")
    ap.add_argument("--head-run", metavar="ID", help="use the report of this gate or nightly run as HEAD")
    ap.add_argument("--threshold", action="append", type=parse_threshold, default=[], metavar="FIELD=VALUE",
                    help="change the move threshold of one field; defaults: "
                         + ", ".join(f"{k}={v}" for k, v in THRESHOLDS.items()))
    ap.add_argument("--no-fail", action="store_true", help="exit 0 even when HEAD has a new failure")
    ap.add_argument("--instability-log", type=pathlib.Path, metavar="PATH",
                    help="the golden instability log (default: the copy in a downloaded HEAD run, else the golden cache's)")
    args = ap.parse_args(argv)

    # A run ID replaces a path, so the positional paths fill the sides that have no run ID.
    paths = [p for p in (args.base, args.head) if p is not None]
    runs = [args.base_run, args.head_run]
    given = []
    for run in runs:
        if run is not None:
            given.append(None)
        elif paths:
            given.append(paths.pop(0))
        else:
            ap.error("give BASE and HEAD, each as a report path or as --base-run / --head-run")
    if paths:
        ap.error("too many report paths for the sides without a run ID")
    scratch = tempfile.TemporaryDirectory(prefix="report_diff_")
    sources = []
    for pos, (path, run) in enumerate(zip(given, runs)):
        sources.append(path if run is None else download_run(run, pathlib.Path(scratch.name) / str(pos)))
    base_report, head_report = (load_report(s) for s in sources)
    instability = instability_entries(args.instability_log, sources[1] if args.head_run else None)
    scratch.cleanup()

    thresholds = {**THRESHOLDS, **dict(args.threshold)}
    d = compare(read_checks(base_report), read_checks(head_report), thresholds)
    print("\n".join(render(base_report, head_report, d)))
    if instability:
        print("\n".join(instability_section(instability, d)))
    return 1 if d["new_failures"] and not args.no_fail else 0


if __name__ == "__main__":
    sys.exit(main())

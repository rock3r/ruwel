#!/usr/bin/env python3
"""Writes a short Markdown summary of a parity run for the nightly job.

Usage: nightly_summary.py OUT_DIR [STATUS_FILE ...]

OUT_DIR is the harness output directory (it holds report.json). Each STATUS_FILE has lines of the
form "step=<name> status=<exit code>", written by the nightly job for every step it runs. The
summary goes to stdout; the workflow appends it to $GITHUB_STEP_SUMMARY.
"""
import json
import pathlib
import sys


def steps(status_files):
    rows = []
    for f in status_files:
        p = pathlib.Path(f)
        if not p.exists():
            continue
        for line in p.read_text().splitlines():
            parts = dict(kv.split("=", 1) for kv in line.split() if "=" in kv)
            if "step" in parts:
                rows.append((parts["step"], parts.get("status", "?")))
    return rows


def failed_checks(report):
    out = []
    for t in report.get("tree", []):
        if not t.get("ok"):
            out.append(f"tree `{t.get('key')}`: {'; '.join(t.get('issues', []))}")
    for v in report.get("visual", []):
        for c in v.get("controls", []):
            if not c.get("ok"):
                out.append(
                    f"pixels `{v.get('scene')}` / `{c.get('key')}`: chrome {c.get('chrome_ratio', 0):.2%} over tolerance,"
                    f" text mean delta {c.get('text_mean_delta')}"
                )
    for b in report.get("behaviour", []):
        if not b.get("ok"):
            out.append(f"behaviour `{b.get('scenario')}` step {b.get('step')}: {'; '.join(b.get('issues', []))}")
    return out


def main():
    if len(sys.argv) < 2:
        print(__doc__)
        return 2
    out_dir = pathlib.Path(sys.argv[1])
    lines = ["## Ruwel nightly", ""]
    rows = steps(sys.argv[2:])
    if rows:
        lines += ["| Step | Result |", "| --- | --- |"]
        lines += [f"| {name} | {'pass' if code == '0' else f'FAIL (exit {code})'} |" for name, code in rows]
        lines.append("")
    report_path = out_dir / "report.json"
    if report_path.exists():
        report = json.loads(report_path.read_text())
        total = sum(len(report.get(k, [])) for k in ("tree", "behaviour")) + sum(
            len(v.get("controls", [])) for v in report.get("visual", [])
        )
        fails = failed_checks(report)
        lines.append(f"Parity: {total - len(fails)} of {total} checks pass.")
        if fails:
            lines += ["", "Failed checks:", ""] + [f"- {f}" for f in fails[:40]]
            if len(fails) > 40:
                lines.append(f"- ... and {len(fails) - 40} more (see report.json in the artefacts)")
    else:
        lines.append("Parity: no report.json (the harness did not get as far as the comparison).")
    print("\n".join(lines))
    return 0


if __name__ == "__main__":
    sys.exit(main())

#!/usr/bin/env python3
"""Writes a short Markdown summary of a parity run for the nightly job.

Usage: nightly_summary.py OUT_DIR [STATUS_FILE ...]

OUT_DIR is the harness output directory (it holds report.json, and stream.json from the Markdown
stream benchmark). Each STATUS_FILE has lines of the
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
                where = f"pixels `{v.get('fixture', '')}/{v.get('scene')}` / `{c.get('key')}`"
                if c.get("rule") == "image":
                    out.append(f"{where}: image mean delta {c.get('image_mean_delta', 0):.2f}")
                else:
                    parts = [f"chrome {c.get('chrome_ratio', 0):.2%} over tolerance",
                             f"text mean delta {c.get('text_mean_delta')}"]
                    if "text_ink_delta" in c:
                        parts.append(f"text ink delta {c['text_ink_delta']:g}"
                                     f" (Jewel {c.get('text_ink_jewel')}, Rune {c.get('text_ink_rune')})")
                    if "glyph_mean_delta" in c:
                        parts.append(f"glyph mean delta {c['glyph_mean_delta']:.2f}")
                    out.append(f"{where}: {', '.join(parts)}")
    for b in report.get("behaviour", []):
        if not b.get("ok"):
            out.append(f"behaviour `{b.get('scenario')}` step {b.get('step')}: {'; '.join(b.get('issues', []))}")
    for item in report.get("lint", []):
        if not item.get("ok"):
            where = f"lint `{item.get('fixture', '')}/{item.get('scene', '')}`"
            if item.get("rule"):
                where += f" [{item['rule']}]"
            if item.get("key") or item.get("path"):
                where += f" `{item.get('key') or '?'}` ({item.get('path') or '?'})"
            out.append(f"{where}: {'; '.join(item.get('issues', []))}")
    return out


def short(commit):
    return str(commit)[:7] if commit else "?"


def provenance_line(report):
    """One line on which runs made the compared outputs, from report["provenance"]."""
    p = report.get("provenance") or {}
    jewel, screen, rune = (p.get(k) or {} for k in ("jewel", "jewel_screen", "rune"))
    if not (jewel or screen or rune):
        return "Provenance: not recorded."
    if jewel or screen:
        j = jewel or screen
        v, git, jdk, os_ = (j.get(k) or {} for k in ("versions", "git", "jdk", "os"))
        dirty = "+dirty" if git.get("dirty") else ""
        # Jewel built from source also names its intellij-community commit (jewel-oracle/jewel.properties).
        source = f" from {short(v['jewel_source'])}" if v.get("jewel_source") else ""
        jewel_part = (f"Jewel {v.get('jewel', '?')}{source}, Compose {v.get('compose', '?')}"
                      f" (oracle {short(git.get('commit'))}{dirty}, JDK {jdk.get('version', '?')},"
                      f" {os_.get('name', '?')} {os_.get('version', '?')}")
        if screen:
            r = screen.get("renderer") or {}
            jewel_part += f", on screen {r.get('api', '?')} at {(screen.get('display') or {}).get('scale', '?')}x"
        else:
            jewel_part += ", no on-screen record"
        jewel_part += ")"
    else:
        jewel_part = "Jewel not recorded"
    if rune:
        r, git, gpu = (rune.get(k) or {} for k in ("rune", "git", "gpu"))
        patch = {True: " with patch", False: " without patch"}.get(r.get("patch_applied"), "")
        dirty = "+dirty" if git.get("dirty") else ""
        gpu_s = f"{gpu.get('name', '?')} {gpu.get('backend', '')}".strip() if gpu else "GPU unknown"
        rune_part = (f"Rune {short(r.get('revision'))}{patch} (Ruwel {short(git.get('commit'))}{dirty}, {gpu_s},"
                     f" {(rune.get('display') or {}).get('scale', '?')}x)")
    else:
        rune_part = "Rune not recorded"
    return f"Provenance: {jewel_part} vs {rune_part}."


def stream_bench(path):
    """The table of the Markdown stream benchmark (docs/MARKDOWN_STREAM_BENCH.md), if it wrote its numbers."""
    try:
        documents = json.loads(path.read_text())["documents"]
        rows = [(d["name"], d["frame_ms"]["p50"]["median"], d["frame_ms"]["p95"]["median"], d["total_ms"]["median"],
                 d["heap_bytes"]["finished"]["median"] / 1e6) for d in documents]
    except (OSError, ValueError, KeyError, TypeError):
        return []
    return (["", "Markdown that streams in (medians, for information only):", "",
             "| Document | Frame | Frame, 95% | Total | Heap |", "| --- | --: | --: | --: | --: |"]
            + [f"| `{name}` | {frame:.1f} ms | {slow:.1f} ms | {total / 1e3:.1f} s | {heap:.0f} MB |"
               for name, frame, slow, total, heap in rows])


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
        total = sum(len(report.get(k, [])) for k in ("tree", "behaviour", "lint")) + sum(
            len(v.get("controls", [])) for v in report.get("visual", [])
        )
        fails = failed_checks(report)
        lines.append(f"Parity: {total - len(fails)} of {total} checks pass.")
        lines += ["", provenance_line(report)]
        if fails:
            lines += ["", "Failed checks:", ""] + [f"- {f}" for f in fails[:40]]
            if len(fails) > 40:
                lines.append(f"- ... and {len(fails) - 40} more (see report.json in the artefacts)")
    else:
        lines.append("Parity: no report.json (the harness did not get as far as the comparison).")
    lines += stream_bench(out_dir / "stream.json")
    print("\n".join(lines))
    return 0


if __name__ == "__main__":
    sys.exit(main())

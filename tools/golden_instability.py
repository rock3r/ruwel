#!/usr/bin/env python3
"""A log of unstable and drifting on-screen goldens, kept between CI runs (issue #369).

Usage:
  golden_instability.py record --parity-log LOG --run ID --workflow NAME [--attempt N] [--sha SHA]
                               [--log PATH] [--export PATH]
      Read the output of one ./run_parity.sh run (LOG) and append to the log: one "run" line for the
      run, and one line for each unstable or drifting golden. A run that is already in the log is
      not added again. --export also copies the whole log to PATH, for the run's artefacts.
  golden_instability.py summary --run ID [--attempt N] [--log PATH] [--days D] [--often K]
      Markdown for the run summary. It splits this run's unstable fixtures into fixtures that are
      often unstable (in K or more earlier runs of the last D days), fixtures that were unstable
      once before, and new failures. Then it lists how often each fixture was unstable recently.
  golden_instability.py show [--log PATH] [--days D]
      The same counts for every fixture, as plain text.

The parity log has two kinds of line that this tool reads:
  * `UNSTABLE <fixture>/<scene>.png (<N> px differ)`, from capture_goldens.sh: the two on-screen
    captures of one run do not agree.
  * `GOLDEN DRIFT <fixture>/<scene>.png: <N> pixels differ from the cached golden` (or another
    reason), from tools/golden_cache.py with --fresh: a capture differs from the cache entry with
    the same key.
It also reads `goldens: <H> of <T> fixtures from the cache; capturing on screen: a, b, ...`, also
from tools/golden_cache.py, to know which fixtures the run captured on screen. Only a captured
fixture can be unstable, so only those runs count for its rate.

Each log line is one JSON object. A run line:
  {"kind": "run", "date": ..., "run": ..., "attempt": ..., "workflow": ..., "sha": ..., "captured": [...]}
An event line:
  {"kind": "unstable" | "drift", "date": ..., "run": ..., "attempt": ..., "workflow": ..., "sha": ...,
   "fixture": ..., "scene": ..., "pixels": N or null, "detail": ...}

The log is $RUWEL_INSTABILITY_LOG, or instability.jsonl in the golden cache
(tools/golden_cache.py). The cache lives on the self-hosted Mac runner and is kept between runs,
so the nightly and the gate workflows write to the same log. Lines older than --keep-days (365 by
default) are dropped when a run is recorded.
"""
import argparse
import datetime
import fcntl
import json
import os
import pathlib
import re
import shutil
import sys

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))

LOG_NAME = "instability.jsonl"
DAYS = 30
OFTEN = 2
KEEP_DAYS = 365

UNSTABLE_RE = re.compile(r"^UNSTABLE (?P<fixture>[^/\s]+)/(?P<scene>\S+)\.png \((?P<size>.*) px differ\)\s*$")
DRIFT_RE = re.compile(r"^GOLDEN DRIFT (?P<fixture>[^/\s]+)/(?P<scene>\S+)\.png: (?P<detail>.*?)\s*$")
DRIFT_PIXELS_RE = re.compile(r"^(\d+) pixels differ")
CAPTURING_RE = re.compile(r"^goldens: \d+ of \d+ fixtures from the cache; capturing on screen: (?P<list>.*?)\s*$")
# golden_cache.py prints "capturing on screen" before the capture runs. These lines say that the
# capture then failed, for all of those fixtures or for the named ones.
CAPTURE_FAILED = "goldens: the on-screen capture failed"
NOT_WRITTEN_RE = re.compile(r"^goldens: the capture did not write (?P<list>.*?)\s*$")


def default_log():
    if os.environ.get("RUWEL_INSTABILITY_LOG"):
        return pathlib.Path(os.environ["RUWEL_INSTABILITY_LOG"])
    import golden_cache  # only for the cache location
    return golden_cache.default_cache() / LOG_NAME


def to_pixels(text):
    """A pixel count from `magick compare -metric AE` output (for example "12" or "1.2e+06"), or
    None when it is not a number (for example when the two frames have different sizes)."""
    try:
        return int(round(float(text)))
    except (TypeError, ValueError):
        return None


def parse_parity_log(text):
    """(captured fixtures, events) of one ./run_parity.sh output. Each event is a dict with
    kind, fixture, scene, pixels and detail."""
    captured, events, failed, pending = [], [], set(), []
    for line in text.splitlines():
        line = line.rstrip("\r")
        if m := CAPTURING_RE.match(line):
            pending = [f for f in (x.strip() for x in m.group("list").split(",")) if f]
            captured += [f for f in pending if f not in captured]
        elif line.strip() == CAPTURE_FAILED:
            failed.update(pending)
        elif m := NOT_WRITTEN_RE.match(line):
            failed.update(f for f in (x.strip() for x in m.group("list").split(",")) if f)
        elif m := UNSTABLE_RE.match(line):
            events.append({"kind": "unstable", "fixture": m.group("fixture"), "scene": m.group("scene"),
                           "pixels": to_pixels(m.group("size")),
                           "detail": "the two captures of this run differ"
                           + ("" if to_pixels(m.group("size")) is not None else f" ({m.group('size')})")})
        elif m := DRIFT_RE.match(line):
            d = DRIFT_PIXELS_RE.match(m.group("detail"))
            events.append({"kind": "drift", "fixture": m.group("fixture"), "scene": m.group("scene"),
                           "pixels": int(d.group(1)) if d else None, "detail": m.group("detail")})
    # A failed capture is no stable observation, so it does not count as a captured run. A fixture
    # with an UNSTABLE line was still compared, so it stays.
    compared = {e["fixture"] for e in events}
    captured = [f for f in captured if f not in failed or f in compared]
    return captured, events


def stamp(now):
    return now.astimezone(datetime.timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")


def parse_date(text):
    try:
        return datetime.datetime.strptime(text, "%Y-%m-%dT%H:%M:%SZ").replace(tzinfo=datetime.timezone.utc)
    except (TypeError, ValueError):
        return None


def run_key(entry):
    return (str(entry.get("run")), int(entry.get("attempt") or 1))


def make_lines(captured, events, run, attempt, workflow, sha, now):
    base = {"date": stamp(now), "run": str(run), "attempt": int(attempt), "workflow": workflow, "sha": sha or ""}
    return [dict(base, kind="run", captured=sorted(captured))] + [dict(base, **e) for e in events]


def read_log(path):
    """Every entry of the log at `path`. A missing log is empty; a broken line is skipped."""
    out = []
    try:
        text = pathlib.Path(path).read_text()
    except FileNotFoundError:
        return out
    for line in text.splitlines():
        try:
            e = json.loads(line)
        except ValueError:
            continue
        if isinstance(e, dict) and e.get("kind") and e.get("run") is not None:
            out.append(e)
    return out


def append(path, lines, now, keep_days=KEEP_DAYS):
    """Adds `lines` (one run) to the log at `path`, under a lock. Drops entries older than
    `keep_days`. Returns False, and changes nothing, when the run is already in the log."""
    path = pathlib.Path(path)
    path.parent.mkdir(parents=True, exist_ok=True)
    with open(path.with_name(path.name + ".lock"), "w") as lock:
        fcntl.flock(lock, fcntl.LOCK_EX)
        entries = read_log(path)
        key = run_key(lines[0])
        if any(e.get("kind") == "run" and run_key(e) == key for e in entries):
            return False
        cutoff = now - datetime.timedelta(days=keep_days)
        kept = [e for e in entries if (parse_date(e.get("date")) or now) >= cutoff]
        tmp = path.with_name(f".{path.name}.tmp{os.getpid()}")
        tmp.write_text("".join(json.dumps(e, sort_keys=True) + "\n" for e in kept + lines))
        tmp.replace(path)
    return True


def history(entries, now, days=DAYS, exclude=None):
    """{fixture: counts} over the runs of the last `days` days, without the run `exclude`.
    counts: runs (runs that captured the fixture on screen), unstable_runs (runs with at least one
    unstable or drifting golden of it), events, max_pixels and last (the date of the last event)."""
    since = now - datetime.timedelta(days=days)

    def recent(e):
        d = parse_date(e.get("date"))
        return d is not None and d >= since and run_key(e) != exclude

    runs = {}
    for e in entries:
        if recent(e):
            runs.setdefault(run_key(e), set())
            if e.get("kind") == "run":
                runs[run_key(e)].update(e.get("captured") or [])
            elif e.get("fixture"):
                runs[run_key(e)].add(e["fixture"])
    out = {}
    for fixtures in runs.values():
        for fx in fixtures:
            out.setdefault(fx, {"runs": 0, "unstable_runs": 0, "events": 0, "max_pixels": None, "last": None})["runs"] += 1
    unstable = {}
    for e in entries:
        if recent(e) and e.get("kind") in ("unstable", "drift") and e.get("fixture"):
            c = out[e["fixture"]]
            c["events"] += 1
            unstable.setdefault(e["fixture"], set()).add(run_key(e))
            if isinstance(e.get("pixels"), int):
                c["max_pixels"] = max(c["max_pixels"] or 0, e["pixels"])
            c["last"] = max(c["last"] or "", e.get("date") or "")
    for fx, keys in unstable.items():
        out[fx]["unstable_runs"] = len(keys)
    return out


def classify(entries, key, now, days=DAYS, often=OFTEN):
    """This run's unstable fixtures, as {"often": ..., "before": ..., "new": ...}. Each value is a
    sorted list of (fixture, this run's events, earlier counts or None). "often": unstable in
    `often` or more earlier runs of the last `days` days; "before": unstable in fewer, but at least
    one; "new": in none of them."""
    earlier = history(entries, now, days, exclude=key)
    current = {}
    for e in entries:
        if run_key(e) == key and e.get("kind") in ("unstable", "drift") and e.get("fixture"):
            current.setdefault(e["fixture"], []).append(e)
    out = {"often": [], "before": [], "new": []}
    for fx in sorted(current):
        h = earlier.get(fx)
        n = h["unstable_runs"] if h else 0
        out["often" if n >= often else "before" if n else "new"].append((fx, current[fx], h))
    return out


def size_text(e):
    return f"{e['pixels']} px" if isinstance(e.get("pixels"), int) else (e.get("detail") or "size unknown")


def event_text(e):
    what = "unstable" if e.get("kind") == "unstable" else "drift from the cache"
    return f"`{e.get('scene')}` {what}, {size_text(e)}"


def rate_text(h):
    if not h:
        return "no earlier run captured it"
    return f"unstable in {h['unstable_runs']} of {h['runs']} earlier runs"


def summary(entries, key, now, days=DAYS, often=OFTEN, top=15):
    """Markdown lines for the run summary."""
    lines = ["### Golden instability", ""]
    if not any(run_key(e) == key and e.get("kind") == "run" for e in entries):
        lines.append("This run is not in the instability log. Recording it failed or did not run.")
        lines.append("")
    split = classify(entries, key, now, days, often)
    if not any(split.values()):
        lines.append("No unstable or drifting golden in this run.")
    titles = {"often": f"Often unstable (in {often} or more earlier runs of the last {days} days)",
              "before": f"Unstable once before in the last {days} days",
              "new": f"New: not unstable in any earlier run of the last {days} days"}
    for group in ("new", "before", "often"):
        if split[group]:
            lines += [f"**{titles[group]}**", ""]
            for fx, events, h in split[group]:
                shown = "; ".join(event_text(e) for e in events[:5])
                more = f"; and {len(events) - 5} more" if len(events) > 5 else ""
                lines.append(f"- `{fx}` ({rate_text(h)}): {shown}{more}")
            lines.append("")
    recent = history(entries, now, days)
    rows = sorted(((fx, c) for fx, c in recent.items() if c["unstable_runs"]),
                  key=lambda r: (-r[1]["unstable_runs"] / r[1]["runs"], -r[1]["unstable_runs"], r[0]))
    if lines[-1]:
        lines.append("")
    if rows:
        lines += [f"Fixtures unstable in the last {days} days (this run included):", "",
                  "| Fixture | Unstable runs | Captured runs | Largest difference | Last |",
                  "| --- | --- | --- | --- | --- |"]
        for fx, c in rows[:top]:
            biggest = f"{c['max_pixels']} px" if c["max_pixels"] is not None else "unknown"
            lines.append(f"| `{fx}` | {c['unstable_runs']} | {c['runs']} | {biggest} | {(c['last'] or '')[:10]} |")
        if len(rows) > top:
            lines.append(f"| ... and {len(rows) - top} more | | | | |")
    else:
        lines.append(f"No fixture was unstable in the last {days} days.")
    return lines


def report_lines(entries, now, fixtures=None, days=DAYS):
    """Plain-text lines on how often each fixture was unstable recently, for tools/report_diff.py.
    With `fixtures`, only those fixtures; else every fixture that was unstable."""
    h = history(entries, now, days)
    names = sorted(fixtures) if fixtures is not None else sorted(fx for fx, c in h.items() if c["unstable_runs"])
    lines = []
    for fx in names:
        c = h.get(fx)
        if c is None:
            lines.append(f"  {fx}: not captured on screen in the last {days} days")
        else:
            biggest = f", largest difference {c['max_pixels']} px" if c["max_pixels"] is not None else ""
            lines.append(f"  {fx}: unstable in {c['unstable_runs']} of {c['runs']} runs{biggest}")
    return lines


def main(argv=None):
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    sub = ap.add_subparsers(dest="cmd", required=True)
    rec = sub.add_parser("record")
    rec.add_argument("--parity-log", required=True, type=pathlib.Path)
    rec.add_argument("--run", required=True)
    rec.add_argument("--attempt", type=int, default=1)
    rec.add_argument("--workflow", required=True)
    rec.add_argument("--sha", default="")
    rec.add_argument("--keep-days", type=int, default=KEEP_DAYS)
    rec.add_argument("--export", type=pathlib.Path)
    summ = sub.add_parser("summary")
    summ.add_argument("--run", required=True)
    summ.add_argument("--attempt", type=int, default=1)
    summ.add_argument("--often", type=int, default=OFTEN)
    show = sub.add_parser("show")
    for p in (rec, summ, show):
        p.add_argument("--log", type=pathlib.Path, default=None)
    for p in (summ, show):
        p.add_argument("--days", type=int, default=DAYS)
    a = ap.parse_args(argv)
    log = a.log or default_log()
    now = datetime.datetime.now(datetime.timezone.utc)
    if a.cmd == "record":
        try:
            text = a.parity_log.read_text(errors="replace")
        except OSError as e:
            print(f"golden_instability: cannot read {a.parity_log}: {e}", file=sys.stderr)
            return 1
        captured, events = parse_parity_log(text)
        added = append(log, make_lines(captured, events, a.run, a.attempt, a.workflow, a.sha, now), now, a.keep_days)
        print(f"golden_instability: {'recorded' if added else 'already recorded:'} run {a.run} attempt {a.attempt},"
              f" {len(captured)} fixtures captured, {len(events)} unstable or drifting goldens, in {log}")
        if a.export:
            a.export.parent.mkdir(parents=True, exist_ok=True)
            shutil.copyfile(log, a.export)
        return 0
    entries = read_log(log)
    if a.cmd == "summary":
        print("\n".join(summary(entries, (str(a.run), a.attempt), now, a.days, a.often)))
        return 0
    lines = report_lines(entries, now, days=a.days)
    print(f"Golden instability in the last {a.days} days ({log}):")
    print("\n".join(lines) if lines else "  none")
    return 0


if __name__ == "__main__":
    sys.exit(main())

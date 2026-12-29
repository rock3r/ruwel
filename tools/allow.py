#!/usr/bin/env python3
"""Proposes allowed-difference entries from parity reports, with guards (#367).

Usage:
  tools/allow.py REPORT [REPORT ...]              list failing checks that no entry covers
  tools/allow.py --run ID [--run ID ...]          the same, from the report of a gate or nightly run
  tools/allow.py REPORT --owner '#N' --reason '...'           print the proposed entries as a diff
  tools/allow.py REPORT --owner '#N' --reason '...' --write   apply the diff

REPORT is a report.json, or a directory that holds one. Give more than one report (or run) when
you have more than one capture of the same check: the tool uses the larger measured value.

It reads the allowed differences in parity/allowed/ (pixel checks: shared.json and one file per
fixture) and parity/allowed_lint.json (layout lint, fixture scope). It lists:
  * failing pixel and lint checks that no entry covers,
  * entries whose limit the check exceeds ("insufficient"), and
  * entries in the reports that fail for a reason this tool does not handle.

With --owner and --reason it proposes one new entry per uncovered check. Rules:
  * Nothing is proposed or written without both --owner and --reason.
  * The owner is "#N" or "owner/repo#N" and must be an open issue (checked on GitHub like
    tools/check_owners.py; --offline skips only this lookup, and says so).
  * The reason says why Ruwel differs from Jewel. The tool appends where the value came from (the
    run ID, the display scale, the value). A reason that is only a run ID is refused.
  * The limit is the measured value times LIMIT_FACTOR, rounded up to three significant digits.
    The comparator fails a limit when the measured value is under 80% of it, so the factor must be
    well under 1.25.
  * Pixel checks are proposed only from on-screen reports (provenance jewel_screen kind
    "on_screen"): the limits are judged against on-screen goldens. A headless pixel check is
    refused, also when it is a frame of a `"screen": false` scenario in an on-screen report. Lint values do not depend on the run kind.
  * An existing limit is raised only with --raise. The tool then prints the old and the new value.
  * Existing entries are never touched, except the limit of an entry raised with --raise.
  * A new pixel entry goes into the file of the fixture that has the control,
    parity/allowed/<fixture>.json. The tool makes that file when the fixture has none yet. A raised
    limit stays in the file that holds its entry.
  * Lint entries for the same fixture, rule and key that fail in several scenes become one entry
    when a scene pattern matches exactly those scenes. Pixel entries name one scene each: the
    entry format has no scene list.

Python 3 standard library only. Exit codes: 0 done (or nothing to do), 1 something was refused or
needs --raise, 2 bad input.
"""
import argparse
import difflib
import json
import math
import os
import pathlib
import re
import sys
import tempfile

import allowed_files
import check_owners
import report_diff

ROOT = pathlib.Path(__file__).resolve().parent.parent
LINT = "parity/allowed_lint.json"

# The new limit is the measured value times this factor. The comparator fails an entry as loose
# when measured < limit * (1 - 0.2), so a limit must stay under 1.25 times the measured value. A
# factor of 1.10 starts an entry at 91% of its limit, and leaves room for a capture that measures
# a few percent lower. Existing entries use 1.06 to 1.15.
LIMIT_FACTOR = 1.10

# The budgets of parity.rs, for a report that has no "budgets" section.
DEFAULT_BUDGETS = {"chrome_budget": 0.02, "text_mean_budget": 12.0, "text_ink_tol": 4.0, "image_mean_budget": 1.0}
BUDGET_OF = {"chrome_ratio": "chrome_budget", "text_mean_delta": "text_mean_budget",
             "text_ink_delta": "text_ink_tol", "image_mean_delta": "image_mean_budget",
             "glyph_mean_delta": "image_mean_budget"}
PIXEL_FIELDS = tuple(BUDGET_OF)

# The linter reports overflow in steps of 0.01 pt, so the real value can be 0.005 pt higher.
LINT_ROUNDING = 0.005

# Rules whose entries have no limit (parity/allowed_lint.json: BOOLEAN_RULES in layout_lint.rs).
BOOLEAN_RULES = {"duplicate-key", "focus-occluded", "text-hygiene", "a11y-unnamed-control",
                 "a11y-input-role", "invisible-text-contrast", "stale-image"}


class Refusal(Exception):
    """A request the tool refuses, with the reason."""


def die(message):
    print(f"allow: {message}", file=sys.stderr)
    raise SystemExit(2)


# ---- numbers -------------------------------------------------------------------------------

def ceil_sig(x, digits=3):
    """`x` rounded up to `digits` significant digits."""
    if x <= 0:
        return 0.0
    exp = math.floor(math.log10(x))
    places = digits - 1 - exp
    scale = 10.0 ** places
    return round(math.ceil(x * scale - 1e-9) / scale, max(places, 0) if places > 0 else 0)


def pixel_limit(measured):
    return ceil_sig(measured * LIMIT_FACTOR)


def lint_limit(measured):
    """The limit for a reported overflow: the report rounds to 0.01 pt, so allow for that."""
    return ceil_sig(max(measured * LIMIT_FACTOR, measured + LINT_ROUNDING))


def fmt(x):
    return f"{x:.4g}"


# ---- reading reports -----------------------------------------------------------------------

class Source:
    """One report and where it came from."""

    def __init__(self, report, label, run=None):
        self.report = report
        self.label = label
        self.run = run
        prov = (report.get("provenance") or {})
        screen = prov.get("jewel_screen") or {}
        self.kind = screen.get("kind")
        self.time = screen.get("time")
        display = (prov.get("rune") or {}).get("display") or {}
        self.scale = display.get("scale")
        self.budgets = {**DEFAULT_BUDGETS, **(report.get("budgets") or {})}

    @property
    def on_screen(self):
        return self.kind == "on_screen"

    def judges(self, visual):
        """Whether the frame `visual` was compared with an on-screen golden. The frames of a scenario
        with `"screen": false` come from the headless oracle in an on-screen report too."""
        return self.on_screen and visual.get("golden") != "headless"

    def provenance_text(self):
        scale = f" at {self.scale:g}x" if isinstance(self.scale, (int, float)) else ""
        if self.run:
            return f"in gate run {self.run}", scale
        return f"in a report made {self.time or 'at an unknown time'}", scale


def load_sources(paths, runs):
    sources = []
    scratch = tempfile.TemporaryDirectory(prefix="allow_")
    try:
        for p in paths:
            sources.append(Source(report_diff.load_report(p), str(p)))
        for n, run in enumerate(runs):
            found = report_diff.download_run(run, pathlib.Path(scratch.name) / str(n))
            sources.append(Source(report_diff.load_report(found), f"run {run}", run=str(run)))
    finally:
        scratch.cleanup()
    return sources


class Pixel:
    """The largest measured value of one pixel target (component, scene, field)."""

    def __init__(self, component, scene, field):
        self.component, self.scene, self.field = component, scene, field
        self.value = 0.0
        self.fixtures = set()
        self.sources = []   # the sources that measured the largest value

    def add(self, value, fixture, source):
        if fixture:
            self.fixtures.add(fixture)
        if value > self.value:
            self.value, self.sources = value, [source]
        elif value == self.value and source not in self.sources:
            self.sources.append(source)


def read_pixels(sources):
    """(measured, headless): {(component, scene, field): Pixel} from on-screen frames, and the
    targets that fail only in headless ones."""
    measured, headless = {}, {}
    for src in sources:
        budgets = src.budgets
        for v in src.report.get("visual", []):
            for c in v.get("controls", []):
                for field in PIXEL_FIELDS:
                    value = c.get(field)
                    if not isinstance(value, (int, float)):
                        continue
                    key = (c.get("key", ""), v.get("scene", ""), field)
                    if src.judges(v):
                        measured.setdefault(key, Pixel(*key)).add(float(value), v.get("fixture", ""), src)
                    elif value > budgets[BUDGET_OF[field]]:
                        headless.setdefault(key, Pixel(*key)).add(float(value), v.get("fixture", ""), src)
    return measured, headless


class LintHit:
    def __init__(self, fixture, scene, rule, key, path, overflow, source):
        self.fixture, self.scene, self.rule, self.key, self.path, self.overflow = fixture, scene, rule, key, path, overflow
        self.source = source


def read_lint(sources):
    """(hits, frames, unallowable): every lint violation of the reports as LintHit, the scenes of
    each fixture, and failing items that no entry can cover (the lint file itself is unreadable)."""
    hits, frames, unallowable = [], {}, []
    for src in sources:
        for item in src.report.get("lint", []):
            fixture, scene = item.get("fixture"), item.get("scene")
            if fixture and scene:
                frames.setdefault(fixture, set()).add(scene)
            rule = item.get("rule")
            if not rule:
                continue
            if rule == "<lint>":
                if not item.get("ok"):
                    unallowable.append(f"{fixture} {scene}: {'; '.join(item.get('issues') or [])}")
                continue
            hits.append(LintHit(fixture, scene, rule, item.get("key") or "", item.get("path") or "",
                                float(item.get("overflow_pt") or 0.0), src))
    return hits, frames, unallowable


# ---- matching entries ----------------------------------------------------------------------

def glob(pattern, text):
    """`*` matches any run of characters, as the linter's glob does. No other wildcard."""
    return re.fullmatch(".*".join(re.escape(p) for p in pattern.split("*")), text, re.S) is not None


def lint_entry_matches(entry, hit):
    t = entry.get("target") or {}
    if entry.get("scope") != "fixture" or entry.get("rule") != hit.rule or t.get("fixture") != hit.fixture:
        return False
    if not glob(t.get("scene", ""), hit.scene or ""):
        return False
    if t.get("path") is not None and not glob(t["path"], hit.path):
        return False
    if t.get("key") is not None and not glob(t["key"], hit.key):
        return False
    return True


# ---- the plan ------------------------------------------------------------------------------

class Plan:
    def __init__(self):
        self.new_pixel = []     # [(Pixel, limit)]
        self.new_lint = []      # [entry dict (without reason/owner), measured, [scenes]]
        self.raises = []        # [(file, id, old, new, measured)]
        self.refused = []       # [text]
        self.other_insufficient = []   # [text]
        self.unallowable = []   # [text]


# Jewel's own test tags, as `is_jewel_internal` in rune-intui/parity/src/bin/parity/allowed.rs has them: the
# comparator refuses an entry that names one, because Jewel puts it on every component of a kind.
JEWEL_INTERNAL_PREFIX = "Jewel."
JEWEL_INTERNAL_KEYS = ("SpeedSearchArea.Input",)


def is_jewel_internal(key):
    return key.startswith(JEWEL_INTERNAL_PREFIX) or key in JEWEL_INTERNAL_KEYS


def plan(sources, diff_entries, lint_entries, diff_files=None):
    """The plan for `sources`. `diff_files` maps an entry id of `diff_entries` to the file that holds
    it (parity/allowed/shared.json when it is not given)."""
    diff_files = diff_files or {}
    p = Plan()
    measured, headless = read_pixels(sources)
    budgets = sources[0].budgets if sources else DEFAULT_BUDGETS

    pixel_by_target = {}
    for e in diff_entries:
        if e.get("check") == "pixels":
            t = e.get("target") or {}
            pixel_by_target[(t.get("component"), t.get("scene"), t.get("field"))] = e
    for key in sorted(measured):
        px = measured[key]
        if px.value <= budgets[BUDGET_OF[px.field]]:
            continue
        if is_jewel_internal(px.component):
            p.refused.append(f"pixels {px.component} {px.scene} {px.field} measures {fmt(px.value)}, but "
                             f"{px.component} is a Jewel-internal key that the comparator refuses in an entry; "
                             f"allow it under the fixture's own key")
            continue
        entry = pixel_by_target.get(key)
        if entry is None and len(px.fixtures) != 1:
            p.refused.append(f"pixels {px.component} {px.scene} {px.field} measures {fmt(px.value)} in "
                             f"{len(px.fixtures)} fixtures ({', '.join(sorted(px.fixtures)) or 'none named'}), so the "
                             f"tool cannot tell whose file of allowed differences takes the entry")
        elif entry is None:
            p.new_pixel.append((px, pixel_limit(px.value)))
        elif px.value > (entry.get("allow") or {}).get("max", math.inf):
            old = entry["allow"]["max"]
            p.raises.append((diff_files.get(entry["id"], allowed_files.SHARED), entry["id"], old, pixel_limit(px.value), px.value,
                             f"{px.component} {px.scene} {px.field}", px))
    for key in sorted(headless):
        if key in measured and measured[key].value > budgets[BUDGET_OF[key[2]]]:
            continue
        if key in pixel_by_target and headless[key].value <= (pixel_by_target[key].get("allow") or {}).get("max", math.inf):
            continue
        px = headless[key]
        p.refused.append(f"pixels {px.component} {px.scene} {px.field} measures {fmt(px.value)} in a headless frame "
                         f"({', '.join(s.label for s in px.sources)}); limits are judged against on-screen goldens, "
                         f"so give an on-screen report or run")

    hits, frames, unallowable = read_lint(sources)
    p.unallowable += unallowable
    raised, groups = {}, {}
    for h in hits:
        covering = [e for e in lint_entries if lint_entry_matches(e, h)]
        if covering:
            e = covering[0]
            limit = (e.get("allow") or {}).get("max_overflow_pt")
            if limit is not None and h.overflow > limit:
                cur = raised.get(e["id"])
                raised[e["id"]] = max(cur, h.overflow) if cur else h.overflow
            continue
        failing = (h.fixture, h.rule, h.key or h.path, bool(h.key))
        groups.setdefault(failing, []).append(h)
    # A raise needs the largest value among everything the entry covers, as the comparator judges it.
    for e in lint_entries:
        if e["id"] in raised:
            top = max([h.overflow for h in hits if lint_entry_matches(e, h)])
            p.raises.append((LINT, e["id"], e["allow"]["max_overflow_pt"], lint_limit(top), top,
                             f"{e['id']} (lint)", None))
    for (fixture, rule, name, by_key), group in sorted(groups.items()):
        failing_scenes = sorted({h.scene for h in group})
        peak = max(h.overflow for h in group)
        for scenes in scene_patterns(fixture, failing_scenes, frames):
            target = {"fixture": fixture, "scene": scenes}
            target["key" if by_key else "path"] = name
            entry = {"id": slug(fixture, rule, name), "scope": "fixture", "rule": rule, "target": target,
                     "allow": {} if rule in BOOLEAN_RULES else {"max_overflow_pt": lint_limit(peak)}}
            covers = [h for h in group if glob(scenes, h.scene)]
            top = max(h.overflow for h in covers)
            if rule not in BOOLEAN_RULES:
                entry["allow"]["max_overflow_pt"] = lint_limit(top)
            peak_sources = [h.source for h in covers if h.overflow == top]
            p.new_lint.append([entry, top, sorted({h.scene for h in covers}), list(dict.fromkeys(peak_sources))])

    seen = set()
    for src in sources:
        for section in ("allowed_differences", "allowed_lint"):
            for e in src.report.get(section, []):
                if str(e.get("status", "")).startswith("insufficient") and e.get("id") not in seen:
                    seen.add(e.get("id"))
                    in_files = any(r[1] == e.get("id") for r in p.raises)
                    handled = e.get("check") == "pixels" or section == "allowed_lint"
                    if not (handled and in_files):
                        p.other_insufficient.append(f"{e.get('id')} ({e.get('check', 'lint')}, owner {e.get('owner')}): {e.get('status')}")
    return p


def scene_patterns(fixture, failing, frames):
    """Scene patterns that cover `failing` scenes: one `*` pattern when it covers exactly those of
    the fixture's scenes that are in `failing`, else one exact scene per entry."""
    if len(failing) == 1:
        return failing
    known = frames.get(fixture, set()) | set(failing)
    candidates = []
    if set(failing) == known:
        candidates.append("*")
    prefix = os.path.commonprefix(failing)
    if prefix:
        candidates.append(prefix + "*")
    for pat in candidates:
        if {s for s in known if glob(pat, s)} == set(failing):
            return [pat]
    return failing


def slug(*parts):
    text = re.sub(r"[^a-z0-9]+", "-", "-".join(parts).lower()).strip("-")
    return text[:80].strip("-")


# ---- entries as text -----------------------------------------------------------------------

def array_span(text, name):
    """(start, end) of the array `name` of the top-level object: the offsets of "[" and "]"."""
    m = re.search(rf'^  "{name}"\s*:\s*\[', text, re.M)
    if not m:
        raise Refusal(f"no top-level \"{name}\" array in the file")
    start = m.end() - 1
    depth, i, in_str = 0, start, False
    while i < len(text):
        ch = text[i]
        if in_str:
            if ch == "\\":
                i += 1
            elif ch == '"':
                in_str = False
        elif ch == '"':
            in_str = True
        elif ch in "[{":
            depth += 1
        elif ch in "]}":
            depth -= 1
            if depth == 0:
                return start, i
        i += 1
    raise Refusal(f"the \"{name}\" array does not end")


def object_spans(text, start, end):
    """(open, close+1) offsets of the objects directly inside the array text[start:end+1]."""
    spans, depth, in_str, i, begin = [], 0, False, start, None
    while i <= end:
        ch = text[i]
        if in_str:
            if ch == "\\":
                i += 1
            elif ch == '"':
                in_str = False
        elif ch == '"':
            in_str = True
        elif ch in "[{":
            depth += 1
            if depth == 2 and ch == "{":
                begin = i
        elif ch in "]}":
            if depth == 2 and ch == "}":
                spans.append((begin, i + 1))
            depth -= 1
        i += 1
    return spans


def render_entry(entry, one_line):
    if one_line:
        return "    " + json.dumps(entry, ensure_ascii=False)
    body = json.dumps(entry, indent=2, ensure_ascii=False)
    return "\n".join("    " + line for line in body.splitlines())


def new_file_text(name):
    """The text of a fixture's file of allowed differences with no entries yet."""
    fixture = pathlib.PurePath(name).stem
    comment = (f"Known differences from Jewel in the {fixture} fixture. Every entry must apply in every run, "
               "or the comparator fails. See docs/PARITY_HARNESS.md, 'Allowed differences'.")
    return f'{{\n  "$comment": {json.dumps(comment)},\n  "version": 1,\n  "entries": [\n  ]\n}}\n'


def add_entries(text, entries):
    """`text` with `entries` appended to its "entries" array, in the style of its last entry."""
    if not entries:
        return text
    start, end = array_span(text, "entries")
    spans = object_spans(text, start, end)
    one_line = bool(spans) and "\n" not in text[spans[-1][0]:spans[-1][1]]
    last = spans[-1][1] if spans else start + 1
    rendered = ",\n".join(render_entry(e, one_line) for e in entries)
    return text[:last] + ("," if spans else "") + "\n" + rendered + text[last:]


def raise_limit(text, entry_id, key, new):
    """`text` with the number after `key` in the entry `entry_id` set to `new`."""
    start, end = array_span(text, "entries")
    for a, b in object_spans(text, start, end):
        if json.loads(text[a:b]).get("id") != entry_id:
            continue
        body = text[a:b]
        replaced, n = re.subn(rf'("{key}"\s*:\s*)[0-9.eE+-]+', lambda m: m.group(1) + repr(new), body, count=1)
        if n != 1:
            raise Refusal(f"cannot find \"{key}\" in entry {entry_id}")
        return text[:a] + replaced + text[b:]
    raise Refusal(f"no entry {entry_id}")


# ---- guards --------------------------------------------------------------------------------

RUN_WORDS = {"run", "gate", "id", "nightly", "workflow", "report", "ci", "of", "from", "in", "the", "a"}


def check_reason(reason, runs):
    if reason is None or not reason.strip():
        raise Refusal("--reason is required: say why Ruwel differs from Jewel")
    if "\n" in reason:
        raise Refusal("--reason must be one line")
    words = [w for w in re.findall(r"[A-Za-z][A-Za-z'-]*", reason) if w.lower() not in RUN_WORDS]
    if len(words) < 3:
        raise Refusal("--reason must explain the difference in words. A run ID or a report name is "
                      "provenance: the tool adds it to the entry by itself")
    return reason.strip()


def check_owner(owner, offline, fetch):
    """Returns a note about the lookup. Raises Refusal when the owner is not an open issue."""
    if owner is None or not owner.strip():
        raise Refusal("--owner is required: the open issue that tracks removing the difference")
    try:
        repo, number = check_owners.split(owner.strip())
    except ValueError:
        raise Refusal(f"--owner {owner!r} must be an issue reference such as '#12' or 'owner/repo#12'")
    if offline:
        return f"owner {owner} was NOT checked (--offline): make sure it is an open issue"
    try:
        issue = fetch(f"repos/{repo}/issues/{number}")
    except Exception as e:  # network or rate limit: say how to go on
        raise Refusal(f"cannot look up {owner} on GitHub ({e}); fix the network, set GH_TOKEN, or use --offline")
    if issue is None:
        raise Refusal(f"owner {owner} does not exist")
    if issue.get("state") != "open":
        raise Refusal(f"owner {owner} is a closed issue: an entry needs an open issue that tracks removing the difference")
    return f"owner {owner} is open"


def reason_for(reason, items):
    """The reason text of one new entry: the user's reason, then where the value came from."""
    return f"{reason} {items}"


def pixel_provenance(px):
    runs = [s for s in px.sources]
    where, scale = runs[0].provenance_text()
    if len(runs) > 1:
        where = "in " + " and ".join(s.provenance_text()[0].replace("in ", "", 1) for s in runs)
    return f"Measured on screen{scale} {where}: {px.field} {fmt(px.value)}."


def lint_provenance(sources, top):
    where = " and ".join(s.provenance_text()[0].replace("in ", "", 1) for s in sources)
    return f"Measured {where}: overflow {fmt(top)} pt."


# ---- output --------------------------------------------------------------------------------

def list_text(p, diff_entries, lint_entries):
    lines = []
    lines.append("## Failing checks without an entry")
    rows = []
    for px, limit in p.new_pixel:
        rows.append(f"  pixels {px.component} / {px.scene} {px.field}: measures {fmt(px.value)}; proposed max {limit}")
    for entry, top, scenes, _ in p.new_lint:
        t = entry["target"]
        what = f"max_overflow_pt {entry['allow']['max_overflow_pt']}" if entry["allow"] else "no limit (boolean rule)"
        rows.append(f"  lint {t['fixture']} {entry['rule']} {t.get('key') or t.get('path')} in {', '.join(scenes)}: "
                    f"overflow {fmt(top)} pt; proposed {what}")
    lines += rows or ["  None."]
    lines += ["", "## Entries whose limit the check exceeds (insufficient)"]
    lines += [f"  {r[1]}: {r[5]} measures {fmt(r[4])}, limit {fmt(r[2])}; --raise would set {r[3]}" for r in p.raises] or ["  None."]
    if p.other_insufficient:
        lines += ["", "## Entries that fail for a reason this tool does not handle (look at the check)"]
        lines += [f"  {t}" for t in p.other_insufficient]
    if p.refused:
        lines += ["", f"## Refused ({len(p.refused)})"] + [f"  {t}" for t in p.refused[:8]]
        if len(p.refused) > 8:
            lines.append(f"  ... and {len(p.refused) - 8} more")
    if p.unallowable:
        lines += ["", "## Cannot be allowed (the lint output itself is broken)"] + [f"  {t}" for t in p.unallowable]
    return lines


def unique_ids(entries, existing):
    taken = set(existing)
    for e in entries:
        base, n = e["id"], 1
        while e["id"] in taken:
            n += 1
            e["id"] = f"{base}-{n}"
        taken.add(e["id"])


def main(argv=None, fetch=None, out=None):
    out = out or sys.stdout
    ap = argparse.ArgumentParser(description="Propose allowed-difference entries from parity reports.")
    ap.add_argument("report", nargs="*", help="report.json files (or directories that hold one)")
    ap.add_argument("--run", action="append", default=[], metavar="ID", help="use the report of a gate or nightly run")
    ap.add_argument("--owner", help="the open issue that tracks removing the difference, '#N'")
    ap.add_argument("--reason", help="why Ruwel differs from Jewel (not a run ID)")
    ap.add_argument("--write", action="store_true", help="write the proposed entries to the files")
    ap.add_argument("--raise", dest="raise_", action="store_true", help="also raise the limit of entries the check exceeds")
    ap.add_argument("--offline", action="store_true", help="do not look up the owner on GitHub")
    ap.add_argument("--root", default=str(ROOT), help=argparse.SUPPRESS)
    args = ap.parse_args(argv)
    if not args.report and not args.run:
        ap.error("give a report.json or --run ID")
    root = pathlib.Path(args.root)

    def say(text=""):
        print(text, file=out)

    sources = load_sources(args.report, args.run)
    diff_names = allowed_files.paths(root)
    if allowed_files.SHARED not in diff_names:
        die(f"cannot read the allowance files under {root}: {allowed_files.SHARED} is missing")
    texts, diff_entries, diff_files = {}, [], {}
    try:
        for name in diff_names + [LINT]:
            texts[name] = (root / name).read_text()
        for name in diff_names:
            for e in json.loads(texts[name])["entries"]:
                diff_entries.append(e)
                diff_files[e["id"]] = name
        lint_entries = json.loads(texts[LINT])["entries"]
    except (OSError, ValueError, KeyError) as e:
        die(f"cannot read the allowance files under {root}: {e}")

    p = plan(sources, diff_entries, lint_entries, diff_files)
    for line in list_text(p, diff_entries, lint_entries):
        say(line)
    wants = args.owner is not None or args.reason is not None or args.write
    exit_code = 1 if p.refused else 0
    if not wants:
        return exit_code
    if not (p.new_pixel or p.new_lint or (args.raise_ and p.raises)):
        say("\nNothing to propose.")
        if p.raises:
            say("Not raised (needs --raise): " + ", ".join(r[1] for r in p.raises))
        return exit_code or (1 if p.raises else 0)

    try:
        reason = check_reason(args.reason, args.run)
        note = check_owner(args.owner, args.offline, fetch or (lambda path: check_owners.github(
            path, os.environ.get("GH_TOKEN") or os.environ.get("GITHUB_TOKEN"))))
    except Refusal as e:
        die(str(e))
    say(f"\n{note}.")

    new_diff = [{"id": slug(px.component, px.scene, px.field), "check": "pixels",
                 "target": {"component": px.component, "scene": px.scene, "field": px.field},
                 "allow": {"max": limit}, "reason": reason_for(reason, pixel_provenance(px)), "owner": args.owner.strip()}
                for px, limit in p.new_pixel]
    # Each new pixel entry goes into the file of the fixture that has the control.
    diff_file_of = [allowed_files.fixture_file(next(iter(px.fixtures))) for px, _ in p.new_pixel]
    new_lint = []
    for entry, top, scenes, rows in p.new_lint:
        entry["reason"] = reason_for(reason, lint_provenance(rows, top))
        entry["owner"] = args.owner.strip()
        new_lint.append(entry)
    unique_ids(new_diff, [e["id"] for e in diff_entries])
    unique_ids(new_lint, [e["id"] for e in lint_entries])

    added = {}
    for name, entry in zip(diff_file_of, new_diff):
        added.setdefault(name, []).append(entry)
    if new_lint:
        added[LINT] = new_lint
    new_texts = dict(texts)
    for name, entries in added.items():
        new_texts[name] = add_entries(texts.get(name) or new_file_text(name), entries)
    raised = []
    if args.raise_:
        for name, entry_id, old, new, top, what, _ in p.raises:
            key = "max_overflow_pt" if name == LINT else "max"
            new_texts[name] = raise_limit(new_texts[name], entry_id, key, new)
            raised.append((name, entry_id, old, new, top))
    elif p.raises:
        say("\nNot raised (needs --raise): " + ", ".join(r[1] for r in p.raises))
        exit_code = 1

    verify(texts, new_texts, added, raised)
    changed = [name for name in sorted(new_texts) if new_texts[name] != texts.get(name)]
    for name in changed:
        say()
        old = texts.get(name)
        for line in difflib.unified_diff(old.splitlines() if old is not None else [], new_texts[name].splitlines(),
                                         f"a/{name}" if old is not None else "/dev/null", f"b/{name}", lineterm="", n=2):
            say(line)
    if raised:
        say("\nRaised limits, for the PR description:")
        for _, entry_id, old, new, top in raised:
            say(f"  {entry_id}: max {old} -> {new} (measured {fmt(top)})")
    if args.write:
        for name in changed:
            (root / name).parent.mkdir(parents=True, exist_ok=True)
            (root / name).write_text(new_texts[name])
        say("\nWritten.")
    else:
        say("\nNothing written. Add --write to apply.")
    return exit_code


def verify(old_texts, new_texts, added, raised):
    """The new files parse, hold the old entries unchanged (but raised limits), and the new ones.
    `added` maps a file to its new entries; `raised` holds (file, id, old, new, measured)."""
    for name, new_text in new_texts.items():
        key = "max_overflow_pt" if name == LINT else "max"
        expect = json.loads(old_texts.get(name) or new_file_text(name))
        raised_ids = {r[1]: r[3] for r in raised if r[0] == name}
        for e in expect["entries"]:
            if e["id"] in raised_ids:
                e["allow"][key] = raised_ids[e["id"]]
        expect["entries"] += added.get(name, [])
        if json.loads(new_text) != expect:
            raise Refusal(f"internal check failed: the new {name} differs from what was planned")


if __name__ == "__main__":
    try:
        sys.exit(main())
    except Refusal as e:
        die(str(e))

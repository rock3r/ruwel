#!/usr/bin/env python3
"""Fails when a component fixture lacks one of the parts every component ships (#366).

For each fixture in the oracle's registry or Rune's registry, this checks that:

  1. the fixture is in both registries (jewel-oracle/.../fixtures/Registry.kt and
     rune-intui/parity/src/fixtures/mod.rs);
  2. scenarios/<fixture>/ has at least one .json file, and every "at" in it is two whole numbers
     (the on-screen oracle reads nothing else);
  3. the showcase (rune-intui/src/ruwel/showcase.rs and showcase/) names the component;
  4. a docs section names the component in its heading, and that section has an image that exists.
     Pages about the harness, Jewel bugs and Rune patches (NOT_COMPONENT_DOCS) do not count.

"Names" is a match on word forms, not on exact spelling. Text and fixture names are both split into
lower-case words: "IconButton", "icon_button", "icon-buttons" and "Icon buttons" all become
"icon button(s)". A name matches when its words appear in a row, in the singular or the plural
("progress_bars" also matches "progress bar"). A variant fixture that belongs to a bigger component
lists that component's name in "aliases" (for example got_it_balloon is "got it").

tools/complete_allowed.json lists what is allowed to be missing:
  "harness_only": fixtures that are not components (no showcase or docs needed), with the reason;
  "aliases":      extra component names for a fixture;
  "gaps":         known missing parts, each with the open issue that tracks it. A gap whose part
                  now exists fails too, so the list never grows stale.

Usage: python3 tools/check_complete.py [--root DIR] [--check-open]
--check-open asks GitHub whether each gap's issue is still open (reads GH_TOKEN or GITHUB_TOKEN).
Exits 1 and prints each failure with file paths; exits 0 when complete.
"""
import argparse
import json
import os
import pathlib
import re
import sys

ROOT = pathlib.Path(__file__).resolve().parent.parent
ORACLE_REGISTRY = "jewel-oracle/src/main/kotlin/fixtures/Registry.kt"
ORACLE_FIXTURES = "jewel-oracle/src/main/kotlin/fixtures"
RUNE_REGISTRY = "rune-intui/parity/src/fixtures/mod.rs"
RUNE_FIXTURES = "rune-intui/parity/src/fixtures"
SHOWCASE = ["rune-intui/src/ruwel/showcase.rs", "rune-intui/src/ruwel/showcase"]
ALLOWED = "tools/complete_allowed.json"
# Docs about the harness, Jewel bugs or Rune patches. They quote component names in their headings,
# but they are no component's guide, and their images are not the component's images.
NOT_COMPONENT_DOCS = ("ADDING_A_COMPONENT.md", "JEWEL_FINDINGS.md", "RUNE_PATCHES.md", "PARITY_HARNESS.md", "FINDING-*.md")
PARTS = ("oracle", "rune", "scenarios", "showcase", "docs", "image")


def words(text):
    """`text` as lower-case words in one string, padded with spaces: "IconButton" -> " icon button "."""
    text = re.sub(r"([a-z0-9])([A-Z])", r"\1 \2", text)
    text = re.sub(r"([A-Z]+)([A-Z][a-z])", r"\1 \2", text)
    return " " + " ".join(re.sub(r"[^A-Za-z0-9]+", " ", text).lower().split()) + " "


def forms(name):
    """The word strings that name a component: its words, singular and plural."""
    base = words(name).strip()
    # English plurals of the last word: "buttons", "checkboxes", "combo boxes", "entries".
    singulars = {base}
    if base.endswith("s") and not base.endswith("ss"):
        singulars.add(base[:-1])
    if re.search(r"(x|z|ch|sh|ss)es$", base):
        singulars.add(base[:-2])
    if base.endswith("ies"):
        singulars.add(base[:-3] + "y")
    out = set()
    for one in singulars:
        plural = one[:-1] + "ies" if re.search(r"[^aeiou]y$", one) else one + ("es" if re.search(r"(x|z|ch|sh|ss)$", one) else "s")
        out |= {f" {one} ", f" {plural} "}
    return out


def names(text, name_forms):
    normal = words(text)
    return any(f in normal for f in name_forms)


def oracle_fixtures(root):
    """({fixture name: Kotlin file}, {registry entries with no fixture name found})."""
    registry = (root / ORACLE_REGISTRY).read_text(encoding="utf-8")
    listed = set(re.findall(r"^\s*(\w+Fixture)\s*,", registry, re.M))
    found = {}
    seen = set()
    for path in sorted((root / ORACLE_FIXTURES).glob("*.kt")):
        text = path.read_text(encoding="utf-8")
        for obj in re.findall(r"^object\s+(\w+)\s*:\s*Fixture", text, re.M):
            if obj in listed:
                m = re.search(r'override\s+val\s+name\s*=\s*"([^"]+)"', text)
                if m:
                    found[m.group(1)] = path
                    seen.add(obj)
    return found, listed - seen


def rune_fixtures(root):
    """{fixture name: Rust file} for each module in Rune's registry!."""
    text = (root / RUNE_REGISTRY).read_text(encoding="utf-8")
    m = re.search(r"registry!\s*\{(.*?)\n\}", text, re.S)
    found = {}
    for mod in re.findall(r"^\s*(\w+)\s*,", m.group(1) if m else "", re.M):
        path = root / RUNE_FIXTURES / f"{mod}.rs"
        n = re.search(r'const\s+NAME\s*:[^=]*=\s*"([^"]+)"', path.read_text(encoding="utf-8")) if path.exists() else None
        found[n.group(1) if n else mod] = path
    return found


def showcase_text(root):
    out = []
    for entry in SHOWCASE:
        p = root / entry
        files = [p] if p.is_file() else sorted(p.rglob("*.rs")) if p.is_dir() else []
        out += [f.read_text(encoding="utf-8") for f in files]
    return "\n".join(out)


def doc_sections(root):
    """[(file, heading, [image paths])] for each docs section. A section runs to the next heading of
    the same or a higher level, so a `##` section holds its `###` parts, and a `#` title section is
    the whole page."""
    out = []
    skipped = {p for pattern in NOT_COMPONENT_DOCS for p in (root / "docs").glob(pattern)}
    for path in sorted(set((root / "docs").glob("*.md")) - skipped):
        lines = path.read_text(encoding="utf-8").splitlines()
        heads = []
        fence = False
        for i, line in enumerate(lines):
            if line.startswith("```"):
                fence = not fence
            m = None if fence else re.match(r"(#{1,6})\s+(.*)", line)
            if m:
                heads.append((i, len(m.group(1)), m.group(2)))
        for k, (i, level, title) in enumerate(heads):
            end = len(lines)
            for j, lv, _ in heads[k + 1:]:
                if lv <= level:
                    end = j
                    break
            body = "\n".join(lines[i:end])
            images = [path.parent / target.split("#")[0]
                      for target in re.findall(r"!\[[^\]]*\]\(([^)\s]+)", body)
                      if not target.startswith(("http://", "https://"))]
            out.append((path, title, images))
    return out


def missing_parts(root, name, oracle, rune, showcase, sections, aliases):
    """{part: message} for each part of fixture `name` that is missing."""
    nf = set()
    for n in [name] + aliases.get(name, []):
        nf |= forms(n)
    miss = {}
    if name not in oracle:
        miss["oracle"] = f"not in the oracle registry {ORACLE_REGISTRY}"
    if name not in rune:
        miss["rune"] = f"not in the Rune registry {RUNE_REGISTRY}"
    scen = root / "scenarios" / name
    if not (scen.is_dir() and list(scen.glob("*.json"))):
        miss["scenarios"] = f"no scenarios/{name}/*.json"
    if not names(showcase, nf):
        miss["showcase"] = f"no page or section in {' or '.join(SHOWCASE)} names it"
    named = [s for s in sections if names(s[1], nf)]
    if not named:
        miss["docs"] = "no docs/*.md heading names it"
    elif not any(img.is_file() for _, _, imgs in named for img in imgs):
        where = ", ".join(sorted({f"{f.relative_to(root)}: {h}" for f, h, _ in named})[:3])
        miss["image"] = f"no image that exists in the docs section that names it ({where})"
    return miss


def fractional_points(root):
    """One problem for each scenario step whose "at" is not two whole numbers."""
    problems = []
    for path in sorted((root / "scenarios").glob("*/*.json")):
        for i, step in enumerate(json.loads(path.read_text(encoding="utf-8")).get("steps", []), 1):
            at = step.get("at")
            if at is not None and not (len(at) == 2 and all(type(v) is int for v in at)):
                problems.append(f"{path.relative_to(root)}: step {i}: \"at\" is {at}; the on-screen oracle takes two whole numbers")
    return problems


def check(root, allowed, is_open=None):
    """The failure lines for the layout under `root`. `is_open(issue)` says whether a gap's issue
    is open; None skips that check."""
    oracle, unnamed = oracle_fixtures(root)
    rune = rune_fixtures(root)
    showcase = showcase_text(root)
    sections = doc_sections(root)
    harness = allowed.get("harness_only", {})
    aliases = allowed.get("aliases", {})
    gaps = {}
    problems = fractional_points(root)
    for g in allowed.get("gaps", []):
        if g.get("part") not in PARTS:
            problems.append(f"{ALLOWED}: gap {g.get('fixture')}/{g.get('part')}: part must be one of {', '.join(PARTS)}")
        elif not re.fullmatch(r"#\d+", g.get("issue", "")):
            problems.append(f"{ALLOWED}: gap {g['fixture']}/{g['part']}: needs an issue like \"#123\"")
        else:
            gaps[(g["fixture"], g["part"])] = g["issue"]
    for obj in sorted(unnamed):
        problems.append(f"{ORACLE_REGISTRY}: {obj} has no fixture name in {ORACLE_FIXTURES}")
    every = sorted(set(oracle) | set(rune))
    used = set()
    for name in every:
        if name in harness:
            continue
        where = (oracle.get(name) or rune.get(name)).relative_to(root)
        for part, msg in missing_parts(root, name, oracle, rune, showcase, sections, aliases).items():
            if (name, part) in gaps:
                used.add((name, part))
            else:
                problems.append(f"{where}: fixture {name!r}: {part}: {msg}")
    for name in sorted(set(harness) | {n for n, _ in gaps} | set(aliases)):
        if name not in every:
            problems.append(f"{ALLOWED}: {name!r} is not a fixture; remove it")
    for (name, part), issue in sorted(gaps.items()):
        if name in every and name not in harness and (name, part) not in used:
            problems.append(f"{ALLOWED}: gap {name}/{part} ({issue}) is complete now; remove it")
        elif is_open and not is_open(issue):
            problems.append(f"{ALLOWED}: gap {name}/{part}: issue {issue} is closed; fix the gap or name an open issue")
    return problems


def github_is_open(issue):
    sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
    import check_owners
    token = os.environ.get("GH_TOKEN") or os.environ.get("GITHUB_TOKEN")
    repo, number = check_owners.split(issue)
    data = check_owners.github(f"repos/{repo}/issues/{number}", token)
    return bool(data) and data.get("state") == "open"


def main(argv=None):
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("--root", type=pathlib.Path, default=ROOT)
    ap.add_argument("--check-open", action="store_true", help="ask GitHub whether each gap's issue is open")
    args = ap.parse_args(argv)
    allowed_file = args.root / ALLOWED
    allowed = json.loads(allowed_file.read_text(encoding="utf-8")) if allowed_file.exists() else {}
    problems = check(args.root, allowed, github_is_open if args.check_open else None)
    for p in problems:
        print(p)
    if problems:
        print(f"\n{len(problems)} problem(s). Add the part, or for a known gap add it to {ALLOWED} with its issue.")
        return 1
    print("complete: every fixture ships all its parts")
    return 0


if __name__ == "__main__":
    sys.exit(main())

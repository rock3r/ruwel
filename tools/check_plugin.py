#!/usr/bin/env python3
"""Fails when the Ruwel agent plugin is not consistent (#473).

The Ruwel skill has one source of truth: plugins/ruwel/skills/ruwel/. Every agent reads it from
there, through a manifest or through a symbolic link. This check makes sure that:

  1. .agents/skills/ruwel is a relative symbolic link to plugins/ruwel/skills/ruwel, and
     .claude/skills is a relative symbolic link to ../.agents/skills, so agents that work in this
     repository load the same files that users install;
  2. the plugin ships only the ruwel skill: no evals, and no internal skill such as babysit-pr;
  3. SKILL.md has a front matter whose name is the folder name, and a description;
  4. every relative link in the skill's Markdown files points to a file inside the skill folder, so
     the links still work in an installed copy;
  5. the manifests agree: plugins/ruwel/plugin.json (Codex, Antigravity),
     plugins/ruwel/.claude-plugin/plugin.json (Claude Code), .claude-plugin/marketplace.json
     (Claude Code) and .agents/plugins/marketplace.json (Codex) all name the plugin "ruwel", the two
     plugin manifests have the same description, and both marketplaces point at ./plugins/ruwel;
  6. every file that the skill's evals (plugins/ruwel-evals/) name exists;
  7. every `ruwel::` path in the skill's Markdown files names an item that Ruwel's sources declare
     or re-export with `pub` (rune-intui/src/ruwel/), so the skill never sends an agent to a path
     that does not compile. The check follows modules down to the first segment that is not a
     module, such as a type, and stops there.

Usage: python3 tools/check_plugin.py [--root DIR]
Exits 1 and prints each problem; exits 0 when the plugin is consistent.
"""
import argparse
import json
import os
import pathlib
import re
import sys

ROOT = pathlib.Path(__file__).resolve().parent.parent
NAME = "ruwel"
PLUGIN = "plugins/ruwel"
SKILL = f"{PLUGIN}/skills/{NAME}"
EVALS = "plugins/ruwel-evals"
AGENTS_LINK = ".agents/skills/ruwel"
CLAUDE_LINK = ".claude/skills"
MANIFEST = f"{PLUGIN}/plugin.json"
CLAUDE_MANIFEST = f"{PLUGIN}/.claude-plugin/plugin.json"
CLAUDE_MARKETPLACE = ".claude-plugin/marketplace.json"
CODEX_MARKETPLACE = ".agents/plugins/marketplace.json"
# Files and folders that must never be part of the installed plugin.
NOT_SHIPPED = ("evals", "babysit-pr")
LINK = re.compile(r"\]\(([^)\s]+)\)")
SOURCES = "rune-intui/src/ruwel"
BUILD_SCRIPT = "rune-intui/build.rs"
# `ruwel::a::b`, `ruwel::a::{b, c}` or `ruwel::a::*`. `ruwel::f::<S>` matches as `ruwel::f`.
RUST_PATH = re.compile(r"\bruwel::((?:\w+::)*(?:\w+|\{[^}]*\}|\*))")


def declares(root, file, name):
    """Whether a Rust file declares `name` with `pub`, or re-exports it with `pub use`, also through
    `pub use child::*`. A file that includes build.rs output also declares each name that build.rs
    writes as a string."""
    source = file.read_text()
    item = rf"\bpub(?:\([^)]*\))?\s+(?:unsafe\s+)?(?:fn|struct|enum|trait|const|static|type|mod)\s+{name}\b"
    if re.search(item, source) or re.search(rf"\bpub\s+use\s[^;]*\b{name}\b[^;]*;", source):
        return True
    for child in re.findall(r"\bpub\s+use\s+(\w+)::\*;", source):
        child_file = module_file(file, child)
        if child_file is not None and declares(root, child_file, name):
            return True
    build = root / BUILD_SCRIPT
    return 'env!("OUT_DIR")' in source and build.is_file() and f'"{name}"' in build.read_text()


def module_file(parent, name):
    """The file of module `name` declared in the file `parent`, or None."""
    folder = parent.parent if parent.name in ("mod.rs", "lib.rs") else parent.with_suffix("")
    for path in (folder / f"{name}.rs", folder / name / "mod.rs"):
        if path.is_file():
            return path
    return None


def missing_rust_item(root, path):
    """The first name in `path` (after `ruwel::`) that Ruwel does not declare, or None."""
    *modules, last = path.split("::")
    names = [n.strip() for n in last.strip("{}").split(",") if n.strip()]
    module = root / SOURCES / "mod.rs"
    for seg in modules:
        if not declares(root, module, seg):
            return seg
        module = module_file(module, seg)
        if module is None:
            return None
    for name in names:
        if name != "*" and not declares(root, module, name):
            return name
    return None


def load(root, rel, problems):
    path = root / rel
    if not path.is_file():
        problems.append(f"{rel}: missing")
        return None
    try:
        return json.loads(path.read_text())
    except json.JSONDecodeError as e:
        problems.append(f"{rel}: invalid JSON ({e})")
        return None


def check_link(root, rel, target, problems):
    path = root / rel
    if not path.is_symlink():
        problems.append(f"{rel}: must be a relative symbolic link to {target}")
        return
    if os.readlink(path) != target:
        problems.append(f"{rel}: links to {os.readlink(path)}, expected {target}")
    elif not path.resolve().is_dir():
        problems.append(f"{rel}: link target {target} does not exist")


def front_matter(text):
    """The `key: value` lines of a SKILL.md front matter, or None when there is none."""
    m = re.match(r"---\n(.*?)\n---\n", text, re.S)
    if not m:
        return None
    out = {}
    for line in m.group(1).splitlines():
        key, sep, value = line.partition(":")
        if sep and not line.startswith(" "):
            out[key.strip()] = value.strip()
    return out


def check(root):
    root = pathlib.Path(root)
    problems = []

    check_link(root, AGENTS_LINK, os.path.relpath(SKILL, os.path.dirname(AGENTS_LINK)), problems)
    check_link(root, CLAUDE_LINK, "../.agents/skills", problems)

    plugin = root / PLUGIN
    skill = root / SKILL
    if not (skill / "SKILL.md").is_file():
        problems.append(f"{SKILL}/SKILL.md: missing")
        return problems

    for path in sorted(plugin.rglob("*")):
        if path.name in NOT_SHIPPED:
            problems.append(f"{path.relative_to(root)}: must not ship in the plugin")
        if path.is_symlink():
            problems.append(f"{path.relative_to(root)}: symbolic links do not survive every plugin install")
    skills = sorted(p.name for p in (plugin / "skills").iterdir() if p.is_dir())
    if skills != [NAME]:
        problems.append(f"{PLUGIN}/skills: ships {skills}, expected only ['{NAME}']")

    meta = front_matter((skill / "SKILL.md").read_text())
    if meta is None:
        problems.append(f"{SKILL}/SKILL.md: no front matter")
    else:
        if meta.get("name") != NAME:
            problems.append(f"{SKILL}/SKILL.md: name is {meta.get('name')!r}, expected {NAME!r}")
        if not meta.get("description"):
            problems.append(f"{SKILL}/SKILL.md: no description")

    for md in sorted(skill.rglob("*.md")):
        for target in LINK.findall(md.read_text()):
            if re.match(r"[a-z]+:", target) or target.startswith("#"):
                continue
            dest = (md.parent / target.split("#")[0]).resolve()
            if not dest.is_relative_to(skill.resolve()) or not dest.exists():
                problems.append(f"{md.relative_to(root)}: link {target} does not point to a file in the skill")
        if (root / SOURCES / "mod.rs").is_file():
            for path in sorted(set(RUST_PATH.findall(md.read_text()))):
                name = missing_rust_item(root, path)
                if name is not None:
                    problems.append(f"{md.relative_to(root)}: ruwel::{path} names {name}, which {SOURCES} does not declare")

    manifest = load(root, MANIFEST, problems)
    claude = load(root, CLAUDE_MANIFEST, problems)
    for rel, data in ((MANIFEST, manifest), (CLAUDE_MANIFEST, claude)):
        if data is not None and data.get("name") != NAME:
            problems.append(f"{rel}: name is {data.get('name')!r}, expected {NAME!r}")
    if manifest and claude and manifest.get("description") != claude.get("description"):
        problems.append(f"{MANIFEST} and {CLAUDE_MANIFEST}: descriptions differ")

    for rel in (CLAUDE_MARKETPLACE, CODEX_MARKETPLACE):
        data = load(root, rel, problems)
        if data is None:
            continue
        entries = [p for p in data.get("plugins", []) if p.get("name") == NAME]
        if len(entries) != 1:
            problems.append(f"{rel}: expected one plugin entry named {NAME!r}")
            continue
        source = entries[0].get("source")
        path = source.get("path") if isinstance(source, dict) else source
        if path != f"./{PLUGIN}":
            problems.append(f"{rel}: plugin source is {source!r}, expected ./{PLUGIN}")

    evals = load(root, f"{EVALS}/evals.json", problems)
    if evals is not None:
        if evals.get("skill_name") != NAME:
            problems.append(f"{EVALS}/evals.json: skill_name is {evals.get('skill_name')!r}")
        for case in evals.get("evals", []):
            for f in case.get("files", []):
                if not (root / EVALS / f).is_file():
                    problems.append(f"{EVALS}/evals.json: eval {case.get('id')} names {f}, which does not exist")
    return problems


def main(argv=None):
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("--root", type=pathlib.Path, default=ROOT)
    args = ap.parse_args(argv)
    problems = check(args.root)
    for p in problems:
        print(p)
    if problems:
        print(f"\n{len(problems)} problem(s). See docs/AGENT_PLUGIN.md.")
        return 1
    print("plugin: consistent")
    return 0


if __name__ == "__main__":
    sys.exit(main())

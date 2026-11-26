#!/usr/bin/env python3
"""Fails when the Ruwel agent plugin is not consistent (#473, #500).

Each skill in the plugin has one source of truth under plugins/ruwel/skills/. Every agent reads the
skills from there, through a manifest or through a symbolic link. This check makes sure that:

  1. .agents/skills/rune and .agents/skills/ruwel are relative symbolic links to their folders in
     plugins/ruwel/skills/, and .claude/skills is a relative symbolic link to ../.agents/skills, so
     agents that work in this repository load the same files that users install;
  2. the plugin ships only the rune and ruwel skills: no evals, and no internal skill such as
     babysit-pr;
  3. each SKILL.md has a front matter whose name is the folder name, and a description;
  4. every relative link in a skill's Markdown files points to a file inside plugins/ruwel/skills/,
     so links inside a skill and links between the rune and ruwel skills work in an installed copy;
  5. the manifests agree: plugins/ruwel/plugin.json (Codex, Antigravity),
     plugins/ruwel/.claude-plugin/plugin.json (Claude Code), .claude-plugin/marketplace.json
     (Claude Code) and .agents/plugins/marketplace.json (Codex) all name the plugin "ruwel", the two
     plugin manifests have the same description, and both marketplaces point at ./plugins/ruwel;
  6. every file that each skill's evals (plugins/rune-evals/, plugins/ruwel-evals/) name exists;
  7. every `ruwel::` path in the skills' Markdown files names an item that Ruwel's sources declare
     or re-export with `pub` (rune-intui/src/ruwel/), and every `rune::` path names an item that
     the patched vendored Rune declares or re-exports with `pub` (vendor/rune/crates/rune/src/),
     skipping either check cleanly when its source folder is absent. The check follows public
     modules down to the first segment that is not a module, such as a type, and stops there.

Usage: python3 tools/check_plugin.py [--root DIR]
Exits 1 and prints each problem; exits 0 when the plugin is consistent.
"""
import argparse
import json
import os
import pathlib
import posixpath
import re
import sys

ROOT = pathlib.Path(__file__).resolve().parent.parent
NAME = "ruwel"
SKILLS = ("rune", "ruwel")
PLUGIN = "plugins/ruwel"
SKILL = f"{PLUGIN}/skills/{NAME}"
RUNE_SKILL = f"{PLUGIN}/skills/rune"
EVALS = "plugins/ruwel-evals"
RUNE_EVALS = "plugins/rune-evals"
AGENTS_LINK = ".agents/skills/ruwel"
RUNE_AGENTS_LINK = ".agents/skills/rune"
CLAUDE_LINK = ".claude/skills"
MANIFEST = f"{PLUGIN}/plugin.json"
CLAUDE_MANIFEST = f"{PLUGIN}/.claude-plugin/plugin.json"
CLAUDE_MARKETPLACE = ".claude-plugin/marketplace.json"
CODEX_MARKETPLACE = ".agents/plugins/marketplace.json"
# Files and folders that must never be part of the installed plugin.
NOT_SHIPPED = ("evals", "babysit-pr")
LINK = re.compile(r"\]\(([^)\s]+)\)")
SOURCES = "rune-intui/src/ruwel"
RUNE_SOURCES = "vendor/rune/crates/rune/src"
BUILD_SCRIPT = "rune-intui/build.rs"
# `crate::a::b`, `crate::a::{b, c}` or `crate::a::*`. `ruwel::f::<S>` matches as `ruwel::f`.
RUWEL_PATH = re.compile(r"\bruwel::((?:\w+::)*(?:\w+|\{[^}]*\}|\*))")
RUNE_PATH = re.compile(r"\brune::((?:\w+::)*(?:\w+|\{[^}]*\}|\*))")


def strip_comments(source):
    source = re.sub(r"/\*.*?\*/", "", source, flags=re.S)
    return re.sub(r"//.*", "", source)


def split_top_commas(text):
    parts, start, depth = [], 0, 0
    for i, ch in enumerate(text):
        if ch == "{":
            depth += 1
        elif ch == "}":
            depth -= 1
        elif ch == "," and depth == 0:
            parts.append(text[start:i])
            start = i + 1
    parts.append(text[start:])
    return parts


def expand_use_tree(tree):
    tree = tree.strip()
    if not tree:
        return set()
    brace = tree.find("{")
    if brace != -1:
        end = tree.rfind("}")
        if end == -1:
            return set()
        prefix = tree[:brace].strip()
        names = set()
        for part in split_top_commas(tree[brace + 1 : end]):
            part = part.strip()
            if not part:
                continue
            if part == "self" or part.startswith("self as "):
                alias = part.split(" as ")[-1].strip() if " as " in part else prefix.rstrip(":").split("::")[-1]
                if alias and alias != "_":
                    names.add(alias)
            else:
                names |= expand_use_tree(f"{prefix}{part}")
        return names
    if " as " in tree:
        alias = tree.split(" as ")[-1].strip()
        return {alias} if alias and alias != "_" else set()
    leaf = tree.split("::")[-1].strip()
    return set() if leaf in ("", "*") else {leaf}


def pub_use_names(source):
    names = set()
    for m in re.finditer(r"\bpub\s+use\s+([^;]+);", source):
        names |= expand_use_tree(m.group(1))
    return names


def exact_file(path):
    return path.is_file() and path.name in os.listdir(path.parent)


def module_file(parent, name, source=None):
    """The file of module `name` declared in the file `parent`, or None."""
    text = strip_comments(parent.read_text(encoding="utf-8")) if source is None else source
    m = re.search(rf'#\[path\s*=\s*"([^"]+)"\]\s*(?:#\[[^\]]*\]\s*)*(?:pub(?:\([^)]*\))?\s+)?mod\s+{name}\s*;', text)
    if m:
        custom = parent.parent / m.group(1)
        return custom if exact_file(custom) else None
    folder = parent.parent if parent.name in ("mod.rs", "lib.rs") else parent.with_suffix("")
    for path in (folder / f"{name}.rs", folder / name / "mod.rs"):
        if exact_file(path):
            return path
    return None


def public_module_file(parent, name):
    """The file of `pub mod name` declared in `parent`, or None when `name` is not a public file module."""
    source = strip_comments(parent.read_text(encoding="utf-8"))
    if not re.search(rf"\bpub\s+mod\s+{name}\b", source):
        return None
    return module_file(parent, name, source)


def declares(root, file, name):
    """Whether a Rust file declares `name` with `pub`, or re-exports it with `pub use`, also through
    `pub use child::*`. A file that includes build.rs output also declares each name that build.rs
    writes as a string."""
    source = strip_comments(file.read_text(encoding="utf-8"))
    item = rf"\bpub\s+(?:unsafe\s+|async\s+|const\s+)*(?:fn|struct|enum|trait|const|static|type|mod)\s+{name}\b"
    if re.search(item, source) or name in pub_use_names(source):
        return True
    for child in re.findall(r"\bpub\s+use\s+(?:self::)?(\w+)::\*;", source):
        child_file = module_file(file, child, source)
        if child_file is not None and declares(root, child_file, name):
            return True
    build = root / BUILD_SCRIPT
    return 'env!("OUT_DIR")' in source and build.is_file() and f'"{name}"' in build.read_text(encoding="utf-8")


def reexported_module_file(root, file, name):
    """The file of module `name` when `file` re-exports it from a sibling workspace crate, as
    `pub use rune_core::color;` in Rune's lib.rs, or None."""
    source = strip_comments(file.read_text(encoding="utf-8"))
    m = re.search(rf"\bpub\s+use\s+(\w+)((?:::\w+)*)::{name}\s*;", source)
    if not m:
        return None
    module = root / RUNE_SOURCES / ".." / ".." / m.group(1).replace("_", "-") / "src" / "lib.rs"
    if not exact_file(module):
        return None
    for seg in [s for s in m.group(2).split("::") if s] + [name]:
        module = public_module_file(module, seg)
        if module is None:
            return None
    return module


def missing_rust_item(root, path, entry=f"{SOURCES}/mod.rs"):
    """The first name in `path` that the crate at `entry` does not declare with `pub`, or None."""
    *modules, last = path.split("::")
    names = [n.strip() for n in last.strip("{}").split(",") if n.strip()]
    module = root / entry
    for seg in modules:
        if not declares(root, module, seg):
            return seg
        module = public_module_file(module, seg) or reexported_module_file(root, module, seg)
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
        return json.loads(path.read_text(encoding="utf-8"))
    except json.JSONDecodeError as e:
        problems.append(f"{rel}: invalid JSON ({e})")
        return None


def check_link(root, rel, target, problems):
    path = root / rel
    if not path.is_symlink():
        problems.append(f"{rel}: must be a relative symbolic link to {target}")
        return
    # Windows reads a link back with its own separator, as `..\.agents\skills`.
    link = os.readlink(path).replace("\\", "/")
    if link != target:
        problems.append(f"{rel}: links to {link}, expected {target}")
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


def check_skill(root, skills_dir, skill_name, problems):
    skill_rel = f"{PLUGIN}/skills/{skill_name}"
    skill = root / skill_rel
    skill_md = skill / "SKILL.md"
    if not skill_md.is_file():
        problems.append(f"{skill_rel}/SKILL.md: missing")
        return

    meta = front_matter(skill_md.read_text(encoding="utf-8"))
    if meta is None:
        problems.append(f"{skill_rel}/SKILL.md: no front matter")
    else:
        if meta.get("name") != skill_name:
            problems.append(f"{skill_rel}/SKILL.md: name is {meta.get('name')!r}, expected {skill_name!r}")
        if not meta.get("description"):
            problems.append(f"{skill_rel}/SKILL.md: no description")

    ruwel_entry = f"{SOURCES}/mod.rs"
    rune_entry = f"{RUNE_SOURCES}/lib.rs"
    has_ruwel = (root / ruwel_entry).is_file()
    has_rune = (root / rune_entry).is_file()

    for md in sorted(skill.rglob("*.md")):
        text = md.read_text(encoding="utf-8")
        for target in LINK.findall(text):
            if re.match(r"[a-z]+:", target) or target.startswith("#"):
                continue
            dest = (md.parent / target.split("#")[0]).resolve()
            if not dest.is_relative_to(skills_dir) or not dest.exists():
                problems.append(f"{md.relative_to(root)}: link {target} does not point to a file in the skill or a sibling skill")
        if has_ruwel:
            for path in sorted(set(RUWEL_PATH.findall(text))):
                name = missing_rust_item(root, path, ruwel_entry)
                if name is not None:
                    problems.append(f"{md.relative_to(root)}: ruwel::{path} names {name}, which {SOURCES} does not declare")
        if has_rune:
            for path in sorted(set(RUNE_PATH.findall(text))):
                name = missing_rust_item(root, path, rune_entry)
                if name is not None:
                    problems.append(f"{md.relative_to(root)}: rune::{path} names {name}, which {RUNE_SOURCES} does not declare")


def check_evals(root, skill_name, problems):
    evals_rel = f"plugins/{skill_name}-evals"
    evals = load(root, f"{evals_rel}/evals.json", problems)
    if evals is None:
        return
    if evals.get("skill_name") != skill_name:
        problems.append(f"{evals_rel}/evals.json: skill_name is {evals.get('skill_name')!r}, expected {skill_name!r}")
    for case in evals.get("evals", []):
        for f in case.get("files", []):
            if not (root / evals_rel / f).is_file():
                problems.append(f"{evals_rel}/evals.json: eval {case.get('id')} names {f}, which does not exist")


def check(root):
    root = pathlib.Path(root)
    problems = []

    for skill_name in SKILLS:
        agents_link = f".agents/skills/{skill_name}"
        skill_rel = f"{PLUGIN}/skills/{skill_name}"
        check_link(root, agents_link, posixpath.relpath(skill_rel, posixpath.dirname(agents_link)), problems)
    check_link(root, CLAUDE_LINK, "../.agents/skills", problems)

    plugin = root / PLUGIN
    skills_root = plugin / "skills"
    if not skills_root.is_dir():
        problems.append(f"{PLUGIN}/skills: missing")
        return problems

    for path in sorted(plugin.rglob("*")):
        if path.name in NOT_SHIPPED:
            problems.append(f"{path.relative_to(root)}: must not ship in the plugin")
        if path.is_symlink():
            problems.append(f"{path.relative_to(root)}: symbolic links do not survive every plugin install")
    skills = sorted(p.name for p in skills_root.iterdir() if p.is_dir())
    if skills != list(SKILLS):
        problems.append(f"{PLUGIN}/skills: ships {skills}, expected {list(SKILLS)}")

    skills_dir = skills_root.resolve()
    for skill_name in SKILLS:
        check_skill(root, skills_dir, skill_name, problems)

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

    for skill_name in SKILLS:
        check_evals(root, skill_name, problems)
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

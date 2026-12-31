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
  7. every `ruwel::`, `ruwel_app::`, `ruwel_app_core::`, `ruwel_test::` and `rune::` path in the
     skills' Markdown files names an item that the sources of that crate (CRATES) declare or
     re-export with `pub`, skipping a crate cleanly when its source folder is absent. The check follows
     public modules down to the first segment that is not a module, such as a type, and stops there.
     It also follows `pub use rune_host::render::*;` and `pub use rune_core::color;` re-exports into
     the sibling crates under vendor/rune/crates/;
  8. the ruwel skill's catalogue (CATALOGUE) names every public component: each `pub fn` that returns
     an element, and each type with a `pub fn view`, in Ruwel and ruwel-app. NOT_IN_CATALOGUE lists the
     exceptions, each with its reason.

`cargo test -p ruwel-agent-pack` compiles the Rust examples of the ruwel skill.

Usage: python3 tools/check_plugin.py [--root DIR]
Exits 1 and prints each problem; exits 0 when the plugin is consistent.
"""
import argparse
import functools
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
RUNE_SOURCES = "vendor/rune/crates/rune/src"
# Each crate that the skills name, with the file that its paths start from.
CRATES = {
    "ruwel": "rune-intui/src/ruwel/mod.rs",
    "ruwel_app": "rune-intui/app/src/lib.rs",
    "ruwel_app_core": "rune-intui/app-core/src/lib.rs",
    "ruwel_test": "rune-intui/test/src/lib.rs",
    "rune": f"{RUNE_SOURCES}/lib.rs",
}
# `crate::a::b`, `crate::a::{b, c}` or `crate::a::*`. `ruwel::f::<S>` matches as `ruwel::f`.
CRATE_PATH = re.compile(rf"\b({'|'.join(CRATES)})::((?:\w+::)*(?:\w+|\{{[^}}]*\}}|\*))")
CATALOGUE = ("components.md", "app-parts.md")
COMPONENT_CRATES = ("ruwel", "ruwel_app")
AT = "stands still at a given time, for the parity runs"
PART = "a part that the component in the catalogue draws itself"
WIRING = "wires an element and draws nothing"
NOT_IN_CATALOGUE = {
    "circular_progress_indicator_at": AT,
    "circular_progress_indicator_big_at": AT,
    "indeterminate_horizontal_progress_bar_at": AT,
    "caret": PART,
    "got_it_anchor": PART,
    "got_it_balloon": PART,
    "got_it_content": PART,
    "text_menu_area": PART,
    "wrapping": PART,
    "wrapping_boxed": PART,
    "wrapping_on_bottom": PART,
    "button_opener": WIRING,
    "interactive": WIRING,
    "menu_opener_with": WIRING,
    "on_window_key": WIRING,
    "track_hover": WIRING,
    "track_window_activation": WIRING,
    "child_popups": "`dialog_popups` is the one for apps",
    "in_window_popup_layer": "SKILL.md says why not to use it",
    "popup_menu_at_least": "the menu of `MenuButton` and `split_button`",
    "popup_menu_placed": "places a menu for `context_menu` and the notifications",
    "KeyIcon": "`icons.of(..)` gives it, and the catalogue has that",
    "canary": "belongs to the performance warnings",
    "wrap": "belongs to the inspector",
}


@functools.lru_cache(maxsize=None)  # each path reads the same files again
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
    `pub use child::*`, or in a file that it includes with `include!("path")`."""
    source = strip_comments(file.read_text(encoding="utf-8"))
    item = rf"\bpub\s+(?:unsafe\s+|async\s+|const\s+)*(?:fn|struct|enum|trait|const|static|type|mod)\s+{name}\b"
    if re.search(item, source) or name in pub_use_names(source):
        return True
    for child in re.findall(r"\bpub\s+use\s+(?:self::)?(\w+)::\*;", source):
        child_file = module_file(file, child, source)
        if child_file is not None and declares(root, child_file, name):
            return True
    for target in glob_crate_files(root, source):
        if declares(root, target, name):
            return True
    included = (file.parent / path for path in re.findall(r'^\s*include!\("([^"]+\.rs)"\);', source, re.M))
    return any(target.is_file() and declares(root, target, name) for target in included)


def crate_module_file(root, crate, segments):
    """The file of module `segments` (a list of names) in the sibling workspace crate `crate`
    (`rune_host`), or None when the crate or a public module on the way is absent."""
    module = root / RUNE_SOURCES / ".." / ".." / crate.replace("_", "-") / "src" / "lib.rs"
    if not exact_file(module):
        return None
    for seg in segments:
        module = public_module_file(module, seg)
        if module is None:
            return None
    return module


def glob_crate_files(root, source):
    """The files that `pub use <sibling_crate>::path::*;` lines at the top level of `source` (not inside a nested module) re-export in full, as
    `pub use rune_host::render::*;` in Rune's render.rs."""
    files = []
    for m in re.finditer(r"^pub\s+use\s+(?!self\b|crate\b|super\b)(\w+)((?:::\w+)*)::\*\s*;", source, re.M):
        target = crate_module_file(root, m.group(1), [s for s in m.group(2).split("::") if s])
        if target is not None:
            files.append(target)
    return files


def reexported_module_file(root, file, name):
    """The file of module `name` when `file` re-exports it from a sibling workspace crate, as
    `pub use rune_core::color;`, `pub use rune_core::{a, color, b};` or `pub use rune_shape as shape;`
    in Rune's lib.rs, or when a glob re-export of a sibling crate does. None when there is none."""
    source = strip_comments(file.read_text(encoding="utf-8"))
    m = re.search(rf"\bpub\s+use\s+(\w+)((?:::\w+)*)::{name}\s*;", source)
    if m:
        return crate_module_file(root, m.group(1), [s for s in m.group(2).split("::") if s] + [name])
    for m in re.finditer(r"\bpub\s+use\s+(\w+)((?:::\w+)*)::\{([^}]*)\}\s*;", source):
        if any(re.fullmatch(rf"(?:\w+\s+as\s+)?{name}", item.strip()) for item in m.group(3).split(",")):
            segments = [s for s in m.group(2).split("::") if s]
            alias = re.search(rf"(\w+)\s+as\s+{name}\b", m.group(3))
            return crate_module_file(root, m.group(1), segments + [alias.group(1) if alias else name])
    m = re.search(rf"\bpub\s+use\s+(\w+)\s+as\s+{name}\s*;", source)
    if m:
        return crate_module_file(root, m.group(1), [])
    for target in glob_crate_files(root, source):
        found = public_module_file(target, name) or reexported_module_file(root, target, name)
        if found is not None:
            return found
    return None


def missing_rust_item(root, path, entry=CRATES["ruwel"]):
    """The first name in `path` that the crate at `entry` does not declare with `pub`, or None."""
    if path.endswith("}"):
        prefix, names = path[:-1].split("{")
        missing = (missing_rust_item(root, prefix + name.strip(), entry) for name in names.split(",") if name.strip() not in ("", "self"))
        return next(filter(None, missing), None)
    *modules, name = path.split("::")
    module = root / entry
    for seg in modules:
        if not declares(root, module, seg):
            return seg
        module = public_module_file(module, seg) or reexported_module_file(root, module, seg)
        if module is None:
            return None
    return name if name != "*" and not declares(root, module, name) else None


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

    for md in sorted(skill.rglob("*.md")):
        text = md.read_text(encoding="utf-8")
        for target in LINK.findall(text):
            if re.match(r"[a-z]+:", target) or target.startswith("#"):
                continue
            dest = (md.parent / target.split("#")[0]).resolve()
            if not dest.is_relative_to(skills_dir) or not dest.exists():
                problems.append(f"{md.relative_to(root)}: link {target} does not point to a file in the skill or a sibling skill")
        for crate, path in sorted(set(CRATE_PATH.findall(text))):
            entry = CRATES[crate]
            name = missing_rust_item(root, path, entry) if (root / entry).is_file() else None
            if name is not None:
                problems.append(f"{md.relative_to(root)}: {crate}::{path} names {name}, which {posixpath.dirname(entry)} does not declare")


def components(folder):
    """The public components in the sources in `folder`: functions that return an element, and types with a `view`."""
    names = set()
    for file in folder.rglob("*.rs"):
        source = strip_comments(file.read_text(encoding="utf-8")).split("#[cfg(test)]\nmod ")[0]
        names |= {name for name, returns in re.findall(r"^pub fn (\w+)[^{;]*->([^{;]*)\{", source, re.M) if re.search(r"\bEl\b", returns)}
        for header, body in re.findall(r"^impl([^\n]*)\n(.*?)^\}", source, re.M | re.S):
            if re.search(r"^    pub fn view\b", body, re.M):
                header = header.replace("->", "")
                while "<" in header:
                    header = re.sub(r"<[^<>]*>", "", header)
                names.add(re.search(r"\w+", header).group())
    return names


def check_catalogue(root, problems):
    text = "".join((root / SKILL / "references" / name).read_text(encoding="utf-8") for name in CATALOGUE)
    found = {crate: components(root / posixpath.dirname(CRATES[crate])) for crate in COMPONENT_CRATES}
    if not all(found.values()):
        return  # an installed copy has no sources
    for crate, names in found.items():
        for name in sorted(names - NOT_IN_CATALOGUE.keys()):
            if not re.search(rf"\b{name}\b", text):
                problems.append(f"{SKILL}/references/{CATALOGUE[0]}: does not name the component {name} of {crate}")
    for name in sorted(NOT_IN_CATALOGUE.keys() - set().union(*found.values())):
        problems.append(f"NOT_IN_CATALOGUE: {name} is not a component")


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
    check_catalogue(root, problems)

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

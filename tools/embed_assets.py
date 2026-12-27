#!/usr/bin/env python3
"""Writes rune-intui/embedded/: the icons, fonts and icon keys that Ruwel has built in. They come from
the JARs that setup.sh fetches, and they are committed, so an app can build Ruwel without setup.sh.

  python3 tools/embed_assets.py           write the folder again, after a new JAR or a changed list
  python3 tools/embed_assets.py --check   exit with status 1 when the folder differs from the JARs

- Icons: those listed in rune-intui/icons.txt, from the IntelliJ Platform icons JAR, each with its variant
  files: `_dark`, `@2x` (with its dark spellings), size variants such as `@20x20`, the hand-drawn stroke
  variant `_stroke`, and the `Selected` variant that Jewel's `Selected` hint reads. And those listed in
  rune-intui/jewel-icons.txt, from Jewel's Int UI standalone JAR, each as it is.
- Fonts: the Inter and JetBrains Mono faces of Jewel's Int UI standalone JAR that Ruwel draws with, so its
  text has the same advances and kerning as Jewel's (#172).
- Keys: Rust for the AllIconsKeys.java in Jewel's jewel-ui sources JAR.
"""
import argparse
import json
import pathlib
import re
import sys
import zipfile

REPO = pathlib.Path(__file__).resolve().parent.parent
CRATE = REPO / "rune-intui"
OUT = CRATE / "embedded"
JEWEL = REPO / "vendor/jewel/jewel-int-ui-standalone.jar"
JEWEL_SOURCES = REPO / "vendor/jewel/jewel-ui-sources.jar"
ALL_ICONS_KEYS = "org/jetbrains/jewel/ui/icons/AllIconsKeys.java"
INTER = ["Regular", "Italic", "Medium", "SemiBold", "SemiBoldItalic", "Bold", "BoldItalic"]
MONO = ["Regular", "Italic", "SemiBold", "Bold"]
HEADER = "// Written by tools/embed_assets.py. Don't edit it.\n"
# What may stand between an icon's name and its extension.
VARIANT = re.compile(r"(@\d+x\d+)?(_dark|@2x|@2x_dark|_dark@2x|_stroke|Selected|Selected_dark|Selected@2x|Selected@2x_dark|Selected_dark@2x)?")


def icons_jar():
    """The JAR that the library names (`JAR_PATH`), so that a new version changes one place."""
    source = (CRATE / "src/ruwel/icons.rs").read_text(encoding="utf-8")
    return CRATE / re.search(r'JAR_PATH: &str = concat!\(env!\("CARGO_MANIFEST_DIR"\), "/([^"]+)"\)', source).group(1)


def rust_str(s):
    return json.dumps(s, ensure_ascii=False)


def is_variant(name, stem, ext):
    if not (name.startswith(stem) and name.endswith("." + ext)):
        return False
    return VARIANT.fullmatch(name[len(stem):-len(ext) - 1]) is not None


def icons(jar, listing, variants):
    """[(path in the JAR, bytes)] of the icons that the text `listing` names."""
    names = sorted(jar.namelist())
    found = []
    for path in (line.strip() for line in listing.splitlines()):
        if not path or path.startswith("#"):
            continue
        if path not in names:
            raise SystemExit(f"embed_assets: {path} is not in {jar.filename}")
        stem, ext = path.rsplit(".", 1)
        found += [(n, jar.read(n)) for n in names if (is_variant(n, stem, ext) if variants else n == path)]
    return found


def keys(java):
    """One module per nested class of AllIconsKeys.java and one constant per key, with Jewel's names.
    A key's size comment becomes its doc and `@Deprecated` becomes `#[deprecated]`. `ALL` lists every
    key by its dotted Java name. The file has one declaration per line, which is all this reads. Any
    other line is a change of format, and an error."""
    out, listed, path = [], [], []
    doc = deprecated = None
    in_comment = False
    for line in map(str.strip, java.splitlines()):
        if in_comment:
            in_comment = not line.endswith("*/")
            continue
        if line.startswith("/*") and not line.endswith("*/"):
            in_comment = True
            continue
        if line.startswith("/**"):
            comment = line[3:-2].strip()
            if comment.startswith("@deprecated"):
                deprecated = comment[len("@deprecated"):].strip()
            else:
                doc = comment
            continue
        if not line or line.startswith(("//", "package ", "import ", "@GeneratedFromIntelliJSources", "@SuppressWarnings", "@ScheduledForRemoval")):
            continue
        if line == "@Deprecated":
            deprecated = deprecated or ""
            continue
        depth = len(path)
        indent = "    " * max(depth - 1, 0)
        if m := re.fullmatch(r"public (?:static )?final class (\w+) \{", line):
            if depth:
                out += [f"{indent}#[allow(non_snake_case)]", f"{indent}pub mod {m[1]} {{"]
            path.append(m[1])
            doc = deprecated = None
            continue
        if line == "}":
            if not path:
                raise SystemExit(f"embed_assets: unbalanced brace in {ALL_ICONS_KEYS}")
            path.pop()
            if depth > 1:
                out.append("    " * (depth - 2) + "}")
            continue
        m = re.fullmatch(r"public static final @NotNull IntelliJIconKey (\w+) = new IntelliJIconKey\((.+?), (.+), AllIconsKeys\.class\);", line)
        if not m:
            raise SystemExit(f"embed_assets: {ALL_ICONS_KEYS}: unexpected line {line!r}")
        name, old, new = m.groups()
        up = "super::" * depth
        inner = "    " + indent if depth > 1 else ""
        if doc is not None:
            out.append(f"{inner}/// {doc}")
        if deprecated is not None:
            out.append(f"{inner}#[deprecated(note = {rust_str(deprecated or 'deprecated in Jewel')})]")
        out += [f"{inner}#[allow(non_upper_case_globals)]", f"{inner}pub const {name}: {up}IconKey = {up}IconKey::intellij({old}, {new});"]
        listed.append(f"    ({rust_str('.'.join([*path[1:], name]))}, super::IconKey::intellij({old}, {new})),")
        doc = deprecated = None
    if path:
        raise SystemExit(f"embed_assets: unbalanced braces in {ALL_ICONS_KEYS}")
    return "\n".join([*out, "/// Every key, by its name in Jewel (`General.Settings`), in the order of `AllIconsKeys.java`.",
                      "pub static ALL: &[(&str, super::IconKey)] = &[", *listed, "];", ""])


def generate():
    """{path in rune-intui/embedded: bytes}."""
    files = {}
    with zipfile.ZipFile(icons_jar()) as platform, zipfile.ZipFile(JEWEL) as jewel:
        found = icons(platform, (CRATE / "icons.txt").read_text(encoding="utf-8"), True)
        found += icons(jewel, (CRATE / "jewel-icons.txt").read_text(encoding="utf-8"), False)
        lines = []
        for path, data in found:
            files[f"icons/{path}"] = data
            lines.append(f"    ({rust_str(path)}, include_bytes!({rust_str('icons/' + path)})),\n")
        files["icons.rs"] = (HEADER + "pub static EMBEDDED: &[(&str, &[u8])] = &[\n" + "".join(lines) + "];\n").encode()

        def faces(folder, prefix, names):
            included = []
            for face in names:
                name = f"{prefix}-{face}.ttf"
                files[f"fonts/{name}"] = jewel.read(f"fonts/{folder}/{name}")
                included.append(f"    include_bytes!({rust_str('fonts/' + name)}),\n")
            return included

        inter, mono = faces("inter", "Inter", INTER), faces("jetbrains-mono", "JetBrainsMono", MONO)
        code = HEADER
        for name, doc, lines in [("JEWEL_INTER", "Jewel's Inter faces, from its Int UI standalone JAR.", inter),
                                 ("JEWEL_MONO", "Jewel's JetBrains Mono faces, from the same JAR.", mono),
                                 ("JEWEL_FONTS", "Every face Ruwel draws with: Jewel's Inter, then its JetBrains Mono.", inter + mono)]:
            code += f"/// {doc}\npub static {name}: &[&[u8]] = &[\n{''.join(lines)}];\n"
        files["fonts.rs"] = code.encode()
    with zipfile.ZipFile(JEWEL_SOURCES) as sources:
        files["keys.rs"] = (HEADER + keys(sources.read(ALL_ICONS_KEYS).decode("utf-8"))).encode()
    return files


def on_disk(out):
    return {p.relative_to(out).as_posix(): p.read_bytes() for p in out.rglob("*") if p.is_file()} if out.is_dir() else {}


def differences(want, have):
    return ([f"missing: {p}" for p in sorted(want.keys() - have.keys())] + [f"not needed: {p}" for p in sorted(have.keys() - want.keys())]
            + [f"different: {p}" for p in sorted(want.keys() & have.keys()) if want[p] != have[p]])


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--check", action="store_true", help="write nothing; exit with status 1 when the folder differs from the JARs")
    args = parser.parse_args(argv)
    missing = [str(p) for p in (icons_jar(), JEWEL, JEWEL_SOURCES) if not p.is_file()]
    if missing:
        raise SystemExit(f"embed_assets: run ./setup.sh first, no {', '.join(missing)}")
    want, have = generate(), on_disk(OUT)
    found = differences(want, have)
    if args.check:
        for line in found:
            print(line)
        print("embedded: out of date, run python3 tools/embed_assets.py" if found else "embedded: matches the JARs")
        return 1 if found else 0
    for path in have.keys() - want.keys():
        (OUT / path).unlink()
    for path, data in want.items():
        if have.get(path) != data:
            (OUT / path).parent.mkdir(parents=True, exist_ok=True)
            (OUT / path).write_bytes(data)
    print(f"embedded: {len(want)} files, {sum(map(len, want.values())) / 1e6:.1f} MB, {len(found)} changed")
    return 0


if __name__ == "__main__":
    sys.exit(main())

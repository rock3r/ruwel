#!/usr/bin/env python3
"""Lists the license of every crate that an app with Ruwel ships, and refuses an unknown one.

Usage:
  python3 tools/licenses.py          writes the list as Markdown to the standard output
  python3 tools/licenses.py --check  prints only the crates whose license is not in ALLOWED; exits 1 if any

The list holds what `cargo metadata` finds for Ruwel's own crates on all platforms and with all features,
without dev-dependencies: tests don't ship. A crate that ships in an app only sometimes, on one platform or with one
feature, is in the list too. It needs vendor/rune, so run ./setup.sh first.

An expression with OR needs one allowed license, and one with AND needs all of them.
"""
import argparse
import json
import pathlib
import re
import subprocess
import sys

ROOT = pathlib.Path(__file__).resolve().parent.parent
# The crates that an app adds. The showcase and the parity harness are apps, or only for this repository.
SHIPPED = {"rune-intui", "ruwel", "ruwel-app", "ruwel-app-core", "ruwel-update"}
# Licenses that let an app under any license ship the crate, as long as it keeps the notice.
ALLOWED = {
    "0BSD", "Apache-2.0", "BSD-2-Clause", "BSD-3-Clause", "CC0-1.0", "CDLA-Permissive-2.0", "ISC", "MIT",
    "MIT-0", "OFL-1.1", "Unicode-3.0", "Unlicense", "Zlib",
}


def allowed(expression):
    """Whether an SPDX expression can be met with ALLOWED only. Cargo's old `A/B` means OR."""
    tokens = re.findall(r"\(|\)|[^\s()]+", (expression or "").replace("/", " OR "))

    def either():
        result = both()
        while tokens and tokens[0] == "OR":
            tokens.pop(0)
            result = both() or result
        return result

    def both():
        result = one()
        while tokens and tokens[0] == "AND":
            tokens.pop(0)
            result = one() and result
        return result

    def one():
        if not tokens or tokens[0] in ("OR", "AND", "WITH", ")"):
            raise ValueError(f"not a license expression: {expression!r}")
        token = tokens.pop(0)
        if token == "(":
            result = either()
            if not tokens or tokens.pop(0) != ")":
                raise ValueError(f"not a license expression: {expression!r}")
            return result
        if tokens and tokens[0] == "WITH":
            # An exception only gives more rights, so the license before it decides.
            del tokens[:2]
        return token in ALLOWED

    if not tokens:
        return False
    result = either()
    if tokens:
        raise ValueError(f"not a license expression: {expression!r}")
    return result


def shipped(metadata):
    """The packages of others that the SHIPPED crates need, sorted by name and version."""
    packages = {p["id"]: p for p in metadata["packages"]}
    nodes = {n["id"]: n for n in metadata["resolve"]["nodes"]}
    todo = [i for i, p in packages.items() if p["name"] in SHIPPED and i in metadata["workspace_members"]]
    if not todo:
        raise SystemExit("cargo metadata has none of Ruwel's crates")
    seen = set()
    while todo:
        node = todo.pop()
        if node in seen:
            continue
        seen.add(node)
        todo += [d["pkg"] for d in nodes[node]["deps"] if any(k["kind"] != "dev" for k in d["dep_kinds"])]
    found = [packages[i] for i in seen if i not in metadata["workspace_members"]]
    return sorted(found, key=lambda p: (p["name"], p["version"]))


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--check", action="store_true", help="only look for a license that is not allowed")
    parser.add_argument("--metadata", type=pathlib.Path, help="read this output of `cargo metadata` instead")
    args = parser.parse_args(argv)
    if args.metadata:
        text = args.metadata.read_text(encoding="utf-8")
    else:
        text = subprocess.run(["cargo", "metadata", "--format-version", "1", "--locked", "--all-features"], cwd=ROOT / "rune-intui",
                              check=True, stdout=subprocess.PIPE, encoding="utf-8").stdout
    found = shipped(json.loads(text))
    if args.check:
        bad = [p for p in found if not allowed(p["license"])]
        for p in bad:
            print(f"{p['name']} {p['version']}: {p['license'] or 'no license'} is not in ALLOWED of tools/licenses.py")
        if not bad:
            print(f"The licenses of all {len(found)} crates are allowed.")
        return 1 if bad else 0
    print("# Licenses of the crates in Ruwel\n\n| Crate | Version | License | Source |\n| --- | --- | --- | --- |")
    for p in found:
        print(f"| {p['name']} | {p['version']} | {p['license'] or 'none'} | {p['repository'] or ''} |")
    return 0


if __name__ == "__main__":
    sys.exit(main())

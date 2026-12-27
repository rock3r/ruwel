"""The files of allowed differences in parity/allowed/ (#368).

Each fixture with entries has its own file, parity/allowed/<fixture>.json, which the component owns.
parity/allowed/shared.json holds the shims and the entries that no single fixture owns (the token
entries); the coordinator owns it. The comparator (rune-intui/parity/src/bin/parity/allowed.rs, `load_dir`)
checks every file and that each entry is in the right one. The tools here only read and add entries.

Python 3 standard library only.
"""
import json
import pathlib

DIR = "parity/allowed"
SHARED = f"{DIR}/shared.json"


def fixture_file(fixture):
    """The file of `fixture`, from the repository root: parity/allowed/<fixture>.json."""
    return f"{DIR}/{fixture}.json"


def paths(root):
    """The files under `root`, from the repository root: shared.json first, then the fixtures'
    files in name order. Empty when the directory is missing."""
    d = pathlib.Path(root) / DIR
    if not d.is_dir():
        return []
    names = sorted(p.name for p in d.glob("*.json") if p.is_file())
    return [f"{DIR}/{n}" for n in sorted(names, key=lambda n: (n != "shared.json", n))]


def load(root):
    """[(path from the root, parsed file)] for every file under `root`."""
    return [(p, json.loads((pathlib.Path(root) / p).read_text())) for p in paths(root)]


def entries(root):
    """The entries of every file under `root`, as one list, in the order of `paths`."""
    return [e for _, data in load(root) for e in data.get("entries") or []]

#!/usr/bin/env python3
"""A cache of the on-screen Jewel goldens, one entry per fixture and cache key (issue #190).

Usage:
  golden_cache.py run --out OUT --machine MACHINE_JSON --capture CMD [--fresh] [--cache DIR]
      Fill OUT/jewel_screen with the goldens of every fixture. A fixture whose key is in the cache
      takes its goldens from there. The other fixtures go through CMD (capture_goldens.sh), with
      ORACLE_ONLY set to them, and are stored. With --fresh every fixture is captured, and a
      capture that differs from the cache entry with the same key fails the run.
  golden_cache.py keys --out OUT --machine MACHINE_JSON
      Print each fixture's cache key, and what it holds, as JSON.

The key of a fixture is the sha256 of everything that decides its on-screen goldens:
- the versions in the headless oracle's record (OUT/jewel/provenance.json): Jewel, Compose, Skiko,
  the Kotlin standard library, the JDK and the hashes of the font files;
- the shared capture code: every oracle input (tools/provenance.py ORACLE_INPUTS) that is not
  a fixture's own file or scenario, so the build files, Main.kt, ring/ and the shared fixture code,
  and capture_goldens.sh. Two oracle inputs are left out because they are not on the capture path:
  fixtures/Registry.kt (it only lists the fixtures, so adding a fixture does not capture the others
  again) and styling/ (the styling dump);
- the fixture's own oracle source, the oracle sources of other fixtures that it uses, and its
  scenarios/<fixture>/*.json;
- the headless outputs that the on-screen oracle reads for the fixture: its normal.tree.json
  (control positions) and steps_*.json (expected focus). The tree of each snap (<snap>.tree.json)
  is not in the key: only the comparator reads it;
- the machine, from ring/MachineProbe.kt: OS name, version and architecture, display scale, the
  sha256 of the screen's ICC profile, the render API, and the two system scrollbar settings that
  Jewel's theme follows (`scrollbars`: `overlay`, the preferred scroller style, and `jump_to_spot`,
  "Click in the scroll bar to").
Ruwel's code (rune-intui/) is not in the key: it does not change Jewel's pixels.

The cache lives outside the repository: $RUWEL_GOLDEN_CACHE, or ~/Library/Caches/ruwel/goldens.
An entry is <cache>/<fixture>/<key>/ with files/ (the PNGs and JSON sidecars of the capture),
record.json (the on-screen provenance record of the capture) and key.json (what the key holds).
"""
import argparse
import datetime
import hashlib
import json
import os
import pathlib
import re
import shutil
import struct
import subprocess
import sys
import zlib

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import provenance  # noqa: E402

ROOT = pathlib.Path(__file__).resolve().parent.parent
ORACLE_FIXTURES = "jewel-oracle/src/main/kotlin/fixtures"
FORMAT = 1
# The exit status of `run` when a fresh capture differs from the cache. The goldens are complete,
# so run_parity.sh still compares, and fails at the end.
DRIFT = 3


def default_cache():
    if os.environ.get("RUWEL_GOLDEN_CACHE"):
        return pathlib.Path(os.environ["RUWEL_GOLDEN_CACHE"])
    if sys.platform == "darwin":
        return pathlib.Path.home() / "Library/Caches/ruwel/goldens"
    return pathlib.Path.home() / ".cache/ruwel/goldens"


# --- The key ----------------------------------------------------------------------------------

def strip_kotlin(text):
    """Kotlin `text` without comments and with string literals emptied."""
    text = re.sub(r'"""(?:.|\n)*?"""', '""', text)
    text = re.sub(r'"(?:\\.|[^"\\\n])*"', '""', text)
    text = re.sub(r"/\*(?:.|\n)*?\*/", "", text)
    return re.sub(r"//[^\n]*", "", text)


def oracle_fixture_files(root):
    """{fixture name: oracle source path} for every oracle fixture file (`override val name = ...`)."""
    out = {}
    for p in sorted((root / ORACLE_FIXTURES).glob("*.kt")):
        m = re.search(r'override\s+val\s+name\s*=\s*"([^"]+)"', p.read_text())
        if m:
            out[m.group(1)] = p.relative_to(root).as_posix()
    return out


def fixture_sources(root, files):
    """{fixture: set of oracle fixture files it reads}: its own file, and the files of the other
    fixtures whose top-level names it uses (directly or through them)."""
    code = {n: strip_kotlin((root / p).read_text()) for n, p in files.items()}
    declared = {n: set(re.findall(
        r"^(?:internal\s+|public\s+)?(?:object|class|data\s+class|enum\s+class|fun|val|var|const\s+val)\s+(?:<[^>]*>\s*)?(\w+)",
        c, re.M)) for n, c in code.items()}
    uses = {n: {o for o in code if o != n and any(re.search(rf"\b{re.escape(x)}\b", code[n]) for x in declared[o])} for n in code}
    out = {}
    for n in code:
        seen, todo = set(), [n]
        while todo:
            cur = todo.pop()
            if cur not in seen:
                seen.add(cur)
                todo += uses[cur]
        out[n] = {files[x] for x in seen}
    return out


def machine_facts(facts):
    """The machine part of a probe result or of an on-screen provenance record, in one shape."""
    os_ = facts.get("os") or {}
    display = facts.get("display") or {}
    scale = display.get("scale")
    return {"os": {k: os_.get(k) for k in ("name", "version", "arch")},
            "display": {"scale": float(scale) if scale is not None else None, "icc_sha256": display.get("icc_sha256")},
            "renderer": {"api": (facts.get("renderer") or {}).get("api")},
            "scrollbars": {k: (facts.get("scrollbars") or {}).get(k) for k in ("overlay", "jump_to_spot")}}


def key_material(root, out, machine):
    """{fixture: the dict its key hashes}, for every fixture of the headless run in OUT/jewel."""
    root, out = pathlib.Path(root), pathlib.Path(out)
    rec_path = out / "jewel/provenance.json"
    if not rec_path.is_file():
        raise SystemExit(f"{rec_path} is missing: run the headless oracle first")
    rec = json.loads(rec_path.read_text())
    inputs = provenance.oracle_inputs(root)
    if rec.get("inputs_sha256") != provenance.combined(inputs):
        raise SystemExit(f"{rec_path} is stale: the oracle sources or scenarios changed since that run")
    files = oracle_fixture_files(root)
    own = fixture_sources(root, files)
    every_own = set(files.values())
    # Not on the capture path: the registry only lists the fixtures (adding one must not capture
    # the others again), and the styling dump is a separate program.
    not_capture = {f"{ORACLE_FIXTURES}/Registry.kt"}
    shared = {p: h for p, h in inputs.items() if not p.startswith("scenarios/") and p not in every_own
              and p not in not_capture and not p.startswith("jewel-oracle/src/main/kotlin/styling/")}
    shared["capture_goldens.sh"] = provenance.sha256(root / "capture_goldens.sh")
    common = {"format": FORMAT, "versions": rec.get("versions"), "jdk": (rec.get("jdk") or {}).get("version"),
              "fonts": rec.get("fonts"), "shared": dict(sorted(shared.items())), "machine": machine_facts(machine)}
    material = {}
    for fx in rec.get("fixtures") or []:
        mine = {p: inputs[p] for p in sorted(own.get(fx, ())) if p in inputs}
        mine.update({p: h for p, h in inputs.items() if p.startswith(f"scenarios/{fx}/")})
        d = out / "jewel" / fx
        headless = {f"jewel/{fx}/{f.name}": provenance.sha256(f) for f in sorted(d.glob("*.json"))
                    if f.name == "normal.tree.json" or f.name.startswith("steps_")}
        material[fx] = dict(common, fixture=fx, fixture_files=dict(sorted(mine.items())), headless=headless)
    return material


def key_of(material):
    return hashlib.sha256(json.dumps(material, sort_keys=True, separators=(",", ":")).encode()).hexdigest()


# --- PNG pixels -------------------------------------------------------------------------------

def png_pixels(path):
    """(width, height, rows of RGBA bytes) of an 8-bit, non-interlaced PNG, or None if it is
    another kind of PNG."""
    data = pathlib.Path(path).read_bytes()
    if data[:8] != b"\x89PNG\r\n\x1a\n":
        return None
    i, idat, w = 8, b"", None
    while i < len(data):
        n, kind = struct.unpack(">I4s", data[i:i + 8])
        body = data[i + 8:i + 8 + n]
        if kind == b"IHDR":
            w, h, depth, ctype, _, _, interlace = struct.unpack(">IIBBBBB", body)
            if depth != 8 or interlace or ctype not in (0, 2, 4, 6):
                return None
        elif kind == b"IDAT":
            idat += body
        i += 12 + n
    if w is None:
        return None
    bpp = {0: 1, 2: 3, 4: 2, 6: 4}[ctype]
    raw, stride, rows, prev = zlib.decompress(idat), w * bpp, [], bytearray(w * bpp)
    for y in range(h):
        f, line = raw[y * (stride + 1)], bytearray(raw[y * (stride + 1) + 1:(y + 1) * (stride + 1)])
        for x in range(stride):
            a = line[x - bpp] if x >= bpp else 0
            b, c = prev[x], prev[x - bpp] if x >= bpp else 0
            if f == 1:
                line[x] = (line[x] + a) & 255
            elif f == 2:
                line[x] = (line[x] + b) & 255
            elif f == 3:
                line[x] = (line[x] + (a + b) // 2) & 255
            elif f == 4:
                p = a + b - c
                pa, pb, pc = abs(p - a), abs(p - b), abs(p - c)
                line[x] = (line[x] + (a if pa <= pb and pa <= pc else b if pb <= pc else c)) & 255
        prev = line
        if ctype == 6:
            rows.append(bytes(line))
        else:
            px = bytearray()
            for x in range(w):
                v = line[x * bpp:(x + 1) * bpp]
                px += {0: lambda: bytes([v[0]] * 3 + [255]), 2: lambda: bytes(v) + b"\xff",
                       4: lambda: bytes([v[0]] * 3 + [v[1]])}[ctype]()
            rows.append(bytes(px))
    return w, h, rows


def differing_pixels(a, b):
    """How many pixels differ between two PNG files; None when they cannot be compared."""
    if pathlib.Path(a).read_bytes() == pathlib.Path(b).read_bytes():
        return 0
    pa, pb = png_pixels(a), png_pixels(b)
    if pa is None or pb is None or pa[:2] != pb[:2]:
        return None
    return sum(1 for ra, rb in zip(pa[2], pb[2]) for x in range(0, len(ra), 4) if ra[x:x + 4] != rb[x:x + 4])


# --- The cache --------------------------------------------------------------------------------

class Cache:
    def __init__(self, path):
        self.path = pathlib.Path(path)

    def entry(self, fx, key):
        return self.path / fx / key

    def lookup(self, fx, key, machine):
        """The entry of `fx` at `key`, or None. An entry made on another machine is never used,
        even under the same key: its record must show the same machine facts."""
        e = self.entry(fx, key)
        try:
            rec = json.loads((e / "record.json").read_text())
            stored = json.loads((e / "key.json").read_text())
        except (OSError, ValueError):
            return None
        files = e / "files"
        if not files.is_dir() or not any(files.glob("*.png")):
            return None
        want = machine_facts(machine)
        if machine_facts(stored.get("machine") or {}) != want or machine_facts(rec) != want:
            return None
        return e

    def store(self, fx, key, material, frames_dir, record):
        """Stores the goldens in `frames_dir` as the entry of `fx` at `key`, replacing an old one."""
        e = self.entry(fx, key)
        tmp = e.with_name(f".{key}.tmp{os.getpid()}")
        shutil.rmtree(tmp, ignore_errors=True)
        shutil.copytree(frames_dir, tmp / "files")
        (tmp / "record.json").write_text(json.dumps(record, indent=2) + "\n")
        (tmp / "key.json").write_text(json.dumps(material, indent=2, sort_keys=True) + "\n")
        old = e.with_name(f".{key}.old{os.getpid()}")
        if e.exists():
            e.rename(old)
        tmp.rename(e)
        shutil.rmtree(old, ignore_errors=True)


def compare_frames(fx, cached_dir, fresh_dir):
    """The differences between a cached and a fresh capture of `fx`, one line each."""
    issues = []
    cached = {p.name for p in pathlib.Path(cached_dir).glob("*.png")}
    fresh = {p.name for p in pathlib.Path(fresh_dir).glob("*.png")}
    for n in sorted(cached - fresh):
        issues.append(f"{fx}/{n}: in the cache, but the fresh capture has no such frame")
    for n in sorted(fresh - cached):
        issues.append(f"{fx}/{n}: in the fresh capture, but not in the cache")
    for n in sorted(cached & fresh):
        d = differing_pixels(pathlib.Path(cached_dir) / n, pathlib.Path(fresh_dir) / n)
        if d is None:
            issues.append(f"{fx}/{n}: the fresh capture has another size or format than the cached one")
        elif d:
            issues.append(f"{fx}/{n}: {d} pixels differ from the cached golden")
    return issues


def run(root, out, machine, capture, cache, fresh=False, log=print):
    """Fills OUT/jewel_screen. Returns the exit status: 0; 1 when the capture failed, so the goldens
    are not complete; or DRIFT when every golden is there but a fresh capture differs from the cache."""
    root, out = pathlib.Path(root), pathlib.Path(out)
    material = key_material(root, out, machine)
    keys = {fx: key_of(m) for fx, m in material.items()}
    fixtures = sorted(keys)
    hits = {} if fresh else {fx: e for fx in fixtures if (e := cache.lookup(fx, keys[fx], machine))}
    misses = [fx for fx in fixtures if fx not in hits]
    screen = out / "jewel_screen"
    record = None
    if misses:
        env = dict(os.environ)
        env.pop("ORACLE_ONLY", None)
        if len(misses) < len(fixtures):
            env["ORACLE_ONLY"] = ",".join(misses)
        log(f"goldens: {len(hits)} of {len(fixtures)} fixtures from the cache; capturing on screen: {', '.join(misses)}")
        if subprocess.run([str(capture)], env=env).returncode != 0:
            log("goldens: the on-screen capture failed")
            return 1
        record = json.loads((screen / "provenance.json").read_text())
        missing = [fx for fx in misses if fx not in (record.get("fixtures") or []) or not (screen / fx).is_dir()]
        if missing:
            log(f"goldens: the capture did not write {', '.join(missing)}")
            return 1
    else:
        log(f"goldens: all {len(fixtures)} fixtures from the cache; no window opens")
        shutil.rmtree(screen, ignore_errors=True)
        screen.mkdir(parents=True)
    status, sources = 0, {}
    if misses:
        same_machine = machine_facts(record) == machine_facts(machine)
        if not same_machine:
            log("goldens: NOT STORED. The capture's record shows other machine facts than the probe:"
                f" capture {json.dumps(machine_facts(record), sort_keys=True)}, probe {json.dumps(machine_facts(machine), sort_keys=True)}")
        for fx in misses:
            entry = cache.lookup(fx, keys[fx], machine)
            src = {"source": "capture", "key": keys[fx], "stored": False}
            if fresh and entry:
                issues = compare_frames(fx, entry / "files", screen / fx)
                src["cache_check"] = "differs" if issues else "same"
                for i in issues:
                    log(f"GOLDEN DRIFT {i}")
                if issues:
                    status = DRIFT
            elif fresh:
                src["cache_check"] = "no entry"
            if same_machine:
                cache.store(fx, keys[fx], material[fx], screen / fx, record)
                src["stored"] = True
            sources[fx] = src
            log(f"goldens {fx}: fresh capture, key {keys[fx][:16]}"
                + (f", {src['cache_check']} as the cache" if fresh else "") + (", stored" if src["stored"] else ""))
    for fx, e in hits.items():
        shutil.rmtree(screen / fx, ignore_errors=True)
        shutil.copytree(e / "files", screen / fx)
        sources[fx] = {"source": "cache", "key": keys[fx], "captured": json.loads((e / "record.json").read_text()).get("time")}
        log(f"goldens {fx}: from the cache, key {keys[fx][:16]}")
    write_record(root, out, record or json.loads((hits[min(hits)] / "record.json").read_text()), fixtures, sources)
    return status


def write_record(root, out, base, fixtures, sources):
    """OUT/jewel_screen/provenance.json for the goldens of every fixture, whether captured now or
    taken from the cache: the record of the capture (or of a cache entry, whose machine facts and
    versions are the same by its key), with the current oracle inputs, the headless files of every
    fixture in `consumed`, and `goldens`, the source and key of each fixture's goldens."""
    rec = dict(base)
    inputs = provenance.oracle_inputs(root)
    rec.update({
        "kind": "on_screen",
        "time": datetime.datetime.now(datetime.timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ"),
        "fixtures": fixtures,
        "inputs": inputs,
        "inputs_sha256": provenance.combined(inputs),
        "consumed": {f"jewel/{fx}/{f.name}": provenance.sha256(f) for fx in fixtures for f in sorted((out / "jewel" / fx).glob("*.json"))
                     if f.name == "normal.tree.json" or f.name.startswith("steps_")},
        "goldens": dict(sorted(sources.items())),
    })
    (out / "jewel_screen/provenance.json").write_text(json.dumps(rec, indent=2) + "\n")


def main(argv=None):
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    sub = ap.add_subparsers(dest="cmd", required=True)
    for name in ("run", "keys"):
        p = sub.add_parser(name)
        p.add_argument("--out", required=True, type=pathlib.Path)
        p.add_argument("--machine", required=True, type=pathlib.Path)
        p.add_argument("--root", default=ROOT, type=pathlib.Path)
        if name == "run":
            p.add_argument("--capture", required=True)
            p.add_argument("--fresh", action="store_true")
            p.add_argument("--cache", type=pathlib.Path, default=None)
    a = ap.parse_args(argv)
    machine = json.loads(a.machine.read_text())
    if a.cmd == "keys":
        m = key_material(a.root, a.out, machine)
        print(json.dumps({fx: {"key": key_of(v), "holds": v} for fx, v in m.items()}, indent=2))
        return 0
    return run(a.root, a.out, machine, a.capture, Cache(a.cache or default_cache()), a.fresh)


if __name__ == "__main__":
    sys.exit(main())

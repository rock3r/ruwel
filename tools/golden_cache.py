#!/usr/bin/env python3
"""A cache of the on-screen Jewel goldens, one entry per fixture and cache key (issue #190).

Usage:
  golden_cache.py run --out OUT --machine MACHINE_JSON --capture CMD [--fresh] [--cache DIR]
      Fill OUT/jewel_screen with the goldens of every fixture. A fixture whose key is in the cache
      takes its goldens from there. The other fixtures go through CMD (capture_goldens.sh), with
      ORACLE_ONLY set to them, and are stored. A fixture that CMD reports as unstable (exit 4 and
      jewel_screen/unstable.json) is not stored and fails the run; the stable ones are still stored
      (issue #690). With --fresh every fixture is captured, and a
      capture that differs from the cache entry with the same key fails the run.
  golden_cache.py keys --out OUT --machine MACHINE_JSON
      Print each fixture's cache key, and what it holds, as JSON.

The key of a fixture is the sha256 of everything that decides its on-screen goldens:
- the versions in the headless oracle's record (OUT/jewel/provenance.json): Jewel, Compose, Skiko,
  the Kotlin standard library, the JDK and the hashes of the font files;
- the shared capture code (issue #226), from OUT/capture_inputs.json, which `gradlew captureInputs`
  writes: the source files that the on-screen oracle reaches from its main class; the resolved
  classpath of the onScreenOracle task (module coordinates and versions); the task's JVM arguments,
  system properties and Java launcher; the Kotlin and Compose compiler settings; and
  capture_goldens.sh.
  A fixture's own file is in its own part, unless shared code uses it. fixtures/Registry.kt is left
  out while it only lists the fixture objects, so adding a fixture does not capture the others again.
  When that file is missing, stale or broken, the shared part falls back to every oracle input
  that is not a fixture's own file or scenario (without Registry.kt and styling/), and the run
  says so;
- the fixture's own oracle source, the oracle sources of other fixtures that it uses, and its
  scenarios/<fixture>/*.json. With capture inputs, "the files it uses" also come from the class
  references between fixture files;
- the headless outputs that the on-screen oracle reads for the fixture: its normal.tree.json
  (control positions) and steps_*.json (expected focus and observations). The tree of each snap
  (<snap>.tree.json) is not in the key: only the comparator reads it;
- the fixture's behaviour entries in parity/allowed/ (any of its files) that give Ruwel's value
  (`"allow": {"rune": ...}`): the on-screen observation check (#210) accepts a difference from the
  headless run only where such an entry names it and holds on screen, so they decide whether a
  capture passes. The other entries don't change the key;
- the machine, from ring/MachineProbe.kt: OS name, version and architecture, display scale, the
  sha256 of the screen's ICC profile without its date, the render API, and the two system scrollbar settings that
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
FORMAT = 2
# The exit status of `run` when a fresh capture differs from the cache. The goldens are complete,
# so run_parity.sh still compares, and fails at the end.
DRIFT = 3
# capture_goldens.sh: both runs finished, but some fixtures differ between them (unstable.json).
UNSTABLE = 4
# How many fixtures one on-screen capture takes.
GROUP = 12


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


CAPTURE_INPUTS_FORMAT = 1
REGISTRY = f"{ORACLE_FIXTURES}/Registry.kt"


def pure_registry(root, files):
    """True when Registry.kt only lists fixture objects: `val FIXTURES: List<Fixture> = listOf(...)`,
    each name an object in a fixture's own file. Such a registry decides which fixtures run, not how
    one is captured. The cache already captures a fixture alone or with others (the misses only), so
    its goldens must not depend on the other fixtures in the run."""
    p = root / REGISTRY
    if not p.is_file():
        return False
    m = re.fullmatch(r"\s*package\s+fixtures\s+val\s+FIXTURES\s*:\s*List<Fixture>\s*=\s*listOf\(([\w\s,]*)\)\s*",
                     strip_kotlin(p.read_text()))
    if not m:
        return False
    objects = set()
    for f in files.values():
        objects |= set(re.findall(r"^\s*(?:internal\s+)?object\s+(\w+)", strip_kotlin((root / f).read_text()), re.M))
    return all(n in objects for n in re.findall(r"\w+", m.group(1)))


def capture_inputs(root, path):
    """(what `gradlew captureInputs` wrote to `path`, None) when it is complete and was made from
    the current oracle files, else (None, why not)."""
    try:
        ci = json.loads(pathlib.Path(path).read_text())
    except FileNotFoundError:
        return None, f"{path} is missing (./gradlew captureInputs writes it)"
    except (OSError, ValueError) as e:
        return None, f"{path} cannot be read: {e}"
    if not isinstance(ci, dict) or ci.get("format") != CAPTURE_INPUTS_FORMAT:
        return None, f"{path} has another format than {CAPTURE_INPUTS_FORMAT}"
    sources, checked = ci.get("sources"), ci.get("checked")
    if not (isinstance(sources, dict) and sources and isinstance(checked, dict) and ci.get("entries")
            and isinstance(ci.get("classpath"), list) and ci["classpath"] and isinstance(ci.get("task"), dict)):
        return None, f"{path} is incomplete"
    now = {p: h for p, h in provenance.oracle_inputs(root).items() if not p.startswith("scenarios/")}
    if checked != now:
        changed = sorted(p for p in set(now) | set(checked) if now.get(p) != checked.get(p))
        return None, f"{path} is stale: changed since it was made: {', '.join(changed[:5])}{' ...' if len(changed) > 5 else ''}"
    for p, s in sources.items():
        if not isinstance(s, dict) or now.get(p) != s.get("sha256") or any(u not in sources for u in s.get("uses", [])):
            return None, f"{path} is inconsistent at {p}"
    return ci, None


def fixture_closure(own, ci, fixture_files):
    """`own` (a fixture's files) and the fixture files that their classes use, through fixture files."""
    seen, todo = set(), list(own)
    while todo:
        cur = todo.pop()
        if cur not in seen:
            seen.add(cur)
            todo += [u for u in ((ci or {}).get("sources", {}).get(cur) or {}).get("uses", []) if u in fixture_files]
    return seen


def shared_part(root, ci, files):
    """The shared part of every key from the capture inputs `ci`: the source files the on-screen
    oracle reaches that are not a fixture's own file; the fixture files those shared files use; the
    task's classpath and configuration (with the Kotlin compiler's); the images in assets/, which
    the oracle loads from its classpath and the class graph does not show; and capture_goldens.sh.
    Registry.kt is left out while it only lists the fixtures (pure_registry)."""
    fixture_files = set(files.values())
    sources = ci["sources"]
    shared = {p for p in sources if p not in fixture_files}
    if pure_registry(root, files):
        shared.discard(REGISTRY)
    shared |= {u for p in shared for u in sources[p].get("uses", []) if u in fixture_files}
    return {"mode": "reachable",
            "sources": {p: sources[p]["sha256"] for p in sorted(shared)},
            "classpath": ci["classpath"], "task": ci["task"],
            "assets": {p: h for p, h in sorted(ci["checked"].items()) if p.startswith("assets/")},
            "capture_goldens.sh": provenance.sha256(root / "capture_goldens.sh")}


def broad_shared_part(root, inputs, every_own):
    """The shared part when the capture inputs are not available: every oracle input that is not a
    fixture's own file or scenario, so the build files, Main.kt, ring/ and the shared fixture code,
    and capture_goldens.sh. Registry.kt and styling/ are left out, as before #226."""
    shared = {p: h for p, h in inputs.items() if not p.startswith("scenarios/") and p not in every_own
              and p != REGISTRY and not p.startswith("jewel-oracle/src/main/kotlin/styling/")}
    shared["capture_goldens.sh"] = provenance.sha256(root / "capture_goldens.sh")
    return {"mode": "broad", "files": dict(sorted(shared.items()))}


def clocked(out, fx):
    """True when the headless run marks `fx` clocked (#168, jewel-oracle Clock.kt): its animations
    are drawn at fixed times. The on-screen oracle draws a paused test's scene on the window's GPU
    canvas for it (#247, ring/ClockedScene.kt), so its goldens are recorded as "on_screen_scene"."""
    p = pathlib.Path(out) / "jewel" / fx / "fixture.json"
    return p.is_file() and json.loads(p.read_text()).get("clocked") is True


def observation_entries(root, fx):
    """`provenance.observation_entries`: the behaviour entries of fixture `fx` that its key holds."""
    return provenance.observation_entries(root, fx)


def key_material(root, out, machine, inputs_path=None, log=None):
    """{fixture: the dict its key hashes}, for every fixture of the headless run in OUT/jewel.
    The shared part comes from `inputs_path` (default OUT/capture_inputs.json, written by
    `gradlew captureInputs`). When that file is missing, stale or broken, the shared part falls
    back to every shared oracle input, and `log` says why."""
    root, out = pathlib.Path(root), pathlib.Path(out)
    log = log or (lambda m: print(m, file=sys.stderr))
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
    ci, why = capture_inputs(root, inputs_path or out / "capture_inputs.json")
    if ci:
        shared = shared_part(root, ci, files)
    else:
        log(f"goldens: the key falls back to every shared oracle input, because {why}")
        shared = broad_shared_part(root, inputs, every_own)
    common = {"format": FORMAT, "versions": rec.get("versions"), "jdk": (rec.get("jdk") or {}).get("version"),
              "fonts": rec.get("fonts"), "shared": shared, "machine": machine_facts(machine)}
    material = {}
    for fx in rec.get("fixtures") or []:
        mine_files = own.get(fx, set())
        if ci:
            mine_files = fixture_closure(mine_files, ci, every_own)
        mine = {p: inputs[p] for p in sorted(mine_files) if p in inputs}
        mine.update({p: h for p, h in inputs.items() if p.startswith(f"scenarios/{fx}/")})
        d = out / "jewel" / fx
        headless = {f"jewel/{fx}/{f.name}": provenance.sha256(f) for f in sorted(d.glob("*.json"))
                    if f.name == "normal.tree.json" or f.name.startswith("steps_")}
        material[fx] = dict(common, fixture=fx, fixture_files=dict(sorted(mine.items())), headless=headless,
                            observation_entries=observation_entries(root, fx))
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

    def drop(self, fx, key):
        """Removes the entry of `fx` at `key`. True if there was one."""
        e = self.entry(fx, key)
        if not e.exists():
            return False
        gone = e.with_name(f".{key}.drop{os.getpid()}")
        e.rename(gone)
        shutil.rmtree(gone, ignore_errors=True)
        return True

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


def capture_group(out, capture, group, every, log):
    """Captures the fixtures of `group` into OUT/jewel_screen. `every` says that these are all there are. Returns the
    capture's record and the unstable fixtures, or None when it failed."""
    screen = out / "jewel_screen"
    env = dict(os.environ)
    env.pop("ORACLE_ONLY", None)
    if not every:
        env["ORACLE_ONLY"] = ",".join(group)
    code = subprocess.run([str(capture)], env=env).returncode
    unstable = set()
    if code == UNSTABLE:
        try:
            unstable = set(json.loads((screen / "unstable.json").read_text()))
        except (OSError, ValueError):
            pass
        if not unstable or not unstable <= set(group):
            log("goldens: the on-screen capture reported unstable fixtures, but not which ones it captured")
            return None
    elif code != 0:
        return None
    record = json.loads((screen / "provenance.json").read_text())
    missing = [fx for fx in group if fx not in unstable and (fx not in (record.get("fixtures") or []) or not (screen / fx).is_dir())]
    if missing:
        log(f"goldens: the capture did not write {', '.join(missing)}")
        return None
    return record, unstable


def keep_logs(out, done):
    """Adds the logs of a group's capture, which the next one replaces, to those of the groups before it."""
    done.mkdir(parents=True, exist_ok=True)
    for f in out.glob("capture_[ab].log"):
        with (done / f.name).open("a") as kept:
            kept.write(f.read_text(errors="replace"))
        f.unlink()


def run(root, out, machine, capture, cache, fresh=False, log=print):
    """Fills OUT/jewel_screen. Returns the exit status: 0; 1 when the capture failed, so the goldens
    are not complete; or DRIFT when every golden is there but a fresh capture differs from the cache."""
    root, out = pathlib.Path(root), pathlib.Path(out)
    material = key_material(root, out, machine, log=log)
    keys = {fx: key_of(m) for fx, m in material.items()}
    fixtures = sorted(keys)
    # Clocked fixtures' goldens are a paused test's scene on the window's canvas (#247): the record
    # says so, and the comparator's log names it.
    scene = {fx for fx in fixtures if clocked(out, fx)}
    hits = {} if fresh else {fx: e for fx in fixtures if (e := cache.lookup(fx, keys[fx], machine))}
    misses = [fx for fx in fixtures if fx not in hits]
    screen = out / "jewel_screen"
    # Each group's goldens wait here, since a capture replaces all of out/jewel_screen. So do its logs.
    done = out / "captured"
    shutil.rmtree(done, ignore_errors=True)
    record = None
    unstable = set()
    status, sources = 0, {}
    if misses:
        log(f"goldens: {len(hits)} of {len(fixtures)} fixtures from the cache")
    else:
        log(f"goldens: all {len(fixtures)} fixtures from the cache; no window opens")
    # In groups, so that a capture that fails, for example at a click in its window, loses one group and not every
    # fixture. With real focus the capture asks for consent, so that is one group.
    size = len(misses) if os.environ.get("ORACLE_FOCUS_TESTS") == "1" else GROUP
    groups = [misses[n:n + size] for n in range(0, len(misses), size)] if misses else []
    try:
        for n, group in enumerate(groups):
            # tools/golden_instability.py reads this line, and the one below for a capture that failed.
            log(f"goldens: group {n + 1} of {len(groups)}; capturing on screen: {', '.join(group)}")
            captured = capture_group(out, capture, group, len(group) == len(fixtures), log)
            keep_logs(out, done)
            if captured is None:
                left = sum(len(g) for g in groups[n:])
                log("goldens: the on-screen capture failed")
                log(f"goldens: {left} of {len(misses)} captures are left")
                return 1
            record, bad = captured
            unstable |= bad
            same_machine = machine_facts(record) == machine_facts(machine)
            if not same_machine:
                log("goldens: NOT STORED. The capture's record shows other machine facts than the probe:"
                    f" capture {json.dumps(machine_facts(record), sort_keys=True)}, probe {json.dumps(machine_facts(machine), sort_keys=True)}")
            for fx in sorted(bad):
                # Never stored: the next run captures it again.
                sources[fx] = {"source": "capture", "key": keys[fx], "stored": False, "unstable": True}
                log(f"goldens {fx}: UNSTABLE, not stored, key {keys[fx][:16]}")
                # A fresh run captures fixtures the cache has. An entry it finds unstable must go, or the
                # next ordinary run restores it and passes without capturing the fixture again.
                if cache.drop(fx, keys[fx]):
                    log(f"goldens {fx}: UNSTABLE, dropped the cached entry at key {keys[fx][:16]}")
                if (out / "unstable" / fx).is_dir():
                    shutil.copytree(out / "unstable" / fx, done / "unstable" / fx)
            for fx in group:
                if fx in bad:
                    continue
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
                (done / "goldens").mkdir(parents=True, exist_ok=True)
                shutil.move(screen / fx, done / "goldens" / fx)
                sources[fx] = src
                log(f"goldens {fx}: fresh capture, key {keys[fx][:16]}"
                    + (f", {src['cache_check']} as the cache" if fresh else "") + (", stored" if src["stored"] else ""))
        shutil.rmtree(screen, ignore_errors=True)
        screen.mkdir(parents=True)
        for d in sorted((done / "goldens").glob("*")):
            shutil.move(d, screen / d.name)
    finally:
        # Also when a later group fails: both captures of a frame that differs show what changed.
        if (done / "unstable").is_dir():
            shutil.rmtree(out / "unstable", ignore_errors=True)
            shutil.move(done / "unstable", out / "unstable")
        for f in done.glob("capture_*.log"):
            shutil.move(f, out / f.name)
        shutil.rmtree(done, ignore_errors=True)
    for fx, e in hits.items():
        shutil.rmtree(screen / fx, ignore_errors=True)
        shutil.copytree(e / "files", screen / fx)
        sources[fx] = {"source": "cache", "key": keys[fx], "captured": json.loads((e / "record.json").read_text()).get("time")}
        log(f"goldens {fx}: from the cache, key {keys[fx][:16]}")
    for fx in scene & set(sources):
        sources[fx]["method"] = "on_screen_scene"
    # An unstable fixture has no goldens, so the record does not list it: a later --skip-jewel run
    # then reports it as missing instead of reading frames that are not there.
    write_record(root, out, record or json.loads((hits[min(hits)] / "record.json").read_text()),
                 [fx for fx in fixtures if fx not in unstable], sources)
    if unstable:
        log(f"goldens: {len(unstable)} unstable, not stored: {', '.join(sorted(unstable))};"
            f" {len(misses) - len(unstable)} stable captures stored")
        return 1
    return status


def write_record(root, out, base, fixtures, sources):
    """OUT/jewel_screen/provenance.json for the goldens of every fixture, whether captured now or
    taken from the cache: the record of the capture (or of a cache entry, whose machine facts and
    versions are the same by its key), with the current oracle inputs, the headless files of every
    fixture in `consumed`, `goldens`, the source and key of each fixture's goldens, and the behaviour
    entries each fixture's observation check read."""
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
        # The behaviour entries each fixture's observation check read: the current ones, which a
        # capture now read and a cache entry's key holds (#210). --skip-jewel checks them on reuse.
        "observation_entries": {fx: provenance.observation_entries(root, fx) or [] for fx in fixtures},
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

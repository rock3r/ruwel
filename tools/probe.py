#!/usr/bin/env python3
"""Runs one scenario on the headless Jewel oracle and prints what it observed, one line per step (#370).

Usage: ./probe.sh <fixture> <scenario.json> [--vs-rune] [--emit FILE]

It runs the oracle's own entry point (`gradlew run`, jewel-oracle/Main.kt) on a scratch copy of the
scenario, for this one fixture. It builds no Rune, takes no goldens and compares no pixels.

Each line shows the step, the focus, the node under the pointer ("pointer", from the oracle's
`hovered`, for fixtures that track their controls) and the other observations of the fixture.

--vs-rune also runs the same scenario through Rune (the `scenarios_record_per_step_observations`
test, pointed at the scratch copy) and prints Rune's value under Jewel's for each field that differs.
The exit status is 1 when any step differs.

--emit FILE writes the scenario with Jewel's observation of each step as that step's "expect" object.
The oracle, the script converter and Rune ignore "expect", so the file is a valid scenario. The gate
still compares Rune with Jewel live; "expect" records what Jewel gave when the scenario was written.
"""
import argparse
import json
import os
import pathlib
import subprocess
import sys
import tempfile

ROOT = pathlib.Path(__file__).resolve().parent.parent
# Fields that the probe shows first, by their short names.
FIRST = (("focused", "focus"), ("hovered", "pointer"))
# Written by the oracle for every step, and not a fixture's own observation.
HIDDEN_WHEN_DEFAULT = {"window_active": True}


def describe(step):
    """The step as one short text: its op, then the key, name or point it aims at."""
    parts = [step.get("op", "?")]
    for field in ("key", "name"):
        if field in step:
            parts.append(str(step[field]))
    if "at" in step:
        parts.append("at=" + ",".join(str(v) for v in step["at"]))
    for field in ("button", "count", "ms", "state", "dx", "dy"):
        if field in step:
            parts.append(f"{field}={step[field]}")
    return " ".join(parts)


def show(v):
    if v is None:
        return "-"
    if isinstance(v, bool):
        return str(v).lower()
    return v if isinstance(v, str) else json.dumps(v)


def fields(obs):
    """(short name, value) pairs of one observation: focus and pointer first, then the others."""
    out = []
    for key, short in FIRST:
        if key in obs:
            out.append((short, obs[key]))
    for key, v in obs.items():
        if key in dict(FIRST) or HIDDEN_WHEN_DEFAULT.get(key, object()) == v:
            continue
        out.append((key, v))
    return out


def line(n, step, obs):
    return f"{n:>2} {describe(step):<34} | " + "  ".join(f"{k}={show(v)}" for k, v in fields(obs))


def diff_lines(jewel, rune):
    """One indented line per field where Rune differs from Jewel (an empty list when they are equal).
    As the comparator does, it judges the fields that Jewel observes: Rune may observe more."""
    out = []
    for key in jewel:
        a, b = jewel[key], rune.get(key, "<missing>")
        if a != b:
            short = dict(FIRST).get(key, key)
            out.append(f"     {short}: jewel={show(a)}  rune={show(b)}")
    return out


def java_home():
    if os.environ.get("JAVA_HOME"):
        return os.environ["JAVA_HOME"]
    homes = sorted(pathlib.Path.home().glob(".gradle/jdks/*/jdk-*/Contents/Home"))
    return str(homes[0]) if homes else None


def run_jewel(fixture, scenario_path, tmp):
    """Runs the oracle for [fixture] on a copy of the scenario; returns its observations."""
    scenarios = tmp / "scenarios"
    (scenarios / fixture).mkdir(parents=True)
    name = json.loads(scenario_path.read_text())["name"]
    (scenarios / fixture / f"{name}.json").write_text(scenario_path.read_text())
    env = dict(os.environ)
    home = java_home()
    if home:
        env["JAVA_HOME"] = home
    out = tmp / "jewel"
    cmd = ["./gradlew", "-q", "run", f"--args={out} {scenarios} {fixture}"]
    r = subprocess.run(cmd, cwd=ROOT / "jewel-oracle", env=env, capture_output=True, text=True)
    if r.returncode != 0:
        sys.stderr.write(r.stdout + r.stderr)
        raise SystemExit(f"the oracle failed (exit {r.returncode})")
    return name, json.loads((out / fixture / f"steps_{name}.json").read_text())


def run_rune(fixture, name, tmp):
    """Runs Rune's observation test on the scratch scenarios; returns its observations."""
    env = dict(os.environ, RUWEL_PROBE_SCENARIOS=str(tmp / "scenarios"), RUWEL_PROBE_OUT=str(tmp / "rune"))
    cmd = ["cargo", "test", "-q", "scenarios_record_per_step_observations"]
    r = subprocess.run(cmd, cwd=ROOT / "rune-intui", env=env, capture_output=True, text=True)
    if r.returncode != 0:
        sys.stderr.write(r.stdout + r.stderr)
        raise SystemExit(f"the Rune run failed (exit {r.returncode})")
    return json.loads((tmp / "rune" / fixture / f"steps_{name}.json").read_text())


def emit(scenario, jewel, path):
    out = dict(scenario)
    steps = []
    for step, obs in zip(scenario["steps"], jewel):
        s = {k: v for k, v in step.items() if k != "expect"}
        s["expect"] = obs
        steps.append(s)
    out["steps"] = steps
    pathlib.Path(path).write_text(json.dumps(out, indent=2) + "\n")


def main(argv):
    p = argparse.ArgumentParser(prog="probe.sh", description="Run one scenario on the headless Jewel oracle.")
    p.add_argument("fixture")
    p.add_argument("scenario", type=pathlib.Path)
    p.add_argument("--vs-rune", action="store_true", help="also run Rune and mark the differences")
    p.add_argument("--emit", metavar="FILE", help="write the scenario with Jewel's observations as \"expect\"")
    a = p.parse_args(argv)
    if not (ROOT / "scenarios" / a.fixture).is_dir():
        raise SystemExit(f"unknown fixture {a.fixture!r}: there is no scenarios/{a.fixture}/")
    if not a.scenario.is_file():
        raise SystemExit(f"no such scenario file: {a.scenario}")
    scenario = json.loads(a.scenario.read_text())
    steps = scenario["steps"]
    with tempfile.TemporaryDirectory(prefix="ruwel-probe-") as t:
        tmp = pathlib.Path(t)
        name, jewel = run_jewel(a.fixture, a.scenario, tmp)
        rune = run_rune(a.fixture, name, tmp) if a.vs_rune else None
    if len(jewel) != len(steps):
        raise SystemExit(f"the oracle returned {len(jewel)} observations for {len(steps)} steps")
    differs = 0
    for i, (step, obs) in enumerate(zip(steps, jewel), 1):
        d = diff_lines(obs, rune[i - 1]) if rune is not None else []
        differs += bool(d)
        print(("! " if d else "  ") + line(i, step, obs))
        for x in d:
            print(x)
    if rune is not None:
        print(f"{differs} of {len(steps)} steps differ between Jewel and Rune")
    if a.emit:
        emit(scenario, jewel, a.emit)
        print(f"wrote {a.emit}")
    return 1 if differs else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))

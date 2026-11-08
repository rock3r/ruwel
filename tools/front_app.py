"""Watches which app is in front during a parity run, so a run that takes the OS focus fails (issue #97).

People use the Mac while ./run_parity.sh runs. A default run must leave the frontmost app as it was.
run_parity.sh starts `watch` in the background at the start of the run, stops it at the end and runs
`check` on its log.

  python3 tools/front_app.py watch --log FILE --repo DIR [--harness-pid PID] [--interval SECONDS]
      Writes one JSON line per sample of the frontmost app until it gets SIGTERM or SIGINT. A sample
      is the run's own when the app is a process of the run (see is_ours): a descendant of PID
      (run_parity.sh), or a program the run starts, wherever it runs from. A person's own app is
      never the run's, even when its command line names DIR (an IDE opened on the checkout).
  python3 tools/front_app.py check --log FILE [--report-only]
      Prints the frontmost app at the start, each change, and at the end. Fails (exit 1) when an app
      of the run was in front. With --report-only (./run_parity.sh --focus-tests, which changes the
      focus on purpose) it only reports.
  python3 tools/front_app.py now
      Prints the frontmost app.

It reads the frontmost app with `lsappinfo`, so it works only on macOS. Elsewhere `watch` records
that it cannot tell, and `check` passes.
"""

import argparse
import json
import re
import shutil
import signal
import subprocess
import sys
import time

# Main classes of the oracle's processes. Gradle's daemon starts them, so they do not descend from
# run_parity.sh, but their command lines name these classes.
OUR_CLASSES = ("ring.OnScreenOracleKt", "ring.FocusHelperKt", "ring.IntruderKt", "ring.RingOnScreenKt", "oracle.MainKt")
# Programs the run starts, by the place they run from inside the repository: the oracle's classes
# (on the class path of the oracle JVMs and of Gradle's test JVM for onScreenTest) and the Rune
# binaries. A path to the repository alone is not enough: an IDE opened on it names it too.
OUR_PATHS = ("jewel-oracle/build/", "rune-intui/target/")


def parse_info(text):
    """The app name and pid in the output of `lsappinfo info <ASN>`, or (None, None)."""
    name = re.search(r'^\s*"(.*)"\s+ASN:', text, re.M)
    pid = re.search(r"\bpid\s*=\s*(\d+)", text)
    return (name.group(1) if name else None), (int(pid.group(1)) if pid else None)


def is_ours(command, repo, ancestors=(), harness_pid=None):
    """Whether a process belongs to the parity run in the repository `repo`: it descends from the
    harness (`harness_pid` is among its `ancestors`), runs one of the oracle's main classes, or runs
    a program from the run's build outputs in `repo`."""
    if harness_pid is not None and harness_pid in ancestors:
        return True
    if not command:
        return False
    if any(c in command for c in OUR_CLASSES):
        return True
    root = str(repo).rstrip("/") + "/" if repo else None
    return bool(root) and any(root + p in command for p in OUR_PATHS)


def _run(args):
    return subprocess.run(args, capture_output=True, text=True, timeout=5).stdout


def front_app():
    """(name, pid) of the frontmost app, or (None, None) when there is none."""
    asn = _run(["lsappinfo", "front"]).strip()
    if not asn.startswith("ASN:"):
        return None, None
    return parse_info(_run(["lsappinfo", "info", asn]))


def command_of(pid):
    if pid is None:
        return ""
    try:
        return _run(["ps", "-o", "command=", "-p", str(pid)]).strip()
    except (OSError, subprocess.SubprocessError) as e:
        # Some sandboxes do not allow ps. The sample still records the front app.
        return f"(command line unreadable: {e})"


def ancestors_of(pid, limit=64):
    """The parent, grandparent and so on of `pid`, up to launchd. Empty when ps cannot tell."""
    out = []
    while pid and pid > 1 and len(out) < limit:
        try:
            ppid = int(_run(["ps", "-o", "ppid=", "-p", str(pid)]).strip() or 0)
        except (OSError, subprocess.SubprocessError, ValueError):
            break
        if ppid <= 0:
            break
        out.append(ppid)
        pid = ppid
    return out


def sample(repo, harness_pid=None, now=time.time, front=front_app, command=command_of, ancestors=ancestors_of):
    name, pid = front()
    cmd = command(pid)
    ours = is_ours(cmd, repo, ancestors(pid) if pid and harness_pid else (), harness_pid)
    return {"t": round(now(), 3), "name": name, "pid": pid, "ours": bool(ours), "command": cmd[:300]}


def watch(log, repo, interval, harness_pid=None):
    stop = []
    signal.signal(signal.SIGTERM, lambda *_: stop.append(1))
    signal.signal(signal.SIGINT, lambda *_: stop.append(1))
    with open(log, "w") as out:
        if sys.platform != "darwin" or not shutil.which("lsappinfo"):
            out.write(json.dumps({"unavailable": "lsappinfo is not available here (not macOS)"}) + "\n")
            return 0
        last = None
        while True:
            try:
                s = sample(repo, harness_pid)
            except (OSError, subprocess.SubprocessError) as e:
                s = {"t": round(time.time(), 3), "error": str(e)}
            # One line per change, and always the last sample, so the log stays small.
            key = (s.get("name"), s.get("pid"))
            if key != last or stop:
                out.write(json.dumps(s) + "\n"); out.flush()
                last = key
            if stop:
                return 0
            time.sleep(interval)


def label(s):
    return f'{s.get("name") or "no app"} (pid {s.get("pid")})'


def verdict(samples, report_only=False):
    """(exit code, report lines) for the samples of one run."""
    if samples and "unavailable" in samples[0]:
        return 0, [f'front app check: skipped, {samples[0]["unavailable"]}']
    errors = [s["error"] for s in samples if "error" in s]
    samples = [s for s in samples if "error" not in s]
    if not samples:
        lines = ["front app check: no sample of the frontmost app was taken, so the run could not check it"
                 + (f' ({errors[0]})' if errors else "")]
        if report_only:
            return 0, lines
        return 1, ["FAIL: " + lines[0]]
    start, end = samples[0], samples[-1]
    lines = [f"front app at the start: {label(start)}"]
    t0 = start["t"]
    for prev, s in zip(samples, samples[1:]):
        if (prev["name"], prev["pid"]) == (s["name"], s["pid"]):
            continue
        lines.append(f'front app at +{s["t"] - t0:.1f} s: {label(s)}{"  <- an app of this run" if s["ours"] and s["pid"] != start["pid"] else ""}')
    lines.append(f"front app at the end: {label(end)}")
    # The app that was in front at the start is the person's own, even if its command line names the
    # repository (an IDE opened on it, for example).
    taken = [s for s in samples if s["ours"] and s["pid"] != start["pid"]]
    if taken and not report_only:
        first = taken[0]
        lines.append(f'FAIL: the run took the OS focus. {label(first)} was the frontmost app '
                     f'{first["t"] - t0:.1f} s after the start: {first["command"][:160]}')
        lines.append("A default run must leave the frontmost app unchanged (issue #97). Runs that change the "
                     "focus on purpose need ./run_parity.sh --focus-tests.")
        return 1, lines
    if (end["name"], end["pid"]) != (start["name"], start["pid"]) and not taken:
        lines.append("note: the frontmost app changed, but never to an app of this run, so a person switched apps")
    if not report_only:
        lines.append("front app check: passed, no app of this run came to the front")
    return 0, lines


def read_log(path):
    with open(path) as f:
        return [json.loads(line) for line in f if line.strip()]


def main(argv=None):
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    sub = p.add_subparsers(dest="cmd", required=True)
    w = sub.add_parser("watch")
    w.add_argument("--log", required=True)
    w.add_argument("--repo", required=True)
    w.add_argument("--harness-pid", type=int, help="run_parity.sh's pid: its descendants are the run's")
    w.add_argument("--interval", type=float, default=0.25)
    c = sub.add_parser("check")
    c.add_argument("--log", required=True)
    c.add_argument("--report-only", action="store_true")
    sub.add_parser("now")
    a = p.parse_args(argv)
    if a.cmd == "watch":
        return watch(a.log, a.repo, a.interval, a.harness_pid)
    if a.cmd == "now":
        print(label(dict(zip(("name", "pid"), front_app()))))
        return 0
    try:
        samples = read_log(a.log)
    except FileNotFoundError:
        samples = []
    code, lines = verdict(samples, a.report_only)
    for line in lines:
        print(line, file=sys.stderr if code else sys.stdout)
    return code


if __name__ == "__main__":
    sys.exit(main())

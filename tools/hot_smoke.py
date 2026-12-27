#!/usr/bin/env python3
"""End-to-end check of ./hot.sh: a body edit patches with the state kept, and an edit that cannot
patch restarts the showcase with the new code.

Opt-in, because it needs Dioxus CLI (hot.sh fetches it) and a few minutes for a cold build. The
nightly macOS job runs it. It renders headless (--snap-on-patch), so it opens no window.

  python3 tools/hot_smoke.py [--log FILE (default out/hot-smoke.log)] [--timeout SECONDS]

The script edits rune-intui/showcase/src/showcase/mod.rs in place, because rune-dev watches the checkout,
and always writes the original bytes back before it exits. Exit code 0 means every check passed.
"""
import argparse
import json
import os
import pathlib
import re
import signal
import subprocess
import sys
import tempfile
import time

REPO = pathlib.Path(__file__).resolve().parent.parent
SHOWCASE = REPO / "rune-intui/showcase/src/showcase/mod.rs"
PIXELS = re.compile(r"rune-hot-pixels (\{.*\})")

# A free-function body edit: patches in place.
BODY_OLD, BODY_NEW = 'times("Clicked", s.clicks)', 'times("Hot smoke clicked", s.clicks)'
# An impl method body (Default for App): the guard rejects it, so hot.sh must restart. The anchor
# stops before the list of checkbox states, which grows with the showcase.
IMPL_OLD, IMPL_NEW = "clicks: 0, checks: [", "clicks: 5, checks: ["


class Failed(Exception):
    pass


class Session:
    """./hot.sh running headless, with its output in a log file."""

    def __init__(self, work, log, timeout):
        self.work, self.log_path, self.timeout = work, log, timeout
        self.png, self.control = work / "hot.png", work / "control.json"
        self.request = 0
        self.control.write_text('{"id":0}')
        self.log = open(log, "w")
        # A session of its own, so stop() reaches hot.sh, rune-dev, dx and the app and nothing else.
        self.process = subprocess.Popen(
            [str(REPO / "hot.sh"), "--snap-on-patch", str(self.png), "--hot-control", str(self.control)],
            cwd=REPO, stdout=self.log, stderr=subprocess.STDOUT, start_new_session=True)

    def frames(self):
        """Every rune-hot-pixels record printed so far."""
        text = pathlib.Path(self.log_path).read_text(errors="replace")
        return [json.loads(m.group(1)) for m in PIXELS.finditer(text)]

    def wait(self, what, done, timeout=None):
        """Waits until `done(frames)` returns a frame; fails after the timeout."""
        deadline = time.monotonic() + (timeout or self.timeout)
        while time.monotonic() < deadline:
            if self.process.poll() is not None:
                raise Failed(f"hot.sh exited ({self.process.returncode}) while waiting for {what}")
            frame = done(self.frames())
            if frame:
                return frame
            time.sleep(0.1)
        raise Failed(f"timed out after {timeout or self.timeout} s waiting for {what}")

    def send(self, command):
        """Writes one control request and waits for the frame that answers it."""
        self.request += 1
        command = dict(command, id=self.request)
        tmp = self.control.with_suffix(".tmp")
        tmp.write_text(json.dumps(command))
        tmp.replace(self.control)
        return self.wait(f"request {command}", lambda fs: next((f for f in fs if f.get("request") == self.request), None), 30)

    def texts(self):
        tree = json.loads(self.png.with_suffix(".json").read_text())
        return [e["text"] for e in tree["elements"] if e.get("text")]

    def stop(self):
        if self.process.poll() is None:
            os.killpg(self.process.pid, signal.SIGINT)
            try:
                self.process.wait(timeout=30)
            except subprocess.TimeoutExpired:
                os.killpg(self.process.pid, signal.SIGKILL)
                self.process.wait()
        self.log.close()


def replace(text, old, new):
    if text.count(old) != 1:
        raise Failed(f"expected one {old!r} in {SHOWCASE.name}; update tools/hot_smoke.py")
    return text.replace(old, new)


def check(condition, message):
    if not condition:
        raise Failed(message)
    print("ok:", message, flush=True)


def smoke(session, original):
    first = session.wait("the first frame (this includes the build)", lambda fs: fs[-1] if fs else None)
    pid, state = first["pid"], first["state"]
    for _ in range(3):
        session.send({"tap": "ok"})
    # The last request stays in the control file, and a restarted showcase reads it again: leave
    # one that changes nothing.
    session.send({"step": 0.0})
    check("Clicked 3 times" in session.texts(), "three taps on OK read 'Clicked 3 times'")

    generation = session.frames()[-1]["generation"]
    started = time.monotonic()
    SHOWCASE.write_text(replace(original, BODY_OLD, BODY_NEW))
    patched = session.wait("the body edit to patch", lambda fs: next((f for f in fs if f["generation"] > generation), None), 120)
    took = time.monotonic() - started
    check(patched["pid"] == pid and patched["state"] == state,
          f"the body edit patched the same process and state ({took:.1f} s)")
    check("Hot smoke clicked 3 times" in session.texts(), "the patched caption kept the click count")

    started = time.monotonic()
    SHOWCASE.write_text(replace(replace(original, BODY_OLD, BODY_NEW), IMPL_OLD, IMPL_NEW))
    restarted = session.wait("a restart after the impl edit", lambda fs: next((f for f in fs if f["pid"] != pid), None))
    took = time.monotonic() - started
    print(f"ok: the impl edit restarted the showcase (pid {pid} -> {restarted['pid']}, {took:.1f} s)", flush=True)
    check("Hot smoke clicked 5 times" in session.texts(), "the restarted showcase runs the new impl Default")


def main(argv):
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--log", default=str(REPO / "out/hot-smoke.log"), help="hot.sh's output (default: out/hot-smoke.log)")
    parser.add_argument("--timeout", type=float, default=900, help="seconds to wait for a build")
    opts = parser.parse_args(argv)
    original = SHOWCASE.read_text()
    for old in (BODY_OLD, IMPL_OLD):
        replace(original, old, old)
    with tempfile.TemporaryDirectory(prefix="hot-smoke-") as tmp:
        work = pathlib.Path(tmp)
        log = pathlib.Path(opts.log).resolve()
        log.parent.mkdir(parents=True, exist_ok=True)
        session = Session(work, log, opts.timeout)
        try:
            smoke(session, original)
        except Failed as failure:
            print(f"FAIL: {failure}. hot.sh's output: {log}", file=sys.stderr)
            return 1
        finally:
            session.stop()
            SHOWCASE.write_text(original)
    print("hot reload smoke test passed")
    return 0


if __name__ == "__main__":
    signal.signal(signal.SIGTERM, lambda *_: sys.exit(143))
    sys.exit(main(sys.argv[1:]))

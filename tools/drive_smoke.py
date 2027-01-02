#!/usr/bin/env python3
"""Drives the real showcase through ruwel-drive, as the MCP client of an agent does, and checks what each tool does.

    (cd rune-intui && cargo build --bin showcase --bin ruwel-drive) && python3 tools/drive_smoke.py

It opens windows of the showcase, so it needs a display. It takes about 10 seconds. See docs/automation.md.
"""
import base64, json, os, re, struct, subprocess, sys, tempfile, time
from pathlib import Path

BIN = Path(__file__).resolve().parent.parent / "rune-intui/target/debug"


class Session:
    def __init__(self, *flags):
        self.state = tempfile.TemporaryDirectory()
        # Where the showcase keeps its logs and its starts, on macOS, Windows and Linux.
        env = os.environ | dict.fromkeys(["HOME", "LOCALAPPDATA", "XDG_STATE_HOME"], self.state.name)
        self.number = 0
        self.process = subprocess.Popen([BIN / "ruwel-drive", *flags, BIN / "showcase"], env=env, stdin=subprocess.PIPE,
                                        stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, text=True)
        self.ask("initialize", protocolVersion="2025-06-18")
        self.tools = [tool["name"] for tool in self.ask("tools/list")["tools"]]

    def ask(self, method, **params):
        self.number += 1
        self.process.stdin.write(json.dumps({"jsonrpc": "2.0", "id": self.number, "method": method, "params": params}) + "\n")
        self.process.stdin.flush()
        answer = json.loads(self.process.stdout.readline())
        assert answer["id"] == self.number, answer
        return answer["result"]

    def refused(self, tool, **arguments):
        return self.ask("tools/call", name=tool, arguments=arguments)["isError"]

    def call(self, tool, **arguments):
        result = self.ask("tools/call", name=tool, arguments=arguments)
        assert not result["isError"], (tool, arguments, result)
        return result["content"][0]

    def look(self):
        return self.call("look")["text"]

    def until(self, what, seconds=5):
        """Looks until the text matches, because the app draws in its own time."""
        end = time.time() + seconds
        while not (found := re.search(what, text := self.look())):
            assert time.time() < end, f"{what!r} is not in:\n" + "\n".join(line for line in text.splitlines() if "nav" not in line)
            time.sleep(0.05)
        return found

    def place(self, line):
        x, y, width, height = map(int, self.until(line + r".*\[(-?\d+) (-?\d+) (\d+) (\d+)\]").groups()[-4:])
        return {"x": x + width / 2, "y": y + height / 2}

    def page(self, key):
        """Opens a page with `press`. It fails when the app draws between the two calls, so this can take a few tries."""
        for _ in range(50):
            self.look()
            if not self.refused("press", key=key): break
            time.sleep(0.05)
        self.until(rf'key="{key}" states=selected')

    def end(self):
        self.process.stdin.close()
        self.process.wait(10)
        # The showcase starts in safe mode after three starts that failed, so the end of a session must not look like one.
        assert (starts := next(Path(self.state.name).rglob("starts")).read_text()) == "failed 0\n", starts
        self.state.cleanup()


def look_only():
    session = Session()
    assert "driven by a program" in session.until(r'window ".*"').group(), "the sign is in the title"
    assert session.tools == ["windows", "look", "wait", "quick_accessibility_check", "picture"], session.tools
    assert session.refused("click", x=90, y=93) and session.refused("press", key="nav1")
    session.until(r'key="nav0" states=selected')
    left_out = ("focus-role-mismatch", "small-target", "duplicate-sibling-name")
    problems = json.loads(session.call("quick_accessibility_check")["text"])
    assert not [p for p in problems if p["rule"] in left_out], problems
    picture = base64.b64decode(session.call("picture")["data"])
    width, height = struct.unpack(">II", picture[16:24])
    assert picture[:4] == b"\x89PNG" and width >= 720 and height >= 420, (width, height)
    session.end()


def use():
    session = Session("--use")
    session.page("nav2")
    session.look()
    session.call("click", **session.place('radio-button "Medium"'))
    session.until(r'radio-button "Medium".*states=(focused,)?checked')
    session.look()
    session.call("press_key", key="Tab")
    assert session.refused("press", key="nav3"), "the window changed after the last look"
    session.call("click", **session.place('radio-button "Large"'))
    session.until(r'radio-button "Large".*states=(focused,)?checked')

    session.page("nav5")
    field = session.place('text-input "Your name"')
    session.call("click", **field)
    session.call("type_text", text="Buy bread")
    session.until('text-input "Your name" value="Buy bread"')
    # The session has its own clipboard, and what is in it at the start is empty.
    session.call("press_key", key="v", modifiers=["cmd"])
    session.call("press_key", key="Backspace")
    session.until('text-input "Your name" value="Buy brea"')
    session.call("press_key", key="a", modifiers=["cmd"])
    session.call("press_key", key="x", modifiers=["cmd"])
    session.until('text-input "Your name" value=""')
    session.call("press_key", key="v", modifiers=["cmd"])
    session.until('text-input "Your name" value="Buy brea"')
    session.call("click", **field, kind="double-click")
    session.call("type_text", text="Bake")
    session.until('text-input "Your name" value="(Bake brea|Buy Bake)"')

    # A tab that the scroll leaves in the window: one out of it has no place.
    row = r'key="nav8".*\[8 (\d+) '
    before = int(session.until(row).group(1))
    session.call("scroll", x=90, y=200, dy=120)
    end = time.time() + 5
    while (now := int(session.until(row).group(1))) == before: assert time.time() < end, "the list of pages did not scroll"
    assert now < before, "a positive dy goes down"

    session.page("nav4")
    slider = session.place("slider")
    before = session.until("slider.*").group()
    session.call("drag", **slider, dx=40, dy=0)
    end = time.time() + 5
    while session.until("slider.*").group() == before: assert time.time() < end, "the slider did not move"
    for tool in ("quit", "record.start", "input"): assert session.refused(tool)
    session.end()


def profile():
    """The profiler gets the frames of a real window, which no test without one has (#418)."""
    session = Session("--use")
    session.page("nav47")
    session.look()
    session.call("press", key="profiler.record")
    session.until("Recording\\.")
    session.call("press", key="pf_work")
    session.until('key="pf_work" states=disabled')
    session.until('key="pf_work" (?!states=disabled)', 10)
    session.call("press", key="profiler.record")
    frames = int(session.until(r"(\d+) frames in ").group(1))
    # The dots move for three seconds. A slow computer draws fewer frames, but always some.
    assert frames > 20, frames
    session.call("press", key="profiler.slowest")
    session.until(r"Slowest views in this frame")
    said = session.until(r"Frame \d+ of \d+[^\"]*").group()
    print(f"  {frames} frames, {said}")
    session.end()


for check in (look_only, use, profile):
    start = time.time()
    check()
    print(f"{check.__name__}: ok, {time.time() - start:.1f} s")

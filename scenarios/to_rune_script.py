"""Turns a shared scenario into a Rune headless script: one step every 0.4 s on the virtual
clock, and a mark 0.3 s after each step that has a `snap`, for `--snap ... --at mark:NAME`.

Held keys (#116): `key_down` sends the key without releasing it, `key_repeat` sends `count` auto-
repeats of a held key (Rune's `repeat` flag), and `key_up` releases it. Rune repeats a held key only
when the script says so, as the Jewel oracle does (jewel-oracle/src/main/kotlin/HeldKeys.kt). The
held-key steps are checked before converting, with the same rules as the oracle's `checkHeldKeys`.

Clicks (#212): a `click` or `double_click` starts CLICK_GAP s after the previous click's last tap at
the earliest, more than Jewel's 500 ms double-click delay, so two click steps never make a double
click. A `double_click` taps twice, DOUBLE_CLICK_GAP s apart (the oracle's ClickSpacing.kt).

Clock steps (#168, #282, jewel-oracle Clock.kt): a scenario with a clock step is a clocked or timed
fixture's, and its times are the sum of its steps: a clock step's own ms, and two 16 ms frames for
any other step, which takes only the steps in TIMED_OPS. See timed_events."""
import json, math, sys

# One wheel notch scrolls 10 pt, as Compose scrolls a notch on macOS (jewel-oracle Wheel.kt). Rune's
# positive delta moves the content down and right, so a notch toward the end is -10.
WHEEL_NOTCH_PT = 10

CLICK_GAP = 0.6
DOUBLE_CLICK_GAP = 0.1

# A timed fixture's steps besides clock steps (the oracle's TIMED_OPS): each takes two 16 ms frames,
# with its input one frame in (TIMED_INPUT_MS and TIMED_STEP_MS in the oracle's Clock.kt).
TIMED_OPS = ("move", "down", "up", "click", "window")
FRAME_MS = 16
TIMED_INPUT_MS = FRAME_MS
TIMED_STEP_MS = 2 * FRAME_MS
# Where a timed step's input goes in Rune's script: Compose's test input arrives TIMED_INPUT_MS into
# the step and the next frame handles and draws it, while Rune's script applies an event in the frame
# at its own time, before drawing it. So the event goes on that next frame, the step's end: both
# sides handle the input in the same frame and first draw it there (#667).
RUNE_INPUT_MS = TIMED_INPUT_MS + FRAME_MS

def wheel_deltas(st):
    """The Rune deltas (dx, dy) of a wheel step, with the oracle's rules: one axis, not zero."""
    dx, dy = st.get("dx", 0), st.get("dy", 0)
    if dx == 0 and dy == 0: raise ValueError('a wheel step needs a non-zero "dx" or "dy"')
    if dx != 0 and dy != 0: raise ValueError('a wheel step scrolls one axis: give "dx" or "dy", not both')
    return -WHEEL_NOTCH_PT * dx, -WHEEL_NOTCH_PT * dy

# The scenario key names and Rune's script names for them. A letter, "A" to "Z", types its lower-case
# character, which Rune's script turns into a shortcut while the step holds cmd (#239).
KEYS = {"Tab": "Tab", "Enter": "Enter", "Space": " ", "Left": "Left", "Right": "Right",
        "Up": "Up", "Down": "Down", "Home": "Home", "End": "End", "PageUp": "PageUp", "PageDown": "PageDown",
        "Escape": "Escape", "Backspace": "Backspace",
        "A": "a", "B": "b", "C": "c", "D": "d", "E": "e", "F": "f", "G": "g", "H": "h", "I": "i", "J": "j", "K": "k", "L": "l", "M": "m",
        "N": "n", "O": "o", "P": "p", "Q": "q", "R": "r", "S": "s", "T": "t", "U": "u", "V": "v", "W": "w", "X": "x", "Y": "y", "Z": "z"}

def key_name(name, flags):
    """Rune's script name for a key step: a letter's capital while Shift is held without cmd or ctrl,
    as the oracles' letterChar types it (#239); otherwise the name in KEYS."""
    if len(name) == 1 and "A" <= name <= "Z" and flags.get("shift") and not (flags.get("cmd") or flags.get("ctrl")):
        return name
    return KEYS[name]

def check_held_buttons(steps):
    """Raises ValueError for an up that lets go of another button than its down holds, as the
    oracle's checkHeldButtons does."""
    held = None
    for i, st in enumerate(steps):
        op = st.get("op")
        if op == "down": held = click_button(st).get("button", "primary")
        if op == "up":
            b = click_button(st).get("button", "primary")
            if held is not None and held != b:
                raise ValueError(f"step {i + 1} (up): it lets go of the {b} button, but {held} is down")
            held = None

def check_held_keys(steps):
    """Raises ValueError for a held-key step that does not fit: a key_down of a key already down, a
    key_repeat (count at least 1) or key_up of a key that is not down, a key tap of a held key, or a
    key still down at the end."""
    down = set()
    for i, st in enumerate(steps):
        op, name = st.get("op"), st.get("name")
        at = f"step {i + 1} ({op} {name or ''})"
        if op == "key" and name in down:
            raise ValueError(f"{at}: {name} is held down; release it with key_up first")
        if op == "key_down":
            if name in down: raise ValueError(f"{at}: {name} is already down")
            down.add(name)
        if op == "key_repeat":
            if name not in down: raise ValueError(f"{at}: {name} is not down; a key_repeat needs a key_down before it")
            if len(down) > 1: raise ValueError(f"{at}: {', '.join(sorted(down))} are down; a key repeats only while it is the only key held")
            if "count" not in st: raise ValueError(f"{at}: a key_repeat needs a \"count\"")
            if st["count"] < 1: raise ValueError(f"{at}: the count must be at least 1, not {st['count']}")
        if op == "key_up":
            if name not in down: raise ValueError(f"{at}: {name} is not down; a key_up needs a key_down before it")
            down.remove(name)
    if down:
        raise ValueError(f"the scenario ends with {', '.join(sorted(down))} still down; end each held key with key_up")

def click_button(st, mac=sys.platform == "darwin"):
    """The button field of a click step, for Rune's script: none for the primary button. On macOS
    (`mac`) a primary click with "ctrl" in its "mods" is a secondary one, as Compose's window and
    Rune's make it on screen (#483), so both runners press it so."""
    button = st.get("button")
    if button is None and mac and st["op"] == "click" and "ctrl" in (st.get("mods") or []):
        return {"button": "secondary"}
    if button is None or button == "primary":
        return {}
    if st["op"] not in ("click", "down", "up"):
        raise SystemExit(f"only a click, down or up step takes a \"button\", not a {st['op']} step")
    if button not in ("secondary", "middle"):
        raise SystemExit(f"unknown button {button!r}: a step takes \"primary\", \"secondary\" or \"middle\"")
    return {"button": button}


# The modifier names of a step (the oracle's stepMods), as Rune's script flags. The oracle runs on
# macOS: "meta" is ⌘, which Rune's script calls "cmd".
RUNE_MOD = {"shift": "shift", "ctrl": "ctrl", "meta": "cmd", "alt": "alt"}


def step_mods(st):
    """The step's "mods" as Rune's names; none for a step without them. Only click and key take them."""
    names = st.get("mods")
    if names is None:
        return []
    if st["op"] not in ("click", "key"):
        raise SystemExit(f"only a click or a key step takes \"mods\", not a {st['op']} step")
    for n in names:
        if n not in RUNE_MOD:
            raise SystemExit(f"unknown modifier {n!r}: use shift, ctrl, meta or alt")
    return [RUNE_MOD[n] for n in names]


def timed_events(steps):
    """The script of a clocked or timed fixture's scenario (#168, #282, jewel-oracle Clock.kt), on
    the clock the oracle keeps paused. Each step starts at the sum of the steps before it: a clock
    step's own ms, which must be whole 16 ms frames, 0 or more, and two frames for any other step,
    whose input Compose's mouse input delivers one frame after its start, and the second frame
    handles and shows it. Rune's script applies an event in the frame at its time, so the event
    goes on that second frame (RUNE_INPUT_MS), and a snap's mark sits there too, after it, at the
    step's end. Rune runs such a fixture
    at 62.5 frames a second, one frame every 16 ms as Compose's test clock, so each time lands on a
    frame. A clocked fixture's scenario has only clock steps (the oracle and rune-intui check
    that). The other steps are those in TIMED_OPS, whose input takes no time of its own: a click is
    a primary one with no modifiers, CLICK_GAP s or more after the last one."""
    ev, ms, last_click = [], 0, None
    for i, st in enumerate(steps):
        op = st.get("op")
        at = f"step {i + 1} ({op})"
        t = round((ms + RUNE_INPUT_MS) / 1000, 3)
        where = {"key": st["key"]} if "key" in st else ({"x": st["at"][0], "y": st["at"][1]} if "at" in st else {})
        if op == "clock":
            n = st.get("ms")
            if not isinstance(n, int) or isinstance(n, bool):
                raise ValueError(f'{at}: a clock step needs a whole number of ms in "ms"')
            if n < 0: raise ValueError(f'{at}: a clock step can\'t move the clock back: "ms" is {n}')
            if n % FRAME_MS: raise ValueError(f'{at}: a clock step moves the clock whole frames of {FRAME_MS} ms: "ms" is {n}')
            ms += n
        elif op in TIMED_OPS:
            if op in ("click", "down", "up") and click_button(st):
                raise ValueError(f"{at}: a timed fixture's {op} is a primary one")
            if op == "click":
                if step_mods(st):
                    raise ValueError(f"{at}: a timed fixture's click is a primary one and holds no modifiers")
                if last_click is not None and ms - last_click < CLICK_GAP * 1000:
                    raise ValueError(f"{at}: a click {ms - last_click} ms after the last one; put a clock step between them, so they are {round(CLICK_GAP * 1000)} ms apart")
                last_click = ms
                # Released at once, as Compose's test click is: Rune's tap holds the button 80 ms by
                # default, which would still hold it at the next step.
                ev.append({"t": t, "type": "tap", **where, "hold": 0})
            elif op == "move": ev.append({"t": t, "type": "move", **where})
            # The pointer moves there and the button goes down or up in the same frame, as Compose's
            # test input sends them at once.
            elif op in ("down", "up"): ev += [{"t": t, "type": "move", **where}, {"t": t, "type": op, **where}]
            elif op == "window": ev.append({"t": t, "focus": {"active": True, "inactive": False}[st["state"]]})
            ms += TIMED_STEP_MS
        else:
            raise ValueError(f"{at}: a timed fixture's scenario takes clock steps and {', '.join(TIMED_OPS)} steps only; this one takes time of its own")
        if "snap" in st: ev.append({"t": round(ms / 1000, 3), "type": "mark", "name": st["snap"]})
    return ev

def convert(sc):
    steps = sc["steps"]
    if any(st.get("op") == "clock" for st in steps):
        return {"events": timed_events(steps)}
    check_held_keys(steps)
    check_held_buttons(steps)
    ev = []
    # Each step starts 0.4 s after the previous one, or 0.1 s after the previous step's last event
    # (its snap included) when that is later, as after a long key_repeat: Jewel's runners finish a
    # step's repeats before they capture it or go on. Ordinary steps stay 0.4 s apart.
    t, last, last_click = 0.0, 0.0, None
    for st in sc["steps"]:
        t = round(max(t + 0.4, last + 0.1), 3)
        # Rounded up to the 0.1 s grid the other steps keep, a whole number of 60 Hz frames, so a
        # click's hold, tap and release (0.01 s apart) still land in three frames: off the grid, a
        # tap and the release of its modifiers can share a frame, and the tap reads no modifier.
        if st["op"] in ("click", "double_click") and last_click is not None:
            t = round(max(t, math.ceil(round((last_click + CLICK_GAP) * 10, 6)) / 10), 3)
        where = {"key": st["key"]} if "key" in st else ({"x": st["at"][0], "y": st["at"][1]} if "at" in st else {})
        op = st["op"]
        before = len(ev)
        click_button(st)
        step_mods(st)
        if op == "move": ev.append({"t": t, "type": "move", **where})
        elif op == "down": ev += [{"t": t, "type": "move", **where}, {"t": t + 0.01, "type": "down", **where, **click_button(st)}]
        elif op == "up": ev += [{"t": t, "type": "move", **where}, {"t": t + 0.01, "type": "up", **where, **click_button(st)}]
        # A click, down or up takes "button": "secondary" or "middle" (the oracle's clickButton); Rune's
        # script names them the same.
        # A click holds its modifiers around the tap, as the window reports them: Rune reads them in
        # the press handler (Tx::mods). They let go straight after, so nothing stays held.
        elif op == "click":
            mods = step_mods(st)
            if mods: ev.append({"t": t, "hold": "+".join(mods)})
            ev.append({"t": round(t + 0.01, 3) if mods else t, "type": "tap", **where, **click_button(st)})
            if mods: ev.append({"t": round(t + 0.02, 3), "hold": ""})
            last_click = max(e["t"] for e in ev[before:] if e.get("type") == "tap")
        elif op == "double_click":
            ev += [{"t": t, "type": "tap", **where}, {"t": round(t + DOUBLE_CLICK_GAP, 3), "type": "tap", **where}]
            last_click = round(t + DOUBLE_CLICK_GAP, 3)
        # A notched wheel: line steps, not a trackpad's precise deltas.
        elif op == "wheel":
            dx, dy = wheel_deltas(st)
            ev += [{"t": t, "type": "move", **where}, {"t": t + 0.01, "type": "wheel", **where, "dx": dx, "dy": dy, "precise": False}]
        # A tap goes down and comes up, as Compose's `pressKey` does.
        elif op == "key":
            flags = {m: True for m in step_mods(st)}
            name = key_name(st["name"], flags)
            ev += [{"t": t, "type": "key", "name": name, **flags}, {"t": round(t + 0.01, 3), "type": "key-up", "name": name, **flags}]
        elif op == "key_down": ev.append({"t": t, "type": "key", "name": KEYS[st["name"]]})
        elif op == "key_repeat":
            ev += [{"t": round(t + 0.01 * j, 3), "type": "key", "name": KEYS[st["name"]], "repeat": True} for j in range(st["count"])]
        elif op == "key_up": ev.append({"t": t, "type": "key-up", "name": KEYS[st["name"]]})
        # Another window takes focus ("inactive") or gives it back ("active").
        elif op == "window": ev.append({"t": t, "focus": {"active": True, "inactive": False}[st["state"]]})
        else: raise SystemExit(f"unknown op {op}")
        last = max(e.get("t", t) for e in ev[before:])
        if "snap" in st:
            # 0.3 s after the step, or just after its last event when that is later.
            last = round(max(t + 0.3, last + 0.05), 3)
            ev.append({"t": last, "type": "mark", "name": st["snap"]})
    return {"events": ev}

if __name__ == "__main__":
    sc = json.load(open(sys.argv[1]))
    json.dump(convert(sc), open(sys.argv[2], "w"), indent=1)
    print(" ".join(s["snap"] for s in sc["steps"] if "snap" in s))

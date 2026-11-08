"""Turns a shared scenario into a Rune headless script: one step every 0.4 s on the virtual
clock, and a mark 0.3 s after each step that has a `snap`, for `--snap ... --at mark:NAME`."""
import json, sys

KEYS = {"Tab": "Tab", "Enter": "Enter", "Space": " "}

def convert(sc):
    ev = []
    for i, st in enumerate(sc["steps"]):
        t = round(0.4 * (i + 1), 3)
        where = {"key": st["key"]} if "key" in st else ({"x": st["at"][0], "y": st["at"][1]} if "at" in st else {})
        op = st["op"]
        if op == "move": ev.append({"t": t, "type": "move", **where})
        elif op == "down": ev += [{"t": t, "type": "move", **where}, {"t": t + 0.01, "type": "down", **where}]
        elif op == "up": ev += [{"t": t, "type": "move", **where}, {"t": t + 0.01, "type": "up", **where}]
        elif op == "click": ev.append({"t": t, "type": "tap", **where})
        elif op == "key": ev.append({"t": t, "type": "key", "name": KEYS[st["name"]]})
        # Another window takes focus ("inactive") or gives it back ("active").
        elif op == "window": ev.append({"t": t, "focus": {"active": True, "inactive": False}[st["state"]]})
        else: raise SystemExit(f"unknown op {op}")
        if "snap" in st: ev.append({"t": round(t + 0.3, 3), "type": "mark", "name": st["snap"]})
    return {"events": ev}

if __name__ == "__main__":
    sc = json.load(open(sys.argv[1]))
    json.dump(convert(sc), open(sys.argv[2], "w"), indent=1)
    print(" ".join(s["snap"] for s in sc["steps"] if "snap" in s))

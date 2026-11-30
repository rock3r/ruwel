"""Tests for to_rune_script.py: the held-key steps (#116) and the click button (#201)."""
import re
import unittest
from pathlib import Path

from to_rune_script import CLICK_GAP, DOUBLE_CLICK_GAP, KEYS, check_held_keys, convert


def keys(events):
    return [(e["type"], e.get("name"), e.get("repeat", False)) for e in events if e["type"] in ("key", "key-up")]


class HeldKeys(unittest.TestCase):
    def test_a_held_key_goes_down_repeats_and_comes_up(self):
        sc = {"steps": [{"op": "key_down", "name": "Space"}, {"op": "key_repeat", "name": "Space", "count": 3}, {"op": "key_up", "name": "Space"}]}
        self.assertEqual(keys(convert(sc)["events"]),
                         [("key", " ", False)] + [("key", " ", True)] * 3 + [("key-up", " ", False)])

    def test_a_tap_goes_down_and_comes_up(self):
        self.assertEqual(keys(convert({"steps": [{"op": "key", "name": "Enter"}]})["events"]), [("key", "Enter", False), ("key-up", "Enter", False)])

    def test_a_long_repeat_finishes_before_its_snap_and_the_next_step(self):
        sc = {"steps": [{"op": "key_down", "name": "Space"},
                        {"op": "key_repeat", "name": "Space", "count": 50, "snap": "held"},
                        {"op": "key_up", "name": "Space"}]}
        ev = convert(sc)["events"]
        times = [e["t"] for e in ev]
        self.assertEqual(times, sorted(times), "the events are in time order")
        last_repeat = max(e["t"] for e in ev if e.get("repeat"))
        snap = next(e["t"] for e in ev if e["type"] == "mark")
        up = next(e["t"] for e in ev if e["type"] == "key-up")
        self.assertLess(last_repeat, snap)
        self.assertLess(snap, up)

    def test_the_arrow_keys_reach_rune_by_name(self):
        sc = {"steps": [{"op": "key_down", "name": "Right"}, {"op": "key_up", "name": "Right"}, {"op": "key", "name": "Left"}]}
        self.assertEqual(keys(convert(sc)["events"]),
                         [("key", "Right", False), ("key-up", "Right", False), ("key", "Left", False), ("key-up", "Left", False)])

    def test_the_slider_keys_reach_rune_by_name(self):
        names = ["Up", "Down", "Home", "End", "PageUp", "PageDown"]
        ev = convert({"steps": [{"op": "key", "name": n} for n in names]})["events"]
        self.assertEqual([k[1] for k in keys(ev) if k[0] == "key"], names)

    def test_escape_reaches_rune_by_name(self):
        ev = convert({"steps": [{"op": "key", "name": "Escape"}]})["events"]
        self.assertEqual(keys(ev), [("key", "Escape", False), ("key-up", "Escape", False)])

    def test_every_key_name_of_the_oracles_converts(self):
        # SCENARIO_KEY_NAMES in the oracle's ScenarioKeys.kt: the names both Jewel runners take (#233).
        src = (Path(__file__).resolve().parent.parent / "jewel-oracle/src/main/kotlin/ScenarioKeys.kt").read_text()
        names = re.findall(r'"([^"]+)"', src.split("val SCENARIO_KEY_NAMES = listOf(")[1].split(")")[0])
        self.assertIn("Escape", names)
        self.assertEqual(sorted(KEYS), sorted(names))

    def test_ordinary_steps_stay_0_4_s_apart(self):
        ev = convert({"steps": [{"op": "key", "name": "Tab"}, {"op": "key", "name": "Space", "snap": "s"}, {"op": "key", "name": "Tab"}]})["events"]
        self.assertEqual([e["t"] for e in ev if e["type"] != "key-up"], [0.4, 0.8, 1.1, 1.2])

    def test_invalid_steps_are_refused_with_a_clear_error(self):
        def refused(steps):
            with self.assertRaises(ValueError) as e:
                check_held_keys(steps)
            return str(e.exception)
        self.assertIn("Space is not down; a key_up needs a key_down before it", refused([{"op": "key_up", "name": "Space"}]))
        self.assertIn("a key_repeat needs a key_down", refused([{"op": "key_repeat", "name": "Space", "count": 1}]))
        self.assertIn("already down", refused([{"op": "key_down", "name": "Space"}] * 2 + [{"op": "key_up", "name": "Space"}]))
        self.assertIn("still down", refused([{"op": "key_down", "name": "Enter"}]))
        self.assertIn("held down", refused([{"op": "key_down", "name": "Space"}, {"op": "key", "name": "Space"}, {"op": "key_up", "name": "Space"}]))
        self.assertIn("only key held", refused([{"op": "key_down", "name": "Space"}, {"op": "key_down", "name": "Enter"},
                                                 {"op": "key_repeat", "name": "Enter", "count": 2}, {"op": "key_up", "name": "Enter"}, {"op": "key_up", "name": "Space"}]))
        self.assertIn("at least 1", refused([{"op": "key_down", "name": "Space"}, {"op": "key_repeat", "name": "Space", "count": 0}, {"op": "key_up", "name": "Space"}]))


class Wheel(unittest.TestCase):
    """The wheel step (#174): a move, then a wheel of 10 pt a notch toward the end."""

    def wheels(self, steps):
        return [(e["dx"], e["dy"], e["precise"]) for e in convert({"steps": steps})["events"] if e["type"] == "wheel"]

    def test_a_notch_scrolls_10_pt_toward_the_end(self):
        self.assertEqual(self.wheels([{"op": "wheel", "key": "list", "dy": 3}, {"op": "wheel", "at": [10, 20], "dx": -2}]),
                         [(0, -30, False), (20, 0, False)])

    def test_the_pointer_moves_there_first(self):
        ev = convert({"steps": [{"op": "wheel", "key": "list", "dy": 1}]})["events"]
        self.assertEqual([(e["type"], e.get("key")) for e in ev], [("move", "list"), ("wheel", "list")])

    def test_a_wheel_step_needs_one_axis(self):
        for st in ({"op": "wheel", "key": "list"}, {"op": "wheel", "key": "list", "dx": 1, "dy": 1}):
            with self.assertRaises(ValueError):
                convert({"steps": [st]})


if __name__ == "__main__":
    unittest.main()


class ClickButton(unittest.TestCase):
    def taps(self, steps):
        return [e for e in convert({"steps": steps})["events"] if e["type"] == "tap"]

    def test_a_click_without_a_button_taps_with_the_primary_one(self):
        self.assertNotIn("button", self.taps([{"op": "click", "at": [1, 2]}])[0])
        self.assertNotIn("button", self.taps([{"op": "click", "at": [1, 2], "button": "primary"}])[0])

    def test_a_middle_click_taps_with_the_middle_button(self):
        self.assertEqual(self.taps([{"op": "click", "key": "k", "button": "middle"}])[0]["button"], "middle")

    def test_a_secondary_click_down_and_up_use_the_secondary_button(self):
        self.assertEqual(self.taps([{"op": "click", "key": "k", "button": "secondary"}])[0]["button"], "secondary")
        ev = convert({"steps": [{"op": "down", "key": "k", "button": "secondary"}, {"op": "up", "key": "k", "button": "secondary"}]})["events"]
        self.assertEqual([e.get("button") for e in ev if e["type"] in ("down", "up")], ["secondary", "secondary"])

    def test_a_ctrl_click_is_a_secondary_click_on_macos_only(self):
        from to_rune_script import click_button
        ctrl = {"op": "click", "key": "k", "mods": ["shift", "ctrl"]}
        self.assertEqual(click_button(ctrl, mac=True), {"button": "secondary"})
        self.assertEqual(click_button(ctrl, mac=False), {})
        self.assertEqual(click_button({"op": "click", "key": "k", "mods": ["meta"]}, mac=True), {})
        self.assertEqual(click_button({"op": "click", "key": "k", "button": "middle", "mods": ["ctrl"]}, mac=True), {"button": "middle"})

    def test_an_up_lets_go_of_the_button_its_down_held(self):
        with self.assertRaises(ValueError):
            convert({"steps": [{"op": "down", "key": "k", "button": "secondary"}, {"op": "up", "key": "k"}]})

    def test_an_unknown_button_or_a_button_on_another_step_fails(self):
        with self.assertRaises(SystemExit):
            convert({"steps": [{"op": "click", "key": "k", "button": "back"}]})
        with self.assertRaises(SystemExit):
            convert({"steps": [{"op": "move", "key": "k", "button": "middle"}]})


class Clicks(unittest.TestCase):
    """Rune's tree reads a second tap on a row within 0.5 s as a double click (ruwel::tree::DOUBLE_CLICK)."""
    def tap_times(self, steps):
        return [e["t"] for e in convert({"steps": steps})["events"] if e.get("type") == "tap"]

    def test_two_click_steps_are_never_a_double_click(self):
        for first in ({"op": "click", "key": "a"}, {"op": "click", "key": "a", "mods": ["shift"]}, {"op": "double_click", "key": "a"}):
            t = self.tap_times([first, {"op": "click", "key": "a"}])
            self.assertGreater(round(t[-1] - t[-2], 3), 0.5, first)
            self.assertGreaterEqual(round(t[-1] - t[-2], 3), CLICK_GAP, first)

    def test_a_double_click_taps_twice_close_together(self):
        t = self.tap_times([{"op": "click", "key": "b"}, {"op": "double_click", "key": "a"}])
        self.assertEqual(len(t), 3)
        self.assertEqual(round(t[2] - t[1], 3), DOUBLE_CLICK_GAP)
        self.assertGreaterEqual(round(t[1] - t[0], 3), CLICK_GAP)

    def test_clicks_start_on_the_0_1_s_grid(self):
        steps = [{"op": "click", "key": "a", "mods": ["shift"]}, {"op": "click", "key": "b", "mods": ["meta"]}, {"op": "double_click", "key": "c"}, {"op": "click", "key": "d"}]
        ev = convert({"steps": steps})["events"]
        holds = [e["t"] for e in ev if e.get("hold")]
        self.assertEqual([round(h * 10) / 10 for h in holds], holds, "each click with modifiers starts on the grid")
        taps = [e["t"] for e in ev if e.get("type") == "tap"]
        self.assertTrue(all(round(b - a, 3) >= CLICK_GAP for a, b in zip(taps, taps[1:]) if round(b - a, 3) != DOUBLE_CLICK_GAP), taps)

    def test_other_steps_keep_their_0_4_s(self):
        ev = convert({"steps": [{"op": "click", "key": "a"}, {"op": "move", "key": "b"}, {"op": "click", "key": "a"}]})["events"]
        self.assertEqual([e["t"] for e in ev], [0.4, 0.8, 1.2])


class StepMods(unittest.TestCase):
    def test_a_click_holds_its_modifiers_around_the_tap_and_lets_them_go(self):
        ev = convert({"steps": [{"op": "click", "key": "row3", "mods": ["shift", "meta"]}]})["events"]
        kinds = [("hold", e["hold"]) if "hold" in e else (e["type"],) for e in ev]
        self.assertEqual(kinds, [("hold", "shift+cmd"), ("tap",), ("hold", "")])
        times = [e["t"] for e in ev]
        self.assertEqual(times, sorted(times))

    def test_a_key_carries_its_modifiers_as_flags(self):
        ev = [e for e in convert({"steps": [{"op": "key", "name": "A", "mods": ["meta"]}]})["events"] if e.get("type") in ("key", "key-up")]
        self.assertEqual([(e["name"], e.get("cmd")) for e in ev], [("a", True), ("a", True)])

    def test_a_letter_types_its_lower_case_character(self):
        # #239: a key on "S" types "s" in Rune's script, and Backspace is a key of its own.
        ev = [e for e in convert({"steps": [{"op": "key", "name": "S"}, {"op": "key", "name": "Backspace"}]})["events"] if e.get("type") == "key"]
        self.assertEqual([e["name"] for e in ev], ["s", "Backspace"])

    def test_shift_types_the_capital_and_a_shortcut_stays_lower_case(self):
        ev = [e for e in convert({"steps": [{"op": "key", "name": "B", "mods": ["shift"]}, {"op": "key", "name": "S", "mods": ["meta"]}]})["events"]
              if e.get("type") == "key"]
        self.assertEqual([(e["name"], e.get("shift"), e.get("cmd")) for e in ev], [("B", True, None), ("s", None, True)])

    def test_a_step_without_mods_holds_nothing(self):
        ev = convert({"steps": [{"op": "click", "at": [1, 2]}, {"op": "key", "name": "Down"}]})["events"]
        self.assertFalse(any("hold" in e or e.get("shift") for e in ev))

    def test_an_unknown_modifier_or_mods_on_another_step_fails(self):
        with self.assertRaises(SystemExit):
            convert({"steps": [{"op": "click", "key": "k", "mods": ["cmd"]}]})
        with self.assertRaises(SystemExit):
            convert({"steps": [{"op": "move", "key": "k", "mods": ["shift"]}]})


class Clock(unittest.TestCase):
    """The clock step (#168): a clocked fixture's scenario takes only clock steps, and each snap's
    mark sits at the sum of the clock steps' ms so far."""

    def test_a_snap_sits_at_the_sum_of_the_clock_steps(self):
        sc = {"steps": [{"op": "clock", "ms": 0, "snap": "a"}, {"op": "clock", "ms": 208, "snap": "b"},
                        {"op": "clock", "ms": 16}, {"op": "clock", "ms": 304, "snap": "c"}]}
        self.assertEqual(convert(sc)["events"], [{"t": 0.0, "type": "mark", "name": "a"}, {"t": 0.208, "type": "mark", "name": "b"},
                                                 {"t": 0.528, "type": "mark", "name": "c"}])

    def test_a_clocked_scenario_takes_only_whole_frames_of_clock_steps(self):
        for steps in ([{"op": "clock", "ms": 20}],
                      [{"op": "clock", "ms": -16}], [{"op": "clock"}], [{"op": "clock", "ms": 16.0}]):
            with self.assertRaises(ValueError, msg=steps):
                convert({"steps": steps})

class Timed(unittest.TestCase):
    """Timed fixtures (#282): clock steps mixed with other steps. Each step starts at the sum of the
    steps before it, a clock step's ms or two 16 ms frames; a non-clock step's input goes on the
    frame that handles it in Compose, the step's end, one frame after Compose receives it, and a
    snap's mark sits there too, after it (#667)."""

    def test_steps_and_snaps_sit_at_the_cumulative_times(self):
        sc = {"steps": [{"op": "move", "key": "b", "snap": "rest"}, {"op": "clock", "ms": 400, "snap": "early"},
                        {"op": "clock", "ms": 112, "snap": "shown"}, {"op": "move", "at": [2, 2]},
                        {"op": "down", "key": "b"}, {"op": "up", "key": "b", "snap": "up"}, {"op": "clock", "ms": 16},
                        {"op": "window", "state": "inactive", "snap": "away"}]}
        self.assertEqual(convert(sc)["events"], [
            {"t": 0.032, "type": "move", "key": "b"}, {"t": 0.032, "type": "mark", "name": "rest"},
            {"t": 0.432, "type": "mark", "name": "early"}, {"t": 0.544, "type": "mark", "name": "shown"},
            {"t": 0.576, "type": "move", "x": 2, "y": 2},
            {"t": 0.608, "type": "move", "key": "b"}, {"t": 0.608, "type": "down", "key": "b"},
            {"t": 0.64, "type": "move", "key": "b"}, {"t": 0.64, "type": "up", "key": "b"}, {"t": 0.64, "type": "mark", "name": "up"},
            {"t": 0.688, "focus": False}, {"t": 0.688, "type": "mark", "name": "away"}])

    def test_a_timed_input_goes_on_the_frame_that_handles_it(self):
        # Compose's test input arrives 16 ms into the step and the frame at 32 ms handles it; Rune's
        # script handles an event in the frame at its time, so the tap is at 32 ms, not at 16 ms,
        # where Rune would handle it a frame before Compose does (#667).
        sc = {"steps": [{"op": "click", "key": "b", "snap": "first"}, {"op": "clock", "ms": 96, "snap": "later"}]}
        self.assertEqual(convert(sc)["events"], [
            {"t": 0.032, "type": "tap", "key": "b", "hold": 0}, {"t": 0.032, "type": "mark", "name": "first"},
            {"t": 0.128, "type": "mark", "name": "later"}])

    def test_a_clock_step_first_and_last_moves_only_the_clock(self):
        sc = {"steps": [{"op": "clock", "ms": 32}, {"op": "click", "key": "b"}, {"op": "clock", "ms": 0, "snap": "a"}]}
        self.assertEqual(convert(sc)["events"], [{"t": 0.064, "type": "tap", "key": "b", "hold": 0}, {"t": 0.064, "type": "mark", "name": "a"}])

    def test_clicks_are_600_ms_apart_on_the_timed_clock(self):
        ok = [{"op": "click", "key": "b"}, {"op": "clock", "ms": 592}, {"op": "click", "key": "b"}]
        self.assertEqual([e["t"] for e in convert({"steps": ok})["events"]], [0.032, 0.656])
        with self.assertRaises(ValueError):
            convert({"steps": [{"op": "click", "key": "b"}, {"op": "clock", "ms": 560}, {"op": "click", "key": "b"}]})

    def test_steps_that_take_time_of_their_own_are_refused(self):
        for st in ({"op": "key", "name": "Tab"}, {"op": "double_click", "key": "b"}, {"op": "wheel", "key": "b", "dy": 1},
                   {"op": "key_down", "name": "Tab"}, {"op": "click", "key": "b", "mods": ["shift"]},
                   {"op": "click", "key": "b", "button": "middle"}, {"op": "down", "key": "b", "button": "secondary"}):
            with self.assertRaises(ValueError, msg=st):
                convert({"steps": [{"op": "clock", "ms": 0}, st]})

    def test_a_scenario_without_clock_steps_keeps_its_0_4_s_steps(self):
        self.assertEqual([e["t"] for e in convert({"steps": [{"op": "move", "key": "b"}, {"op": "move", "key": "c"}]})["events"]], [0.4, 0.8])


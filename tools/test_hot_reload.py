"""Tests for hot_reload.py, the restart wrapper that hot.sh runs rune-dev under.

Run: python3 -m unittest discover -s tools
"""
import io
import pathlib
import sys
import tempfile
import textwrap
import unittest

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import hot_reload  # noqa: E402

# The line rune-dev-guard prints (vendor/rune/tools/rune-dev-guard/src/main.rs).
GUARD_LINE = "restart needed: declaration, state schema, signature, startup code or persistent macro changed\n"


class NeedsRestart(unittest.TestCase):
    def test_the_guard_rejection_restarts(self):
        self.assertTrue(hot_reload.needs_restart(GUARD_LINE))

    def test_rune_devs_own_restart_and_other_lines_do_not(self):
        # rune-dev restarts edits outside --patch itself; restarting again would build twice.
        for line in ["rune-dev: restart needed: external/rune-intui/src/lib.rs\n",
                     "rune-dev: accepted external/rune-intui/src/ruwel/showcase.rs\n",
                     "edit not ready: expected `;`\n",
                     "  1.10s  INFO Hot-patching: src/ruwel/showcase.rune-tmp took 1100ms\n"]:
            self.assertFalse(hot_reload.needs_restart(line), line)


class Run(unittest.TestCase):
    def test_a_guard_rejection_stops_the_command_and_starts_it_again(self):
        with tempfile.TemporaryDirectory() as tmp:
            runs = pathlib.Path(tmp, "runs")
            # The first run prints the guard line and then waits like rune-dev; the second exits.
            script = pathlib.Path(tmp, "fake_rune_dev.py")
            script.write_text(textwrap.dedent(f"""
                import pathlib, sys, time
                runs = pathlib.Path({str(runs)!r})
                n = int(runs.read_text()) + 1 if runs.exists() else 1
                runs.write_text(str(n))
                print("run", n, flush=True)
                if n == 1:
                    print({GUARD_LINE!r}, end="", flush=True)
                    time.sleep(60)
                sys.exit(7)
            """))
            out = io.StringIO()
            code = hot_reload.run([sys.executable, str(script)], out)
            self.assertEqual(code, 7)
            self.assertEqual(runs.read_text(), "2")
            text = out.getvalue()
            self.assertIn("run 1", text)
            self.assertIn("hot.sh: that edit cannot patch in place; restarting the showcase", text)
            self.assertIn("run 2", text)


if __name__ == "__main__":
    unittest.main()

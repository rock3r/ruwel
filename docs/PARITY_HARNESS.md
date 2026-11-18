# The parity harness

The harness checks Ruwel against real Jewel. Jewel is the oracle: Ruwel's output is never a golden.
The harness compares the two in three ways:

| Check | Jewel side | Rune side |
| --- | --- | --- |
| Tree: role, name, disabled, bounds (±0.5 pt) | Compose semantics | Rune's AccessKit tree (`--tree`) |
| Behaviour: clicks and focus after every step of a shared scenario | Compose test input | Rune `Runtime` (pointer, Tab, keys) |
| Pixels: per control, chrome strict, text budgeted, text colour strict | A real Jewel window on screen, captured twice | Rune headless `--snap`, driven by the same scenario |

The harness and `cargo test` also run a Rune-only layout linter (`rune-intui/src/ruwel/layout_lint.rs`)
on every fixture frame and showcase page, catching text overflow, clipping, parent escape, offscreen
nodes and overlapping text without an oracle. See [LAYOUT_LINT.md](LAYOUT_LINT.md).

## Running it

```sh
./setup.sh          # clone Rune into vendor/ at the pinned revision and apply the Rune patches (RUNE_PATCHES.md)
./run_parity.sh     # render both sides, compare, exit 1 on any failed check
```

`./run_parity.sh --headless` compares Rune with the headless oracle only, without the on-screen
capture. It is not the gate: `tools/bump_rune.py` uses it to compare runs before and after a Rune
update. It leaves headless frames in `out/jewel_screen`, which a later `--skip-jewel` run refuses to
reuse as goldens.

`./run_parity.sh --skip-jewel` reuses the Jewel outputs from the last full run. It prints which run
made them and stops if the oracle sources or scenarios changed since then (see
[PROVENANCE.md](PROVENANCE.md)).

While the goldens are captured, small always-on-top windows open for a few seconds. They do not take the focus: the app
you work in stays in front, and the run fails if it changed that. Input is synthetic, so the harness
does not move your mouse.

`./run_parity.sh --focus-tests` also runs the checks that change the real
OS focus; it asks before it starts (see "The OS focus" in
[ADDING_A_COMPONENT.md](ADDING_A_COMPONENT.md)).

The capture keeps the exact pixel values that Jewel drew, with no colour
conversion (see [ON_SCREEN_CAPTURE.md](ON_SCREEN_CAPTURE.md)).

The on-screen goldens come from a cache, so a change to Ruwel alone captures nothing. See
[GOLDEN_CACHE.md](GOLDEN_CACHE.md).

## How pixels are judged

The comparator judges each keyed control in each scene by the metrics below. All of them are in
`out/report.json`, and the budgets are in `rune-intui/src/bin/parity.rs`.

| Metric | Pixels | Passes when |
| --- | --- | --- |
| `chrome_ratio` | The control's box outside the label and the glyph: fill, border, focus ring | At most 2% of the pixels differ by more than 3 in a colour channel. |
| `text_mean_delta` | The label box | The mean channel difference is at most 12. Text rasterizers differ, so this budget is loose. |
| `text_ink_delta` | The ink of the label: the 10% of label pixels furthest from the label's background, but no more than the text's own pixels (those at least half as far as the furthest); a label with nothing 16 from its background has none | The median ink colour on the two sides differs by at most 4 in each channel. |
| `glyph_mean_delta` | The checkbox or radio glyph cell | The mean channel difference is at most 1. |
| `image_mean_delta` | An icon's box | The mean channel difference is at most 1. |

`text_ink_delta` exists because the text mean cannot see a wrong text colour. The label box is
mostly background, so a label drawn in gray 7 instead of gray 8 moves the text mean only from about
2.6 to 6.5, under its budget of 12. The ink check takes, on each side, the label pixels that differ
most from the background behind them. It compares the median colour of those pixels, so
anti-aliased edges do not change it. The report also shows both ink colours, as `text_ink_jewel` and
`text_ink_rune`.

The background is local to each pixel: in the pixel's column, the colour between the pixel just
above the label box and the pixel just below it. On a flat fill this is the fill colour. On a
gradient, such as the title bar's, it is the gradient at that place. Before, the check used the most
common colour of the label box. On a gradient that colour was the text itself, so the check measured
the gradient and could not see a wrong text colour. Headless, the change moved no ink value of the
buttons, checkboxes and radios fixtures (276 checks), and the title bar's ink became its text colour.

The tolerance of 4 was calibrated on this Mac (Apple M1 Max, 2x on-screen goldens). On correct
renders, every text control of every current fixture measures 0: 264 controls in 40 scenes. With
the dark disabled radio label drawn in gray 7 instead of gray 8, the label measures 23.

## Allowed differences

`parity/allowed_differences.json` lists the differences from Jewel that we know about and accept for
now. Each one has a reason and an owning issue. Generic budgets (chrome tolerance, text budget,
±0.5 pt bounds) stay in `parity.rs`; a divergence of one control in one place goes in this file.

An entry applies only to the check it names, and only when that check fails without it. The
comparator lists every entry in `report.json` (`allowed_differences`) and in its output. It fails the
run if an entry is stale (it matched no check, or the check now passes without it) or insufficient
(the check fails even with it). When a difference is fixed, remove its entry.

```json
{
  "id": "ok-ring-corners",
  "check": "pixels",
  "target": { "component": "ok", "scene": "ok_pressed", "field": "chrome_ratio" },
  "allow": { "max": 0.025 },
  "reason": "Rune does not grow the focus ring's corner radius by its offset, as Jewel does.",
  "owner": "#5"
}
```

| `check` | `target` keys | `field` | `allow` |
| --- | --- | --- | --- |
| `tree` | `component`, `field` | `role`, `name`, `disabled`, `bounds`, `presence` | `{"rune": value}`; for `bounds` also `{"tolerance_pt": n}`; for `presence`, `"present"` when only Rune's tree has the node and `"absent"` when only Jewel's has it |
| `behaviour` | `scenario`, `step` (1-based), `field` | an observed field | `{"rune": value}` |
| `pixels` | `component`, `scene`, `field` | `chrome_ratio`, `text_mean_delta`, `text_ink_delta`, `image_mean_delta`, `glyph_mean_delta` | `{"max": n}` |
| `tokens` | `component` (the theme: `light`, `dark` or `light_header`), `field` | a key of Jewel's styling dump | `{"rune": value}`, written as the dump writes it (see [THEME.md](THEME.md)) |

`{"rune": value}` means Rune must show exactly that value. If Rune changes, the entry stops
applying and the check fails, so someone looks at it again. `owner` is `#N` or `owner/repo#N`: an
open issue that tracks removing the difference. Do not use the issue of the PR that adds the entry,
because merging the PR closes it. When an owner closes, move its entries to an open issue: its
parent epic, or a new issue that describes the difference. `tools/check_owners.py` fails on a
closed owner, and a nightly job runs it every night, also when main has not changed (#260). To
add an entry: run the harness, find the failing check in `report.json`, copy its component, scene
or step and field into `target`, and allow no more than what you measured.

`shims` records constants in Ruwel's code that bend Ruwel towards Jewel, such as `LINE_TRIM_SHIM`.
The comparator cannot apply these, so it checks that each one is still declared with the recorded
value, and that every `*_SHIM` constant under `rune-intui/src` is recorded. `cargo test` checks the
file and the shims too, so a malformed file fails without macOS.

`parity/allowed_lint.json` uses the same discipline for intentional layout-linter findings (such as
scroll-container peeks), with `max_overflow_pt`, a reason and an open `owner` checked by
`tools/check_owners.py` (see [LAYOUT_LINT.md](LAYOUT_LINT.md)).

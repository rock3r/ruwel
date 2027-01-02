# The parity harness

The harness checks Ruwel against real Jewel. Jewel is the oracle: Ruwel's output is never a golden.
The harness compares the two in three ways:

| Check | Jewel side | Rune side |
| --- | --- | --- |
| Tree: role, name, disabled, bounds (±0.5 pt) | Compose semantics | Rune's AccessKit tree, from `--record` |
| Behaviour: clicks and focus after every step of a shared scenario | Compose test input | Rune `Runtime` (pointer, Tab, keys) |
| Pixels: per control, chrome strict, text budgeted, text colour strict | A real Jewel window on screen, captured twice | Ruwel without a window, driven by the same scenario (`--record`) |

`rune-intui --record <out> <scenarios>` writes the pictures and the trees of the Rune side
(`rune-intui/parity/src/record.rs`). It plays each scenario once for all its snaps, with the same
player as the behaviour check (`player.rs`), and plays the scenarios on all cores. With
`--fixture <name>` it writes only that fixture. Each open popup is a picture of its own.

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

Rune's own popup host shows Ruwel's popups (`ruwel::shared_popup`), as in an app. The recorder adds each popup's
tree to the window's tree, in the window's points. Rune has only its CPU painter for a picture of such a popup.
`./run_parity.sh --patches` shows the popups through the patches to Rune, as long as Ruwel has those patches.

`./run_parity.sh --skip-jewel` reuses the Jewel outputs from the last full run. It prints which run
made them and stops if the oracle sources or scenarios changed since then (see
[PROVENANCE.md](PROVENANCE.md)).

While the goldens are captured, small always-on-top windows open for a few seconds. They do not take the focus: the app
you work in stays in front, and the run fails if it changed that. Input is synthetic, so the harness
does not move your mouse.

`./run_parity.sh --focus-tests` also runs the checks that change the real
OS focus; it asks before it starts (see "The OS focus" in
[ADDING_A_COMPONENT.md](ADDING_A_COMPONENT.md)). If the focus tests fail, the run captures the goldens
without focus changes and still compares everything. It fails at the end, with a line that starts
`FOCUS TESTS FAILED`.

The capture keeps the exact pixel values that Jewel drew, with no colour
conversion (see [ON_SCREEN_CAPTURE.md](ON_SCREEN_CAPTURE.md)).

The on-screen goldens come from a cache, so a change to Ruwel alone captures nothing. See
[GOLDEN_CACHE.md](GOLDEN_CACHE.md).

## In a browser

Two fixtures also run in a browser: `async_image` and `async_image_scale`. The script opens each in headless
Chromium with WebGPU, plays its scenarios with the browser's mouse, and fails if one pixel differs from the
frame that Ruwel draws on the desktop:

```sh
./web.sh --fixtures
node rune-intui/tests/web/fixtures.mjs
```

It does not read Jewel's goldens. `./run_parity.sh` compares the desktop's frames with them, so a browser
frame that equals the desktop's has the same differences from Jewel, and no others. Measured on macOS with
headless Chrome 159 at a display scale of 2: no pixel differs. On another system the two can draw text
differently, and these fixtures have no text.

The script needs Playwright, cargo and a hardware GPU. A page where Rune draws on the CPU fails, as that is another
renderer. With the software GPU of Chrome on Linux, the pages of `async_image` drew on the CPU and those of `async_image_scale` had 2,685 pixels that
differ by 1, so no workflow plays this script. A failed frame is kept in `out/web_fixtures_<fixture>_<frame>.png`.

To add a fixture, add its name to `rune-intui/parity/examples/web_fixtures.rs` and to the script. The script
plays only `move` steps and the `normal` scene so far. A browser's first frame cannot wait for a load, so a
fixture that loads something starts again with the window's waker, in `Spec::start_web`. The fixtures `icons`
and `typography` are not in the browser build: they use the showcase, which starts itself there.

## How pixels are judged

The comparator judges each keyed control in each scene by the metrics below. All of them are in
`out/report.json`, and the budgets are in `rune-intui/parity/src/bin/parity.rs`.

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

### Anti-aliasing on edges

Ruwel draws through Rune, so its anti-aliasing is never exactly Skia's: the same edge spreads its
coverage over its pixels a little differently (#671). So the chrome, the glyph and the image of a
control are each lenient on their edges, when the comparator can show that the edges are in the
same place as Jewel's:

1. An **edge pixel** lies within a pixel of a change of colour in Jewel's frame: more than 24
   levels across its 3 by 3 neighbourhood. Other pixels are judged as before.
2. The comparator measures how far the edges moved. Each edge pixel's coverage is its place between
   the two colours its edge lies between in Jewel's frame: across the edge, along the brightness
   gradient, the darkest pixel one or two steps to the darker side and the brightest one or two
   steps to the brighter side. So a stroke nearby, of another colour, does not set the scale.
   Where an edge moves by `d` towards its brighter side, the coverage summed across the edge drops
   by `d` per pixel of edge length. So at each edge point the move is the coverage lost, divided
   by the coverage gradient summed, over the edge pixels within 3.5 px on the same edge: edge
   points that touch and face the same way. The two sides of a ring face opposite ways, so a ring
   that grows does not cancel out, and two parallel strokes are two edges, however near.
3. It also measures how each stroke or shape changed width: each edge point is paired with the
   nearest edge point that faces it on each side, across the shape or the stroke and across the
   gap, at any distance along its normal, and the two moves of each pair are added. A shift moves
   them by opposite amounts; a wider stroke moves them the same way. A centred stroke a quarter pixel
   wider moves each side by only an eighth, so the move check alone does not see it. Two
   rasterizers of the same stroke disagree by turns along it, so the width change is averaged over
   10 px along the contour, for each side on its own: walking from edge point to touching edge point that faces the same way. Two bars joined by a crossbar far away are one edge, but their widths are not averaged together, so one bar wider and the other narrower still fails. That is the check's resolution: a stroke a quarter pixel wider over 14 px
   of its length or more fails; over 12 px or less, the change is averaged away. Over shorter
   stretches, real rasterizer differences (up to 0.25 px) and a local quarter pixel (0.27 px) read
   alike.
4. The edges are in the same place when no local move and no width change is more than **0.175
   device pixels**, no pixel is solid on one side and less than half covered on the other, and no
   edge pixel without a coverage gradient changes its coverage by more than 0.1. Such a pixel is
   the middle of a line one pixel wide: its coverage is the line's width, but it has no edge
   position for the move and width checks. Its coverage is also taken between the colours of its
   own 3 by 3 neighbourhood, the line's and its background's, so that a darker shape nearby does
   not shrink the scale. A gray line that touches a black one is the one case the frame cannot
   tell from anti-aliasing between black and white.

   No edge pixel may lie beyond the two colours of its edge, in either frame, by more than 2/255
   of the coverage between them. That hides at most 0.02 px of width at any contrast. The limit is
   in coverage, not in colour levels: between white and gray 207, two levels are 0.04 of coverage.
   A stroke too thin to have a solid pixel, such as a bar 1.5 px wide, has only partly covered
   pixels beside its edge pixels. Then an edge pixel can be darker than the "dark" colour that
   step 2 found, its coverage clamps, and a change of width hides. A bar 1.5 px wide made a
   quarter pixel wider read 0.17 px of width before this check, and a bar 1.875 px wide, whose
   darkest pixels are gray 16, read 0.13 px with a tolerance of 16 levels. Now the rule does not
   apply to either.
5. Then each edge pixel that the comparator measured (not one on the frame's border) and that
   differs by at most **48 levels** is let through, if Jewel's and Ruwel's pixels both lie within
   16 levels of the blend of the two colours whose coverage step 2 measured there. Then every
   change let through is a change of that coverage, which steps 2 to 4 judged. A pixel of another
   colour, or where three colours meet, keeps the strict comparison. A pixel let through counts as
   matching in `chrome_ratio`, and as 0 in `glyph_mean_delta` and `image_mean_delta`. Every other pixel still
   counts, and so does every pixel when the edges moved.

The limits come from the tests in `rune-intui/parity/src/bin/parity/edges.rs`, which draw shapes at 2x
with resvg and with Ruwel's port of Skia's rasterizer (`icons::analytic`), and exact bars. The same
shapes from the two rasterizers move by at most 0.10 locally and change width by at most 0.10. A bar
a quarter pixel wider changes width by 0.27, shapes moved by a quarter pixel move by 0.28 and a
radius half a pixel larger by 0.68; all fail. So does a line one pixel wide narrowed by a quarter
pixel, a shape 19 px wide a quarter pixel wider, a bar between two narrower gaps a quarter
pixel wider, and two parallel bars, one wider and one narrower, 6 px or 1 px apart. A gray bar drawn purple, and a stripe
recoloured next to stripes of other colours (to a third colour, to its neighbour's colour or halfway
to it), are never let through.

Some rasterizer differences are real width differences, consistent all along the stroke: in a
headless run, the radio buttons' rings and some of the spinner's segments differ in width by about 0.22 px
from Jewel's. The rule cannot tell those from a stroke drawn too wide, so they keep their allowances.

The report gives each part that has a difference an `edges` entry: `edge_px`, `mean_move_px`,
`max_move_px`, `max_width_px`, `flips`, `ridge_changes`, `clipped`, `same_geometry`, `why` when the edges moved, and
`let_through_px`. The log prints the number of pixels let through in the run (`EDGES (#671): ...`,
before `FAILED CHECKS`), so the rule cannot grow unseen.

### Text in more than one colour

A label box can hold text in more than one colour, such as a Got It body with a link (#352). The
median of all its ink is then a mix of the colours, which neither side draws. When two colours are
near half each, a few pixels move that mix a long way.

So the check first groups the text's pixels by colour. It groups them by the direction of their
offset from the background, not by their distance. A colour's anti-aliased edges lie between the
colour and the background, so they point the same way as the colour and stay in its group. A
different colour points another way. Gray 7 and gray 8 point the same way, so a wrong gray is one
group, and it still fails as before.

The rules for a group:

- It starts from a direction that at least 15% of the text's pixels share (`INK_SPLIT_SHARE`), on a
  grid of 0.1 (`INK_SPLIT`). A few odd pixels, such as an icon's, never make a group.
- Groups closer than 0.1, or smaller than 15%, join the nearest other group. There are at most three.
- Both sides are grouped together, so they get the same groups. A colour near the 15% limit cannot
  make a group on one side only.

With one group, the ink is exactly as for one colour. With more, each side's ink per group is the
median of that group's furthest pixels, and the check compares each group's colour on the two
sides. A side holds a group's colour when at least 2% of its text's pixels are in the group
(`INK_PRESENT_SHARE`). A colour that only one side holds, such as a link drawn in the text's colour,
is compared with the nearest colour on the other side, so it fails. A report entry with more than
one colour lists them as `text_ink_colours_jewel` and `text_ink_colours_rune`, the larger group
first.

Measured headless on this Mac, against the comparator before the change: of 3,741 ink values, only
the two-colour Got It bodies moved. `gii_mixed_body` went from 65 to 0, and `gib2_rich_body` from 1
to 0.

### Frames that don't come from the screen

A scenario with `"screen": false` is not played on screen. The comparator takes its frames from the
headless oracle, and the report says `"golden": "headless"` for each of them. These frames prove
nothing about how Jewel looks on screen: Compose draws them in software, not on the GPU.

Use the flag only when two on-screen captures of Jewel differ from each other, and the cause is the
time of each frame. Never use it because Ruwel differs from Jewel. That difference is a bug, or an
entry in the [allowed differences](#allowed-differences).

One page uses it, `markdown_editor_preview`. The wheel scrolls one pane in several frames, and the other
pane follows. Jewel doesn't move a pane that is one or two pixels off. So the time of the last
frames decides where the other pane stops, and on a busy Mac two captures stopped a pixel apart. The
headless oracle has a fixed clock, so it always stops at the same place. The page at rest is still
captured on screen.

Make these frames on macOS. On Linux one notch of the wheel scrolls Jewel by a different distance, so
the headless oracle stops with an error at the first wheel step.

## Probing one behaviour

`./probe.sh <fixture> <scenario.json>` runs one scenario on the headless Jewel oracle and prints
what Jewel did. Use it when a review asks "what does Jewel do in this case?". It does not build
Rune, take goldens or compare pixels. After the first Gradle build it takes about 3 seconds
(measured on one Mac: 3.4 s for the `buttons` scenario `press_and_hover`).

```sh
./probe.sh buttons scenarios/buttons/press_and_hover.json
```

```text
   1 move ok                            | focus=-  pointer=ok  clicks_ok=0  clicks_cancel=0
   2 down ok                            | focus=ok  pointer=ok  clicks_ok=0  clicks_cancel=0
   3 move at=2,2                        | focus=ok  pointer=-  clicks_ok=0  clicks_cancel=0
   4 up at=2,2                          | focus=ok  pointer=-  clicks_ok=0  clicks_cancel=0
   5 move cancel                        | focus=ok  pointer=cancel  clicks_ok=0  clicks_cancel=0
```

There is one line per step. `focus` is the focused control, and `-` means none. `pointer` is the
control that Jewel shows as hovered. Only fixtures that track their controls report it. The other
fields are what the fixture itself observes. The scenario can be new: it does not have to be
committed. It needs a `name` and `steps`, in the format described in `scenarios/`.

The probe starts the oracle's normal entry point (`gradlew run` in `jewel-oracle/`) on a copy of
the scenario in a scratch directory. It does not change `out/`.

| Option | What it does |
|---|---|
| `--vs-rune` | Also runs the scenario in Rune and compares the observations. A step that differs starts with `!`, and the lines under it show both values. The exit status is 1 when any step differs. Rune must be set up (`./setup.sh`). The first run builds the Rune tests, which takes minutes. |
| `--emit FILE` | Writes the scenario to `FILE`, with Jewel's observation of each step in that step's `expect` object. |

`expect` is a record of what Jewel gave when the scenario was written. The oracle, the script
converter and Rune ignore it. The gate does not read it: it compares Rune with Jewel's live
observations. Put the file under `scenarios/<fixture>/` to commit the probe as a scenario that the
gate runs.

## Comparing two reports

`tools/report_diff.py` compares two `report.json` files. Use it to see what a change did, instead of
reading two reports by hand. It needs only Python 3.

```sh
tools/report_diff.py BASE_REPORT HEAD_REPORT
tools/report_diff.py --base-run 123456 out/report.json      # BASE from a gate or nightly run
tools/report_diff.py --base-run 123456 --head-run 123789    # both from runs
```

A report is a file, or a directory that holds `report.json`. A run ID is the ID of a gate or nightly
workflow run. The tool downloads that run's artefact with `gh run download`, so `gh` must be
signed in.

The tool prints four parts:

1. **Checks that changed status**, grouped by fixture. `NEW` is a check that fails in HEAD and
   passed in BASE, or that BASE does not have at all. `FIXED` is the reverse. `ADDED` and `REMOVED`
   are checks that only one report has.
2. **Measured values that moved**. A value is listed when it moves by more than its threshold:
   `chrome_ratio` 0.005, `text_mean_delta` 0.5, `text_ink_delta` 1, `glyph_mean_delta` 0.5,
   `image_mean_delta` 0.1, `overflow_pt` 0.1. Change one with `--threshold FIELD=VALUE`.
3. **Allowed differences with room to tighten**. These are entries in `parity/allowed/` with a
   `max` whose measured value is more than 20% under the limit. HEAD can allow less. The tool
   reads the measured value from HEAD's pixel checks and layout lint results.
4. **Recent commits** for each fixture that has a new failure: the last three commits that touched
   its Rune module (`rune-intui/parity/src/fixtures/`), its oracle fixture (`jewel-oracle/`) and its
   scenarios (`scenarios/<fixture>/`).

The exit code is 1 when HEAD has a new failure, 0 otherwise (`--no-fail` always gives 0). Tests are
in `tools/test_report_diff.py`.

## Allowed differences

The files in `parity/allowed/` list the differences from Jewel that we know about and accept for
now. Each entry has a reason and an owning issue. Generic budgets (chrome tolerance, text budget,
±0.5 pt bounds) stay in `parity.rs`; a divergence of one control in one place goes in these files.

The entries are split by fixture, so that two people who work on two components do not edit the
same file:

| File | Holds | Owner |
| --- | --- | --- |
| `parity/allowed/<fixture>.json` | The `tree`, `behaviour` and `pixels` entries of one fixture. A fixture without entries has no file. | The component, as its module and scenarios |
| `parity/allowed/shared.json` | The `shims`, and the entries that no single fixture owns: the `tokens` entries. It must exist, even when it is empty. | The coordinator |

Every file has the same format: `version` (1), `entries`, and an optional `$comment`. Only
`shared.json` has `shims`. The comparator reads every file of the directory and merges them. Ids and
targets must be unique across all the files.

An entry must be in the right file. The comparator checks this in two ways:

- When it reads the files, it refuses a `behaviour` entry whose `target.fixture` is not the file's
  fixture, a `tokens` entry or a shim in a fixture's file, and a `behaviour` entry in `shared.json`.
- A `tree` or `pixels` entry names a key, not a fixture, and only the run knows which fixture has
  the key. So the comparator records the fixture of every check that an entry covers. An entry that
  covers a check of another fixture fails as misplaced, and its status names the file to move it
  to. An entry in `shared.json` that covers a fixture's check is misplaced too.

A Jewel-internal key, such as `Jewel.SplitButton.Popup`, is not unique across fixtures, so no entry
can name it. Its pixel checks name it qualified by the fixture, as `<fixture>:<key>`
(`split_buttons:Jewel.SplitButton.Popup`), and an entry names that (#389).

An entry applies only to the check it names, and only when that check fails without it. The
comparator lists every entry in `report.json` (`allowed_differences`, with the `file` that holds
each entry) and in its output. It fails the run if an entry is stale (it matched no check, or the
check now passes without it, see below), insufficient (the check fails even with it), loose (see below) or
misplaced. When a difference is fixed, remove its entry. When a fixture's file has no entries left,
delete the file.

### Loose limits

A limit must stay close to what it allows. The comparator fails an entry as loose when its limit is
more than 20% above the largest value it covers:

> loose when measured < limit × (1 − 0.2)

The rule covers `max` of a `pixels` entry here and `max_overflow_pt` of an entry in
`parity/allowed_lint.json`. The measured value is the largest one among the checks that the entry
covers. For a lint entry, only violations of the entry's own rule count. The report gives it as
`measured` (pixels) or `measured_overflow_pt` (lint), and the status names both numbers, for
example `loose: measured 0.0207 under limit 0.03`. A limit of 0 is never loose. An entry that
measured nothing is stale, not loose. The share, `LOOSE_SHARE`, is in
`rune-intui/src/ruwel/layout_lint.rs`.

The same share decides about an entry with `max` when the check passes without it. Near its limit, the
entry stays: another Mac can measure a little more. For example, one menu edge measured 0.0201 on one Mac
and 0.0199 on another, and the generic budget is 0.02. Further below its limit, the entry is stale.

Without the rule for loose limits a limit only goes up. After a fix, a loose limit stays and can hide a new
divergence under it. When an entry is loose, set its limit to the measured value and update the
measured number and its source in the reason.

Why 20%, and which runs judge it:

- Entries are written with a limit of about 1.06 to 1.15 times the measured value, so a correct
  entry starts at 87% to 94% of its limit.
- On the on-screen gate report of #363 (gate run 44452824612, Apple M1 Max, 2x), every `max`
  entry measured at least 87% of its limit, and every lint limit 100%. So the rule leaves main
  green with room for a capture that measures a few percent lower.
- The pixel limits were measured against on-screen goldens. A `--headless` run compares Rune with
  the headless oracle's frames, which measure differently, so it does not judge `max` entries as
  loose. It says so in its output. For example, `spinner-turned-edges-cpi-big-spin-896` measures
  91% of its limit on screen but 75% headless, on the same Ruwel. The gate always uses on-screen goldens, so it judges them.
- The layout linter reads only Rune's frames, so its values are the same in every run kind, and
  `cargo test` judges lint limits too.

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
| `behaviour` | `fixture`, `scenario`, `step` (1-based), `field` | an observed field | `{"rune": value}` |
| `pixels` | `component`, `scene`, `field` | `chrome_ratio`, `text_mean_delta`, `text_ink_delta`, `image_mean_delta`, `glyph_mean_delta`, `presence` | `{"max": n}`; for `presence`, `{"rune": "hidden"}` when only Jewel's frame shows the control in that scene and `{"rune": "shown"}` when only Rune's does (#472) |
| `tokens` | `component` (the theme: `light`, `dark` or `light_header`), `field` | a key of Jewel's styling dump | `{"rune": value}`, written as the dump writes it (see [THEME.md](THEME.md)) |

`{"rune": value}` means Rune must show exactly that value. If Rune changes, the entry stops
applying and the check fails, so someone looks at it again. `owner` is `#N` or `owner/repo#N`: an
open issue that tracks removing the difference. Do not use the issue of the PR that adds the entry,
because merging the PR closes it. When an owner closes, move its entries to an open issue: its
parent epic, or a new issue that describes the difference. `tools/check_owners.py` fails on a
closed owner, and a nightly job runs it every night, also when main has not changed (#260).

### Adding an entry: `tools/allow.py`

Use `tools/allow.py` to add a `pixels` entry, or a `fixture` entry to
`parity/allowed_lint.json`. The tool writes a new `pixels` entry into the file of the fixture that
has the control, and makes that file when the fixture has none yet. Do not copy values out of `report.json` by hand. The tool needs only
Python 3.

```sh
tools/allow.py out/report.json                       # list failing checks that have no entry
tools/allow.py --run 123456                          # the same, from a gate or nightly run
tools/allow.py --run 123456 --owner '#259' --reason 'Ruwel draws ...'           # print a diff
tools/allow.py --run 123456 --owner '#259' --reason 'Ruwel draws ...' --write   # apply it
```

Without `--owner` and `--reason`, the tool only lists. It lists failing pixel and lint checks that
no entry covers, and entries whose limit the check exceeds ("insufficient"). With both, it prints
the new entries as a unified diff of the JSON files, in the style of each file. `--write` applies
the diff. Give more than one report or `--run` when you have more than one capture of the same
check. The tool then uses the larger measured value.

The tool has these guards. Each one is tested in `tools/test_allow.py`.

- **Reason and owner are required.** The tool never proposes or writes an entry without `--reason`
  and `--owner`. The reason says why Ruwel differs from Jewel. A reason that is only a run ID or a
  report name is refused.
- **The owner must be an open issue.** The tool asks GitHub, as `tools/check_owners.py` does.
  `--offline` skips only this lookup, and the tool says so in its output. A failed lookup is an
  error, not a pass.
- **The run ID is provenance.** The tool appends where the value came from to the reason, for
  example `Measured on screen at 2x in gate run 123456: chrome_ratio 0.0362.` The entry format
  has no `source` key, so the reason carries it.
- **A limit is never raised by accident.** When a check exceeds an existing limit, the tool does not
  change it. With `--raise` it changes the number and prints the old and the new value, for the PR
  description. Explain the raise there.
- **Other entries stay as they are.** The tool adds entries and, with `--raise`, changes one number.
  It checks that the rewritten file equals the old file plus exactly those changes.
- **Pixel limits come only from on-screen reports.** Limits are judged against on-screen goldens
  (see "Loose limits"). The tool refuses a pixel check from a headless report or frame, because headless
  values measure differently, and says so. The report's `provenance.jewel_screen.kind` tells the
  kind. A lint value is the same in every run kind, so lint entries come from any report.
- **The tool exits with 1 when it refused something.** The other proposals still go through.

The limit is the measured value times 1.10, rounded up to three significant digits. The comparator
fails an entry as loose when the measured value is under 80% of the limit, so the factor must be
well under 1.25 (1 / 0.8). With 1.10 a new entry starts at about 91% of its limit, and a capture
that measures 10% lower still passes. The layout linter reports overflow in steps of 0.01 pt, so
a lint limit is at least the reported value plus 0.005 pt. `LIMIT_FACTOR` in the tool holds the
factor. The tool does not estimate the spread between captures: with more than one capture it uses
the largest value, times the same factor.

Entries that differ only by scene become one lint entry when a scene pattern (`real_*`, or `*`)
matches exactly the scenes that fail, and no other scene of the fixture. A `pixels` entry names one
scene, so the tool writes one entry per scene. A lint entry for a rule that has no limit
(`a11y-unnamed-control` and the other boolean rules) gets `"allow": {}`.

The tool does not touch `tree`, `behaviour` or `tokens` entries, which need a decision about
Rune's value (`{"rune": value}`). It lists their insufficient entries so you can look at them.

`shims` records constants in Ruwel's code that bend Ruwel towards Jewel. It is empty now: the last
one, `LINE_TRIM_SHIM`, went when Rune got the line trim (now `El::text_box_trim`).
The comparator cannot apply these, so it checks that each one is still declared with the recorded
value, and that every `*_SHIM` constant under `rune-intui/src` is recorded. `cargo test` checks the
file and the shims too, so a malformed file fails without macOS.

`parity/allowed_lint.json` uses the same discipline for intentional layout-linter findings (such as
scroll-container peeks), with `max_overflow_pt`, a reason and an open `owner` checked by
`tools/check_owners.py` (see [LAYOUT_LINT.md](LAYOUT_LINT.md)).

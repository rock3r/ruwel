# Layout linter for Rune trees

`rune-intui/src/ruwel/layout_lint.rs` checks Rune element trees for layout bugs without an oracle.
The parity harness compares controls with Jewel, yet showcase pages have no Jewel twin.
A layout bug that matches on both sides, or sits outside a keyed control, also needs a direct check.

The linter reads `Runtime::elements()` after layout at a given viewport `(width, height)`.
It needs no GPU, window, or screenshot, so `cargo test` runs every check headlessly on any OS.

```mermaid
flowchart LR
    fx["Fixtures<br/>normal + scenario snaps"] --> lint["layout_lint::lint<br/>11 tree rules"]
    sc["Showcase<br/>25 pages x 3 themes x 3 sizes<br/>+ 47 scenes x 2 sizes"] --> lint
    lint --> json["out/rune/&lt;fixture&gt;/lint.json"]
    json --> par["parity binary<br/>out/report.json"]
    allow["parity/allowed_lint.json<br/>reason + open owner"] --> lint
    allow --> par
```

## Active rules

Each violation reports its `rule`, `element_key` (`El::key`, when set), `key` (display name with
nearest keyed ancestor and quoted text), `path`, `text`, `overflow_pt` in window points (`0.0` on
categorical rules in `BOOLEAN_RULES`), and `detail`. Geometric comparisons use `TOL = 1.5 pt` for
sub-pixel rounding and 1 pt borders. Every rule has unit tests in `layout_lint::tests` and
`layout_lint_review` with both clean trees and trees built to break it.

| Rule | What it flags | Rune data read |
| --- | --- | --- |
| `text-overflow` | Present text whose `text_size` spills past its inner box (`rect` minus `inset`) horizontally (unless `truncate` is set) or vertically, whose box extends past a non-scrolling, non-raised ancestor on either axis, or whose unshrunk width (`w >= tw - 0.5`) pushes a row mate past an ancestor's width (a mate after it past the end, or a mate before it past the start when the row is pressed against its end), when `clip` or `offscreen` has not already reported the same excess. | `text`, `text_size`, `text_style`, `inset`, `wrap`, `truncate`, `rect`, `scroll_axes`, `raised`, `path` |
| `clip` | Present text, control, icon, or image whose `visible` edge sits more than `1.5 pt` inside `rect` (up to `100%` of `rect`) when that cut comes from a non-scrolling clip (`!scroll_axes[axis]`), whether the list around it is at rest or scrolled. Its walk goes past raised elements, which are still clipped by their ancestors. | `rect`, `visible`, `clips`, `scroll_axes`, `role`, `focusable`, `key`, `path` |
| `escape` | Drawn non-text element (with fill or a non-`group` role) whose `visible` box leaves any non-scrolling, non-raised ancestor horizontally by more than `1.5 pt` while `scrolled[0] == 0`. | `rect`, `visible`, `scrolled`, `scroll_axes`, `raised`, `role`, `fill`, `path` |
| `offscreen` | Present text, control, icon, image, separator, progress bar, focusable item, or keyed popup panel extending past `[0, 0, viewport_w, viewport_h]` by more than `1.5 pt` on an axis where no scroll viewport or interior clip cuts it first. | `rect`, `visible`, `clips`, `scroll_axes`, `role`, `focusable`, `key`, `text`, viewport `(w, h)` |
| `text-overlap` | Two drawn texts in the same paint layer (base flow, a `*__layer` popup, or a `raised` subtree) whose `visible` boxes overlap by more than `2.0 pt` on both axes, unless one is a stuck sticky element (`stuck != 0`) or a later element in the same layer paints an opaque fill (`fill.a >= 0.9` and `opacity > 0.9`) over all of the earlier text. | `visible`, `text`, `stuck`, `raised`, `fill`, `opacity`, `key`, `path` |
| `duplicate-key` | Two mounted elements in the same frame sharing one `El::key` (`!exiting`, including sibling duplicates that Rune renames `key#dupN` and cross-container duplicates), even when one has zero size or zero opacity. | `key`, `exiting`, `virtual_extent`, `path` |
| `control-overlap` | Two interactive, non-`inert` controls in the same paint layer whose `visible` boxes overlap by more than `1.5 pt` on both axes when neither is an ancestor of the other and neither is stuck sticky. | `visible`, `role`, `focusable`, `inert`, `stuck`, `raised`, `scroll_axes`, `path` |
| `focus-occluded` | A settled focused element (`focused == true`) that is `inert`, has zero size or zero opacity, is clipped to zero visible area at rest (`scrolled == [0, 0]`), sits behind a later open `dialog` or `alertdialog`, or is covered by a later opaque surface in its own paint layer. | `focused`, `inert`, `opacity`, `rect`, `visible`, `scrolled`, `fill`, `role`, `raised`, `path` |
| `caret-clipped` | A settled focused input whose `caret` extends more than `1.5 pt` past its own `rect`, or past its `visible` clip or the window while at rest (`scrolled == [0, 0]`). | `focused`, `caret`, `rect`, `visible`, `scrolled`, viewport `(w, h)` |
| `unnecessary-ellipsis` | A single-line truncated text (`!wrap && truncate && text_cut`) whose parent row (or outer row around an unstyled wrapper) still has more than `1.5 pt` of unused horizontal space, an empty flex spacer wider than `24 pt`, or more than `24 pt` of excess gap right after the item. | `wrap`, `truncate`, `text_cut`, `rect`, `inset`, `scroll_axes`, `raised`, `role`, `fill`, `path` |
| `text-hygiene` | Present non-editable text containing `U+FFFD`, control characters other than `\n`, `\r`, or `\t`, or (outside `code` elements) unformatted `{}` / `{:?}` / `{:#?}` placeholders or trailing spaces/tabs. | `text`, `role`, `caret`, `path` |

## Filtering normal UI patterns

Real UI trees contain invisible probes, inline spans, scroll containers, composite icons, and popups.
Each rule filters those patterns out before reporting a violation:

| Tree pattern | How the linter handles it |
| --- | --- |
| Hidden, mid-transition, or scrolled-out nodes | `candidate()` skips elements with `opacity <= 0.01`, width or height `<= 0.5 pt`, `virtual_extent`, or `exiting`, `moving`, or `revealing` flags. Elements with empty `visible` area stay in `present()` when a non-scrolling clip cut them to zero while every scroll viewport above them still overlaps them; rows scrolled out of a scroll viewport are skipped. `duplicate-key` and `focus-occluded` run before `candidate()` so zero-size or transparent mounted duplicates and invisible focused nodes still fail, while exiting elements stay exempt. |
| Inline rich-text spans | `is_inline_span()` skips `#link-N` and `#mark-N` children so links and speed-search highlights do not collide with their host text. |
| Stretched rows, short boxes, and ellipsis | `rune-element-info.patch` (#289) reads `text_size`, `inset`, `wrap`, `truncate`, and `text_cut` from `Node::text_layout`. A 13 pt label stretched to a 24 pt row passes, a 6 pt box catches `9.5 pt` vertical spill without needing a clip, `.truncate()` exempts intentional elision, and `unnecessary-ellipsis` checks single-line (`!wrap`) truncated labels for leftover row space while leaving `max_lines(N)` paragraph clamps alone. |
| Unkeyed icons and cover-cropped icon layers | `Icons` marks drawn icon elements with `.role("icon")` (which AccessKit omits when unkeyed and unlabelled, preserving parity trees). `clip`, `escape`, and `offscreen` check every drawn icon, while `clip` and `offscreen` exempt partial cover crops inside a composite `icon`/`image` canvas (`IconScale::FillArea`) and still flag sub-layers cut `100%` outside the icon box (#309). |
| Scroll viewports and interior vs window clips | `clip` compares each cut edge against scrolling vs non-scrolling `clips` ancestors, exempting cuts along active `scroll_axes` while still flagging perpendicular cuts and fixed `clip_rounded` / `clip_fade` boxes inside scrolled lists. `offscreen` clamps against scroll clips and interior clips, while looking past window-sized or overflowing fixed clips so a root `clip_rounded` cannot hide offscreen controls. `focus-occluded` and `caret-clipped` skip visibility-clip checks when the user scrolled a focused field out of view (`scrolled != [0, 0]`). |
| Single rule per cut or window edge | When `clip` cuts an element completely to zero visible area, or when `clip` or `offscreen` already reports at least the same excess on a text element, `text-overflow` is suppressed so one layout defect needs only one `allowed_lint.json` entry. |
| Popups, composite controls, and raised overlays | `*__layer` popup roots and `El::raise` (`raised == true`) subtrees form separate paint layers for `text-overlap`, `control-overlap`, and `focus-occluded`, so a combo-box menu, tooltip, or speed-search box over its focused opener stays clean while an open modal `dialog` or `alertdialog` behind which focus remained is flagged. `control-overlap` also skips ancestor-descendant pairs (such as a `tab` around its close `button`, or a `segmented_control` row around its `radio` segments) and transparent `group` focus-backing proxies pinned to a shared composite wrapper (such as `tab_strip` and `slider`). |
| Editable fields and code samples | `text-hygiene` skips `textbox`, `searchbox`, `caret`-bearing inputs, and `SpeedSearchArea.Input` queries so user-typed trailing spaces do not fail, and skips `{}` / trailing-whitespace checks on `code` nodes while still rejecting `U+FFFD` and control characters everywhere. |

## What `rune-element-info.patch` adds and what remains

`rune-element-info.patch` (tracked by Rune request #289; see [RUNE_PATCHES.md](RUNE_PATCHES.md)) adds
the layout and clip fields the eleven rules need on `ElementInfo`, while leaving paint-stack fields
for runtime checks:

| Needed by linter | On `ElementInfo` (with `rune-element-info.patch`, #289) | Still absent from `ElementInfo` |
| --- | --- | --- |
| Box geometry and clipping | `rect`, `inset`, `visible`, `scrolled`, `scrolling`, `clips`, `scroll_axes`, `virtual_extent`, `parent` | Whether a clip edge draws a soft fade (`clip_fade`) vs a hard cut |
| Text and caret layout | `text`, `text_style`, `text_size`, `wrap`, `truncate`, `text_cut`, `text_color`, `caret` | Per-line boxes on multi-line wrapped paragraphs |
| Layering | `raised`, tree order, `parent` | Modal backdrop bounds |
| Semantics and paint | `key`, `path`, `role`, `label`, `fill`, `opacity`, `focusable`, `focused`, `inert` | Inherited painted background behind transparent text and resolved cursor icon |

## Remaining candidate checks

Issue #278 and the static-lint audit (#314, #315) track checks that read painted `Instance` quads,
AccessKit JSON, or multi-frame deltas beyond a single `ElementInfo` slice:

| Candidate | Status | Why |
| --- | --- | --- |
| Paint-stream and AccessKit checks (#314) | Planned | Border overpaint, unnamed controls, input roles, tiny hit targets, icon bitmap scale, and painted text contrast read `Runtime::instances` and `Runtime::accessibility_json()`. |
| Cross-scene and 1x scale coverage (#315) | Planned | Forced fixture scenes, `1.0x` scale, unvisited showcase popups, and hover layout stability run across multiple frames or scale factors. |

## Where it runs

1. **Showcase (`cargo test`).** `showcase::tests::every_showcase_page_passes_layout_lint` lints all 25 sections across all three themes at `720x420`, `720x600`, and `960x640`, plus all 47 `SCENES` at `720x420` and `960x640` (319 frames).
2. **Fixtures (`cargo test` and `./run_parity.sh`).** `tests::fixtures_pass_layout_lint` lints every fixture's `normal` frame and every scenario `snap`, writing `out/rune/<fixture>/lint.json`.
3. **Parity report (`out/report.json`).** `parity` reads `out/rune/<fixture>/lint.json`, adds a `lint` check per fixture with each problem's `element_key` and `path`, and records applied entries under `allowed_lint`.
4. **Nightly CI and `bump_rune.py`.** `ci/nightly_summary.py` counts `lint` checks in the nightly summary, and `tools/bump_rune.py` checks `allowed_lint` status alongside `allowed_differences`.

Running the linter across the showcase caught unwrapped captions on six pages (including `7.5 pt`
spills on Combo boxes and Tooltips at `720 pt` width), missing vertical scrolling on the content
pane at `720x420`, horizontal overflow on Icons and Icon keys (`5 pt` and `35 pt`), and fixed-width
captions on Lists and Speed search that wrapped early even in wide windows.

## Allowed lint ledger

When Ruwel copies an upstream Jewel quirk that trips a lint rule, `parity/allowed_lint.json` records
that specific control and bound:

```json
{
  "id": "sliders-zero-cap-overhang",
  "scope": "fixture",
  "rule": "escape",
  "target": {
    "fixture": "sliders",
    "scene": "real_sl_*",
    "key": "sl_fill"
  },
  "allow": { "max_overflow_pt": 2.0 },
  "reason": "Jewel's filled slider line ends half a thumb before the thumb centre, so at value 0 its round cap overhangs the left edge by 2 pt.",
  "owner": "#290"
}
```

`LintLedger` enforces the same rules as `parity/allowed_differences.json`:

- Every entry names a `scope` (`fixture` or `showcase`), `rule`, `target` (`fixture`, `scene`, and `path` or `key` for fixtures; `scene` and `path` or `key` for showcase, with `*` wildcards), `allow` (`{ "max_overflow_pt": N }` with `N > 0` for geometric rules, or `{}` for categorical rules in `BOOLEAN_RULES`: `duplicate-key`, `focus-occluded`, and `text-hygiene`), one-line `reason`, and a dedicated open `owner` issue (never a broad epic). Prefer explicit keys (`key`) over positional `#0/#1` paths so layout refactors do not silently retarget an allowance.
- An entry that matches nothing, or whose `max_overflow_pt` is smaller than the measured `overflow_pt`, fails the run.
- `tools/check_owners.py` checks on every run and in nightly CI that every `owner` in `parity/allowed_lint.json` is an open GitHub issue.

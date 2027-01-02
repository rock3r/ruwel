# Layout linter for Rune trees

`rune-intui/src/ruwel/layout_lint.rs` checks settled Rune frames for UI, layout, paint, and
accessibility bugs without an oracle. The parity harness compares controls with Jewel, yet showcase
pages have no Jewel twin. A bug that matches on both sides, or sits outside a keyed control, also
needs a direct check.

`lint(&[ElementInfo], viewport)` checks eleven geometric and structural tree rules on synthetic or
recorded `ElementInfo` slices. `lint_runtime(&Runtime<S>, viewport)` runs those eleven rules plus
seven checks over `Runtime::instances` and `Runtime::accessibility_json()`.
`lint_hover_stability(rest, hovered)` compares non-popup element boxes across two settled frames so
hover states cannot shift layout. None of these entry points needs a GPU, window, or screenshot, so
`cargo test` runs every check headlessly on any OS.

```mermaid
flowchart LR
    fx["Fixtures<br/>normal + S::SCENES + normal@1x + snaps"] --> lr["layout_lint::lint_runtime<br/>11 tree + 7 paint/a11y rules"]
    sc["Showcase<br/>26 pages + 51 scenes + popups<br/>at 1x and 2x"] --> lr
    sc --> hs["layout_lint::lint_hover_stability<br/>hover-shift <= 0.5 pt"]
    els["Runtime::elements()"] --> lr
    els --> hs
    inst["Runtime::instances"] --> lr
    a11y["Runtime::accessibility_json()"] --> lr
    lr --> json["out/rune/&lt;fixture&gt;/lint.json"]
    json --> par["parity binary<br/>out/report.json"]
    allow["parity/allowed_lint.json<br/>reason + open owner"] --> lr
    allow --> par
```

## Active rules

Each violation reports its `rule`, `element_key` (`El::key`, when set), `key` (display name with
nearest keyed ancestor and quoted text), `path`, `text`, `overflow_pt` in window points (`0.0` on
categorical rules in `BOOLEAN_RULES`), and `detail`. Geometric comparisons use `TOL = 1.5 pt` for
sub-pixel rounding and 1 pt borders. Every rule has unit tests in `layout_lint::tests` with both
clean frames and frames built to break it.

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
| `border-overpaint` | Clipped child rect, gradient, glyph, or image in `rt.instances` whose effective clip sits flush with a clipped ancestor's outer border edge instead of being inset by that border, and whose visible pixels intrude into the border strip without a later border redrawing on top (#243, #312). | `rt.instances` (`KIND_RECT`, `KIND_GRADIENT`, `KIND_GLYPH`, `KIND_IMAGE`, `KIND_LAYER`), `rect`, `clips`, `raised`, `path` |
| `a11y-unnamed-control` | Enabled AccessKit control (`button`, `default-button`, `check-box`, `radio-button`, `combo-box`, `tab`, `link`, `slider`, or `switch`) whose resolved accessible `name` is missing or whitespace-only. | `rt.accessibility_json()` (`role`, `name`, `states`, `key`, `bounds`), `elements()` |
| `a11y-input-role` | AccessKit `multiline-text-input` whose height is `32 pt` or less (a single-line text field missing `El::single_line`). | `rt.accessibility_json()` (`role`, `bounds`), `elements()` |
| `tiny-hit-target` | Enabled AccessKit interactive control whose target box is smaller than `12x12 pt` on either axis. | `rt.accessibility_json()` (`role`, `states`, `bounds`), `elements()` |
| `icon-raster-mismatch` | Visible `KIND_IMAGE` instance whose drawn pixel size (`rect[2..4]`) stretches its source atlas texels (`uv[2..4]`) by more than `1.25x` on either axis (such as a `1x` bitmap drawn on a `2x` display). | `rt.instances` (`KIND_IMAGE`, `rect`, `uv`, `clip`), `rt.env.scale`, `elements()` |
| `icon-pixel-grid` | Visible `1:1` icon (`KIND_IMAGE` with matching texel size, or unrotated `1:1` `KIND_GLYPH` icon) whose device-pixel origin sits more than `0.2 px` away from an integer pixel coordinate. | `rt.instances` (`KIND_IMAGE`, `KIND_GLYPH`, `rect`, `uv`, `params`), `rt.env.scale`, `elements()` |
| `invisible-text-contrast` | Enabled, non-placeholder text whose WCAG relative-luminance contrast against the composited background at its glyph midpoint is below `1.9:1` (calibrated below Int UI's `2.09:1` dark dimmed-text token). | `rt.instances`, `rt.clear_color()`, `rt.srgb_blend()`, `rt.accessibility_json()`, `text_color`, `visible` |
| `hover-shift` | Non-popup element whose settled `rect` shifts by more than `0.5 pt` on any `[x, y, w, h]` component between `rest` and `hovered` in `lint_hover_stability`. | `rect`, `key`, `path`, `role`, `text`, `raised`, `exiting`, `virtual_extent` |
| `stale-image` | An `async_image` inside `memo_pure` that Rune reused although its slot had moved on, so the memo's props lack `slot.revision()` (#634). Debug builds only. | the last commit's `memo_pure` calls |

## Rules for any Rune tree, and for Ruwel's components

All rules but one read only what Rune has for each element, such as its place, role, text and clips. So they work with an app that draws
its own controls. They know Ruwel's components in three places:

| What they know | Rules | In a tree without Ruwel's components |
| --- | --- | --- |
| A key that ends with `__layer` is the layer of a popup in the window (`ruwel::popup::layer_key`) | `text-overlap`, `control-overlap`, `focus-occluded`, `border-overpaint`, `clip`, `offscreen`, `hover-shift` | A popup that the app draws itself needs `El::raise`. Without it, what is over other elements counts as an overlap |
| A key that ends with `.search_input` is the speed search of a list or tree (`ruwel::derived_keys`) | `text-hygiene` | Text that the user types belongs in an element with the role `textbox` or `searchbox`. Then the rule skips it |
| `async_image` | `stale-image` | The rule finds nothing |

An app must not end its own keys with `__layer` or `.search_input`.

## Filtering normal UI patterns

Real UI trees contain invisible probes, inline spans, scroll containers, composite icons, isolated
compositor layers, and popups. Each rule filters those patterns out before reporting a violation:

| Pattern | How the linter handles it |
| --- | --- |
| Hidden, mid-transition, or scrolled-out nodes | `candidate()` skips elements with `opacity <= 0.01`, width or height `<= 0.5 pt`, `virtual_extent`, or `exiting`, `moving`, or `revealing` flags. `present()` also skips what is inside an `animated_section` that is opening or closing, which clips its content on purpose: the section carries a trace name while it moves (#694), and one that cuts its content at rest still fails. It skips the copy of a popup's content that the window lays out only to measure it, which has a trace name too. Elements with empty `visible` area stay in `present()` when a non-scrolling clip cut them to zero while every scroll viewport above them still overlaps them; rows scrolled out of a scroll viewport are skipped. `duplicate-key` and `focus-occluded` run before `candidate()` so zero-size or transparent mounted duplicates and invisible focused nodes still fail, while exiting elements stay exempt. |
| Inline rich-text spans | `is_inline_span()` skips `#link-N` and `#mark-N` children so links and speed-search highlights do not collide with their host text. |
| Stretched rows, short boxes, and ellipsis | Rune's `ElementInfo` (#289) reads `text_size`, `inset`, `wrap`, `truncate`, and `text_cut` from `Node::text_layout`. A 13 pt label stretched to a 24 pt row passes, a 6 pt box catches `9.5 pt` vertical spill without needing a clip, `.truncate()` exempts intentional elision, and `unnecessary-ellipsis` checks single-line (`!wrap`) truncated labels for leftover row space while leaving `max_lines(N)` paragraph clamps alone. |
| Unkeyed icons and cover-cropped icon layers | `Icons` marks drawn icon elements with `.role("icon")` (which AccessKit omits when unkeyed and unlabelled, preserving parity trees). `clip`, `escape`, and `offscreen` check every drawn icon, while `clip` and `offscreen` exempt partial cover crops inside a composite `icon`/`image` canvas (`IconScale::FillArea`) and still flag sub-layers cut `100%` outside the icon box (#309). |
| Scroll viewports and interior vs window clips | `clip` compares each cut edge against scrolling vs non-scrolling `clips` ancestors, exempting cuts along active `scroll_axes` while still flagging perpendicular cuts and fixed `clip_rounded` / `clip_fade` boxes inside scrolled lists. `offscreen` clamps against scroll clips and interior clips, while looking past window-sized or overflowing fixed clips so a root `clip_rounded` cannot hide offscreen controls. `focus-occluded` and `caret-clipped` skip visibility-clip checks when the user scrolled a focused field out of view (`scrolled != [0, 0]`). |
| Single rule per cut or window edge | When `clip` cuts an element completely to zero visible area, or when `clip` or `offscreen` already reports at least the same excess on a text element, `text-overflow` is suppressed so one layout defect needs only one `allowed_lint.json` entry. |
| Popups, composite controls, and raised overlays | `*__layer` popup roots and `El::raise` (`raised == true`) subtrees form separate paint layers for `text-overlap`, `control-overlap`, `focus-occluded`, and `border-overpaint`, so a combo-box menu, tooltip, or speed-search box over its focused opener stays clean while an open modal `dialog` or `alertdialog` behind which focus remained is flagged. `control-overlap` also skips ancestor-descendant pairs and transparent `group` focus-backing proxies pinned to a shared composite wrapper. |
| Editable fields and code samples | `text-hygiene` skips `textbox`, `searchbox`, `caret`-bearing inputs, and speed search queries (keyed `<list_key>.search_input`, `ruwel::derived_keys`) so user-typed trailing spaces do not fail, and skips `{}` / trailing-whitespace checks on `code` nodes while still rejecting `U+FFFD` and control characters everywhere. |
| Isolated `KIND_LAYER` scopes, banded borders, and unclipped frames | `lint_instances` maintains a stack of `(effective_clip, effective_opacity)` across `KIND_LAYER`..`KIND_LAYER_END`, ignores `bands::push_ring` shadow/border hole quads (`uv[2] < 0`), strips the 1-texel transparent atlas apron on fractional `KIND_GLYPH` icons (`uv[2] > 0`), checks `border-overpaint` only on clipped containers whose child clip forgot to inset past the border, and passes containers that redraw an overlay border after their children. |
| Disabled controls, multi-line editors, and non-uniform backdrops | `lint_a11y` propagates `"disabled"` down the AccessKit subtree so disabled buttons, checkboxes, and their labels are skipped by `a11y-unnamed-control`, `tiny-hit-target`, and `invisible-text-contrast`. Multi-line editors taller than `32 pt` pass `a11y-input-role`. `invisible-text-contrast` composites translucent fills, gradients and the text as the pipeline blends them, in sRGB under `srgb_blend` and in linear light otherwise, and takes the luminance in linear light (#489); it checks rounded corner arcs, and skips text painted over images, radial gradients, backdrop blurs, or custom shader effects unless a later opaque fill covers the sample point. |
| Hover ornaments and hover-triggered popups | `lint_hover_stability` skips `*__layer` and `El::raise` subtrees and groups unkeyed children by `(parent_path, role, text)` so a pinned hover underline (such as `link`'s) inserted before a trailing icon never mispairs the icon with the underline. |

## What `ElementInfo` gives and what `lint_runtime` reads directly

Rune's `ElementInfo` (Rune request #289, which Rune took; it was `rune-element-info.patch` until
Rune 4918969f) has the layout and clip fields the eleven tree rules need on `ElementInfo`, while `lint_runtime` reads
paint-order quads and resolved AccessKit nodes directly from `Runtime` with no extra Rune patches:

| Needed by linter | Source |
| --- | --- |
| Box geometry and clipping | `ElementInfo`: `rect`, `inset`, `visible`, `scrolled`, `scrolling`, `clips`, `scroll_axes`, `virtual_extent`, `parent` |
| Text and caret layout | `ElementInfo`: `text`, `text_style`, `text_size`, `wrap`, `truncate`, `text_cut`, `text_color`, `caret` |
| Layering | `ElementInfo`: `raised`, tree order, `parent`; `Runtime::instances`: `KIND_LAYER`..`KIND_LAYER_END` |
| Semantics and paint | `ElementInfo`: `key`, `path`, `role`, `label`, `fill`, `opacity`, `focusable`, `focused`, `inert`; `Runtime::accessibility_json()`; `Runtime::instances`, `clear_color()`, `srgb_blend()` |

## Where it runs

1. **Showcase (`cargo test`).** `showcase::tests::every_showcase_page_passes_layout_lint` runs `lint_runtime` across all 26 sections in all three themes at `720x420`, `720x600`, and `960x640` (`2.0x`), all 51 `SCENES` at `720x420` and `960x640` (`2.0x`), all 26 sections x 3 themes and 51 `SCENES` at `720x420` (`1.0x`), and open nested submenus, edge-flipped context menus, and all six tooltips in Light and Dark at `1.0x` and `2.0x` (`497` frames). `showcase_spec()` enforces `min_size = Some((720.0, 420.0))` so live desktop windows never shrink below the minimum linted viewport, and `showcase::tests::hovering_showcase_controls_keeps_layout_stable` moves the pointer across interactive controls on all 26 pages and checks `lint_hover_stability`.
2. **Fixtures (`cargo test` and `./run_parity.sh`).** `tests::fixtures_pass_layout_lint` runs `lint_runtime` on every fixture's `normal` frame (`2.0x`), every forced scene in `Spec::SCENES` (`2.0x`), `normal@1x` (`1.0x`), and every scenario `snap`, writing `out/rune/<fixture>/lint.json`.
3. **Parity report (`out/report.json`).** `parity` reads `out/rune/<fixture>/lint.json`, adds a `lint` check per fixture with each problem's `element_key` and `path`, and records applied entries under `allowed_lint`.
4. **Nightly CI and `bump_rune.py`.** `ci/nightly_summary.py` counts `lint` checks in the nightly summary, and `tools/bump_rune.py` checks `allowed_lint` status alongside `allowed_differences`.

Running the linter across the showcase and fixtures caught unwrapped captions on six showcase pages,
missing vertical scrolling on the showcase content pane at `720x420`, horizontal overflow on Icons
and Icon keys (`5 pt` and `35 pt`), `1 pt` popup and code-sample border overpaint by flush scroll
content (#312), unnamed button roles on interactive wrappers and missing `single_line` on
`text_field` (#311), unlabelled root press catchers in `scrolled_popups` and `text_context_menu`,
and unnamed bare checkboxes in `checkboxes` (#323).

## Allowed lint ledger

When Ruwel copies an upstream Jewel quirk or carries an intentional showcase contrast demo that
trips a lint rule, `parity/allowed_lint.json` records that specific control and bound:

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

`LintLedger` enforces the same rules as the allowed differences in `parity/allowed/`:

- Every entry in `parity/allowed_lint.json` names a `scope` (`fixture` or `showcase`), `rule`, `target` (`fixture`, `scene`, and `path` or `key` for fixtures; `scene` and `path` or `key` for showcase, with `*` wildcards), `allow` (`{ "max_overflow_pt": N }` with `N > 0` for numeric rules, or `{}` for categorical rules in `BOOLEAN_RULES`: `duplicate-key`, `focus-occluded`, `text-hygiene`, `a11y-unnamed-control`, `a11y-input-role`, `invisible-text-contrast`, `stale-image`, and the rules of the [accessibility check](testing-apps.md#accessibility)), one-line `reason`, and a dedicated open `owner` issue (never a broad epic). Prefer explicit keys (`key`) over positional `#0/#1` paths so layout refactors do not silently retarget an allowance.
- An entry that matches nothing, or whose `max_overflow_pt` is smaller than the measured `overflow_pt`, fails the run.
- The scope `app` is for the file of an app that tests its layout with `ruwel-test`
  ([testing-apps.md](testing-apps.md)). Its `target` has only a `path` or a `key`, its `owner` is any text, and an entry
  that matches nothing is not reported.
- `tools/check_owners.py` checks on every run and in nightly CI that every `owner` in `parity/allowed_lint.json` is an open GitHub issue.

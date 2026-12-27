# Theme, Color Blending, and Layout Geometry

## Contents
- [Using `Theme` Tokens in Light and Dark Modes](#using-theme-tokens-in-light-and-dark-modes)
- [Blending Differences Between Screen and Headless Runs](#blending-differences-between-screen-and-headless-runs)
- [Preventing Double Borders and Clipped Geometry](#preventing-double-borders-and-clipped-geometry)
- [Fonts, Line Trim, and DPI-Safe Icons](#fonts-line-trim-and-dpi-safe-icons)

---

## Using `Theme` Tokens in Light and Dark Modes

- Read all surface, border, text, caption, divider, error, and focus colors from `&Theme` (`t.global_colors.panel_background`, `t.global_colors.borders.normal`, `t.global_colors.outlines.{focused,error}`, `t.global_colors.text.{normal,disabled,info,error}`, `t.content_color`). Remove hardcoded fallback hex constants from view functions.
- Do not change a `Theme` token that matches Jewel only because a contrast check flags it. The tokens are Jewel's values, and Jewel is the reference. Change your own colors instead, or record the difference from Jewel with its reason.
- Render and check every screen in both `Theme::light()` and `Theme::dark()`. Low-contrast mistakes and theme-specific colors often fail in only one mode.
- When a Jewel component is not in `ruwel` yet (such as `OnOffButton`, `#445`), build it from existing `&Theme` tokens (`t.global_colors`, `t.button`, `t.horizontal_progress_bar`, `ComponentState::choose` and `choose_border`) so light and dark themes work together.

## Blending Differences Between Screen and Headless Runs

- On-screen `rune::App` windows set `srgb_blend: true` and blend translucent colors in sRGB space, like Compose and browsers.
- Headless `rune::Runtime`, `rune::render::Renderer`, and `rune::native_surface::SurfaceRenderer` default to linear-light blending (`#446` tracks making sRGB blending the default everywhere). See [../../rune/references/color-and-testing.md](../../rune/references/color-and-testing.md) for linear sRGB `Color` construction and headless `srgb_blend` setup.
- Because of this difference, a contrast failure seen only in a headless screenshot may not occur on screen. Conversely, a low-alpha black or white overlay tuned in one mode changes brightness in the other.
- Prefer opaque `&Theme` surface, border, and text tokens because they look identical in both blend modes.
- When you must draw a translucent color over an opaque backdrop in linear-light mode (`!rune::theme::blends_srgb()`), pass it through `rune::theme::for_blend(color, backdrop)`. When comparing headless screenshots to on-screen windows, keep `rt.set_srgb_blend(...)` and `renderer.set_srgb_blend(...)` aligned.

## Preventing Double Borders and Clipped Geometry

- **Do not stack frames around framed widgets:** Controls such as `TextField`, `segmented_control`, and outlined buttons already draw their own background, corner radius, border, and focus outline. Placing them inside another `.border(...)` or tinted row creates two visible borders and changes the background shade.
- **Keep border overlays off text (`border-overpaint`):** When drawing a border layer with `.pin(...)`, inset child text past the border width or put the border on an `inert().a11y_hidden()` sibling outside the padded content.
- **Give editable fields vertical room (`caret-clipped`):** Set container height and vertical padding from `t.global_metrics.row_height` or `t.text_field.metrics` so ascenders, descenders, and carets never touch the border stroke at 1x or fractional scales.
- **Prevent silent text clipping (`text-overflow`, `unnecessary-ellipsis`):** Give flexible labels `.grow(1.0)` and `.min_w(0.0)` instead of tight fixed widths that truncate single lines early.

## Fonts, Line Trim, and DPI-Safe Icons

- **Fonts:** Initialize windows with `ruwel::fonts::text_system()` and headless tests with `ruwel::fonts::runtime(...)` (`FAMILIES = ("Inter", "JetBrains Mono")`). Use `.font(t.body()).rounded_lines().trim_lines()` (`.trim_lines()` is a **Ruwel patch**) on UI labels so vertical alignment matches Jewel rows.
- **Align mixed text sizes by baseline:** Where Compose has a `Row` with `Modifier.alignByBaseline()` on its children, such as a label column beside samples in other text styles (Jewel's Typography showcase), use `row().items_baseline()` (Rune's own since 3c430c61). Top or bottom alignment leaves the smaller text off by the difference of the ascents or descents. A row takes its baseline from the highest of its children that have one (`#570`), so a checkbox, a radio button or any control that starts with an icon lines up by its label's text.
- **One child by baseline:** In a row that centres or tops its children, put `.self_baseline()` on each child that Compose aligns by baseline; the others keep the row's alignment. Each text needs `.rounded_lines().trim_lines()` for its baseline to land where Compose puts it, and a box takes its first child's baseline.
- **A text as wide as Compose's (`#569`):** Compose's `Text` is as wide as its text, or as wide as its constraint once it wraps. Put the text in a column that starts at its content's width and shrinks to the space left: `row().grow(1.0).min_w(0.0).child(col().key(k).shrink().child(wrapping_text(style, scale, s)))`. A `w_full()` text is always the full width, and a column with `items_start()` takes the longest wrapped line's width instead of Compose's. The showcase's Typography page (`rune-intui/showcase/src/showcase/typography.rs`) does this.
- **Icons and DPI scale:** Pass the active window `scale` to `Icons` helpers and size icons to integer pixel multiples that pass `ruwel::layout_lint` (`icon-pixel-grid`, `icon-raster-mismatch`). Do not stretch small bitmap icons across mismatched DPI scales.

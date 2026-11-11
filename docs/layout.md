# Layout containers, tabs and status components

This page covers Ruwel's ports of the components in epic #10: what each one draws, how it is used,
and how it is tested against Jewel. It grows as the epic's sub-issues land.

## Dividers

A divider is a thin line that separates content. Ruwel's `divider` is Jewel's `Divider`:

```rust
divider(t, Orientation::Horizontal).w(240.0)
divider(t, Orientation::Vertical).h(24.0)
divider_with(t, Orientation::Horizontal, DividerLook { start_indent: Some(16.0), ..Default::default() }).w(240.0)
```

`divider` takes the theme's look. `divider_with` changes the colour, the thickness or the start
indent, as Jewel's `color`, `thickness` and `startIndent` parameters do. A field left as `None` takes
the theme's value. The caller gives the divider its length, with `.w(...)` for a horizontal divider
and `.h(...)` for a vertical one, as a Jewel caller does with its modifier.

### What a divider draws

A divider's style is `theme.divider`, which follows Jewel's `IntUiDividerStyling`: a line 1 point
thick, gray 12 (`#EBECF0`) in the light theme and gray 1 (`#1E1F22`) in the dark theme, with no
start indent. These are the same colours as the theme's normal border.

The start indent is space at the start of the divider, inside the length the caller gives it. The
indent is not coloured. Jewel adds the indent as start padding whatever the orientation, so a
vertical divider with an indent is wider than its line, and Ruwel does the same.

Jewel hides a divider from accessibility tools. Ruwel's divider has no role or name, and takes no
input or focus.

![Dividers in a light and a dark block: a horizontal one, a vertical one, one with a start indent, and a thick blue one](img/dividers.png)

### How dividers are tested

The `dividers` parity fixture shows the dividers in the image above, in a light block and a dark
block. Jewel hides each divider from the semantics tree, so on both sides each divider sits in a
keyed element that wraps it exactly. The parity run compares those elements' bounds and pixels with
Jewel's. Its scenario, `no_input`, moves the pointer over a divider, clicks one and presses Tab. It
checks that nothing takes focus, and that the dividers draw the same with the pointer over them.

The theme comparison checks `theme.divider` against Jewel's styling dump, which records
`JewelTheme.dividerStyle`. A unit test in `rune-intui/src/ruwel/divider.rs` checks the theme's values.

The showcase's Layout page has a horizontal divider, one with a start indent and a vertical one.

## Group headers

A group header is the title of a section, followed by a divider that fills the rest of the row.
Ruwel's `group_header` is Jewel's `GroupHeader`:

```rust
group_header(t, "General", true, None, None)
group_header(t, "Appearance", true, Some(start_icon), Some(end_link))
```

The third argument is `enabled`. The last two are optional components before the title and after
the divider, as Jewel's `startComponent` and `endComponent`.

### What a group header draws

A group header's style is `theme.group_header`, which follows Jewel's `IntUiGroupHeaderStyling`.
The row centres its children vertically and spaces them by the style's indent, 8 points. A start
component sits in a 16-point square, and an end component in a row 16 points high. The title uses
the default text style. The divider is 1 point thick: gray 12 (`#EBECF0`) in the light theme and
gray 3 (`#393B40`) in the dark theme.

A disabled group header uses the style's disabled divider colour, which Int UI sets to the same
colour. Its title does not change: Jewel passes `enabled` only to the divider, and Ruwel does the
same. A group header takes no input or focus. Accessibility tools see its title as text.

![Group headers in a light and a dark block: General, Appearance with a blue square before it and a red one after it, and a disabled Advanced](img/group-headers.png)

### How group headers are tested

The `group_headers` parity fixture shows the headers in the image above, in a light block and a
dark block. The start and end components are plain coloured squares on both sides, so the check is
about the header's own layout. The parity run compares the headers' trees and pixels with Jewel's.
Its scenario, `no_input`, moves the pointer over a header, clicks one and presses Tab. It checks that
nothing takes focus and that the headers draw the same.

The theme comparison checks `theme.group_header` against Jewel's styling dump, which records
`JewelTheme.groupHeaderStyle`. A unit test in `rune-intui/src/ruwel/group_header.rs` checks the
theme's values.

The showcase's Layout page has a group header and a disabled one.

## Info text

Info text is secondary text, such as a hint under a field or the time of the last save. Ruwel's
`info_text` is Jewel's `InfoText`:

```rust
info_text(t, "Saved 2 minutes ago")
info_text(t, "Changes apply after the IDE restarts.").w(240.0)
```

### What info text draws

Info text uses the theme's info text colour, `global_colors.text.info` (gray 7, `#818594`), and the
`medium` typography: Inter 12 on a 15-point line. It wraps at the width its parent gives it, as
Jewel's text does by default. It takes no input or focus, and accessibility tools read it as text.

![Info texts in a light and a dark block: Saved 2 minutes ago, and a sentence that wraps onto three lines](img/info-texts.png)

### Where Ruwel differs from Jewel

One line of info text is as tall as Jewel's, 14.5 points (see "Rune adjustments" in `THEME.md`).
Text that wraps is shorter by up to a point. Compose spaces its lines by the full 15-point line
height and trims only the leading above the first line and below the last. Rune spaces its lines by
the trimmed height of a single line. Three lines are 44.5 points in Jewel and 43.5 in Ruwel. The
words wrap in the same places and draw the same pixels. The difference goes away with
anomalyco/rune#107.

### How info text is tested

The `info_texts` parity fixture shows the texts in the image above, in a light block and a dark
block: a short text and one that wraps in a 160-point column. The parity run compares their trees
and pixels with Jewel's. The wrapping text's height is an allowed difference, for the reason above.
Its scenario, `no_input`, moves the pointer over the texts, clicks one and presses Tab, and checks
that nothing takes focus.

The tests in `rune-intui/src/ruwel/theme/global.rs` check the line box for Inter 13 and Inter 12
against Compose's height at each display scale.

The showcase's Layout page has an info text that wraps.

## Badges

A badge is a small pill with a short label, such as "New" or "Beta". Ruwel's `badge` is Jewel's
`Badge`:

```rust
badge(s, cx, t, "beta", "Beta", &t.badge.purple_secondary, true, None)
badge(s, cx, t, "new", "New", &t.badge.blue_secondary, true, Some(|s| s.show_whats_new()))
```

The style is one of `theme.badge`'s six: `blue`, `blue_secondary` (Jewel's default), `green`,
`green_secondary`, `purple_secondary` and `gray_secondary`. The second-to-last argument is
`enabled`. The last is the action: a badge with one is a button, and a badge with `None` only shows
its label.

### What a badge draws

A badge's style follows Jewel's `IntUiBadgeStyling`. It is at least 16 points tall, with 6 points of
padding on each side, and fully rounded. Its label uses the `small` typography, Inter 11. The plain
styles fill the pill with an accent colour and draw the label in white (in the light theme) or near
black (in the dark theme). The secondary styles fill it with a translucent tint and draw the label
in a darker or lighter shade of the same colour. A disabled badge uses the shared disabled colours
in every style. Hover and press do not change the colours.

![Badges in a light and a dark block: New, Blue, Green, Done, Beta, Old, and a disabled Off](img/badges.png)

### How a badge is activated

A badge with an action is activated the same way as a button. The pointer activates it on release,
and Space or Enter activates it once when the key comes up. Tab reaches it, and the focus outline
appears only when the keyboard moved focus, as in Jewel. A badge without an action, or a disabled
one, takes no input, and Tab skips it.

### How badges are tested

The `badges` parity fixture shows the badges in the image above, in a light block and a dark block.
The parity run compares their trees, their pixels and their behaviour with Jewel's, at rest, with
the clickable badge hovered and pressed, and after Tab focuses it. Its scenario,
`click_and_keyboard`, clicks each kind of badge, then focuses and activates the clickable one from
the keyboard. After every step it compares how many times the badge was activated, and the focus.

The theme comparison checks `theme.badge` against Jewel's styling dump, which records
`JewelTheme.badgeStyle`. A unit test in `rune-intui/src/ruwel/badge.rs` checks the default style.

The showcase's Layout page has one badge in each style, a clickable one and a disabled one.

## Horizontal progress bars

A horizontal progress bar shows how far a task has gone. Ruwel has Jewel's two:

| Ruwel | Jewel | What it is |
| --- | --- | --- |
| `horizontal_progress_bar` | `HorizontalProgressBar` | A bar filled up to `progress`, from 0 to 1. |
| `indeterminate_horizontal_progress_bar` | `IndeterminateHorizontalProgressBar` | A bar with a moving highlight, for a task whose progress is unknown. |

```rust
horizontal_progress_bar(t, 0.3).w(240.0)
indeterminate_horizontal_progress_bar(t, 240.0, elapsed_ms)
```

The caller gives a determinate bar its width, with `.w(...)` or by stretching it. The indeterminate
bar takes its width, and the time in milliseconds since it appeared. Jewel's bar reads that time
from an infinite animation. In Ruwel the app passes it in, for example from the frame clock of its
`poll` hook. So a test can draw any moment of the animation.

### What a progress bar draws

A progress bar's style is `theme.horizontal_progress_bar`, which follows Jewel's
`IntUiHorizontalProgressBarStyling`. The bar is 4 points tall and fully rounded. It draws the track
colour, gray 11 in the light theme and gray 4 in the dark theme. A determinate bar then fills
`progress` of its width from the start edge with the progress colour, blue 4 in light and blue 7 in
dark, as a rounded rectangle with the same corners.

An indeterminate bar draws a gradient over the track, from the base colour to the highlight colour
across 140 points, mirrored to repeat. The pattern moves two highlight widths, 280 points, every
800 milliseconds, then starts again. Jewel gives a progress bar no semantics, so accessibility
tools do not see it, and neither do they see Ruwel's.

![Progress bars in a light and a dark block: empty, at 30 % and full](img/progress-bars.png)

### How progress bars are tested

The `progress_bars` parity fixture shows determinate bars at 0, 30 % and 100 %, in a light block
and a dark block. The parity run compares their bounds and pixels with Jewel's. Its scenario,
`no_input`, moves the pointer over a bar, clicks one and presses Tab, and checks that nothing takes
focus.

The fixture does not show the indeterminate bar yet: its animation never stops, and the parity
harness cannot yet capture both sides at the same moment. A scenario step that holds and advances
the animation clock is tracked in #168. Until then, the tests in
`rune-intui/src/ruwel/progress_bar.rs` check where the highlight is at a given time.

The showcase's Layout page has a bar at 30 % and an indeterminate bar.

## Split layouts

A split layout shows two panes side by side, or one above the other, with a divider between them
that the pointer drags. Ruwel's `horizontal_split_layout` and `vertical_split_layout` are Jewel's
`HorizontalSplitLayout` and `VerticalSplitLayout`:

```rust
horizontal_split_layout(cx, t, scale, SplitKeys { container: "split", handle: "split_handle" }, s.split,
    |s: &mut App, f| s.split = f,
    Panes { first: files, second: editor, first_min: Some(80.0), second_min: Some(120.0) })
    .w(400.0).h(240.0)
```

The split fraction, the first pane's share, lives in the app's state, as Jewel's
`SplitLayoutState` does. The layout reads it, and calls the function it is given with a new
fraction while the divider is dragged. Each pane can have a minimum size in points, and `None` means
no minimum.

### What a split layout draws

The divider is the theme's divider line: 1 point thick, in the divider colour. The panes share the
rest of the length. The first pane takes the split fraction of it, rounded to device pixels, and the
second takes the remainder. A pane is never smaller than its minimum while there is room for both
minimums. When there is not, the panes share the space in the ratio of their minimums.

An invisible handle, 8 points wide, is centred on the divider. Over the handle the pointer shows the
resize cursor, and dragging the handle moves the divider with the pointer until a pane reaches its
minimum. As in Compose, the drag starts once the pointer has moved more than 0.125 points.

![Split layouts in a light and a dark block: a horizontal split and a vertical split, each at half](img/split-layouts.png)

### Where Ruwel differs from Jewel

In Jewel, the divider of a split layout without minimums does not move when it is dragged: its drag
adds the two unspecified minimums as pixels, which gives NaN. Ruwel's divider moves.
`docs/JEWEL_FINDINGS.md` records the bug with a test that shows it.

### Not yet

Moving the divider from the keyboard is a later part of #160.

### How split layouts are tested

The `split_layouts` parity fixture has, in a light block and a dark block, a horizontal split whose
first pane is at least 80 points wide and second at least 120 points, and a vertical split whose
panes are at least 40 points tall. Every split has minimums, so Jewel's divider moves too. The parity
run compares the trees, the pixels and the behaviour with Jewel's. Its scenario, `drag`, drags the
horizontal divider 40 points right, on to the second pane's minimum, then back to the first pane's
minimum, and drags the vertical divider 30 points down. After every step it compares each split's
first pane size in device pixels.

Unit tests in `rune-intui/src/ruwel/split_layout.rs` check the pane sizes, the minimums and the
drag, and that a split without minimums still drags.

The showcase's Layout page has a horizontal split layout.

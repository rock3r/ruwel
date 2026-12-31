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
info_text(t, scale, "Saved 2 minutes ago")
info_text(t, scale, "Changes apply after the IDE restarts.").w(240.0)
```

### What info text draws

Info text uses the theme's info text colour, `global_colors.text.info` (gray 7, `#818594`), and the
`medium` typography: Inter 12 on a 15-point line. It wraps at the width its parent gives it, as
Jewel's text does by default. It takes no input or focus, and accessibility tools read it as text.

![Info texts in a light and a dark block: Saved 2 minutes ago, a sentence that wraps onto three lines, and Configurations in a narrow text, broken after Configura](img/info-texts.png)

### Where Ruwel differs from Jewel

One line of info text is as tall as Jewel's, 14.5 points (see "Rune adjustments" in `THEME.md`), and
text that wraps is spaced as Compose spaces it: three lines are 44.5 points, as in Jewel, and the
words wrap in the same places and draw on the same pixel rows. `info_text` takes the scale for that
(#331).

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
`Badge` without an action, which only shows its label, and `clickable_badge` is Jewel's `Badge`
given an `onClick`, which is a button:

```rust
badge(s, cx, t, "beta", "Beta", &t.badge.purple_secondary, true)
clickable_badge(s, cx, t, "new", "New", &t.badge.blue_secondary, true, |s: &mut App| s.show_whats_new())
```

The style is one of `theme.badge`'s six: `blue`, `blue_secondary` (Jewel's default), `green`,
`green_secondary`, `purple_secondary` and `gray_secondary`. The argument after it is `enabled`. A
clickable badge's action may be a closure that captures what it needs, such as the row the badge is
in (#487):

```rust
clickable_badge(s, cx, t, keys[i], "New", &t.badge.blue_secondary, true, move |s: &mut App| s.open_row(i))
```

### What a badge draws

A badge's style follows Jewel's `IntUiBadgeStyling`. It is at least 16 points tall, with 6 points of
padding on each side, and fully rounded. Its label uses the `small` typography, Inter 11. The plain
styles fill the pill with an accent colour and draw the label in white (in the light theme) or near
black (in the dark theme). The secondary styles fill it with a translucent tint and draw the label
in a darker or lighter shade of the same colour. A disabled badge uses the shared disabled colours
in every style. Hover and press do not change the colours.

![Badges in a light and a dark block: New, Blue, Green, Done, Beta, Old, and a disabled Off](img/badges.png)

### How a badge is activated

A clickable badge is activated the same way as a button. The pointer activates it on release,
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
`JewelTheme.badgeStyle`. The unit tests in `rune-intui/src/ruwel/badge.rs` check the default style, and that each badge
built in a loop runs its own row's action.

The showcase's Layout page has one badge in each style, a clickable one and a disabled one.

## Default banners

A default banner is a message strip for information, success, a warning or an error, with
optional actions. Ruwel's `default_banner` is Jewel's `DefaultInformationBanner`,
`DefaultSuccessBanner`, `DefaultWarningBanner` and `DefaultErrorBanner`:

```rust
default_banner(s, t, icons, scale, BannerKind::Information, "Indexing is paused.",
    &[BannerLink::new("resume", "Resume", |s| s.resume())], None,
    &[BannerIcon::new("close", "Close", AllIconsKeys::General::Close, |s| s.close())])
```

The kind picks the style and the icon. Link actions are links, and icon actions are icon action
buttons, as in Jewel. Build each action with `BannerLink::new` or `BannerIcon::new`; its function may
be a closure that captures what it needs, such as the row the banner is in. Give the banner a width; the text takes what the icon and the actions leave,
and wraps.

### What a default banner draws

A banner's style is `theme.default_banner`, which follows Jewel's `IntUiDefaultBannerStyling`. A
divider in the kind's border colour runs above and below a row with the kind's background and
12 points of padding. The row centres its children vertically: the kind's icon in a 16-point
square, 8 points of space, the text, and then, when there are actions, 8 points of space and the
link actions and the icon actions, 8 points apart. The colours come from the palette: blue for
information, green for success, yellow for a warning and red for an error. The icons are Jewel's:
`General.BalloonInformation`, `Debugger.ThreadStates.Idle` for success, `General.BalloonWarning`
and `General.BalloonError`.

![Default banners in a light and a dark block: information with Resume, Settings and a close icon, success, warning, and error with Retry](img/banners.png)

### The banner More menu

A banner shows up to three link actions. With more, it shows the first two and a "More" dropdown
link whose menu holds the rest, as Jewel's does (#486). The menu runs a link action when an item is
clicked or picked with Enter or Space, and closes. Its state is the app's, as any dropdown link's:
give the banner a `BannerMore` with the More link's key, whether its menu is open, what opening it
does, and the menu's props, anchored to that key. Then show the menu at the window root while it is
open, with the link actions the banner doesn't show:

```rust
let more = BannerMore::new("more", |s: &App| s.more_open,
    |s: &mut App| { s.more_open = true; popup::opened(s, "more_menu") }, more_props());
default_banner(s, t, icons, scale, BannerKind::Error, "The build failed.", &links, Some(&more), &[])
// At the window root:
if s.more_open { root = root.child(popup_menu(cx, s, t, icons, more_props(), more_entries(&links))) }
```

A banner with more than three link actions and no `BannerMore` panics, since the rest could not
be reached. Inline banners take a `BannerMore` the same way.

![Banners with four and five link actions in a light and a dark block: Resume, Settings and More, its menu open over Logs and Help; Update, Skip and More](img/banner-more.png)

### Where Ruwel differs from Jewel

Jewel also hides link actions that do not fit the banner's width, and moves them into its More
menu. Ruwel lets them overflow.

The icon has a name for screen readers: "Information", "Success", "Warning" or "Error". Jewel's has
none, so there the kind of a message is only to see. This holds for inline banners too.

### How default banners are tested

The `banners` parity fixture shows the banners in the image above, in a light block and a dark
block. The parity run compares their trees, their pixels and their behaviour with Jewel's. Jewel's
banner actions come from a small DSL that takes no test tag, so the Jewel fixture gives them derived
keys (#170). Its scenario, `keyboard`, moves focus through the actions with Tab and activates each
one with Space or Enter, and compares the focus and how many times each action ran.

The `banner_more` parity fixture shows a default banner with four link actions and an inline
banner with five, in a light and a dark block, and compares their More links and menus with
Jewel's. Its scenarios, `pointer` and `keyboard`, open each menu with a click and with Enter or
Space, run an item, and close a menu with a click outside it and with Escape.

The tests in `rune-intui/src/ruwel/banner.rs` check each kind's colours and icon, and how many link
actions show. The theme comparison checks `theme.default_banner` and `theme.inline_banner` against
Jewel's styling dump.

The showcase's Layout page has an information banner with an action and a close icon, a warning
banner, and an error banner with four link actions, two of them in its More menu.

## Inline banners

An inline banner is the boxed form of a banner, for a message inside a form or a panel. Ruwel's
`inline_banner` is Jewel's `InlineInformationBanner`, `InlineSuccessBanner`, `InlineWarningBanner`
and `InlineErrorBanner`. It takes the same kinds and actions as `default_banner`, and an optional
bold title:

```rust
inline_banner(s, t, icons, scale, BannerKind::Information, Some("Update available"),
    "Version 2.4 is ready to install.", &links, None, &icon_actions)
```

### What an inline banner draws

An inline banner's style is `theme.inline_banner`, which follows Jewel's
`IntUiInlineBannerStyling` and has the same colours as the default banners. The banner is a box
with the kind's 1-point border, its background and 8-point corners, padded 12 points on every
side. Inside are the kind's icon in a 16-point square, 8 points of space, and a column: the title
in bold, then 8 points of space, the message, and, when there are link actions, 8 points of space
and the links, 16 points apart, wrapping onto more rows when they do not fit.

Icon actions sit in the top corner at the end, 6 points from the banner's top and end edges and 2
points apart. When there are icon actions the box has no end padding, and the title and the message
keep clear of them: the text is narrower by the width of the icons plus 14 points. The link actions
may run under the icons.

Jewel's row of link actions always lays out its "More" dropdown link, which is 16 points tall, even
when it hides it. So the row is 16 points tall and the links sit in its middle. Ruwel gives its row
the same height.

![Inline banners in a light and a dark block: information with a title, Update, Later and a close icon; error with Details; success; and a narrow one whose long words break where the line ends](img/inline-banners.png)

### How inline banners are tested

The `inline_banners` parity fixture shows the banners in the image above, in a light block and a
dark block. The parity run compares their trees, their pixels and their behaviour with Jewel's,
with derived keys for Jewel's actions (#170). Its scenario, `keyboard`, moves focus through the
actions with Tab and activates each one, and compares the focus and how many times each action ran.

The showcase's Layout page has an inline banner with a title, a link action and a close icon.

## Horizontal progress bars

A horizontal progress bar shows how far a task has gone. Ruwel has Jewel's two:

| Ruwel | Jewel | What it is |
| --- | --- | --- |
| `horizontal_progress_bar` | `HorizontalProgressBar` | A bar filled up to `progress`, from 0 to 1. |
| `indeterminate_horizontal_progress_bar` | `IndeterminateHorizontalProgressBar` | A bar with a moving highlight, for a task whose progress is unknown. |

```rust
horizontal_progress_bar(t, 0.3).w(240.0)
indeterminate_horizontal_progress_bar(t, 240.0, cx.env().scale)
```

The caller gives a determinate bar its width, with `.w(...)` or by stretching it. The indeterminate
bar takes its width and the display scale. It moves by itself from the moment it appears, as
Jewel's does. The app gives it no clock and needs no `poll` hook for it (see "How spinners and
indeterminate bars move" below). `indeterminate_horizontal_progress_bar_at(t, width, elapsed_ms,
scale)` draws the bar as it looks `elapsed_ms` milliseconds after it appeared, standing still. Tests
and the parity fixture use it.

### What a progress bar draws

A progress bar's style is `theme.horizontal_progress_bar`, which follows Jewel's
`IntUiHorizontalProgressBarStyling`. The bar is 4 points tall and fully rounded. It draws the track
colour, gray 11 in the light theme and gray 4 in the dark theme. A determinate bar then fills
`progress` of its width from the start edge with the progress colour, blue 4 in light and blue 7 in
dark, as a rounded rectangle with the same corners.

An indeterminate bar draws a gradient over the track, from the base colour to the highlight colour
across 140 pixels, mirrored to repeat. The pattern moves two highlight widths every 800
milliseconds, then starts again. The width is in pixels because Jewel draws it so, which is a Jewel
bug that Ruwel copies (see `docs/JEWEL_FINDINGS.md`): on a 2x display the highlight is 70 points
wide. So `indeterminate_horizontal_progress_bar` also takes the display scale. Jewel gives a
progress bar no semantics, so accessibility tools do not see it, and neither do they see Ruwel's.

![Progress bars in a light and a dark block: empty, at 30 % and full](img/progress-bars.png)

### How progress bars are tested

The `progress_bars` parity fixture shows determinate bars at 0, 30 % and 100 %, in a light block
and a dark block. The parity run compares their bounds and pixels with Jewel's. Its scenario,
`no_input`, moves the pointer over a bar, clicks one and presses Tab, and checks that nothing takes
focus.

The indeterminate bar's animation never stops, so it has a clocked fixture of its own,
`indeterminate_progress_bars` (#168, see "Clocked fixtures" in `docs/ADDING_A_COMPONENT.md`). Its
scenario, `clock`, draws a light and a dark bar 0, 208 and 528 milliseconds after they appear, and
the parity run compares each moment with Jewel's. The tests in
`rune-intui/src/ruwel/progress_bar.rs` check where the highlight is at a given time and scale.

The showcase's Layout page has a bar at 30 % and an indeterminate bar.

## Circular progress indicators

A circular progress indicator is a spinner for a task with no known end. Ruwel has Jewel's two:

| Ruwel | Jewel | Size |
| --- | --- | --- |
| `circular_progress_indicator` | `CircularProgressIndicator` | 16 points square |
| `circular_progress_indicator_big` | `CircularProgressIndicatorBig` | 32 points square |

```rust
circular_progress_indicator(t)
circular_progress_indicator_big(t)
```

Each spinner turns by itself from the moment it appears, as Jewel's does. Jewel's spinner counts its
frames in a coroutine that waits between them. Ruwel's needs no clock and no `poll` hook from the
app (see "How spinners and indeterminate bars move" below). `circular_progress_indicator_at(t,
elapsed_ms)` and `circular_progress_indicator_big_at(t, elapsed_ms)` draw the frame a spinner shows
`elapsed_ms` milliseconds after it appeared, standing still. Tests and the parity fixture use them.

### What a spinner draws

A spinner's style is `theme.circular_progress`, which follows Jewel's
`IntUiCircularProgressStyling`: each frame shows for 125 milliseconds, and the colour is gray 8 in
the light theme and gray 7 in the dark theme. The spinner draws eight segments around its centre,
45 degrees apart. In a box 16 units across, each segment is 2 units wide and 4 tall, with fully
rounded ends, and sits 1 unit below the top before it turns. The leading segment is opaque, and the
ones behind it fade: 0.93, 0.78, 0.69, 0.62, 0.48, 0.38 and 0, which Jewel skips. Every 125
milliseconds all of them turn 45 degrees clockwise, so the spinner turns once a second. Jewel gives
a spinner no semantics, and neither does Ruwel.

![Spinners, 16 and 32 points, in a light and a dark block](img/circular-progress.png)

### How spinners are tested

The `circular_progress_indicators` parity fixture shows both sizes in a light block and a dark
block. The spinners never stop, so the fixture is clocked (#168, see "Clocked fixtures" in
`docs/ADDING_A_COMPONENT.md`). Its scenario, `clock`, draws them 0, 192, 448, 672 and 896
milliseconds after they appear. Those are frames 0, 1, 3, 5 and 7, and each time is at least 16
milliseconds away from a change of frame. The parity run compares the bounds and pixels of each
moment with Jewel's on screen (#247). Most of a small segment's pixels are anti-aliased edges, and
Rune shades the edges of a turned rounded rectangle a little differently from Skia's GPU backend,
more at larger angles. So the spinners at 192 milliseconds and later have an allowed difference on
their chrome pixels, at most 10 % over what was measured, owned by #249. The tests in
`rune-intui/src/ruwel/circular_progress.rs` check the frame at a given time and where each segment
sits.

The showcase's Layout page has both spinners.

## How spinners and indeterminate bars move

A spinner and an indeterminate bar animate by themselves (#432). Each one is a Rune loop
(`El::looping`) that Rune steps on its own animation clock, so the app does not pass a time and does
not ask for frames.

- **The spinner** draws its eight frames side by side in a strip, and clips the strip to the
  spinner's square. A slide loop (`LoopSpec::slide`) on the `Easing::Steps(8)` curve moves the
  strip one frame to the left every 125 milliseconds, the theme's `frame_time`. So the spinner
  shows frame 0 for 125 milliseconds, then frame 1, and is back at frame 0 after one second.
- **The indeterminate bar** draws its gradient on a strip two highlight widths wider than the bar,
  which starts two widths to the left of the bar. A slide loop on a linear curve moves the strip two
  widths to the right every 800 milliseconds, the theme's `indeterminate_cycle_duration`. The
  pattern repeats every two widths, so at each moment the bar shows the colours that Jewel's bar
  shows.

Rune decides when a loop needs a frame, so the components follow Rune's rules for loops:

| Situation | What happens |
| --- | --- |
| On screen, in a window that shows | Rune asks for a frame each display refresh while the loop runs. |
| Removed from the view | The loop ends with the element. Once its exit fade ends, no more frames. |
| Off screen (scrolled away, or outside the window) | The loop sleeps and asks for no frame. |
| The window is hidden or covered | The loop sleeps and asks for no frame. It goes on when the window shows. |
| Frozen with `El::time_scale(0.0)` on it or an ancestor, or `Cx::time_scale(0.0)` | It stands still where it is and asks for no frame. |
| Reduce Motion is on in the system | The spinner stands still at frame 4, and the bar at the middle of its sweep. |

Headless, Rune's animation clock is the virtual clock that `Runtime::frame(dt)` moves, never the wall
clock. So the same frames always draw the same pixels.

**For tests and goldens.** A test that needs a fixed picture draws the `_at` functions, which take
the moment as an argument, as the parity fixtures do. A test or a tool that draws a whole view with
a self-animating component in it can freeze it with `.time_scale(0.0)` on the view's root: the
component then stays at its first frame, and the runtime asks for no frame. The helpers that step
a runtime "until it settles" all stop after a fixed number of frames (`settle` in
`rune-intui/parity/src/tests.rs`, Rune's `--html` settle, Rune's `--snap --at` timeline), so a spinner on
screen cannot make them wait forever.

**Two differences from Jewel**, both owned by #432:

- **Reduce Motion.** Jewel's spinner and bar ignore the system's Reduce Motion setting. Rune's loops
  follow it, and Ruwel keeps that, because Reduce Motion is an accessibility setting that a user
  turns on on purpose.
- **Frames asked for.** Jewel's spinner asks Compose for a new frame only every 125 milliseconds.
  Rune runs a loop on every display refresh, so a spinner on screen draws about 60 frames a second
  on a 60 Hz display, of which 8 are new pictures. Rune's loops have no way to ask for a frame only
  when a step changes. The cost is measured in the test `the_spinner_turns_by_itself_at_jewels_pace`
  (`rune-intui/src/ruwel/progress_motion_tests.rs`): 15 frames in 250 milliseconds, 2 new pictures.

The tests in `rune-intui/src/ruwel/progress_motion_tests.rs` run a small app with no `poll` hook. A
runtime draws a frame only when Rune asks for one, as a window does. The tests check that:

- the spinners turn by themselves, and each drawn frame is the one that
  `circular_progress_indicator_at` draws at that moment;
- the bar's strip moves two highlight widths every 800 milliseconds at a constant speed;
- two runtimes given the same frames draw the same instances;
- nothing asks for a frame once the component is gone, or while it is off screen, in a hidden
  window, frozen, or under Reduce Motion.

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
`SplitLayoutState` does. The function the layout calls may be a closure that captures what it needs, such
as the row of a table the layout is in. The layout reads it, and calls the function it is given with a new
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

### The keyboard

Jewel's split layout takes no focus, so its divider moves only under the pointer. Ruwel adds the
keyboard, as the WAI-ARIA window splitter pattern asks. Tab reaches the divider, which draws the focus
outline when the keyboard moved focus. A press of the pointer lands on the invisible handle and
leaves focus where it was, as in Jewel.

While the divider has focus, the arrows along the split move it 8 points: Left and Right in a
horizontal split, Up and Down in a vertical one. The arrows across the split do nothing. Page Up and
Page Down move it 80 points, and Home and End move it to the first and the second pane's minimum.

For assistive technology the divider is a separator named by `SplitKeys::label`, which can also be a translated `String`. Its value is the
first pane's share of the space in percent, between the shares that the minimums allow, and its
increment and decrement actions move it one step of 8 points.

This changes the Tab order: Jewel's Tab passes over a split layout, and Ruwel's stops on its divider.
`parity/allowed/split_layouts.json` records the difference, and the `keyboard` scenario shows it.

### How split layouts are tested

The `split_layouts` parity fixture has, in a light block and a dark block, a horizontal split whose
first pane is at least 80 points wide and second at least 120 points, and a vertical split whose
panes are at least 40 points tall. Every split has minimums, so Jewel's divider moves too. The parity
run compares the trees, the pixels and the behaviour with Jewel's. Its scenario, `drag`, drags the
horizontal divider 40 points right, on to the second pane's minimum, then back to the first pane's
minimum, and drags the vertical divider 30 points down. After every step it compares each split's
first pane size in device pixels. The drag back to the first pane's minimum ends with the release in
the same step: Jewel 0.43 on Compose 1.13 never gets idle while that divider is held there
(`docs/JEWEL_FINDINGS.md`), so the oracle cannot observe the held state.

Its `keyboard` scenario presses Tab, then Right. Ruwel's divider takes focus and moves 8 points,
and Jewel's takes no focus, so nothing moves. The allowed differences record the focus and the
move, and the divider's node in the tree, which Jewel's tree does not have, each for one exact key.

Unit tests in `rune-intui/src/ruwel/split_layout.rs` check the pane sizes, the minimums and the
drag, and that a split without minimums still drags. The fixture's tests check the keyboard: the
Tab order, the arrows of each orientation, the page keys, Home and End, and the separator in the
accessibility tree.

The showcase's Layout page has a horizontal split layout.

## Scrollable containers

A scrollable container shows content that is longer than the space it has, with a scrollbar along
its end. Ruwel's `vertically_scrollable_container` and `horizontally_scrollable_container` are
Jewel's `VerticallyScrollableContainer` and `HorizontallyScrollableContainer`:

```rust
let style = t.scrollbar.style(ScrollbarPlatform::host(), VisibilityKind::AlwaysVisible, TrackClickBehavior::JumpToSpot);
vertically_scrollable_container(s, cx, t, scale, ScrollKeys { container: "list", content: "list_rows", scrollbar: "list_bar" }, &style, rows)
    .w(160.0).h(160.0)
```

The caller sizes the container, and the content scrolls inside it. A vertical container needs a
bounded height and a horizontal one a bounded width, as in Jewel. Of the three keys, only
`container` shows in the accessibility tree: the content's key measures it, and the scrollbar is
hidden. The app's state implements `HasScrolls` and holds a `Scrolls`, where each container keeps the
offset Rune last reported. `Scrolls::offset` reads a container's offset.

### Which scrollbar style

Jewel picks the theme's scrollbar style from the host and its system settings: macOS styles on
macOS, with the "Show scroll bars" and "Click in the scroll bar to" preferences, and the Windows and
Linux styles elsewhere. Ruwel's theme keeps each piece on its own, in `theme.scrollbar`, and
`ScrollbarStyles::style` puts a style together from a platform, a visibility and a track click
behaviour. `ScrollbarPlatform::host()` is the platform Ruwel runs on.

`ScrollbarStyles::system_style(cx)` gives the style the system asks for, as Jewel standalone's
default scrollbar style does. `system_tab_strip_style(cx)` gives the same for a tab strip:

```rust
let style = t.scrollbar.system_style(cx);
```

`SystemScrollbars::read(cx)` holds the visibility and track click behaviour behind it, which Jewel's
`ScrollbarHelper` reads:

| Host | Visibility | A click in the track |
| --- | --- | --- |
| macOS | Shown when scrolling when the system's scrollers overlay the content, and always shown otherwise. macOS decides this from "Show scroll bars" and, under "Automatic", the pointing device. | Jumps to the spot clicked when "Click in the scroll bar to" says so, and moves a page otherwise. |
| Windows and Linux | Always shown. | Jumps to the spot clicked. |

Rune reads the preferences for each window. When the scroller style changes, Rune builds the view
again, so the style changes while the app runs. Rune reads "Click in the scroll bar to" again when
the window takes focus, after the user changes it in System Settings. Jewel follows that preference
from a system notification instead.

### What a scrollable container draws

The scrollbar is a track with padding inside it, and a thumb that fills the padded track across.
Along the track, the thumb is as long as the part of the content that shows, and at least 24 points.
It moves with the scroll offset, and its start and length round to device pixels, as in Jewel.

On macOS, an always visible track is 14 points wide with 2 points of padding. While the content
overflows, the track takes room next to the content, so the content is laid out 14 points narrower.
Its thumb is a translucent gray pill, which darkens while the content scrolls or the pointer is over the
track.

On macOS, a track that shows when scrolling is 11 points wide and lies over the content, and its
thumb is clear at rest. While the pointer is over the track, the track widens to 14 points and takes
a faint tint, and the thumb shows.

Windows and Linux draw both kinds of scrollbar the same way: a track 10 points wide that lies over
the content, with a square thumb. On every platform, content that fits in the container gets no
scrollbar and takes the whole container.

![Scrollable containers in the showcase: an always visible scrollbar, one shown while scrolling, one that follows the system's settings, and one that scrolls sideways](img/scrolling.png)

### Overlay scrollbars and the thumb's colours

The thumb of a when-scrolling scrollbar shows while the user scrolls the content, with the wheel, a
trackpad or a finger ([#825](https://github.com/rock3r/ruwel/issues/825)). It stays for the style's
linger time after the last scroll, or after the pointer leaves the track: 700 milliseconds on macOS,
and 200 in the style of Windows and Linux. Then it fades to its resting colours. A jump that the app
makes doesn't show the thumb. None of this builds the view again.

The thumb of an always visible scrollbar changes to its darker colours while the user scrolls the
content or drags the thumb, and while the pointer is over the track
([#833](https://github.com/rock3r/ruwel/issues/833)). It starts to change back 50 milliseconds after
the last scroll, as in Jewel, or as soon as the pointer leaves. Each change takes 330 milliseconds, and
125 in a tab strip on macOS, so one notch of a wheel darkens the thumb only a little.

The track has a colour of its own while the pointer is over it
([#1003](https://github.com/rock3r/ruwel/issues/1003)). It goes from the resting colour, which is clear in the
built-in themes, to the expanded one, in 125 milliseconds in macOS's style and 330 in the style of Windows and Linux.
When the pointer leaves, the track goes at once, as in Jewel. If the pointer is back before the same time has passed, the
colour goes on from where it was on its way back. An indicator's track fades out instead.

In macOS's when-scrolling style, the track also widens from 11 to 14 points in 125 milliseconds, and the thumb with it. When the
pointer leaves, it takes the same time to get narrower. Measured frame by frame, both changes run at Jewel's rate. Ruwel starts
them in the first frame under the pointer, and Jewel two or three frames later. With reduced motion, the colours and the
thickness change at once.

The changes of the thumb run on a spring as long as Jewel's, whose colours change at a steady rate. Jewel changes the
colours of one thumb. Ruwel fades between two thumbs, one over the other, so that it doesn't build the view
again. The two are translucent, so halfway through a change the thumb is a little too faint: by at most 7 of 255
in a colour channel, calculated from the theme's colours. Before and after the change, the colours are Jewel's.

When the content comes to fit, the scrollbar goes at once, without a fade, also while it shows after a scroll. Jewel's
does too, with two differences, both measured frame by frame in Jewel 0.45 and tracked in
[#10](https://github.com/rock3r/ruwel/issues/10):

- Jewel first draws one frame with a thumb as long as the track, because its scrollbar learns the new size a frame
  late. Ruwel leaves that frame out: it would only be a flash.
- When the content grows again within the linger time after a scroll, Jewel's when-scrolling thumb shows again at once.
  Ruwel's shows with the next scroll. Rune starts an element that comes back at the resting value of a timed change,
  so the thumb comes back clear. To show it, Ruwel would have to keep a hidden scrollbar in every container whose
  content fits, for a case that lasts at most 700 milliseconds after a scroll.

![A container just after a scroll: its when-scrolling scrollbar shows over the content](img/overlay-scrollbars.png)

### Dragging the thumb and pressing the track

Dragging the thumb scrolls the content with it, from the first pixel the pointer moves, as in
Jewel. The thumb stops at either end of the track, and if the pointer goes on past an end, the
content waits there until the pointer comes back to the same spot on the thumb.

A press on the track before or after the thumb follows the style's track click behaviour, which
mirrors the macOS "Click in the scroll bar to" setting. With `TrackClickBehavior::JumpToSpot`, the
content jumps by the pointer's share of the viewport, as Jewel computes it, and keeps jumping while
the pointer moves with the button down. With `TrackClickBehavior::NextPage`, the content moves a
viewport toward the press. While the press is held, it moves another page after 300 milliseconds
and then every 60 milliseconds, until the thumb reaches the pointer.

A press on the thumb or the track stops a scroll that still runs, such as one that the app animates.

A track can be so short that the shortest thumb, 24 points long, fills it. Such a scrollbar draws nothing, also under
the pointer, and takes no press or drag. The wheel still scrolls the content.

In a right-to-left layout (`El::dir`), a horizontal scrollbar starts at the right, and a vertical one is at the left of
its container.

### Two-way scrolling

`two_way_scrollable_container` scrolls its content along both axes, such as a wide table or a diagram. It is
Jewel's `Scrollable2DContainer`:

```rust
let keys = TwoWayScrollKeys { container: "map".into(), content: "map_content".into(), vertical_scrollbar: "map_down".into(), horizontal_scrollbar: "map_across".into() };
two_way_scrollable_container(s, cx, scale, keys, &style, map).w(320.0).h(200.0)
```

![The showcase's two-way scrolling container, with a scrollbar along its end and one along its bottom](img/two-way-scrolling.png)

The caller sizes the container along both axes, and the content takes its own size. `Scrolls::offsets` reads how far
the content is scrolled, across and down. The scrollbars look and work as described above, with these additions:

- A scrollbar shows only on an axis that needs it. On macOS, an always visible scrollbar takes room from the other
  axis, so content that is only too tall can become too wide next to the vertical scrollbar. Then both show.
- The corner between two scrollbars stays empty.
- A scroll along either axis changes the colours of both thumbs. Dragging a thumb, or pressing a track, changes only
  its own.

These parts of Jewel's component are not in Ruwel:

| In Jewel | Why it is left out |
| --- | --- |
| The overload with two scroll states, for content that scrolls itself | Rune scrolls the content in its own viewport, so there is no other scroll to report. |
| `userScrollEnabled` and `scrollbarEnabled` | Ruwel's other scrollable containers don't have them either. |

A row of a virtual list can't read sizes while it is built, so a two-way container there shows no scrollbars. The wheel
still scrolls it.

### Scroll indicators

`scroll_indicator` draws a scrollbar over a viewport that the app sets up, such as one with a virtual list or one that
sticks to its bottom. It is Jewel's `Modifier.scrollIndicator`:

```rust
let keys = ScrollKeys { container: "log".into(), content: "log_lines".into(), scrollbar: "log_bar".into() };
let viewport = col().scroll(ScrollSpec { stick_bottom: true });
let lines = col().growth(GrowthSpec::default()).virtual_rows(count, 24.0, line_key, line);
scroll_indicator(s, cx, scale, keys, &style, IndicatorOptions::default(), viewport, lines).w(320.0).h(200.0)
```

![The showcase's scroll indicators: an always visible one and an overlay one, each on a list of a thousand rows](img/scroll-indicators.png)

The caller sizes the returned element. The viewport has no key, children or padding of its own, and
`Scrolls::indicator_offset` reads how far it is scrolled. `IndicatorOptions` has Jewel's parameters: the orientation,
`enabled`, and `keep_visible`, with which a when-scrolling indicator stays once it shows. A disabled indicator still
shows where the content is, but takes no pointer.

It takes the same styles as a scrollable container and looks the same at rest. As in Jewel, it follows Swing's
scrollbars where the container doesn't:

| | Scrollable container | Scroll indicator |
| --- | --- | --- |
| A press on a track that jumps | jumps by the pointer's share of the viewport | centres the thumb on the pointer |
| A track over the content | takes a press at once | takes one only once it has expanded; until then the content does |
| The thumb's place and length | rounded to device pixels | cut to device pixels |

Jewel's `reverseLayout` is not in Ruwel. Jewel also gives up the room for an always visible indicator on macOS when the
viewport is too narrow for both; Ruwel always keeps it.

### Overlay indicators

An overlay indicator is one with a when-scrolling style. Its thumb shows while the content scrolls or the pointer is
over the track, and for the style's linger time after. Moving the pointer over the content keeps a thumb that shows for
another linger time.

The track waits under the pointer for the style's `expand_delay` before it expands, and goes back `collapse_delay` after
the pointer leaves, or when the thumb goes if that is sooner. Disabling an indicator puts its track back at once, and
the thumb goes after the linger time. In Jewel, the track gets narrower only after `collapse_delay` then. An indicator that is
enabled again under a pointer that has not moved shows at once, where Jewel's waits for the pointer to move.

![Three columns with overlay indicators: the pointer rests on the first one's, whose track has expanded, and the others don't show](img/overlay-indicators.png)

### How scrollable containers are tested

The `scroll_containers` parity fixture has, in a light block and a dark block, a vertical container
with an always visible scrollbar over ten rows, one with a when-scrolling scrollbar over the same
rows, an always visible one over three rows that fit, and a horizontal one over eight columns. The
fixture sets macOS styles for these on both sides, so the host's settings don't change them. Below
both blocks, a light and a dark band each hold a container over ten rows that takes the style the
host's settings ask for: Jewel's default style on the oracle's side, and
`SystemScrollbars::from_host` on Ruwel's. These bands come after the blocks so that the scenarios' places in the
blocks stay where they were. Rune gives headless runs fixed
settings, so the fixture reads the host's own when it starts. The two match only when Ruwel reads and
maps the settings as Jewel does, on the machine that runs the parity check. The parity run
compares the trees, the pixels and the behaviour with Jewel's. Its `hover` scenario rests the
pointer on each vertical scrollbar in turn. Its `wheel` scenario turns the mouse wheel over the
containers, down and back, and sideways, and compares each container's scroll offset after every
step: one notch scrolls 10 points on both sides. Its `wheel_when_scrolling` scenario compares the
scrollbars of the when-scrolling containers just after a wheel scrolls them. Its `track_and_thumb`
scenario pages the dark block's container down and back with presses on its track, jumps the light block's container to its
end and near its start, drags its thumb 20 points, and jumps the horizontal container along. Its `drag_away`
scenario holds that thumb while the pointer is off the track. At the bottom, a light and a dark band each hold two
containers in a right-to-left layout and one whose thumb fills its track, which the `edges` scenario drags and presses. The
fixture's light block jumps and its dark block pages, set on both sides. Its snaps come at whole rows and columns, with
the always visible container scrolled to its end and the horizontal one a column along.

The `overlay_scrollbars` fixture has containers with a when-scrolling scrollbar in macOS's style and in
the style of Windows and Linux. It runs on the scenario's clock, so its scenarios
compare how long a scrollbar stays after the pointer leaves its container, or leaves it for the content.
Its `track_fades` scenario takes pictures while the colour of a track changes, and after it.

The `two_way_scrolling` fixture has, in a light half and a dark half, a container with always visible scrollbars, one
whose scrollbars show while it scrolls, one in the style of Windows and Linux, one that needs only a vertical
scrollbar, one that needs a horizontal one only because of the vertical one, and one in a right-to-left layout. Its
`wheel` scenario scrolls them along both axes, and compares the thumbs just after a scroll. Its `tracks` scenario rests
the pointer on each scrollbar and on the corner, presses the tracks and drags the thumbs. A unit test checks in which
cases each scrollbar takes room.

The `scroll_indicators` fixture has, in a light half and a dark half, columns with an always visible, a when-scrolling
and a Windows and Linux indicator, one in a right-to-left layout, a disabled one, one that fits, a lazy list, and two rows
that scroll sideways, the second right to left. Presses on macOS's tracks jump in the light half and page in the dark one.
Its scenarios scroll with the wheel, also over the indicator, and press the tracks and drag the thumbs. The
`overlay_indicators` fixture runs on the scenario's clock and compares when the track expands and goes back, and when the
thumb goes. Unit tests in `rune-intui/src/ruwel/scroll_indicator.rs` check a held press, which the scenarios can't time,
and what is left of a hover when an indicator is disabled or its content stops overflowing.

The tree keys every row and column, those out of view too. Both trees clip a node's bounds to the
viewport, to an empty rect when the node is wholly out of view (#181), so the sixth column, which
the horizontal viewport cuts, and the rows below the vertical viewports are compared as well.

The theme comparison checks `theme.scrollbar` against Jewel's styling dump, which records each
piece of the scrollbar style for both platforms. Unit tests in
`rune-intui/src/ruwel/scrollable_container.rs` check the thumb's length and position, the border
of a when-scrolling thumb in the dark theme, how long that thumb shows after a scroll, that a scrollbar goes at once when the content fits, the thumb drag
past an end, the track press, and that a press on the thumb stops a scroll. Unit tests in `rune-intui/src/ruwel/theme/scrollbar.rs` check
what `SystemScrollbars` gives for each
combination of macOS preferences and off macOS, and that a view built with `system_style` follows
a change of the window's preferences.

The showcase's Scrolling page has a container always visible, one shown when scrolling, one with
the system style, one that scrolls sideways and one that scrolls both ways, and
two indicators on lists of a thousand rows. Its tab strips use the system's tab strip style.

## Tab strips

A tab strip is a row of tabs, one of them selected, that scrolls sideways when the tabs do not fit.
Ruwel's `tab_strip` is Jewel's `TabStrip`:

```rust
tab_strip(s, cx, t, icons, scale, TabStripKeys { strip: "tabs", area: "tabs_area", content: "tabs_row", scrollbar: "tabs_bar" },
    TabKind::Default, &t.tab.default, &bar, &tabs, s.selected,
    TabActions::new(|s: &mut App, i| s.selected = i, |s: &mut App, i| s.close(i)))
    .w(400.0)
```

Each `TabItem` has a key, the key of its close icon, a label, an optional icon key, and whether it
can be closed. The app
keeps the selected index and the list of tabs, as a Jewel app keeps its `TabData`, and the strip
calls `on_select` and `on_close` with a tab's index. `TabActions::new` takes `fn`s, in a `const`, or
closures that capture what they need, such as the row of a table the strip is in. `TabKind::Default` and `TabKind::Editor` are
Jewel's two kinds of tab, and `theme.tab.default` and `theme.tab.editor` their styles. The scrollbar
style comes from `ScrollbarStyles::tab_strip_style`, the thin scrollbar Jewel draws over the tabs.

### What a tab strip draws

Each tab is 40 points tall with 8 points of padding at its sides, and holds its label and, when it
can be closed, the close icon 8 points after the label. A tab with an icon draws it before the label,
4 points apart, as Jewel's `SimpleTabContent` does. The IntelliJ Platform icons are 16 points. The selected tab draws a rounded underline
3 points thick along its bottom, in blue. A default tab fills with a light gray in the light theme,
and darkens while the pointer is over it or presses it; an editor tab has no fill. A default tab
that can be closed always shows its close icon. An editor tab shows it only while the pointer is over
the tab or while the tab is selected, and keeps the room for it otherwise. The close icon takes its
hovered look under the pointer. As in Jewel, assistive technology sees the close icon as a button
named "Close tab" inside its tab, and Tab doesn't stop at it (#253).

As in Jewel, the label and the icon take the editor style's opacity in both kinds of tab: 90 percent at rest,
and opaque while the tab is hovered, pressed or selected. Jewel reads the editor style there whatever
the strip's own style is, and Ruwel does the same.

When the tabs are wider than the strip, the strip scrolls sideways under a scrollbar 5 points thick
over its top, as Jewel lays it out.

![Tab strips in a light and a dark block: a default strip whose six tabs overflow it, and an editor strip, with icons on Tab 2, File 1 and File 2](img/tab-strips.png)

### How a tab strip is used

A click on a tab selects it, and a click on its close icon asks to close it. A click with the middle
mouse button anywhere on a tab asks to close it and leaves the selection where it was. As in Jewel,
it asks even for a tab that can't be closed, so the app decides. A press on a tab leaves
focus where it was, as in Jewel. Tab focuses the strip itself, without an outline. While the strip
has focus, Left and Right select the tab before or after the selected one, wrapping around at either
end, when the key goes down. Home and End select the first or the last tab when the key comes up,
as Jewel's do. Whenever the selected tab changes or moves along the strip, the strip scrolls just
far enough to show it, to the tab's start when the tab lies before the view and to its end when it
lies after. This includes a change the app makes on its own and a tab selected from the start. Once the tab shows,
the strip stays where the user scrolls it.

Jewel animates that scroll and Ruwel jumps straight there, so a capture taken during Jewel's
animation can differ for a moment.

### How tab strips are tested

The `tab_strips` parity fixture has, in a light block and a dark block, a default tab strip 300
points wide whose six tabs overflow it, and an editor tab strip with three tabs, the last of which
cannot be closed. Tab 2, File 1 and File 2 have icons. Jewel's tabs take no modifier, so the fixture gives them derived keys. The parity
run compares the trees, the pixels and the behaviour with Jewel's. Its scenario, `select_and_keys`,
clicks a tab and its close icon, then selects tabs from the keyboard, including End, which scrolls
the strip to its last tab, and Home, which scrolls it back. It ends with two middle clicks, on a
tab and on File 3, which can't be closed. After every step it compares each strip's
selected tab, how many tabs asked to close, and the focus.

The theme comparison checks `theme.tab` and the tab strip's scrollbar pieces against Jewel's styling
dump. Unit tests in `rune-intui/src/ruwel/theme/tabs.rs` check the colours of each state and the
editor opacity.

A unit test in `rune-intui/src/ruwel/tab_strip.rs` checks that an icon makes the tab 20 points
wider and moves the label after it.

The showcase's Scrolling page has a default tab strip whose tabs close and an editor tab strip whose
tabs have file type icons.

## Title bar

A title bar is the bar at the top of a window. Ruwel's `title_bar` is Jewel's `TitleBar`. It draws a
bar 40 points high with a 1 point border under it, and it puts the content you give it on top.

```rust
title_bar(t, "title_bar", s.ix.window_active, Some(project_color), |tb| {
    row().w_full().h_full().center().child(text("Ruwel").font(t.body()).color(tb.content))
})
```

The key is the caller's, as every control's is (`"title_bar"` here). `active` is whether the window
is active: `Ix::window_active`, which `track_window_activation` keeps up to date.

The second argument says whether the window is active. The third is an optional project colour. When
you pass one, the bar draws a horizontal gradient that is the project colour in the middle and the
bar fill at both ends. Pass `None` for a solid bar. The closure gets a `TitleBarScope` with the
fill, the content colour and whether the content should use its dark variant.

![A title bar in the light theme with a project colour gradient and a centred title, Ruwel, above the window panel](img/title-bar.png)

The bar uses the theme's title bar style, `t.title_bar`. To use another style, call
`title_bar_with_style`. It is Jewel's `style:` parameter of `TitleBar`, and it takes a
`TitleBarStyle` in place of the theme:

```rust
let mut style = t.title_bar.clone();
style.colors.background = project_header;
title_bar_with_style(&style, "title_bar", s.ix.window_active, None, |tb| {
    row().w_full().h_full().center().child(text("Ruwel").font(t.body()).color(tb.content))
})
```

The fill, the inactive fill, the border, the content colour, the height and the gradient positions
all come from that style. `TitleBarScope::with_style` gives the scope for a style outside the bar.

The scope also carries the style's icon button and dropdown styles: `tb.icon_button_style` and
`tb.dropdown_style`. In Jewel, the title bar gives these to its content as `LocalIconButtonStyle` and
`LocalDefaultDropdownStyle`. Ruwel has no composition locals, so pass them on yourself:

```rust
title_bar_with_style(&style, "title_bar", s.ix.window_active, None, |tb| {
    row().w_full().h_full().center_y()
        .child(text("Project").font(t.body()).color(tb.dropdown_style.colors.content))
        .child(el().grow(1.0))
        .child(IconButton::<App>::new("settings", "Settings").style(tb.icon_button_style)
            .icon(AllIconsKeys::General::Settings).view(s, t, icons, scale))
})
```

An icon button without `.style(...)` uses the theme's `icon_button` style, not the title bar's. The
Layout page of the showcase has a title bar with a custom style that does this:

![A blue title bar with a custom style: the text Project in the style's dropdown content colour, a chevron, and a settings icon button with the style's own blue background](img/title-bar-custom-style.png)

The bar also starts a window drag, so a person can move the window by it.

When the window is not active, the bar fill changes to `inactiveBackground`. The title text and the
border keep their colours. `docs/STATE.md` lists every title bar value and whether it follows
activation.

Ruwel draws only the bar. It does not yet draw the macOS traffic lights, the Linux or Windows window
control buttons, or the layout that places content around them.

### How the title bar is tested

The `title_bar` parity fixture draws the bar in the light theme with a gradient and a centred title.
Its scenario, `inactive_window`, compares an active, an inactive and an active frame with Jewel's.
Jewel's own `TitleBar` needs a real window, so the Jewel side of the fixture copies its drawing
code. The tests are described in `docs/STATE.md`.

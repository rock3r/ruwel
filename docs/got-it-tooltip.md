# Got It tooltip

Jewel's `GotItTooltip` (`gotit/GotItTooltip.kt`) is a balloon with an arrow that points at a control
to introduce a feature, and stays until the app hides it. Ruwel is porting it in steps:

1. Its colours and metrics: `theme.got_it_tooltip` and `theme.got_it_button`, compared with Jewel's
   styling dump (#326).
2. A button and links with styles of their own: `styled_button`, `link_with_style` and
   `external_link_with_style` (#327).
3. The balloon and where it goes: `ruwel::got_it` (#330).
4. The content: header, body, link, buttons, icon or step, and the width rules (#333).
5. The behaviour: Escape on the anchor, the timeout and `on_show`, and `got_it_tooltip`, which puts
   the pieces together as Jewel's `GotItTooltip` does.
6. Rich text in the body: plain, bold and links first, then code, icons and browser links set in
   the body's lines (Rune's `El::inline`, #349).
7. An image above the content: `GotItImage`.

![The showcase's Got It page in the light theme: below an outlined button, beside a Show timed tip button, a dark balloon holding the step 01, the bold header Keyboard navigation, two lines of body text, a blue Learn more link, a gray Got It button and a Skip action](img/got-it.png)

![The same page in the dark theme: the balloon is blue](img/got-it-dark.png)

## The balloon

`got_it_balloon` builds the balloon as a popup at the window root, anchored to an element by its key:

```rust
if s.tip_open {
    let tip = |s: &App, cx: &Cx<App>| wrapping_text(&s.theme.default_text_style, cx.env().scale, "Press Tab to move to the next field")
        .color(s.theme.got_it_tooltip.colors.foreground).shrink().max_w(280.0);
    root = root.child(got_it_balloon(s, cx, &t.got_it_tooltip, "tip", "next_button", None,
        GotItBalloonPosition::Below, (0.0, 1.0), 0.0, tip));
}
```

- **Its content** is a closure that Ruwel can call again, as for `popup::popup_view` ([popups.md](popups.md#runes-own-popup-host)).
- **Where it goes.** `GotItBalloonPosition` picks the side of the anchor: `Below` (Jewel's
  default), `Above`, `Start` or `End`. The alignment is the point of the anchor the arrow points at,
  as a Compose `BiasAlignment`'s biases: `(0.0, 1.0)` is the bottom centre. The arrow sits 24 pt
  from the balloon's leading edge, or its top edge at the start or the end, so the balloon goes
  24 pt before that point. The offset pushes it further from the anchor.
- **Near the window's edge.** Nothing flips it, and nothing moves it in: the balloon is a native
  popup window ([popups.md](popups.md)), so it reaches past the window's edge, as Jewel's native
  balloon does.
- **Its shape.** A rounded rectangle with 8 pt corners and an arrow 16 pt wide and 8 pt tall on the
  side facing the anchor, kept clear of the corners. The fill is `got_it_tooltip.colors.background`,
  and the 1 pt border is `balloon_border_color`, which Int UI makes the same colour.
- **What closes it.** Nothing in or around it: it doesn't take the focus when it opens, and neither a press outside nor
  Escape closes it, as Jewel's popup sets them (`GOT_IT_POPUP`). The app hides it, here with the
  same button.

## The content

`got_it_content` builds what the balloon holds from a `GotItContent`, as Jewel's `GotItTooltip`
takes it: the body, and optionally a header, an icon or a step, a link, the primary button and a
secondary action, a maximum width, a timeout and an image.

```rust
let tip = GotItContent {
    body_key: "tip_body", body: "Press Tab to move to the next field.".into(),
    header: Some(("tip_header", "Keyboard navigation")),
    icon_or_step: Some(("tip_step", GotItIconOrStep::Step(1))),
    link: Some(GotItLink::Regular { key: "tip_link", label: "Learn more".into(), action: Rc::new(|s: &mut App| s.open_docs()) }),
    primary: Some(GotItButton { key: "tip_ok", label: "Got It".into(), action: Rc::new(|_: &mut App| {}) }),
    secondary: Some(GotItButton { key: "tip_skip", label: "Skip".into(), action: Rc::new(|s: &mut App| s.skip_tour()) }),
    max_width: None,
    timeout: None,
    image: None,
};
let content = move |s: &App, cx: &Cx<App>| got_it_content(s, cx, &s.theme, &s.icons, cx.env().scale, &tip, |s| s.tip_open = false);
root = root.child(got_it_balloon(s, cx, &t.got_it_tooltip, "tip", "next_button", None, GotItBalloonPosition::Below, (0.0, 1.0), 0.0, content));
```

A button's and a link's `label` is a `Label` (`Cow<'static, str>`): a literal with `.into()`, as
above, or a `String` built at run time, such as `format!("Open {name}").into()` (#523). The body's
builder takes `impl Into<Label>` for each segment, so it needs no `.into()`.

A button's or a link's `action`, and a tooltip's `on_escape` and `on_show`, are a `GotItAction`, an
`Rc` closure written `Rc::new(|s: &mut App| ...)`, as a menu's `on_dismiss` is: each may capture
what it needs, such as the row a tooltip belongs to. So may the body's links and `on_dismiss`.

- **Layout.** A step is its number in two digits, in the editor font (JetBrains Mono, which Ruwel
  bundles as Jewel does) and `step_foreground`; an icon is whatever the app builds. It goes 6 pt
  before a column of the bold header in `header_foreground`, 4 pt, the body in `foreground`, the
  link with 4 pt above and below it, and the buttons, 12 pt below and 6 pt above the balloon's
  padding. The secondary action is a link 16 pt after the button, centred on it. The buttons show
  only with a primary one, as in Jewel.
- **Width.** At most 280 pt, and 328 pt once the body takes five lines or more at 280, as Jewel
  widens it; a set `max_width` turns that off. The lines are those the body takes at 280,
  measured, so a body that takes fewer at 328 stays wide, and a new body text is measured anew,
  as Jewel starts again when the body changes. A body of more than one line is as wide as its
  maximum, as Compose lays out a paragraph that wraps.
- **Actions.** The primary button, in `theme.got_it_button`'s style, and the secondary action, in
  `secondary_action_foreground`, run their action and then `on_dismiss`. The link, in the tooltip's
  link colour, runs its action and leaves the tooltip open. A browser link (`GotItLink::Browser`)
  has the external link icon after its text. A press on any of them focuses it, as in Jewel, and the control that
  had the focus keeps its focus look meanwhile; it takes the focus back when the tooltip is
  dismissed.
- **With the keyboard.** Tab goes from the window's last control to the link and the buttons, and then to the
  window's first control. Escape closes the tooltip from its own controls too. When it closes after Tab got
  into it, its anchor gets the focus, not the control that Tab left. Jewel's tooltip can only be used with a mouse,
  apart from Escape on the anchor (see [the differences](#where-it-differs-from-jewel)).

### An image

`image: Some(GotItImage)` shows a bitmap above the rest, as Jewel's `GotItImage` does:

```rust
// Decoded once, kept in the app's state: the view builds the tooltip on every frame.
let image = GotItImage::png("tip_image", include_bytes!("promo.png"), Some("The new toolbar"), true).unwrap();
let tip = GotItContent { image: Some(image.clone()), ..tip };
```

- **Size.** Its size in pixels, taken as points, as Jewel draws it to match IntelliJ's Swing
  balloon: a 300 by 140 px PNG is 300 by 140 pt, drawn at twice its pixels at 2x.
- **Place.** Above the content, centred, with `image_padding` (4 pt above, 12 pt below), clipped to
  the balloon's `corner_radius`. With `show_border`, a 1 pt `image_border_color` outline is drawn
  over its edge.
- **Width.** The content is as wide as the image, which turns off `max_width` and the widening to
  328 pt, as in Jewel.
- **Tree.** Its node has the role image, its key, and `content_description` as its name.

![Two Got It tooltips from the got_it_image fixture: on the left, a picture with a yellow circle and a light rectangle on a blue-to-green gradient, outlined in gray, above one line of text; on the right, the same picture without the outline above four lines of text as wide as the picture](img/got-it-image.png)

The showcase's rich tip has an Image and an Image border checkbox, as Jewel's sample has.

`GotItImage::png` decodes a PNG with the `png` crate; `GotItImage { pixels, .. }` takes any
`rune::Pixels`. Jewel loads the image from the classpath by its path.

### A rich body

The body is a `GotItBody`, as Jewel's `buildGotItBody` makes one: a run of plain text, bold text
and links. A `&'static str` turns into a body of plain text.

```rust
let body = GotItBody::default()
    .append("Press ").bold("Tab").append(" to move on, or ")
    .link("tip_shortcuts", "see the shortcuts", |s| s.show_shortcuts())
    .append(".");
```

A link runs its action when clicked, or pressed with Enter or Space while focused, and leaves the
tooltip open. It is drawn in the tooltip's `link` colour, underlined while hovered or focused, as
Jewel's `TextLinkStyles` draws an inline link. The body's lines, which decide the width, are
measured with its bold text.

### Code, icons and browser links

`code`, `icon` and `browser_link` set boxes in the body's lines with `El::inline`, as Jewel's
`buildInlineContent` sets placeholders. Each box is a size in em of the default text style, centred
on the text's letters. It never splits across lines, and a line with no room for it breaks before
it:

- `code(text)` takes its length times 0.6 em, plus the editor font's letter spacing, and 0.7 em,
  by 1.3 em. The text is drawn in the editor font and `code_foreground`, centred on
  `code_background`, with a 3 pt radius, a 0.5 pt border in `code_foreground` and 2 pt of padding
  at the sides. The font's ligatures join, so `->` shows as an
  arrow. Empty code adds nothing, as in Jewel.
- `icon(description, build)` takes 1 em square, with what `build` draws centred in it. `build` gets
  the tooltip's icons, the hints of the balloon's theme and the scale.
- `browser_link(key, text, action)` is a link followed by a space and the external link arrow, which
  fills a box of 1 em: Jewel asks for 16 dp, and Compose caps it at the box's size.

![The showcase's Got It page with its rich tip open: below a Show rich tip button, a dark balloon whose body has the code ./gradlew is cool in a gray box with a light border, a blue info icon, and a blue link followed by a small arrow](img/got-it-rich.png)

The showcase's Got It page builds its rich tip's body from checkboxes for code, an icon, bold text,
a link and a browser link, as Jewel's showcase sample does.

```rust
let body = GotItBody::default()
    .append("Run ").code("gradle build").append(" ")
    .icon(Some("Run"), |icons, hints, scale| icons.icon_themed("expui/run/run.svg", hints, 13.0, scale).size(13.0, 13.0))
    .append(" or ").browser_link("tip_guide", "read the guide", |s| s.open_guide());
```

The body's node in the tree is named with Jewel's alternate text: the code's text, an icon's
description (a zero-width space without one), and " ↗" after a browser link. The text draws without
them. The body's lines, which decide the width, are measured with its boxes
(`rune::text::measure_inline`).

Jewel draws what the balloon holds as if the theme were as dark as the balloon
(`OverrideDarkMode`). On the light theme's dark balloon, the icons take their dark variants, the
arrow and the external link icon of a `GotItLink::Browser` included.

## The tooltip and its behaviour

`got_it_tooltip` is Jewel's `GotItTooltip`: it takes the anchor, whether the tooltip is visible, a
`GotItTooltip` with the content, where the balloon goes and what Escape and showing do, and
`on_dismiss`. It gives back the anchor, to put where it goes, and the balloon while the tooltip is
visible, to attach at the window root after everything it covers.

```rust
let tip = GotItTooltip {
    key: "tip", anchor_key: "next_button", container_key: None, content,
    position: GotItBalloonPosition::Below, alignment: (0.0, 1.0), offset: 0.0,
    on_escape: Some(Rc::new(|s: &mut App| s.skipped_with_escape = true)), on_show: Some(Rc::new(|s: &mut App| s.tips_seen += 1)),
};
let next = button(s, t, "next_button", "Next", ButtonKind::Outlined, true, |s| s.next());
let (anchor, balloon) = got_it_tooltip(s, cx, t, icons, scale, s.tip_open, &tip, |s| s.tip_open = false, next);
```

- **Escape.** While the tooltip is visible, Escape on the anchor (`got_it_anchor`, a box around it)
  runs `on_escape`, if any, and then `on_dismiss`, and goes no further. The box sees it before the
  controls inside the anchor, as Jewel's preview does (`El::on_key_preview`, #336): with a combo
  box's list open in the anchor, Escape dismisses the tooltip and leaves the list open. The
  anchor's other keys stay its own: Space still clicks a focused button.
- **`on_show`.** Runs once each time the tooltip appears, in the frame that mounts its balloon,
  as Jewel's `LaunchedEffect` (`El::on_mount`, #337).
- **The timeout.** A `GotItContent` with a `timeout`, in seconds, shows no buttons, as Jewel's.
  `GotItState`, which the app keeps and polls, says when the tooltip has shown that long, once for
  each time it shows, and when to wake:

  ```rust
  let p = s.tip_state.poll(s.tip_open, Some(3.0), clock);
  if let Some(at) = p.wake_at { tx.wake_at(at) }
  if p.timed_out { s.tip_open = false }
  ```

  The timeout starts at the first poll that sees the tooltip visible. Rune runs `poll` again after
  a handler, in the same frame, so the handler that opens the tooltip has nothing more to do. Only
  a handler that calls `tx.live_only()` must also call `tx.request_poll()`.
- **Dismissal.** As in Jewel, the tooltip never hides itself: a button, Escape and the timeout run
  `on_dismiss`, which must make `visible` false.

## Where it differs from Jewel

Jewel draws the balloon's 1 pt shadow and its 1 pt border on its whole outline, a path that joins the
rounded rectangle and the arrow. Ruwel draws the body as an element with Rune's rounded rectangle,
shadow and border, and the arrow as a triangle over it. The shadows match along the body. Two
differences remain, both recorded as allowed differences owned by #329, which has the measurements:

- Jewel's border is drawn inside the outline, in the balloon's colour, yet on the outline with the
  arrow it bleeds outside the top edge, so the row just above the balloon is darker in Jewel. On a
  plain rounded rectangle it doesn't.
- The arrow has no shadow in Ruwel, as Rune draws a shadow around an element's rounded rectangle
  only. It is about 0.6% of the balloon's pixels.

Tab gets to the tooltip's link and buttons in Ruwel, and not in Jewel (#982, docs/JEWEL_FINDINGS.md). Ruwel doesn't
copy it: a user without a mouse has to be able to use them too. Escape works there as well. After a press in the
tooltip, the control that had the focus still looks focused, as in Jewel. After Tab it doesn't, so that one control
looks focused.

Two differences in the tree come with the inline content. A browser link has the role link and its
text as its name, which Compose's link has not (#343, as for `link`). And Compose puts the node of
a link that follows code or an icon past the link's glyphs, shifted by the placeholders' alternate
text; Ruwel's covers them (#350, docs/JEWEL_FINDINGS.md).

In the pixels, Ruwel's link text draws 3 to 4% heavier than Jewel's. The parity check judges the
text's colour and the link's colour on their own, so this does not move the ink check (#352, see
"Text in more than one colour" in `docs/PARITY_HARNESS.md`).

## Tests

The `got_it_balloon` fixture has five buttons, each opening a balloon of plain text: below, above,
at the start and at the end of its button, and one below a button near the window's right edge. Its
scenarios, one for each, open the balloon and then press outside it, which leaves it open. The
oracle measures Jewel's, and the balloon's bounds match in all five. `the_balloon_goes_where_jewels_does`
checks the placement for each side and the offset, and `the_arrow_keeps_clear_of_the_corners` the
arrow's place.

The `got_it_content` fixture opens six tooltips: the body and the Got It button, a header with the
step 01, a secondary Skip action, a Learn more link, a body of five lines, and a maximum width of
200 pt. Its scenarios open each one; Got It, Skip and the link run their actions, the first two
dismissing the tooltip, and the pointer rests on and presses Got It, Skip and the link on the way.
The oracle measures Jewel's, and Ruwel's actions, order and dismissals match in every scenario.

The `got_it_behaviour` fixture has an Escape button that opens a tooltip with a Got It button, and a
list combo box that is the anchor of a second tooltip. Its scenarios press Escape on the focused
button, open the tooltip again, press Space on the button while the tooltip shows, and press Escape
with the combo box's list open. `the_anchor_keeps_its_own_keys` and `escape_and_on_show_are_jewels`
check the button's. The `got_it_timeout` fixture, which is timed (#282), opens a tooltip with a 2 s
timeout and steps the clock past it; `the_timeout_dismisses_as_jewels_does` checks it.

The `got_it_body` fixture opens two tooltips with a rich body: one line with a bold word and a link,
and a body that wraps over four lines, with a bold phrase and a link on its third line. Its scenarios
rest the pointer on the first link and click both; `the_bodys_links_are_jewels` checks that each
runs its action and leaves the focus on the button that opened the tooltip.

The `got_it_inline` fixture opens three tooltips. The first has code, an icon and a browser link on
one line. The second has code that goes whole to the second line of a body 200 pt wide. The third has
the same two lines in plain text, the control for the line height. Its scenario opens each one. A body of one line with code is 17 pt tall, as Jewel's, where one of
plain text is 15.5: Skia grows a trimmed line that a box passes (`TextStyle::compose_line_with_box`,
`wrapping_boxed`). Each box also draws where Compose puts it: at the size Compose gives it, cut down
to whole pixels; on its line's baseline as Compose places that line, which Rune's even lines miss by
a fraction of a pixel (`boxed_shifts`); and, for code, with the editor font's line at the box's top.
`inline_content_draws_in_boxes_and_names_the_body_with_its_text` checks the body's text, links,
boxes and sizes.

The `got_it_image` fixture opens two tooltips with `assets/got_it_image.png`, which the oracle has
on its classpath: one with a border, above one line of text, with a `max_width` of 200 pt that the
image overrides; one without a border, above a body that would widen the tooltip to 328 pt without
the image and wraps at its width instead. Its scenario opens each one.

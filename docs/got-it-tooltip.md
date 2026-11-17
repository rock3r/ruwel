# Got It tooltip

Jewel's `GotItTooltip` (`gotit/GotItTooltip.kt`) is a balloon with an arrow that points at a control
to introduce a feature, and stays until the app hides it. Ruwel is porting it in steps:

1. Its colours and metrics: `theme.got_it_tooltip` and `theme.got_it_button`, compared with Jewel's
   styling dump (#326).
2. A button and links with styles of their own: `styled_button`, `link_with_style` and
   `external_link_with_style` (#327).
3. The balloon and where it goes: `ruwel::got_it`, this page.
4. The content: header, body, link, buttons, icon or step, and the width rules.
5. The behaviour: buttons, Escape on the anchor, the timeout.
6. Rich text in the body.

![The showcase's Got It page in the light theme: an outlined button, and below it a dark balloon whose arrow points at the button's bottom centre, holding the text "Press Tab to move to the next field"](img/got-it.png)

![The same page in the dark theme: the balloon is blue](img/got-it-dark.png)

## The balloon

`got_it_balloon` builds the balloon as a popup at the window root, anchored to an element by its key:

```rust
if s.tip_open {
    let tip = || wrapping_text(&t.default_text_style, "Press Tab to move to the next field")
        .color(t.got_it_tooltip.colors.foreground).shrink().max_w(280.0);
    root = root.child(got_it_balloon(cx, &t.got_it_tooltip, "tip", "next_button", None,
        GotItBalloonPosition::Below, (0.0, 1.0), 0.0, tip));
}
```

- **Where it goes.** `GotItBalloonPosition` picks the side of the anchor: `Below` (Jewel's
  default), `Above`, `Start` or `End`. The alignment is the point of the anchor the arrow points at,
  as a Compose `BiasAlignment`'s biases: `(0.0, 1.0)` is the bottom centre. The arrow sits 24 pt
  from the balloon's leading edge, or its top edge at the start or the end, so the balloon goes
  24 pt before that point. The offset pushes it further from the anchor.
- **Near the window's edge.** Nothing flips it. The popup is kept inside the window, as Compose's
  `clipPosition` keeps Jewel's, and the arrow stays 24 pt in, so it no longer points at the anchor,
  as in Jewel.
- **Its shape.** A rounded rectangle with 8 pt corners and an arrow 16 pt wide and 8 pt tall on the
  side facing the anchor, kept clear of the corners. The fill is `got_it_tooltip.colors.background`,
  and the 1 pt border is `balloon_border_color`, which Int UI makes the same colour.
- **What closes it.** Nothing in or around it: it takes no focus, and neither a press outside nor
  Escape closes it, as Jewel's popup sets them (`GOT_IT_POPUP`). The app hides it, here with the
  same button.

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

## Tests

The `got_it_balloon` fixture has five buttons, each opening a balloon of plain text: below, above,
at the start and at the end of its button, and one below a button near the window's right edge. Its
scenarios, one for each, open the balloon and then press outside it, which leaves it open. The
oracle measures Jewel's, and the balloon's bounds match in all five. `the_balloon_goes_where_jewels_does`
checks the placement for each side and the offset, and `the_arrow_keeps_clear_of_the_corners` the
arrow's place.

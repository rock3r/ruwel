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

# Skeleton loading

A skeleton shows grey blocks where content will be, until the content is there. Then the blocks fade out, the content fades in, and
the height follows. Use it for content whose layout you know, such as a list, a card or a page of settings. For work with a known
length, use a [progress bar](controls.md).

![The showcase's Skeleton loading page. A light band goes over the grey blocks for two seconds, and then they fade to an article and a list of people](img/skeleton-loading.webp)

Jewel has no skeleton, so there is nothing to compare this with. It is a Ruwel extension, from
[#430](https://github.com/rock3r/ruwel/issues/430). The [specification](#specification) says what a Compose version must do to look and
behave the same.

## Show a skeleton while content loads

Keep a `LoadingState` in the app's state. Give `Loading` two functions: one for the skeleton and one for the content.

```rust
Loading::new("people", &s.loading).label("Loading the people")
    .view(cx, t, || skeleton(t, SkeletonShape::Row { diameter: 32.0, lines: 2 }), || people(s, t))
```

When the content arrives, tell the state in the same change:

```rust
rt.update(|s, tx| {
    s.people = people;
    s.loading.set(false);
    tx.instant();
});
```

`tx.instant()` stops Rune from sliding the parts below the content. `Loading` moves them itself.

The fade needs frames, so step it in the app's poll:

```rust
fn poll(s: &mut App, clock: f64, tx: &mut Tx) -> bool {
    let (changed, next) = s.loading.poll(clock);
    if let Some(at) = next { tx.wake_at(at) }
    if changed { tx.instant() }
    changed
}
```

`set(true)` shows the skeleton again, at once and without a fade. Start with `LoadingState::new(false)` when the content is already
there: then nothing fades.

`Loading` is as wide as its parent. During the fade both layers are in the window, so the skeleton and the content must not use the same
keys. The blocks of `skeleton` and `skeleton_like` have no keys.

## Choose the shapes

`skeleton` draws a generic shape. Put several in a `col()` or a `row()` for a bigger layout.

| Shape | Draws |
| --- | --- |
| `Text { lines }` | A block for each line of the default text style. If there are more than one, the last is shorter |
| `Circle { diameter }` | An avatar |
| `Block { height }` | An image or a card, as wide as its parent |
| `Row { diameter, lines }` | A row of a list: a circle, with lines next to it |

`skeleton_like` takes the blocks from the app's own layout, so they can't differ from it. Give it the function that draws the content,
with stand-in data:

```rust
Loading::new("people", &s.loading).view(cx, t, || skeleton_like(t, people(&stand_in, t)), || people(&s.people, t))
```

- A text gives a block for each of its lines, as wide as the text. The length of the stand-in text decides the width.
- An image, an icon, and a part with a background or a border give one block, with their own corners.
- A part that takes clicks and has a background or a border, such as a button, gives one block and not a second one for its label.
- A container gives nothing of its own. A card's background, for example, doesn't show.
- An empty part, such as a spacer, gives nothing, but takes its place.

Nothing of the stand-in content can be seen, clicked or focused. The rows of a virtual list and memoized parts are not there yet when
`skeleton_like` looks at the elements, so they give no blocks. Use `skeleton` for them.

## Change the look

| To | Do |
| --- | --- |
| Turn the shimmer off | `.shimmer(false)` |
| Use it on another background than the panel's | `.background(color)`. The shimmer has the colour of the background |
| Change the colour, the corners or the speed everywhere | Change `theme.extras.skeleton` |

## Reduced motion and screen readers

If the user asks the system for less motion, there is no shimmer, no fade and no moving height. The content replaces the skeleton at
once.

A screen reader finds one busy element, with the role of a progress indicator and the name from `label`, which is "Loading" if you set
nothing. It never finds the blocks. It finds the content as soon as the fade starts to show it.

## Specification

This part is for a version in another toolkit. The names are those that Jewel would use.

`SkeletonStyle` has these values:

| Value | Light | Dark |
| --- | --- | --- |
| `colors.background` | Int UI's disabled border: `Gray11`, `#DFE1E5` | Int UI's disabled border: `Gray4`, `#43454A` |
| `metrics.cornerSize` | 4 dp | 4 dp |
| `metrics.lineFraction` | 0.6 | 0.6 |
| `metrics.lastLineFraction` | 0.6 | 0.6 |
| `metrics.shimmerStrength` | 0.6 | 0.6 |
| `shimmerCycleDuration` | 1500 ms | 1500 ms |

**Lines of text.** Each line has one block. Its height is `lineFraction` of the line's height, rounded to whole pixels. Extra space
between the lines doesn't count: take 1.25 times the font size if the line is higher than that. The block is in the middle of its line,
also when the text has no space above its first line and below its last one, as with Compose's `LineHeightStyle.Trim.Both`. If there is more than one line, the last block is `lastLineFraction` of the others' width.

**Shimmer.** One band lies over the whole skeleton, not one over each block. It is as wide and as high as the skeleton. Its colour is the
background's, with an alpha that goes from 0 to `shimmerStrength` in the middle and back to 0. So the gaps between the blocks don't
change. The band moves at a constant speed from one width left of the skeleton to one width right of it, in `shimmerCycleDuration`, and
starts again. It is clipped to the skeleton.

**Fade.** It takes 300 ms with `FastOutSlowInEasing`, as Compose's `tween()` does. At progress `p`, the skeleton has the opacity `1 - p`, and
the content has the opacity `p` and lies above it. The height is `skeleton + (content - skeleton) * p`, rounded to whole pixels, and
clips both. The content takes clicks from the start.

**Back to loading.** The skeleton shows at once.

**Reduced motion.** No shimmer, no fade, no moving height.

In Compose, the API can be:

```kotlin
Skeleton(shape = SkeletonShape.Text(lines = 3))

Loading(isLoading = people == null, skeleton = { Skeleton(SkeletonShape.Row()) }) {
    People(people)
}
```

## How it is tested

`skeleton_tests.rs` checks the place and the colour of the blocks in both themes, the blocks from an app's layout against the real
layout, each frame of the fade, clicks during the fade, reduced motion, the shimmer's speed, and what a screen reader finds. The code is in
`rune-intui/src/ruwel/skeleton.rs`, and the values are in `rune-intui/src/ruwel/theme/skeleton.rs`.

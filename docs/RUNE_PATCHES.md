# Rune patches

Ruwel runs on Rune at the revision `setup.sh` checks out, with two patches applied on top. Each
patch is a file in the repository root. `setup.sh` applies them in order, and the provenance record
of every parity run says which ones were applied (`rune.patches`, see [PROVENANCE.md](PROVENANCE.md)).
Both are meant to go upstream to Rune. Until Rune has them, Ruwel keeps them here.

| Patch | What it adds | Upstream |
| --- | --- | --- |
| `rune-on_focus_change.patch` | `El::on_focus_change` | to propose to Rune |
| `rune-pixel-centring.patch` | Centring rounded to device pixels (#139) | to propose to Rune |

## rune-on_focus_change.patch

This patch adds `El::on_focus_change`, which calls a handler when an element gains or loses focus.
Ruwel's controls style themselves from their focus, as Jewel's Int UI does, so they need to know
when focus moves. `interactive` in `rune-intui/src/ruwel/interaction.rs` records it in `Ix`.

## rune-pixel-centring.patch

This patch makes Rune round a centred child's position to whole device pixels, as Compose does.

Compose places every node at whole device pixels. When `Alignment.Center` or `Arrangement.Center`
centres a child, Compose rounds the offset half up, with `roundToInt`. Rune places centred
children at fractional positions, so the two could draw the same content a device pixel apart. For
example, a 15.5-point link centred in a 24-point row sits at 8.5 device pixels at 2x. Compose puts
it at 9, and unpatched Rune at 8.5, which pixel snapping then draws a pixel shorter.

The patch changes `place` in `crates/rune/src/runtime/anchor.rs`, where Rune turns the layout into
element rectangles. For a child of a flex row or column, it rounds each axis the parent centres
the child on: across, through `align_items` or the child's `align_self`, and along, through
`justify_content`. It rounds half up at the display scale. A child placed with `absolute`, and any
axis that is not centred, keeps its exact position.

`rune-intui/src/ruwel/pixel_centring_tests.rs` checks the rounding at 1x, 1.5x, 2x and 3x, and
Rune's own test suite passes with the patch.

# Rune patches

Ruwel runs on Rune at the revision `setup.sh` checks out (`REV`), with patches applied on top. Rune
takes no pull requests, so Ruwel keeps its changes to Rune as patch files in the repository root
and moves `REV` to Rune's latest commit about every day (see "Updating Rune" below). `setup.sh`
applies the patches listed in its `PATCHES` line, in order, and the provenance record of every
parity run says which ones were applied (`rune.patches`, see [PROVENANCE.md](PROVENANCE.md)).

| Patch | What it adds |
| --- | --- |
| `rune-on_focus_change.patch` | Hover, focus, window focus and pointer move handlers that add up instead of replacing each other (#488, #561) |
| `rune-pixel-centring.patch` | Centring rounded to device pixels (#139) |
| `rune-scroll-a11y.patch` | Children scrolled out of view stay in the accessibility tree (#255) |
| `rune-input-requests.patch` | Ruwel's input requests, one patch for the file rule: `El::input_press_drags` (#285); `El::input_focus_empty_on_release` (#292); `El::on_any_press_seen` (#234); `El::key_layer` (#225); `El::on_window_key` (#560); `PressSeen::text_offset` and `rune::text::word_at`; `El::input_selection_unfocused`; `rune::window_blur_generation` |
| `rune-underline.patch` | Underlines placed and sized from the font's `post` table, as Skia's (#342) |
| `rune-line-trim.patch` | `El::trim_lines`: the leading above a text's first line and below its last line taken off, as Compose does (anomalyco/rune#107) |
| `rune-popup-surface.patch` | Drawing a subtree on a second surface (`El::native_popup`, #387) |
| `rune-popup-api.patch` | Native popups: the shared API, placement, input routing, reports and the dispatch to the hosts (#387); touch on a popup's surface routed like the window's own touches (#436) |
| `rune-popup-macos.patch`, `rune-popup-windows.patch`, `rune-popup-x11.patch`, `rune-popup-wayland.patch` | One native popup host per platform, prototypes (#387). The X11 host adds `WindowExtX11::x11_timestamp` to `rune-window`. The Wayland host reads touches on its popups' surfaces (#436), and opens a popup from a touch without a grab when the seat has no keyboard, as GNOME Shell 50.1 crashes on that grab (#498) |
| `rune-popup-probe.patch` | What `popup_host_probe` measures of the macOS popup host (#387) |
| `rune-focus-fallback.patch` | `Runtime::set_focus_fallback` and `App::focus_fallback`: focus whose element leaves the tree can go nowhere, as in Compose (#532) |
| `rune-text-baselines.patch` | `El::first_baselines` gives a text Compose's first baseline for one line and for several, and `El::one_line_height` its height on one line (#595); a flex row takes its baseline from the children that have one (#570) |
| `rune-keeps-motion.patch` | `El::keeps_motion`: a subtree whose layout and entrances keep their motion in a commit a handler made instant with `Tx::instant()` (#443) |
| `rune-keeps-enabled.patch` | `El::keeps_enabled`: a subtree that an ancestor's `El::aria_disabled` does not disable, as a disabled search field's clear button (#669) |
| `rune-whole-pixel-widths.patch` | `rune::text::set_whole_pixel_widths`: text widths rounded up to whole device pixels, as Compose sizes a paragraph (#532) |
| `rune-popup-headless.patch` | A headless run that stands in for a native popup host (`--popup-screen MARGIN`): popups placed on a virtual screen, not drawn by the window, and written by `--snap` as frames of their own with `<snap>.popups.json` (#389), and dismissed as `ParentDeactivated` when the script takes the focus away (#623) |
| `rune-popup-outside-click.patch` | `El::on_any_release`, and `PopupInput::AfterClick`: a popup the app dismisses itself after a click outside it, as Jewel's native popups are (#389) |
| `rune-image-loader.patch` | `ImageCache::load_transformed`: an app's function changes a decoded image's pixels before the mips, for Coil's `Transformation` (#709) |
| `rune-sequence-first-draw.patch` | `Sequence::from_first_draw`: a one-shot sequence that starts in the first frame that draws its element, as Coil's crossfade does (#727) |
| `rune-sequence-end.patch` | `El::on_sequence_end`: a call when an element's one-shot sequence has played out, so a crossfade lets its placeholder go (#729) |
| `rune-menu-foreign-tail.patch` | A macOS menu that the app sets again keeps the items AppKit added by itself, such as the View menu's Enter Full Screen, after the app's items (#749) |
| `rune-skip-dropped-decodes.patch` | A native decode job holds its image weakly, and a decoder skips a job whose image nobody holds any more; `Image::wait_unless`, a wait a cancel can end (#638) |
| `rune-content-scales.patch` | `SurfaceFit::FillWidth`, `FillHeight` and `Inside`, Compose's content scales, and a scaled image's size and offset on whole device pixels for every fit, as Compose draws a bitmap (#647) |
| `rune-popup-images.patch` | Images on a native popup's surface, drawn from the window's own textures (#548) |
| `rune-popup-corners.patch` | The right colour on the anti-aliased corners of a popup's snap (#550) |
| `rune-layout-bounds.patch` | `Tx::layout_bounds` in `El::on_layout`: whether each axis is fixed, bounded or left unbounded by a scroll viewport, as Compose's constraints would say (#743) |
| `rune-crop-origin.patch` | A cropped image that starts between two texels drawn from there, not from the nearest whole texel (#647) |
| `rune-web-video-first-frame.patch` | A paused clip in the browser shows its first frame, where it stopped the app in Chromium (#781) |
| `rune-unicode-line-breaks.patch` | `rune::text::set_unicode_line_breaks`: lines break by Unicode's rules alone, as in Compose, without Chromium's table for ASCII (#792) |
| `rune-strike.patch` | A strike placed and sized from the font's `OS/2` table, as Skia's (#808) |
| `rune-selection-radius.patch` | `SelectionStyle::radius`: how round the highlight of selected text is, 2 points unless set (#425) |
| `rune-mono-features.patch` | `El::font_features` and a style's features can turn ligatures on in `Family::Mono` (anomalyco/rune#12216, #428) |
| `rune-mono-ligature-lines.patch` | Lines with ligatures wait until they come into view, when the font's ligatures keep every character's width (anomalyco/rune#12217, #428) |
| `rune-styled-lines.patch` | Lines with bold or italic text wait too, when the bold or italic font keeps the size of the line (anomalyco/rune#12340, #428) |

A patch keeps to files of its own where it can, because that keeps it separable from the others
when Rune moves on. Many patches still change files that earlier patches change too. Each patch is
made where the patches before it in `setup.sh` are applied, so it goes on only after them, and
`tools/bump_rune.py` moves the patches to a new Rune as one stack (see "Updating Rune").

Paths in this document are under `crates/` in `vendor/rune`. Rune 8d5f8571 split the old
`crates/rune/src` into many crates, and the patches were ported to them: elements and their setters
are in `rune-el`; the runtime (commit, input, selection, popups) in `rune-runtime`; painting in
`rune-runtime-paint`; the accessibility tree in `rune-runtime-a11y` and `rune-a11y` (which replaces
AccessKit); layout in `rune-layout` (which replaces Taffy); text in `rune-text`, `rune-text-raster`
and `rune-text-types`; windows, popups and applications in `rune-host` and `rune-window` (which
replaces winit); images in `rune-image`; media in `rune-media-av`; the macOS menu in `rune-shell`;
and the tooling that runs a headless snap in `rune-devtools`. `crates/rune` re-exports the public API
and keeps most unit tests. Since Rune e216ae82, those tests are no longer part of the library: the
harnesses in `crates/rune/tests/*.rs` include the test files under `crates/rune/src` by path, so a
patch that adds a test file there also names it in a harness.

Since Rune 080b6271, a node's index is a slot that it keeps from one commit to the next, and slots are
not in tree order. A patch that needs tree order walks the nodes with `TreeState::walk_nodes` (or
`walk_nodes_rev`), and reads one node with `TreeState::node`.

Which patches share files, in the order they go on:

- `rune-line-trim.patch`, `rune-line-boxes.patch` and `rune-compose-caret.patch` change the same
  text fields and the same places that draw, hit or report a text's lines (see their sections).
  `rune-text-baselines.patch` adds fields to the same record (`TextLineTuning`, below).
- `rune-popup-api.patch` changes `rune-runtime/src/runtime.rs`, which `rune-input-requests.patch` and
  `rune-line-trim.patch` change too, to declare its modules. Every popup patch changes
  `rune-host/src/window/native_popup.rs` in lines of its own, and `rune-popup-probe.patch` changes
  `rune-host/src/lib.rs` and `crates/rune/src/lib.rs`, to declare the probe. The popup hosts own their
  platform files ([POPUP_HOSTS.md](POPUP_HOSTS.md), section 3).
- `rune-skia-pens.patch` and `rune-focus-fallback.patch` add a switch
  to `RuntimeConfig` (`rune-runtime/src/runtime/api/config.rs`) and the app options
  (`rune-host/src/app/options.rs`, `rune-host/src/window/spec.rs`).
- `rune-popup-headless.patch` and `rune-popup-outside-click.patch` go on last among the popup
  patches, in that order, and change files that earlier patches change too, in lines of their own;
  their sections say which. `rune-popup-images.patch` goes on after every other popup patch, as it
  changes lines of most of them, and `rune-popup-corners.patch` after that.
- `rune-mono-ligature-lines.patch` goes on after `rune-mono-features.patch`: both change
  `rune-text/src/layout/tabular/tests.rs`.
- `rune-styled-lines.patch` goes on after `rune-mono-ligature-lines.patch`, whose check of the font it uses.

A text's record, `TextSpec`, keeps only the fields most texts set. The rest wait behind
`TextSpec::cold`, a `TextCold` that is made on the first write, and Rune asserts that `TextSpec` is
112 bytes and `TextCold` at most 96 bytes on 64-bit targets (`rune-el/src/el/text_spec.rs`). The
patches keep to that, and the assertions are unchanged:

- `trim_lines` (`rune-line-trim.patch`) is a `bool` of `TextCold`.
- `compose_caret` (`rune-compose-caret.patch`) is a plain `f32` of `TextCold`, in points. 0.0 means
  unset: an `Option<f32>` would take 4 bytes more than `TextCold` has.
- `line_boxes` (`rune-line-boxes.patch`), `first_baselines` and `one_line_height`
  (`rune-text-baselines.patch`) live in a `TextLineTuning`
  (`rune-el/src/el/text_spec/storage.rs`). `TextCold::tuning` is an `Option<Box<TextLineTuning>>`: the
  box is allocated on the first write, and a text that sets none of the three pays 8 bytes. Their
  setters (`El::line_boxes`, `El::first_baselines`, `El::one_line_height`) write
  `t.cold.tuning_mut()`, and a reader reads through the same path. An unset field reads as its empty
  value (`None`, or NaN for the two baselines and the height).

A setter writes `t.cold.<field>` (or `t.cold.tuning_mut().<field>`), and a reader reads it through the
same path, so a text that sets none of them allocates nothing more. The setters are in
`rune-el/src/el/text.rs`.

A text node's layout is a `TextLayout`: one Parley layout, or a stack of
paragraph layouts for a field laid out by paragraph (`El::dir_by_paragraph`). The code that draws,
hits and reports a text reads it through `TextFlow` (`rune-text`). The patches that read a text's lines take a
`TextFlow` too. Where they need one Parley layout, they take it from `TextLayout::single`, and a
field laid out by paragraph does without them (see each section).

## rune-underline.patch

This patch draws a text's underline where Skia's paragraph draws Jewel's, from the font.

Rune drew every underline 2 points below the baseline, rounded to a device pixel, and 1 point
thick. Skia takes both from the font's `post` table (`Decorations::calculateThickness` and
`calculatePosition` in `modules/skparagraph/src/Decorations.cpp`). It draws a solid underline as a
filled band of the font's underline thickness, centred the underline position below the baseline,
at fractional pixels. Inter's values are -348 and 140 on 2048 units per em. For Inter 13 at 2x,
the band is 1.78 pixels thick and centred 4.42 pixels below the baseline.

The patch adds `underline_band` in `crates/rune-text/src/layout/underline.rs`, exported from
`rune-text` and as `rune::text::underline_band`. It reads the values from the run's `FontMetrics`,
which Parley fills from the same table. A font without them gets Skia's fallback: a fourteenth of
the font size for the thickness, and the thickness for the position. Two places use it: a span's
underline (`decorations_into` in `crates/rune-text/src/layout/decorations.rs`), and a link's
underline while it is hovered, focused or pressed (`crates/rune-runtime/src/runtime/selection/link_decos.rs`,
where the link's first run on the line gives the metrics). A Rune test in
`crates/rune-text/src/quality_tests.rs` checks the band for Inter's values and for the fallback. The
patch also updates Rune's own tests that compare with the underline's place:
`rune-text/src/layout/decorations_tests.rs`, `rune-text/src/layout/line_height_mode_tests.rs`,
`crates/rune/src/runtime/selection/links_tests.rs` and `crates/rune/src/text/runtime_tests.rs`.

Measured headless, fixture `got_it_body`, snap `gib2_rich_link_hovered`, in the column at x 516:
Jewel's underline covers device row 164 by 74 %, row 165 fully and row 166 by 3 %. Rune's covered
rows 165 and 166 fully before the patch, and now covers row 164 by 46 %, row 165 fully and row 166
by 31 %. Over the link's width, both bands are 1.776 pixels thick. Rune's band centre is 0.31 pixels
lower than Jewel's, as Rune's line puts the baseline at 160.99 and Compose's at about 160.68: the
glyphs, drawn on the rounded baseline, are within 0.09 pixels on both sides. The body's text mean
went from 14.43 to 11.80, within the budget of 12.


## rune-on_focus_change.patch

Since Rune 4918969f, Rune has `El::on_focus_change` itself (its #1985), which calls a handler when
an element gains or loses focus. Ruwel's controls style themselves from their focus, as Jewel's
Int UI does: `interactive` in `rune-intui/src/ruwel/interaction.rs` records it in `Ix`. This patch
no longer adds the handler; it keeps the chaining below.

The patch also makes the hover and focus handlers add up instead of replacing each other (#488).
In Rune, `El::on_hover_change` and `on_hover_change_any` replace the hover handler an element
already has. `interactive` sets a hover handler and a focus handler, so an app that set its own on
the same element lost one of them with no warning. With the patch, `on_hover_change`,
`on_hover_change_any` and `on_focus_change` run the new handler after the one the element already
has, in the order they were set. The change is live-only when both handlers say so.

The patch does the same for `El::on_window_focus` and the pointer move handlers, `on_pointer_move`,
`on_pointer_move_local` and `on_pointer_move_any` (#561). Rune replaces those too.
`track_window_activation` in `interaction.rs` sets `on_window_focus` and `on_pointer_move_local` on
the app's root, so an app that set either one on the root as well lost its own handler, or broke
`Ix::window_active` and the hover kept on a blur. With the patch, both run, in the order they were
set. Other handlers, such as `on_drag`, still replace.

The code is in `rune-el`. The setters of `on_hover_change`, `on_hover_change_any`, the pointer move
handlers (`crates/rune-el/src/el/layout/pointer.rs`) and `on_window_focus`
(`crates/rune-el/src/el/handlers.rs`) call `chain_pointer_fn` or `chain_bool_fn`, which
`crates/rune-el/src/el/handlers/setters.rs` defines and `handlers.rs` re-exports for the crate.
`on_focus_change` and `on_focus_change_any` (`crates/rune-el/src/el/focus.rs`) call Rune's own
`El::chain_on_focus_change_handler`.

Measured before the change, with the tests in `rune-intui/src/ruwel/interaction.rs`: an app handler
set before `interactive` never ran, and with one set after `interactive`, `Ix` didn't track the
hover. Both tests pass with the patch. For #561, `rune-intui/src/ruwel/window_activation_tests.rs`
sets the app's window focus and pointer move handlers before and after `track_window_activation`.
Without the chaining, the app's handlers set before it never ran, and with them set after it, `Ix`
didn't follow the window's activation. `crates/rune/src/el/observer_chain_tests.rs`, which the
patch adds, checks the order in Rune alone. The request for the hover part is
[rune-requests/CHAINED_HOVER.md](rune-requests/CHAINED_HOVER.md), a draft that is not filed.

## rune-pixel-centring.patch

This patch makes Rune round a centred child's offset to whole device pixels, as Compose does.

Compose places every node at whole device pixels. When `Alignment.Center` or `Arrangement.Center`
centres a child, Compose rounds the offset half up, with `roundToInt`. Rune places centred
children at fractional positions, so the two could draw the same content a device pixel apart. For
example, a 15.5-point link centred in a 24-point row sits at 8.5 device pixels at 2x. Compose puts
it at 9, and unpatched Rune at 8.5, which pixel snapping then draws a pixel shorter.

The patch adds `centred_on_pixels` in `crates/rune-runtime/src/runtime/anchor/layout.rs`, where Rune
turns the layout into element rectangles (`Measurement::place`). For a child of a flex row or column,
it rounds each axis the parent centres the child on: across, through `align_items` or the child's
`align_self`, and along, through `justify_content`. It rounds half up at the display scale, after
Rune mirrors a right-to-left row. What it rounds is the child's offset in its parent, not the
window position of the child or of the parent. Rune's at-rest pixel snap moves a parent and its
children as one rigid group, so an offset on whole pixels stays on whole pixels when the parent sits
on a fractional pixel (a scroll, an anchored overlay, a reflow). Rounding the window position instead
made a child's offset change with the parent's position, and text drew at another place during a
press scale's last frames than at rest (Rune's
`motion_gate::paint_tests::a_press_scale_release_does_not_flash_text_on_the_settle_frame`, which
failed with that rule). A child placed with `absolute`, a parent that is not a flex container, and
any axis that is not centred keep their exact position.

Inside a vertical scroll viewport the patch rounds the vertical position in the row instead
(#779): the nearest box around the child that a column stacks with others. In Jewel's list items the
label's box starts 1 pt down the row, 1.5 px at 1.5x, and a label rounded in that box alone landed a
pixel below Jewel's. `y_in_scrolled_row` adds up the offsets between the child's parent and its row,
which do not change when the content scrolls or when content above the row changes height. A row can
also rest on a fraction of a pixel, which Rune draws rounded, while it lays a text out from its exact
position: a label then moved up or down a pixel in a row that did not move. So in a scroll viewport the
patch lays a text out vertically from its box as Rune draws it, as Compose does: `Parent::exact_off` in
`crates/rune-runtime/src/runtime/paint/state/pixel_snap.rs`, and where `paint/build` in
`rune-runtime-paint` places a text (`primitives.rs`, `primitives/cold.rs`, `snapshot/node.rs` and
`snapshot/headless_step.rs`), at rest and while a press scale settles.

Every code path that places a node calls it, so a node lands at the same place however it was
laid out: the full pass (`anchor/layout.rs`), the cut rows of an eager scroll
(`runtime/commit/eager_scroll_cull/materialize.rs`), a live-size reflow (`commit/live_size/reflow.rs`), a
remount boundary (`commit/remount/boundary/solve.rs`) and the retained solve
(`commit/retained/solve.rs`), all in `rune-runtime`.

A node keeps no rectangle of its own: Rune reads it from the layout engine's boxes, and keeps a sparse
map of overrides for the nodes that sit elsewhere. The patch stores the rounded offset of a centred child
as such an override, and stores nothing when the rounding does not move the child. The engine's boxes
stay unrounded, so a later layout rounds from the exact offset again.

Since Rune 080b6271, a commit changes the tree in place, and the full pass and the remount boundary skip a
node whose box and parent did not change. `centring_rounds` stops that skip for a node that the rounding
moves, as its offset can change when only the padding around it did. The pass that places only the changed
nodes (`anchor/layout/incremental.rs`) gives way to the full pass when a changed node, or a child of one,
needs rounding. A flag, `NodeGeomFlags::CENTRED`, marks these overrides, because Rune ignores any other
override on a node that has no motion of its own (`motion/scene_access.rs`).

`rune-intui/src/ruwel/pixel_centring_tests.rs` checks the rounding at 1x, 1.5x, 2x and 3x, and
that labels in a scroll viewport stay on their pixels when content above them changes height, in
rows with and without a fill, that a label in a padded box of a row lands where Jewel's does, and that
a reused label is centred again when its row moves around it. The
patch also updates Rune's `crates/rune/src/runtime/tests/row_baseline.rs` for the offset rule.

## rune-scroll-a11y.patch

This patch keeps every child of a scroll viewport in the accessibility tree that screen readers get,
also the children scrolled far out of view, as Compose's tree has them.

Rune marks each scroll viewport as clipping its children (`clips_children`). The filter that the
platform adapters apply to the tree, `common_filter` in Rune's own `rune-a11y` crate (it replaces
AccessKit), then drops each child that lies outside the viewport, except the first one next to a
child that shows. This was measured on macOS with AccessKit's filter, which `rune-a11y` replaces. So
in the tab strips fixture, the default strip's Tab 6, wholly outside the strip, wasn't in the tree on
macOS, while Jewel's tree has it, and a VoiceOver user couldn't reach it. In a row of eight 100-point
buttons that scrolls in a 250-point viewport, the macOS tree had buttons 1 to 4 without the patch and
all 8 with it. Whether the new filter drops children on screen the same way was not measured on a
screen reader: Rune's test applies the filter to the tree.

The patch changes the filter, in `crates/rune-a11y/src/filter.rs`: `is_clipped_by_scroll_parent`
skips a parent that has `scroll_x` or `scroll_y`, so a scroll viewport drops no child. A viewport
keeps `set_clips_children` (`crates/rune-runtime-a11y/src/a11y/node.rs`), its scroll offsets and its
actions, and each child keeps its `scroll-into-view` action, so a reader that moves to a child out of
view scrolls it in. A parent that clips and does not scroll still drops the children outside it. Rune's tree dump (`crates/rune-runtime-a11y/src/a11y/dump.rs`) derives
the `clips` state from `clips_children`, which scroll viewports still set, so the dump and the
parity comparator, which clips Rune's bounds by that state as Jewel's tree does (#217), need no
change. The patch adds `a_reader_reaches_every_child_of_a_scrolled_row` to Rune's accessibility
tests (`crates/rune/src/a11y/tests.rs`), which applies `rune_a11y::common_filter` to that row. Ruwel
no longer needs `accesskit_consumer` as a dev-dependency.

`a_screen_reader_reaches_the_tab_scrolled_out_of_the_strip` in
`rune-intui/parity/src/fixtures/tab_strips.rs` applies the same filter to the tab strips fixture and fails
without the patch.

## rune-input-requests.patch

Since Rune 3c430c61 (its #3147), `El::key_layer` and `El::key_layer_up` are Rune's own, and this
patch no longer has them. The rest of this section is unchanged.

This patch holds separate requests to Rune, put together only because they change the same files
and no two patches may. When Rune takes one of them, its files below say what to take out of the
patch:

| Request | Files under `crates/` |
| --- | --- |
| `El::input_press_drags` (#285) | `rune-el/src/el/input.rs`, `rune-el/src/el/input/types.rs`, `rune-runtime/src/runtime/selection/click.rs`, `rune-runtime/src/runtime/input/pointer/press.rs`, `rune/src/runtime/input_click_tests.rs` |
| `El::input_focus_empty_on_release` (#292) | the same files |
| `El::on_any_press_seen` (#234) | `rune-el/src/el/focus.rs`, `rune-el/src/el/handlers.rs`, `rune-runtime/src/runtime.rs`, `rune-runtime/src/runtime/frame/step.rs`, `rune-runtime/src/runtime/input/{gesture,secondary,press_observer}.rs`, `rune-runtime/src/runtime/input/hit/register.rs`, `rune-runtime/src/runtime/input/pointer/press.rs`, the handler comparisons `rune-el/src/memo/verify/diff/handlers.rs` and `rune-runtime/src/runtime/commit/apply/keep_epoch/handler_eq.rs`, `rune/src/runtime/input/press_observer_tests.rs` |
| `El::key_layer`, `El::key_layer_up` (#225) | Rune's own since Rune 3c430c61 (`rune-el/src/el/focus/modal.rs`); the patch has none of it |
| `El::on_window_key` (#560) | `rune-el/src/el/focus.rs`, `rune-runtime/src/runtime/input/keys.rs` |
| `PressSeen::text_offset`, `rune::text::word_at` (TextContextMenu) | `rune-el/src/el.rs`, `rune-el/src/el/handlers.rs`, `rune-runtime/src/runtime/input/press_observer.rs`, `rune/src/text.rs` |
| `El::input_selection_unfocused` (TextContextMenu) | `rune-el/src/el/input.rs`, `rune-el/src/el/input/types.rs`, `rune-runtime/src/runtime/input/focus/query.rs` (`input_shows_selection`), `rune/src/el/selection_unfocused_tests.rs` |
| `rune::window_blur_generation` (inactive-window hover) | `rune-el/src/runtime/cx.rs`, `rune-el/src/runtime/mod.rs`, `rune-el/src/lib.rs`, `rune-runtime/src/runtime/cx.rs`, `rune-runtime/src/runtime/frame/wakes.rs`, `rune/src/lib.rs` |

### El::input_press_drags (#285)

This request adds `El::input_press_drags` to Rune's text fields. With it, a press of the primary
button on the field goes to the field's `on_drag` as well, so a component can see that a press began
inside the field without taking it. Ruwel's text field uses it so that a press in the field hides a
tooltip around it, as in Jewel.

Jewel's tooltip area sees every press on its content before the content does
(`PointerEventPass.Initial`), so a press on a `TextField` hides the tooltip. Ruwel's tooltip area
learns of a press from `note_press`, which every Ruwel control calls from its press handler. Rune
gives a text field its presses directly: `pointer_down` hands a press on a field to `input_down`,
which places the caret and starts the selection, and returns. The release returns early in the same
way. So neither the field's `on_drag` nor the area's hears the press. Rune means it this way:
`input_press_and_drag_selection_do_not_fire_on_press_or_on_drag` in Rune's tests checks that a press
or a selection on a field fires neither handler.

The patch leaves that as it is for every field that does not ask for it. A field built with
`.input_press_drags()` and an `on_drag` hears a `Phase::Down` when the press goes down
(`queue_press_drag_down`, called from `input_down_impl` in
`crates/rune-runtime/src/runtime/selection/click.rs`) and a `Phase::Up` when it comes up (the release
in `crates/rune-runtime/src/runtime/input/pointer/press.rs`). Placing the caret and selecting go on as
before. The drag hears no moves, which select text, and `on_press` still never fires. The flag is
stored in `InputSpec` (`crates/rune-el/src/el/input/types.rs`), and the method is in
`crates/rune-el/src/el/input.rs`.

A field that goes away while the button is down never hears the press come up, because its handlers
go with it. Rune's `PointerEvent::pressing` (Rune's own since 4918969f, its #2090; this patch
added it before) says whether a press of any button is held. Ruwel's tooltip area
starts no wait while it is true, so the next tooltip shows after the release even when the field is
gone.

The patch adds two tests to Rune's input tests for these:
`input_press_drags_sends_a_press_down_and_up_to_on_drag_and_editing_goes_on`, and
`a_pointer_move_says_whether_a_press_is_held_also_after_its_field_went_away`. The same patch also
carries `El::input_focus_empty_on_release`, which has a section of its own below.

The `field_press` scenario of the `tooltip_text_field` fixture measures it. A 120-point text field in a tooltip
area is hovered for 512 ms, pressed, held for 512 ms, released, left for 512 ms, moved over, and
left for 512 ms. The tooltip shows after these eight steps:

| | Move | Clock | Down | Clock | Up | Clock | Move | Clock |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Jewel | no | yes | no | no | no | no | no | yes |
| Ruwel without the patch | no | yes | yes | yes | yes | yes | yes | yes |
| Ruwel with the patch | no | yes | no | no | no | no | no | yes |

`a_press_in_the_text_field_hides_its_tooltip_as_jewels_does` in
`rune-intui/parity/src/fixtures/tooltip_text_field.rs` checks these steps and fails without the patch.
`a_field_removed_while_its_press_is_held_does_not_stop_the_next_tooltip` in
`rune-intui/src/ruwel/tooltip.rs` removes the field while the button is down, and checks that
another tooltip shows after the release.

### El::input_focus_empty_on_release (#292)

Rune focuses a text field when a press goes down on it, because the same step places the caret and
starts the selection (`input_down_impl` in `crates/rune-runtime/src/runtime/selection/click.rs`). Jewel's
`TextField` does that only when the field has text. In an empty field, Compose's mouse selection has
nothing to start on, so the field's tap focuses it, and a tap ends on the release.

A press on an empty, unfocused field built with the flag holds the pointer without focusing it.
`input_up_impl` in `click.rs`, called from the release in
`crates/rune-runtime/src/runtime/input/pointer/press.rs`, focuses the field and places the caret when the press comes up inside the field's box. A press that
leaves the field before it comes up does not focus it. A field with text focuses on the press as
before, so a drag still selects. The flag is stored in `InputSpec` (`crates/rune-el/src/el/input/types.rs`), and
the method is in `crates/rune-el/src/el/input.rs`.

Four scenarios of the `tooltip_text_field` fixture, whose field is empty, measure when it takes the
focus. The field is focused after these steps in Jewel, and in Ruwel with the flag. Without the
flag, Ruwel focused the field from the Down step on in the first three:

| Scenario | Press | Then | Release | Focused from |
| --- | --- | --- | --- | --- |
| `field_press` | in the field | holds 512 ms | in the field | the Up step |
| `field_drag_inside` | in the field | moves inside it | in the field | the Up step |
| `field_drag_out` | in the field | moves out of it | outside | never |
| `field_drag_in` | outside | moves into it | in the field | never |

With the text "Ada Lovelace" in the field on both sides, a measurement since taken out again, Jewel
focused the field on the Down step in the first three scenarios, and its selection after every step
matched Ruwel's: a caret at 7 for the click, 1 to 10 for the drag inside, and 1 to 12 for the drag
out. So the difference is the empty field's alone.

`input_focus_empty_on_release_focuses_an_empty_field_when_a_press_comes_up_inside_it` in Rune's input
tests checks a click and a drag out on an empty field, and a press and a drag on a field with text.
It also checks that a move with no button down after the click that focused the field selects
nothing: the release queues the field's press step with its focus, which takes it in the same frame,
and the press holds no capture any more for a move to extend. All 76 input tests pass, and so do the
1798 tests of Rune's library.
`the_empty_field_takes_the_focus_when_the_press_comes_up_inside_it_as_jewels_does` in
`rune-intui/parity/src/fixtures/tooltip_text_field.rs` plays the four scenarios and fails without the flag.

### El::on_any_press_seen (#234)

Since Rune 4918969f, Rune has an `El::on_any_press` of its own, which gives the press's
`PointerEvent` but neither `on_self` nor `text_offset`. The patch's observer is named
`on_any_press_seen`, so both exist; Ruwel uses this one.

`El::on_any_press_seen(f)` tells an element of each press in the window, of any button, without taking
it: `f` gets a `PressSeen` with the button, the press's window point and `on_self`, and the press
still goes where Rune routes it. Rune has no other way to see a press an element isn't the target of. A primary press goes to
one target, and a secondary press goes to the element that opens a menu for it
(`on_secondary_press`, on the release), never to a drag. So Ruwel's popups heard the primary and
middle buttons outside them, through the layer under the popup, but not the secondary one, where
Compose's outside listener dismisses a popup on a press of any button (`window/Popup.skiko.kt:440-452`
in ui-desktop 1.12.1).

Its contract, as the prototype on branch `agent/proto-234` measured and checked it:

- **Buttons.** Every button the window reports.
- **When.** A press that starts a new gesture. A press while another button is down, or while a
  press or a capture is held, isn't reported, as Compose skips its outside listeners then.
  The press that ends Rune's middle-click autoscroll (Windows and Linux) is reported too: the
  observers run before Rune hands the press to the autoscroll, and the release after it is noted
  as well, so the held buttons stay paired. Compose has no autoscroll, so every press reaches its
  outside listeners there.
- **Order.** The calls run at the start of the frame's input (`run_press_observers` in
  `runtime/input/press_observer.rs`, called from `runtime/frame/step.rs`), before the actions that frame's presses queued, the topmost observer first.
  No observer can stop another or the routing.
- **Who observes.** An element in an inert subtree, behind an open modal, or on its way out isn't
  told. A modal's own subtree is.

- **On self.** `on_self` says whether the press lands on the observing element by Rune's hit
  test: inside the part of it its ancestors' clips leave visible (a scrolling viewport's among
  them), and not on a hit target drawn over it that isn't one of its descendants. Every observer
  needs it, as it hears presses anywhere (the prototype had none; Codex found the context menu
  opening on a press over the part of its area a list scrolled away, #299). Rune records each
  observer's clipped rect and place in the draw order as it registers the hit targets
  (`register_node_hits` in `runtime/input/hit/register.rs`), and compares them with the topmost hit target
  at the press.

Beyond `on_self`, inside or outside is left to the observer. Ruwel's popup layer (`popup_layer` in
`rune-intui/src/ruwel/popup.rs`) observes on the layer under a focusable popup: a secondary press
outside the popup's panel, and outside every popup open over it (a menu's submenus, which the menu
passes as `PopupHandlers::covered_by`), dismisses it as the press goes down. The primary and middle
buttons still reach the layer's drag.

The patch's eight tests are in `crates/rune/src/runtime/input/press_observer_tests.rs`:
`observers_hear_a_press_topmost_first_and_before_its_target`, `every_button_is_reported`,
`a_primary_press_while_the_secondary_is_held_isnt_reported`,
`the_observers_are_found_again_after_a_commit`, `a_press_while_another_is_held_isnt_reported`,
`a_button_pressed_under_a_capture_still_counts_as_down`, `on_self_is_the_hit_test_s` (a press on
the part a viewport scrolled away, on the visible part, on a child, on a sibling drawn over, and on
the uncovered part), and `behind_a_modal_only_the_modal_s_observers_hear_a_press`. All 1822 tests
of Rune's library pass.
A press while another button's press holds the pointer goes nowhere, but every entry point
(`pointer_down`, `button_down`, `secondary_down`) still notes its button down before any early
return, so a later press with it held starts no new gesture and calls no observer (the prototype
returned before noting it in `pointer_down` and `button_down`).
`a_button_pressed_under_a_capture_still_counts_as_down` checks each button holding a capture with
each other one pressed under it.

In Ruwel, `a_secondary_press_outside_dismisses_the_menu_as_it_goes_down` in
`rune-intui/parity/src/fixtures/popup_menus.rs` plays the `right_press_outside` scenario: the menu closes as
the secondary button goes down outside it, once, and a right-click with the menu closed opens
nothing. `a_secondary_press_in_a_submenu_is_not_outside_the_menu` in
`rune-intui/parity/src/fixtures/popup_submenus.rs` checks a secondary press in a submenu that sticks out of
the menu. Both fail without the observer. `a_press_outside_dismisses_and_goes_no_further` in
`rune-intui/src/ruwel/popup.rs` checks the secondary button with the others.

An observer in a scroll viewport is noted in the space Rune paints it in, which since Rune e216ae82 is
the content's own. `press_lands_on` tests the press with Rune's `hit_contains`, which maps the point
into that space and clips it to the viewport.

### rune::window_blur_generation (inactive-window hover)

Compose keeps the hover of a window that loses its focus, and Ruwel gives that hover back
(`keep_hover_on_blur` in `rune-intui/src/ruwel/interaction.rs`). For that, Ruwel must tell a hover
that the blur ended from a hover that ended because the pointer left. Since Rune 4918969f, the blur
ends the hover in its own commit, one commit before the focus change reaches the view. A pointer
that leaves the window, with the blur in the next commit, looks the same by commit count alone.

`rune::window_blur_generation()` counts how many times a window on the thread has lost its focus,
as `rune::commit_generation()` counts commits. Rune counts the loss before it ends the hover for
it. Ruwel records the count with the leave: a leave with the same count as the blur is the blur's
own. `an_inactive_window_keeps_the_hover_until_the_pointer_moves` and
`a_pointer_that_leaves_the_window_ends_the_hover` in `rune-intui/showcase/src/showcase/mod.rs` check both
cases.

### PressSeen::text_offset and rune::text::word_at (TextContextMenu)

Jewel's text field opens its menu on a right press without taking the focus, and selects the word
under the pointer when the press lands outside the selection (measured with the headless oracle,
`text_context_menu` fixture). Rune's own field menu (`field_menu`) focuses the field and moves the
caret instead, and Rune exposes no way to find the text under a point. Two read-only primitives
fill that, and the policy stays in Ruwel:

- **`PressSeen::text_offset`.** When the topmost element under a press is, or is inside, a text
  input that edits text (`text_input(...).on_edit`), the byte of its text where a click there puts
  the caret: the click's own hit rule (`hit` in `rune-runtime/src/runtime/selection/click.rs`), with the field's
  inset and horizontal scroll, as `field_menu` places its caret. `None` elsewhere.
  `observe_press` already has the topmost hit target, so it finds the input from there
  (`press_text_offset` in `rune-runtime/src/runtime/input/press_observer.rs`).
- **`rune::text::word_at(text, offset)`.** The word a double-click selects: the range from the
  word segmenter that `unit_at` in `rune-runtime/src/runtime/selection/selectable/units.rs` uses for `Unit::Word`.

A field that wants its own menu keeps Rune's away with an `on_secondary_press` of its own: Rune then
moves neither the focus nor the caret on a secondary press, as Jewel doesn't.

The tests: `a_press_on_a_text_input_reports_the_caret_byte_there` in
`crates/rune/src/runtime/input/press_observer_tests.rs` (a press before the text, past its end, inside it, where a primary
click puts the caret, and off the field), and `word_at_takes_the_word_a_double_click_selects` in
`text.rs`. All 1824 tests of Rune's library pass.

### El::input_selection_unfocused (TextContextMenu)

Compose's text field draws its selection while it is unfocused too, in the same colours: after a
right press on a field that the press doesn't focus, Jewel's field shows the word the press selected
(`text_context_menu` fixture, scenario `caret`). Rune draws an input's selection only while the input
has the focus, as a browser's field does (`input_shows_selection` in `rune-runtime/src/runtime/input/focus/query.rs`). `El::input_selection_unfocused()`
is an opt-in for a text input: its selection is drawn with or without the focus; the caret still
shows only with it. Ruwel's `text_field` turns it on.

The test, `an_unfocused_field_draws_its_selection_only_with_the_option` in `crates/rune/src/el/selection_unfocused_tests.rs`, paints an
unfocused field with a selection in a colour of its own, and finds that colour's rects with the
option and none without it. All 1825 tests of Rune's library pass.

### El::key_layer (#225)

`El::key_layer(f)` and `El::key_layer_up(f)` let an element hear the keys while another element
keeps the keyboard focus, as Compose's focusable in-window popup does: the scene sends each key to
the focused layer only, and to the content behind only when no layer has focus. Rune sends a key
only to the focused element and its ancestors, so a popup heard keys only when its opener forwarded
them, and not at all while the focus was on any other control behind it, a text field included.

The prototype on branch `agent/proto-225` measured and checked this contract:

- **Which layer is active.** At most one: the last element in tree order with either handler that
  is mounted, not exiting, and that input may reach. A layer behind an open modal isn't.
- **Focus outside the layer.** A key-down goes to `key_layer`, then, if the layer leaves it, to the
  window's `on_key`, and nowhere else: no default button, no Tab traversal, no field editing, no
  paste, no input method events for the focused element. The focused element keeps its focus, and
  `on_focus_change` doesn't fire.
- **Focus inside the layer.** A key goes to the focused element first, as before. A key a text
  field inside the layer leaves comes to `key_layer`, and so does Escape, which the field doesn't
  take. Tab stays among the layer's controls, and Return presses the default button only inside it.
- **Releases.** A release goes to `key_layer_up` when its key-down went to the layer, and never to
  the content behind. A key that went down inside the layer goes up through the chain inside it,
  and, when nothing there takes the release and a field inside left its press to the layer, to
  `key_layer_up` too, so a layer that tracks the keys it heard sees each come up (the prototype
  stopped at the layer's root; `a_key_a_field_inside_the_layer_declines_goes_to_the_layer` checks
  it).
- **Keys held from before the layer.** Their repeats go to the layer like any key, and their
  release to `key_layer_up`, while the focus is outside the layer. The prototype consumed both. Jewel
  measures otherwise: on its split button (`scenarios/split_buttons/held_keys.json`), Down held
  opens the menu and its repeats move the focus among the menu's items, as Compose sends every key
  event, down, repeat and up, to the focused layer (`processKeyEvent` in
  `scene/CanvasLayersComposeScene.skiko.kt:292-293`, ui-desktop 1.12.1). The scenario's `key_up` of
  Down after the menu opens changes nothing in Jewel, and nothing in Ruwel, whose menu has no
  release handler. `a_key_held_from_before_the_layer_goes_to_the_layer` in the patch's tests checks
  both, and fails with the prototype's rule. A key held from another layer stays consumed.

Ruwel's focusable popups (`popup_layer` in `rune-intui/src/ruwel/popup.rs`) are key layers that
send every key to `forward_keys`. A popup that isn't focusable, as a combo box's list or a tooltip,
isn't one, and leaves the keys where they go.

Rune's own tests of it are in `crates/rune/src/runtime/input/key_layer_tests.rs`. In Ruwel, `keys_go_to_the_popup_while_a_control_behind_it_has_focus`,
`keys_go_to_the_popup_while_a_text_field_behind_it_has_focus` and
`escape_in_a_text_field_inside_the_popup_closes_it` in `rune-intui/src/ruwel/popup.rs` fail
without the layer.

### El::on_window_key (#560)

`El::on_window_key(f)` lets an element hear every key-down of the window, wherever the focus is,
before anything else, as AWT's `KeyEventDispatcher` sees a window's keys before its focus owner.
The inspector takes Escape with it to cancel pick mode or close its More menu. Without it, with a
control inside a modal of the inspected app focused, Rune dismissed the modal on Escape
(`focus_key`) before the window's `on_key` ran, and `El::on_key_preview` on the inspector's wrapper
did not help: the previews of a control inside a modal stop at the modal, because the elements
around it are outside the modal's scope.

The contract:

- **Order.** On a key-down, the window key handlers run first, in tree order, before an active key
  layer, the previews, the focused element and a modal's Escape. A handler that returns true
  consumes the key, and no other handler sees it.
- **Scope.** Every element that is mounted, not exiting and outside an `El::inert` subtree, behind
  a modal or not. Ignoring the modal's scope is the point of the hook.
- **Input methods.** Return and Escape during a composition stay the input method's.
- **Releases.** Key-downs only, as `El::on_key_preview`.

The handlers run in `el_window_key` (`crates/rune-runtime/src/runtime/input/keys.rs`). The patch's two
Rune tests, `a_window_key_handler_takes_escape_before_a_modal` and
`a_window_key_handler_comes_before_a_key_layer`, are not in the ported patch yet
(`crates/rune/src/runtime/input/key_preview_tests.rs` has neither). In Ruwel,
`escape_cancels_pick_mode_and_the_more_menu_before_a_modal` in `rune-intui/src/ruwel/inspector.rs`
fails without the hook.

## rune-line-trim.patch

This patch adds `El::trim_lines`, which takes the leading off above a text's first line and below
its last line, as Compose's default `LineHeightStyle` (`Trim.Both`) does. One line is then as tall
as the font's ascent and descent, `n` lines at line height `h` are `(n - 1) * h + ascent + descent`,
and the first baseline sits one ascent below the text's top. Before it, Ruwel gave Rune a shorter
line height for each style instead (`LINE_TRIM_SHIM`, anomalyco/rune#107).

Parley still lays the text out with whole line boxes. The patch reads the trim from the first and
last lines (`line_trim` in `crates/rune-text/src/layout/line_metrics.rs`): the space between a line
box and its content, which is the fonts' ascent and descent, or an inline box that is taller. It
takes the ascent and descent from the shaped runs, unrounded, because Parley's own content box
rounds each to whole pixels, and Skia rounds only their sum. The text's height loses both parts.
Every place that turns a text's top into the top of its lines moves up by the top part. A caret, a
selection and a link stay inside the trimmed lines (`text::trim_box`), as in Compose, whose trimmed
lines bound them:

| File (under `crates/`) | What it places |
| --- | --- |
| `rune-runtime/src/runtime/commit/text_layout.rs`, `text_layout/leaf_measure.rs`, `commit/inline.rs` | `text_extent`, for flights and inline boxes, and the measured height |
| `rune-runtime-paint/src/runtime/paint/content/text/{mod,field}.rs`, `content/clip.rs`, `paint/build/snapshot/text.rs` and `text/field.rs`, `runtime/text_fill.rs` | The glyphs, and which spec the selection highlights use |
| `rune-runtime-paint/src/runtime/paint/helpers.rs` | A field's caret and IME area as painted |
| `rune-runtime/src/runtime/selection/selectable/runs.rs`, `selection/rects.rs` | Selection highlights, in fields and in selectable text |
| `rune-runtime/src/runtime/selection/caret.rs`, `caret/reflow.rs`, `caret_browse/mod.rs`, `field_lines.rs` | A field's caret for scrolling |
| `rune-runtime/src/runtime/selection/links.rs` | Link boxes, and the boxes of a selection that the view reads |
| `rune-runtime/src/runtime/elements.rs` | The text size on `ElementInfo` |
| `rune-runtime/src/runtime/motion/live_latch/cold.rs`, `selection/stub/runtime.rs` | The same top, for a live latch and for builds without selection |

The helpers `trim_box`, `top_trim`, `text_height` and `height_to_line` are in
`crates/rune-runtime/src/line_trim.rs` and take a `TextFlow`. They read `TextSpec` and so cannot
live in `rune-text`. The setting is `TextCold::trim_lines` (`rune-el/src/el/text_spec/storage.rs`),
compared in `rune-runtime/src/runtime/commit/apply/keep_epoch/text_eq.rs` and
`rune-el/src/memo/verify/diff.rs`. Several of these files are changed by `rune-input-requests.patch`
too, so this patch must go on after it. Without the trim a text lays out exactly as before.

With `El::rounded_lines`, a trimmed height rounds to the nearest device pixel, as Skia rounds a
line, and not up. One line of Inter then has Compose's height at every common scale (see
[THEME.md](THEME.md)).

`crates/rune/src/runtime/line_trim_tests.rs` (and `crates/rune/src/runtime/text_fill.rs`) checks one line's height against the font's ascent and
descent, the height of several lines, the rounding, the first baseline as the layout and the
painting origin place it, the accessibility tree's first line, a link's box, a field's caret, and
that a press on a field's second line lands on that line. That test fails when presses are mapped
from the untrimmed top. A text cut by `El::max_lines` takes its last shown line's bottom from the
unrounded descent too, as `text::line_trim` does, so it is as tall as the same lines uncut.
`a_clamped_text_is_as_tall_as_the_same_lines_uncut` checks this at 1x to 2x; with Parley's rounded
descent, one line of Inter 13 at 1.75x was a device pixel short.

Since Rune 745f98ec a field whose text has a line break lays out by paragraph, one Parley layout per
paragraph (`TextLayout::Paragraphs`). The trim then takes the leading above the first paragraph's
first line and below the last paragraph's last line (`flow_trim`), and the field's measured height
is trimmed too. `a_field_laid_out_by_paragraph_is_trimmed_too` checks the first baseline and the
height of such a field; without that support the field kept its leading.

The parts of this patch that read a layout alone (`line_trim`, `flow_trim`, and from
`rune-compose-caret.patch` `caret_line`, `content_top` and `content_bottom`) are in
`crates/rune-text/src/layout/line_metrics.rs`, exported hidden from docs, with a mirror in
`rune-text/src/lite_api/hash.rs` for builds without `text-full`. Rune places a text in its box with
`text_y` (vertical alignment); the patch takes the trimmed leading off that place.

## rune-popup-surface.patch

This patch adds drawing a subtree on a second surface. `El::native_popup(name)` marks an element
as a popup root. The popup stays a subtree of the window's own element tree, with the window's
`Runtime`, state and coordinates, and can be laid out outside the window. Rune paints it into the
window's instance stream as usual, but doesn't cull it to the viewport or clip it to its
ancestors. `Split` finds each popup's run of the stream, and `Split::window_instances` is the
stream without the runs. A `PopupRenderer` draws a run on another surface: shifted to the
surface's origin, with a renderer and a glyph atlas of its own. `render_offscreen` does that
headless, so the drawing is tested without AppKit.

The request this patch prototypes is [rune-requests/POPUP_SURFACE.md](rune-requests/POPUP_SURFACE.md). That draft was not filed as written; its need was filed as [anomalyco/rune#1369](https://github.com/anomalyco/rune/issues/1369).

- The code is in two crates. The runtime part is `crates/rune-runtime/src/runtime/popup_surface.rs`
  (`Split`, `PopupPaint`, `ScaledRun`, `PopupAtlas`, `Runtime::paint_popups_at`), declared in
  `rune-runtime/src/runtime.rs`. `El::native_popup` is in `crates/rune-el/src/el/native_popup.rs`. The
  paint hooks are in `crates/rune-runtime-paint/src/runtime/paint/build.rs` and
  `build/finish/frame.rs`. The part that draws on a surface, `PopupRenderer` and `render_offscreen`,
  is `crates/rune-host/src/popup_surface.rs`, added by `rune-popup-api.patch`; `crates/rune/src/popup_surface.rs`
  re-exports it. The harness `crates/rune/tests/popups.rs`, which the popup patches add, runs the
  popup tests under `crates/rune/src` (`popup_surface/tests.rs` for this patch). The glyph atlas and outline code that
  the popup's atlas needs is in `rune-text-raster` (`atlas.rs`, `atlas/fill.rs`, `atlas/sparse/backing.rs`,
  `outline/store.rs`), `rune-text` (`lite_api/atlas.rs`, `lite_api/outline.rs`) and `rune-paint`
  (`atlas.rs`); `rune-render-core/src/upload/pages.rs` takes a small change too.
- The popup's glyph instances point into the window's atlas. The popup's atlas copies each mask
  they read from the window atlas's CPU pages, once, and points the instance at the copy. The
  window's atlas moves a mask only when it evicts a page, so a copy is kept by where it came from
  until the window's atlas resets. The popup's atlas is one 2048x2048 page: a frame whose masks
  don't all fit starts it over once, and a mask that still can't be copied isn't drawn.
- A popup whose root starts to leave is marked `exiting`, and `window_instances` leaves it out.
  This patch alone changes nothing the window draws: the window keeps drawing the whole stream,
  popups and their exits included, clipped to the window. A host draws `window_instances`
  instead, as the native popup host does.
- Rune copies a subtree that would paint what it painted last frame
  (`crates/rune-runtime-paint/src/runtime/paint/keep_scan.rs`) instead of painting it again. A copied
  subtree is not visited, so a popup root in it would not start its run of the stream. The patch
  keeps a popup root, and so every subtree that holds it, from being copied (`static_ok`). Debug builds never copy, so the tests above do not see this;
  release builds do.
- Since Rune 745f98ec an atlas makes its first page's CPU copy at its first mask, and the page's
  texture is only as tall as the rows its shelves used. The popup's atlas places its copies
  itself, so `Atlas::hold_rows` (in `rune-text-raster/src/atlas.rs`, mirrored in `rune-text/src/lite_api/atlas.rs`) makes the CPU copy and counts the copies'
  rows. `the_popup_page_counts_the_rows_of_its_copies` checks the rows.
- Since Rune e216ae82, Rune paints the content of a scroll viewport in the content's own pixels, and
  moves it with a table of nodes for the whole stream. A popup's renderer has no such table, so while
  the tree holds a popup root, the frame paints scrolled content in window pixels (`Split::rooted`).
  The cost is that the window's own scrolling takes the slower path while a popup is open.
- The paint cache compares what it copies with the viewport. A popup is painted outside the window, so
  `keep_viewports` (`rune-runtime-paint/src/runtime/paint.rs`) gives it no viewport. Without that,
  scrolling a popup's list below the window would have copied rows that differ. A caret or a dot cycle
  inside a popup stays in the stream and does not become a Core Animation layer of the window.
- The popup root must be a trailing child of the window root, as Ruwel attaches popups. It takes
  part in the window's hit test like any element (`rune-popup-api.patch` routes a native
  surface's input to it).
- Not drawn on a popup's surface: a matched flight or `El::raise` inside the popup, native surfaces
  and videos, `El::cache` layers and text drawn from outlines. Images are drawn with
  `rune-popup-images.patch`.
- `Runtime::paint_popups_at` paints popups again at the scale of the display each is on: it
  shapes their text at that scale, runs a paint pass that draws only the popups, and then runs
  the window's own paint again. `PopupRenderer::draw_scaled` draws the result
  ([POPUP_HOSTS.md](POPUP_HOSTS.md), section 4).

`cargo test -p rune --test popups popup_surface` in `vendor/rune` runs its tests (they are in `crates/rune`). One renders a popup
with text offscreen and checks it pixel for pixel against the window's own render of it. Three
paint a popup at another scale (1x, 2x, 1.5x) and check it pixel for pixel against a window at
that scale.

## The popup patches: rune-popup-api, rune-popup-macos, the other hosts, rune-popup-probe

These patches are the real popups prototype. [POPUP_HOSTS.md](POPUP_HOSTS.md) describes the API,
the placement rules, which Rune files each patch owns, and what each platform host must do and
measure.

- `rune-popup-api.patch`: `rune::runtime::popup_api` (`crates/rune-runtime/src/runtime/popup_api.rs`:
  `place`, `PopupRequest`, `PopupEvent`, the `xdg_positioner` placement in `popup_api/place.rs`),
  input routing from a popup's surface (`Runtime::popup_input`), dismissal, the reports, and
  `crates/rune-host/src/window/native_popup.rs`, the one place the window calls a host, with `restack`: the order in which a host closes popups when it may close only the topmost one (Wayland). `cargo test -p rune --test popups` in `vendor/rune` runs its tests (in `crates/rune`, because the tests of
  `rune-host` code do not build alone).
- `rune-popup-macos.patch` (`rune-host/src/window/native_popup/macos.rs`): each popup on a borderless, non-activating `NSPanel`, a child window
  of the window, placed before its first frame shows and closed as soon as its root starts to
  leave. That follows Jewel as read in its source: `PopupContainer.kt` and `Popup.kt` (jewel-ui
  0.43.0) have no enter or exit transition, and the combo box composes its popup only
  while it is visible (`ComboBox.kt:473`). It wasn't measured against Jewel. The panel takes the
  mouse and a local event monitor routes it to the popup. A global event monitor dismisses the
  popups on a press in another app. Each panel draws at its display's scale. The request it prototypes is
  [rune-requests/NATIVE_POPUP.md](rune-requests/NATIVE_POPUP.md). That draft was not filed as written; its need was filed as [anomalyco/rune#1369](https://github.com/anomalyco/rune/issues/1369).
  `cargo test -p rune --test popups native_popup` runs its test (`crates/rune/src/native_popup_macos_tests.rs`).
- `rune-popup-windows.patch` (`native_popup/windows.rs`): the Windows host. Each popup is a window of its own that never
  takes the keyboard (`WS_EX_NOACTIVATE`), owned by the window, and drawn at its display's scale.
  [POPUP_HOSTS.md](POPUP_HOSTS.md) section 10 says what it does and what was measured.
- `rune-popup-x11.patch`, `rune-popup-wayland.patch`: the X11 host (override-redirect windows on a
  `rune-x11` connection of its own) and the Wayland host (`xdg_popup` on the parent's `xdg_surface`,
  which `rune-window` gives through `WindowExtWayland::xdg_surface()`). The X11 patch also adds
  `WindowExtX11::x11_timestamp` to `rune-window` and `XcbConn::get_image` to `rune-x11`. [POPUP_HOSTS.md](POPUP_HOSTS.md) sections 4, 5 and 8 say what they do
  and what was measured.
- `rune-popup-probe.patch`: an event log, the panels' present times and a snapshot of the windows,
  in `crates/rune-host/src/window/native_popup/probe.rs`, declared in `rune-host/src/lib.rs` as
  `native_popup_probe` and re-exported as `rune::native_popup_probe` (`crates/rune/src/lib.rs`).
  It watches the macOS host through `macos::WATCH` and changes nothing it does.
  `cargo run --bin popup_host_probe` in `rune-intui` measures placement, owner moves, the cost of 1
  to 3 panels and what happens when the window is made again; `--drag` adds a title-bar drag by a
  person, `--menu 10|20|mixed` times a menu popup's first frame, `--cost` runs only the cost
  phase, and `--placement --rounds N` only the placement phase, N times. `--input` measures input
  on a popup and each way it is dismissed, with mouse and key events the probe posts to its own
  event queue (`native_popup_probe::post`); it never moves the cursor or sends input to another
  app.

## rune-skia-pens.patch

This patch places glyph pens on Skia's quarter pixels when an app asks for it (#449). Rune's
CoreText modes, the default on macOS, floor each pen to the steps CoreGraphics quantises to at the
glyph's size: halves from 16.7 to 33.3 ppem, so Inter 13 at 2x (26 ppem). Skia, which draws
Compose's text on every platform, rounds pens to quarter pixels instead ((x + 1/8) × 4, floored).
A glyph after the first then lands up to half a pixel left of where Jewel draws it: in the
glyph_offsets fixture, the r of "Er" was 0.27 px left of Jewel's and the r's of "rrrrrrrr" 0 to
0.53 px, in quarter steps, the same on screen and headless.

`App::skia_pens(true)` (`crates/rune-host/src/app/options.rs`) and `WindowSpec::skia_pens`
(`rune-host/src/window/spec.rs`) turn it on for an app's windows, headless runs, hot reload and the
web. It is a field of `RuntimeConfig` (`crates/rune-runtime/src/runtime/api/config.rs`, applied in
`runtime/init.rs`), which every host applies with `Runtime::configure`, so the patch does not change
each host; `Runtime::set_skia_pens` (`rune-runtime/src/runtime/paint/blend.rs`) and
`TextSystem::set_skia_pens` (`rune-text/src/system/pipelines.rs`) are for a runtime or a text system
of its own. The glyph code that places pens is in `rune-text-raster`: `place`
(`atlas/place.rs`) and `quarter_pens` (`raster/windfoil.rs`, state in `raster/state.rs`) then take
Skia's pens in every mode. The glyphs still rasterise in the mode's
own way, CoreText's masks with its dilation by default, each kept in the atlas under its phase.
Off by default, so Rune draws as before.

Ruwel turns it on for every app (`fixtures/mod.rs`, `inspector::attach`) and in
`ruwel::fonts::text_system`. With it, every r of the glyph_offsets fixture is within 0.03 px of
Jewel's, and the text_fields allowance for "Erro" (text ink delta 8) is no longer needed.
`ruwel::fonts`'s `glyph_pens_sit_on_skias_quarter_pixels` checks that each r of "rrrrrrrr" draws
the mask and pixel of a lone r at Skia's pen; without the option the third r lands a pixel left
with another mask.

`rune-text` keeps the switch for builds without `text-full` in `lite_api/system.rs`. Rune's test of
the pens is `rune-text/src/raster_tests/raster/subpixel_tests.rs`.

## rune-line-boxes.patch

This patch lets a text move its line boxes off Rune's lines (#464). `El::line_boxes(lift, top,
bottom, min_height)` draws the caret, the selection and the link boxes `lift` points above the
lines Rune lays out, and keeps them between `top` points below the text's top and `bottom` points
above its bottom. The text's bottom is its lines' or `min_height` points down, whichever is
lower: a text taller than its lines (`El::min_h`) keeps its boxes to the height it shows. The
glyphs stay where they are. A scroll that reveals the caret takes the same box.

Ruwel's wrapped text (`ruwel::wrapping`) is laid out at Compose's middle line pitch and pulled into
place with margins, so its glyphs sit on Jewel's rows. Its line boxes did not: Rune centres a
line's leading on the font, where Compose's proportional alignment puts more of it above the
baseline, so Compose's line boxes sit higher on the same glyphs, by `middle - top margin - first
line` device pixels, the same for every line: 1 px for Inter 13 on 17 at 2x. A text area's caret
on a middle line ended 0.5 pt lower than Jewel's, and moving it past the area's bottom scrolled
0.5 pt further than Jewel at each line (15, 32.5, 50 and 67.5 points against 14.5, 32, 49.5 and
67 in the text_areas fixture). With the lift, and the box kept inside the text, which gives
Compose's trimmed first and last lines, the area scrolls as Jewel's does.
`text_field`'s `down_reveals_the_caret_s_line_as_compose_boxes_it` checks the four offsets and
fails without the lift; Rune's `line_boxes_lift_the_caret_and_keep_it_inside_the_text` checks
the box on a first, a middle and a last line. At 1.75x, Inter 13 on 17 has lines of 28, 30 and 29
px, and one line takes a minimum height of 31 px less 3 px of margins; measured from the layout's
30 px the box of one line was 27 px, against Compose's 28. `text_field`'s
`a_one_line_area_s_caret_is_compose_s_single_line_at_1_75x` and Rune's
`line_boxes_keep_to_a_minimum_height` fail without the minimum height.

The patch adds an argument for the scale to `trim_box` (`crates/rune-runtime/src/line_trim.rs`) and so
changes its callers: `rune-runtime-paint/src/runtime/paint/helpers.rs` and
`build/snapshot/text/field.rs`, `rune-runtime/src/runtime/selection/{caret/reflow,field_lines,links,rects}.rs`
and `selection/selectable/runs.rs`. The setting lives in `TextLineTuning::line_boxes`
(`rune-el/src/el/text_spec/storage.rs`), set by `El::line_boxes` in `rune-el/src/el/text.rs` and
compared in `rune-runtime/src/runtime/commit/apply/keep_epoch/text_eq.rs`; Rune's test is in
`crates/rune/src/runtime/line_trim_tests.rs`. `rune-line-trim.patch` changes all of these files too,
so this patch goes on after it.

## rune-compose-caret.patch

This patch draws a text field's caret as Compose draws its cursor, when the field asks for it
(#479). Rune draws the caret over the middle 80% of its line box, 1.5 points wide: 27 px tall and
three pixels wide at 2x on a text area's line, 25 px in a one-line field. Compose's cursor
(`SkiaParagraph.getCursorRect`) runs from the line's baseline up by its ascent and down by its
descent, which Skia scales by the line height over the font's height, except the first line's
ascent and the last line's descent, which `Trim.Both` keeps the font's own. On a new empty last
line neither is more than the font's own. It is `floor(1.dp)` pixels wide, centred on a pixel
(`TextFieldSelectionState.calculateCursorRect`). Measured in the oracle at 2x: 33.5 px on a text
area's last line, 31.5 px on a new empty line and 31 px in a one-line field, each 2 px wide.

`El::compose_caret(line_height)` takes the style's line height, not the pitch the text is laid
out at, since Ruwel's wrapped text is laid out at Compose's middle line. `input_caret` in
`rune-runtime-paint/src/runtime/paint/helpers.rs` then draws it that way; the caret that a scroll reveals keeps the line
box. Ruwel's text fields and areas turn it on. Rune's
`a_compose_caret_spans_the_fonts_extents_around_the_baseline` checks the span on the first, the
middle and the last line and on a new empty one; in the text_areas fixture the caret's columns and
rows are Jewel's to a partial pixel, and the text_areas allowance for the last line's caret goes.

The setting is `TextCold::compose_caret`, a plain `f32` where 0.0 means unset. `caret_line` in
`crates/rune-text/src/layout/line_metrics.rs` finds the
caret's line, its baseline and its font, also in a field laid out by paragraph (a text area with a
line break): there the text's first line is the first paragraph's first line, its last line the
last paragraph's last one, and an empty paragraph takes the field's base font. The Rune test also
checks such a field's first line and its new empty last line. The patch changes `rune-el/src/el/text.rs`, `text_spec/storage.rs`,
`rune/src/runtime/line_trim_tests.rs`, `rune-runtime-paint/src/runtime/paint/helpers.rs` (`compose_caret_span`),
`rune-text/src/layout/line_metrics.rs` and `lite_api/hash.rs`, which `rune-line-trim.patch`
changes too, and `rune-runtime/src/runtime/commit/apply/keep_epoch/text_eq.rs`; it goes on after
the line patches.

## rune-whole-pixel-widths.patch

This patch lets an app size its texts to whole device pixels, as Compose does (#532). Rune
745f98ec rounds a text node's width up to a 64th of a device pixel, as Chromium keeps a text run's
width in `LayoutUnit`s (upstream 27e58efa), and `text::measure` the same. Before, Rune rounded a
text node's width up to a whole device pixel, and `measure` up to a whole point. Compose rounds a
paragraph's width up to a whole pixel (`ceil(width)`), so Ruwel's labels must keep whole pixels.
With the 64th, "Settings" in Jewel's Inter 13 at 2x measured 99.546875 px against Compose's 100,
and a menu as wide as its widest item came out a fraction of a pixel narrower than Jewel's: the
popup_menus fixture's menu was 167.234 pt wide against Jewel's 167.5, and the context_menus one
105.25 against 105.5.

`rune::text::set_whole_pixel_widths(true)` sets it for the whole process, as
`rune::text::set_pretty_wrap` does. `text_width` (`crates/rune-text/src/layout/line_metrics.rs`) then
rounds up to a whole device pixel, and every place that sizes a text reads it. The setting is a global, not
an `App` option, because `text_width` has no runtime to ask. Ruwel calls it in
`ruwel::fonts::compose_text`, from `ruwel::fonts::app`, `ruwel::fonts::text_system` (and so
`ruwel::fonts::runtime`) and the fixtures' specs. No Ruwel test measures text on a bare
`rune::Runtime::new`, so none depends on the order tests set the flag in. The patch adds `crates/rune-text/src/whole_pixel_widths.rs` and changes `rune-text/src/layout/line_metrics.rs`,
`lite_api/mod.rs`, `exports.rs` and `lib.rs`, and `crates/rune/src/text.rs`, which re-exports
`set_whole_pixel_widths`. Rune's
`a_width_rounds_up_to_a_64th_or_to_a_whole_pixel` (in `whole_pixel_widths.rs`) checks the rounding; Ruwel's
`settings_is_as_wide_as_in_compose` and the menu fixtures' tests fail without it.

## rune-focus-fallback.patch

This patch lets an app keep the focus nowhere when the focused element leaves the tree, as Compose
does (#532). Since Rune 8e402e14, focus whose element leaves goes to a neighbour of it, so that
a screen reader and the next Tab keep their place. Compose clears the focus of a node that leaves
its composition. In Jewel, a click on a search field's Clear button empties the field and hides the
button, and nothing has the focus after; with Rune's fallback the focus went to the next control.
The on-screen gate measured it in the search_text_fields fixture: "search_history",
"search_decorated" and "dark_search_disabled.clear" took the focus where Jewel reports none. The
same happened after a context menu item's click, which closes the menu.

`Runtime::set_focus_fallback(false)` (`crates/rune-runtime/src/runtime/input/focus/set.rs`) turns the
fallback off, and `App::focus_fallback(false)` (`rune-host/src/app/options.rs`; also
`WindowSpec::focus_fallback` in `window/spec.rs`, through `RuntimeConfig` in `runtime/api/config.rs`)
does it for an app's windows. It is on by default, so Rune behaves as before. `focus_fallback` in
`runtime/input/focus/set/fallback.rs` then returns nothing, and the flag is part of the focus state
(`runtime/input/focus_machine.rs`). This also
skips the fallback's search in the new tree for a focused node that only moved
(`fallback_in_new`): Compose clears the focus of a node that leaves, moved or not. Ruwel turns it
off in `ruwel::fonts::runtime` and `ruwel::fonts::app`, which every Ruwel app starts from.

Rune's `focus_falls_back_to_a_neighbour_by_default` and
`without_the_fallback_focus_goes_nowhere_as_in_compose` check both settings. Ruwel's
`a_clear_button_that_goes_leaves_nothing_focused` (search_text_fields) and
`the_context_menu_takes_the_steps_jewels_does` fail with the fallback on. Rune's tests are in
`crates/rune/src/runtime/input/focus_fallback_tests.rs`. The patch changes `rune-host/src/app/options.rs`
and `window/spec.rs`, which `rune-skia-pens.patch` changes too.

## rune-text-baselines.patch

Since Rune 3c430c61 (its #4543), `El::items_baseline` and `El::self_baseline` are Rune's own. This
patch keeps `El::first_baselines`, `El::one_line_height` and the row baseline from the children that
have one (#570, in `rune-layout`, which replaces Taffy and `rune-taffy`). Its fields live in the boxed
`TextLineTuning` (see above), so `TextCold` stays within 96 bytes.

This patch lets a row align its children by their first baselines, as Compose's
`Modifier.alignByBaseline()` does in a `Row` (#556). Jewel aligns a label beside a field this way,
and a row of texts in several sizes needs it: aligned at the top, a small text sits high beside a
big one, and aligned at the bottom it is still off by the difference of their descents. Rune's
layout, `rune-layout`, already aligns flex items by baseline (`AlignItems::BASELINE`), and takes a
box's baseline from its first child, but Rune's text leaves reported none, so it aligned their
bottom edges.

`El::items_baseline` and `El::self_baseline` set `align-items` and `align-self` to `baseline`.
The text leaf measure (`crates/rune-runtime/src/runtime/commit/text_layout/leaf_measure.rs`,
`compose_first_baseline`) gives a text leaf its first baseline: its top
padding and border, then its first line's baseline less the leading `El::trim_lines` takes off.
Compose reports a text's `FirstBaseline` in whole pixels, and from Skia's line, whose height Skia
rounds to whole pixels with what the rounding adds or takes above the baseline. So for one trimmed
line on whole pixels (`El::rounded_lines`), the baseline is the line's rounded height less its
descent, not the font's ascent where Rune paints it, and it goes to the nearest whole device pixel.

The baseline_row fixture measures it, at 2x: Jewel's small, h0 and default texts and an h2 text in a
box with 6 points of padding above it, in a row with `alignByBaseline()` on each. Jewel puts their
tops at 25, 12, 23.5 and 12.5 points; Compose reports first baselines of 21.69, 47.94, 24.73 and
35.32 px, which it rounds to 22, 48, 25 and 35. Without the patch Ruwel could only align them at
the top, all at 12, up to 13 points off; asking the layout for baseline alignment without the baselines
aligns their bottoms instead, at 28.5, 12, 26.5 and 14. With the font's ascent as the baseline (21.31, 48.44,
25.19 and 34.88 px), the small text came out half a point below Jewel's. With the patch all four
match Jewel's tops.

The fixture's second row puts a text beside a default button, a text field and a link, each with
`alignByBaseline()`: each gives its text's baseline and lands where Jewel puts it, the button and
the field within a quarter of a point (Compose centres their text on a whole pixel before it reads
the baseline, and Rune moves it there only as it places it). The third row puts a text beside a
checkbox. Upstream's flex row takes its baseline from its first item, the checkbox's icon, and counts
an item with none as its bottom edge, so the text there sat 7 points below Jewel's (top 105.5
against 98.5). Compose's `Row` takes the highest `FirstBaseline` of the children that have one,
or none. The patch does the same in `rune-layout` (#570): `finish_flex` in
`crates/rune-layout/src/flex/mod.rs` reports, for a flex row, the highest baseline of its in-flow
children that have one (`FlexItem::own_baseline`, set in `flex/{setup,align,fast_row}.rs` and
`scratch/mod.rs`), from where each child was placed, and none when no child has one. When Rune lays
out only a remount boundary again, `row_first_baseline` in
`crates/rune-runtime/src/runtime/commit/remount/boundary/solve.rs` takes the row's baseline the same
way from all its children, not only the first.
The text beside the checkbox then sits at 98.25, a quarter of a point from Jewel's, as beside the
button and the field.

Rune's `a_baseline_row_places_its_texts_where_compose_does` checks the four tops against Jewel's
and fails without the patch; `a_row_takes_its_baseline_from_the_children_that_have_one` checks a
label beside a row that starts with boxes without text, and fails without the `rune-layout` change
(the label 2.25 points off). Both are in `crates/rune/src/runtime/baseline_tests.rs`. A stack of paragraphs (a by-paragraph text field) reports no baseline,
and a text of more than one line takes its first line's baseline without Skia's rounding.

### Given first baselines (#595)

Ruwel's `wrapping_text` lays a paragraph out at Compose's middle line pitch and pulls it into place
with margins, so its first line's baseline is where a middle line puts it, the same for one line and
for several. Compose's isn't: it trims one line at both ends, so its baseline is the trimmed line's
height less the font's descent, and the first of several lines only above, so its baseline is that
line's height less the untrimmed line's descent, each rounded to a whole pixel. `El::first_baselines(one,
many)` sets the first baseline a text reports, in points below its top, for one line and for
several; `first_baseline` returns it in place of the line's, by the number of lines laid out. The
glyphs stay where they are. `wrapping_text` sets it from `TextStyle::compose_first_baselines`, plus
the margin it takes off above.

The typography fixture (#569) measures it, at 2x: each style of Jewel's typography in a wrapping text
beside an Inter 13 label, aligned by baseline. Without it, three of the sixteen cases were a pixel
off Jewel's: H1 on one line (Inter 22 on 28, Compose's baseline 42 px down, Rune's line 43), H0 on
several lines (Inter 25 on 31, 49 against 48) and Small on several lines (Inter 11 on 14, 21
against 22). With it all sixteen match. Rune's `a_text_reports_the_first_baselines_it_is_given` checks
that a text reports the first baseline it is given for one line and for several, and fails without
the patch; Ruwel's `wrapping_texts_report_compose_s_first_baselines` checks the sixteen cases.

### Given height of one line (#595)

`wrapping_text`'s margins take a fixed height off a paragraph, but Skia rounds one line on its own,
from the font's ascent and descent, so one line can be a device pixel from the first and the last
less a middle one, either way: H1 (Inter 22 on 28) at 2x is a first line of 54 px, middle ones of
56 and a last of 56, so 54 against Skia's 53 for one line; Inter 13 on 17 at 1.75x is 27 against
28. Margins that made one line right made five lines of H1 277 px against Compose's 278, and a
minimum or maximum height can't tell one line from several. `El::one_line_height(h)` makes a text
`h` points tall in layout when it lays out one line, in place of what its line measures, by the
number of lines laid out as `first_baselines` chooses; the glyphs stay where they are. `wrapping`
sets the margins for several lines and one line's height from Skia's single line, so both are
Compose's at every scale for every typography style. Rune's `a_text_on_one_line_takes_the_height_it_is_given`
checks that one line takes the height given and several keep their lines, and fails without the
patch; Ruwel's `one_line_and_several_are_compose_s_at_every_scale` and
`rune_lays_one_line_and_several_out_at_compose_s_height` check the heights.

The patch changes `rune-runtime/src/runtime/commit/text_layout/leaf_measure.rs` (the text patches
above change `text_layout` too), `rune-el/src/el/text.rs` and `text_spec/storage.rs` (also
changed by `rune-line-boxes.patch`, beside whose `line_boxes` the fields sit), `rune/src/runtime.rs`,
to declare its test, and `rune-layout`'s `flex/*.rs` and `scratch/mod.rs`, which no other patch
changes; it goes on after those.

## rune-keeps-motion.patch

Every Ruwel handler that changes a control's state calls `tx.instant()`, so the control draws its
new state in one frame, as Jewel's does. Rune applies `instant` to the whole commit: every layout
change, every element that mounts or unmounts, and every colour lands at once. A press that toggles
a checkbox and also opens a section of the app's own lands the section too, so an app could not
animate it (#443). Rune's `Tx` has no way to snap only some keys, and `El::animated_changes` only
stops an ancestor's `El::instant_changes`, not a commit's `instant`.

The patch adds `El::keeps_motion()`. In a commit whose handlers asked for `instant`, and in no
other, the elements in a `keeps_motion` subtree keep their motion:

- their layout, opacity and offset move on their springs (`runtime/commit/apply.rs`, with
  `apply/finalize.rs`);
- the elements they gain enter with their transition, and the ones they lose exit with it (the
  `enters_at_once` flag in `apply.rs`, and the unmount of old nodes in `apply/exits/retire.rs`).

What stays as before:

- Colours land with the commit, inside the subtree too. A Ruwel control inside it still draws its
  hover and press in one frame.
- `Tx::settle`, a commit that no input caused (`Commit::Unprompted`), the first frame, a commit
  that hides a secure field's text, and growth stacks still land everything.
- An `El::instant_changes` element inside the subtree still lands its own changes.
- Outside the subtree, the commit is instant. Mark an element that holds both the section and what
  the section pushes, or the elements below it jump while the section grows.

The flag is inherited like `instant_changes`. `El::keeps_motion` (`crates/rune-el/src/el/motion.rs`) sets
`keeps_motion` in the element's rare record (`el/rare/mod.rs`). `Node::keeps_motion` is a `bool` field
of `Node` itself (`crates/rune-runtime/src/runtime/types.rs`), not a bit of `NodeFlags`: every bit of
`NodeFlags` is taken, and the byte fits in the padding, so `Node` stays 104 bytes. It is set in
`runtime/commit/flatten/enter.rs` (and `flatten/plain_reuse*`), and carried by
`InheritedFlatten` in `runtime/commit/memo_reuse.rs` (and `memo_reuse/same.rs`), so a memoised subtree
is rebuilt when its parent gains or loses it. Handler comparisons that decide whether a subtree is
the same are in `rune-el/src/memo/verify/diff/props.rs`.

Ruwel's tests are in `rune-intui/src/ruwel/scoped_motion_tests.rs`. Its `keeps_motion` module
drives Rune alone: a section and a footer in a `keeps_motion` column animate in an `instant`
commit while a control outside lands, colours land inside, a removed section plays its exit, and
`settle` still lands everything. `a_press_snaps_the_control_and_the_section_it_opens_animates`
does the same through Ruwel's checkbox and button. Both fail without the patch: `keeps_motion`
does not exist. Rune's own test binary needs more memory than the cloud containers have, so the
tests live in Ruwel.

Rune's own test is `crates/rune/src/runtime/tests/keeps_motion.rs`. The patch changes
`rune-runtime/src/runtime/commit/apply.rs` and `types.rs`, each in lines of its own.

## rune-keeps-enabled.patch

Since Rune 4918969f, an element is disabled when it or any ancestor is `disabled` or
`aria_disabled`, as WAI-ARIA's `aria-disabled` reaches everything inside an element
(`node_disabled` in `crates/rune-runtime/src/runtime/input/secondary.rs`, and `node_press_disabled`
in `runtime/input/focus/query.rs`, which the press, drag and key paths ask). The accessibility tree,
assistive technology's actions, hover and the pointer all ask these functions. A disabled search field marks its box
`aria_disabled`, so the clear button in the box's trailing slot read as disabled and took no
accessibility press. In Jewel the clear button of a disabled field stays enabled, focusable and
usable: only the field's own semantics are disabled (#669, and the finding "A disabled search
field's clear button stays enabled" in [JEWEL_FINDINGS.md](JEWEL_FINDINGS.md)).

The clear button has to stay inside the box: the box is the field's keyed node, with the field's
bounds, and a press on a slot belongs to the field. So Ruwel cannot fix this by moving the button.

The patch adds `El::keeps_enabled()` (`crates/rune-el/src/el/a11y/properties.rs`). Its flag lives
in `A11yMore` (`A11yMoreFlags::KEEPS_ENABLED`, `rune-el/src/el/a11y.rs`), not in `A11y`: `NodeCold`
must stay within 160 bytes (`rune-runtime/src/runtime/types/node_cold.rs`), and one more byte in
`A11y` takes it to 168. `node_disabled` and `node_press_disabled` walk up from an element as before,
but above a `keeps_enabled` element only a hard `El::disabled` ancestor counts, not an
`aria_disabled` one. The patch changes both functions: `node_press_disabled` is what the press,
drag and key activation paths ask (`input/pointer/press.rs`, `input/pointer/drag.rs`,
`input/focus/keys.rs`), so the clear button of a disabled field is not blocked there. The element itself, and what is between it and the node asked about, still
count with both. A hard `El::disabled` ancestor still disables everything inside it, as it also
takes the subtree out of the focus order.

```mermaid
flowchart TB
    box["field box: aria_disabled"] --> input["text input: disabled"]
    box --> slot["trailing slot: keeps_enabled"]
    slot --> clear["clear button: enabled"]
```

The flag is in the `A11yMore` record, so it reaches `Node::a11y` and the memo comparison with no
other change. Ruwel's text field marks its trailing slot with it.

Ruwel's test is `a_disabled_fields_clear_button_is_enabled_in_the_accessibility_tree` in
`rune-intui/src/ruwel/search_text_field.rs`: in a disabled field the field reads as disabled, the
clear button does not, and an accessibility press on the button empties the field. It fails without
the patch. The parity tree check of the `search_text_fields` fixture no longer needs its two
allowances for `search_disabled.clear`.

Rune's own test is `crates/rune/src/runtime/tests/keeps_enabled.rs`. The patch changes
`rune-el/src/el/a11y.rs`, `a11y/properties.rs`, and `rune-runtime/src/runtime/input/secondary.rs`
and `input/focus/query.rs`.

## Updating Rune

Rune merges between 10 and 250 commits a day (counted from its history, 22 October to 18 November
2026). A scheduled task runs `tools/bump_rune.py` once a day, in a fresh worktree of `main` after
`./setup.sh`, so each update stays small. The coordinator then runs the on-screen gate on the pull
request it opens, and merges it like any other once the gate passes.

`tools/bump_rune.py` does the update in this order:

1. It makes a git worktree of `vendor/rune` at the current `REV`, `out/rune-stack`, and applies each
   patch there as one commit, named after the patch, in the order of `setup.sh`.
2. It rebases that stack of commits onto Rune's latest commit. Each commit goes on with a three-way
   merge (with git's rename limits raised and `-X find-renames=15%`, see "Moved files" below), on top
   of the commits before it, so patches that change the same file move together, as
   they would in a rebase by hand. A commit that becomes empty is a patch that Rune already
   contains: it is deleted, and a line under "Removed patches" below records it.
3. If any patch conflicts, the script reports each patch that needs a fix by hand, with its
   conflicting files, and stops. It leaves out each conflicting patch and tries the ones after it,
   so the report lists all of them. A later patch that conflicts in files of a left-out patch is
   marked "tried without" that patch: it may only need the earlier fix. The script deletes the
   worktree and changes nothing else. See "When a patch no longer applies".
4. It runs `./run_parity.sh --headless` at the current `REV` and keeps the list of failed checks.
   The headless run is not the gate: it only gives a list to compare against.
5. It writes each commit back as its patch, with `git diff --full-index` against the commit before
   it, so the patch matches the new commit. It moves `REV` and `PATCHES` in `setup.sh` and applies
   the patches to `vendor/rune` as `setup.sh` does (`tools/apply_rune_patches.sh`).
6. It runs `cargo clippy --all-targets -- -D warnings`, `cargo test` and the headless parity run
   again. It reports the checks that fail now and did not before.
7. It pushes the patched Rune to its fork (see "The fork"), commits on a branch `rune/<commit>`, pushes it and opens a pull request "Update Rune to
   <commit>". The description lists the upstream commits, any removed patch and any new failure.

With `--rev <commit>`, the script moves to that commit instead of the latest one. With `--no-pr`,
it stops before step 7 and leaves the pull request description in `out/bump_rune_pr.md`. With
`--no-gate`, it skips the builds and both parity runs. To see which patches move cleanly to a
commit without changing anything, run `tools/bump_rune.py --rev <commit> --no-gate --no-pr`: when a
patch conflicts, the run stops at step 3.

### The fork

An app that depends on Ruwel cannot run `setup.sh`, so it gets the patched Rune from a fork,
[rock3r/rune](https://github.com/rock3r/rune). `[workspace.dependencies]` in `rune-intui/Cargo.toml` names
one commit there. Builds in this repository don't use it: the `[patch]` table in the same file points them to
`vendor/rune`, and Cargo ignores that table in an app that depends on Ruwel.

`python3 tools/push_rune_fork.py --push` makes the commit, pushes it with a tag and writes it in
`rune-intui/Cargo.toml`. `tools/bump_rune.py` runs it. After you change a patch by hand, run it yourself:
`tools/test_push_rune_fork.py` fails until you do. The same patches always make the same commit. Old tags
stay, because apps may still name their commits.

The fork is public. A patch must not name this project or Jewel, also in comments and file names, and the tool stops
when one does.

### Rune's vendored crates

Since Rune 8d5f8571, Rune vendors no crates that an app must patch. Its `vendor/` directory and the
`[patch.crates-io]` table that went with it are gone, and so is winit, which Rune replaced with its
own window crates (`rune-window`, `rune-x11`, `rune-wayland`, `rune-win32`). Ruwel no longer has a
`.cargo/config.toml`, a `vendor/winit` or `tools/make_vendor_winit.sh`, and `tools/bump_rune.py` does
not make a winit copy. Before that, Ruwel patched Rune's vendored crates (`winit`, `parley_engine`,
`accesskit_macos`, `accesskit_windows`, `accesskit_atspi_common`, `wgpu-hal`, `naga`,
`sctk-adwaita`) to the copies in `vendor/rune/vendor`, and applied `winit-popup.patch` to
winit (see "Removed patches"). A new crate that Rune asks an app to patch would need a
`[patch.crates-io]` entry again, in a `.cargo/config.toml`.

### Moved files

Rune moves files between crates, often in the same commit that changes them, as when it split
`crates/rune/src` into many crates. A patch that changes such a file then conflicts in a path that
no longer exists, unless git finds the rename. Git finds it only when the rename limit is large
enough and the similarity threshold is low enough, so `tools/bump_rune.py` runs every git command
of the stack with `-c merge.renameLimit=20000 -c diff.renameLimit=20000` (`STACK_CONFIG`), and the
rebase with `-X find-renames=15%` (`REBASE_OPTIONS`). Use the same flags when you rebase by hand:

```sh
git -c merge.renameLimit=20000 -c diff.renameLimit=20000 rebase --merge -X find-renames=15% ...
```

`tools/test_bump_rune.py` checks this: a patch carries across a move that keeps about a quarter of
the file, which git's default of 50% would not find. Check each file that a rename put in the
stack: git may carry an old file unchanged to its new place, and the patch's code in it can still use
APIs that Rune removed.

### When a patch no longer applies

Run `tools/bump_rune.py --rev <commit> --port`. It makes the stack as above, but the rebase stops
at the first conflict and stays in `out/rune-stack`. Fix it there as in any git rebase: edit the
conflicting files, `git add` them and run `git rebase --continue`. Repeat at each stop. For a patch
that Rune now contains, run `git rebase --skip`: the script then deletes the patch. Do not commit a
change that a build made to `Cargo.lock`: the script ignores one that is not committed, as
`setup.sh` does. A build only takes lines out of `Cargo.lock`, so when a patch that changes it
(`rune-scroll-a11y.patch`) conflicts there, commit the resolution into that patch's commit: a
`Cargo.lock` with a line that is not committed stops `--continue` and lists the line, since the
stack would lose it. When the rebase is done, run `tools/bump_rune.py --continue`. It takes each
patch from its commit in `out/rune-stack` and carries on from step 4.

The script also stops before the gate when `vendor/rune` holds a change that is in no patch, such
as a hand edit or a new file left there while trying a fix: the gate would test it, but the update
would not contain it. The message lists the files. Put each change into its patch's commit in
`out/rune-stack`, or undo it in `vendor/rune`, and run `--continue` again.

A patch can also apply and then not build, or fail a test, when Rune changed code around it. The
script stops after step 6 with the error, and keeps `out/rune-stack`. Fix the patch in its commit
there, for example with `git commit --fixup=<commit>` and then
`git -c sequence.editor=: rebase -i --autosquash <new commit>`, and run `--continue` the same way.
When the new Rune needs a change in Ruwel itself, make it under `rune-intui` before `--continue`:
the update commits `rune-intui` with the patches. For example, Rune 415b03be stopped rounding a
text's height to device pixels unless the text asks for `El::rounded_lines`, so every Ruwel text
now asks for it.

To start again instead, delete the stack: `rm -rf out/rune-stack out/bump_rune.json`, then
`git -C vendor/rune worktree prune`.

### Existing checkouts

`setup.sh` keeps a copy of each patch it applied in `vendor/rune/.git/ruwel-patches`. When `REV`
changes, it takes those patches off, checks out the new `REV` and applies the new patches. It does
the same when the list of patches changed at the same `REV`: a patch was added, removed, renamed, or
its contents changed. A patch that changed neither applies nor comes off as it is, so all of them
come off and go on again. A copy whose patch is no longer in the files, for example after a reset of `vendor/rune` by
hand, is skipped. A checkout set up before `setup.sh` kept those copies cannot be moved this
way; `setup.sh` then asks you to delete `vendor/rune` and run it again. The patch step is
`tools/apply_rune_patches.sh`, and `tools/test_apply_rune_patches.py` tests it.

When the copies match the list, and the checkout's changes are still the ones the patches left,
`setup.sh` changes nothing. It keeps a fingerprint of those changes, and of the files the patches created, in
`vendor/rune/.git/ruwel-patches.state`, so it notices a reset by hand and applies the patches again. After a reset of every tracked file,
it first deletes the files the patches created, which the reset leaves behind, and no other file.
It doesn't check each patch on its own: a patch whose lines a later patch changed again can't be
found as applied, or as not applied, by itself.

## Removed patches

- `winit-popup.patch`: removed on 2026-12-18. Rune 8d5f8571 removed winit and its `vendor/`
  directory, so the patch and `vendor/winit` have nothing to apply to. The X11 and Wayland popup
  hosts now build on `rune-x11` and `rune-wayland`, and Rune's `rune-window` crate has the
  `xdg_surface()` accessor that the patch added (`WindowExtWayland::xdg_surface()`). The patch's second
  accessor, `WindowExtX11::x11_timestamp()`, is now in `rune-popup-x11.patch`. The patch's third
  part, the `XI_Enter` fix, is lost: `rune-window` has no counterpart, so a click on the anchor after
  a drag that started on a popup may hit-test a stale point on X11 again (see
  [POPUP_HOSTS.md](POPUP_HOSTS.md), section 5). That is not measured on `rune-window`.
- From `rune-linux-video.patch`, on 2026-12-18: the `Player`, the audio and the `dlopen`ed GStreamer
  loader, which Rune 8d5f8571 has itself (a GStreamer player in
  `rune-media-av/src/video/linux/` and audio in `audio/linux/`). The patch keeps Linux still-frame
  thumbnails only.
- `rune-web-video.patch`: removed on 2026-12-14. Rune 3c430c61 plays video and audio in the browser
  itself (its dad596564, #3197). Rune's web player sends no custom request headers, and Rune has no
  web `Thumbnails`; the patch had both.
- `rune-image-byte-size.patch`: removed on 2026-12-14. Rune 3c430c61 has `Image::decoded_bytes`
  (its 1a1a6ab76, #2779), which counts the same bytes. Ruwel's memory cache uses it; the patch's
  tests pass against it.
- `rune-large-png-rows.patch`: removed on 2026-12-14. Rune 3c430c61 has opt-in large-source limits
  (`ImageLimits`, its f43095acd, #3439). Ruwel's decoder loads with
  `load_scaled_with_limits`, and a PNG over 8192 px a side loads scaled.
- `rune-large-jpeg-scaled.patch`: removed on 2026-12-14, for the same reason as
  `rune-large-png-rows.patch` (Rune's f43095acd, #3439). A JPEG over 8192 px a side loads scaled.
- From `rune-input-requests.patch`, on 2026-12-14: `El::key_layer`, `El::key_layer_up` and the patch's
  key routing, which Rune 3c430c61 has itself (its 1e4bd1e79, #3147).
- From `rune-text-baselines.patch`, on 2026-12-14: `El::items_baseline` and `El::self_baseline`,
  which Rune 3c430c61 has itself (its 4c118ea1a, #4543). The patch keeps `El::first_baselines`,
  `El::one_line_height`, and a flex row that takes its baseline from the children that have one
  (#570): Rune's row takes its first child's, or that child's bottom edge.
- From `rune-web-animated-images.patch`, on 2026-12-14: the WebCodecs decoding of animated images,
  which Rune 3c430c61 has itself (its 25ba6d944, #3028). The patch keeps the freeze on frame 0
  under reduced motion.
- From `rune-skip-dropped-decodes.patch`, on 2026-12-14: the weak job and the skip, which Rune
  3c430c61 has itself (its 1a1a6ab76, #2779). The patch keeps `Image::wait_unless`.
- `rune-windows-sys-061.patch`: removed on 2026-11-26. Rune has the fix itself since f0c37a20 (its #1187).
- `rune-element-info.patch`: removed on 2026-11-26. Rune 4918969f reports the same `ElementInfo` fields itself
  (its #1976), but `inset` and `text_size` in the element's layout points and `text_style` as a
  `ResolvedTextStyle`. `ruwel::layout_lint` scales them as the element draws.
- `rune-inline-box.patch`: removed on 2026-11-26. Rune 4918969f has `El::inline(at, InlineBox, child)` and
  `text::measure_inline` itself (its #2131). Ruwel's Got It body uses them.
- `rune-read-only-input.patch`: removed on 2026-11-26. Rune 4918969f has `El::read_only(true)` for a text
  input, with the same behaviour (its #2056).
- `rune-caret-follow.patch`: removed on 2026-11-26. Rune 4918969f follows the caret after an
  `on_input_key` edit itself, and has `El::reveal_caret_on_focus`, which Ruwel's text fields set.
- From `rune-input-requests.patch`, on 2026-11-26: `El::on_key_preview`, `El::on_mount` and
  `PointerEvent::pressing`, which Rune 4918969f has itself (its #2010, #2003 and #2090). The
  patch's `El::on_any_press` is now `El::on_any_press_seen`, beside Rune's own `on_any_press`.
- From `rune-on_focus_change.patch`, on 2026-11-26: `El::on_focus_change` itself, which Rune 4918969f
  has (its #1985). The patch keeps the handlers adding up.

## rune-popup-headless.patch

Ruwel's popups are always native windows (#389), and the parity run must place and capture them as
the headless oracle does (#388). This patch adds `--popup-screen MARGIN` to Rune's tooling
(`crates/rune-devtools/src/tooling/args.rs`, `events.rs`, `headless.rs`, `headless/frame/host.rs`,
`headless/windows.rs` and `headless/windows/spec.rs`, the app flags in `crates/rune-host/src/app/{args,flags}.rs`, and a test in
`crates/rune/src/tooling/tests.rs`). It goes on last.
`rune-popup-api.patch` owns `crates/rune-runtime/src/runtime/popup_api.rs`, which this patch extends in
lines of its own (below).

- The run publishes a virtual screen with `Runtime::set_popup_screen`
  (`rune-devtools/src/tooling/headless.rs`, `virtual_popup_screen`): one display whose work area
  reaches MARGIN points past each edge of the window, marked as hosted. `popup_api::place` then
  places popups against it, and they may lie past the window's edge.
- The window draws only `Split::window_instances`: no popup, as on a native host.
- At `--snap`, each popup is drawn on a surface of its own (`rune_host::popup_surface::render_offscreen`) and
  written as `<snap>.popup.<name>.png`, with straight alpha, and listed in `<snap>.popups.json`
  with its rectangle in window points: the same files the on-screen oracle writes.
- A script's focus loss (`{"focus": false}`, a scenario's `window: inactive` step) dismisses the
  open popups as `DismissReason::ParentDeactivated`, as the window does when another app takes the
  focus (`rune-host/src/window/host/events/window/keys.rs`). The run first calls
  `Runtime::popup_turn` (in `tooling/events.rs`, through `popup_turn_with`, which this patch adds to
  `RuntimeCore`), which notes the popups the last frame painted, as the window does after each frame: without it Rune knows no popup as open.
  Jewel closes its menus on an app switch too (#623). The test
  `a_popup_screen_run_dismisses_the_popups_when_the_focus_goes` fails without this change.
- The run sets the virtual screen in two places: where the window is built
  (`headless/windows/spec.rs`, the path every run takes since Rune 8d5f8571) and in
  `headless/windows.rs`. A run that skipped the first one drew every popup inside the window, cut to
  its width, and wrote no popup frames.
- A scripted pointer move to a point outside the window used to reach the window. Since Rune
  8d5f8571, `script_input` turns such a move into a pointer leave (`point_outside_viewport`). A point
  over a popup that `--popup-screen` hosts is not outside: the popup's own surface takes it. The test
  `a_pointer_move_over_a_popup_past_the_windows_edge_reaches_the_popup` covers this.
- A script step aimed at a key (`{"key": ...}`) reaches an element in a hosted popup also where the
  element lies past the window's edge. Since Rune 4918969f, `script_point` aims only at the part of
  an element inside the window, and refuses the step when none is. An element of a popup that
  `--popup-screen` hosts is drawn on the popup's surface, so `script_point` then aims at the
  element's centre when that centre is inside a popup the last frame painted
  (`rune-devtools/src/tooling/events.rs`). The
  `popup_submenus` scenario `end_side` aims at a submenu item past the window's right edge.

Ruwel passes `--popup-screen 1000` to every fixture run (`fixtures::run_args`).
The patch also adds calls to `popup_api.rs`: `popup_api::screen()`, the screen `place` uses
while the view runs (Ruwel's position providers read it, as Jewel's get the screen's size), and
`Runtime::popup_paints()` and `Runtime::popups_hosted()`. They are in this patch, not in
`rune-popup-api.patch`, so that the patch can come off without touching the shared popup API.

The driver calls an app's popup handler with four arguments, through Rune's `app_call!`, so that hot
reload patches it. Rune's macro behind it (`patched_or_original!` in
`rune-runtime/src/runtime/hot/mod.rs`) takes three at most, and the patch adds the form with four.
Without it a build with the `hot` feature does not compile (#619).

## rune-popup-outside-click.patch

Jewel 0.43's native popups close after a click outside them, not on the press, and the click
reaches what it lands on first (docs/NATIVE_POPUPS.md, #388). Rune had no way to see a release
that another element takes, and its hosts closed every popup on a press in the parent window. This
patch adds both, for Ruwel's popups (#389). It goes on last, after `rune-popup-headless.patch`, and
changes files that earlier patches change too, in lines of its own:

- `El::on_any_release` (`rune-runtime/src/runtime/input/press_observer.rs`, `rune-el/src/el/focus.rs`,
  `rune-runtime/src/runtime.rs`): an element
  observes each release of a button that went down in the window, without taking it. The observers
  run in the frame after the release, after that frame's input: after the click and the focus
  change it made, as Jewel's `invokeLater`. A keyed observer is found again by its key, as an
  unkeyed ancestor may have moved by then (a second popup opened by the click). `released_press` now
  takes the release's point (`runtime/input/pointer/press.rs`, `gesture.rs`, `secondary.rs`), and
  `runtime/frame/step.rs` runs the observers. `rune-input-requests.patch` owns these files. Test:
  `release_tests::an_observer_hears_a_release_after_its_click`.
- `PopupInput::AfterClick` (`rune-runtime/src/runtime/popup_api.rs`, which `rune-popup-api.patch` owns, and its tests):
  `Runtime::popup_outside_press` leaves such a popup open and does not stop the press. A press in
  another app and the parent losing its focus still dismiss it. Test:
  `a_press_outside_leaves_a_popup_the_app_dismisses_itself`.
- Escape (`Runtime::popup_escape`, and its comment in `rune-host/src/window/native_popup.rs`): the host takes Escape
  before the window, in the parent window and on a popup's surface, only to dismiss a grabbing
  popup (`PopupInput::Grab`). Any other popup leaves Escape to the focused element and the app's
  handlers, which dismiss it if they leave the key. This changes lines of `rune-popup-api.patch`:
  `popup_escape` and two of its tests (`escape_and_the_parent_losing_focus_dismiss`,
  `keys_on_a_popups_surface_reach_the_focused_element_also_escape_when_it_does_not_grab`).

Ruwel's focusable popups ask for `AfterClick` and dismiss themselves with the release observer
(`popup::outside_clicks`).

## rune-web-animated-images.patch

Since Rune 3c430c61 (its #3028), Rune decodes animated images on the web itself. This patch keeps
only the freeze on frame 0 under reduced motion, in
`crates/rune-runtime-paint/src/runtime/paint/content/shape.rs` and `content/text/deco.rs`, with the
test `crates/rune/src/runtime/tests/animated_image_pause.rs`. The list below describes the patch
before that, and none of it is in the patch any more (only the last two bullets are about what is
left).

On the web (`wasm32`), Rune decoded raster images through `createImageBitmap`, which reads only
frame 0 of animated GIF, WebP, APNG and AVIF files. This patch adds multi-frame decoding through
the browser's WebCodecs `ImageDecoder` API (`crates/rune-image/src/from_url.js`, `from_url.rs`,
`animated.rs`, `lib.rs` and tests in `from_url_tests.rs`), and updates
`crates/rune/src/runtime/paint/content.rs` (in lines of its own, after `rune-input-requests.patch` and
`rune-line-trim.patch`) to freeze animated images on frame 0 under reduced motion.

- `decodeImageAnimated` in `from_url.js` copies the `wasm-bindgen` byte slice (`bytes.slice()`)
  synchronously before the first `await` so WebAssembly linear memory growth cannot detach the
  buffer view, then checks `ImageDecoder.isTypeSupported(mime)` for GIF, WebP, PNG and AVIF.
  Single-frame images and unsupported browsers fall back to `createImageBitmap` unchanged.
- Multi-frame images sum the exact per-level RGBA8 mip-chain footprint (`mipChainBytes` in JS and
  `mip_chain_bytes` in Rust) against Rune's 256 MiB budget (`MAX_ALLOC`); animations that exceed
  the budget degrade cleanly to frame 0 instead of running out of memory. Frame durations follow
  GIF/WebP/APNG minimum-delay rules, and WebCodecs `repetitionCount` (`0` = 1 play, `Infinity` =
  loop forever) maps to Rune's `Motion::plays`.
- Decoding yields to the browser task queue every 4 ms (`nextTask()`), and `land_in_slices` builds
  per-frame linear-premultiplied mip chains in slices while freeing each raw RGBA frame buffer as
  its mip chain completes and checking handle liveness so dropped requests stop early.
  `ImageCache::load_scaled` keeps frame-0-only behaviour.
- `crates/rune/src/runtime/paint/content.rs` passes `(!self.reduced_motion).then_some(now)` to
  `place_at_filtered` and `place_at` so animated images freeze on frame 0 (and schedule no wakes)
  under `prefers-reduced-motion: reduce` on the web or `Runtime::set_system_reduced_motion(true)` on
  desktop.
- Native unit tests in `from_url_tests.rs` cover `Fetched::Animated` timing, loop counts, invalid
  monotonicity guards, non-square mip-chain budgeting, and `load_scaled` degradation;
  `rune-intui/showcase/tests/animated_images.rs` and Google Chrome 158 WebGPU verification check live
  animated GIF and WebP frame transitions and reduced-motion freezing.

## rune-linux-video.patch

Since Rune 8d5f8571, upstream has a GStreamer video `Player` and audio on Linux
(`crates/rune-media-av/src/video/linux/`, `audio/linux/`). The patch is reduced to what upstream
lacks: still-frame thumbnails on Linux, and the right time for the frame a seek lands on. Before
that, Rune implemented `Player` and `Thumbnails` on macOS (AVFoundation), Windows (Media Foundation)
and the web, and left Linux on the `unsupported` stub, and the patch added video playback, audio
playback and thumbnails with a `dlopen`ed GStreamer. Of that, the playback code (`Player`, `gst.rs`,
`decoder.rs`) and the audio are dropped.

- `video/linux/still.rs` adds `ThumbnailDecoder` and `open_thumbnails`: a `Thumbnails` batch decodes
  silent still frames with the existing headless `StillDecoder` (`playbin` and `appsink`,
  `sync=false`). `StillDecoder::decode_nearest_keyframe` does the `NearestKeyframe` precision, and the
  decoder falls back from the end of the clip to its last frame and then to the start. It turns the
  NV12 frame into RGBA, scales it with `rune_image::downsample_rgba` and reports it in sRGB.
- `video/linux/pipeline.rs`: a headless pipeline adds a `videoflip` with `video-direction=auto`, so a
  still reads the clip's own rotation and a phone's portrait clip gives a portrait thumbnail, as on
  macOS and Windows.
- `video/thumbnails.rs` and `video/thumbnails/batch.rs` add Linux to the platforms that start the
  batch worker, and call `open_thumbnails` there. `video/mod.rs` builds `nv12` on Linux.
  `thumbnails_tests.rs` adds Linux to its platform lists.
- `video/linux/caps.rs`, `ffi.rs` and `abi.rs` give a frame its own start after a seek (#795). An exact
  seek targets the middle of a frame. The software decoders `avdec_h264` and `openh264dec` clip that
  frame to the target: they move its time there and shorten its duration. The player then reported
  0.625 s for the frame at 0.50 s. The frame's end is still right, so its start is one frame before its
  end. This changes only a frame that starts exactly at the segment's start and is shorter than a frame
  of the stream's rate. In a clip with a variable frame rate the start is therefore an estimate.
  The draft of the issue is [rune-requests/LINUX_VIDEO_SEEK.md](rune-requests/LINUX_VIDEO_SEEK.md),
  not filed.

## rune-image-loader.patch

Ruwel's image loader needs Coil's `Transformation`: a step that changes the decoded pixels (#709).
Rune decodes, scales and builds the mips in one step, and gives no pixels in between.

The patch adds `ImageCache::load_transformed` and the type `PixelTransform`. It loads like
`ImageCache::load_scaled`, and also takes a key and a function. The function gets the width, the
height and the straight-alpha sRGB RGBA8 pixels, and returns new ones. It runs after EXIF
orientation, ICC conversion and scaling, and before the mips. An animated source gives its first
frame.

- `ImageCache::load_transformed` is in `crates/rune-image/src/cache/load.rs` (with a stub in
  `runtime_stub/cache.rs` for builds without the runtime), and `PixelTransform` is a type alias in
  `lib.rs`. `Input::EncodedTransformed` (`image.rs`) carries the function, boxed, and `transformed`
  in `decode.rs` calls it. The key and its length are part of the image's identity.
- An SVG keeps its document size as the intrinsic size while the function keeps the pixel size.
- A panic in the function fails that image on native, like a panic in a codec.
- `from_url.rs`: on the web, `land_in_slices` calls the function on the pixels that the browser
  decoded. It runs on the main thread. `cache/fetch.rs` passes it on.
- `load_scaled` passes no function, so it does what it did.
- `pixel_transform_tests.rs` is the patch's own test file (upstream has a `transform_tests.rs` of its
  own). `decode.rs`, `from_url.rs` and `image.rs` change in lines that `rune-web-animated-images.patch`
  sat next to, so the patch goes on after it.

## rune-sequence-first-draw.patch

A one-shot `El::sequence` starts its clock in the commit that adds the element: `sync_loops` in
`rune-runtime/src/runtime/motion/tracks/loops.rs` starts a new track at the commit's node time (`loop_start` in
`runtime/motion/loop_clock.rs`), whether or not anything draws the element. Coil's
`CrossfadePainter` starts its fade in its first `onDraw` instead, so an image that loads outside
the window, or in a part of a scroll viewport that doesn't show, fades in when it comes into view.
On Rune it would play out unseen and first draw at full opacity (#727, for the crossfade of #635).

The patch adds `Sequence::from_first_draw()` (`crates/rune-motion/src/sequence.rs`). A one-shot
sequence with it starts its track in a new phase, `Waiting`, in `rune-motion/src/looping.rs`: the track samples its first beat, is not
active, asks for no wake, and a catch-up or a shift leaves it where it is. `LoopTrack::drawn(now)`
moves it to `Playing` from `now` plus the sequence's delay. `crates/rune-runtime-paint/src/runtime/paint/build/cold.rs` calls it,
through `Motion::loop_drawn` (`rune-runtime/src/runtime/motion/tracks/loops.rs`), where it already marks a loop that shows active: the window shows,
the element's opacity without the loop is at least one 8-bit step, Reduce Motion is off, and the
element's box meets the window and every clip above it. That frame has drawn the first beat, so
the fade takes its whole duration from there. Reduce Motion and an explicit settle still land the
sequence at its last beat (`LoopTrack::finish`). A repeating sequence ignores the flag.

Measured with a 20 point square in a 100 point window, a linear fade from 0 to 1 in 200 ms, added
in an instant commit with the square at y 500, moved into the window 300 ms later, frames every
1/60 s:

| The square's opacity | In the frame that moves it in | 50 ms later | 100 ms later | 200 ms later |
| --- | --- | --- | --- | --- |
| Without the opt-in | 1 | 1 | 1 | 1 |
| With `from_first_draw` | 0 | 0.25 | 0.5 | 1 |

Rune's tests are in `crates/rune/src/runtime/tests/first_draw_sequence.rs`: `a_sequence_starts_in_its_commit`
measures the first row; `a_first_draw_sequence_starts_when_it_is_drawn` the second, and that the
waiting square asks for no frames; a square partly in the window starts at once; one in a scroll
viewport starts in the frame that scrolls it in; Reduce Motion lands it at 1. The request this
patch prototypes is [rune-requests/SEQUENCE_FIRST_DRAW.md](rune-requests/SEQUENCE_FIRST_DRAW.md),
withdrawn; it says why Rune's own API is not enough for Ruwel.

The patch changes `rune-motion/src/looping.rs` and `sequence.rs`,
`rune-runtime-paint/src/runtime/paint/build.rs`, which `rune-popup-surface.patch` changes too, and
`rune-runtime/src/runtime/motion/tracks/loops.rs`. It adds
`runtime/tests/first_draw_sequence.rs` to `crates/rune/src/runtime/tests/mod.rs`. It goes on after
`rune-image-loader.patch`.

## rune-sequence-end.patch

Rune tells no one when a one-shot `El::sequence` has played out. Ruwel's crossfade (#635) holds
the image it fades from until its fade ends, and must then let it go, also in a window that draws
nothing more and so runs no view. `El::on_visible` with a `Tx::wake_after` does not do it: it
reports half of an element on screen, not its first draw. Measured with a 20 point square in a 100
point window and a linear 200 ms `Sequence::from_first_draw` fade, frames every 1/60 s:

| The square's top | Its fade | `on_visible` | `on_sequence_end` (this patch) |
| --- | --- | --- | --- |
| 0, all of it in the window | 0 to 1 by 200 ms | at 16.7 ms | at 233 ms |
| 95, a quarter of it | 0 to 1 by 200 ms | never | at 233 ms |

The patch adds `El::on_sequence_end` and `El::on_sequence_end_any` (`crates/rune-el/src/el/layout_watch.rs`),
with a handler field (`el/handler_set.rs`) and an action, `Action::SequenceEnd`
(`rune-runtime/src/runtime/input/action.rs`), as `on_visible` has. `LoopTrack::take_end(now)` in
`rune-motion/src/looping.rs` is true once, when a one-shot sequence has reached the time of its
last beat or was landed (`Done`); a track that waits for its first draw has no end yet, and a
periodic loop or slide has none. `report_sequence_ends` in `rune-runtime/src/runtime/sequence_end.rs` runs after
paint, next to `report_visible`, and queues the action for each element with the handler whose
track has ended. Like `on_visible`, a queued call asks for one more frame, which runs it. The
square above reaches 1 in the frame at 200 ms; float sums put that frame's clock a hair under
200 ms, so the next frame queues the call and the one after runs it, at 233 ms. A sequence that
plays while nothing draws, off screen or in a hidden window, is reported in the next frame the
window draws.

Rune's tests are in `crates/rune/src/runtime/tests/sequence_end.rs`: the call runs once, within two frames of the
end, in a window stepped as an idle one is; a square a quarter in the window is reported; one
that waits off screen only after its first draw and its 200 ms; Reduce Motion reports the frame
that lands it; a repeating sequence never. The request is the second part of
[rune-requests/SEQUENCE_FIRST_DRAW.md](rune-requests/SEQUENCE_FIRST_DRAW.md).

The patch changes `rune-motion/src/looping.rs` and `rune-runtime/src/runtime/motion/tracks/loops.rs`,
which `rune-sequence-first-draw.patch` changes too, and the handler and action files that every
handler touches (`rune-el/src/el/handler_set.rs`, `layout_watch.rs`, `rune-runtime/src/runtime/input/action.rs`,
`input/action/{dispatch,queue}.rs`, `frame/{drain,motion}.rs`, and the three handler comparisons:
`rune-el/src/memo/verify/diff/handlers.rs`, `commit/apply/keep_epoch/handler_eq.rs` and
`commit/memo_reuse/same/handlers.rs`). It goes on after
`rune-sequence-first-draw.patch`.

## rune-menu-foreign-tail.patch

AppKit adds items to an app's menus by itself: a menu titled View gets **Enter Full Screen**
(`toggleFullScreen:`) after the app's items. `Native::clear` in `crates/rune-shell/src/native_menu/macos.rs` takes out only
Rune's items, and `Native::set` appends the next ones with `addItem`, so the next `set_menu` puts
AppKit's item first (#749). An app that sets its menus again to move a check mark, as the macOS menu
bar of #540 does on every change, meets it at once.

Measured in the showcase with #540's View menu, read through accessibility after a click on the theme
button, which sets the menus again:

| Build | View menu after the click |
| --- | --- |
| Without the patch | Enter Full Screen, Light, Light with Light Header, Dark, Go to Page, Next Page |
| With the patch | Light, Light with Light Header, Dark, Go to Page, Next Page, Enter Full Screen |

The patch adds `native_menu/tail.rs`: `tail` finds, in a menu, the first item after the app's last
one that is not the app's, and `append` inserts an item before it while it is still in the menu, or
at the end. `Native::clear` returns the tail of each menu before it takes the items out, and
`Native::set` appends the items of a named menu with `append`. Items placed with `after`, in the app
menu or as About keep their own rules.

Rune's test is `crates/rune/tests/macos_harness/menu_tail_macos.rs`, a main-thread test with real `NSMenu`s and no window, as
`default_menu_macos.rs` is: a menu set with `[a, b]`, then given Enter Full Screen, keeps it last when
it is set again with `[x, y, z]` and with `[w]`. With `tail` returning nothing, as `addItem` does, it
fails with Enter Full Screen first. The request is
[rune-requests/MENU_FOREIGN_TAIL.md](rune-requests/MENU_FOREIGN_TAIL.md), a draft that is not filed.

The patch changes `native_menu/macos.rs` and `native_menu/mod.rs` in `rune-shell`, which no other
patch changes, and adds its test to `crates/rune/tests/macos_harness/main.rs`. It goes on after `rune-sequence-end.patch`.

## rune-skip-dropped-decodes.patch

Since Rune 3c430c61 (its #2779), Rune holds a job's image weakly and skips a dropped one itself.
This patch keeps only `Image::wait_unless`, in `crates/rune-image/src/image.rs`.

On the web, Rune 4918969f skips the fetch and decode of an image nobody holds any more (`wanted`).
A native decode job held a strong `Image`, so every request queued on the decoders was decoded,
even one dropped at once, as when a list scrolls past its rows. A request made after them waited
for all of them. And `Image::wait` blocks until the decode ends, so a thread that waits for an image
cannot let it go when the request it waits for is cancelled.

The patch keeps `Image::wait_unless(stop)` (`crates/rune-image/src/image.rs`). It waits as `wait`
does, unless `stop` turns true first: `None` then. The thread parks; the end of the decode unparks it
(`WAITING`, a static list of waiting threads by image id, which the code that finishes a decode in
`lib.rs` walks), and whoever sets `stop` unparks it too. The weak job and the skip of a dropped image
were in this patch before Rune 3c430c61 and are Rune's now.

Its tests are in a new file, `crates/rune-image/src/skip_tests.rs` (native only). The patch's test of skipped queued jobs went with the skip.
`wait_unless_ends_on_the_decode_or_on_stop` checks both ends of the wait,
`wait_unless_wakes_when_the_decode_ends` that the decode's end wakes a parked thread, and
`a_panic_in_stop_leaves_no_waiter` that a drop guard takes the thread off the list.
Measured on macOS, release, 20 runs, before Rune had the skip itself (the test, `skip_tests::measure`, is not in
the patch any more): the time from a request for a
2048 × 2048 PNG file (`ImageCache::file`) to its image.

| | Before | After |
| --- | --- | --- |
| Alone | 28 ms | 28 ms |
| After 64 such files requested and dropped | 516 ms | 33 ms |

For bytes (`ImageCache::load`), the caller hashes each request's bytes before it queues, about
10 ms for each of these files, and the patch does not change that.

In Ruwel, the decoder waits with `wait_unless`, and the request's `CancelToken` unparks the threads
that wait on it. A cancelled request frees its worker at once and lets its image go, and Rune skips
the decode if it has not started (`a_request_cancelled_while_rune_decodes_frees_its_worker`). A
parked worker costs no CPU: about 1.3 s of waiting behind 28 large decodes took the same CPU as a
blocking `Image::wait` (`wait_cpu_measure`). A first version that checked the cancel every
millisecond cost about 9 ms of CPU for each second a worker waited.

Ruwel's dispatcher already ran at most 4 requests and never started a cancelled one, so few dropped
decodes reached Rune. Scrolling a list of 500 rows (`skip_dropped_decodes_measure`), the last 10
rows took 125 ms before and 113 ms after with 2048 × 2048 images, and the same, within noise, with
1024 × 1024 ones.
The upstream request is [SKIP_DROPPED_DECODES.md](rune-requests/SKIP_DROPPED_DECODES.md).

## rune-content-scales.patch

Rune 4918969f fits an image to its element in two ways, `SurfaceFit::Fit` and `SurfaceFit::Fill`,
and rounds the image's size and offset to whole device pixels only for `Fit`. Compose has seven
content scales, and three of them depend on the element's size: `FillWidth`, `FillHeight` and
`Inside`. Ruwel could only pick between `Fit` and `Fill` after `on_layout` reported the size, so
the first frame drew them as `Fit`. This patch is the prototype of
[rune-requests/CONTENT_SCALES.md](rune-requests/CONTENT_SCALES.md).

- `crates/rune-image/src/place.rs`: `SurfaceFit` gains `FillWidth`, `FillHeight` and `Inside`, and
  `SurfaceFit::scale` gives the scale of each from the node's size and the image's.
  `image_rect` (native surfaces) uses it.
- `crates/rune-image/src/place.rs`: `fit_in` (also in `place.rs`, with `mips.rs`, `scaled.rs` and
  `cache/load.rs` carrying the placed size) takes the scale from `SurfaceFit::scale`, then places
  each axis on its own. An image shorter than the node draws smaller, placed by the anchor; a
  longer one covers the node and shows the window the anchor picks. An unscaled place is the same
  at a scale of 1, as Compose's `ContentScale.None`. At unscaled rest, the size and offset are
  whole device pixels for every fit, and a half pixel rounds up as Kotlin's `roundToInt` does, so
  an odd overflow of an unscaled image hides 59 texels and not 59.5. An image keeps at least a
  pixel, as Rune's own sub-pixel test asks, where Compose draws nothing below half a pixel. `Fit`
  draws as before: the old and the new code give the same rect and crop for 5,940 boxes, image
  sizes, anchors and snap weights.
- `crates/rune-runtime-a11y/src/runtime/web/export.rs`: the DOM export writes `object-fit: scale-down` for
  `Inside`. CSS has no fit to one axis, so for `FillWidth` and `FillHeight` it writes `contain`
  when the image shows whole at the element's size and `cover` when it is cropped.
- `fit_in_places_compose_content_scales_on_whole_pixels` in `place_tests.rs` fails without the
  patch. Its DOM export test is in `crates/rune/src/runtime/web/export/tests.rs`.

A crop that starts between two texels needs `rune-crop-origin.patch` as well.

`rune-sequence-first-draw.patch`, last.

## rune-popup-images.patch

`rune-popup-surface.patch` draws a popup's run of instances with a renderer of its own, and that
renderer had no image pages: an image in a popup, so a menu item's icon or check mark, a submenu
item's chevron or a Got It balloon's picture, drew nothing (#548). With this patch the popup's
renderer draws them from the window's own textures. The draft of the request is
[rune-requests/POPUP_IMAGES.md](rune-requests/POPUP_IMAGES.md), withdrawn: Rune's own popups upload
their own images.

- Every popup host draws on its window's GPU device: the window passes the host its own `Gpu`,
  and `rune-popup-api.patch` closes every popup before the window drops a lost device. So the
  popup binds the window's textures, and an image is neither copied nor uploaded twice. On the web
  Rune has no popup host, so the window draws the popups itself.
- `Renderer::popup_images` (`crates/rune-render-core/src/upload/images.rs`) uploads what changed in
  the image atlas and returns the pages' textures. A host calls it after `Runtime::paint_popups_at`, since a popup painted at another
  display's scale can place images the window's draw didn't upload. `Renderer::share_images` binds
  them, and makes bind groups again only when a texture changed.
- A closed popup's renderer, kept for the next popup, lets go of the textures.
- `shifted` (`rune-runtime/src/runtime/popup_surface.rs`) also moves the rect of a placed or tiled image (`El::pixels_wrap`),
  which is in window pixels.

It changes lines of `rune-popup-surface.patch`, `rune-popup-api.patch`, the four hosts' patches and
`rune-popup-headless.patch`, so it goes on after all of them.

`cargo test -p rune --test popups popup_surface` in `vendor/rune` runs its three tests
(`crates/rune/src/popup_surface/tests.rs`):
`a_popup_draws_its_images_as_the_window_would` (pixel for pixel),
`a_popup_on_another_display_draws_its_images_at_that_scale` and
`a_popup_shows_an_image_that_changes_and_lets_go_of_it_when_it_closes`. Each fails without the
part of the patch it checks.

## rune-popup-corners.patch

A `--popup-screen` run writes each popup's frame with straight alpha, so it divides the colours of
the popup's anti-aliased corners by their alpha. It did so in linear light, as for a target that
holds linear colours. By default Rune blends in sRGB (`App::srgb_blend`), and then the surface holds
encoded colours times alpha: the corners came out too dark. A white menu's corner pixel of alpha 92
read 148 and not 255 (#550). With this patch they are divided as they are. It changes only the
frames of snaps, not what a window shows. The draft of the request is
[rune-requests/POPUP_CORNERS.md](rune-requests/POPUP_CORNERS.md), not filed.

It changes `crates/rune-host/src/render/surface_alpha.rs`, `crates/rune-render-core/src/surface_alpha.rs`,
`rune-paint/src/subtree_capture/rgba.rs` and `rune-devtools/src/tooling/headless.rs`, with a test in
`crates/rune/src/tooling/tests.rs`. It changes a line next to one of `rune-popup-images.patch`, so it
goes on after it.

`cargo test -p rune --test tooling_devtools a_popup_frames_corners_keep_the_popups_colour` in `vendor/rune` checks
it, and fails without it.

## rune-layout-bounds.patch

Coil loads an image at the size Compose's constraints give it: an axis with no bound, such as the
width of an image straight inside a `horizontalScroll` row, at the source's own size, and a fixed
size of 0 not at all until it changes. Rune 3c430c61 gives an `El::on_layout` handler the laid-out
rect only, and the rect can't tell those cases apart: an image straight inside a 200 pt `scroll_x`
row and an image with `w_full` in a 200 pt row are both laid out 200 wide. The layout's available space
doesn't either: it gives a scroll container's children the container's own size, as a definite
space. Ruwel can't see an element's ancestors or its scroll viewport from a view or a handler
(#743). The draft of the request is [rune-requests/LAYOUT_BOUNDS.md](rune-requests/LAYOUT_BOUNDS.md),
not filed.

- `crates/rune-el/src/el/layout_watch.rs`: `LayoutBound`, `Fixed`, `Bounded` or `Unbounded`, exported
  as `rune::LayoutBound`.
- `crates/rune-el/src/el/tx.rs`: `Tx::layout_bounds`, the width's and the height's bound, set while an
  `on_layout` handler runs and `Bounded` elsewhere.
- `crates/rune-runtime/src/runtime/layout_read/reports.rs` and `reports/coalesce.rs`: `layout_bounds` gives an axis `Fixed` when the
  element's own size on it is a length, `Unbounded` when, walking up, a scroll viewport on the axis
  comes before any length size or maximum (`El::max_w`, `El::max_h`) on the element or an
  ancestor, and `Bounded` otherwise, as Compose's `widthIn(max)` gives a finite maximum. `on_layout` runs
  again when the bounds change and the rect doesn't. The walk runs only for elements with an
  `on_layout` handler, once per layout report.
- `crates/rune-runtime/src/runtime/commit.rs`, `commit/fired.rs` and `input/action/dispatch.rs`: the bounds last
  sent are kept next to the rect, and the `on_layout` dispatch sets them on the `Tx`.
- `crates/rune/tests/integration/layout_bounds.rs`: `layout_bounds_follow_the_element_and_its_ancestors`
  and `on_layout_runs_again_when_the_bounds_change` fail without the patch.

An element with no width of its own in a bounded row gets `Bounded` and a laid-out width of 0, as
the layout has no width left in a row to give it. Compose gives it the width left, so Coil loads it
there; Ruwel loads it at the source's width (docs/image-loading.md, differences from Coil).

It changes files that `rune-input-requests.patch`, `rune-popup-probe.patch`, `rune-popup-api.patch`
and `rune-sequence-end.patch` change too, in lines of its own, and goes on after them.

## rune-crop-origin.patch

Rune's image shader samples a cropped image from a whole texel (`rune-runtime-paint`, `paint/content/shape.rs`),
so a crop that starts between two texels moved the image by up to half a texel from where Compose
draws it. Since Rune #4971 the shader also mixes texels in linear light, where Compose mixes them in
sRGB. The two differences together took the cropped cells of the `async_image_scale` fixture over
the image budget (`IMAGE_MEAN_BUDGET`, 1.0). The draft of the request is
[rune-requests/CROP_ORIGIN.md](rune-requests/CROP_ORIGIN.md), not filed.

- `crates/rune-runtime-paint/src/runtime/paint/content/shape.rs`: a crop that starts more than 1/512 of a texel
  from a whole one draws as `El::pixels_wrap` draws an image with `PixelsWrap::Extend`: the whole
  image placed around the node, which samples at any offset. Other crops draw as before. The shaders
  don't change.
- `crates/rune-image/src/place.rs`: the note about the whole-texel start goes.
- `crates/rune/src/render/cpu_boot/shade_tests.rs`: `sub_texel_and_degenerate_image_never_panics`
  counts the texels the node shows, as such an instance now holds the whole image.

`rune-intui/tests/image_crop.rs` checks that a crop draws the same pixels as that window of the whole
image, and fails without the patch. The linear mixing stays, inside the budget.

It changes `place.rs` after `rune-content-scales.patch`, so it goes on after it.

## rune-web-video-first-frame.patch

Rune's web player loads a hidden `<video>` with `preload="metadata"` and copies its first frame to the
GPU as soon as the element reports one. In Chromium a paused clip loaded that way reports a frame
(`readyState` 4, `loadeddata`) that can't be copied: `copyExternalImageToTexture` throws, wgpu 30.0.1
unwraps the error, and the app stops. The showcase's Media page did that when it opened. Rune's own GPU
crate, which replaced wgpu, catches the failed copy and logs it (read in source, not run in a browser),
so without the patch the clip probably shows no first frame now, but the app goes on.

Chromium makes that first frame when a `requestVideoFrameCallback` waits while the clip loads. Rune
has the callback, but asked for it only while a clip plays. In
`crates/rune-media-av/src/video/web/element.rs` the patch asks for it before it sets the element's `src`.
`preload` stays `metadata`: `auto` works too, but downloaded about twice as much of a 68 MB clip. The
draft of the request is
[rune-requests/WEB_VIDEO_FIRST_FRAME.md](rune-requests/WEB_VIDEO_FIRST_FRAME.md), not filed.

`rune-intui/tests/web/media.mjs` opens two paused clips, one loaded after the other, and the Media page
in headless Chromium, and fails without the patch. It runs by hand, on a build from `./web.sh`, and needs
Playwright, as `image_loader.mjs` does.

## rune-unicode-line-breaks.patch

Rune breaks a line between two ASCII characters where Chromium's table says
(`rune-text/src/engine/break_table.rs`), and by Unicode's rules (UAX #14) elsewhere. Compose takes every
break from ICU, which follows Unicode's rules. So a path wrapped after each `/` in Jewel and at none in
Ruwel, and `UTF-8` could be cut in Ruwel and not in Jewel (#792). In 35,344 measured cases, every pair of
printable ASCII characters but the space in four contexts, Rune's Unicode rules alone gave ICU's answer
each time.

`rune::text::set_unicode_line_breaks(true)` leaves Chromium's table out, for the whole process, as
`set_whole_pixel_widths` does. Ruwel calls it in `ruwel::fonts::compose_text`. It is off by default. Rune
also has fast paths for ASCII that have the table built in. With the switch on:

- the analysis of a text (`engine/analyze.rs`) and the narrowest width of a text
  (`layout/rich/widths.rs`) keep their fast paths where the two rules agree: words of letters and digits,
  with an apostrophe inside or a `.,:;!?` at the end;
- a long field's paragraphs out of sight, which Rune wraps by the table and shapes later
  (`paragraphs/lazy/fixed_wrap.rs`), are shaped at once if they wrap.

What that costs, measured with Rune's test profile (`opt-level` 2, debug assertions on) on an M1 Max
under load, the median of five, in two runs each:

| | Off | On |
| --- | --- | --- |
| Lay out a field of 2,000 paragraphs that wrap | 10 and 13 ms | 26 and 34 ms |
| Lay out a field of 10,000 | 48 and 55 ms | 123 and 144 ms |
| Type a letter in the field of 10,000 | 0.3 ms | 1.0 ms |
| Measure a new label with a `/` | 2.5 and 2.7 µs | 3.4 and 3.5 µs |

In Rune, `rune-text/tests/unicode_line_breaks.rs` checks where texts break and how tall a long field is,
and `texts_said_to_agree_break_alike_by_the_table_and_by_unicode` (in `unicode_line_breaks.rs`) checks
which texts may keep the fast paths. In Ruwel, `a_url_wraps_after_a_slash_as_in_compose` fails without
the patch. The draft of the request is in
[rune-requests/UNICODE_LINE_BREAKS.md](rune-requests/UNICODE_LINE_BREAKS.md), not filed.

It changes `exports.rs`, `lib.rs`, `lite_api/mod.rs` and `crates/rune/src/text.rs` next to
`rune-whole-pixel-widths.patch`'s lines, so it goes on after it.

## rune-strike.patch

This patch draws a strike (`El::strikes`) where Skia's paragraph draws Jewel's, as `rune-underline.patch`
does for an underline.

Rune and Skia both take the strike's place and thickness from the font's `OS/2` table. Rune puts the
top of the line at the font's strikeout position, and rounds the place and the thickness to a device
pixel. Skia centres the line on that position and draws it at fractional pixels
(`Decorations::calculatePosition` and `draw_line_as_rect` in `modules/skparagraph/src/Decorations.cpp`). So
Rune's strike sat up to a pixel lower than Jewel's at 2x.

The patch changes the single strike in `crates/rune-text/src/layout/decorations.rs`: half its thickness
higher, and not rounded. Double strikes stay as they were, as Ruwel draws none. Rune's own tests in
`decorations_tests.rs` follow.

Measured headless at 2x, fixture `markdown_strikethrough`, scene `normal`. The number is how much of each
device row the strike covers, in percent:

| Text | Rows | Jewel | Before | After |
| --- | --- | --- | --- | --- |
| Struck link | 15 / 16 / 17 | 69 / 100 / 10 | 0 / 100 / 100 | 44 / 100 / 40 |
| Paragraph, second line | 17 / 18 / 19 | 68 / 100 / 10 | 0 / 100 / 100 | 42 / 100 / 39 |
| Heading | 19 / 20 / 21 / 22 | 86 / 100 / 89 / 0 | 0 / 100 / 100 / 100 | 100 / 100 / 73 / 0 |

What is left is at most 0.3 of a pixel, and comes from the baseline, which Rune's line and Compose's put
at different fractions of a pixel (see `rune-underline.patch`).

`a_strike_takes_its_place_and_thickness_from_the_font` in `rune-intui/parity/src/tests.rs` fails without the patch.

## rune-selection-radius.patch

Compose draws the highlight of selected text with square corners. Rune rounds them by 2 points, in a text
field and in a text that is only read, and the number was fixed in the code. The patch adds
`SelectionStyle::radius(points)`. Without it, Rune draws as before.

`SelectionStyle::radius_of` gives the radius to every place that paints a selection: `push_selection` and
`push_field_selection` (`rune-runtime/src/runtime/selection/selectable/runs.rs`), positioned text
(`rune-runtime/src/runtime/selection/positioned.rs`) and the snapshots
(`rune-runtime-paint/src/runtime/paint/build/snapshot/text/field.rs`).

Ruwel sets 0 for its text fields (#831) and for the text of a Markdown document.

In Rune, `a_selection_style_sets_how_round_the_highlight_is_in_text_and_in_a_field`
(`crates/rune/src/runtime/selection/overlap_tests.rs`) fails without the patch. The draft of the request is
in [rune-requests/SELECTION_RADIUS.md](rune-requests/SELECTION_RADIUS.md), not filed.

## rune-mono-features.patch

Rune turns `liga`, `clig`, `calt` and `dlig` off in `Family::Mono`, after the features that a style or an
element sets. So `El::font_features` could not turn them on, and only `El::span_features` could. The patch
turns off only the ones that neither sets. A text that sets none of the four draws as before.

- `with_ligatures_off` (`rune-text/src/layout/span.rs`) adds the four that are not set. The two shapers
  (`rune-text/src/layout/shape/cold.rs` and `cold_ascii.rs`) use it, and `merge_family_features`
  (`rune-text-fonts/src/fonts/family_features.rs`) has the same rule.
- `active_feature_tags` (`rune-text/src/layout/tabular/tables/mod.rs`) takes the four away before it reads
  the style's, so digits that a ligature can merge are not swapped in place.
- An element's value goes on the last entry with its tag, which is the one the shaper uses.

A Markdown code block sets its ligatures this way (`CODE_LIGATURES` in `rune-intui/src/ruwel/fonts.rs`).

In Rune, `a_mono_style_with_ligatures_on_is_not_tabular_across_them`
(`crates/rune-text/src/layout/tabular/tests.rs`) and `an_element_feature_overrides_a_tag_the_style_repeats`
(`crates/rune-text/src/layout/shaper_tests.rs`) fail without the patch. The request is
[anomalyco/rune#12216](https://github.com/anomalyco/rune/issues/12216), and its draft is in
[rune-requests/MONO_FEATURES.md](rune-requests/MONO_FEATURES.md).

## rune-mono-ligature-lines.patch

`El::by_line` leaves the lines out of view for later, with a width worked out from their characters. A line
in which the font substitutes a glyph never waited, so the first frame of a long code block shaped every line
with a `->` or a `//`. With the patch such a line waits when none of the font's substitutions can change an
advance, as in JetBrains Mono.

- `AsciiShapePlan::substitutions_keep_advances` (`rune-text/src/paragraphs/lazy/ascii.rs`) checks the font
  once for each style, and `one_line_with_pairs_inner` then takes the sum of the advances.
- The check covers left-to-right text. A line from right to left still goes through `can_shape`, where lines
  are keyed (`paragraphs/keying.rs`) and where they are evicted (`paragraphs/lazy/evict.rs`).
- `AsciiLine::cells_hold` fixes an error that Rune has without the patch too: a line that wraps in a
  fixed-pitch font took one cell for each character, also when a ligature merges two into one
  (`paragraphs/lazy/fixed_wrap.rs`). Three cases that need an unusual font still get the wrong width; they
  are in [rune-requests/MERGED_CELLS.md](rune-requests/MERGED_CELLS.md).

A line waits only while Rune knows that it doesn't wrap at the box's edge, or how. A Markdown code block
scrolls sideways, so it also sets `El::nowrap`. Without that its row asks for the text's narrowest width, which
shapes every line, and the longest lines, as wide as the box, are shaped as well. `El::nowrap` places the lines
at the left, so a centred or right-aligned block doesn't set it, and all of its lines are shaped at once.

`code_below_the_view_waits` (`rune-intui/src/ruwel/markdown/lazy.rs`) fails without the patch. In Rune,
`a_right_to_left_line_does_not_wait_on_the_left_to_right_widths` and
`lines_whose_characters_merge_into_one_cell_do_not_wait_on_their_count`
(`crates/rune-text/src/paragraphs/waiting_flow_tests.rs`) cover the two cases above. The request is
[anomalyco/rune#12217](https://github.com/anomalyco/rune/issues/12217), its draft is in
[rune-requests/MONO_LIGATURE_LINES.md](rune-requests/MONO_LIGATURE_LINES.md). The one about merged
characters is [anomalyco/rune#12278](https://github.com/anomalyco/rune/issues/12278), with its draft in
[rune-requests/MERGED_CELLS.md](rune-requests/MERGED_CELLS.md).

## rune-styled-lines.patch

A line with a bold or an italic span never waited (`El::by_line`), so the frame that first showed the colours of
a long code block shaped almost every line of it: keywords are bold and comments italic, as in Jewel. With
the patch such a line waits when the span's font and the line's own have the same cells: as wide for each
character, as high, and with no substitution that changes a width in either. JetBrains Mono's bold and italic do.

- `TextSystem::measure_restyles` (`rune-text/src/paragraphs/lazy.rs`) compares the two fonts once for each
  weight and slant, and the line's `AsciiLine` keeps the last 16 answers until the fonts change.
- `AsciiLine::keeps_size_under` (`paragraphs/lazy/ascii.rs`) gives the answer for a span, where lines are keyed
  (`paragraphs/keying.rs`) and where they are evicted (`paragraphs/lazy/evict.rs`).
- A line from right to left, or with a span that has a size, a background or an underline, is shaped at once, as
  before. So is every line that wraps or has a tab, in a text with any of those spans or a bold or italic one, and
  every line with a bold or italic span, when two spans that change the layout overlap in the text.

`code_below_the_view_waits_when_its_colours_come` (`rune-intui/src/ruwel/markdown/lazy.rs`) fails without the
patch. In Rune, `crates/rune-text/src/paragraphs/restyled_tests.rs` has a test for each case, and one test in
`paragraphs/tests.rs` has a span that is now underlined too, as an italic one alone waits. The request is
[anomalyco/rune#12340](https://github.com/anomalyco/rune/issues/12340), with its draft in
[rune-requests/STYLED_LINES.md](rune-requests/STYLED_LINES.md).

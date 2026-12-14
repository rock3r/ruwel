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
| `rune-ruwel-input.patch` | Ruwel's input requests, one patch for the file rule: `El::input_press_drags` (#285); `El::input_focus_empty_on_release` (#292); `El::on_any_press_seen` (#234); `El::key_layer` (#225); `El::on_window_key` (#560); `PressSeen::text_offset` and `rune::text::word_at`; `El::input_selection_unfocused`; `rune::window_blur_generation` |
| `rune-underline.patch` | Underlines placed and sized from the font's `post` table, as Skia's (#342) |
| `rune-line-trim.patch` | `El::trim_lines`: the leading above a text's first line and below its last line taken off, as Compose does (anomalyco/rune#107) |
| `rune-popup-surface.patch` | Drawing a subtree on a second surface (`El::native_popup`, #387) |
| `rune-popup-api.patch` | Native popups: the shared API, placement, input routing, reports and the dispatch to the hosts (#387); touch on a popup's surface routed like the window's own touches (#436) |
| `rune-popup-macos.patch`, `rune-popup-windows.patch`, `rune-popup-x11.patch`, `rune-popup-wayland.patch` | One native popup host per platform, prototypes; X11 and Wayland need `winit-popup.patch` (#387). The Wayland host reads touches on its popups' surfaces (#436) |
| `rune-popup-probe.patch` | What `popup_host_probe` measures of the macOS popup host (#387) |
| `rune-focus-fallback.patch` | `Runtime::set_focus_fallback` and `App::focus_fallback`: focus whose element leaves the tree can go nowhere, as in Compose (#532) |
| `rune-text-baselines.patch` | `El::items_baseline` and `El::self_baseline`: a row aligns its children by their first baselines, as Compose's `Modifier.alignByBaseline()` (#556); `El::first_baselines` gives a text Compose's first baseline for one line and for several, and `El::one_line_height` its height on one line (#595); a flex row takes its baseline from the children that have one (#570) |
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
| `rune-image-byte-size.patch` | `Image::byte_size()`: the decoded pixel bytes of an image, every mip of every frame, so Ruwel's memory cache counts animations (#641) |
| `rune-large-png-rows.patch` | A PNG over 8192 px a side loads with `load_scaled`: decoded a row at a time and scaled as the rows arrive (#640) |
| `rune-large-jpeg-scaled.patch` | A JPEG over 8192 px a side loads with `load_scaled`: decoded at 1/8, 1/4 or 1/2 of its size with `jpeg-decoder`, then scaled (#639) |
| `rune-popup-images.patch` | Images on a native popup's surface, drawn from the window's own textures (#548) |

A patch keeps to files of its own where it can, because that keeps it separable from the others
when Rune moves on. Many patches still change files that earlier patches change too. Each patch is
made where the patches before it in `setup.sh` are applied, so it goes on only after them, and
`tools/bump_rune.py` moves the patches to a new Rune as one stack (see "Updating Rune").
`rune-underline.patch` and `rune-line-trim.patch` share files, as their sections describe.
`rune-pixel-centring.patch` and
`rune-inline-box.patch` both change `crates/rune/src/runtime/anchor.rs`, where Rune places
elements, and the inline-box patch must go on after the pixel-centring one. `rune-line-trim.patch`
goes on after the patches above it and changes files that earlier patches change too, because
Rune computes where a text's lines start in each place that draws, hits or reports them (see its
section). The popup patches go on last, in the order of `setup.sh`. Two of them change files that
earlier patches change too, in lines of their own: `rune-popup-api.patch` changes
`crates/rune/src/runtime.rs` (also changed by `rune-ruwel-input.patch` and `rune-line-trim.patch`)
and `crates/rune/src/runtime/frame.rs` (also changed by `rune-ruwel-input.patch`), to declare its
modules and to hook its input routing into the frame. `rune-popup-probe.patch` changes
`crates/rune/src/lib.rs` (also changed by `rune-inline-box.patch`), to declare
`rune::native_popup_probe`. Every other popup patch owns its files
([POPUP_HOSTS.md](POPUP_HOSTS.md), section 3). `rune-skia-pens.patch`, `rune-line-boxes.patch`,
`rune-compose-caret.patch` and `rune-stepped-loops.patch` change files that earlier patches change
too and go on after them, in that order; their sections say which. `rune-popup-headless.patch` and
`rune-popup-outside-click.patch` go on last, in that order, and change files that earlier patches
change too, in lines of their own; their sections say which. `rune-popup-images.patch` goes on
after every other popup patch, as it changes lines of most of them.

Since Rune fd85a132, a text's record, `TextSpec`, keeps only the fields most texts set. The rest
wait behind `TextSpec::cold`, a `TextCold` that is made on the first write, and Rune asserts that
`TextSpec` is 224 bytes on 64-bit targets. The patches keep to that: every field they add to a text
is in `TextCold` (`trim_lines` from `rune-line-trim.patch`,
`line_boxes` from `rune-line-boxes.patch`, `compose_caret` from `rune-compose-caret.patch`). A
setter writes `t.cold.<field>`, and a reader reads it through the same path; an unset `TextCold`
reads as its empty value, so a text that sets none of them allocates nothing more. The size
assertion is unchanged.

Since the same rework, a text node's layout is a `TextLayout`: one Parley layout, or a stack of
paragraph layouts for a field laid out by paragraph (`El::dir_by_paragraph`). The code that draws,
hits and reports a text reads it through `TextFlow`. The patches that read a text's lines take a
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

The patch adds `underline_band` in `crates/rune/src/text/underline.rs`. It reads the values from
the run's `FontMetrics`, which Parley fills from the same table. A font without them gets Skia's
fallback: a fourteenth of the font size for the thickness, and the thickness for the position. Two
places use it: a span's underline (`decorations_into` in `text/decorations.rs`), and a link's
underline while it is hovered, focused or pressed (`runtime/selection/links.rs`, where the link's
first run on the line gives the metrics). A Rune test in `text/quality_tests.rs` checks the band for
Inter's values and for the fallback.

Measured headless, fixture `got_it_body`, snap `gib2_rich_link_hovered`, in the column at x 516:
Jewel's underline covers device row 164 by 74 %, row 165 fully and row 166 by 3 %. Rune's covered
rows 165 and 166 fully before the patch, and now covers row 164 by 46 %, row 165 fully and row 166
by 31 %. Over the link's width, both bands are 1.776 pixels thick. Rune's band centre is 0.31 pixels
lower than Jewel's, as Rune's line puts the baseline at 160.99 and Compose's at about 160.68: the
glyphs, drawn on the rounded baseline, are within 0.09 pixels on both sides. The body's text mean
went from 14.43 to 11.80, within the budget of 12.

This patch changes `runtime/selection/links.rs`, which `rune-element-info.patch` also changes, and
`text.rs`, which `rune-inline-box.patch` and `rune-ruwel-input.patch` also change (one line, to
export `underline_band`). It goes on after them.

Since Rune moved its text code into `rune-text`, `underline_band` is in
`crates/rune-text/src/layout/underline.rs`, and the link underline is in
`crates/rune/src/runtime/selection/link_decos.rs`. Two of Rune's link tests in
`runtime/selection/links_tests.rs` compare with the underline's place, and the patch updates them.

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
has, in the order they were set. The change is live-only when both handlers say so, as Rune's
`chain_hover_change_any` does it.

The patch does the same for `El::on_window_focus` and the pointer move handlers, `on_pointer_move`,
`on_pointer_move_local` and `on_pointer_move_any` (#561). Rune replaces those too.
`track_window_activation` in `interaction.rs` sets `on_window_focus` and `on_pointer_move_local` on
the app's root, so an app that set either one on the root as well lost its own handler, or broke
`Ix::window_active` and the hover kept on a blur. With the patch, both run, in the order they were
set. Other handlers, such as `on_drag`, still replace.

Measured before the change, with the tests in `rune-intui/src/ruwel/interaction.rs`: an app handler
set before `interactive` never ran, and with one set after `interactive`, `Ix` didn't track the
hover. Both tests pass with the patch. For #561, `rune-intui/src/ruwel/window_activation_tests.rs`
sets the app's window focus and pointer move handlers before and after `track_window_activation`.
Without the chaining, the app's handlers set before it never ran, and with them set after it, `Ix`
didn't follow the window's activation. `crates/rune/src/el/observer_chain_tests.rs`, which the
patch adds, checks the order in Rune alone. The request for the hover part is
[rune-requests/CHAINED_HOVER.md](rune-requests/CHAINED_HOVER.md), a draft that is not filed.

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
`justify_content`. It rounds half up at the display scale, after Rune mirrors a right-to-left row. What it rounds is
the child's window position, not its offset: under a parent on a fractional pixel, the offset
moves with it. Rune's at-rest pixel snap then finds the child already on whole pixels, so its text
draws at the same place during a press scale's last frames and at rest (Rune's
`motion_gate::paint_tests::a_press_scale_release_does_not_flash_text_on_the_settle_frame`, which
failed when the patch rounded the offset).
A child placed with `absolute`, and any axis that is not centred, keeps its exact position.

`rune-intui/src/ruwel/pixel_centring_tests.rs` checks the rounding at 1x, 1.5x, 2x and 3x, and
Rune's own test suite passes with the patch.

## rune-scroll-a11y.patch

This patch keeps every child of a scroll viewport in the accessibility tree that screen readers get,
also the children scrolled far out of view, as Compose's tree has them.

Rune marks each scroll viewport as clipping its children (AccessKit's `clips_children`). AccessKit's
macOS adapter filters the tree with `accesskit_consumer::common_filter`, which then drops each child
that lies outside the viewport, except the first one next to a child that shows. This is measured on
macOS. On Windows and Linux the same filter applies, read in the source of `accesskit_consumer`
0.39.2, not yet measured. So in the tab strips fixture, the default strip's
Tab 6, wholly outside the strip, wasn't in the tree on macOS, while Jewel's tree has it, and a
VoiceOver user couldn't reach it. In a row of eight 100-point buttons that scrolls in a 250-point
viewport, the macOS tree had buttons 1 to 4 without the patch and all 8 with it.

The patch removes the `set_clips_children` call for scroll viewports in
`crates/rune/src/a11y/node.rs`. A viewport keeps its scroll offsets and actions, and each child
keeps its `scroll-into-view` action, so a reader that moves to a child out of view scrolls it in.
Rune's tree dump (`crates/rune/src/a11y/dump.rs`) now derives the `clips` state from a node's
scroll offsets, horizontal or vertical, as well as from `clips_children`. In the dump, `clips`
describes the clipping of what a viewport draws, which the patch leaves in place, not AccessKit's
flag. The parity comparator clips Rune's bounds by that state, as Jewel's tree does (#217), and
Rune's test of it stays as it is. The patch adds
`a_reader_reaches_every_child_of_a_scrolled_row` to Rune's accessibility tests, which applies the
common filter to that row; it needs `accesskit_consumer` as a dev-dependency.

`a_screen_reader_reaches_the_tab_scrolled_out_of_the_strip` in
`rune-intui/src/fixtures/tab_strips.rs` applies the same filter to the tab strips fixture and fails
without the patch.

## rune-ruwel-input.patch

This patch holds separate requests to Rune, put together only because they change the same files
and no two patches may. When Rune takes one of them, its files below say what to take out of the
patch:

| Request | Files under `crates/rune/src/` |
| --- | --- |
| `El::input_press_drags` (#285) | `el/handlers.rs`, `el/input.rs`, `el/text.rs`, `runtime/input/pointer.rs`, `runtime/input/hit.rs`, `runtime/input/secondary.rs`, `runtime/input/drop.rs`, `runtime/selection/click.rs`, `runtime/input_click_tests.rs` |
| `El::input_focus_empty_on_release` (#292) | `el/input.rs`, `el/text.rs`, `runtime/selection/click.rs`, `runtime/input/pointer.rs`, `runtime/input_click_tests.rs` |
| `El::on_any_press_seen` (#234) | `el/focus.rs`, `runtime.rs`, `runtime/frame.rs`, `runtime/input/gesture.rs`, `runtime/input/pointer.rs`, `runtime/input/secondary.rs`, `runtime/input/press_observer.rs` (new) |
| `El::key_layer`, `El::key_layer_up` (#225) | `el/focus.rs`, `runtime.rs`, `runtime/commit/apply.rs`, `runtime/input/app_ime.rs`, `runtime/input/gesture.rs`, `runtime/input/keys.rs`, `runtime/input/key_releases.rs`, `runtime/input/modifier_keys.rs`, `runtime/input/physical.rs`, `runtime/input/key_layer.rs` (new), `runtime/input/key_layer_tests.rs` (new) |
| `PressSeen::text_offset`, `rune::text::word_at` (TextContextMenu) | `el.rs`, `el/handlers.rs`, `runtime/input/press_observer.rs`, `text.rs` |
| `El::input_selection_unfocused` (TextContextMenu) | `el/input.rs`, `el/text.rs`, `runtime/paint/content.rs` |
| `rune::window_blur_generation` (inactive-window hover) | `lib.rs`, `runtime.rs`, `runtime/cx.rs`, `runtime/frame/wakes.rs` |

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
(`input_down` in `crates/rune/src/runtime/selection/click.rs`) and a `Phase::Up` when it comes up
(`release` in `crates/rune/src/runtime/input/pointer.rs`). Placing the caret and selecting go on as
before. The drag hears no moves, which select text, and `on_press` still never fires. The flag is
stored in `InputSpec` (`crates/rune/src/el/input.rs`), and the method is in `crates/rune/src/el/text.rs`.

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
`rune-intui/src/fixtures/tooltip_text_field.rs` checks these steps and fails without the patch.
`a_field_removed_while_its_press_is_held_does_not_stop_the_next_tooltip` in
`rune-intui/src/ruwel/tooltip.rs` removes the field while the button is down, and checks that
another tooltip shows after the release.

### El::input_focus_empty_on_release (#292)

Rune focuses a text field when a press goes down on it, because the same step places the caret and
starts the selection (`input_down` in `crates/rune/src/runtime/selection/click.rs`). Jewel's
`TextField` does that only when the field has text. In an empty field, Compose's mouse selection has
nothing to start on, so the field's tap focuses it, and a tap ends on the release.

A press on an empty, unfocused field built with the flag holds the pointer without focusing it.
`input_up` in `click.rs`, called from `release` in `crates/rune/src/runtime/input/pointer.rs`,
focuses the field and places the caret when the press comes up inside the field's box. A press that
leaves the field before it comes up does not focus it. A field with text focuses on the press as
before, so a drag still selects. The flag is stored in `InputSpec` (`crates/rune/src/el/input.rs`), and
the method is in `crates/rune/src/el/text.rs`.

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
`rune-intui/src/fixtures/tooltip_text_field.rs` plays the four scenarios and fails without the flag.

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
  `runtime/frame.rs`), before the actions that frame's presses queued, the topmost observer first.
  No observer can stop another or the routing.
- **Who observes.** An element in an inert subtree, behind an open modal, or on its way out isn't
  told. A modal's own subtree is.

- **On self.** `on_self` says whether the press lands on the observing element by Rune's hit
  test: inside the part of it its ancestors' clips leave visible (a scrolling viewport's among
  them), and not on a hit target drawn over it that isn't one of its descendants. Every observer
  needs it, as it hears presses anywhere (the prototype had none; Codex found the context menu
  opening on a press over the part of its area a list scrolled away, #299). Rune records each
  observer's clipped rect and place in the draw order as it registers the hit targets
  (`register_node_hits` in `runtime/input/hit.rs`), and compares them with the topmost hit target
  at the press.

Beyond `on_self`, inside or outside is left to the observer. Ruwel's popup layer (`popup_layer` in
`rune-intui/src/ruwel/popup.rs`) observes on the layer under a focusable popup: a secondary press
outside the popup's panel, and outside every popup open over it (a menu's submenus, which the menu
passes as `PopupHandlers::covered_by`), dismisses it as the press goes down. The primary and middle
buttons still reach the layer's drag.

The patch's eight tests are in `runtime/input/press_observer.rs`:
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
`rune-intui/src/fixtures/popup_menus.rs` plays the `right_press_outside` scenario: the menu closes as
the secondary button goes down outside it, once, and a right-click with the menu closed opens
nothing. `a_secondary_press_in_a_submenu_is_not_outside_the_menu` in
`rune-intui/src/fixtures/popup_submenus.rs` checks a secondary press in a submenu that sticks out of
the menu. Both fail without the observer. `a_press_outside_dismisses_and_goes_no_further` in
`rune-intui/src/ruwel/popup.rs` checks the secondary button with the others.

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
`a_pointer_that_leaves_the_window_ends_the_hover` in `rune-intui/src/ruwel/showcase.rs` check both
cases.

### PressSeen::text_offset and rune::text::word_at (TextContextMenu)

Jewel's text field opens its menu on a right press without taking the focus, and selects the word
under the pointer when the press lands outside the selection (measured with the headless oracle,
`text_context_menu` fixture). Rune's own field menu (`field_menu`) focuses the field and moves the
caret instead, and Rune exposes no way to find the text under a point. Two read-only primitives
fill that, and the policy stays in Ruwel:

- **`PressSeen::text_offset`.** When the topmost element under a press is, or is inside, a text
  input that edits text (`text_input(...).on_edit`), the byte of its text where a click there puts
  the caret: the click's own hit rule (`hit` in `runtime/selection/click.rs`), with the field's
  inset and horizontal scroll, as `field_menu` places its caret. `None` elsewhere.
  `observe_press` already has the topmost hit target, so it finds the input from there
  (`text_offset_at` in `runtime/input/press_observer.rs`).
- **`rune::text::word_at(text, offset)`.** The word a double-click selects: the range from the
  word segmenter that `unit_at` in `runtime/selection/selectable.rs` uses for `Unit::Word`.

A field that wants its own menu keeps Rune's away with an `on_secondary_press` of its own: Rune then
moves neither the focus nor the caret on a secondary press, as Jewel doesn't.

The tests: `a_press_on_a_text_input_reports_the_caret_byte_there` in
`runtime/input/press_observer.rs` (a press before the text, past its end, inside it, where a primary
click puts the caret, and off the field), and `word_at_takes_the_word_a_double_click_selects` in
`text.rs`. All 1824 tests of Rune's library pass.

### El::input_selection_unfocused (TextContextMenu)

Compose's text field draws its selection while it is unfocused too, in the same colours: after a
right press on a field that the press doesn't focus, Jewel's field shows the word the press selected
(`text_context_menu` fixture, scenario `caret`). Rune draws an input's selection only while the input
has the focus, as a browser's field does (`runtime/paint/content.rs`). `El::input_selection_unfocused()`
is an opt-in for a text input: its selection is drawn with or without the focus; the caret still
shows only with it. Ruwel's `text_field` turns it on.

The test, `an_unfocused_field_draws_its_selection_only_with_the_option` in `el/text.rs`, paints an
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

The patch's sixteen tests are in `runtime/input/key_layer_tests.rs`. All 1822 tests of Rune's
library pass. In Ruwel, `keys_go_to_the_popup_while_a_control_behind_it_has_focus`,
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

Its two tests are in `runtime/input/key_preview_tests.rs`:
`a_window_key_handler_takes_escape_before_a_modal` and
`a_window_key_handler_comes_before_a_key_layer`. In Ruwel,
`escape_cancels_pick_mode_and_the_more_menu_before_a_modal` in `rune-intui/src/ruwel/inspector.rs`
fails without the hook.

## rune-line-trim.patch

This patch adds `El::trim_lines`, which takes the leading off above a text's first line and below
its last line, as Compose's default `LineHeightStyle` (`Trim.Both`) does. One line is then as tall
as the font's ascent and descent, `n` lines at line height `h` are `(n - 1) * h + ascent + descent`,
and the first baseline sits one ascent below the text's top. Before it, Ruwel gave Rune a shorter
line height for each style instead (`LINE_TRIM_SHIM`, anomalyco/rune#107).

Parley still lays the text out with whole line boxes. The patch reads the trim from the first and
last lines (`text::line_trim` in `crates/rune/src/text/line_metrics.rs`): the space between a line
box and its content, which is the fonts' ascent and descent, or an inline box that is taller. It
takes the ascent and descent from the shaped runs, unrounded, because Parley's own content box
rounds each to whole pixels, and Skia rounds only their sum. The text's height loses both parts.
Every place that turns a text's top into the top of its lines moves up by the top part. A caret, a
selection and a link stay inside the trimmed lines (`text::trim_box`), as in Compose, whose trimmed
lines bound them:

| File | What it places |
| --- | --- |
| `runtime/commit/text_layout.rs` | `text_extent`, for flights and inline boxes, and the measured height |
| `runtime/paint/content.rs` | The glyphs, and which spec the selection highlights use |
| `runtime/paint/helpers.rs` | A field's caret and IME area as painted |
| `runtime/selection/selectable.rs` | Selection highlights, in fields and in selectable text |
| `runtime/selection/caret.rs` | A field's caret for scrolling |
| `runtime/selection/click.rs`, `runtime/input/secondary.rs`, `runtime/input/press_observer.rs` | Presses on a field |
| `runtime/selection/links.rs` | Link boxes, and the boxes of a selection that the view reads |
| `a11y/text.rs` | Text runs in the accessibility tree |
| `runtime/elements.rs` | The text size on `ElementInfo` |

`runtime/types.rs` adds `Node::text_top`, which most of them use. The helpers in
`text/line_metrics.rs` (`top_trim`, `text_height`, `trim_box`) take a `TextFlow`. The setting is
`TextCold::trim_lines`. Several of these files are
changed by `rune-ruwel-input.patch`, `rune-element-info.patch` or `rune-inline-box.patch` too, so
this patch must go on after them. Without the trim a text lays out exactly as before.

With `El::rounded_lines`, a trimmed height rounds to the nearest device pixel, as Skia rounds a
line, and not up. One line of Inter then has Compose's height at every common scale (see
[THEME.md](THEME.md)).

`crates/rune/src/runtime/line_trim_tests.rs` checks one line's height against the font's ascent and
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

Since Rune moved its text code into the `rune-text` crate, the parts of this patch that read a
layout alone (`line_trim`, `flow_trim`, and from `rune-compose-caret.patch` `caret_line`,
`content_top` and `content_bottom`) are in `crates/rune-text/src/layout/line_metrics.rs`, exported
hidden from docs. The parts that read a text's `TextSpec` (`trim_box`, `top_trim`, `text_height`,
`height_to_line`) are in `crates/rune/src/text/line_trim.rs`. Rune 4918969f places a text in its
box with `text_y` (vertical alignment); the patch takes the trimmed leading off that place.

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

- The code is `crates/rune/src/popup_surface.rs`, declared in `runtime.rs` as
  `runtime::popup_surface`. The hooks are in `runtime/paint/build.rs` and `runtime.rs`, and
  `text/atlas.rs` lets the crate make an `Atlas`. `runtime.rs` belongs to
  `rune-popup-api.patch`, so this patch needs that one.
- The popup's glyph instances point into the window's atlas. The popup's atlas copies each mask
  they read from the window atlas's CPU pages, once, and points the instance at the copy. The
  window's atlas moves a mask only when it evicts a page, so a copy is kept by where it came from
  until the window's atlas resets. The popup's atlas is one 2048x2048 page: a frame whose masks
  don't all fit starts it over once, and a mask that still can't be copied isn't drawn.
- A popup whose root starts to leave is marked `exiting`, and `window_instances` leaves it out.
  This patch alone changes nothing the window draws: the window keeps drawing the whole stream,
  popups and their exits included, clipped to the window. A host draws `window_instances`
  instead, as the native popup host does.
- Rune copies a subtree that would paint what it painted last frame (`runtime/paint/keep.rs`)
  instead of painting it again. A copied subtree is not visited, so a popup root in it would not
  start its run of the stream. The patch keeps a popup root, and so every subtree that holds it,
  from being copied (`static_ok`). Debug builds never copy, so the tests above do not see this;
  release builds do.
- Since Rune 745f98ec an atlas makes its first page's CPU copy at its first mask, and the page's
  texture is only as tall as the rows its shelves used. The popup's atlas places its copies
  itself, so `Atlas::hold_rows` (in `text/atlas.rs`) makes the CPU copy and counts the copies'
  rows. `the_popup_page_counts_the_rows_of_its_copies` checks the rows.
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

`cargo test -p rune --lib popup_surface` in `vendor/rune` runs its tests. One renders a popup
with text offscreen and checks it pixel for pixel against the window's own render of it. Three
paint a popup at another scale (1x, 2x, 1.5x) and check it pixel for pixel against a window at
that scale.

## The popup patches: rune-popup-api, rune-popup-macos, the other hosts, rune-popup-probe

These patches are the real popups prototype. [POPUP_HOSTS.md](POPUP_HOSTS.md) describes the API,
the placement rules, which Rune files each patch owns, and what each platform host must do and
measure.

- `rune-popup-api.patch`: `rune::runtime::popup_api` (`place`, `PopupRequest`, `PopupEvent`,
  the `xdg_positioner` placement in `popup_api/place.rs`), input routing from a popup's surface
  (`Runtime::popup_input`), dismissal, the reports, and `native_popup.rs`, the one place the
  window calls a host, with `restack`: the order in which a host closes popups when it may close only the topmost one (Wayland). `cargo test -p rune --lib popup` in `vendor/rune` runs its tests.
- `rune-popup-macos.patch`: each popup on a borderless, non-activating `NSPanel`, a child window
  of the window, placed before its first frame shows and closed as soon as its root starts to
  leave. That follows Jewel as read in its source: `PopupContainer.kt` and `Popup.kt` (jewel-ui
  0.43.0) have no enter or exit transition, and the combo box composes its popup only
  while it is visible (`ComboBox.kt:473`). It wasn't measured against Jewel. The panel takes the
  mouse and a local event monitor routes it to the popup. A global event monitor dismisses the
  popups on a press in another app. Each panel draws at its display's scale. The request it prototypes is
  [rune-requests/NATIVE_POPUP.md](rune-requests/NATIVE_POPUP.md). That draft was not filed as written; its need was filed as [anomalyco/rune#1369](https://github.com/anomalyco/rune/issues/1369).
  `cargo test -p rune --lib native_popup` runs its test.
- `rune-popup-windows.patch`: the Windows host. Each popup is a window of its own that never
  takes the keyboard (`WS_EX_NOACTIVATE`), owned by the window, and drawn at its display's scale.
  [POPUP_HOSTS.md](POPUP_HOSTS.md) section 10 says what it does and what was measured.
- `rune-popup-x11.patch`, `rune-popup-wayland.patch`: the X11 host (override-redirect windows on a
  libxcb connection of its own) and the Wayland host (`xdg_popup` on the parent's `xdg_surface`,
  from `winit-popup.patch`). [POPUP_HOSTS.md](POPUP_HOSTS.md) sections 4, 5 and 8 say what they do
  and what was measured.
- `rune-popup-probe.patch`: an event log, the panels' present times and a snapshot of the windows,
  in `crates/rune/src/native_popup/probe.rs`, declared in `lib.rs` as `rune::native_popup_probe`.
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

`App::skia_pens(true)` (and `WindowSpec::skia_pens`) turns it on for an app's windows, headless
runs, hot reload and the web. Since Rune 745f98ec it is a field of `RuntimeConfig`
(`app/config.rs`), which every host applies with `Runtime::configure`, so the patch no longer
changes each host; `Runtime::set_skia_pens` and `TextSystem::set_skia_pens` for a
runtime or a text system of its own. `place` in `text/glyph_emit.rs` and `quarter_pens` in
`text/windfoil.rs` then take Skia's pens in every mode. The glyphs still rasterise in the mode's
own way, CoreText's masks with its dilation by default, each kept in the atlas under its phase.
Off by default, so Rune draws as before.

Ruwel turns it on for every app (`fixtures/mod.rs`, `inspector::attach`) and in
`ruwel::fonts::text_system`. With it, every r of the glyph_offsets fixture is within 0.03 px of
Jewel's, and the text_fields allowance for "Erro" (text ink delta 8) is no longer needed.
`ruwel::fonts`'s `glyph_pens_sit_on_skias_quarter_pixels` checks that each r of "rrrrrrrr" draws
the mask and pixel of a lone r at Skia's pen; without the option the third r lands a pixel left
with another mask.

The patch changes `text.rs` (the field, its setter and getter), which earlier patches change too,
in lines of its own; it goes on after them.

Since Rune moved its text code into `rune-text`, the switch is a field of `rune-text`'s
`TextSystem` (`crates/rune-text/src/lib.rs`).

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

The patch adds an argument for the scale to `trim_box` in `text/line_metrics.rs` and so changes
its callers in `runtime/paint/helpers.rs`, `runtime/selection/caret.rs`,
`runtime/selection/links.rs` and `runtime/selection/selectable.rs`, and the setting
(`TextCold::line_boxes`) in `el/text.rs`, `el/text_spec.rs` and `runtime/line_trim_tests.rs`. `rune-line-trim.patch` changes
all of these files too, so this patch goes on after it, last.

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
`runtime/paint/helpers.rs` then draws it that way; the caret that a scroll reveals keeps the line
box. Ruwel's text fields and areas turn it on. Rune's
`a_compose_caret_spans_the_fonts_extents_around_the_baseline` checks the span on the first, the
middle and the last line and on a new empty one; in the text_areas fixture the caret's columns and
rows are Jewel's to a partial pixel, and the text_areas allowance for the last line's caret goes.

The setting is `TextCold::compose_caret`. `text::caret_line` in `text/line_metrics.rs` finds the
caret's line, its baseline and its font, also in a field laid out by paragraph (a text area with a
line break): there the text's first line is the first paragraph's first line, its last line the
last paragraph's last one, and an empty paragraph takes the field's base font. The Rune test also
checks such a field's first line and its new empty last line. The patch changes `el/text.rs`, `el/text_spec.rs`,
`runtime/line_trim_tests.rs`, `runtime/paint/helpers.rs`, `text.rs` and `text/line_metrics.rs`,
which `rune-line-trim.patch` and `rune-line-boxes.patch` change too; it goes on after them.

## rune-stepped-loops.patch

This patch lets a slide loop on `Easing::Steps(n, _)` sleep between its steps (#434). Rune counts
every running periodic loop as active, so a window with a spinner on screen draws on every display
refresh, 60 frames a second at 60 Hz, though Ruwel's spinner (a slide on `Easing::Steps(8, End)`)
shows a new picture only every 125 ms, as Jewel's does.

`LoopTrack::next_change(now)` in `rune-motion/src/looping.rs` gives, for a running stepped slide
at full amplitude, the time of its next step boundary, where a frame samples the same step as a
frame drawn on every refresh. It is `None` for every other loop, and while a stepped slide
waits for its delay or warms up or cools down, which keep their continuous frames. Where
`runtime/paint/build.rs` marks a visible loop active, a loop with a next change sets the loop
wake to it instead, converted to the window clock as a pending start is, and marked as a deadline for Rune's
loop-only steps as a pending start is (`paint_keep.cycles.other_deadline`), so the frame at a step
is a full one. The visibility, hidden window, Reduce Motion and time scale checks stay as they
were.

Rune's `a_stepped_slide_wakes_only_at_its_steps` checks that a 1 s slide on 8 steps asks for no
continuous frame, draws 8 frames a second, each within a frame of its step, and shows at each the
pose of a slide drawn every frame; `an_eased_slide_still_draws_every_frame` checks that an
ease-in-out slide keeps its 60. Ruwel's `the_spinner_turns_by_itself_at_jewels_pace` now counts
2 frames in 250 ms, one for each step, where it counted 15. The indeterminate bar, a linear slide,
draws every frame as before.

Measured on screen with a window holding only the spinner, at 60 Hz: 60.0 frames a second without
the patch, 8.0 with it. The request this patch prototypes is
[rune-requests/STEPPED_LOOPS.md](rune-requests/STEPPED_LOOPS.md), a draft that is not filed.

The patch changes `runtime/paint/build.rs`, which `rune-popup-surface.patch` changes too, and adds
`runtime/tests/stepped_loops.rs` to `runtime/tests/mod.rs`; it goes on last.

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
`rune::text::set_pretty_wrap` does. `text_width` in `runtime/commit/text_layout.rs` then rounds up
to a whole device pixel, and every place that sizes a text reads it. The setting is a global, not
an `App` option, because `text_width` has no runtime to ask. Ruwel calls it in
`ruwel::fonts::compose_widths`, from `ruwel::fonts::app`, `ruwel::fonts::text_system` (and so
`ruwel::fonts::runtime`) and the fixtures' specs. No Ruwel test measures text on a bare
`rune::Runtime::new`, so none depends on the order tests set the flag in. The patch adds `text/whole_pixel_widths.rs` and changes `text.rs` and
`runtime/commit/text_layout.rs`, which earlier patches change too; it goes on last. Rune's
`a_width_rounds_up_to_a_64th_or_to_a_whole_pixel` checks the rounding; Ruwel's
`settings_is_as_wide_as_in_compose` and the menu fixtures' tests fail without it.

Since Rune moved its text code into `rune-text`, the setting is in
`crates/rune-text/src/whole_pixel_widths.rs`, and `rune::text::set_whole_pixel_widths` re-exports it.

## rune-focus-fallback.patch

This patch lets an app keep the focus nowhere when the focused element leaves the tree, as Compose
does (#532). Since Rune 8e402e14, focus whose element leaves goes to a neighbour of it, so that
a screen reader and the next Tab keep their place. Compose clears the focus of a node that leaves
its composition. In Jewel, a click on a search field's Clear button empties the field and hides the
button, and nothing has the focus after; with Rune's fallback the focus went to the next control.
The on-screen gate measured it in the search_text_fields fixture: "search_history",
"search_decorated" and "dark_search_disabled.clear" took the focus where Jewel reports none. The
same happened after a context menu item's click, which closes the menu.

`Runtime::set_focus_fallback(false)` turns the fallback off, and `App::focus_fallback(false)`
(also `WindowSpec::focus_fallback`, through `RuntimeConfig`) does it for an app's windows. It is on
by default, so Rune behaves as before. `focus_fallback` in `runtime/input/focus.rs` then returns
nothing, and the flag is part of the focus state (`runtime/input/focus_machine.rs`). This also
skips the fallback's search in the new tree for a focused node that only moved
(`fallback_in_new`): Compose clears the focus of a node that leaves, moved or not. Ruwel turns it
off in `ruwel::fonts::runtime` and `ruwel::fonts::app`, which every Ruwel app starts from.

Rune's `focus_falls_back_to_a_neighbour_by_default` and
`without_the_fallback_focus_goes_nowhere_as_in_compose` check both settings. Ruwel's
`a_clear_button_that_goes_leaves_nothing_focused` (search_text_fields) and
`the_context_menu_takes_the_steps_jewels_does` fail with the fallback on. The patch changes
`app.rs`, `app/config.rs` and `window/spec.rs`, which `rune-skia-pens.patch` changes too, and
`runtime/input/focus.rs`, which `rune-caret-follow.patch` changes; it goes on last.

## rune-text-baselines.patch

This patch lets a row align its children by their first baselines, as Compose's
`Modifier.alignByBaseline()` does in a `Row` (#556). Jewel aligns a label beside a field this way,
and a row of texts in several sizes needs it: aligned at the top, a small text sits high beside a
big one, and aligned at the bottom it is still off by the difference of their descents. Rune lays
out with Taffy, which already aligns flex items by baseline (`AlignItems::BASELINE`), and takes a
box's baseline from its first child, but Rune's text leaves reported none, so Taffy aligned their
bottom edges.

`El::items_baseline` and `El::self_baseline` set `align-items` and `align-self` to `baseline`.
`compute_layout` in `runtime/commit/text_layout.rs` gives a text leaf its first baseline: its top
padding and border, then its first line's baseline less the leading `El::trim_lines` takes off.
Compose reports a text's `FirstBaseline` in whole pixels, and from Skia's line, whose height Skia
rounds to whole pixels with what the rounding adds or takes above the baseline. So for one trimmed
line on whole pixels (`El::rounded_lines`), the baseline is the line's rounded height less its
descent, not the font's ascent where Rune paints it, and it goes to the nearest whole device pixel.
The patch also makes `text::line_trim` visible in the crate, in `text.rs`, for that height.

The baseline_row fixture measures it, at 2x: Jewel's small, h0 and default texts and an h2 text in a
box with 6 points of padding above it, in a row with `alignByBaseline()` on each. Jewel puts their
tops at 25, 12, 23.5 and 12.5 points; Compose reports first baselines of 21.69, 47.94, 24.73 and
35.32 px, which it rounds to 22, 48, 25 and 35. Without the patch Ruwel could only align them at
the top, all at 12, up to 13 points off; asking Taffy for baseline alignment without the baselines
aligns their bottoms instead, at 28.5, 12, 26.5 and 14. With the font's ascent as the baseline (21.31, 48.44,
25.19 and 34.88 px), the small text came out half a point below Jewel's. With the patch all four
match Jewel's tops.

The fixture's second row puts a text beside a default button, a text field and a link, each with
`alignByBaseline()`: each gives its text's baseline and lands where Jewel puts it, the button and
the field within a quarter of a point (Compose centres their text on a whole pixel before it reads
the baseline, and Rune moves it there only as it places it). The third row puts a text beside a
checkbox. Taffy takes a flex row's baseline from its first item, the checkbox's icon, and counts
an item with none as its bottom edge, so the text there sat 7 points below Jewel's (top 105.5
against 98.5). Compose's `Row` takes the highest `FirstBaseline` of the children that have one,
or none. The patch does the same in `rune-taffy`'s view (#570): after a flex row's full layout it
reports the highest baseline of its in-flow children that have one, from where each child was
placed, and none when no child has one; each node's baseline from its full layout is kept for the
layout pass in `LayoutStore::pass_baselines`, since Taffy's own output loses which items had one.
The text beside the checkbox then sits at 98.25, a quarter of a point from Jewel's, as beside the
button and the field.

Rune's `a_baseline_row_places_its_texts_where_compose_does` checks the four tops against Jewel's
and fails without the patch; `a_row_takes_its_baseline_from_the_children_that_have_one` checks a
label beside a row that starts with boxes without text, and fails without the `rune-taffy` change
(the label 2.25 points off). A stack of paragraphs (a by-paragraph text field) reports no baseline,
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

The patch changes `runtime/commit/text_layout.rs` (also changed by `rune-line-trim.patch`,
`rune-inline-box.patch` and `rune-whole-pixel-widths.patch`), `el/layout.rs` (also changed by
`rune-on_focus_change.patch`), `el/text.rs` and `el/text_spec.rs` (also changed by
`rune-line-boxes.patch`, beside whose `line_boxes` the field sits), `runtime.rs`, to declare its
test (also changed by the popup patches, `rune-popup-headless.patch` and
`rune-popup-outside-click.patch` among them), `text.rs`, and `rune-taffy`'s `view.rs` and
`store.rs`, which no other patch changes; it goes on after those.

## rune-keeps-motion.patch

Every Ruwel handler that changes a control's state calls `tx.instant()`, so the control draws its
new state in one frame, as Jewel's does. Rune applies `instant` to the whole commit: every layout
change, every element that mounts or unmounts, and every colour lands at once. A press that toggles
a checkbox and also opens a section of the app's own lands the section too, so an app could not
animate it (#443). Rune's `Tx` has no way to snap only some keys, and `El::animated_changes` only
stops an ancestor's `El::instant_changes`, not a commit's `instant`.

The patch adds `El::keeps_motion()`. In a commit whose handlers asked for `instant`, and in no
other, the elements in a `keeps_motion` subtree keep their motion:

- their layout, opacity and offset move on their springs (`lands` in `runtime/commit/apply.rs`);
- the elements they gain enter with their transition, and the ones they lose exit with it (the
  `enters_at_once` flag, and the unmount of old nodes in the same file).

What stays as before:

- Colours land with the commit, inside the subtree too. A Ruwel control inside it still draws its
  hover and press in one frame.
- `Tx::settle`, a commit that no input caused (`Commit::Unprompted`), the first frame, a commit
  that hides a secure field's text, and growth stacks still land everything.
- An `El::instant_changes` element inside the subtree still lands its own changes.
- Outside the subtree, the commit is instant. Mark an element that holds both the section and what
  the section pushes, or the elements below it jump while the section grows.

The flag is inherited like `instant_changes`: `Node::keeps_motion` in `runtime/types.rs`, set in
both flatten paths of `runtime/commit/flatten.rs`, and carried by `InheritedFlatten` in
`runtime/commit/memo_reuse.rs`, so a memoised subtree is rebuilt when its parent gains or loses it.

Ruwel's tests are in `rune-intui/src/ruwel/scoped_motion_tests.rs`. Its `keeps_motion` module
drives Rune alone: a section and a footer in a `keeps_motion` column animate in an `instant`
commit while a control outside lands, colours land inside, a removed section plays its exit, and
`settle` still lands everything. `a_press_snaps_the_control_and_the_section_it_opens_animates`
does the same through Ruwel's checkbox and button. Both fail without the patch: `keeps_motion`
does not exist. Rune's own test binary needs more memory than the cloud containers have, so the
tests live in Ruwel.

The patch changes `runtime/commit/apply.rs` (also changed by `rune-ruwel-input.patch`),
`runtime/types.rs` (also changed by `rune-line-trim.patch`) and `runtime/commit/memo_reuse.rs`
(also changed by `rune-on_focus_change.patch`), each in lines of its own. It goes on last.

## rune-keeps-enabled.patch

Since Rune 4918969f, an element is disabled when it or any ancestor is `disabled` or
`aria_disabled`, as WAI-ARIA's `aria-disabled` reaches everything inside an element
(`node_disabled` in `runtime/input/secondary.rs`). The accessibility tree, assistive technology's
actions, hover and the pointer all ask that function. A disabled search field marks its box
`aria_disabled`, so the clear button in the box's trailing slot read as disabled and took no
accessibility press. In Jewel the clear button of a disabled field stays enabled, focusable and
usable: only the field's own semantics are disabled (#669, and the finding "A disabled search
field's clear button stays enabled" in [JEWEL_FINDINGS.md](JEWEL_FINDINGS.md)).

The clear button has to stay inside the box: the box is the field's keyed node, with the field's
bounds, and a press on a slot belongs to the field. So Ruwel cannot fix this by moving the button.

The patch adds `El::keeps_enabled()`. `node_disabled` walks up from an element as before, but
above a `keeps_enabled` element only a hard `El::disabled` ancestor counts, not an
`aria_disabled` one. The element itself, and what is between it and the node asked about, still
count with both. A hard `El::disabled` ancestor still disables everything inside it, as it also
takes the subtree out of the focus order.

```mermaid
flowchart TB
    box["field box: aria_disabled"] --> input["text input: disabled"]
    box --> slot["trailing slot: keeps_enabled"]
    slot --> clear["clear button: enabled"]
```

The flag is a field of `A11y` in `el/a11y.rs`, next to `disabled`, so it reaches `Node::a11y` and
the memo comparison with no other change. Ruwel's text field marks its trailing slot with it.

Ruwel's test is `a_disabled_fields_clear_button_is_enabled_in_the_accessibility_tree` in
`rune-intui/src/ruwel/search_text_field.rs`: in a disabled field the field reads as disabled, the
clear button does not, and an accessibility press on the button empties the field. It fails without
the patch. The parity tree check of the `search_text_fields` fixture no longer needs its two
allowances for `search_disabled.clear`.

The patch changes `el/a11y.rs` and `runtime/input/secondary.rs`. It goes on last.

## Updating Rune

Rune merges between 10 and 250 commits a day (counted from its history, 22 October to 18 November
2026). A scheduled task runs `tools/bump_rune.py` once a day, in a fresh worktree of `main` after
`./setup.sh`, so each update stays small. The coordinator then runs the on-screen gate on the pull
request it opens, and merges it like any other once the gate passes.

`tools/bump_rune.py` does the update in this order:

1. It makes a git worktree of `vendor/rune` at the current `REV`, `out/rune-stack`, and applies each
   patch there as one commit, named after the patch, in the order of `setup.sh`.
2. It rebases that stack of commits onto Rune's latest commit. Each commit goes on with a three-way
   merge, on top of the commits before it, so patches that change the same file move together, as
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
7. It commits on a branch `rune/<commit>`, pushes it and opens a pull request "Update Rune to
   <commit>". The description lists the upstream commits, any removed patch and any new failure.

With `--rev <commit>`, the script moves to that commit instead of the latest one. With `--no-pr`,
it stops before step 7 and leaves the pull request description in `out/bump_rune_pr.md`. With
`--no-gate`, it skips the builds and both parity runs. To see which patches move cleanly to a
commit without changing anything, run `tools/bump_rune.py --rev <commit> --no-gate --no-pr`: when a
patch conflicts, the run stops at step 3.

### Rune's vendored crates

Rune vendors some crates with patches of its own (`vendor/rune/vendor`: winit, parley_engine,
accesskit_macos, accesskit_windows, accesskit_atspi_common, wgpu-hal, naga, sctk-adwaita) and asks an app that builds it to patch them too.
Ruwel's `.cargo/config.toml` patches all of them to the copies in `vendor/rune/vendor`, except
winit: `setup.sh` copies Rune's winit at `REV` into `vendor/winit` and applies `winit-popup.patch`
to it ([POPUP_HOSTS.md](POPUP_HOSTS.md), section 5). When Rune vendors another crate, add it to
`.cargo/config.toml`: `rune-intui/tests/clippy_ban.rs` reads that file. Without them `rune-intui`
does not build against Rune 4918969f.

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
- From `rune-ruwel-input.patch`, on 2026-11-26: `El::on_key_preview`, `El::on_mount` and
  `PointerEvent::pressing`, which Rune 4918969f has itself (its #2010, #2003 and #2090). The
  patch's `El::on_any_press` is now `El::on_any_press_seen`, beside Rune's own `on_any_press`.
- From `rune-on_focus_change.patch`, on 2026-11-26: `El::on_focus_change` itself, which Rune 4918969f
  has (its #1985). The patch keeps the handlers adding up.

## rune-popup-headless.patch

Ruwel's popups are always native windows (#389), and the parity run must place and capture them as
the headless oracle does (#388). This patch adds `--popup-screen MARGIN` to Rune's tooling
(`crates/rune/src/tooling/args.rs`, `headless.rs`, and a test in `tests.rs`). It goes on last.
`rune-skia-pens.patch` also changes `tooling/headless.rs`, and `rune-popup-api.patch` owns
`crates/rune/src/popup_api.rs`, which this patch extends in lines of its own (below).

- The run publishes a virtual screen with `Runtime::set_popup_screen`: one display whose work area
  reaches MARGIN points past each edge of the window, marked as hosted. `popup_api::place` then
  places popups against it, and they may lie past the window's edge.
- The window draws only `Split::window_instances`: no popup, as on a native host.
- At `--snap`, each popup is drawn on a surface of its own (`popup_surface::render_offscreen`) and
  written as `<snap>.popup.<name>.png`, with straight alpha, and listed in `<snap>.popups.json`
  with its rectangle in window points: the same files the on-screen oracle writes.
- A script's focus loss (`{"focus": false}`, a scenario's `window: inactive` step) dismisses the
  open popups as `DismissReason::ParentDeactivated`, as the window does when another app takes the
  focus (`window/events.rs`). The run first calls `Runtime::popup_turn`, which notes the popups the
  last frame painted, as the window does after each frame: without it Rune knows no popup as open.
  Jewel closes its menus on an app switch too (#623). The test
  `a_popup_screen_run_dismisses_the_popups_when_the_focus_goes` fails without this change.
- A script step aimed at a key (`{"key": ...}`) reaches an element in a hosted popup also where the
  element lies past the window's edge. Since Rune 4918969f, `script_point` aims only at the part of
  an element inside the window, and refuses the step when none is. An element of a popup that
  `--popup-screen` hosts is drawn on the popup's surface, so `script_point` then aims at the
  element's centre when that centre is inside a popup the last frame painted (`tooling.rs`). The
  `popup_submenus` scenario `end_side` aims at a submenu item past the window's right edge.

Ruwel passes `--popup-screen 1000` to every fixture run (`fixtures::run_args`).
The patch also adds three calls to `popup_api.rs`: `popup_api::screen()`, the screen `place` uses
while the view runs (Ruwel's position providers read it, as Jewel's get the screen's size), and
`Runtime::popup_paints()` and `Runtime::popups_hosted()`. They are in this patch, not in
`rune-popup-api.patch`, so that the patch can come off without touching the shared popup API.

## rune-popup-outside-click.patch

Jewel 0.43's native popups close after a click outside them, not on the press, and the click
reaches what it lands on first (docs/NATIVE_POPUPS.md, #388). Rune had no way to see a release
that another element takes, and its hosts closed every popup on a press in the parent window. This
patch adds both, for Ruwel's popups (#389). It goes on last, after `rune-popup-headless.patch`, and
changes files that earlier patches change too, in lines of its own:

- `El::on_any_release` (`runtime/input/press_observer.rs`, `el/focus.rs`, `runtime.rs`): an element
  observes each release of a button that went down in the window, without taking it. The observers
  run in the frame after the release, after that frame's input: after the click and the focus
  change it made, as Jewel's `invokeLater`. A keyed observer is found again by its key, as an
  unkeyed ancestor may have moved by then (a second popup opened by the click). `released_press` now
  takes the release's point (`runtime/input/pointer.rs`, `gesture.rs`, `secondary.rs`), and
  `runtime/frame.rs` runs the observers. `rune-ruwel-input.patch` owns these files, and
  `rune-popup-api.patch` also changes `runtime.rs` and `frame.rs`. Test:
  `release_tests::an_observer_hears_a_release_after_its_click`.
- `PopupInput::AfterClick` (`popup_api.rs`, which `rune-popup-api.patch` owns, and its tests):
  `Runtime::popup_outside_press` leaves such a popup open and does not stop the press. A press in
  another app and the parent losing its focus still dismiss it. Test:
  `a_press_outside_leaves_a_popup_the_app_dismisses_itself`.
- Escape (`Runtime::popup_escape`, and its comment in `native_popup.rs`): the host takes Escape
  before the window, in the parent window and on a popup's surface, only to dismiss a grabbing
  popup (`PopupInput::Grab`). Any other popup leaves Escape to the focused element and the app's
  handlers, which dismiss it if they leave the key. This changes lines of `rune-popup-api.patch`:
  `popup_escape` and two of its tests (`escape_and_the_parent_losing_focus_dismiss`,
  `keys_on_a_popups_surface_reach_the_focused_element_also_escape_when_it_does_not_grab`).

Ruwel's focusable popups ask for `AfterClick` and dismiss themselves with the release observer
(`popup::outside_clicks`).

## rune-web-video.patch

Rune 4918969f gated `SurfaceRenderer` out on `wasm32`, returned a fatal error when a web frame
contained `rt.surfaces`, and left web `Player` and `Thumbnails` as stubs. This patch enables browser
video/audio playback, GPU video surfaces and thumbnails (`crates/rune-media/src/video/{web.js, web.rs}`,
`native_surface/{mod.rs, pipeline.rs, pipeline/frame.rs, macos.rs, tests.rs}`, `video/{mod.rs, nv12.rs, thumbnails.rs}`,
and `crates/rune/src/platform/web{.rs, /frame.rs, /gpu.rs, /handover.rs}`). It changes no files that
earlier patches touch.

- `video/web.js` and `video/web.rs` drive hidden `<video>` and `<audio>` elements from a
  thread-local registry (keeping `Native` `Send + Sync` with no `unsafe`). Frames arrive through
  `requestVideoFrameCallback` (with a `requestAnimationFrame` fallback); requests with custom HTTP
  headers fetch into a `Blob` URL (aborted on destroy via `AbortController`); `fastSeek` handles
  keyframe scrubbing; and `Thumbnails` decodes frames progressively on a detached `<video>` +
  `OffscreenCanvas` (revoking any temporary `Blob` URL on error or close).
- `native_surface` adds `Format::Rgba` (with GPU pixel verification in `native_surface/tests.rs` and
  macOS `PixelBuffer::from_bytes` support) and `Source::WebVideo`, enables `SurfaceRenderer` on
  `wasm32`, and uploads frames through `wgpu::Queue::copy_external_image_to_texture` into a cached
  `Rgba8Unorm` texture using a reusable detached `<canvas>` (`snapshotPlayerCanvas`). Staging via a
  detached `<canvas>` avoids Dawn `OperationError` exceptions on software/non-VA-API decoders,
  needs no WebGL2 `UNRESTRICTED_EXTERNAL_TEXTURE_COPIES` downlevel flag, stays GPU-backed on
  hardware GPUs with zero CPU pixel readback, and requires no changes to `video.wgsl`.
- `platform/web/{mod.rs, frame.rs, gpu.rs, handover.rs}` remove the fatal surface error, call
  `prepare_surfaces` before drawing, skip cycle-paint caching when surfaces are present, and record
  `Running::needs_gpu` so `CpuFirst` pages hand over to WebGPU/WebGL2 even when frame 0 cannot paint
  on the CPU canvas.

## rune-web-animated-images.patch

On the web (`wasm32`), Rune decoded raster images through `createImageBitmap`, which reads only
frame 0 of animated GIF, WebP, APNG and AVIF files. This patch adds multi-frame decoding through
the browser's WebCodecs `ImageDecoder` API (`crates/rune-image/src/from_url.js`, `from_url.rs`,
`animated.rs`, `lib.rs` and tests in `from_url_tests.rs`), and updates
`crates/rune/src/runtime/paint/content.rs` (in lines of its own, after `rune-ruwel-input.patch` and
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
  `rune-intui/tests/animated_images.rs` and Google Chrome 158 WebGPU verification check live
  animated GIF and WebP frame transitions and reduced-motion freezing.

## rune-linux-video.patch

Rune 4918969f implements `Player` and `Thumbnails` on macOS (AVFoundation), Windows (Media
Foundation) and web (`rune-web-video.patch`), leaving Linux on the `unsupported` stub. This patch
adds Linux video playback, audio playback and still-frame thumbnail extraction via runtime-loaded
(`dlopen`) system GStreamer 1.x (`crates/rune-media/src/video/linux/{gst.rs, still.rs, decoder.rs,
mod.rs}`) and layers cleanly on top of `rune-web-video.patch` in `video/{mod.rs, thumbnails.rs,
tests.rs, thumbnails_tests.rs}`.

- `linux/gst.rs` loads `libgstreamer-1.0.so.0`, `libgstapp-1.0.so.0`, `libgstvideo-1.0.so.0`,
  `libgobject-2.0.so.0` and `libglib-2.0.so.0` at run time via `libc::dlopen` (zero build-time C
  headers, zero `pkg-config` calls, zero extra crates), with compile-time layout assertions for
  `GstMapInfo` and `GstVideoInfo`. If GStreamer or a codec plugin is absent at run time, opening a
  clip returns a clear `PlayerState::Failed` error.
- `linux/decoder.rs` drives live `playbin` + `appsink` (`sync=true`) playback with `videoflip`
  auto-rotation (`video-direction = 8`), `scaletempo` pitch-preserved playback rate, `autoaudiosink`
  with headless `fakesink` fallback, exact/keyframe seeks, single-frame stepping and looping.
  After a clip that does not loop ends, the worker keeps the pipeline paused until a new play
  command (the UI's `playing` going from false to true) or a seek. Set back to PLAYING, an
  exhausted pipeline posts EOS again, so without this the worker restarts in a busy loop.
- `linux/still.rs` decodes headless virtual-clock frames and `Thumbnails` batches via `playbin` +
  `appsink` (`sync=false`) with `videoflip` auto-rotation, outputting NV12 `ByteFrame` for even
  dimensions (BGRA fallback for odd dimensions).

## rune-image-loader.patch

Ruwel's image loader needs Coil's `Transformation`: a step that changes the decoded pixels (#709).
Rune decodes, scales and builds the mips in one step, and gives no pixels in between.

The patch adds `ImageCache::load_transformed` and the type `PixelTransform`. It loads like
`ImageCache::load_scaled`, and also takes a key and a function. The function gets the width, the
height and the straight-alpha sRGB RGBA8 pixels, and returns new ones. It runs after EXIF
orientation, ICC conversion and scaling, and before the mips. An animated source gives its first
frame.

- `lib.rs`: `Input::EncodedScaled` carries the function, and `decode_scaled` calls it. The key and
  its length are part of the image's identity.
- An SVG keeps its document size as the intrinsic size while the function keeps the pixel size.
- A panic in the function fails that image on native, like a panic in a codec.
- `from_url.rs`: on the web, `land_in_slices` calls the function on the pixels that the browser
  decoded. It runs on the main thread.
- `load_scaled` passes no function, so it does what it did.
- `transform_tests.rs` is the patch's own file. `lib.rs`, `from_url.rs` and `icc_tests.rs` change in
  lines that `rune-web-animated-images.patch` also touches or sits next to, so the patch goes on
  after it.

## rune-sequence-first-draw.patch

A one-shot `El::sequence` starts its clock in the commit that adds the element: `sync_loops` in
`runtime/motion/tracks.rs` starts a new track at the commit's node time (`loop_start` in
`runtime/motion/loop_clock.rs`), whether or not anything draws the element. Coil's
`CrossfadePainter` starts its fade in its first `onDraw` instead, so an image that loads outside
the window, or in a part of a scroll viewport that doesn't show, fades in when it comes into view.
On Rune it would play out unseen and first draw at full opacity (#727, for the crossfade of #635).

The patch adds `Sequence::from_first_draw()`. A one-shot sequence with it starts its track in a
new phase, `Waiting`, in `rune-motion/src/looping.rs`: the track samples its first beat, is not
active, asks for no wake, and a catch-up or a shift leaves it where it is. `LoopTrack::drawn(now)`
moves it to `Playing` from `now` plus the sequence's delay. `runtime/paint/build.rs` calls it,
through `Motion::loop_drawn`, where it already marks a loop that shows active: the window shows,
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

Rune's tests are in `runtime/tests/first_draw_sequence.rs`: `a_sequence_starts_in_its_commit`
measures the first row; `a_first_draw_sequence_starts_when_it_is_drawn` the second, and that the
waiting square asks for no frames; a square partly in the window starts at once; one in a scroll
viewport starts in the frame that scrolls it in; Reduce Motion lands it at 1. The request this
patch prototypes is [rune-requests/SEQUENCE_FIRST_DRAW.md](rune-requests/SEQUENCE_FIRST_DRAW.md),
a draft that is not filed.

The patch changes `rune-motion/src/looping.rs` and `runtime/paint/build.rs`, which
`rune-stepped-loops.patch` and `rune-popup-surface.patch` change too, in other lines, and adds
`runtime/tests/first_draw_sequence.rs` to `runtime/tests/mod.rs`. It goes on after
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

The patch adds `El::on_sequence_end` and `El::on_sequence_end_any`, with a handler field and an
action, `Action::SequenceEnd`, as `on_visible` has. `LoopTrack::take_end(now)` in
`rune-motion/src/looping.rs` is true once, when a one-shot sequence has reached the time of its
last beat or was landed (`Done`); a track that waits for its first draw has no end yet, and a
periodic loop or slide has none. `report_sequence_ends` in `runtime/sequence_end.rs` runs after
paint, next to `report_visible`, and queues the action for each element with the handler whose
track has ended. Like `on_visible`, a queued call asks for one more frame, which runs it. The
square above reaches 1 in the frame at 200 ms; float sums put that frame's clock a hair under
200 ms, so the next frame queues the call and the one after runs it, at 233 ms. A sequence that
plays while nothing draws, off screen or in a hidden window, is reported in the next frame the
window draws.

Rune's tests are in `runtime/tests/sequence_end.rs`: the call runs once, within two frames of the
end, in a window stepped as an idle one is; a square a quarter in the window is reported; one
that waits off screen only after its first draw and its 200 ms; Reduce Motion reports the frame
that lands it; a repeating sequence never. The request is the second part of
[rune-requests/SEQUENCE_FIRST_DRAW.md](rune-requests/SEQUENCE_FIRST_DRAW.md).

The patch changes `rune-motion/src/looping.rs` and `runtime/motion/tracks.rs`, which
`rune-sequence-first-draw.patch` changes too, and the handler and action files that every
handler touches (`el/handler_set.rs`, `el/layout_watch.rs`, `runtime/input/action.rs`,
`runtime/commit/memo_reuse.rs`, `runtime/frame/motion.rs`). It goes on after
`rune-sequence-first-draw.patch`.

## rune-menu-foreign-tail.patch

AppKit adds items to an app's menus by itself: a menu titled View gets **Enter Full Screen**
(`toggleFullScreen:`) after the app's items. `Native::clear` in `native_menu/macos.rs` takes out only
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

Rune's test is `tests/menu_tail_macos.rs`, a main-thread test with real `NSMenu`s and no window, as
`default_menu_macos.rs` is: a menu set with `[a, b]`, then given Enter Full Screen, keeps it last when
it is set again with `[x, y, z]` and with `[w]`. With `tail` returning nothing, as `addItem` does, it
fails with Enter Full Screen first. The request is
[rune-requests/MENU_FOREIGN_TAIL.md](rune-requests/MENU_FOREIGN_TAIL.md), a draft that is not filed.

The patch changes `native_menu/macos.rs` and `native_menu/mod.rs`, which no other patch changes, and
adds a test to `crates/rune/Cargo.toml`. It goes on after `rune-sequence-end.patch`.

## rune-skip-dropped-decodes.patch

On the web, Rune 4918969f skips the fetch and decode of an image nobody holds any more (`wanted`).
A native decode job held a strong `Image`, so every request queued on the decoders was decoded,
even one dropped at once, as when a list scrolls past its rows. A request made after them waited
for all of them. And `Image::wait` blocks until the decode ends, so a thread that waits for an image
cannot let it go when the request it waits for is cancelled.

The patch changes `crates/rune-image/src/lib.rs`:

- `JobTarget::Image` keeps a weak `State`. A decoder that takes a job whose image nobody holds
  skips it. A decode that has started still finishes.
- `Image::wait_unless(stop)` waits as `wait` does, unless `stop` turns true first: `None` then. The
  thread parks; the end of the decode unparks it (a static list of waiting threads, by image id),
  and whoever sets `stop` unparks it too.

Its tests are in a new file, `crates/rune-image/src/skip_tests.rs` (native only):
`queued_jobs_whose_image_is_dropped_are_skipped` keeps the decoders busy with large images, queues
64 small ones and drops them, and checks that all 64 are skipped while a kept one decodes. It
failed before the patch. `wait_unless_ends_on_the_decode_or_on_stop` checks both ends of the wait,
`wait_unless_wakes_when_the_decode_ends` that the decode's end wakes a parked thread, and
`a_panic_in_stop_leaves_no_waiter` that a drop guard takes the thread off the list.
The patch changes `lib.rs`, so it applies after the other patches that change that file.

Measured on macOS, release, 20 runs (`skip_tests::measure`): the time from a request for a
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
- `crates/rune-image/src/pixels.rs`: `fit_in` takes the scale from `SurfaceFit::scale`, then places
  each axis on its own. An image shorter than the node draws smaller, placed by the anchor; a
  longer one covers the node and shows the window the anchor picks. An unscaled place is the same
  at a scale of 1, as Compose's `ContentScale.None`. At unscaled rest, the size and offset are
  whole device pixels for every fit, and a half pixel rounds up as Kotlin's `roundToInt` does, so
  an odd overflow of an unscaled image hides 59 texels and not 59.5. An image keeps at least a
  pixel, as Rune's own sub-pixel test asks, where Compose draws nothing below half a pixel. `Fit`
  draws as before: the old and the new code give the same rect and crop for 5,940 boxes, image
  sizes, anchors and snap weights.
- `crates/rune/src/runtime/web/export.rs`: the DOM export writes `object-fit: scale-down` for
  `Inside`. CSS has no fit to one axis, so for `FillWidth` and `FillHeight` it writes `contain`
  when the image shows whole at the element's size and `cover` when it is cropped.
- `fit_in_places_compose_content_scales_on_whole_pixels` in `pixels_tests.rs` fails without the
  patch.

Rune's image shader samples from a whole-texel origin (`runtime/paint/content.rs`), so a crop that
starts between texels still starts on a whole one. For an image scaled up 4/3 and cropped, as the
`async_image_scale` fixture's `large_crop` cell, this moves the image by up to half a pixel from
where Compose draws it, inside the image budget (`IMAGE_MEAN_BUDGET`, mean 0.93 of 1.0).

`rune-sequence-first-draw.patch`, last.

## rune-image-byte-size.patch

Rune 4918969f does not say how much memory a decoded `Image` holds. `Image::size()` gives the first
mip's size, but not the other mips, and not the frames of an animation. Ruwel's memory cache, which
is limited by bytes, counted a still image as width × height × 4 × 2, and kept an animation that
plays out of its strong level, because it could not count it (#627, #641).

The patch adds `Image::byte_size() -> Option<u64>` in `crates/rune-image/src/lib.rs`: the length of
every mip level's pixels, for frame 0 and for each frame of the animation's `Motion`. It is `None`
while the image decodes and after a decode failed. It counts no GPU texture or atlas page. Its
tests are in a new file, `crates/rune-image/src/byte_size_tests.rs` (native only): a still image, a
thin one, 10 and 100 frame GIFs, `load_scaled`'s first frame, and a pending and a failed image.
`lib.rs` is changed by `rune-web-animated-images.patch`, `rune-image-loader.patch` and
`rune-skip-dropped-decodes.patch` too, in other lines. It goes on after `rune-content-scales.patch`.

Measured on macOS, release, with the decode time of each image:

| Image | Ruwel's count before | `byte_size` | Decode |
| --- | --- | --- | --- |
| PNG, 256 × 256 | 524,288 | 349,524 | 1.2 ms |
| PNG, 1000 × 8 | 64,000 | 42,976 | 0.1 ms |
| GIF, 256 × 256, 10 frames | not counted (weak level only) | 3,495,240 | 8.0 ms |
| GIF, 256 × 256, 100 frames | not counted (weak level only) | 34,952,400 | 81.1 ms |

With the patch, the cache counts each value by `byte_size`. Animations that play still stay in its
weak level only: Rune keeps an animation's start in each window while anything holds its pixels,
so a hit from the strong level resumed a GIF mid-play (its first frame lasted 33 ms instead of
100 ms, in `an_animation_loaded_again_plays_from_its_first_frame`).
The upstream request is [IMAGE_BYTE_SIZE.md](rune-requests/IMAGE_BYTE_SIZE.md).

## rune-large-png-rows.patch

Rune 4918969f decodes every raster whole, and refuses one over 8192 px a side (`MAX_SIDE`) before it
decodes, also for `load_scaled`, which keeps only a smaller copy. A panorama of 12000 × 1000 px
failed with "Image size exceeds limit", whatever size the app asked for.

The patch changes `crates/rune-image`:

- `src/rows.rs` (new): `decode_scaled` hands a PNG over `MAX_SIDE` to it. It reads the PNG with
  the `png` crate (the version `image` uses; a new direct dependency in `Cargo.toml`) one row at a
  time, as 8-bit RGBA, converts each row's ICC colours to sRGB, and feeds the rows to a row
  resampler. It applies the PNG's EXIF orientation to the scaled result. Limits: 32768 px a side
  and 16384 × 16384 pixels in all (a PNG of one colour compresses about a thousand times, so a
  small file can ask for a long decode), and a scaled size within `MAX_SIDE`. An interlaced PNG
  keeps the old limit: its first pass spreads over the whole image.
- `src/mips.rs`: `RowResampler`, the area resampler of `downsample_rgba` taking one row at a
  time. `downsample_rgba` now runs on it, so both paths give the same bytes.
- `src/lib.rs`: the hook in `decode_scaled`, which runs `load_transformed`'s transform on the
  scaled rows as the whole decode does, and the test module.

`load` keeps the limit: it keeps the full size. Other formats keep it too.

Its tests are in `src/rows_tests.rs` (native only): the row resampler gives the bytes of Rune
4918969f's `downsample_rgba`, kept in the test, for seven shapes; PNGs of 8193, 12000 and
16384 px a side load scaled; an 8192 px PNG decoded a row at a time gives the same pixels as
decoded whole, for RGB, RGBA, grey and grey with alpha (a 16-bit PNG can differ by 1, because the
row path truncates to 8 bits where the whole decode rounds); a header cut off before its size
returns no stream and no panic; a PNG decoded a row at a time runs `load_transformed`'s transform;
and an interlaced PNG, a PNG over either limit, and `load` fail. The Ruwel test `a_png_wider_than_8192_px_loads_scaled` failed before the patch.

Measured on macOS, release (`rows_tests::measure`, each size in its own process under
`/usr/bin/time -l`), an RGBA PNG loaded with `load_scaled` at 1024 px:

| PNG | Before | After |
| --- | --- | --- |
| 8192 × 8192 (decoded whole) | 370 ms, 290 MB peak | 365 ms, 290 MB peak |
| 8193 × 8193 | fails | 400 ms, 21 MB peak |
| 12000 × 12000 | fails | 845 ms, 21 MB peak |
| 16384 × 16384 | fails | 1380 ms, 29 MB peak |
| 12000 × 64 | fails | 5 ms, 9 MB peak |
| 8193 × 8193, interlaced | fails | fails |

A PNG under the limit could stream too, and save most of its memory: an 8192 × 8192 one peaks at
290 MB whole. The patch leaves that path as it was.
The upstream request is [LARGE_PNG_ROWS.md](rune-requests/LARGE_PNG_ROWS.md).

`src/lib.rs` is changed by `rune-web-animated-images.patch`, `rune-image-loader.patch`,
`rune-skip-dropped-decodes.patch` and `rune-image-byte-size.patch` too, in other lines. It goes on
after `rune-image-byte-size.patch`.

## rune-large-jpeg-scaled.patch

Rune 4918969f decodes every raster whole, and refuses one over 8192 px a side (`MAX_SIDE`) before it
decodes, also for `load_scaled`, which keeps only a smaller copy. A photo of 12000 × 9000 px failed
with "Image size exceeds limit", whatever size the app asked for. The `image` crate's JPEG decoder,
zune-jpeg 0.5, has no reduced-scale decode, so the patch adds `jpeg-decoder` 0.3.2 (without its
`rayon` feature), whose inverse DCT can give 1/2, 1/4 or 1/8 of the size.

The patch changes `crates/rune-image`:

- `src/jpeg_scale.rs` (new): `decode_scaled` hands a JPEG over `MAX_SIDE` to it. It reads the
  frame header with `jpeg-decoder`'s `read_info`, so its checks see the frame the decoder decodes,
  fill bytes and all. It asks `jpeg-decoder` for the smallest of 1/8, 1/4, 1/2 and 1 that covers the
  scaled size on the long side (`scale` takes a scale that covers either side, so a 9000 × 12 JPEG
  would cover its 2 px short side at 1/8 and come out at half the width), converts the ICC colours
  to sRGB, scales the rest of the way with `downsample_rgba_to` to the size the whole decode gives,
  and applies the EXIF orientation. It refuses, before decoding: a JPEG that is not 8-bit grey or
  colour (CMYK and 16 bits are rare at this size), a lossless one (it has no DCT to scale, so
  `jpeg-decoder` decodes it at full size: a 59-byte 12000² file reached 2.6 GB), a progressive one
  whose coefficients would take over 256 MiB (`jpeg-decoder` keeps them at full size, 2 bytes a
  sample, whatever the scale), and a scaled size over `MAX_SIDE`. A header `jpeg-decoder` refuses
  (12-bit DCT, 2 components, hierarchical or arithmetic coding) decodes whole and fails at the
  limit. The decoded buffer is limited to 256 MiB.
- `Cargo.toml`: the `jpeg-decoder` dependency; `Cargo.lock` gains it.
- `src/lib.rs`: the hook in `decode_scaled`, which runs `load_transformed`'s transform on the
  scaled pixels as the whole decode does, and the test module.

`load` keeps the limit: it keeps the full size. Other formats keep it too.

Its tests are in `src/jpeg_scale_tests.rs` (native only): JPEGs of 8193 × 64, 12000 × 64 and
64 × 12000 px load scaled, `load` still fails, and an 8192 px JPEG still decodes whole; JPEGs of
9000 × 12, 16384 × 9 and 12 × 9000 px load at the size asked for on both sides; a cut JPEG fails
without a panic; CMYK, 16-bit and 8-bit lossless frames, and a progressive 12000 × 12000 frame, fail
before decoding, and frames `jpeg-decoder` refuses fail without a panic; a fill byte before a
progressive frame does not hide it behind a baseline frame after it; a Display P3 JPEG gives the same pixel at 8193 px (scaled path) as at
8192 px (whole decode); an EXIF orientation of 6 turns the scaled result; and a scaled JPEG runs `load_transformed`'s
transform. The Ruwel test
`a_jpeg_wider_than_8192_px_loads_scaled` failed before the patch.

Measured on macOS, release (`jpeg_scale_tests::measure`, each file in its own process under
`/usr/bin/time -l`), a JPEG at quality 85 loaded with `load_scaled` at 1024 px. The prototype was
also measured asking for twice and four times the size, which decodes at a larger scale:

| JPEG | Before | 1/8 (the patch) | 1/4 | 1/2 |
| --- | --- | --- | --- | --- |
| 8192 × 8192 (decoded whole) | 372 ms, 491 MB peak | 364 ms, 491 MB | | |
| 8193 × 8193 | fails | 85 ms, 28 MB | 110 ms, 57 MB | 211 ms, 197 MB |
| 12000 × 12000 | fails | 155 ms, 40 MB | 195 ms, 116 MB | 383 ms, 399 MB |
| 16384 × 16384 | fails | 233 ms, 64 MB | 240 ms, 66 MB | 310 ms, 205 MB |
| 12000 × 64 | fails | 2 ms, 10 MB | | |

Quality against the same 8192 × 8192 JPEG decoded whole and scaled to 1024 px
(`jpeg_scale_tests::quality`), as PSNR and the largest difference in a channel:

| Image | 1/8 | 1/4 | 1/2 |
| --- | --- | --- | --- |
| Smooth gradients | 46.9 dB, 3 | 62.9 dB, 2 | 66.4 dB, 1 |
| Stripes and noise | 29.4 dB, 22 | 30.6 dB, 21 | 39.7 dB, 10 |

1/4 costs twice the memory of 1/8 for 1.2 dB on a detailed image, so the patch decodes at the
smallest scale that covers the size asked for. On a detailed image the difference comes from where
the pixels are averaged: a 1/8 decode averages 8 × 8 blocks in gamma space, Rune's resampler in
linear light.

A JPEG under the limit could take the same path and save most of its memory: an 8192 × 8192 one
peaks at 491 MB decoded whole. The patch leaves that path as it was.
The upstream request is [LARGE_JPEG_SCALED.md](rune-requests/LARGE_JPEG_SCALED.md).

`src/lib.rs` is changed by `rune-web-animated-images.patch`, `rune-image-loader.patch`,
`rune-skip-dropped-decodes.patch`, `rune-image-byte-size.patch` and `rune-large-png-rows.patch`
too, in other lines. It goes on after `rune-large-png-rows.patch`.

## rune-popup-images.patch

`rune-popup-surface.patch` draws a popup's run of instances with a renderer of its own, and that
renderer had no image pages: an image in a popup, so a menu item's icon or check mark, a submenu
item's chevron or a Got It balloon's picture, drew nothing (#548). With this patch the popup's
renderer draws them from the window's own textures. The draft of the request is
[rune-requests/POPUP_IMAGES.md](rune-requests/POPUP_IMAGES.md), not filed.

- Every popup host draws on its window's GPU device: the window passes the host its own `Gpu`,
  and `rune-popup-api.patch` closes every popup before the window drops a lost device. So the
  popup binds the window's textures, and an image is neither copied nor uploaded twice. On the web
  Rune has no popup host, so the window draws the popups itself.
- `Renderer::popup_images` uploads what changed in the image atlas and returns the pages'
  textures. A host calls it after `Runtime::paint_popups_at`, since a popup painted at another
  display's scale can place images the window's draw didn't upload. `Renderer::share_images` binds
  them, and makes bind groups again only when a texture changed.
- A closed popup's renderer, kept for the next popup, lets go of the textures.
- `popup_surface::shifted` also moves the rect of a placed or tiled image (`El::pixels_wrap`),
  which is in window pixels.

It changes lines of `rune-popup-surface.patch`, `rune-popup-api.patch`, the four hosts' patches and
`rune-popup-headless.patch`, so it goes on after all of them.

`cargo test -p rune --lib popup_surface` in `vendor/rune` runs its three tests:
`a_popup_draws_its_images_as_the_window_would` (pixel for pixel),
`a_popup_on_another_display_draws_its_images_at_that_scale` and
`a_popup_shows_an_image_that_changes_and_lets_go_of_it_when_it_closes`. Each fails without the
part of the patch it checks.

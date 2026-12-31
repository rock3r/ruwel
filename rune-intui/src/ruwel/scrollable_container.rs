//! Scrollable containers (Jewel's `ScrollableContainer.kt` and `Scrollbar.kt`, styled by
//! `theme.scrollbar`): a Rune scroll viewport with a Jewel scrollbar along its end edge.
//!
//! As Jewel's `ScrollableContainerImpl`:
//!
//! - On macOS, an [`AlwaysVisible`](super::theme::Visibility::AlwaysVisible) scrollbar takes room
//!   next to the content while the content overflows: the content is laid out that much narrower
//!   (or shorter). Every other scrollbar lies over the content.
//! - The scrollbar is a track `track_thickness` wide with `track_padding` inside it, and the thumb
//!   fills the padded track across. Along the track the thumb is as long as the visible part of the
//!   content, at least `min_thumb_length`, and it moves with the scroll offset. Its start and length
//!   round to device pixels, as Jewel's `thumbPixelRange` does.
//! - An always visible thumb takes the opaque colours, and changes to the opaque hovered ones while
//!   the user scrolls the content or the pointer is over the padded track (#833). A when-scrolling
//!   thumb takes its resting colours, clear on macOS, until the user scrolls the content or the
//!   pointer comes over its padded track. Then it takes the active ones, and keeps them for the
//!   style's `linger_duration` after (#825). While the pointer is over the padded track, the track
//!   expands to `track_thickness_expanded` with the expanded padding. Its colour goes from the resting one to the
//!   expanded one in the style's `track_color_animation_duration`, and its thickness takes
//!   `expand_animation_duration` (#1003). A thumb whose border
//!   colour differs from its background draws a 1 pt border inside its edge, and its track takes
//!   `track_padding_with_border`.
//!
//! - Dragging the thumb scrolls the content with it, and a press on the track before or after it
//!   jumps there or pages toward it, as the style's `track_click_behavior` says (#159).
//!
//! The scrollbar is hidden from accessibility, as in Jewel: the viewport already scrolls for
//! assistive technology.
use super::theme::{ScrollbarStyle, TrackClickBehavior, Visibility};
use super::{ChainHandlers, HasIx, Theme, UiKey};
use super::scroll_indicator::tween;
use super::markdown::Synced;
use rune::{Anim, Color, Cx, El, Live, ScrollPos, ScrollSource, ScrollSpec, Spring, col, el, row};
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::collections::HashMap;
use std::time::Duration;

/// The keys of a scrollable container's parts: `container` is the whole, `content` the column or
/// row that holds the content, and `scrollbar` the padded track, which tracks hover. Only
/// `container` shows in the accessibility tree, as the tagged container does in Jewel's: the
/// content's element is presentational, and the track is hidden. The keys may be built at run
/// time (#585); a `const` writes them with [`UiKey::lit`].
#[derive(Clone, Debug)]
pub struct ScrollKeys {
    pub container: UiKey,
    pub content: UiKey,
    pub scrollbar: UiKey,
}

/// The keys of a [`two_way_scrollable_container`]'s parts, as in [`ScrollKeys`], with one padded track for each axis.
#[derive(Clone, Debug)]
pub struct TwoWayScrollKeys {
    pub container: UiKey,
    pub content: UiKey,
    pub vertical_scrollbar: UiKey,
    pub horizontal_scrollbar: UiKey,
}

/// Which way a container scrolls.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Axis { Vertical, Horizontal }
impl Axis {
    pub(super) fn i(self) -> usize { match self { Axis::Vertical => 1, Axis::Horizontal => 0 } }
}

/// Jewel's `VerticallyScrollableContainer` with a `ScrollState`: `content` scrolls up and down in a
/// container keyed `keys.container`, with a scrollbar along its end. Size the returned element with
/// a bounded height, as Jewel requires; the content takes the container's width, less the
/// scrollbar's on macOS when it is always visible and the content overflows.
#[track_caller]
pub fn vertically_scrollable_container<S: HasIx + HasScrolls>(s: &S, cx: &Cx<S>, _t: &Theme, scale: f32, keys: ScrollKeys,
                                                 style: &ScrollbarStyle, content: El) -> El {
    container(s, cx, S::scrolls, scale, keys, style, content, Axis::Vertical, Fit::Fills, ([0.0; 4], 0.0), false)
}

/// A [`vertically_scrollable_container`] for `content` that grows at its end, such as a
/// [document that streams in](super::MarkdownDocument::append): it opens at the bottom and stays there while the content
/// grows. When the user scrolls up it stays where they are, until they are back at the bottom. Jewel has no such container.
#[track_caller]
pub fn bottom_following_container<S: HasIx + HasScrolls>(s: &S, cx: &Cx<S>, _t: &Theme, scale: f32, keys: ScrollKeys,
                                                         style: &ScrollbarStyle, content: El) -> El {
    container(s, cx, S::scrolls, scale, keys, style, content, Axis::Vertical, Fit::Fills, ([0.0; 4], 0.0), true)
}

/// Jewel's `TextAreaScrollableContainer`: [`vertically_scrollable_container`] whose scrollbar keeps
/// 1 pt from the container's edges (`VerticalScrollbar(modifier = Modifier.padding(1.dp))`), and
/// whose content scrolls in a viewport `edges` (start, top, end, bottom) in from them: Jewel's text
/// area scrolls its text field inside the border and the content padding, which stay still.
#[allow(clippy::too_many_arguments)]
#[track_caller]
pub(crate) fn text_area_scrollable_container<S: HasIx + HasScrolls>(s: &S, cx: &Cx<S>, _t: &Theme, scale: f32, keys: ScrollKeys,
                                                         style: &ScrollbarStyle, edges: [f32; 4], content: El) -> El {
    container(s, cx, S::scrolls, scale, keys, style, content, Axis::Vertical, Fit::Fills, (edges, 1.0), false)
}

/// Jewel's `scrollbarContentSafePadding`: how much room content under `style`'s scrollbar keeps at
/// its end so the scrollbar doesn't cover it. On macOS an always visible scrollbar takes room of its
/// own, so none; a when-scrolling one lies over the content as wide as it expands to. Elsewhere the
/// scrollbar always lies over the content, expanded, plus 1 pt.
pub fn scrollbar_content_safe_padding(style: &ScrollbarStyle) -> f32 {
    let expanded = style.visibility.metrics().track_thickness_expanded;
    match (style.platform, style.visibility.is_always_visible()) {
        (super::theme::ScrollbarPlatform::WindowsAndLinux, _) => expanded + 1.0,
        (super::theme::ScrollbarPlatform::MacOs, true) => 0.0,
        (super::theme::ScrollbarPlatform::MacOs, false) => expanded,
    }
}

/// Jewel's `HorizontallyScrollableContainer` with a `ScrollState`: `content` scrolls sideways, with
/// a scrollbar along the container's bottom. Size the returned element with a bounded width.
#[track_caller]
pub fn horizontally_scrollable_container<S: HasIx + HasScrolls>(s: &S, cx: &Cx<S>, _t: &Theme, scale: f32, keys: ScrollKeys,
                                                   style: &ScrollbarStyle, content: El) -> El {
    container(s, cx, S::scrolls, scale, keys, style, content, Axis::Horizontal, Fit::Fills, ([0.0; 4], 0.0), false)
}

/// A row that scrolls sideways with Jewel's `HorizontalScrollbar` over its top, as Jewel's
/// `TabStrip` lays one out: the scrollbar never takes room from the content.
#[track_caller]
pub(crate) fn horizontal_scroll_with_top_bar<S: HasIx + HasScrolls>(s: &S, cx: &Cx<S>, _t: &Theme, scale: f32, keys: ScrollKeys,
                                                         style: &ScrollbarStyle, content: El) -> El {
    container(s, cx, S::scrolls, scale, keys, style, content, Axis::Horizontal, Fit::TopBar, ([0.0; 4], 0.0), false)
}

/// [`horizontally_scrollable_container`] as high as its content, and its scrollbar when that takes
/// room, as Compose measures one in a column.
#[track_caller]
pub(crate) fn horizontal_scroll_around<S: HasIx + HasScrolls>(s: &S, cx: &Cx<S>, _t: &Theme, scale: f32, keys: ScrollKeys,
                                                  style: &ScrollbarStyle, content: El) -> El {
    container(s, cx, S::scrolls, scale, keys, style, content, Axis::Horizontal, Fit::Hugs, ([0.0; 4], 0.0), false)
}

/// The content of a popup, as high as it is up to `max`, with a scrollbar over its end when it is higher: how Jewel's
/// `PopupContainer` with a `maxHeight` lays its content out. The scrollbar takes no room. [`Ix`](super::Ix) keeps where it
/// is scrolled to, so the app's state needs no [`Scrolls`] for it.
#[track_caller]
pub(super) fn popup_content_within<S: HasIx>(s: &S, cx: &Cx<S>, scale: f32, keys: ScrollKeys, style: &ScrollbarStyle, max: f32, content: El) -> El {
    container(s, cx, |s| &s.ix().popup_scrolls.0, scale, keys, style, content, Axis::Vertical, Fit::Within(max), ([0.0; 4], 0.0), false)
}

/// How large a container is, and where its scrollbar goes.
#[derive(Clone, Copy)]
enum Fit {
    /// As large as the caller makes it, with the scrollbar at its end.
    Fills,
    /// As high as its content, and its scrollbar when that takes room.
    Hugs,
    /// The scrollbar is over its top and never takes room.
    TopBar,
    /// As high as its content, up to a limit, with the scrollbar over its end.
    Within(f32),
}

#[allow(clippy::too_many_arguments)]
#[track_caller]
fn container<S: HasIx>(s: &S, cx: &Cx<S>, scrolls: fn(&S) -> &Scrolls, scale: f32, keys: ScrollKeys, style: &ScrollbarStyle,
                       content: El, axis: Axis, how: Fit, (edges, inset): ([f32; 4], f32), stick_bottom: bool) -> El {
    let i = axis.i();
    let bar_at_start = matches!(how, Fit::TopBar);
    // Along the axis the viewport is as long as the container, less `edges` there: the scrollbar
    // takes room across, and runs the container's length less `inset` at each end.
    let along = match axis { Axis::Vertical => edges[1] + edges[3], Axis::Horizontal => edges[0] + edges[2] };
    let track_extra = along - 2.0 * inset;
    let kept = scrolls(s).kept(&keys.container);
    let hovered = s.ix().state(&keys.scrollbar, true).hovered;
    let bar = Bar::new(style, hovered, cx.is_reduced_motion());
    let min_len = bar.min_len;
    let pad = bar.pad_along(axis);
    let track_len = move |view: f32| (view + track_extra - pad).max(0.0);
    // Jewel's `ScrollState.canScroll`, the content being longer than the viewport, and the thumb's length, which does
    // not depend on how far the content scrolled.
    let fit = move |view: f32, content: f32| {
        let max = (content - view).max(0.0);
        (content - view > 0.25, thumb_span(track_len(view), view, view + max, 0.0, max, min_len, scale).1)
    };
    // Rune builds the view again when what it read of a size changes. Of the content's that is only its `fit`, so content
    // that grows is mostly laid out once a frame.
    let viewport_size = cx.layout_size(&keys.container);
    let read = viewport_size.map_or(0.0, |v| v[i] - along);
    let content_fit = cx.layout_with(&keys.content, move |rect| fit(read, rect[2 + i]));
    // In a virtual list's row, which is built after the view, Rune has no sizes for these reads. The container's last
    // scroll report has them.
    let unread = viewport_size.is_none() && content_fit.is_none();
    let reported = kept.pos.get().map(|at| (at.viewport, at.max));
    let (view, (can_scroll, length)) = match (viewport_size, content_fit, reported) {
        (Some(_), Some(fits), _) => (read, fits),
        (None, None, Some((viewport, max))) => (viewport[i], fit(viewport[i], viewport[i] + max[i])),
        _ => (0.0, (false, 0.0)),
    };
    let reserves = matches!(how, Fit::Fills | Fit::Hugs) && can_scroll && style.platform == super::theme::ScrollbarPlatform::MacOs && style.visibility.is_always_visible();

    let viewport = match axis {
        Axis::Horizontal if matches!(how, Fit::Hugs) => row().w_full().min_w(0.0).scroll_x().a11y_clip()
            .child(row().key(keys.content.as_str()).role("presentation").child(content)),
        Axis::Vertical if let Fit::Within(max) = how => col().grow(1.0).min_w(0.0).max_h(max).scroll(ScrollSpec { stick_bottom }).a11y_clip()
            .child(col().key(keys.content.as_str()).role("presentation").w_full().child(content)),
        Axis::Vertical => col().h_full().grow(1.0).min_w(0.0).min_h(0.0).scroll(ScrollSpec { stick_bottom }).a11y_clip()
            .child(col().key(keys.content.as_str()).role("presentation").w_full().child(content)),
        Axis::Horizontal => row().w_full().grow(1.0).min_w(0.0).min_h(0.0).scroll_x().a11y_clip()
            .child(row().key(keys.content.as_str()).role("presentation").h_full().child(content)),
    };

    let outer = match axis { Axis::Vertical => row(), Axis::Horizontal => col() }.key(keys.container.as_str()).min_w(0.0).min_h(0.0)
        // Content that fits takes the scrollbar away at once, as in Jewel. Rune fades out what goes by itself.
        .child_exit_motion(Anim::INSTANT);
    // The view lays the thumb out at the start of the track, and only a live offset, which the
    // scroll callback sets, moves it: a view built again (or a fresh build) never moves it twice.
    let first = (0.0, length);
    // A thumb that fills its track can't move, so Jewel draws neither, and they take no press.
    let thumb_shows = can_scroll && length < track_len(view) - 0.25;
    let geometry = Geometry { axis, scale, min_len, pad, track_extra };
    let (live, follow) = (kept.offset.clone(), kept.clone());
    let (after_scroll, _) = lingers(style);
    let viewport = viewport.chain_scroll_offset(move |at| {
        follow.pos.set(Some(at));
        // The user's own scrolls make the thumb active. Jewel's doesn't show for a jump the app makes,
        // which is over before the scrollbar looks at it.
        if by_user(at.source) {
            follow.showing.linger(after_scroll);
        }
        live.set(geometry.thumb_offset(at));
    });

    // Nor does Rune build the view again when it knows them. A pane that follows this one is only for this view.
    let on_scroll = kept.on_scroll.take();
    let viewport = if unread || on_scroll.is_some() {
        viewport.on_scroll_offset_state(move |_: &mut S, at, tx| {
            if !unread || reported == Some((at.viewport, at.max)) { tx.live_only() }
            if let Some(f) = &on_scroll { f(at, tx) }
        })
    } else { viewport };

    let track = scrollbar::<S>(style, &bar, geometry, thumb_shows.then_some(first), &kept, scrolls,
                               ScrollKeys { container: keys.container, content: keys.content, scrollbar: keys.scrollbar });
    // `edges` pad the viewport in from the container's edges; the scrollbar keeps `inset` from them.
    let viewport = if edges == [0.0; 4] { viewport } else {
        let wrap = match axis { Axis::Vertical => col().h_full(), Axis::Horizontal => row().w_full() };
        wrap.grow(1.0).min_w(0.0).min_h(0.0).pl(edges[0]).pt(edges[1]).pr(edges[2]).pb(edges[3]).child(viewport)
    };
    if !can_scroll { return outer.child(viewport); }
    // A scrollbar kept `inset` from the edges takes that much more room next to the content, as
    // Compose measures a padded scrollbar, or lies that far inside the container over it.
    if reserves {
        let track = match axis { Axis::Vertical => track.h_full(), Axis::Horizontal => track.w_full() };
        let track = if inset > 0.0 { col().padding(inset).child(track) } else { track };
        outer.child(viewport).child(track)
    } else {
        let i = Some(inset);
        let track = match (axis, bar_at_start) {
            (Axis::Vertical, false) => track.pin(None, i, i, i),
            (Axis::Horizontal, false) => track.pin(i, None, i, i),
            (Axis::Vertical, true) => track.pin(i, i, None, i),
            (Axis::Horizontal, true) => track.pin(i, i, i, None),
        };
        outer.child(viewport).child(track)
    }
}

/// How long a thumb of `style` stays active after a scroll, and after the pointer leaves its track.
fn lingers(style: &ScrollbarStyle) -> (Duration, Duration) {
    let linger = Duration::from_millis(style.visibility.metrics().linger_duration.max(0) as u64);
    if style.visibility.is_always_visible() { (SCROLL_ENDS, Duration::ZERO) } else { (linger, linger) }
}

/// One scrollbar: its padded track, with the thumb at `first` (start and length along it) unless the thumb fills it.
/// `kept` is what [`Scrolls`] keeps under `keys.container`.
fn scrollbar<S: HasIx>(style: &ScrollbarStyle, bar: &Bar, geometry: Geometry, first: Option<(f32, f32)>, kept: &Kept, scrolls: fn(&S) -> &Scrolls, keys: ScrollKeys) -> El {
    let Geometry { axis, scale, .. } = geometry;
    let i = axis.i();
    // The thumb goes at once too, when it comes to fill its track.
    let mut inner = el().key(keys.scrollbar.as_str()).grow(1.0).child_exit_motion(Anim::INSTANT);
    inner = match axis { Axis::Vertical => inner.w_full().h_full(), Axis::Horizontal => inner.h_full().w_full() };
    // Where the pointer is along the axis and how far it went, in an element's own points from where the content
    // starts: its right end in a right-to-left layout.
    let along = move |d: &rune::Drag, pos: ScrollPos| match axis {
        Axis::Vertical => (d.y, d.dy),
        Axis::Horizontal if pos.direction == rune::Direction::Rtl => (d.w - d.x, -d.dx),
        Axis::Horizontal => (d.x, d.dx),
    };
    if let Some(first) = first {
        // Jewel's `ScrollbarDragNode` and `SliderAdapter.onDragDelta`: the thumb follows the
        // pointer from the press, without slop, and the travel past either end waits until the
        // pointer comes back. `data` holds the travel already applied.
        let (container_key, content_key) = (keys.container.clone(), keys.content.clone());
        let drag = move |st: &mut S, d: &mut rune::Drag, tx: &mut rune::Tx| {
            super::interaction::note_press(st, d.phase);
            tx.instant();
            let kept = scrolls(st).kept(&container_key);
            if d.phase == rune::Phase::Down {
                d.data = 0.0;
                kept.unscrolled.set(0.0);
                // Jewel's `onDragStarted`: the thumb holds the content where it is.
                tx.stop_scroll(content_key.as_str());
                return;
            }
            let Some(mut pos) = kept.pos.get() else { return };
            let travel = along(d, pos).1;
            let delta = (travel - d.data) * scale;
            d.data = travel;
            let (offset, unscrolled) = geometry.drag(geometry.at(pos), delta as f64, kept.unscrolled.get());
            kept.unscrolled.set(unscrolled);
            geometry.scroll_to(tx, &content_key, offset);
            // Rune reports it with the next frame, and another move can come first.
            pos.offset[i] = (offset / scale as f64) as f32;
            kept.pos.set(Some(pos));
        };
        inner = inner.child(thumb(bar, first, axis, &kept.showing).live_offset(&kept.offset).on_drag(drag));
    }
    // Jewel's `TrackPressScroller`: a press on the track before or after the thumb jumps there, or
    // pages toward it, again after 300 ms and then every 60 ms while it is held.
    let (container_key, content_key, behavior) = (keys.container.clone(), keys.content.clone(), style.track_click_behavior);
    let press = move |st: &mut S, d: &mut rune::Drag, tx: &mut rune::Tx| {
        super::interaction::note_press(st, d.phase);
        let Some(pos) = scrolls(st).kept(&container_key).pos.get() else { return };
        let at = geometry.at(pos);
        let (pointer, _) = along(d, pos);
        let toward = geometry.direction(at, pointer);
        match behavior {
            TrackClickBehavior::JumpToSpot => {
                if d.phase == rune::Phase::Down { d.data = toward as f32; }
                if d.phase == rune::Phase::Up || d.data == 0.0 { return; }
                tx.instant();
                geometry.scroll_to(tx, &content_key, geometry.jump(at, pointer));
            }
            TrackClickBehavior::NextPage => {
                let repeat = tx.drag_repeat();
                if d.phase == rune::Phase::Down { d.data = toward as f32; }
                else if !repeat { return; }
                // A page only while the pointer is still on the side the press started on.
                if toward == 0 || toward as f32 != d.data { return; }
                tx.instant();
                geometry.scroll_to(tx, &content_key, geometry.page(at, toward));
                tx.drag_repeat_after(Duration::from_millis(if repeat { 60 } else { 300 }));
            }
        }
    };
    let scrollbar = keys.scrollbar.clone();
    let (showing, at_once, (_, after_hover)) = (kept.showing.clone(), bar.rise == 0.0, lingers(style));
    let inner = super::track_hover::<S>(inner.no_focus_ring(), scrollbar)
        .chain_on_hover_change_any(move |inside, _| showing.hovered(inside, at_once, after_hover));
    let inner = if first.is_some() { inner.on_drag(press) } else { inner };
    let mut track = match axis { Axis::Vertical => col(), Axis::Horizontal => row() }
        .pl(bar.padding[0]).pt(bar.padding[1]).pr(bar.padding[2]).pb(bar.padding[3])
        .a11y_hidden();
    if first.is_some() { track = track.children(kept.track.looks(bar.track, bar.track_change)); }
    let track = track.child(inner);
    // The view decides, as an open popup takes the hover from a track behind it. Setting the values it has changes nothing.
    kept.track.expand(bar.expanded, bar.widths);
    let thickness = kept.track.thickness(bar.widths, bar.expanded).smooth_with(tween(bar.widen));
    match axis { Axis::Vertical => track.live_width(thickness), Axis::Horizontal => track.live_height(thickness) }
}

/// Jewel's `Scrollable2DContainer` with a `Scroll2DState`: `content` scrolls along both axes in a container keyed
/// `keys.container`, with a scrollbar along its end and one along its bottom. Size the returned element with a bounded
/// width and height, as Jewel requires; the content takes its own size, however large. The corner between two
/// scrollbars stays empty. A scroll along either axis makes both thumbs active, as in Jewel, where the axes share one
/// scroll. [`Scrolls::offsets`] reads where the content is.
///
/// A row of a virtual list has no sizes for the container to read while it is built, so it shows no scrollbars there.
#[track_caller]
pub fn two_way_scrollable_container<S: HasIx + HasScrolls>(s: &S, cx: &Cx<S>, scale: f32, keys: TwoWayScrollKeys,
                                              style: &ScrollbarStyle, content: El) -> El {
    let metrics = style.visibility.metrics();
    let size = cx.layout_size(&keys.container).unwrap_or([0.0; 2]);
    let full = cx.layout_size(&keys.content).unwrap_or([0.0; 2]);
    let lane = if style.platform == super::theme::ScrollbarPlatform::MacOs && style.visibility.is_always_visible() { metrics.track_thickness_expanded } else { 0.0 };
    let shows = scrollbars_needed(size, full, lane);
    // What the scrollbar across each axis takes from the viewport, and how much shorter than the container both are to
    // leave the corner between them empty.
    let taken = [if shows[1] { lane } else { 0.0 }, if shows[0] { lane } else { 0.0 }];
    let corner = if shows == [true; 2] { metrics.track_thickness_expanded } else { 0.0 };

    let mut follow = Vec::new();
    let mut tracks = Vec::new();
    for (axis, bar_key) in [(Axis::Vertical, &keys.vertical_scrollbar), (Axis::Horizontal, &keys.horizontal_scrollbar)] {
        let i = axis.i();
        // Each scrollbar keeps its own thumb and drag. The vertical one's are under the container's key, where
        // `Scrolls::offsets` reads the position.
        let kept_key = match axis { Axis::Vertical => &keys.container, Axis::Horizontal => bar_key };
        let kept = s.scrolls().kept(kept_key);
        let bar = Bar::new(style, s.ix().state(bar_key, true).hovered, cx.is_reduced_motion());
        let geometry = Geometry { axis, scale, min_len: bar.min_len, pad: bar.pad_along(axis), track_extra: taken[i] - corner };
        let view = size[i] - taken[i];
        let (offset, max) = (kept.pos.get().map_or(0.0, |at| at.offset[i]), (full[i] - view).max(0.0));
        let track = (view + geometry.track_extra - geometry.pad).max(0.0);
        let length = thumb_span(track, view, view + max, offset, max, bar.min_len, scale).1;
        if shows[i] {
            let first = (length < track - 0.25).then_some((0.0, length));
            let keys = ScrollKeys { container: kept_key.clone(), content: keys.content.clone(), scrollbar: bar_key.clone() };
            let track = scrollbar::<S>(style, &bar, geometry, first, &kept, S::scrolls, keys);
            tracks.push(match axis {
                Axis::Vertical => track.pin(None, Some(0.0), Some(0.0), Some(corner)),
                Axis::Horizontal => track.pin(Some(0.0), None, Some(corner), Some(0.0)),
            });
        }
        follow.push((kept, geometry));
    }

    let (after_scroll, _) = lingers(style);
    // The keyed element is as large as the content, never stretched to the viewport: the lanes depend on its size.
    let viewport = col().grow(1.0).min_w(0.0).min_h(0.0).w_full().scroll_xy().a11y_clip()
        .child(row().items_start().child(col().key(keys.content.as_str()).role("presentation").child(content)))
        .chain_scroll_offset(move |at| {
            for (kept, geometry) in &follow {
                kept.pos.set(Some(at));
                if by_user(at.source) { kept.showing.linger(after_scroll); }
                kept.offset.set(geometry.thumb_offset(at));
            }
        });
    // A scrollbar goes at once, as in the other containers.
    col().key(keys.container.as_str()).min_w(0.0).min_h(0.0).child_exit_motion(Anim::INSTANT)
        .child(col().w_full().grow(1.0).min_w(0.0).min_h(0.0).pr(taken[0]).pb(taken[1]).child(viewport))
        .children(tracks)
}

/// Whether the user's own scroll moved the content.
pub(super) fn by_user(source: ScrollSource) -> bool { matches!(source, ScrollSource::Direct | ScrollSource::Momentum | ScrollSource::EdgeReturn) }

/// Jewel's `chooseLanes`: whether content `full` in size needs a horizontal and a vertical scrollbar in a container of
/// `size`, where each scrollbar takes `lane` from the other axis (none when it lies over the content).
fn scrollbars_needed(size: [f32; 2], full: [f32; 2], lane: f32) -> [bool; 2] {
    let over = |i: usize, taken: f32| full[i] - (size[i] - taken) > 0.25;
    let mut down = over(1, 0.0);
    let across = over(0, if down { lane } else { 0.0 });
    if across && !down { down = over(1, lane); }
    [across, down]
}

/// A scrollbar's geometry in device pixels, as Jewel's `SliderAdapter` measures it, for the thumb
/// drag and the track press.
#[derive(Clone, Copy, Debug)]
struct Geometry { axis: Axis, scale: f32, min_len: f32, pad: f32, track_extra: f32 }

/// A viewport along its axis, in points: its length, its largest offset and its offset.
#[derive(Clone, Copy, Debug)]
struct At { viewport: f32, max: f32, offset: f32 }

impl Geometry {
    /// Where Rune last reported the viewport, along this scrollbar's axis.
    fn at(&self, pos: ScrollPos) -> At {
        let i = self.axis.i();
        At { viewport: pos.viewport[i], max: pos.max[i], offset: pos.offset[i] }
    }
    /// How far the thumb is from where the view lays it out: at the start of its track.
    fn thumb_offset(&self, pos: ScrollPos) -> [f32; 2] {
        let At { viewport, max, offset } = self.at(pos);
        let track = (viewport + self.track_extra - self.pad).max(0.0);
        let start = || thumb_span(track, viewport, viewport + max, offset, max, self.min_len, self.scale).0;
        match self.axis {
            Axis::Vertical => [0.0, start()],
            // Rune lays the thumb out at the right end then, and a live offset is never mirrored.
            Axis::Horizontal if pos.direction == rune::Direction::Rtl => [-thumb_start_from_right(track, viewport, viewport + max, offset, max, self.min_len, self.scale), 0.0],
            Axis::Horizontal => [start(), 0.0],
        }
    }
    /// (track, viewport, max offset, offset) of a viewport at `at`, in pixels.
    fn px(&self, at: At) -> (f64, f64, f64, f64) {
        let r = |v: f32| (v * self.scale).round() as f64;
        (r((at.viewport + self.track_extra - self.pad).max(0.0)), r(at.viewport), r(at.max), r(at.offset))
    }
    /// Jewel's `thumbSize` and `scrollScale`.
    fn thumb(&self, at: At) -> (f64, f64) {
        let (track, viewport, max, _) = self.px(at);
        let content = viewport + max;
        let visible = if content == 0.0 { 1.0 } else { (viewport / content).min(1.0) };
        let thumb = (track * visible).max((self.min_len * self.scale) as f64);
        (thumb, if max == 0.0 { 1.0 } else { (track - thumb) / max })
    }
    /// `SliderAdapter.onDragDelta`: the offset (in pixels, rounded as `ScrollState.scrollTo` takes
    /// it) after the pointer moves `delta` pixels, and the travel left unscrolled.
    fn drag(&self, at: At, delta: f64, unscrolled: f64) -> (f64, f64) {
        let (_, _, max, offset) = self.px(at);
        let (_, ratio) = self.thumb(at);
        let position = ratio * offset;
        let target = (position + delta + unscrolled).clamp(0.0, max * ratio);
        let moved = target - position;
        (((position + moved) / ratio).round(), unscrolled + delta - moved)
    }
    /// `directionOfScrollTowards`: -1 before the thumb, 1 after it, 0 on it, for a pointer
    /// `pointer` points along the padded track.
    fn direction(&self, at: At, pointer: f32) -> i32 {
        let (_, _, _, offset) = self.px(at);
        let (thumb, ratio) = self.thumb(at);
        let first = (ratio * offset).round();
        let last = first + thumb.round() - 1.0;
        let p = (pointer * self.scale) as f64;
        if p < first { -1 } else if p > last { 1 } else { 0 }
    }
    /// `SliderAdapter.scrollOffsetAt`, for `TrackClickBehavior.JumpToSpot`: the pointer's share of the
    /// track, of the content. The track can be shorter than the viewport, and a press at its end
    /// still reaches the end of the content.
    fn jump(&self, at: At, pointer: f32) -> f64 {
        let (track, viewport, max, _) = self.px(at);
        if track <= 0.0 { return 0.0; }
        ((pointer * self.scale) as f64 / track * (viewport + max)).round()
    }
    /// `TrackClickBehavior.NextPage`: a viewport further toward `toward`.
    fn page(&self, at: At, toward: i32) -> f64 {
        let (_, viewport, _, offset) = self.px(at);
        offset + toward as f64 * viewport
    }
    /// Scrolls the viewport around `content` to `offset` pixels, clamped to its ends by Rune.
    fn scroll_to(&self, tx: &mut rune::Tx, content: &str, offset: f64) {
        let pt = (offset.max(0.0) / self.scale as f64) as f32;
        match self.axis { Axis::Vertical => tx.scroll_to_y(content, pt), Axis::Horizontal => tx.scroll_to_x(content, pt) }
    }
}

/// How long after the content last moved a scroll still counts as one in Compose, which waits so long
/// for more of the wheel. Measured with Jewel 0.45 and Compose 1.13.0.
pub(super) const SCROLL_ENDS: Duration = Duration::from_millis(50);

/// The thumb at `span` (start and length along the track, in points): two thumbs in one place, the
/// active over the resting, and `showing` fades between them without building the view again.
fn thumb(bar: &Bar, (start, length): (f32, f32), axis: Axis, showing: &Showing) -> El {
    let at = match axis {
        Axis::Vertical => el().absolute(0.0, start).w_full().h(length),
        Axis::Horizontal => el().absolute(start, 0.0).h_full().w(length),
    };
    let radius = bar.corner.resolve(bar.thumb_thickness, length);
    let over = |seconds: f32| if seconds > 0.0 { Spring::new(seconds, 0.0) } else { Spring::NONE };
    let fade = |live: &Live<f32>| live.smooth(over(bar.rise)).rest(over(bar.fade));
    // It has its new length at once when the content grows, as in Jewel.
    at.motion(Spring::NONE)
        .child(thumb_box(radius, bar.resting).live_opacity(fade(&showing.resting)))
        .child(thumb_box(radius, bar.colors).live_opacity(fade(&showing.active)))
}

/// A rounded box in the thumb's background, inside a 1 pt border when the border colour differs,
/// as Jewel's `drawThumb`. It is as large as the element it is in, whose thickness the track's expansion changes.
fn thumb_box(radius: f32, (background, border): (Color, Color)) -> El {
    let fill = |inset: f32| el().pin(Some(inset), Some(inset), Some(inset), Some(inset)).motion(Spring::NONE);
    let t = fill(0.0).radius(radius);
    if differ(background, border) {
        // The background inset by the border, so a translucent border does not draw over it.
        t.border(1.0, border).child(fill(1.0).radius((radius - 2.0).max(0.0)).fill(background))
    } else {
        t.fill(background)
    }
}

/// Jewel compares a thumb's two colours as ARGB ints: two clear colours of different hues differ.
pub(super) fn differ(background: Color, border: Color) -> bool { background.hex() != border.hex() }

/// Jewel's `SliderAdapter` and `thumbPixelRange`: the thumb's start and length along a track
/// `track` points long, for a viewport `viewport` long over content `content` long scrolled to
/// `offset` of `max`, in points rounded to device pixels at `scale`.
pub fn thumb_span(track: f32, viewport: f32, content: f32, offset: f32, max: f32, min_len: f32, scale: f32) -> (f32, f32) {
    let (_, thumb, from_start) = thumb_px(track, viewport, content, offset, max, min_len, scale);
    (from_start.round() as f32 / scale, thumb.round() as f32 / scale)
}

/// How far the thumb's end is from the right end of its track where the content starts there. Jewel rounds the thumb's
/// left end, so this can be a pixel from the start that [`thumb_span`] gives.
fn thumb_start_from_right(track: f32, viewport: f32, content: f32, offset: f32, max: f32, min_len: f32, scale: f32) -> f32 {
    let (track, thumb, from_start) = thumb_px(track, viewport, content, offset, max, min_len, scale);
    (track - (track - thumb - from_start).round() - thumb.round()) as f32 / scale
}

/// The track, the thumb's length and how far it is from where the content starts, in pixels that aren't rounded.
fn thumb_px(track: f32, viewport: f32, content: f32, offset: f32, max: f32, min_len: f32, scale: f32) -> (f64, f64, f64) {
    // Jewel measures in whole pixels.
    let track_px = (track * scale).round() as f64;
    let visible = if content <= 0.0 { 1.0 } else { (viewport as f64 / content as f64).min(1.0) };
    let thumb = (track_px * visible).max((min_len * scale) as f64);
    let extra = (max * scale).round() as f64;
    let ratio = if extra == 0.0 { 1.0 } else { (track_px - thumb) / extra };
    (track_px, thumb, ratio * (offset * scale).round() as f64)
}

/// What a scrollbar draws in its current state: Jewel's `BaseScrollbar`.
#[derive(Clone, Copy, Debug)]
struct Bar {
    /// Whether the pointer is over the track, and the track's collapsed and expanded thickness.
    expanded: bool,
    widths: [f32; 2],
    /// How long the track takes from one to the other, in milliseconds.
    widen: i32,
    thumb_thickness: f32,
    /// Start, top, end, bottom.
    padding: [f32; 4],
    /// The thumb's background and border while it is active: its container scrolls, or the pointer is over it.
    colors: (Color, Color),
    /// Its background and border otherwise.
    resting: (Color, Color),
    /// How long the thumb takes to become active and to go back, in seconds.
    rise: f32,
    fade: f32,
    /// The track's colour, before the pointer comes over it and after. Only a hovered track draws.
    track: [Option<Color>; 2],
    /// How long the track takes from one to the other, in milliseconds.
    track_change: i32,
    corner: super::theme::CornerSize,
    min_len: f32,
}

impl Bar {
    /// With `still`, for reduced motion, its colours change at once.
    fn new(style: &ScrollbarStyle, hovered: bool, still: bool) -> Bar {
        let c = &style.colors;
        let v = style.visibility.metrics();
        let seconds = |ms: i32| if still { 0.0 } else { ms as f32 / 1000.0 };
        let (colors, resting, rise, fade) = match &style.visibility {
            Visibility::AlwaysVisible(a) => {
                let change = seconds(a.thumb_color_animation_duration);
                ((c.thumb_opaque_background_hovered, c.thumb_opaque_border_hovered), (c.thumb_opaque_background, c.thumb_opaque_border), change, change)
            }
            Visibility::WhenScrolling(w) => ((c.thumb_background_active, c.thumb_border_active), (c.thumb_background, c.thumb_border), 0.0, seconds(w.thumb_color_animation_duration)),
        };
        let has_border = differ(colors.0, colors.1);
        let pad = if hovered && v.track_padding_expanded != v.track_padding { &v.track_padding_expanded } else if has_border { &v.track_padding_with_border } else { &v.track_padding };
        let thickness = if hovered { v.track_thickness_expanded } else { v.track_thickness };
        let (track, track_change, widen) = match &style.visibility {
            Visibility::AlwaysVisible(a) => ([c.track_opaque_background, c.track_opaque_background_hovered], a.track_color_animation_duration, a.expand_animation_duration),
            Visibility::WhenScrolling(w) => ([c.track_background, c.track_background_expanded], w.track_color_animation_duration, w.expand_animation_duration),
        };
        Bar {
            expanded: hovered,
            widths: [v.track_thickness, v.track_thickness_expanded],
            widen: if still { 0 } else { widen },
            thumb_thickness: (thickness - pad.start - pad.end).max(0.0),
            padding: [pad.start, pad.top, pad.end, pad.bottom],
            colors,
            resting,
            rise,
            fade,
            track: track.map(|colour| hovered.then_some(colour)),
            track_change: if still { 0 } else { track_change },
            corner: style.metrics.thumb_corner_size,
            min_len: style.metrics.min_thumb_length,
        }
    }
    /// The padding along the track at both ends.
    fn pad_along(&self, axis: Axis) -> f32 {
        match axis { Axis::Vertical => self.padding[1] + self.padding[3], Axis::Horizontal => self.padding[0] + self.padding[2] }
    }
}

/// What a container keeps between views: the last offset Rune reported, the thumb's offset from
/// the start of the track, a thumb drag's travel past either end (Jewel's
/// `unscrolledDragDistance`), in pixels, whether the thumb is active, and for a tab strip
/// the tab it last scrolled into view, with where that tab was in its row.
#[derive(Clone)]
struct Kept {
    pos: Rc<Cell<Option<ScrollPos>>>, offset: Live<[f32; 2]>, unscrolled: Rc<Cell<f64>>, showing: Rc<Showing>, track: Rc<Expansion>, revealed: Rc<RefCell<Option<Revealed>>>,
    on_scroll: Rc<RefCell<Option<OnScroll>>>, synced: Rc<Synced>,
}
/// What another pane does when this one scrolls ([`sync_markdown_scrolling`](super::sync_markdown_scrolling)).
pub(crate) type OnScroll = Rc<dyn Fn(ScrollPos, &mut rune::Tx)>;
/// A tab strip's last revealed tab: its key, and its start and width in the strip's row then.
type Revealed = (UiKey, (f32, f32));

/// Whether the thumb is active: the opacity of the active thumb and of the resting one. For a when-scrolling
/// one, it is Jewel's `showScrollbar`.
pub(super) struct Showing {
    pub(super) active: Live<f32>,
    pub(super) resting: Live<f32>,
    /// The pointer is over the padded track, which keeps the thumb active.
    hovered: Cell<bool>,
}
impl Default for Showing {
    fn default() -> Self {
        Showing { active: Live::new(0.0), resting: Live::new(1.0), hovered: Cell::new(false) }
    }
}
impl Showing {
    pub(super) fn is_hovered(&self) -> bool { self.hovered.get() }
    /// Makes the thumb active for `linger`, unless the pointer keeps it so.
    pub(super) fn linger(&self, linger: Duration) {
        if self.hovered.get() { return; }
        self.active.pulse(1.0, 0.0, linger);
        self.resting.pulse(0.0, 1.0, linger);
    }
    /// `at_once` is for a thumb that takes no time to become active: a value that goes down takes the time of the way back.
    pub(super) fn hovered(&self, inside: bool, at_once: bool, linger: Duration) {
        self.hovered.set(inside);
        if !inside { return self.linger(linger); }
        let to = |live: &Live<f32>, value: f32| if at_once { live.snap(value) } else { live.set(value) };
        to(&self.active, 1.0);
        to(&self.resting, 0.0);
    }
}

/// How a track expands while the pointer is over it: the opacity of a layer in its resting colour and of one in its
/// expanded colour, and its thickness, with the collapsed and the expanded one it was made for.
pub(super) struct Expansion { resting: Live<f32>, expanded: Live<f32>, thickness: RefCell<Option<([f32; 2], Live<f32>)>> }
impl Default for Expansion {
    fn default() -> Self { Expansion { resting: Live::new(1.0), expanded: Live::new(0.0), thickness: RefCell::default() } }
}
impl Expansion {
    pub(super) fn expand(&self, expanded: bool, widths: [f32; 2]) {
        self.expanded.set(if expanded { 1.0 } else { 0.0 });
        self.resting.set(if expanded { 0.0 } else { 1.0 });
        self.thickness(widths, expanded).set(widths[expanded as usize]);
    }
    pub(super) fn thickness(&self, widths: [f32; 2], expanded: bool) -> Live<f32> {
        let mut kept = self.thickness.borrow_mut();
        match &*kept {
            Some((made_for, live)) if *made_for == widths => live.clone(),
            _ => kept.insert((widths, Live::new(widths[expanded as usize]))).1.clone(),
        }
    }
    /// The layers, in the resting colour and the expanded one, over the element they are in. They are there without
    /// colours too, so that a fade goes on from where it is when the pointer comes back before its end.
    pub(super) fn looks(&self, colours: [Option<Color>; 2], ms: i32) -> [El; 2] {
        let i = Some(0.0);
        let layer = |shows: &Live<f32>, colour: Option<Color>| {
            let layer = el().pin(i, i, i, i).inert().motion(Spring::NONE).live_opacity(shows.smooth_with(tween(ms)));
            match colour { Some(colour) => layer.fill(colour), None => layer }
        };
        [layer(&self.resting, colours[0]), layer(&self.expanded, colours[1])]
    }
}

/// What an app's scrollable containers keep between views, by container key. Rune reports scroll
/// offsets to a callback that may not change the app's state, so this holds them on the side; put
/// one in the app's state and return it from [`HasScrolls::scrolls`].
#[derive(Default)]
pub struct Scrolls(RefCell<HashMap<UiKey, Kept>>, pub(super) super::scroll_indicator::Indicators);
impl Scrolls {
    fn kept(&self, key: &UiKey) -> Kept {
        if let Some(k) = self.0.borrow().get(key) { return k.clone() }
        self.0.borrow_mut().entry(key.clone()).or_insert_with(|| Kept { pos: Default::default(), offset: Live::new([0.0; 2]), unscrolled: Default::default(), showing: Default::default(), track: Default::default(), revealed: Default::default(), on_scroll: Default::default(), synced: Default::default() }).clone()
    }
    /// The scroll offset in points of the container keyed `container`, along its axis, as Rune
    /// last reported it: 0 before it scrolls.
    pub fn offset(&self, container: impl Into<UiKey>) -> f32 {
        self.kept(&container.into()).pos.get().map(|at| at.offset[0].max(at.offset[1])).unwrap_or(0.0)
    }
    /// The scroll offset in points of the [`two_way_scrollable_container`] keyed `container`, across and down, as Rune
    /// last reported it: 0 before it scrolls.
    pub fn offsets(&self, container: impl Into<UiKey>) -> [f32; 2] {
        self.kept(&container.into()).pos.get().map_or([0.0; 2], |at| at.offset)
    }
    /// Calls `f` when the container keyed `container` scrolls, if the view builds it after this.
    pub(crate) fn follow(&self, container: &UiKey, f: OnScroll) { *self.kept(container).on_scroll.borrow_mut() = Some(f) }
    /// Where the container keyed `container` is scrolled to, also after this view.
    pub(crate) fn position(&self, container: &UiKey) -> Rc<Cell<Option<ScrollPos>>> { self.kept(container).pos }
    pub(crate) fn synced(&self, container: &UiKey) -> Rc<Synced> { self.kept(container).synced }
    /// The tab the tab strip scrolling in `container` last scrolled into view, by key, with its
    /// start and width in the strip's row then.
    pub(crate) fn revealed(&self, container: &UiKey) -> Option<Revealed> { self.kept(container).revealed.borrow().clone() }
    pub(crate) fn set_revealed(&self, container: &UiKey, tab: UiKey, span: (f32, f32)) {
        *self.kept(container).revealed.borrow_mut() = Some((tab, span))
    }
}

/// The [`Scrolls`] of the popups that scroll their content themselves.
#[derive(Clone, Default)]
pub(super) struct PopupScrolls(Rc<Scrolls>);
impl std::ops::Deref for PopupScrolls { type Target = Scrolls; fn deref(&self) -> &Scrolls { &self.0 } }
impl std::fmt::Debug for PopupScrolls {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result { f.write_str("PopupScrolls") }
}

/// An app state with [`Scrolls`] for its scrollable containers.
pub trait HasScrolls { fn scrolls(&self) -> &Scrolls; }

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_thumb_is_as_long_as_the_visible_part() {
        // A 116 pt track over 120 pt of a 240 pt column: half the track, at the start.
        assert_eq!(thumb_span(116.0, 120.0, 240.0, 0.0, 120.0, 24.0, 2.0), (0.0, 58.0));
        // Scrolled 30 pt of 120: a quarter of the 58 pt the thumb can travel, to the device pixel.
        assert_eq!(thumb_span(116.0, 120.0, 240.0, 30.0, 120.0, 24.0, 2.0), (14.5, 58.0));
    }

    /// A 120 pt viewport over 240 pt of content at 2x, with 2 pt of padding at each end.
    fn at(offset: f32) -> (Geometry, At) {
        (Geometry { axis: Axis::Vertical, scale: 2.0, min_len: 24.0, pad: 4.0, track_extra: 0.0 }, At { viewport: 120.0, max: 120.0, offset })
    }

    #[test]
    fn a_thumb_drag_moves_the_content_by_its_ratio_and_keeps_the_travel_past_an_end() {
        // A 232 px track and a 116 px thumb over 240 px of scroll: 1 px of thumb is 2.07 px of content.
        let (g, a) = at(12.0);
        assert_eq!(g.drag(a, 40.0, 0.0), (107.0, 0.0));
        // From 200 px the thumb has 19.3 px to go: the content stops at 240 px, and 80.7 px of the
        // 100 px of travel waits until the pointer comes back.
        let (o, left) = g.drag(at(100.0).1, 100.0, 0.0);
        assert_eq!(o, 240.0);
        assert!((left - 80.67).abs() < 0.01, "{left}");
    }

    #[test]
    fn a_track_press_finds_the_thumb_and_jumps_or_pages() {
        let (g, a) = at(0.0);
        // The thumb covers pixels 0 to 115 of the padded track.
        assert_eq!((g.direction(a, 10.0), g.direction(a, 57.0), g.direction(a, 58.0)), (0, 0, 1));
        // A jump takes the pointer's share of the 232 px track, of the 480 px content: 96 pt is
        // 397 px, and the end of the track is the end of the content.
        assert_eq!(g.jump(a, 96.0), 397.0);
        assert_eq!(g.jump(a, 116.0), 480.0);
        assert_eq!((g.page(a, 1), g.page(at(120.0).1, -1)), (240.0, 0.0));
    }

    #[derive(Default)]
    struct Held { ix: super::super::Ix, scrolls: Scrolls }
    impl HasIx for Held {
        fn ix(&self) -> &super::super::Ix { &self.ix }
        fn ix_mut(&mut self) -> &mut super::super::Ix { &mut self.ix }
    }
    impl HasScrolls for Held { fn scrolls(&self) -> &Scrolls { &self.scrolls } }

    /// A 120 pt viewport over ten pages, whose track pages on a press.
    fn held_view(s: &Held, cx: &mut Cx<Held>) -> El {
        use super::super::{UiKey, theme::{ScrollbarPlatform, TrackClickBehavior, VisibilityKind}};
        const KEYS: ScrollKeys = ScrollKeys { container: UiKey::lit("held"), content: UiKey::lit("held_content"), scrollbar: UiKey::lit("held_bar") };
        let t = Theme::light();
        let style = t.scrollbar.style(ScrollbarPlatform::MacOs, VisibilityKind::AlwaysVisible, TrackClickBehavior::NextPage);
        col().child(vertically_scrollable_container(s, cx, &t, 2.0, KEYS, &style, el().w(80.0).h(1200.0)).w(120.0).h(120.0))
    }

    /// A screen reader gets every button of a container, also those scrolled out of view. Rune's filter, which the platforms
    /// apply to its tree, drops them, all but the first, without `El::a11y_clip` on the viewport (#255).
    #[test]
    fn a_screen_reader_reaches_what_a_container_scrolled_out() {
        use super::super::{UiKey, theme::{ScrollbarPlatform, TrackClickBehavior, VisibilityKind}};
        use rune::rune_a11y::{A11yTree, FilterResult, NodeRef, Role, common_filter};
        fn view(s: &Held, cx: &mut Cx<Held>) -> El {
            const DOWN: ScrollKeys = ScrollKeys { container: UiKey::lit("down"), content: UiKey::lit("down_content"), scrollbar: UiKey::lit("down_bar") };
            const ACROSS: ScrollKeys = ScrollKeys { container: UiKey::lit("across"), content: UiKey::lit("across_content"), scrollbar: UiKey::lit("across_bar") };
            const BOTH: TwoWayScrollKeys = TwoWayScrollKeys { container: UiKey::lit("both"), content: UiKey::lit("both_content"), vertical_scrollbar: UiKey::lit("both_down"), horizontal_scrollbar: UiKey::lit("both_across") };
            const LIST: ScrollKeys = ScrollKeys { container: UiKey::lit("list"), content: UiKey::lit("list_content"), scrollbar: UiKey::lit("list_bar") };
            let t = Theme::light();
            let style = t.scrollbar.style(ScrollbarPlatform::MacOs, VisibilityKind::AlwaysVisible, TrackClickBehavior::NextPage);
            let buttons = |of: &str| (1..=8).map(|i| el().size(50.0, 50.0).role("button").label(format!("{of} {i}"))).collect::<Vec<_>>();
            row()
                .child(vertically_scrollable_container(s, cx, &t, 2.0, DOWN, &style, col().children(buttons("down"))).w(100.0).h(100.0))
                .child(horizontally_scrollable_container(s, cx, &t, 2.0, ACROSS, &style, row().children(buttons("across"))).w(100.0).h(100.0))
                .child(two_way_scrollable_container(s, cx, 2.0, BOTH, &style, col().children(buttons("both"))).w(100.0).h(100.0))
                .child(super::super::scroll_indicator(s, cx, 2.0, LIST, &style, Default::default(), col().scroll(ScrollSpec::default()), col().children(buttons("list"))).w(100.0).h(100.0))
        }
        fn buttons(n: &NodeRef, out: &mut Vec<String>) {
            if n.role() == Role::Button && common_filter(n) == FilterResult::Include { out.extend(n.label()); }
            for c in n.filtered_children(&common_filter) { buttons(&c, out); }
        }
        let mut rt = super::super::fonts::runtime(Held::default(), view, (400.0, 100.0), rune::Env::new(false, 2.0));
        for _ in 0..5 { rt.frame(0.1); }
        let tree = A11yTree::new(rt.accessibility_tree(), true);
        let mut seen = vec![];
        buttons(&tree.root(), &mut seen);
        let all: Vec<_> = ["down", "across", "both", "list"].iter().flat_map(|of| (1..=8).map(move |i| format!("{of} {i}"))).collect();
        assert_eq!(seen, all);
    }

    /// Jewel's `TrackPressScroller` pages at the press, again after 300 ms, then every 60 ms while
    /// the track is held, and stops at the release.
    #[test]
    fn a_held_track_pages_again_after_300_ms_and_then_every_60_ms() {
        let mut rt = super::super::fonts::runtime(Held::default(), held_view, (200.0, 160.0), rune::Env::new(false, 2.0));
        for _ in 0..10 { rt.frame(0.01); }
        let bar = rt.elements().into_iter().find(|e| e.key.as_deref() == Some("held_bar")).expect("the content scrolls").rect;
        let (x, y) = (bar[0] + bar[2] / 2.0, bar[1] + bar[3] - 2.0);
        rt.pointer_move(x, y);
        rt.pointer_down(x, y);
        // 10 ms frames for half a second: the time of each page, and the offset it scrolls to.
        let (mut pages, mut last) = (Vec::new(), 0.0);
        for ms in (0..500).step_by(10) {
            rt.frame(0.01);
            let offset = rt.state.scrolls.offset("held");
            if offset != last { pages.push((ms, offset)); last = offset; }
        }
        assert_eq!(pages.iter().map(|p| p.1).collect::<Vec<_>>(), [120.0, 240.0, 360.0, 480.0, 600.0], "{pages:?}");
        assert_eq!(pages.windows(2).map(|w| w[1].0 - w[0].0).collect::<Vec<_>>(), [300, 60, 60, 60], "{pages:?}");
        rt.pointer_up(x, y);
        for _ in 0..50 { rt.frame(0.01); }
        assert_eq!(rt.state.scrolls.offset("held"), 600.0, "the release ends the paging");
    }

    /// A 120 pt viewport over ten pages, or over none while `fits`, with the when-scrolling bar of
    /// macOS, or of Windows and Linux while `windows`, or an always visible one while `always`. While `low`, the
    /// viewport is 28 pt high, so the shortest thumb there is fills its track.
    #[derive(Default)]
    struct Overlay { held: Held, fits: bool, windows: bool, always: bool, low: bool }
    impl HasIx for Overlay {
        fn ix(&self) -> &super::super::Ix { &self.held.ix }
        fn ix_mut(&mut self) -> &mut super::super::Ix { &mut self.held.ix }
    }
    impl HasScrolls for Overlay { fn scrolls(&self) -> &Scrolls { &self.held.scrolls } }
    fn overlay() -> rune::Runtime<Overlay> {
        fn view(s: &Overlay, cx: &mut Cx<Overlay>) -> El {
            use super::super::theme::{ScrollbarPlatform, VisibilityKind};
            const KEYS: ScrollKeys = ScrollKeys { container: UiKey::lit("over"), content: UiKey::lit("over_content"), scrollbar: UiKey::lit("over_bar") };
            let t = Theme::light();
            let style = t.scrollbar.style(if s.windows { ScrollbarPlatform::WindowsAndLinux } else { ScrollbarPlatform::MacOs }, if s.always { VisibilityKind::AlwaysVisible } else { VisibilityKind::WhenScrolling }, TrackClickBehavior::JumpToSpot);
            let content = el().w(80.0).h(if s.fits { 60.0 } else { 1200.0 });
            col().child(vertically_scrollable_container(s, cx, &t, 2.0, KEYS, &style, content).w(120.0).h(if s.low { 28.0 } else { 120.0 }))
        }
        let mut rt = super::super::fonts::runtime(Overlay::default(), view, (200.0, 160.0), rune::Env::new(false, 2.0));
        run(&mut rt, 100);
        rt
    }
    fn run(rt: &mut rune::Runtime<Overlay>, ms: u32) { for _ in 0..ms / 10 { rt.frame(0.01); } }
    /// How much of a thumb filled with `fill` shows, 0 to 1.
    fn drawn(rt: &rune::Runtime<Overlay>, fill: Color) -> f32 {
        rt.elements().iter().filter(|e| e.fill == fill).map(|e| e.opacity).fold(0.0, f32::max)
    }
    /// How much of macOS's thumb shows in its active look.
    fn shown(rt: &rune::Runtime<Overlay>) -> f32 { drawn(rt, Theme::light().scrollbar.mac_os.colors.thumb_background_active) }

    /// Jewel's `showScrollbar` in macOS's when-scrolling style: a scroll shows the thumb at once,
    /// it stays for the 700 ms the style lingers, and then it goes. A view built again in between,
    /// as any change in the app builds one, leaves it as it is.
    #[test]
    fn a_when_scrolling_thumb_shows_for_the_linger_time_after_a_scroll() {
        let mut rt = overlay();
        assert_eq!(shown(&rt), 0.0, "the thumb is clear at rest");
        rt.wheel(40.0, 40.0, -10.0);
        run(&mut rt, 300);
        assert!(rt.state.held.scrolls.offset("over") > 0.0, "the wheel scrolls");
        assert_eq!(shown(&rt), 1.0, "the thumb shows 300 ms after the scroll began");
        rt.update(|_, tx| tx.instant());
        run(&mut rt, 300);
        assert_eq!(shown(&rt), 1.0, "and 600 ms after");
        let mut fading = 0;
        for _ in 0..80 {
            rt.frame(0.01);
            fading += usize::from((0.1..0.9).contains(&shown(&rt)));
        }
        assert!(fading > 5, "it fades out, in {fading} frames");
        assert_eq!(shown(&rt), 0.0, "and has gone 1,400 ms after");
    }

    /// Content that fits takes the thumb away at once, also while it shows after a scroll. When the content grows again
    /// soon after, the next scroll shows it.
    #[test]
    fn a_when_scrolling_thumb_goes_at_once_when_the_content_fits() {
        let mut rt = overlay();
        rt.wheel(40.0, 40.0, -10.0);
        run(&mut rt, 300);
        assert_eq!(shown(&rt), 1.0, "after a scroll");
        rt.update(|s, _| s.fits = true);
        rt.frame(0.01);
        assert_eq!(shown(&rt), 0.0, "the content fits");
        rt.update(|s, _| s.fits = false);
        rt.frame(0.01);
        rt.wheel(40.0, 40.0, -10.0);
        run(&mut rt, 500);
        assert!(shown(&rt) > 0.95, "after another scroll");
    }

    /// A thumb of Windows and Linux shows at rest too. Its resting look goes in the frame its active
    /// one comes, as in Jewel, where one thumb changes colour: both at once would draw it darker.
    #[test]
    fn a_thumb_never_draws_its_resting_look_with_its_active_one() {
        let mut rt = overlay();
        rt.update(|s, tx| { s.windows = true; tx.instant() });
        run(&mut rt, 100);
        let c = Theme::light().scrollbar.windows_and_linux.colors;
        let looks = |rt: &rune::Runtime<Overlay>| (drawn(rt, c.thumb_background), drawn(rt, c.thumb_background_active));
        assert_eq!(looks(&rt), (1.0, 0.0), "at rest");
        rt.pointer_move(115.0, 60.0);
        run(&mut rt, 20);
        assert_eq!(looks(&rt), (0.0, 1.0), "under the pointer");
        rt.pointer_move(180.0, 150.0);
        run(&mut rt, 150);
        assert_eq!(looks(&rt), (0.0, 1.0), "while it lingers");
        run(&mut rt, 1000);
        assert_eq!(looks(&rt), (1.0, 0.0), "after");
    }

    /// Jewel's `trackBackground`: a hovered track goes from its resting colour to its expanded one in the style's time,
    /// 330 ms on Windows and Linux. The pointer leaves, and the track goes at once. Its colour takes the time back, so a
    /// pointer that returns soon finds it on its way. With reduced motion the track has its colour at once.
    #[test]
    fn a_tracks_colour_fades_in_and_goes_on_from_where_it_is() {
        let mut rt = overlay();
        rt.update(|s, tx| { s.windows = true; tx.instant() });
        run(&mut rt, 100);
        let c = Theme::light().scrollbar.windows_and_linux.colors;
        let looks = |rt: &rune::Runtime<Overlay>| (drawn(rt, c.track_background), drawn(rt, c.track_background_expanded));
        let near = |(resting, expanded): (f32, f32), at: f32| (resting - (1.0 - at)).abs() < 0.07 && (expanded - at).abs() < 0.07;
        assert_eq!(looks(&rt), (0.0, 0.0), "at rest there is no track");
        rt.pointer_move(115.0, 60.0);
        run(&mut rt, 160);
        assert!(near(looks(&rt), 160.0 / 330.0), "half way: {:?}", looks(&rt));
        run(&mut rt, 300);
        assert_eq!(looks(&rt), (0.0, 1.0), "after");
        rt.pointer_move(20.0, 60.0);
        rt.frame(0.01);
        assert_eq!(looks(&rt), (0.0, 0.0), "the pointer left");
        run(&mut rt, 150);
        rt.pointer_move(115.0, 60.0);
        run(&mut rt, 20);
        let back = looks(&rt).1;
        assert!((0.4..0.7).contains(&back), "the pointer is back: {back}");
        rt.set_system_reduced_motion(true);
        rt.pointer_move(20.0, 60.0);
        run(&mut rt, 20);
        rt.pointer_move(115.0, 60.0);
        run(&mut rt, 20);
        assert_eq!(looks(&rt), (0.0, 1.0), "with reduced motion");
    }

    /// Measured in Jewel: macOS's track widens from 11 to 14 pt in 125 ms, and the thumb with it.
    #[test]
    fn a_track_widens_over_time_with_its_thumb() {
        let mut rt = overlay();
        let c = Theme::light().scrollbar.mac_os.colors;
        let width = |rt: &rune::Runtime<Overlay>, fill: Color| rt.elements().iter().find(|e| e.fill == fill).map(|e| e.rect[2]);
        rt.pointer_move(115.0, 60.0);
        run(&mut rt, 60);
        let (track, thumb) = (width(&rt, c.track_background_expanded).unwrap(), width(&rt, c.thumb_background_active).unwrap());
        assert!((12.0..13.0).contains(&track), "{track}");
        assert!((track - thumb - 4.0).abs() < 0.6, "2 pt of padding on each side: {track} and {thumb}");
        run(&mut rt, 200);
        assert_eq!((width(&rt, c.track_background_expanded), width(&rt, c.thumb_background_active)), (Some(14.0), Some(10.0)));
    }

    /// The content comes to fit while the pointer is on the track, which takes the scrollbar away,
    /// and overflows again once the pointer is elsewhere.
    #[test]
    fn a_thumb_whose_scrollbar_went_under_the_pointer_comes_back_clear() {
        let mut rt = overlay();
        rt.pointer_move(115.0, 60.0);
        run(&mut rt, 100);
        assert_eq!(shown(&rt), 1.0, "the pointer on the track shows the thumb");
        rt.update(|s, tx| { s.fits = true; tx.instant() });
        run(&mut rt, 100);
        rt.pointer_move(180.0, 150.0);
        run(&mut rt, 100);
        rt.update(|s, tx| { s.fits = false; tx.instant() });
        run(&mut rt, 1600);
        assert_eq!(shown(&rt), 0.0);
    }

    /// The drag begins while the thumb still lingers from a scroll, whose end must not hide it.
    #[test]
    fn a_dragged_thumb_shows_while_the_pointer_is_away_from_the_track() {
        let mut rt = overlay();
        rt.wheel(40.0, 40.0, -10.0);
        run(&mut rt, 300);
        rt.pointer_move(115.0, 10.0);
        rt.pointer_down(115.0, 10.0);
        rt.pointer_move(20.0, 40.0);
        run(&mut rt, 2000);
        assert_eq!(shown(&rt), 1.0, "held still for 2 s");
        rt.pointer_up(20.0, 40.0);
        run(&mut rt, 300);
        assert_eq!(shown(&rt), 1.0, "it lingers after the release");
        run(&mut rt, 1600);
        assert_eq!(shown(&rt), 0.0);
    }

    /// Measured in Jewel: such a scrollbar draws nothing and takes no press, also under the pointer.
    #[test]
    fn a_track_that_its_thumb_fills_draws_nothing_under_the_pointer() {
        let mut rt = overlay();
        let tint = Theme::light().scrollbar.mac_os.colors.track_background_expanded;
        rt.pointer_move(115.0, 14.0);
        run(&mut rt, 200);
        assert_eq!(drawn(&rt, tint), 1.0, "a thumb with room to move has a track");
        rt.update(|s, tx| { s.low = true; tx.instant() });
        run(&mut rt, 100);
        assert_eq!(drawn(&rt, tint), 0.0);
    }

    /// Measured in Jewel, where a press on the thumb leaves the content where it is.
    #[test]
    fn a_press_on_the_thumb_stops_a_scroll_that_still_runs() {
        let mut rt = overlay();
        rt.update(|_, tx| tx.scroll_to_with("over_content", 0.0, 1080.0, Spring::new(2.0, 0.0)));
        run(&mut rt, 100);
        let offset = |rt: &rune::Runtime<Overlay>| rt.state.held.scrolls.offset("over");
        let before = offset(&rt);
        rt.pointer_move(115.0, 85.0);
        rt.pointer_down(115.0, 85.0);
        run(&mut rt, 500);
        assert!(before > 0.0 && offset(&rt) - before < 3.0, "from {before} to {}", offset(&rt));
        rt.pointer_up(115.0, 85.0);
        run(&mut rt, 500);
        assert!(offset(&rt) - before < 3.0, "nor does it go on after the release: {}", offset(&rt));
    }

    /// Jewel applies every move of a drag, however many come before the next frame.
    #[test]
    fn moves_of_a_thumb_drag_in_one_frame_add_up() {
        let dragged = |frames: bool| {
            let mut rt = overlay();
            rt.pointer_move(115.0, 10.0);
            rt.pointer_down(115.0, 10.0);
            for y in [14.0, 18.0, 22.0] {
                rt.pointer_move(115.0, y);
                if frames { run(&mut rt, 10); }
            }
            rt.pointer_up(115.0, 22.0);
            run(&mut rt, 50);
            rt.state.held.scrolls.offset("over")
        };
        assert!(dragged(true) > 100.0);
        assert_eq!(dragged(false), dragged(true));
    }

    /// Measured in Jewel at 2x: a 100 pt viewport over 400 pt starts at the right, a drag to the left goes on, and
    /// a press near the left end goes to the end of the content.
    #[test]
    fn a_horizontal_scrollbar_starts_at_the_right_in_a_right_to_left_layout() {
        fn view(s: &Held, cx: &mut Cx<Held>) -> El {
            use super::super::theme::{ScrollbarPlatform, VisibilityKind};
            const KEYS: ScrollKeys = ScrollKeys { container: UiKey::lit("rtl"), content: UiKey::lit("rtl_content"), scrollbar: UiKey::lit("rtl_bar") };
            let t = Theme::light();
            let style = t.scrollbar.style(ScrollbarPlatform::MacOs, VisibilityKind::AlwaysVisible, TrackClickBehavior::JumpToSpot);
            col().w(100.0).items_start().dir(rune::Direction::Rtl).child(horizontally_scrollable_container(s, cx, &t, 2.0, KEYS, &style, el().w(400.0).h(10.0)).w(100.0).h(40.0))
        }
        let mut rt = super::super::fonts::runtime(Held::default(), view, (200.0, 160.0), rune::Env::new(false, 2.0));
        let step = |rt: &mut rune::Runtime<Held>| for _ in 0..50 { rt.frame(0.01) ; };
        let thumb = |rt: &rune::Runtime<Held>| {
            let fill = Theme::light().scrollbar.mac_os.colors;
            let e = rt.elements().into_iter().find(|e| e.fill == fill.thumb_opaque_background || e.fill == fill.thumb_opaque_background_hovered).expect("a thumb");
            [e.rect[0], e.rect[0] + e.rect[2]]
        };
        step(&mut rt);
        assert_eq!(thumb(&rt), [174.0, 198.0]);
        rt.pointer_move(190.0, 33.0); rt.pointer_down(190.0, 33.0); rt.pointer_move(180.0, 33.0); rt.pointer_up(180.0, 33.0); step(&mut rt);
        assert_eq!((thumb(&rt), rt.state.scrolls.offset("rtl")), ([164.0, 188.0], 41.5));
        rt.pointer_move(115.0, 33.0); rt.pointer_down(115.0, 33.0); rt.pointer_up(115.0, 33.0); step(&mut rt);
        assert_eq!((thumb(&rt), rt.state.scrolls.offset("rtl")), ([102.0, 126.0], 300.0));
    }

    /// An always visible thumb in the style of macOS, and how much of its plain and hovered looks show.
    fn always() -> (rune::Runtime<Overlay>, impl Fn(&rune::Runtime<Overlay>) -> (f32, f32)) {
        let mut rt = overlay();
        rt.update(|s, tx| { s.always = true; tx.instant() });
        run(&mut rt, 500);
        let c = Theme::light().scrollbar.mac_os.colors;
        (rt, move |rt| (drawn(rt, c.thumb_opaque_background), drawn(rt, c.thumb_opaque_background_hovered)))
    }

    /// Measured in Jewel: the colours change in 330 ms, and a scroll counts as one for 50 ms after it moves.
    #[test]
    fn an_always_visible_thumb_takes_its_hovered_look_while_the_content_scrolls() {
        let (mut rt, looks) = always();
        assert_eq!(looks(&rt), (1.0, 0.0), "at rest");
        rt.wheel(40.0, 40.0, -10.0);
        run(&mut rt, 60);
        let (_, one) = looks(&rt);
        run(&mut rt, 500);
        assert!(0.05 < one && one < 0.4, "a notch only begins the change: {one}");
        assert_eq!(looks(&rt), (1.0, 0.0), "after a notch");
        for _ in 0..12 { rt.wheel(40.0, 40.0, -10.0); run(&mut rt, 30); }
        let (plain, hovered) = looks(&rt);
        assert!(plain < 0.05 && hovered > 0.95, "after 360 ms of scrolling: {plain}, {hovered}");
        run(&mut rt, 150);
        assert!(looks(&rt).1 < 0.9, "it changes back at once");
        run(&mut rt, 400);
        assert_eq!(looks(&rt), (1.0, 0.0), "after the scroll");
    }

    #[test]
    fn a_dragged_always_visible_thumb_keeps_its_hovered_look_away_from_the_track() {
        let (mut rt, looks) = always();
        rt.pointer_move(115.0, 10.0);
        run(&mut rt, 100);
        assert!(0.1 < looks(&rt).1 && looks(&rt).1 < 0.9, "it changes over time under the pointer: {:?}", looks(&rt));
        rt.pointer_down(115.0, 10.0);
        rt.pointer_move(20.0, 40.0);
        run(&mut rt, 2000);
        assert_eq!(looks(&rt), (0.0, 1.0), "held still for 2 s");
        rt.pointer_up(20.0, 40.0);
        run(&mut rt, 800);
        assert_eq!(looks(&rt), (1.0, 0.0));
    }

    /// Jewel's `chooseLanes`, in a 114 pt container whose scrollbars take 14 pt each: how much the viewport keeps.
    #[test]
    fn two_scrollbars_take_room_only_where_the_content_needs_them() {
        #[derive(Default)]
        struct Sized { held: Held, content: (f32, f32) }
        impl HasIx for Sized {
            fn ix(&self) -> &super::super::Ix { &self.held.ix }
            fn ix_mut(&mut self) -> &mut super::super::Ix { &mut self.held.ix }
        }
        impl HasScrolls for Sized { fn scrolls(&self) -> &Scrolls { &self.held.scrolls } }
        fn view(s: &Sized, cx: &mut Cx<Sized>) -> El {
            use super::super::theme::{ScrollbarPlatform, VisibilityKind};
            const KEYS: TwoWayScrollKeys = TwoWayScrollKeys { container: UiKey::lit("two"), content: UiKey::lit("two_content"), vertical_scrollbar: UiKey::lit("two_down"), horizontal_scrollbar: UiKey::lit("two_across") };
            let style = Theme::light().scrollbar.style(ScrollbarPlatform::MacOs, VisibilityKind::AlwaysVisible, TrackClickBehavior::JumpToSpot);
            col().child(two_way_scrollable_container(s, cx, 2.0, KEYS, &style, el().w(s.content.0).h(s.content.1)).w(114.0).h(114.0))
        }
        let bars = |content| {
            let mut rt = super::super::fonts::runtime(Sized { content, ..Default::default() }, view, (200.0, 160.0), rune::Env::new(false, 2.0));
            for _ in 0..10 { rt.frame(0.01); }
            // Each track's length, without its 2 pt of padding at both ends.
            ["two_across", "two_down"].map(|key| rt.elements().into_iter().find(|e| e.key.as_deref() == Some(key)).map(|e| e.rect[2].max(e.rect[3])))
        };
        assert_eq!(bars((114.0, 114.0)), [None, None], "the content fits");
        assert_eq!(bars((100.0, 300.0)), [None, Some(110.0)], "and fits next to a vertical scrollbar");
        assert_eq!(bars((300.0, 100.0)), [Some(110.0), None], "and above a horizontal one");
        assert_eq!(bars((101.0, 300.0)), [Some(96.0); 2], "the vertical scrollbar leaves too little width");
        assert_eq!(bars((300.0, 101.0)), [Some(96.0); 2], "the horizontal one leaves too little height");
    }

    /// A thumb is as long as in a view that had the content from the start. It goes at once when the content fits, or
    /// when it would fill its track, as in Jewel.
    #[test]
    fn a_thumb_has_the_length_of_content_that_grew_or_shrank() {
        #[derive(Default)]
        struct Sized { held: Held, length: f32, container: &'static str }
        impl HasIx for Sized {
            fn ix(&self) -> &super::super::Ix { &self.held.ix }
            fn ix_mut(&mut self) -> &mut super::super::Ix { &mut self.held.ix }
        }
        impl HasScrolls for Sized { fn scrolls(&self) -> &Scrolls { &self.held.scrolls } }
        fn view(s: &Sized, cx: &mut Cx<Sized>) -> El {
            use super::super::theme::{ScrollbarPlatform, VisibilityKind};
            let t = Theme::light();
            let style = &t.scrollbar.style(ScrollbarPlatform::MacOs, VisibilityKind::AlwaysVisible, TrackClickBehavior::JumpToSpot);
            let keys = |container: &'static str, content: &'static str, scrollbar: &'static str| ScrollKeys { container: container.into(), content: content.into(), scrollbar: scrollbar.into() };
            const BOTH: TwoWayScrollKeys = TwoWayScrollKeys { container: UiKey::lit("two"), content: UiKey::lit("two_content"), vertical_scrollbar: UiKey::lit("two_down"), horizontal_scrollbar: UiKey::lit("two_across") };
            let container = match s.container {
                "vertical" => vertically_scrollable_container(s, cx, &t, 2.0, keys("down", "down_content", "down_bar"), style, el().w(80.0).h(s.length)),
                "horizontal" => horizontally_scrollable_container(s, cx, &t, 2.0, keys("across", "across_content", "across_bar"), style, el().w(s.length).h(80.0)),
                _ => two_way_scrollable_container(s, cx, 2.0, BOTH, style, el().w(s.length).h(s.length)),
            };
            col().child(container.w(120.0).h(120.0))
        }
        let show = |container, length| {
            let mut rt = super::super::fonts::runtime(Sized { length, container, ..Default::default() }, view, (120.0, 120.0), rune::Env::new(false, 2.0));
            for _ in 0..10 { rt.frame(0.01); }
            rt
        };
        let drawn = |rt: &rune::Runtime<Sized>| crate::ruwel::layout_lint::window_instances(rt).iter().map(|q| q.rect).collect::<Vec<_>>();
        let mut wrong = Vec::new();
        for container in ["vertical", "horizontal", "two ways"] {
            for lengths in [&[400.0, 800.0][..], &[800.0, 400.0], &[400.0, 410.0], &[100.0, 400.0], &[400.0, 100.0], &[400.0, 120.1], &[400.0, 100.0, 400.0]] {
                let mut rt = show(container, lengths[0]);
                for length in &lengths[1..] {
                    rt.update(|s, _| s.length = *length);
                    rt.frame(0.01);
                    if drawn(&rt) != drawn(&show(container, *length)) { wrong.push((container, lengths, *length)); }
                }
            }
        }
        assert_eq!(wrong, []);
    }

    /// Content that streams in grows with each frame, and its layout can be most of the frame. A second one is only
    /// for a scrollbar that looks different.
    #[test]
    fn content_that_grows_is_laid_out_once_while_the_thumb_keeps_its_length() {
        #[derive(Default)]
        struct Sized { held: Held, length: f32, views: std::cell::Cell<usize> }
        impl HasIx for Sized {
            fn ix(&self) -> &super::super::Ix { &self.held.ix }
            fn ix_mut(&mut self) -> &mut super::super::Ix { &mut self.held.ix }
        }
        impl HasScrolls for Sized { fn scrolls(&self) -> &Scrolls { &self.held.scrolls } }
        fn view(s: &Sized, cx: &mut Cx<Sized>) -> El {
            s.views.set(s.views.get() + 1);
            let t = Theme::light();
            let keys = ScrollKeys { container: "view".into(), content: "content".into(), scrollbar: "bar".into() };
            bottom_following_container(s, cx, &t, 2.0, keys, &t.scrollbar.system_style(cx), el().w(80.0).h(s.length)).w(120.0).h(120.0)
        }
        // The thumb has its shortest length from the start.
        let mut rt = super::super::fonts::runtime(Sized { length: 4000.0, ..Default::default() }, view, (120.0, 120.0), rune::Env::new(false, 2.0));
        for _ in 0..10 { rt.frame(0.01); }
        rt.state.views.set(0);
        rt.update(|s, _| s.length = 4100.0);
        rt.frame(0.01);
        assert_eq!(rt.state.views.get(), 1, "views built for a frame");
    }

    #[test]
    fn the_thumb_is_never_shorter_than_its_minimum() {
        assert_eq!(thumb_span(116.0, 120.0, 2400.0, 0.0, 2280.0, 24.0, 2.0), (0.0, 24.0));
    }

    #[test]
    fn a_clear_border_of_another_hue_is_a_border() {
        // WhenScrolling on macOS in the dark theme: both colours are clear, but differ.
        let t = Theme::dark();
        let style = t.scrollbar.style(super::super::theme::ScrollbarPlatform::MacOs, super::super::theme::VisibilityKind::WhenScrolling,
            super::super::theme::TrackClickBehavior::JumpToSpot);
        let bar = Bar::new(&style, false, false);
        assert!(differ(bar.resting.0, bar.resting.1));
        assert_eq!(bar.padding, [1.0; 4]);
        assert_eq!(bar.thumb_thickness, 9.0);
    }
}

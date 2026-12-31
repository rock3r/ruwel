//! A scroll indicator (Jewel's `Modifier.scrollIndicator`, `ScrollIndicator.kt`): a scrollbar drawn over a viewport
//! that the app sets up, such as one with a lazy list, where a scrollable container builds the viewport itself.
//!
//! It looks as the container's scrollbar does and takes the same styles, and behaves as Swing's in these ways:
//!
//! - The track waits for the style's `expand_delay` under the pointer before it expands, and for `collapse_delay` after
//!   the pointer leaves before it goes back. Its thickness then changes over `expand_animation_duration`.
//! - While the track of a when-scrolling indicator isn't expanded, a press on it goes to the content. The thumb takes
//!   one whenever it shows.
//! - A press on a track that jumps centres the thumb on the pointer.
//! - A move over the content keeps a thumb that shows for another `linger_duration`.
//! - The thumb's place and length are cut to whole device pixels, where the container's are rounded.
use super::scrollable_container::{Expansion, Axis, SCROLL_ENDS, Showing, by_user, differ};
use super::theme::{ScrollbarPlatform, ScrollbarStyle, TrackClickBehavior, Visibility};
use super::{ChainHandlers, HasIx, HasScrolls, Orientation, ScrollKeys, Scrolls, UiKey};
use rune::{Color, Curve, Cx, Easing, El, Live, Phase, ScrollPos, col, el};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;
use std::time::Duration;

/// How a [`scroll_indicator`] behaves: Jewel's parameters of the same names, with its defaults.
#[derive(Clone, Copy, Debug)]
pub struct IndicatorOptions {
    pub orientation: Orientation,
    /// Whether the indicator reacts to the pointer. A disabled one still shows where the content is.
    pub enabled: bool,
    /// Whether a when-scrolling indicator stays once it shows.
    pub keep_visible: bool,
}
impl Default for IndicatorOptions {
    fn default() -> Self { IndicatorOptions { orientation: Orientation::Vertical, enabled: true, keep_visible: false } }
}

/// Draws an indicator over `viewport`, an element that scrolls along `options.orientation` and has no key, no children and
/// no padding, with `content` in it: the rows, or a virtual list of them. Size the returned element, which `keys.container`
/// names; `keys.content` names the content and `keys.scrollbar` the indicator, which the accessibility tree leaves out. On
/// macOS an always visible indicator keeps the content out of its way while that overflows. The viewport's
/// `on_scroll_offset_state` is the indicator's: an app reads the offset from [`Scrolls::indicator_offset`].
#[allow(clippy::too_many_arguments)]
#[track_caller]
pub fn scroll_indicator<S: HasIx + HasScrolls>(s: &S, cx: &Cx<S>, scale: f32, keys: ScrollKeys, style: &ScrollbarStyle, options: IndicatorOptions, viewport: El, content: El) -> El {
    let axis = match options.orientation { Orientation::Vertical => Axis::Vertical, Orientation::Horizontal => Axis::Horizontal };
    let kept = s.scrolls().1.kept(&keys.container);
    let v = style.visibility.metrics();
    let always = style.visibility.is_always_visible();
    let (look, times) = (Look::new(style), Times::new(style, cx.is_reduced_motion()));
    // Collapsed, and expanded.
    let geometry = [false, true].map(|expanded| Geometry { axis, scale, min_len: style.metrics.min_thumb_length, padding: look.padding(expanded) });
    let millis = |ms: i32| Duration::from_millis(ms.max(0) as u64);
    let linger = if always { Duration::ZERO } else if options.keep_visible { FOREVER } else { millis(v.linger_duration) };
    let widths = [v.track_thickness, v.track_thickness_expanded];

    // The viewport's length and how far it scrolls. A virtual list's row, which is built after the view, can't read sizes:
    // the last scroll report has them.
    let read = cx.layout_size(&keys.container).zip(cx.layout_size(&keys.content)).map(|(viewport, content)| (viewport[axis.i()], content[axis.i()] - viewport[axis.i()]));
    let reported = kept.pos.get().map(|at| (at.viewport[axis.i()], at.max[axis.i()]));
    let overflows = read.or(reported).filter(|&(_, max)| (max * scale).round() > 0.0);
    // Nothing tells an indicator that has gone, or that is disabled, when the pointer leaves it.
    if !options.enabled || overflows.is_none() { kept.let_go(&geometry, widths, linger); }
    let expanded = kept.expanded.get();
    let thumb = overflows.and_then(|(viewport, max)| geometry[expanded as usize].thumb(viewport, max));

    let (follow, clock) = (kept.clone(), kept.clone());
    let content = content.key(keys.content.as_str()).role("presentation");
    let mut viewport = viewport.a11y_clip().w_full().h_full().child(match axis { Axis::Vertical => content.w_full(), Axis::Horizontal => content })
        .chain_scroll_offset(move |at| {
            follow.pos.set(Some(at));
            follow.offset.set(geometry[follow.expanded.get() as usize].live_offset(at));
            if by_user(at.source) { follow.showing.linger(SCROLL_ENDS + linger); }
        })
        .on_scroll_offset_state(move |_: &mut S, at, tx| {
            if by_user(at.source) { clock.until.set(tx.clock() + (SCROLL_ENDS + linger).as_secs_f64()); }
            if read.is_none() && reported != Some((at.viewport[axis.i()], at.max[axis.i()])) { tx.instant() } else { tx.live_only() }
        });
    if thumb.is_some() && always && style.platform == ScrollbarPlatform::MacOs {
        viewport = match axis { Axis::Vertical => viewport.pr(v.track_thickness_expanded), Axis::Horizontal => viewport.pb(v.track_thickness_expanded) };
    }
    let mut container = col().key(keys.container.as_str()).child(viewport);
    let Some(length) = thumb else { return container };
    if options.enabled && !always {
        let moved = kept.clone();
        container = container.chain_on_pointer_move_any(move |_, tx| {
            if tx.clock() < moved.until.get() {
                moved.until.set(tx.clock() + linger.as_secs_f64());
                moved.showing.linger(linger);
            }
            tx.live_only();
        });
    }

    let animation = tween(times.expansion);
    let thickness = kept.track.thickness(widths, expanded);
    // A wheel over the indicator scrolls the content.
    let mut track = el().w_full().h_full().wheel_passes_below()
        // The resting colour shows only as the track expands. In Jewel an indicator at rest has no track at all.
        .children(kept.track.looks([expanded.then_some(look.track[0]), Some(look.track[1])], times.track));
    // It has its new length at once when the content grows, as in Jewel.
    let thumb = || match axis { Axis::Vertical => el().absolute(0.0, 0.0).w_full().h(length), Axis::Horizontal => el().absolute(0.0, 0.0).h_full().w(length) }.motion(rune::Spring::NONE).live_offset(&kept.offset);
    let looks = thumb().children(look.thumb(axis, expanded, length, times.thumb, &kept.showing));
    // What takes the presses is clear while the thumb is hidden, also as it fades out, and Rune passes over it then.
    let mut handle = thumb().wheel_passes_below();
    if !always { handle = handle.live_opacity(kept.showing.active.smooth_with(tween(0))); }
    if options.enabled {
        handle = handle.on_drag(drag::<S>(geometry, kept.clone(), keys.content.clone()));
        // Swing's `isTrackClickable`: a collapsed track over the content leaves the press to it.
        if always || expanded { track = track.on_drag(press::<S>(geometry, kept.clone(), keys.content.clone(), style.track_click_behavior)); }
        let turned = kept.clone();
        // The track goes back when the thumb goes, however long it would stay expanded.
        let collapse = millis(times.collapse_delay);
        track = track.hover_delays(millis(times.expand_delay), if always { collapse } else { collapse.min(linger) })
            .chain_on_hover_change_any(move |inside, tx| {
                tx.instant();
                turned.expand(inside, &geometry, widths);
            });
    }
    let mut strip = el().key(keys.scrollbar.as_str()).a11y_hidden().no_focus_ring().wheel_passes_below().child(track.child(looks).child(handle));
    if options.enabled {
        strip = strip.chain_on_hover_change_any(move |inside, tx| {
            kept.until.set(tx.clock() + linger.as_secs_f64());
            kept.showing.hovered(inside, !always, linger);
            tx.live_only();
        });
    }
    container.child(match axis {
        Axis::Vertical => strip.pin(None, Some(0.0), Some(0.0), Some(0.0)).live_width(thickness.smooth_with(animation)),
        Axis::Horizontal => strip.pin(Some(0.0), None, Some(0.0), Some(0.0)).live_height(thickness.smooth_with(animation)),
    })
}

/// The waits and animations of a style, in milliseconds.
struct Times { thumb: i32, track: i32, expansion: i32, expand_delay: i32, collapse_delay: i32 }
impl Times {
    /// With `still`, for reduced motion, nothing takes time to change.
    fn new(style: &ScrollbarStyle, still: bool) -> Self {
        let times = match &style.visibility {
            Visibility::AlwaysVisible(v) => Times { thumb: v.thumb_color_animation_duration, track: v.track_color_animation_duration,
                expansion: v.expand_animation_duration, expand_delay: v.expand_delay, collapse_delay: v.collapse_delay },
            Visibility::WhenScrolling(v) => Times { thumb: v.thumb_color_animation_duration, track: v.track_color_animation_duration,
                expansion: v.expand_animation_duration, expand_delay: v.expand_delay, collapse_delay: v.collapse_delay },
        };
        if still { Times { thumb: 0, track: 0, expansion: 0, ..times } } else { times }
    }
}

/// How long a thumb that stays once it shows lingers.
const FOREVER: Duration = Duration::from_secs(u32::MAX as u64);

/// Compose's linear tween of `ms`.
pub(super) fn tween(ms: i32) -> rune::Anim {
    if ms > 0 { Curve::tween(ms as f32 / 1000.0, Easing::LINEAR).into() } else { rune::Spring::NONE.into() }
}

/// Jewel's `thumbDrag`: the point of the thumb the drag began on stays under the pointer. `data` holds where the thumb
/// started, in pixels along its track.
fn drag<S: HasIx>(geometry: [Geometry; 2], kept: Rc<Kept>, viewport: UiKey) -> impl Fn(&mut S, &mut rune::Drag, &mut rune::Tx) + 'static {
    move |s, d, tx| {
        super::interaction::note_press(s, d.phase);
        tx.instant();
        let Some(at) = kept.pos.get() else { return };
        let geometry = geometry[kept.expanded.get() as usize];
        if d.phase == Phase::Down {
            d.data = geometry.px(at).offset;
            kept.dragged.set([0.0; 2]);
            tx.stop_scroll(viewport.as_str());
            return;
        }
        // The offset for the thumb's whole pixels is not quite the one the content has.
        if d.phase == Phase::Up || kept.dragged.replace([d.dx, d.dy]) == [d.dx, d.dy] { return; }
        let travel = match geometry.axis { Axis::Vertical => d.dy, Axis::Horizontal if geometry.mirrored(at) => -d.dx, Axis::Horizontal => d.dx };
        kept.scroll_to(&geometry, at, &viewport, geometry.px(at).scroll_for(d.data + travel * geometry.scale), tx);
    }
}

/// Jewel's `trackClicks`: a press on the track centres the thumb on the pointer and follows it, or pages toward it, again
/// after 300 ms and then every 60 ms while it is held. `data` holds which way it pages.
fn press<S: HasIx>(geometry: [Geometry; 2], kept: Rc<Kept>, viewport: UiKey, behavior: TrackClickBehavior) -> impl Fn(&mut S, &mut rune::Drag, &mut rune::Tx) + 'static {
    move |s, d, tx| {
        super::interaction::note_press(s, d.phase);
        let Some(at) = kept.pos.get().filter(|_| d.phase != Phase::Up) else { return };
        let geometry = geometry[kept.expanded.get() as usize];
        let px = geometry.px(at);
        let pointer = geometry.scale * match geometry.axis { Axis::Vertical => d.y, Axis::Horizontal if geometry.mirrored(at) => d.w - d.x, Axis::Horizontal => d.x };
        tx.instant();
        match behavior {
            TrackClickBehavior::JumpToSpot => kept.scroll_to(&geometry, at, &viewport, px.scroll_for(pointer - px.size / 2.0), tx),
            TrackClickBehavior::NextPage => {
                let repeat = tx.drag_repeat();
                if d.phase != Phase::Down && !repeat { return; }
                let toward = if pointer < px.offset { -1.0 } else if pointer > px.offset + px.size { 1.0 } else { 0.0 };
                if d.phase == Phase::Down { d.data = toward; }
                // Once the thumb is under the pointer the paging rests, until the pointer or the content moves on.
                if toward != 0.0 && toward == d.data { kept.scroll_to(&geometry, at, &viewport, px.scroll + toward * px.viewport, tx); }
                tx.drag_repeat_after(Duration::from_millis(if repeat { 60 } else { 300 }));
            }
        }
    }
}

/// An indicator's place in its viewport.
#[derive(Clone, Copy, Debug)]
struct Geometry { axis: Axis, scale: f32, min_len: f32, padding: [f32; 4] }

/// The thumb's offset and size along the viewport, and the track's start and length, with the viewport's length, its
/// scroll offset and the largest one: Jewel's `ScrollIndicatorThumbGeometry`, in whole device pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Px { offset: f32, size: f32, start: f32, track: f32, viewport: f32, scroll: f32, max: f32 }

impl Geometry {
    /// Jewel's `ScrollIndicatorGeometry`, which cuts to whole pixels.
    fn px(&self, at: ScrollPos) -> Px {
        let i = self.axis.i();
        self.along(at.viewport[i], at.max[i], at.offset[i])
    }
    fn along(&self, viewport: f32, max: f32, scroll: f32) -> Px {
        let round = |points: f32| (points * self.scale).round();
        let (viewport, max) = (round(viewport), round(max).max(0.0));
        let scroll = round(scroll).clamp(0.0, max);
        let [start, top, end, bottom] = self.padding;
        let (before, after) = match self.axis { Axis::Vertical => (top, bottom), Axis::Horizontal => (start, end) };
        let start = round(before).min(viewport);
        let track = (viewport - start - round(after)).max(0.0);
        let visible = if viewport > 0.0 { viewport / (viewport + max) } else { 0.0 };
        let size = (track * visible).trunc().max(round(self.min_len).min(track));
        let scrolled = if max > 0.0 { (scroll / max * (track - size)).trunc() } else { 0.0 };
        Px { offset: start + scrolled, size, start, track, viewport, scroll, max }
    }
    /// The thumb's length in points while the content overflows a `viewport` by `max`.
    fn thumb(&self, viewport: f32, max: f32) -> Option<f32> {
        let px = self.along(viewport, max, 0.0);
        (px.max > 0.0 && px.size > 0.0).then_some(px.size / self.scale)
    }
    /// Whether the content starts at the right.
    fn mirrored(&self, at: ScrollPos) -> bool { self.axis == Axis::Horizontal && at.direction == rune::Direction::Rtl }
    /// How far the thumb is from the start of the viewport, where the view lays it out.
    fn live_offset(&self, at: ScrollPos) -> [f32; 2] {
        let offset = self.px(at).offset / self.scale;
        match self.axis {
            Axis::Vertical => [0.0, offset],
            // Rune lays it out at the right end then, and a live offset is never mirrored.
            Axis::Horizontal => [if self.mirrored(at) { -offset } else { offset }, 0.0],
        }
    }
}
impl Px {
    /// Jewel's `targetScrollOffsetForThumbStart`: the scroll offset that puts the thumb's start `thumb` pixels along the viewport.
    fn scroll_for(&self, thumb: f32) -> f32 {
        let travel = self.track - self.size;
        if travel <= 0.0 { return 0.0; }
        ((thumb - self.start).clamp(0.0, travel) / travel * self.max).round()
    }
}

/// What an indicator draws, from its style.
struct Look<'a> {
    style: &'a ScrollbarStyle,
    /// The thumb's background and border while the pointer is on the track or the content scrolls, and otherwise. A
    /// when-scrolling thumb is clear then.
    active: (Color, Color),
    resting: Option<(Color, Color)>,
    /// The track's resting colour and its expanded one.
    track: [Color; 2],
}
impl<'a> Look<'a> {
    fn new(style: &'a ScrollbarStyle) -> Self {
        let c = &style.colors;
        match style.visibility {
            Visibility::AlwaysVisible(_) => Look {
                style, active: (c.thumb_opaque_background_hovered, c.thumb_opaque_border_hovered),
                resting: Some((c.thumb_opaque_background, c.thumb_opaque_border)), track: [c.track_opaque_background, c.track_opaque_background_hovered],
            },
            Visibility::WhenScrolling(_) => Look { style, active: (c.thumb_background_active, c.thumb_border_active), resting: None, track: [c.track_background, c.track_background_expanded] },
        }
    }
    /// Start, top, end, bottom.
    fn padding(&self, expanded: bool) -> [f32; 4] {
        let v = self.style.visibility.metrics();
        let p = if expanded && v.track_padding_expanded != v.track_padding { &v.track_padding_expanded }
            else if differ(self.active.0, self.active.1) { &v.track_padding_with_border }
            else { &v.track_padding };
        [p.start, p.top, p.end, p.bottom]
    }
    /// The thumb's looks, one over the other, across an element as wide as the track: `showing` fades between them.
    fn thumb(&self, axis: Axis, expanded: bool, length: f32, fade: i32, showing: &Showing) -> Vec<El> {
        let v = self.style.visibility.metrics();
        let [start, top, end, bottom] = self.padding(expanded);
        let across = match axis { Axis::Vertical => (Some(start), Some(0.0), Some(end), Some(0.0)), Axis::Horizontal => (Some(0.0), Some(top), Some(0.0), Some(bottom)) };
        let thickness = v.track_thickness_expanded - match axis { Axis::Vertical => start + end, Axis::Horizontal => top + bottom };
        let radius = self.style.metrics.thumb_corner_size.resolve(thickness, length);
        let (rise, fade) = (if self.resting.is_some() { fade } else { 0 }, fade);
        let shape = |(background, border): (Color, Color), shows: &Live<f32>| {
            let thumb = el().pin(across.0, across.1, across.2, across.3).radius(radius);
            let thumb = if differ(background, border) {
                thumb.border(1.0, border).child(el().pin(Some(1.0), Some(1.0), Some(1.0), Some(1.0)).radius((radius - 2.0).max(0.0)).fill(background))
            } else { thumb.fill(background) };
            thumb.live_opacity(shows.smooth_with(tween(rise)).rest_with(tween(fade)))
        };
        self.resting.map(|look| shape(look, &showing.resting)).into_iter().chain([shape(self.active, &showing.active)]).collect()
    }
}

/// What the app's scroll indicators keep between views, by container key.
#[derive(Default)]
pub(super) struct Indicators(RefCell<HashMap<UiKey, Rc<Kept>>>);
impl Indicators {
    fn kept(&self, key: &UiKey) -> Rc<Kept> {
        if let Some(kept) = self.0.borrow().get(key) { return kept.clone() }
        self.0.borrow_mut().entry(key.clone()).or_default().clone()
    }
}

struct Kept {
    /// Where Rune last reported the viewport.
    pos: Cell<Option<ScrollPos>>,
    showing: Showing,
    /// When the thumb goes, on the window's clock, unless something keeps it.
    until: Cell<f64>,
    /// How far the pointer has dragged the thumb, across and down.
    dragged: Cell<[f32; 2]>,
    expanded: Cell<bool>,
    offset: Live<[f32; 2]>,
    track: Expansion,
}
impl Default for Kept {
    fn default() -> Self {
        Kept { pos: Cell::default(), showing: Showing::default(), until: Cell::default(), dragged: Cell::default(), expanded: Cell::default(),
               offset: Live::new([0.0; 2]), track: Expansion::default() }
    }
}
impl Kept {
    fn expand(&self, expanded: bool, geometry: &[Geometry; 2], widths: [f32; 2]) {
        self.expanded.set(expanded);
        self.track.expand(expanded, widths);
        if let Some(at) = self.pos.get() { self.offset.set(geometry[expanded as usize].live_offset(at)); }
    }
    /// Forgets the pointer: the track goes back, and the thumb after `linger`.
    fn let_go(&self, geometry: &[Geometry; 2], widths: [f32; 2], linger: Duration) {
        if self.expanded.get() { self.expand(false, geometry, widths); }
        if self.showing.is_hovered() { self.showing.hovered(false, false, linger); }
    }
    /// Scrolls to `offset` pixels, within the content.
    fn scroll_to(&self, geometry: &Geometry, mut at: ScrollPos, viewport: &UiKey, offset: f32, tx: &mut rune::Tx) {
        let i = geometry.axis.i();
        let to = (offset / geometry.scale).clamp(0.0, at.max[i]);
        match geometry.axis { Axis::Vertical => tx.scroll_to_y(viewport.as_str(), to), Axis::Horizontal => tx.scroll_to_x(viewport.as_str(), to) }
        // Rune reports it with the next frame, and another move can come first.
        at.offset[i] = to;
        self.pos.set(Some(at));
    }
}

impl Scrolls {
    /// The scroll offset in points of the viewport under the [`scroll_indicator`] keyed `container`, along its axis, as
    /// Rune last reported it: 0 before it scrolls.
    pub fn indicator_offset(&self, container: impl Into<UiKey>) -> f32 {
        self.1.kept(&container.into()).pos.get().map_or(0.0, |at| at.offset[0].max(at.offset[1]))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::super::{Ix, Theme};
    use super::super::theme::VisibilityKind;

    /// Content of 960 pt, or of 48, and `more`, in a viewport of 120 by 96, in macOS's style at 2x. A press on the content counts in `presses`.
    #[derive(Default)]
    struct App { ix: Ix, scrolls: Scrolls, always: bool, off: bool, fits: bool, more: f32, presses: u32 }
    impl HasIx for App {
        fn ix(&self) -> &Ix { &self.ix }
        fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
    }
    impl HasScrolls for App { fn scrolls(&self) -> &Scrolls { &self.scrolls } }

    fn app(state: App) -> rune::Runtime<App> {
        fn view(s: &App, cx: &mut Cx<App>) -> El {
            const KEYS: ScrollKeys = ScrollKeys { container: UiKey::lit("list"), content: UiKey::lit("list_viewport"), scrollbar: UiKey::lit("list_bar") };
            let kind = if s.always { VisibilityKind::AlwaysVisible } else { VisibilityKind::WhenScrolling };
            let style = Theme::light().scrollbar.style(ScrollbarPlatform::MacOs, kind, TrackClickBehavior::NextPage);
            let content = col().key("content").w_full().h(if s.fits { 48.0 } else { 960.0 } + s.more).on_press(|s: &mut App| s.presses += 1);
            col().items_start().child(scroll_indicator(s, cx, 2.0, KEYS, &style, IndicatorOptions { enabled: !s.off, ..Default::default() }, col().scroll(rune::ScrollSpec::default()), col().child(content)).w(120.0).h(96.0))
        }
        let mut rt = super::super::fonts::runtime(state, view, (200.0, 160.0), rune::Env::new(false, 2.0));
        run(&mut rt, 100);
        rt
    }
    fn run(rt: &mut rune::Runtime<App>, ms: u32) { for _ in 0..ms / 10 { rt.frame(0.01); } }
    fn click(rt: &mut rune::Runtime<App>, x: f32, y: f32) { rt.pointer_move(x, y); rt.pointer_down(x, y); rt.pointer_up(x, y); }
    fn offset(rt: &rune::Runtime<App>) -> f32 { rt.state.scrolls.indicator_offset("list") }
    /// How much of the thumb's active look shows.
    fn shown(rt: &rune::Runtime<App>) -> f32 {
        let fill = Theme::light().scrollbar.mac_os.colors.thumb_background_active;
        rt.elements().iter().filter(|e| e.fill == fill).map(|e| e.opacity).fold(0.0, f32::max)
    }

    /// Jewel's `trackClicks`: a track that lies over the content takes a press only once it has expanded.
    #[test]
    fn a_track_takes_presses_only_once_it_expands() {
        let mut rt = app(App::default());
        click(&mut rt, 115.0, 80.0);
        run(&mut rt, 50);
        assert_eq!((rt.state.presses, offset(&rt)), (1, 0.0), "before it expands, the content takes the press");
        rt.pointer_move(114.0, 80.0);
        run(&mut rt, 300);
        click(&mut rt, 114.0, 80.0);
        run(&mut rt, 50);
        assert_eq!((rt.state.presses, offset(&rt)), (1, 96.0), "after, the track pages");
    }

    /// Jewel's `scrollWhilePressed`: a page at once, one after 300 ms and then one each 60 ms, until the thumb is there.
    #[test]
    fn a_held_track_pages_until_the_thumb_reaches_the_pointer() {
        let mut rt = app(App { always: true, ..Default::default() });
        rt.pointer_move(113.0, 60.0);
        rt.pointer_down(113.0, 60.0);
        run(&mut rt, 280);
        assert_eq!(offset(&rt), 96.0);
        run(&mut rt, 40);
        assert_eq!(offset(&rt), 192.0);
        run(&mut rt, 2000);
        // The thumb is 24 pt of a 92 pt track: a page moves it 7.5 pt, so five put 60 pt on it.
        assert_eq!(offset(&rt), 480.0);
        rt.pointer_move(113.0, 80.0);
        run(&mut rt, 2000);
        assert_eq!(offset(&rt), 768.0, "the pointer moved on");
        rt.pointer_up(113.0, 80.0);
    }

    /// A thumb is as long as in a view that had the content from the start. Content over 368 pt has the shortest one.
    #[test]
    fn a_thumb_has_the_length_of_content_that_grew_or_shrank() {
        let with = |more| app(App { always: true, more, ..Default::default() });
        let drawn = |rt: &rune::Runtime<App>| crate::ruwel::layout_lint::window_instances(rt).iter().map(|q| q.rect).collect::<Vec<_>>();
        for (before, after) in [(-768.0, -672.0), (-672.0, -768.0), (-768.0, -764.0)] {
            let mut rt = with(before);
            assert_ne!(drawn(&rt), drawn(&with(after)), "the two lengths differ");
            rt.update(|s, _| s.more = after);
            // Rune reports the new size with one frame, and the view shows it with the next.
            run(&mut rt, 20);
            assert_eq!(drawn(&rt), drawn(&with(after)), "from {before} to {after}");
        }
    }

    /// The thumb stays for its linger time after a scroll, and each move over the content starts that again. A move over
    /// content without a thumb shows none.
    #[test]
    fn a_move_over_the_content_keeps_a_thumb_that_shows() {
        let mut rt = app(App::default());
        rt.pointer_move(40.0, 40.0);
        run(&mut rt, 100);
        assert_eq!(shown(&rt), 0.0, "a move shows none");
        rt.wheel(40.0, 40.0, -10.0);
        run(&mut rt, 600);
        assert_eq!(shown(&rt), 1.0);
        rt.pointer_move(44.0, 40.0);
        run(&mut rt, 600);
        assert_eq!(shown(&rt), 1.0, "1,200 ms after the scroll and 600 ms after the move");
        run(&mut rt, 600);
        assert_eq!(shown(&rt), 0.0);
    }

    #[test]
    fn a_disabled_indicator_shows_for_a_scroll_but_not_for_the_pointer() {
        let mut rt = app(App { off: true, ..Default::default() });
        rt.pointer_move(115.0, 40.0);
        run(&mut rt, 400);
        assert_eq!(shown(&rt), 0.0);
        rt.wheel(40.0, 40.0, -10.0);
        run(&mut rt, 100);
        assert_eq!(shown(&rt), 1.0);
    }

    /// The width that an always visible indicator leaves the content.
    #[test]
    fn an_always_visible_indicator_takes_room_only_while_the_content_overflows() {
        let mut rt = app(App { always: true, ..Default::default() });
        let width = |rt: &rune::Runtime<App>| rt.elements().iter().find(|e| e.key.as_deref() == Some("content")).expect("the content").rect[2];
        assert_eq!(width(&rt), 106.0);
        rt.update(|s, tx| { s.fits = true; tx.instant() });
        run(&mut rt, 100);
        assert_eq!(width(&rt), 120.0);
    }

    /// The strip's width: 11 pt collapsed and 14 pt expanded in Jewel.
    fn strip(rt: &rune::Runtime<App>) -> f32 { rt.elements().iter().find(|e| e.key.as_deref() == Some("list_bar")).expect("the indicator").rect[2] }
    /// How much of the expanded track's colour shows.
    fn track(rt: &rune::Runtime<App>) -> f32 {
        let fill = Theme::light().scrollbar.mac_os.colors.track_background_expanded;
        rt.elements().iter().filter(|e| e.fill == fill).map(|e| e.opacity).fold(0.0, f32::max)
    }
    fn expand(rt: &mut rune::Runtime<App>, x: f32) {
        rt.pointer_move(x, 80.0);
        run(rt, 400);
        assert_eq!((strip(rt), track(rt), shown(rt)), (14.0, 1.0, 1.0), "the pointer expands the track");
    }

    /// Jewel's `trackBackground` goes from the resting colour to the expanded one, and an indicator at rest has no track.
    #[test]
    fn an_expanding_track_starts_in_its_resting_colour() {
        let mut rt = app(App::default());
        let looks = |rt: &rune::Runtime<App>| {
            let resting = Theme::light().scrollbar.mac_os.colors.track_background;
            (rt.elements().iter().filter(|e| e.fill == resting).map(|e| e.opacity).fold(0.0, f32::max), track(rt))
        };
        assert_eq!(looks(&rt), (0.0, 0.0));
        rt.pointer_move(115.0, 80.0);
        while strip(&rt) == 11.0 { rt.frame(0.01); }
        let (resting, expanded) = looks(&rt);
        assert!(resting > 0.5 && expanded < 0.5 && (resting + expanded - 1.0).abs() < 0.01, "{resting} and {expanded}");
        run(&mut rt, 400);
        assert_eq!(looks(&rt), (0.0, 1.0));
        rt.set_system_reduced_motion(true);
        rt.pointer_move(20.0, 80.0);
        run(&mut rt, 1500);
        rt.pointer_move(115.0, 80.0);
        while strip(&rt) == 11.0 { rt.frame(0.01); }
        assert_eq!((strip(&rt), track(&rt)), (14.0, 1.0), "with reduced motion");
    }

    /// Jewel's `LaunchedEffect(enabled)`.
    #[test]
    fn disabling_an_indicator_puts_its_expanded_track_back() {
        let mut rt = app(App::default());
        expand(&mut rt, 114.0);
        rt.update(|s, tx| { s.off = true; tx.instant() });
        run(&mut rt, 400);
        assert_eq!((strip(&rt), track(&rt), shown(&rt)), (11.0, 0.0, 1.0), "the thumb lingers");
        run(&mut rt, 1200);
        assert_eq!(shown(&rt), 0.0);
        rt.pointer_move(40.0, 80.0);
        rt.update(|s, tx| { s.off = false; tx.instant() });
        run(&mut rt, 400);
        assert_eq!((strip(&rt), shown(&rt)), (11.0, 0.0), "the pointer left while it was disabled");
        expand(&mut rt, 113.0);
    }

    /// In Jewel the track expands again under a pointer that stayed, and doesn't show under one that left meanwhile.
    #[test]
    fn content_that_stops_overflowing_lets_go_of_the_pointer() {
        for stays in [true, false] {
            let mut rt = app(App::default());
            expand(&mut rt, 114.0);
            rt.update(|s, tx| { s.fits = true; tx.instant() });
            run(&mut rt, 100);
            if !stays { rt.pointer_move(40.0, 80.0); }
            run(&mut rt, 1500);
            rt.update(|s, tx| { s.fits = false; tx.instant() });
            run(&mut rt, 50);
            assert_eq!((strip(&rt), track(&rt)), (11.0, 0.0), "at first, stays: {stays}");
            run(&mut rt, 600);
            assert_eq!((strip(&rt), track(&rt), shown(&rt)), if stays { (14.0, 1.0, 1.0) } else { (11.0, 0.0, 0.0) }, "stays: {stays}");
        }
    }

    /// The thumb is on whole pixels, which most offsets are between.
    #[test]
    fn a_thumb_that_is_not_moved_leaves_the_content_where_it_is() {
        let mut rt = app(App { always: true, ..Default::default() });
        rt.wheel_xy(60.0, 40.0, 0.0, -10.0);
        run(&mut rt, 500);
        assert_eq!(offset(&rt), 10.0);
        rt.pointer_move(113.0, 12.0);
        rt.pointer_down(113.0, 12.0);
        rt.pointer_move(113.0, 12.0);
        run(&mut rt, 50);
        assert_eq!(offset(&rt), 10.0, "held");
        rt.pointer_up(113.0, 12.0);
        run(&mut rt, 50);
        assert_eq!(offset(&rt), 10.0, "released");
    }

    /// As a touch or a warped pointer does. Also while the thumb fades out, and not while it shows.
    #[test]
    fn a_press_where_a_hidden_thumb_is_goes_to_the_content() {
        let press = |rt: &mut rune::Runtime<App>| { rt.pointer_down(115.0, 12.0); run(rt, 20); rt.pointer_up(115.0, 12.0); run(rt, 20); rt.state.presses };
        let mut rt = app(App::default());
        assert_eq!(press(&mut rt), 1);
        let scrolled = |ms| { let mut rt = app(App::default()); rt.wheel_xy(60.0, 40.0, 0.0, -1.0); run(&mut rt, ms); rt };
        let mut rt = scrolled(300);
        assert_eq!((shown(&rt), press(&mut rt)), (1.0, 0), "it shows");
        let faded = (30..200).map(|n| scrolled(n * 10)).find(|rt| (0.1..0.9).contains(&shown(rt)));
        assert_eq!(press(&mut faded.expect("the thumb fades")), 1, "it fades out");
    }
}

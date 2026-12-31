//! Skeletons: grey shapes where content will be, a shimmer over them, and a cross-fade to the content when it is there (#430).
//!
//! Jewel has no skeleton, so this is Ruwel's own. `docs/skeleton-loading.md` has the look and the behaviour as a specification, so
//! that a Compose version can follow it.
//!
//! [`skeleton`] draws a generic shape. [`skeleton_like`] draws the blocks of an app's own layout. [`Loading`] shows a skeleton while
//! [`LoadingState`] says that the content loads, and then fades to the content.
use super::{AnimatedSectionState, Theme, UiKey};
use rune::{Color, Cx, Easing, El, LoopSpec, Shape, canvas_with, col, el, row};

/// A generic shape. Each one fills its parent's width, but for [`SkeletonShape::Circle`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SkeletonShape {
    /// Lines in the theme's default text style. If there are more than one, the last is shorter.
    Text { lines: usize },
    /// An avatar.
    Circle { diameter: f32 },
    /// An image or a card.
    Block { height: f32 },
    /// A row of a list: a circle, and lines of text next to it.
    Row { diameter: f32, lines: usize },
}

/// A generic shape in the colour of the theme's skeleton. It stands still: [`Loading`] adds the shimmer.
pub fn skeleton(t: &Theme, shape: SkeletonShape) -> El {
    let block = |w: f32, h: f32| el().h(h).radius(t.extras.skeleton.metrics.corner_size.resolve(w, h)).fill(t.extras.skeleton.colors.background);
    match shape {
        SkeletonShape::Text { lines } => {
            let text = t.default_text_style.to_rune();
            let line = line_height(&text);
            bars(t, &text, false).w_full().h(line * lines as f32)
        }
        SkeletonShape::Circle { diameter } => el().size(diameter, diameter).radius(diameter / 2.0).fill(t.extras.skeleton.colors.background),
        SkeletonShape::Block { height } => block(f32::MAX, height).w_full(),
        SkeletonShape::Row { diameter, lines } => row().w_full().gap(8.0).center_y()
            .child(skeleton(t, SkeletonShape::Circle { diameter }))
            .child(col().grow(1.0).min_w(0.0).child(skeleton(t, SkeletonShape::Text { lines }))),
    }
}

/// The blocks of `content`, which the app builds with stand-in data: the same layout, with a block for each part that shows
/// something. A text gives a block for each of its lines. An image, an icon and a control with a background or a border give one block
/// with their own corners. A container gives nothing of its own.
///
/// Nothing of `content` can be seen, clicked or focused, and it has no keys, so it can be the very function that draws the real
/// content. Rows of a virtual list and memoized parts are not in the tree of elements yet, so they give nothing.
pub fn skeleton_like(t: &Theme, mut content: El) -> El {
    let style = &t.extras.skeleton;
    let mut out = el();
    out.style = content.style.clone();
    if let Some(text) = content.text.take() {
        let blocks = bars(t, &text.style, text.cold.text_box_trim == rune::TextBoxTrim::Both);
        let mut words = el().shrink().min_w(0.0).selectable(false).opacity(0.0);
        words.text = Some(text);
        // The words give the size, and the blocks lie over them.
        return out.child(row().shrink().min_w(0.0).child(words).child(blocks.pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))));
    }
    let paint = content.vis.box_paint();
    let shows = content.vis.fill.a > 0.0 || paint.border_width > 0.0 && paint.border.a > 0.0
        || content.vis.cold.get().is_some_and(|cold| cold.icon.is_some()) || content.vis.cold.rare_get().is_some();
    let control = content.handlers.get().is_some();
    if shows && (control || content.children.is_empty()) {
        out.vis.radius = content.vis.radius;
        if content.vis.radius.is_nan() { out.vis.set_radii(content.vis.radii()) }
        if content.vis.radii() == [0.0; 4] { out = out.radius(style.metrics.corner_size.resolve(f32::MAX, f32::MAX)) }
        out = out.fill(style.colors.background);
        // The children still give the size.
        return out.children(std::mem::take(&mut content.children).into_iter().map(|child| skeleton_like(t, child).opacity(0.0)));
    }
    out.children(std::mem::take(&mut content.children).into_iter().map(|child| skeleton_like(t, child)))
}

/// A line's height as Rune lays it out.
fn line_height(style: &rune::TextStyle) -> f32 { if style.line_height > 0.0 { style.line_height } else { letters_height(style) } }

/// About the height of a line without extra space between the lines.
fn letters_height(style: &rune::TextStyle) -> f32 { style.size * 1.25 }

/// A block for each line of `style` that fits in the element's height. `trimmed`: the element doesn't have the space above its first
/// line and below its last one, as after `El::text_box_trim`.
fn bars(t: &Theme, style: &rune::TextStyle, trimmed: bool) -> El {
    let (metrics, color) = (t.extras.skeleton.metrics.clone(), t.extras.skeleton.colors.background);
    let line = line_height(style);
    let letters = letters_height(style).min(line);
    canvas_with(move |[w, h], scale| {
        let trim = if trimmed { line - letters } else { 0.0 };
        let lines = ((h + trim) / line).round().max(1.0);
        // What the element has of its first line, and so of its last one.
        let first = h - (lines - 1.0) * line;
        let snap = |v: f32| (v * scale).round() / scale;
        let height = snap(letters * metrics.line_fraction);
        (0..lines as usize).fold(Shape::new(), |shape, i| {
            let width = if i > 0 && i + 1 == lines as usize { snap(w * metrics.last_line_fraction) } else { w };
            let top = snap((first - height) / 2.0 + line * i as f32);
            shape.rounded_rect([0.0, top, width, height], metrics.corner_size.resolve(width, height), color)
        })
    })
}

/// Whether the content of a [`Loading`] is there, and how far the fade to it is.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct LoadingState(AnimatedSectionState);

impl LoadingState {
    pub fn new(loading: bool) -> Self { LoadingState(AnimatedSectionState::new(!loading)) }

    pub fn is_loading(&self) -> bool { !self.0.is_open() }

    /// `false` starts the fade to the content. `true` shows the skeleton at once, because the app may not have the content any more.
    pub fn set(&mut self, loading: bool) {
        if loading { self.0 = AnimatedSectionState::new(false) } else { self.0.set(true) }
    }

    /// Steps the fade to `clock`, the frame clock in seconds. Returns whether to build the view again, and when to poll next. Call it
    /// from the app's poll hook, as [`AnimatedSectionState::poll`].
    pub fn poll(&mut self, clock: f64) -> (bool, Option<f64>) { self.0.poll(clock) }

    /// How much of the content shows, from 0 to 1.
    pub fn shown(&self) -> f32 { self.0.shown() }
}

/// A place that shows a skeleton while its content loads, and then fades to the content. It is as wide as its parent.
pub struct Loading<'a> { key: UiKey, state: &'a LoadingState, label: String, background: Option<Color>, shimmer: bool }

impl<'a> Loading<'a> {
    pub fn new(key: impl Into<UiKey>, state: &'a LoadingState) -> Self {
        Self { key: key.into(), state, label: "Loading".to_owned(), background: None, shimmer: true }
    }

    /// What a screen reader says for the skeleton: "Loading", if the app sets nothing.
    pub fn label(mut self, label: impl Into<String>) -> Self { self.label = label.into(); self }

    /// The colour behind the skeleton: the theme's panel, if the app sets nothing. The shimmer has this colour, so that only the blocks
    /// change.
    pub fn background(mut self, color: Color) -> Self { self.background = Some(color); self }

    pub fn shimmer(mut self, on: bool) -> Self { self.shimmer = on; self }

    /// `skeleton` is built until the fade ends, and `content` from its start. With reduced motion, there is no shimmer and no fade.
    pub fn view<S>(self, cx: &Cx<S>, t: &Theme, skeleton: impl FnOnce() -> El, content: impl FnOnce() -> El) -> El {
        let key = self.key.as_str();
        let (skeleton_key, content_key) = (format!("{key}.skeleton"), format!("{key}.content"));
        let still = cx.is_reduced_motion();
        let shown = if self.state.is_loading() { 0.0 } else if still { 1.0 } else { self.state.shown() };
        let place = col().key(key).w_full().instant_changes();
        let layer = |key: &str, inner: El| col().key(key.to_owned()).w_full().child(inner);
        if shown >= 1.0 { return place.child(layer(&content_key, content())) }

        let blocks = col().w_full().a11y_hidden().clip_rounded(0.0).child(skeleton())
            .children((self.shimmer && !still).then(|| shimmer(t, self.background.unwrap_or(t.global_colors.panel_background))).flatten());
        let skeleton = layer(&skeleton_key, blocks).role("progressbar").label(self.label);
        if self.state.is_loading() { return place.busy(true).child(skeleton) }

        // The content has no size before its first layout. It can't be seen then.
        let scale = cx.env().scale;
        let height = |key: &str| cx.layout_size(key).map(|[_, h]| h);
        let from = height(&skeleton_key).unwrap_or(0.0);
        let to = height(&content_key).unwrap_or(from);
        place.h(((from + (to - from) * shown) * scale).round() / scale).clip_rounded(0.0).trace_name(super::animated_section::MOVING)
            .child(skeleton.absolute(0.0, 0.0).opacity(1.0 - shown).a11y_hidden())
            .child(layer(&content_key, content()).absolute(0.0, 0.0).opacity(shown))
    }
}

/// A soft band as wide as the skeleton, which goes over it from left to right. `None` if the style has no time for it.
fn shimmer(t: &Theme, background: Color) -> Option<El> {
    let style = &t.extras.skeleton;
    if style.shimmer_cycle_duration <= 0 { return None }
    let (clear, strong) = (background.alpha(0.0), background.alpha(style.metrics.shimmer_strength));
    let sweep = LoopSpec::slide(f64::from(style.shimmer_cycle_duration) / 1000.0, [-1.0, 0.0], [1.0, 0.0]).easing(Easing::LINEAR);
    Some(el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0)).pixel_snap(false)
        .linear_gradient(std::f32::consts::FRAC_PI_2, vec![(0.0, clear), (0.5, strong), (1.0, clear)]).looping(sweep))
}

#[cfg(test)]
#[path = "skeleton_tests.rs"]
mod tests;

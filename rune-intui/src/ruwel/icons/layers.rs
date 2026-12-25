//! Layered icons: several layers stacked in one icon, and the `box`, `row`, `column`, `spacer`,
//! nested `icon` and `shape` layers of the new icon API. This is how the IntelliJ Platform's
//! renderers compose layers in Jewel 0.45 (`DefaultIconRenderer`, `LayoutIconLayerRenderer`,
//! `NestedIconLayerRenderer`, `SpacerIconLayerRenderer` and `ShapeIconLayerRenderer` in
//! `platform/icons-impl`), which Jewel's standalone `Icon` uses too.
//!
//! An icon is laid out in two steps, as in the platform:
//!
//! 1. **Measure.** Every layer has a size in device pixels in the scaling it is in. A row adds its
//!    children's widths and takes the largest height, a column the other way round, a box and an
//!    icon take the largest of both. A layout's scale is part of the scaling of everything inside
//!    it, so its children are measured at the size they are drawn at.
//! 2. **Placement.** The icon gives every top-level layer a slot the size of the whole icon. A
//!    layer sits at its margins plus the offset of its context and, when it has an `align`, moves
//!    inside its slot. A row gives each child a slot as high as the row and moves the next child
//!    right by the space the previous one took; a column does the same downwards; a box gives
//!    each child its whole box. A fill cuts its content at its box.
//!
//! A layout or a nested icon passes its tint down to the images inside it, which can set their
//! own (`DefaultRenderingContext.adjustTo`). A stroke, a size variant policy and a forced theme are passed down the same way. The alpha of a
//! nested icon multiplies the alpha of everything in it. The alpha of a layout is not passed down.
//!
//! A shape is a filled circle or rectangle in a colour of its own: no tint and no alpha of its own
//! changes how it is painted. With a cutout margin a shape or an image first clears the layers
//! painted before it, a margin wider than itself, which is how a badge stands apart from the icon
//! under it (`IconDesigner.badge`). The icon is painted in a layer of its own, so a cutout shows
//! what is behind the icon, never a hole through it.

use super::layout::{Horizontal, IconAlign, IconLayout, IconScale, IconUnit, Scaling, SizeVariantPolicy, Vertical, round};
use super::animation::{AnimationFrame, steps};
use super::deferred::DeferredIcon;
use super::extend::{Custom, CustomLayer};
use super::paint::Tint;

/// One layer of an icon.
#[derive(Clone, Debug, PartialEq)]
pub enum IconLayer {
    /// `image(path, modifier)`: an icon file, at its own size (16 points when it has none).
    Image { path: String, layout: IconLayout },
    /// `icon(iconDescriptor { ... }, modifier)`: another layered icon, measured and drawn as a whole.
    Icon { layers: Vec<IconLayer>, layout: IconLayout },
    /// `box`, `row` or `column`.
    Layout { direction: Direction, children: Vec<IconLayer>, layout: IconLayout },
    /// `spacer(modifier)`: one point square, draws nothing.
    Spacer { layout: IconLayout },
    /// `shape(color, shape, modifier)`: a filled circle or rectangle. `color` is straight-alpha
    /// sRGB.
    Shape { color: [u8; 4], shape: Shape, layout: IconLayout },
    /// A layer the app paints itself (`icons::extend`): laid out by its own size, painted into its
    /// box.
    Custom { layer: Custom, layout: IconLayout },
    /// `animation(modifier) { frames }`: one frame at a time (`icons::animation`).
    Animation { frames: Vec<AnimationFrame>, layout: IconLayout },
    /// `icon(deferredIconDescriptor, modifier)`: a deferred icon, drawn as a nested icon of its
    /// placeholder until it is ready (`icons::deferred`).
    Deferred { icon: DeferredIcon, layout: IconLayout },
}

/// The shape of a shape layer (`Shape`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Shape {
    /// `circle(radius)`.
    Circle { radius: IconUnit },
    /// `rectangle(width, height)`.
    Rectangle { width: IconUnit, height: IconUnit },
}

impl Shape {
    /// `circle(radius)`.
    pub fn circle(radius: IconUnit) -> Shape { Shape::Circle { radius } }
    /// `rectangle(width, height)`.
    pub fn rectangle(width: IconUnit, height: IconUnit) -> Shape { Shape::Rectangle { width, height } }

    /// Its size before any modifier: twice the radius, or the rectangle's sides.
    fn size(self) -> (IconUnit, IconUnit) {
        match self {
            Shape::Circle { radius } => { let d = twice(radius); (d, d) }
            Shape::Rectangle { width, height } => (width, height),
        }
    }
}

/// `IconUnit.times(2)`.
fn twice(u: IconUnit) -> IconUnit { match u { IconUnit::Dp(v) => IconUnit::Dp(v * 2.0), IconUnit::Px(v) => IconUnit::Px(v * 2) } }

/// How a layout layer arranges its children (`LayoutIconLayer.LayoutDirection`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Direction { Row, Column, Box }

impl IconLayer {
    /// `image(path, modifier)`.
    pub fn image(path: impl Into<String>, layout: IconLayout) -> IconLayer { IconLayer::Image { path: path.into(), layout } }
    /// `iconKey(iconKey, modifier)`: the key's new-UI path as an image.
    pub fn key(key: super::IconKey, layout: IconLayout) -> IconLayer { IconLayer::image(key.new_ui_path(), layout) }
    /// `icon(iconDescriptor { layers }, modifier)`.
    pub fn icon(layout: IconLayout, layers: Vec<IconLayer>) -> IconLayer { IconLayer::Icon { layers, layout } }
    /// `row(modifier) { children }`.
    pub fn row(layout: IconLayout, children: Vec<IconLayer>) -> IconLayer { IconLayer::Layout { direction: Direction::Row, children, layout } }
    /// `column(modifier) { children }`.
    pub fn column(layout: IconLayout, children: Vec<IconLayer>) -> IconLayer { IconLayer::Layout { direction: Direction::Column, children, layout } }
    /// `box(modifier) { children }`.
    pub fn boxed(layout: IconLayout, children: Vec<IconLayer>) -> IconLayer { IconLayer::Layout { direction: Direction::Box, children, layout } }
    /// `spacer(modifier)`.
    pub fn spacer(layout: IconLayout) -> IconLayer { IconLayer::Spacer { layout } }
    /// `shape(color, shape, modifier)`.
    pub fn shape(color: [u8; 4], shape: Shape, layout: IconLayout) -> IconLayer { IconLayer::Shape { color, shape, layout } }
    /// A custom layer with its own renderer.
    pub fn custom(layer: impl CustomLayer + 'static, layout: IconLayout) -> IconLayer { IconLayer::Custom { layer: Custom::new(layer), layout } }
    /// `animation(modifier) { frames }`.
    pub fn animation(layout: IconLayout, frames: Vec<AnimationFrame>) -> IconLayer { IconLayer::Animation { frames, layout } }
    /// `icon(deferredIcon, modifier)`.
    pub fn deferred(icon: &DeferredIcon, layout: IconLayout) -> IconLayer { IconLayer::Deferred { icon: icon.clone(), layout } }
    /// `badge(color, shape, align, cutout, modifier)`: a shape aligned in its slot, clearing a
    /// margin of `cutout` around itself.
    pub fn badge(color: [u8; 4], shape: Shape, align: IconAlign, cutout: IconUnit, layout: IconLayout) -> IconLayer {
        IconLayer::shape(color, shape, layout.align(align).cutout(cutout))
    }
    /// `badge(color)` with the platform's defaults: a circle of radius 2.8 points at the top
    /// right, clearing 1.2 points around it.
    pub fn default_badge(color: [u8; 4]) -> IconLayer {
        let top_right = IconAlign { vertical: Vertical::Top, horizontal: Horizontal::Right };
        IconLayer::badge(color, Shape::circle(IconUnit::Dp(2.8)), top_right, IconUnit::Dp(1.2), IconLayout::new())
    }
}

/// `Dimensions.times`: a size times a factor, each side rounded.
fn times((w, h): (i32, i32), f: f32) -> (i32, i32) { (round(w as f32 * f), round(h as f32 * f)) }

/// The larger of each side.
fn larger((w, h): (i32, i32), (lw, lh): (i32, i32)) -> (i32, i32) { (w.max(lw), h.max(lh)) }

/// The part two rectangles share. It is empty, not negative, when they do not meet.
fn intersect([ax, ay, aw, ah]: [i32; 4], [bx, by, bw, bh]: [i32; 4]) -> [i32; 4] {
    let (x, y) = (ax.max(bx), ay.max(by));
    [x, y, ((ax + aw).min(bx + bw) - x).max(0), ((ay + ah).min(by + bh) - y).max(0)]
}

/// The measure of a scale without the margins (`ScaleMeasure`): the box the layer takes, the size
/// its content is drawn at, the scale of the content, and whether the content is cut at the box.
#[derive(Clone, Copy, Debug)]
struct Measure { bounds: (i32, i32), draw: (i32, i32), factor: f32, clips: bool }

/// `IconScale?.measureScale`. A factor scales a leaf after the rounding and measures a container
/// again. A fit or a fill scales the rounded content, unless a layer inside has an absolute area
/// and so does not follow the scale. Such a container is measured again. `clips` asks whether a
/// fitted container is cut, which takes another measure; without it `Measure::clips` is false there.
fn measure_scale(scale: Option<IconScale>, s: Scaling, clips: bool, container: bool, absolute_inside: bool, content: &dyn Fn(Scaling) -> (i32, i32)) -> Measure {
    let Some(scale) = scale else {
        let size = content(s);
        return Measure { bounds: size, draw: size, factor: 1.0, clips: false };
    };
    // A container inside scaled containers is measured once for each of them. So a constant factor
    // does not measure the original size, or each level would double the work of the ones inside.
    if let (IconScale::Factor(f), true) = (scale, container) {
        let (factor, draw) = (f as f32, content(s.nested(f as f32)));
        return Measure { bounds: draw, draw, factor, clips: false };
    }
    let original = content(s);
    let factor = scale.factor(s, original.0, original.1);
    let again = container && absolute_inside;
    let draw = if again { content(s.nested(factor)) } else { times(original, factor) };
    match scale {
        IconScale::Factor(_) => Measure { bounds: draw, draw, factor, clips: false },
        IconScale::FitArea { .. } => {
            // The rounding of the layers inside can make them larger than the scaled container.
            let clips = clips && container && !again && { let (w, h) = content(s.nested(factor)); w > draw.0 || h > draw.1 };
            Measure { bounds: draw, draw, factor, clips }
        }
        IconScale::FillArea { width, height, .. } => {
            let area = scale.area_scaling(s);
            Measure { bounds: (width.pixels(area), height.pixels(area)), draw, factor, clips: true }
        }
    }
}

/// `LayerLayout.Placement`: where a layer is drawn, the scale of its content, and the box its
/// content is cut at, if it is.
struct Placement { rect: [i32; 4], factor: f32, clip: Option<[i32; 4]> }

/// A painting context (`LayerPaintingContext`): the scaling, the offset a layer is placed from, the
/// slot it may align in, the box it is cut at, the alpha of the nested icons it is in, and the
/// alpha of the fade it is in.
#[derive(Clone, Copy, Debug)]
struct Ctx {
    scaling: Scaling, x: i32, y: i32, slot_width: Option<i32>, slot_height: Option<i32>,
    clip: Option<[i32; 4]>, alpha: f32, fade: Option<f32>,
}

impl Ctx {
    /// `createNestedLayer`: slots are not inherited, the scale multiplies the context scale, and
    /// the alpha stays.
    fn nested(&self, x: i32, y: i32, slot_width: Option<i32>, slot_height: Option<i32>, scale: f32) -> Ctx {
        Ctx { scaling: self.scaling.nested(scale), x, y, slot_width, slot_height, ..*self }
    }

    /// `withClip`: cut at `clip` too, if there is one.
    fn clipped(&self, clip: Option<[i32; 4]>) -> Ctx {
        Ctx { clip: match (self.clip, clip) { (Some(a), Some(b)) => Some(intersect(a, b)), (a, b) => a.or(b) }, ..*self }
    }
}

/// A layer with its modifiers and what it draws (an `IconLayerRenderer`).
#[derive(Clone, Debug)]
struct Node { layout: IconLayout, kind: Kind }

impl Node {
    /// The size of the content in `s`, before the layer's scale and margins.
    fn content(&self, s: Scaling) -> (i32, i32) {
        #[cfg(test)]
        tests::MEASURES.set(tests::MEASURES.get() + 1);
        match &self.kind {
            Kind::Image(_, size) | Kind::Shape(_, _, size) | Kind::Custom(_, size) => (size.0.pixels(s).max(0), size.1.pixels(s).max(0)),
            Kind::Spacer => { let one = IconUnit::Dp(1.0).pixels(s); (one, one) }
            Kind::Icon(layers) | Kind::Deferred(_, layers, _) => used(layers, s),
            Kind::Animation(frames, _) => frames.iter().map(|f| used(f, s)).fold((0, 0), larger),
            Kind::Layout(direction, children) => children.iter().map(|c| c.consumed(s)).fold((0, 0), |(w, h), (cw, ch)| match direction {
                Direction::Row => (w + cw, h.max(ch)),
                Direction::Column => (w.max(cw), h + ch),
                Direction::Box => (w.max(cw), h.max(ch)),
            }),
        }
    }

    /// The layers inside this one; none for a leaf.
    fn children(&self) -> Option<Vec<&Node>> {
        match &self.kind {
            Kind::Icon(l) | Kind::Deferred(_, l, _) | Kind::Layout(_, l) => Some(l.iter().collect()),
            Kind::Animation(frames, _) => Some(frames.iter().flatten().collect()),
            Kind::Image(..) | Kind::Shape(..) | Kind::Custom(..) | Kind::Spacer => None,
        }
    }

    /// `LayerLayout.hasNonRelativeScale`: whether this layer or one inside it has an absolute area.
    fn absolute(&self) -> bool { self.layout.scale.is_some_and(|s| s.absolute()) || self.children().is_some_and(|c| c.iter().any(|n| n.absolute())) }

    /// `LayerLayout.measure`, without the margins.
    fn measure(&self, s: Scaling, clips: bool) -> Measure {
        let children = self.children();
        let absolute = children.as_ref().is_some_and(|c| c.iter().any(|n| n.absolute()));
        measure_scale(self.layout.scale, s, clips, children.is_some(), absolute, &|s| self.content(s))
    }

    /// `LayerLayout.consumedSpace`: the box and the margins.
    fn consumed(&self, s: Scaling) -> (i32, i32) {
        let ([l, t, r, b], (w, h)) = (self.layout.margins().map(|m| m.pixels(s)), self.measure(s, false).bounds);
        (l + w + r, t + h + b)
    }

    /// `LayerLayout.placement`.
    fn placement(&self, c: &Ctx) -> Placement {
        let m = self.measure(c.scaling, true);
        let [l, t, r, b] = self.layout.margins().map(|m| m.pixels(c.scaling));
        let (w, h) = m.bounds;
        // Integer offsets inside the slot, only along the sides that have one.
        let (mut dx, mut dy) = (0, 0);
        if let Some(a) = self.layout.align {
            if let Some(sh) = c.slot_height.filter(|&v| v > 0) {
                dy = match a.vertical { Vertical::Center => sh / 2 - h / 2 - t, Vertical::Bottom => sh - t - b - h, Vertical::Top => 0 };
            }
            if let Some(sw) = c.slot_width.filter(|&v| v > 0) {
                dx = match a.horizontal { Horizontal::Center => sw / 2 - w / 2 - l, Horizontal::Right => sw - l - r - w, Horizontal::Left => 0 };
            }
        }
        let (x, y, (dw, dh)) = (l + c.x + dx, t + c.y + dy, m.draw);
        Placement { rect: [x + (w - dw) / 2, y + (h - dh) / 2, dw, dh], factor: m.factor, clip: m.clips.then_some([x, y, w, h]) }
    }
}

#[derive(Clone, Debug)]
enum Kind {
    Image(String, (IconUnit, IconUnit)), Spacer, Layout(Direction, Vec<Node>), Icon(Vec<Node>),
    Shape([u8; 4], Shape, (IconUnit, IconUnit)), Custom(Custom, (IconUnit, IconUnit)),
    /// Every frame's layers (for the space), and the frame shown with its fade alpha.
    Animation(Vec<Vec<Node>>, Option<(usize, Option<f32>)>),
    /// A deferred icon and the layers it draws now.
    Deferred(DeferredIcon, Vec<Node>, bool),
}

/// What one painted layer puts down, in device pixels from the icon's top-left corner.
#[derive(Clone, Debug, PartialEq)]
pub enum Ink {
    /// An icon file, drawn into the layer's box.
    Image(String),
    /// A filled circle, and the circle it first clears when it has a cutout margin.
    Circle { color: [u8; 4], center: [i32; 2], radius: f32, clear: Option<f32> },
    /// A filled rectangle (the layer's box), and the rectangle it first clears.
    Rect { color: [u8; 4], clear: Option<[i32; 4]> },
    /// A custom layer, painted into the layer's box.
    Custom(Custom),
}

impl Ink {
    pub fn is_shape(&self) -> bool { matches!(self, Ink::Circle { .. } | Ink::Rect { .. }) }
    /// A shape, which may clear what is under it, or a custom layer.
    fn needs_canvas(&self) -> bool { !matches!(self, Ink::Image(_)) }
}

/// One painted layer of a laid-out icon: what it paints, its layout modifiers (with any tint
/// passed down) and its box in device pixels from the icon's top-left corner. The platform
/// multiplies the alpha of each drawing call by its layer's alpha (`ComposeLayerPaintingContext`),
/// so the alpha of a nested icon and a fade apply to each layer on its own.
#[derive(Clone, Debug, PartialEq)]
pub struct Drawn {
    pub ink: Ink,
    pub layout: IconLayout,
    pub rect: [i32; 4],
    /// The rectangle an image with a cutout margin first clears.
    pub clear: Option<[i32; 4]>,
    /// The box the layer is cut at, if it is.
    pub clip: Option<[i32; 4]>,
    /// The box its cutout is cut at. The layer's own fill does not cut it.
    pub clear_clip: Option<[i32; 4]>,
    /// The alpha of the nested icons the layer is in.
    pub alpha: f32,
    /// The alpha of the fade the layer is drawn in, if any.
    pub fade: Option<f32>,
    /// The scale of what the layer is in: the whole icon and its layouts and nested icons.
    pub context: f32,
}

impl Drawn {
    /// The alpha the drawing calls of this layer are multiplied by.
    pub fn opacity(&self) -> f32 { self.alpha * self.fade.unwrap_or(1.0) }

    /// Whether the icon must be painted whole on the CPU: it has a shape, a custom layer or a
    /// cutout, or this layer is faded or cut.
    pub fn needs_canvas(&self) -> bool {
        self.ink.needs_canvas() || self.clear.is_some() || self.opacity() != 1.0 || self.clip.is_some_and(|c| intersect(c, self.rect) != self.rect)
    }
}

/// The size in points an image of `base` points is drawn at, in `w` by `h` device pixels
/// (`SizeVariants.paintedSize`). An image drawn at its own size times `context` has that size before
/// it is rounded to pixels; any other takes it from its pixels.
fn painted_size(base: (f64, f64), [_, _, w, h]: [i32; 4], density: f32, context: f32) -> (f64, f64) {
    let (density, context) = (density as f64, context as f64);
    let exact = (base.0.round() * context, base.1.round() * context);
    let px = |v: f64| (v * density + 0.5).floor() as i32;
    if (px(exact.0), px(exact.1)) == (w, h) { exact } else { (w as f64 / density, h as f64 / density) }
}

/// The size variant (`@WxH`) an image reads with the `Exact` policy (`SizeVariants`): the size in
/// points it is drawn at, when both sides are whole numbers and it is not the image's own size.
pub(super) fn size_variant(base: (f64, f64), rect: [i32; 4], density: f32, context: f32) -> Option<(u32, u32)> {
    let (dw, dh) = painted_size(base, rect, density, context);
    let base = (base.0.round(), base.1.round());
    let whole = |v: f64| ((v - v.round()).abs() <= 0.01 && v.round() > 0.0).then(|| v.round());
    let size = (whole(dw)?, whole(dh)?);
    (size != base).then_some((size.0 as u32, size.1 as u32))
}

/// The size variants an image may read with the `Fitting` policy, the largest first
/// (`SizeVariants.fitting`): those with its proportions that are larger than its own size and no
/// larger than the size it is drawn at. The platform looks for 64 at most.
pub(super) fn fitting_sizes(base: (f64, f64), rect: [i32; 4], density: f32, context: f32) -> Vec<(u32, u32)> {
    let (dw, dh) = painted_size(base, rect, density, context);
    let (dw, dh) = ((dw + 0.01).floor() as u32, (dh + 0.01).floor() as u32);
    let (bw, bh) = (base.0.round() as u32, base.1.round() as u32);
    if bw == 0 || bh == 0 { return Vec::new() }
    (bw + 1..=dw).rev()
        .map(|w| (w, (w as f64 * bh as f64 / bw as f64).round() as u32))
        .filter(|&(_, h)| h > bh && h <= dh).take(64).collect()
}

/// A laid-out icon: its size in device pixels, its painted layers in painting order, and the
/// deferred icons it drew that are not ready yet.
#[derive(Clone, Debug, PartialEq)]
pub struct Composed { pub width: i32, pub height: i32, pub drawn: Vec<Drawn>, pub pending: Vec<DeferredIcon> }

/// What a laid-out icon shows at this moment: the step of each animation and the layers of each
/// deferred icon. `Icons` answers from its clock; [`Still`] answers for time 0.
pub trait Live {
    /// The frame an animation shows now, and its fade alpha; None when it has no steps.
    fn animation(&self, frames: &[AnimationFrame]) -> Option<(usize, Option<f32>)>;
    /// The layers a deferred icon draws now, and whether they are its result.
    fn deferred(&self, icon: &DeferredIcon) -> (Option<Vec<IconLayer>>, bool) { icon.read() }
}

/// Every animation at its first draw, and deferred icons as they are.
pub struct Still;
impl Live for Still {
    fn animation(&self, frames: &[AnimationFrame]) -> Option<(usize, Option<f32>)> {
        steps(frames).first().map(|s| (s.frame(), s.alpha(0.0)))
    }
}

/// What painting a laid-out icon puts out.
struct Out { drawn: Vec<Drawn>, pending: Vec<DeferredIcon> }

/// The image modifiers a layout or nested icon passes down to the images inside it.
#[derive(Clone, Copy, Default)]
struct Inherited { tint: Option<Tint>, stroke: Option<[u8; 4]>, size_variants: Option<SizeVariantPolicy>, dark: Option<bool> }

impl Inherited {
    /// The modifiers `layout` passes on: its own where it sets them, else those it was given.
    fn through(self, layout: &IconLayout) -> Inherited {
        Inherited {
            tint: layout.tint.or(self.tint), stroke: layout.stroke.or(self.stroke),
            size_variants: layout.size_variants.or(self.size_variants), dark: layout.dark.or(self.dark),
        }
    }
}

/// An image file's own size in points, by its path and whether the layer forces its dark file (true)
/// or its light one (false).
pub type SizeOf<'a> = dyn Fn(&str, Option<bool>) -> (f64, f64) + 'a;

/// The layout node of `layer`. `visible` is false inside an animation frame that does not show: such
/// a frame is measured, but the animations in it do not move on and ask for no draw, as the platform
/// only moves an animation on when it draws it.
fn build(layer: &IconLayer, inherited: Inherited, size_of: &SizeOf, live: &dyn Live, visible: bool) -> Node {
    match layer {
        IconLayer::Image { path, layout } => {
            let Inherited { tint, stroke, size_variants, dark } = inherited.through(layout);
            let layout = IconLayout { tint, stroke, size_variants, dark, ..*layout };
            let (w, h) = size_of(path, layout.dark);
            Node { layout, kind: Kind::Image(path.clone(), (IconUnit::Dp(w), IconUnit::Dp(h))) }
        }
        IconLayer::Spacer { layout } => Node { layout: *layout, kind: Kind::Spacer },
        IconLayer::Shape { color, shape, layout } => Node { layout: *layout, kind: Kind::Shape(*color, *shape, shape.size()) },
        IconLayer::Animation { frames, layout } => {
            let shown = if visible { live.animation(frames) } else { None };
            let nodes: Vec<Vec<Node>> = frames.iter().enumerate().map(|(i, f)| {
                let drawn = visible && shown.is_some_and(|(frame, _)| frame == i);
                f.layers.iter().map(|c| build(c, inherited.through(layout), size_of, live, drawn)).collect()
            }).collect();
            Node { layout: *layout, kind: Kind::Animation(nodes, shown) }
        }
        IconLayer::Deferred { icon, layout } => {
            let (layers, ready) = live.deferred(icon);
            let children: Vec<Node> = layers.unwrap_or_default().iter().map(|c| build(c, inherited.through(layout), size_of, live, visible)).collect();
            Node { layout: *layout, kind: Kind::Deferred(icon.clone(), children, ready) }
        }
        IconLayer::Custom { layer, layout } => Node { layout: *layout, kind: Kind::Custom(layer.clone(), layer.0.size()) },
        IconLayer::Layout { direction, children, layout } => {
            let children: Vec<Node> = children.iter().map(|c| build(c, inherited.through(layout), size_of, live, visible)).collect();
            Node { layout: *layout, kind: Kind::Layout(*direction, children) }
        }
        IconLayer::Icon { layers, layout } => {
            let children: Vec<Node> = layers.iter().map(|c| build(c, inherited.through(layout), size_of, live, visible)).collect();
            Node { layout: *layout, kind: Kind::Icon(children) }
        }
    }
}

/// `DefaultIconRenderer.usedDimensions`: the largest space a layer takes.
fn used(layers: &[Node], s: Scaling) -> (i32, i32) { layers.iter().map(|l| l.consumed(s)).fold((0, 0), larger) }

/// `DefaultIconRenderer.render`: every layer in a slot the size of the whole icon.
fn render_icon(layers: &[Node], c: &Ctx, out: &mut Out) {
    let (w, h) = used(layers, c.scaling);
    for layer in layers { render(layer, &c.nested(c.x, c.y, Some(w), Some(h), 1.0), out) }
}

fn render(node: &Node, c: &Ctx, out: &mut Out) {
    if matches!(node.kind, Kind::Spacer) { return }
    let p = node.placement(c);
    let [x, y, w, h] = p.rect;
    let inner = c.clipped(p.clip);
    let drawn = |ink, rect, clear| Drawn { ink, layout: node.layout, rect, clear, clip: inner.clip, clear_clip: c.clip, alpha: c.alpha, fade: c.fade, context: c.scaling.context };
    let margin = node.layout.cutout.map_or(0.0, |u| u.fractional(c.scaling));
    match &node.kind {
        Kind::Spacer => {}
        Kind::Image(path, _) => {
            // An image that draws nothing clears nothing.
            let clear = if w > 0 && h > 0 { cutout(p.rect, margin) } else { None };
            out.drawn.push(drawn(Ink::Image(path.clone()), p.rect, clear));
        }
        Kind::Custom(layer, _) => out.drawn.push(drawn(Ink::Custom(layer.clone()), p.rect, None)),
        // `ShapeIconLayerRenderer.render`. A circle is centred a rounded radius from its corner; its
        // cutout widens the radius by the rounded margin (any margin but zero).
        Kind::Shape(color, Shape::Circle { radius }, _) => {
            let radius = radius.fractional(c.scaling) * p.factor;
            let rr = round(radius);
            let clear = (margin != 0.0).then(|| radius + round(margin) as f32);
            out.drawn.push(drawn(Ink::Circle { color: *color, center: [x + rr, y + rr], radius, clear }, [x, y, 2 * rr, 2 * rr], None));
        }
        Kind::Shape(color, Shape::Rectangle { .. }, _) =>
            out.drawn.push(drawn(Ink::Rect { color: *color, clear: cutout(p.rect, margin) }, p.rect, None)),
        Kind::Icon(layers) => render_icon(layers, &nested_icon(node, &inner, &p), out),
        Kind::Deferred(icon, layers, ready) => {
            // `DefaultDeferredIconRenderer.render`: each draw before it is done asks for the work.
            // Judged by what this draw read: if the result lands after the placeholder was read,
            // the window still waits for it and so hears that it is ready.
            if !ready && !out.pending.contains(icon) { out.pending.push(icon.clone()) }
            render_icon(layers, &nested_icon(node, &inner, &p), out);
        }
        Kind::Animation(frames, shown) => {
            let Some((frame, alpha)) = *shown else { return };
            // A fade draws the frame in a nested layer with its alpha, in the same slot.
            let fade = match (c.fade, alpha) { (Some(a), Some(b)) => Some(a * b), (a, b) => a.or(b) };
            let ctx = Ctx { fade, ..inner.nested(x, y, Some(w), Some(h), p.factor) };
            for layer in &frames[frame] { render(layer, &ctx, out) }
        }
        Kind::Layout(direction, children) => {
            let mut offset = 0;
            for child in children {
                let nested = match direction {
                    Direction::Row => inner.nested(x + offset, y, None, Some(h), p.factor),
                    Direction::Column => inner.nested(x, y + offset, Some(w), None, p.factor),
                    Direction::Box => inner.nested(x, y, Some(w), Some(h), p.factor),
                };
                render(child, &nested, out);
                let (cw, ch) = child.consumed(nested.scaling);
                offset += match direction { Direction::Row => cw, Direction::Column => ch, Direction::Box => 0 };
            }
        }
    }
}

/// The context of the layers of a nested icon, which its alpha reaches.
fn nested_icon(node: &Node, c: &Ctx, p: &Placement) -> Ctx {
    Ctx { alpha: c.alpha * node.layout.alpha.unwrap_or(1.0), ..c.nested(p.rect[0], p.rect[1], None, None, p.factor) }
}

/// `clearCutout`: `rect` grown by the rounded margin on the left and top and by the rounded double
/// margin in all. Only a positive margin clears.
fn cutout([x, y, w, h]: [i32; 4], margin: f32) -> Option<[i32; 4]> {
    let (m, m2) = (round(margin), round(margin + margin));
    (margin > 0.0).then_some([x - m, y - m, w + m2, h + m2])
}

/// Lays out an icon made of `layers` on a display of `density`, with `icon_scale` passed to the
/// whole icon (`Scaling.resolve`, then `DefaultIconRenderer.render`, as Jewel's `Icon` draws).
/// `size_of` gives an image file's own size in points.
pub fn compose(layers: &[IconLayer], density: f32, icon_scale: Option<IconScale>, size_of: &SizeOf) -> Composed {
    compose_live(layers, density, icon_scale, size_of, &Still)
}

/// [`compose`] at a moment `live` describes: which frame each animation shows and what each
/// deferred icon draws.
pub fn compose_live(layers: &[IconLayer], density: f32, icon_scale: Option<IconScale>, size_of: &SizeOf, live: &dyn Live) -> Composed {
    let nodes: Vec<Node> = layers.iter().map(|l| build(l, Inherited::default(), size_of, live, true)).collect();
    // A factor is part of the scaling of the whole icon. An area is measured as a layer's scale is,
    // and a fill centres the content in it.
    let (scaling, m) = match icon_scale {
        Some(IconScale::Factor(f)) => {
            let s = Scaling { density, context: f as f32, icon: f as f32 };
            let size = used(&nodes, s);
            (s, Measure { bounds: size, draw: size, factor: 1.0, clips: false })
        }
        _ => {
            let s = Scaling { density, context: 1.0, icon: 1.0 };
            let m = measure_scale(icon_scale, s, true, true, nodes.iter().any(|n| n.absolute()), &|s| used(&nodes, s));
            (s.nested(m.factor), m)
        }
    };
    let (width, height) = m.bounds;
    let root = Ctx { scaling, x: (width - m.draw.0) / 2, y: (height - m.draw.1) / 2, slot_width: None, slot_height: None, clip: None, alpha: 1.0, fade: None };
    let mut out = Out { drawn: Vec::new(), pending: Vec::new() };
    render_icon(&nodes, &root, &mut out);
    Composed { width, height, drawn: out.drawn, pending: out.pending }
}

#[cfg(test)]
mod tests {
    use super::*;
    use IconUnit::{Dp, Px};

    thread_local! {
        /// How many times this thread measured a layer's content.
        pub(super) static MEASURES: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    }

    const A: &str = "a.svg";
    const B: &str = "b.svg";
    /// `a.svg` is 16 points square, `b.svg` 8.
    #[test]
    fn a_size_variant_needs_a_whole_size_other_than_the_images_own() {
        let v = |px, density, context| size_variant((16.0, 16.0), [0, 0, px, px], density, context);
        assert_eq!(v(40, 2.0, 1.25), Some((20, 20)));
        assert_eq!(v(25, 1.25, 1.25), Some((20, 20)));
        assert_eq!(v(40, 2.0, 1.0), Some((20, 20)), "a scale of the image's own reads the size from the pixels");
        assert_eq!(v(32, 2.0, 1.0), None, "its own size");
        assert_eq!(v(20, 1.0, 1.26), None, "20.16 pt, which rounds to 20 px, is not 20 pt");
        assert_eq!(v(41, 2.0, 1.0), None);
        assert_eq!(size_variant((16.0, 16.0), [0, 0, 20, 16], 1.0, 1.0), Some((20, 16)));
    }

    #[test]
    fn a_fitting_variant_keeps_the_images_proportions() {
        let sizes = |base, w, h| fitting_sizes(base, [0, 0, w, h], 2.0, 1.0);
        assert_eq!(sizes((16.0, 8.0), 40, 20), [(20, 10), (19, 10), (18, 9), (17, 9)]);
        assert_eq!(sizes((16.0, 8.0), 40, 18), [(18, 9), (17, 9)], "no higher than the image is drawn");
        assert_eq!(sizes((16.0, 16.0), 35, 35), [(17, 17)], "17.5 pt");
        assert_eq!(sizes((16.0, 16.0), 32, 32), []);
    }

    fn size_of(path: &str, _: Option<bool>) -> (f64, f64) { if path == B { (8.0, 8.0) } else { (16.0, 16.0) } }
    fn rects(c: &Composed) -> Vec<[i32; 4]> { c.drawn.iter().map(|d| d.rect).collect() }
    fn img(path: &str) -> IconLayer { IconLayer::image(path, IconLayout::new()) }
    fn aligned(path: &str, vertical: Vertical, horizontal: Horizontal) -> IconLayer {
        IconLayer::image(path, IconLayout::new().align(super::super::IconAlign { vertical, horizontal }))
    }

    #[test]
    fn a_row_adds_the_rounded_sizes_of_its_children() {
        // 1 dp at 1.5x is 2 px (1.5 rounds up), so three spacers are 6 px, not 4.5.
        let row = IconLayer::row(IconLayout::new().margin(Px(3), Px(0), Px(0), Px(0)), (0..3).map(|_| IconLayer::spacer(IconLayout::new())).collect());
        let c = compose(&[row], 1.5, None, &size_of);
        assert_eq!((c.width, c.height), (9, 2));
    }

    #[test]
    fn top_level_layers_stack_in_a_slot_the_size_of_the_icon() {
        // The icon is as big as its largest layer; the small one aligns inside that slot.
        let c = compose(&[img(A), aligned(B, Vertical::Bottom, Horizontal::Right)], 2.0, None, &size_of);
        assert_eq!((c.width, c.height), (32, 32));
        assert_eq!(rects(&c), [[0, 0, 32, 32], [16, 16, 16, 16]]);
        let c = compose(&[img(A), aligned(B, Vertical::Center, Horizontal::Center)], 1.0, None, &size_of);
        assert_eq!(rects(&c)[1], [4, 4, 8, 8]);
    }

    #[test]
    fn a_single_layer_aligns_in_its_own_space() {
        // The slot is the layer's own space, so align moves it only where that is larger than its
        // box: here uneven margins centred. A fit takes the size of its image, so nothing moves.
        let fit = IconLayout::new().scale(IconScale::FitArea { width: Dp(24.0), height: Dp(16.0), relative: true, upscale: true, downscale: true });
        let center = super::super::IconAlign { vertical: Vertical::Center, horizontal: Horizontal::Center };
        let c = compose(&[IconLayer::image(A, fit.align(center))], 1.0, None, &size_of);
        assert_eq!((c.width, c.height, rects(&c)), (16, 16, vec![[0, 0, 16, 16]]));
        let uneven = IconLayout::new().margin(Dp(2.0), Dp(0.0), Dp(6.0), Dp(0.0)).align(center);
        assert_eq!(rects(&compose(&[IconLayer::image(A, uneven)], 1.0, None, &size_of)), [[4, 0, 16, 16]]);
        // Bottom-right keeps the far margins, which the space already holds: nothing moves.
        let br = IconLayout::new().margin(Dp(2.0), Dp(2.0), Dp(2.0), Dp(2.0))
            .align(super::super::IconAlign { vertical: Vertical::Bottom, horizontal: Horizontal::Right });
        assert_eq!(rects(&compose(&[IconLayer::image(A, br)], 2.0, None, &size_of)), [[4, 4, 32, 32]]);
    }

    #[test]
    fn a_row_adds_widths_and_gives_each_child_a_slot_as_high_as_the_row() {
        let row = IconLayer::row(IconLayout::new(), vec![img(A), IconLayer::spacer(IconLayout::new()), aligned(B, Vertical::Bottom, Horizontal::Right)]);
        let c = compose(&[row], 2.0, None, &size_of);
        // 32 + 2 + 16 px wide, as high as the tallest child. The child has no slot width, so
        // Right does nothing; Bottom moves it down to the row's bottom.
        assert_eq!((c.width, c.height), (50, 32));
        assert_eq!(rects(&c), [[0, 0, 32, 32], [34, 16, 16, 16]]);
    }

    #[test]
    fn a_column_adds_heights_and_gives_each_child_a_slot_as_wide_as_the_column() {
        let col = IconLayer::column(IconLayout::new(), vec![img(A), aligned(B, Vertical::Bottom, Horizontal::Center)]);
        let c = compose(&[col], 1.0, None, &size_of);
        assert_eq!((c.width, c.height), (16, 24));
        assert_eq!(rects(&c), [[0, 0, 16, 16], [4, 16, 8, 8]]);
    }

    #[test]
    fn a_box_stacks_its_children_in_its_own_box() {
        let m = IconLayout::new().margin(Dp(1.0), Dp(1.0), Dp(1.0), Dp(1.0));
        let bx = IconLayer::boxed(m, vec![img(A), aligned(B, Vertical::Top, Horizontal::Right)]);
        let c = compose(&[bx], 1.0, None, &size_of);
        // The box sits at its margins; its children are placed from the box's corner.
        assert_eq!((c.width, c.height), (18, 18));
        assert_eq!(rects(&c), [[1, 1, 16, 16], [9, 1, 8, 8]]);
    }

    #[test]
    fn a_layout_scale_multiplies_the_scale_of_its_children() {
        let row = IconLayer::row(IconLayout::new().scale(IconScale::Factor(0.5)), vec![img(A), img(A)]);
        let c = compose(&[row], 2.0, None, &size_of);
        // The children are measured and drawn at half size, side by side.
        assert_eq!((c.width, c.height), (32, 16));
        assert_eq!(rects(&c), [[0, 0, 16, 16], [16, 0, 16, 16]]);
    }

    #[test]
    fn nested_scales_do_not_double_the_measuring() {
        let fit = IconScale::FitArea { width: Dp(16.0), height: Dp(16.0), relative: true, upscale: true, downscale: true };
        for scale in [IconScale::Factor(1.0), fit] {
            let nested = (0..16).fold(img(A), |inner, _| IconLayer::boxed(IconLayout::new().scale(scale), vec![inner]));
            MEASURES.set(0);
            let c = compose(&[nested], 1.0, None, &size_of);
            assert_eq!(rects(&c), [[0, 0, 16, 16]]);
            // Twice as many for each level would be more than 65,000.
            assert!(MEASURES.get() < 1000, "{scale:?}: {} measures", MEASURES.get());
        }
    }

    #[test]
    fn a_nested_icon_is_measured_and_placed_as_a_whole() {
        let inner = IconLayer::icon(IconLayout::new().margin(Dp(2.0), Dp(2.0), Dp(0.0), Dp(0.0)), vec![img(A), aligned(B, Vertical::Bottom, Horizontal::Right)]);
        let c = compose(&[inner], 2.0, None, &size_of);
        assert_eq!((c.width, c.height), (36, 36));
        // The nested icon gives its own layers a slot of its size, from its corner.
        assert_eq!(rects(&c), [[4, 4, 32, 32], [20, 20, 16, 16]]);
    }

    #[test]
    fn an_icon_scale_scales_slots_and_offsets() {
        let row = IconLayer::row(IconLayout::new(), vec![img(B), img(B)]);
        // At 1.25x with a factor of 1.5: 10 + 10 px, times 1.5 is 30; children 15 px apart.
        let c = compose(&[row], 1.25, Some(IconScale::Factor(1.5)), &size_of);
        assert_eq!((c.width, c.height), (30, 15));
        assert_eq!(rects(&c), [[0, 0, 15, 15], [15, 0, 15, 15]]);
    }

    #[test]
    fn a_layout_stroke_reaches_its_images_unless_they_set_their_own() {
        let (orange, blue) = ([0xE0, 0x88, 0x55, 0xFF], [0x35, 0x74, 0xF0, 0xFF]);
        let row = IconLayer::row(IconLayout::new().stroke(orange), vec![img(A), IconLayer::image(B, IconLayout::new().stroke(blue))]);
        let c = compose(&[IconLayer::icon(IconLayout::new(), vec![row])], 1.0, None, &size_of);
        assert_eq!(c.drawn.iter().map(|d| d.layout.stroke).collect::<Vec<_>>(), [Some(orange), Some(blue)]);
    }

    #[test]
    fn a_layout_tint_reaches_its_images_unless_they_set_their_own() {
        let red = Tint::hex("#DB3B4B", super::super::BlendMode::SrcIn).unwrap();
        let blue = Tint::hex("#3574F0", super::super::BlendMode::SrcIn).unwrap();
        let row = IconLayer::row(IconLayout::new().tint(red).alpha(0.5), vec![img(A), IconLayer::image(B, IconLayout::new().tint(blue))]);
        let c = compose(&[row], 1.0, None, &size_of);
        assert_eq!(c.drawn.iter().map(|d| d.layout.tint).collect::<Vec<_>>(), [Some(red), Some(blue)]);
        assert!(c.drawn.iter().all(|d| d.layout.alpha.is_none()), "alpha is not passed down");
    }

    const RED: [u8; 4] = [0xDB, 0x3B, 0x4B, 0xFF];

    #[test]
    fn a_badge_sits_top_right_and_clears_a_rounded_margin_around_itself() {
        let c = compose(&[img(A), IconLayer::default_badge(RED)], 2.0, None, &size_of);
        // 2.8 points of radius is 5.6 px: the shape takes 11 px, so Right moves it to 32 - 11.
        // Its centre is a rounded 6 px from that corner; the 2.4 px cutout rounds to 2.
        assert_eq!((c.width, c.height), (32, 32));
        assert_eq!(c.drawn[1].ink, Ink::Circle { color: RED, center: [27, 6], radius: 5.6, clear: Some(7.6) });
    }

    #[test]
    fn a_rectangle_clears_its_rounded_margin_on_each_side() {
        let shape = |cutout: f64| IconLayer::shape(RED, Shape::rectangle(Dp(4.0), Dp(2.0)), IconLayout::new().margin(Dp(2.0), Dp(2.0), Dp(0.0), Dp(0.0)).cutout(Dp(cutout)));
        // At 1.5x: 6 x 3 px at (3, 3). A 1.5 px margin rounds to 2 on the left and top, and the
        // double margin, 3 px, is what the rectangle grows by in all.
        let c = compose(&[img(A), shape(1.0)], 1.5, None, &size_of);
        assert_eq!(c.drawn[1].ink, Ink::Rect { color: RED, clear: Some([1, 1, 9, 6]) });
        assert_eq!(c.drawn[1].rect, [3, 3, 6, 3]);
        // A rectangle clears only for a positive margin, a circle for any margin but zero.
        assert_eq!(compose(&[shape(-1.0)], 1.0, None, &size_of).drawn[0].ink, Ink::Rect { color: RED, clear: None });
        let circle = |cutout: f64| IconLayer::shape(RED, Shape::circle(Dp(3.0)), IconLayout::new().cutout(Dp(cutout)));
        assert!(matches!(compose(&[circle(-1.0)], 1.0, None, &size_of).drawn[0].ink, Ink::Circle { clear: Some(2.0), .. }));
        assert!(matches!(compose(&[circle(0.0)], 1.0, None, &size_of).drawn[0].ink, Ink::Circle { clear: None, .. }));
    }

    #[test]
    fn a_shape_ignores_tint_and_alpha_but_follows_its_scale() {
        let blue = Tint::hex("#3574F0", super::super::BlendMode::SrcIn).unwrap();
        let scaled = IconLayout::new().scale(IconScale::Factor(2.0)).alpha(0.5);
        let row = IconLayer::row(IconLayout::new().tint(blue), vec![
            IconLayer::shape(RED, Shape::rectangle(Dp(4.0), Dp(4.0)), scaled), IconLayer::shape(RED, Shape::circle(Dp(2.0)), scaled), img(B)]);
        let c = compose(&[row], 1.0, None, &size_of);
        assert_eq!((c.width, c.height), (24, 8));
        assert_eq!((c.drawn[0].rect, c.drawn[0].layout.tint, c.drawn[0].opacity()), ([0, 0, 8, 8], None, 1.0));
        assert_eq!(c.drawn[1].ink, Ink::Circle { color: RED, center: [12, 4], radius: 4.0, clear: None });
        assert_eq!(c.drawn[2].rect, [16, 0, 8, 8]);
    }

    #[test]
    fn an_image_clears_its_cutout_margin() {
        let at = |cutout: f64| IconLayer::image(B, IconLayout::new().margin(Dp(4.0), Dp(4.0), Dp(0.0), Dp(0.0)).cutout(Dp(cutout)));
        let c = compose(&[img(A), at(1.0)], 2.0, None, &size_of);
        assert_eq!((c.drawn[1].rect, c.drawn[1].clear), ([8, 8, 16, 16], Some([6, 6, 20, 20])));
        assert!(c.drawn[1].needs_canvas() && !c.drawn[0].needs_canvas());
        assert_eq!(compose(&[at(-1.0)], 2.0, None, &size_of).drawn[0].clear, None);
    }

    #[test]
    fn a_fill_cuts_the_layer_at_its_box_but_not_its_cutout() {
        let fill = IconLayout::new().scale(IconScale::FillArea { width: Dp(16.0), height: Dp(8.0), relative: true }).cutout(Dp(1.0));
        let c = compose(&[img(A), IconLayer::shape(RED, Shape::rectangle(Dp(8.0), Dp(8.0)), fill)], 1.0, None, &size_of);
        let d = &c.drawn[1];
        assert_eq!((d.rect, d.clip, d.clear_clip), ([0, -4, 16, 16], Some([0, 0, 16, 8]), None));
        assert_eq!(d.ink, Ink::Rect { color: RED, clear: Some([-1, -5, 18, 18]) });
        // A fill of a row cuts everything in it, cutouts too.
        let row = IconLayout::new().scale(IconScale::FillArea { width: Dp(16.0), height: Dp(8.0), relative: true });
        let c = compose(&[IconLayer::row(row, vec![IconLayer::image(A, IconLayout::new().cutout(Dp(1.0)))])], 1.0, None, &size_of);
        assert_eq!((c.width, c.height, c.drawn[0].clip, c.drawn[0].clear_clip), (16, 8, Some([0, 0, 16, 8]), Some([0, 0, 16, 8])));
    }

    #[test]
    fn a_fill_of_the_whole_icon_centres_it() {
        let c = compose(&[img(A)], 1.0, Some(IconScale::FillArea { width: Dp(32.0), height: Dp(16.0), relative: true }), &size_of);
        assert_eq!((c.width, c.height, rects(&c)), (32, 16, vec![[0, -8, 32, 32]]));
    }

    #[test]
    fn the_alpha_of_a_nested_icon_reaches_its_layers() {
        let badge = IconLayer::default_badge(RED);
        let c = compose(&[IconLayer::icon(IconLayout::new().alpha(0.5), vec![img(A), IconLayer::icon(IconLayout::new().alpha(0.5), vec![badge])]), img(B)], 1.0, None, &size_of);
        assert_eq!(c.drawn.iter().map(|d| d.opacity()).collect::<Vec<_>>(), [0.5, 0.25, 1.0]);
    }

    /// Shows one frame at a fixed fade, for layout tests.
    struct At(usize, Option<f32>);
    impl Live for At {
        fn animation(&self, _: &[AnimationFrame]) -> Option<(usize, Option<f32>)> { Some((self.0, self.1)) }
    }

    #[test]
    fn an_animation_takes_the_space_of_its_largest_frame_and_aligns_in_it_while_it_fades() {
        use super::super::AnimationFrame;
        let right = IconLayout::new().align(super::super::IconAlign { vertical: Vertical::Top, horizontal: Horizontal::Right });
        let frames = vec![
            AnimationFrame::fading(100, 1000, 0, vec![IconLayer::image(B, right)]),
            AnimationFrame::new(1000, vec![IconLayer::row(IconLayout::new(), vec![img(A), img(A)])]),
        ];
        let layers = [IconLayer::animation(IconLayout::new(), frames)];
        // 32 x 16 points: the row of frame 1, even while frame 0 shows.
        let stay = compose_live(&layers, 1.0, None, &size_of, &At(0, None));
        assert_eq!((stay.width, stay.height), (32, 16));
        assert_eq!((rects(&stay), stay.drawn[0].fade), (vec![[24, 0, 8, 8]], None), "staying, it aligns right in the layer's box");
        // While it fades it keeps that place; its alpha is the fade's.
        let fading = compose_live(&layers, 1.0, None, &size_of, &At(0, Some(0.25)));
        assert_eq!((rects(&fading), fading.drawn[0].fade), (vec![[24, 0, 8, 8]], Some(0.25)));
        // The fade reaches the layers of a layout in the frame too.
        let row = AnimationFrame::fading(100, 1000, 0, vec![img(A), IconLayer::row(IconLayout::new(), vec![img(B)])]);
        let c = compose_live(&[IconLayer::animation(IconLayout::new(), vec![row])], 1.0, None, &size_of, &At(0, Some(0.25)));
        assert_eq!(c.drawn.iter().map(|d| d.fade).collect::<Vec<_>>(), [Some(0.25), Some(0.25)]);
        assert_eq!(rects(&compose_live(&layers, 1.0, None, &size_of, &At(1, None))), [[0, 0, 16, 16], [16, 0, 16, 16]]);
        // At time 0, as Jewel's first draw: frame 0's fade in, at alpha 0.
        assert_eq!(compose(&layers, 1.0, None, &size_of).drawn[0].fade, Some(0.0));
    }

    /// Shows `frame` of every animation and counts how many animations it was asked about.
    struct Counting(usize, std::cell::Cell<usize>);
    impl Live for Counting {
        fn animation(&self, _: &[AnimationFrame]) -> Option<(usize, Option<f32>)> { self.1.set(self.1.get() + 1); Some((self.0, None)) }
    }

    #[test]
    fn an_animation_in_a_frame_that_does_not_show_does_not_move_on() {
        use super::super::AnimationFrame;
        let inner = IconLayer::animation(IconLayout::new(), vec![AnimationFrame::new(100, vec![img(A)]), AnimationFrame::new(100, vec![img(B)])]);
        let outer = [IconLayer::animation(IconLayout::new(), vec![AnimationFrame::new(1000, vec![img(B)]), AnimationFrame::new(1000, vec![inner])])];
        // Frame 0 shows: only the outer animation is asked about, though frame 1 is measured.
        let asked = Counting(0, std::cell::Cell::new(0));
        let c = compose_live(&outer, 1.0, None, &size_of, &asked);
        assert_eq!((asked.1.get(), (c.width, c.height)), (1, (16, 16)), "the hidden frame's animation still takes its space");
        // Frame 1 shows: the nested animation is drawn, so it is asked about too.
        let asked = Counting(1, std::cell::Cell::new(0));
        let _ = compose_live(&outer, 1.0, None, &size_of, &asked);
        assert_eq!(asked.1.get(), 2);
    }
}

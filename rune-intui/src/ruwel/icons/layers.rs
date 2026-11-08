//! Layered icons: several layers stacked in one icon, and the `box`, `row`, `column`, `spacer`,
//! nested `icon` and `shape` layers of the new icon API. This is how the IntelliJ Platform's
//! renderers at 263.7307.200 compose layers (`DefaultIconRenderer`, `LayoutIconLayerRenderer`,
//! `NestedIconLayerRenderer`, `SpacerIconLayerRenderer` and `ShapeIconLayerRenderer` in
//! `platform/icons-impl`), which Jewel's standalone `Icon` uses too.
//!
//! An icon is measured in two passes, as in the platform:
//!
//! 1. **Space.** Every layer's size is a `Compound`, a sum of pixels and points that is only
//!    turned into device pixels once the density is known. A row adds its children's widths and
//!    takes the largest height, a column the other way round, a box and an icon take the largest
//!    of both.
//! 2. **Placement.** The icon gives every top-level layer a slot the size of the whole icon. A
//!    layer sits at its margins plus the offset of its context and, when it has an `align`, moves
//!    inside its slot. A row gives each child a slot as high as the row and moves the next child
//!    right by the space the previous one took; a column does the same downwards; a box gives
//!    each child its whole box. A layout's scale multiplies the scale of everything inside it.
//!
//! A layout or a nested icon passes its tint down to the images inside it, which can set their
//! own (`DefaultRenderingContext.adjustTo`). A stroke is passed down the same way. Alpha is not
//! passed down.
//!
//! A shape is a filled circle or rectangle in a colour of its own: no tint, alpha or scale
//! modifier changes how it is painted, only where it sits. With a cutout margin it first clears
//! the layers painted before it, a margin wider than itself, which is how a badge stands apart
//! from the icon under it (`IconDesigner.badge`). The icon is painted in a layer of its own, so a
//! cutout shows what is behind the icon, never a hole through it.

use super::layout::{Horizontal, IconAlign, IconLayout, IconScale, IconUnit, Scaling, Vertical, round};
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

/// `CompoundSize`: a length in pixels and points, plus nested sizes that are added and a set of
/// sizes of which the largest is added, all times a multiplier. Turned into device pixels only once
/// the density is known, rounding each part as the platform does.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Compound { px: i32, dp: f64, nested: Vec<Compound>, max: Vec<Compound>, multiplier: f32 }

impl Compound {
    fn zero() -> Compound { Compound { px: 0, dp: 0.0, nested: vec![], max: vec![], multiplier: 1.0 } }

    /// `IconUnit.compoundSize()`.
    fn unit(u: IconUnit) -> Compound {
        match u {
            IconUnit::Px(px) => Compound { px, ..Compound::zero() },
            IconUnit::Dp(dp) => Compound { dp, ..Compound::zero() },
        }
    }

    /// `maxCompoundSize()`.
    fn largest(of: Vec<Compound>) -> Compound { Compound { max: of, ..Compound::zero() } }

    /// `CompoundSize.plus`, including its shortcut: when neither side needs nesting, the sum keeps
    /// the left side's own pixels and points and both sides' nested sizes, and drops the left
    /// side's set of largest sizes. No layer builds such a sum, but the rule is kept as it is.
    fn plus(&self, other: &Compound) -> Compound {
        if !other.max.is_empty() || self.multiplier != 1.0 || other.multiplier != 1.0 {
            Compound { nested: vec![self.clone(), other.clone()], ..Compound::zero() }
        } else {
            let nested = self.nested.iter().chain(&other.nested).cloned().collect();
            Compound { px: self.px + other.px, dp: self.dp + other.dp, nested, ..Compound::zero() }
        }
    }

    /// `CompoundSize.times`.
    fn times(&self, f: f32) -> Compound { Compound { multiplier: self.multiplier * f, ..self.clone() } }

    /// `CompoundSize.asPixels`.
    fn pixels(&self, s: Scaling) -> i32 {
        let nested: i32 = self.nested.iter().map(|c| c.pixels(s)).sum();
        let largest = self.max.iter().map(|c| c.pixels(s)).max().unwrap_or(0);
        let sum = IconUnit::Px(self.px).pixels(s) + IconUnit::Dp(self.dp).pixels(s) + nested + largest;
        round(sum as f32 * self.multiplier)
    }
}

/// `LayerLayout`: a layer's own size and its layout modifiers.
#[derive(Clone, Debug)]
struct Lay { margins: [Compound; 4], width: Compound, height: Compound, layout: IconLayout }

impl Lay {
    fn new(layout: &IconLayout, width: Compound, height: Compound) -> Lay {
        Lay { margins: layout.margins().map(Compound::unit), width, height, layout: *layout }
    }

    /// The layer's size after its scale modifier, as compounds (`IconScale.applyTo`).
    fn scaled(&self) -> (Compound, Compound) {
        match self.layout.scale {
            Some(IconScale::FitArea { width, height, .. } | IconScale::FillArea { width, height, .. }) =>
                (Compound::unit(width), Compound::unit(height)),
            Some(IconScale::Factor(f)) => (self.width.times(f as f32), self.height.times(f as f32)),
            None => (self.width.clone(), self.height.clone()),
        }
    }

    /// `LayerLayout.consumedSpace()`: margins plus the scaled size, as compounds.
    fn consumed_compound(&self) -> (Compound, Compound) {
        let [l, t, r, b] = &self.margins;
        let (w, h) = self.scaled();
        (l.plus(&w).plus(r), t.plus(&h).plus(b))
    }

    /// `LayerLayout.consumedSpace(scaling)`: the same in device pixels. An absolute area ignores
    /// the context scale.
    fn consumed(&self, s: Scaling) -> (i32, i32) {
        let relative = self.layout.scale.is_none_or(|sc| sc.relative());
        let inner = Scaling { density: s.density, context: if relative { s.context } else { 1.0 } };
        let (w, h) = self.scaled();
        let [l, t, r, b] = &self.margins;
        (l.pixels(s) + w.pixels(inner).max(0) + r.pixels(s), t.pixels(s) + h.pixels(inner).max(0) + b.pixels(s))
    }

    /// `LayerLayout.placement(context)`: the layer's box in device pixels, and the scale factor of
    /// its scale modifier.
    fn placement(&self, c: &Ctx) -> ([i32; 4], f32) {
        let s = c.scaling;
        let (dw, dh) = (self.width.pixels(s), self.height.pixels(s));
        let factor = self.layout.scale.map_or(1.0, |sc| sc.factor(s.density, dw, dh, s.context));
        let [l, t, r, b] = &self.margins;
        let (x, y, w, h) = (l.pixels(s), t.pixels(s), round(dw as f32 * factor), round(dh as f32 * factor));
        // Integer offsets inside the slot, only along the sides that have one.
        let (mut dx, mut dy) = (0, 0);
        if let Some(a) = self.layout.align {
            if let Some(sh) = c.slot_height.filter(|&v| v > 0) {
                dy = match a.vertical { Vertical::Center => sh / 2 - h / 2 - y, Vertical::Bottom => sh - y - b.pixels(s) - h, Vertical::Top => 0 };
            }
            if let Some(sw) = c.slot_width.filter(|&v| v > 0) {
                dx = match a.horizontal { Horizontal::Center => sw / 2 - w / 2 - x, Horizontal::Right => sw - x - r.pixels(s) - w, Horizontal::Left => 0 };
            }
        }
        ([(x + c.x + dx).max(0), (y + c.y + dy).max(0), w, h], factor)
    }
}

/// A painting context (`LayerPaintingContext`): the scaling, the offset a layer is placed from, and
/// the slot it may align in.
#[derive(Clone, Copy, Debug)]
struct Ctx { scaling: Scaling, x: i32, y: i32, slot_width: Option<i32>, slot_height: Option<i32>, fade: Option<f32> }

impl Ctx {
    /// `createNestedLayer`: an offset that is not given stays the parent's; slots are not
    /// inherited; the scale multiplies the context scale; the alpha is the one given, 1 unless a
    /// fade gives its own, so a nested layer does not keep its parent's fade.
    fn nested(&self, x: Option<i32>, y: Option<i32>, slot_width: Option<i32>, slot_height: Option<i32>, scale: f32) -> Ctx {
        Ctx {
            scaling: Scaling { density: self.scaling.density, context: self.scaling.context * scale },
            x: x.unwrap_or(self.x), y: y.unwrap_or(self.y), slot_width, slot_height, fade: None,
        }
    }
}

/// A layer with its layout worked out (an `IconLayerRenderer`).
#[derive(Clone, Debug)]
struct Node { lay: Lay, kind: Kind }

#[derive(Clone, Debug)]
enum Kind {
    Image(String), Spacer, Layout(Direction, Vec<Node>), Icon(Vec<Node>), Shape([u8; 4], Shape), Custom(Custom),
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
    /// Whether the icon must be painted whole on the CPU: a shape, which may clear what is under it,
    /// or a custom layer.
    pub fn needs_canvas(&self) -> bool { !matches!(self, Ink::Image(_)) }
}

/// One painted layer of a laid-out icon: what it paints, its layout modifiers (with any tint
/// passed down), its box in device pixels from the icon's top-left corner, and the alpha of the
/// fade it is drawn in, if any. The platform multiplies the alpha of each drawing call by its
/// layer's alpha (`ComposeLayerPaintingContext`), so a fade applies to each layer on its own.
#[derive(Clone, Debug, PartialEq)]
pub struct Drawn { pub ink: Ink, pub layout: IconLayout, pub rect: [i32; 4], pub fade: Option<f32> }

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
struct Inherited { tint: Option<Tint>, stroke: Option<[u8; 4]> }

impl Inherited {
    /// The modifiers `layout` passes on: its own where it sets them, else those it was given.
    fn through(self, layout: &IconLayout) -> Inherited {
        Inherited { tint: layout.tint.or(self.tint), stroke: layout.stroke.or(self.stroke) }
    }
}

/// The layout node of `layer`. `visible` is false inside an animation frame that does not show: such
/// a frame is measured, but the animations in it do not move on and ask for no draw, as the platform
/// only moves an animation on when it draws it.
fn build(layer: &IconLayer, inherited: Inherited, size_of: &dyn Fn(&str) -> (f64, f64), live: &dyn Live, visible: bool) -> Node {
    match layer {
        IconLayer::Image { path, layout } => {
            let (w, h) = size_of(path);
            let mut layout = *layout;
            layout.tint = layout.tint.or(inherited.tint);
            layout.stroke = layout.stroke.or(inherited.stroke);
            Node { lay: Lay::new(&layout, Compound::unit(IconUnit::Dp(w)), Compound::unit(IconUnit::Dp(h))), kind: Kind::Image(path.clone()) }
        }
        IconLayer::Spacer { layout } =>
            Node { lay: Lay::new(layout, Compound::unit(IconUnit::Dp(1.0)), Compound::unit(IconUnit::Dp(1.0))), kind: Kind::Spacer },
        IconLayer::Shape { color, shape, layout } => {
            let (w, h) = shape.size();
            Node { lay: Lay::new(layout, Compound::unit(w), Compound::unit(h)), kind: Kind::Shape(*color, *shape) }
        }
        IconLayer::Animation { frames, layout } => {
            let shown = if visible { live.animation(frames) } else { None };
            let nodes: Vec<Vec<Node>> = frames.iter().enumerate().map(|(i, f)| {
                let drawn = visible && shown.is_some_and(|(frame, _)| frame == i);
                f.layers.iter().map(|c| build(c, inherited.through(layout), size_of, live, drawn)).collect()
            }).collect();
            // `AnimatedIconLayerRenderer.applyLayout`: the largest frame, each as large as its
            // largest layer.
            let (ws, hs) = nodes.iter().map(|f| largest(f)).unzip();
            Node { lay: Lay::new(layout, Compound::largest(ws), Compound::largest(hs)), kind: Kind::Animation(nodes, shown) }
        }
        IconLayer::Deferred { icon, layout } => {
            let (layers, ready) = live.deferred(icon);
            let children: Vec<Node> = layers.unwrap_or_default().iter().map(|c| build(c, inherited.through(layout), size_of, live, visible)).collect();
            let (w, h) = largest(&children);
            Node { lay: Lay::new(layout, w, h), kind: Kind::Deferred(icon.clone(), children, ready) }
        }
        IconLayer::Custom { layer, layout } => {
            let (w, h) = layer.0.size();
            Node { lay: Lay::new(layout, Compound::unit(w), Compound::unit(h)), kind: Kind::Custom(layer.clone()) }
        }
        IconLayer::Layout { direction, children, layout } => {
            let children: Vec<Node> = children.iter().map(|c| build(c, inherited.through(layout), size_of, live, visible)).collect();
            let consumed: Vec<(Compound, Compound)> = children.iter().map(|c| c.lay.consumed_compound()).collect();
            let (ws, hs): (Vec<Compound>, Vec<Compound>) = consumed.into_iter().unzip();
            let sum = |v: Vec<Compound>| v.iter().fold(Compound::zero(), |acc, c| acc.plus(c));
            let (w, h) = match direction {
                Direction::Row => (sum(ws), Compound::largest(hs)),
                Direction::Column => (Compound::largest(ws), sum(hs)),
                Direction::Box => (Compound::largest(ws), Compound::largest(hs)),
            };
            Node { lay: Lay::new(layout, w, h), kind: Kind::Layout(*direction, children) }
        }
        IconLayer::Icon { layers, layout } => {
            let children: Vec<Node> = layers.iter().map(|c| build(c, inherited.through(layout), size_of, live, visible)).collect();
            let (w, h) = largest(&children);
            Node { lay: Lay::new(layout, w, h), kind: Kind::Icon(children) }
        }
    }
}

/// `DefaultIconRenderer.consumedSpace()`.
fn largest(layers: &[Node]) -> (Compound, Compound) {
    let (ws, hs) = layers.iter().map(|c| c.lay.consumed_compound()).unzip();
    (Compound::largest(ws), Compound::largest(hs))
}

/// `DefaultIconRenderer.calculateUsedDimensions`.
fn used(layers: &[Node], s: Scaling) -> (i32, i32) {
    layers.iter().map(|l| l.lay.consumed(s)).fold((0, 0), |(w, h), (lw, lh)| (w.max(lw), h.max(lh)))
}

/// `DefaultIconRenderer.render`: every layer in a slot the size of the whole icon.
fn render_icon(layers: &[Node], c: &Ctx, out: &mut Out) {
    let (w, h) = used(layers, c.scaling);
    for layer in layers { render(layer, &c.nested(None, None, Some(w), Some(h), 1.0), out) }
}

fn render(node: &Node, c: &Ctx, out: &mut Out) {
    match &node.kind {
        Kind::Image(path) => out.drawn.push(Drawn { ink: Ink::Image(path.clone()), layout: node.lay.layout, rect: node.lay.placement(c).0, fade: c.fade }),
        Kind::Spacer => {}
        Kind::Shape(color, shape) => out.drawn.push(shape_ink(*color, *shape, &node.lay, c)),
        Kind::Custom(layer) => out.drawn.push(Drawn { ink: Ink::Custom(layer.clone()), layout: node.lay.layout, rect: node.lay.placement(c).0, fade: c.fade }),
        Kind::Deferred(icon, layers, ready) => {
            // `DefaultDeferredIconRenderer.render`: each draw before it is done asks for the work.
            // Judged by what this draw read: if the result lands after the placeholder was read,
            // the window still waits for it and so hears that it is ready.
            if !ready && !out.pending.contains(icon) { out.pending.push(icon.clone()) }
            let ([x, y, ..], scale) = node.lay.placement(c);
            render_icon(layers, &c.nested(Some(x), Some(y), None, None, scale), out);
        }
        Kind::Animation(frames, shown) => {
            let Some((frame, alpha)) = *shown else { return };
            let ([x, y, w, h], scale) = node.lay.placement(c);
            let in_box = c.nested(Some(x), Some(y), Some(w), Some(h), scale);
            // A fade draws the frame in a nested layer with its alpha. That layer keeps the
            // offset but has no slot (`createNestedLayer(alpha = alpha)`).
            let ctx = match alpha {
                Some(alpha) => Ctx { fade: Some(alpha), ..in_box.nested(None, None, None, None, 1.0) },
                None => in_box,
            };
            for layer in &frames[frame] { render(layer, &ctx, out) }
        }
        Kind::Icon(layers) => {
            let ([x, y, ..], scale) = node.lay.placement(c);
            render_icon(layers, &c.nested(Some(x), Some(y), None, None, scale), out);
        }
        Kind::Layout(direction, children) => {
            let ([x, y, w, h], scale) = node.lay.placement(c);
            let mut offset = 0;
            for child in children {
                let nested = match direction {
                    Direction::Row => c.nested(Some(x + offset), Some(y), None, Some(h), scale),
                    Direction::Column => c.nested(Some(x), Some(y + offset), Some(w), None, scale),
                    Direction::Box => c.nested(Some(x), Some(y), Some(w), Some(h), scale),
                };
                render(child, &nested, out);
                // The next child moves by the space this one takes at the layout's own scaling, not
                // at the child's (the platform measures with the parent context).
                let (cw, ch) = child.lay.consumed(c.scaling);
                offset += match direction { Direction::Row => cw, Direction::Column => ch, Direction::Box => 0 };
            }
        }
    }
}

/// `ShapeIconLayerRenderer.render`. The shape sits at its placement's corner but keeps its own
/// size at the context's scaling: a scale modifier moves nothing but the space it takes. A circle
/// is centred a rounded radius from the corner; its cutout widens the radius by the rounded margin
/// (any margin but zero). A rectangle's cutout (a positive margin) grows it by the rounded margin
/// on the left and top and by the rounded double margin in all.
fn shape_ink(color: [u8; 4], shape: Shape, lay: &Lay, c: &Ctx) -> Drawn {
    let s = c.scaling;
    let ([x, y, ..], _) = lay.placement(c);
    let margin = lay.layout.cutout.map_or(0.0, |u| u.fractional(s));
    let (ink, rect) = match shape {
        Shape::Circle { radius } => {
            let r = radius.fractional(s);
            let rr = round(r);
            let clear = (margin != 0.0).then(|| r + round(margin) as f32);
            (Ink::Circle { color, center: [x + rr, y + rr], radius: r, clear }, [x, y, 2 * rr, 2 * rr])
        }
        Shape::Rectangle { width, height } => {
            let (w, h) = (width.pixels(s), height.pixels(s));
            let (m, m2) = (round(margin), round(margin + margin));
            let clear = (margin > 0.0).then_some([x - m, y - m, w + m2, h + m2]);
            (Ink::Rect { color, clear }, [x, y, w, h])
        }
    };
    Drawn { ink, layout: lay.layout, rect, fade: c.fade }
}

/// Lays out an icon made of `layers` on a display of `density`, with `icon_scale` passed to the
/// whole icon (`Scaling.resolve`, then `DefaultIconRenderer.render`, as Jewel's `Icon` draws).
/// `size_of` gives an image file's own size in points.
pub fn compose(layers: &[IconLayer], density: f32, icon_scale: Option<IconScale>, size_of: &dyn Fn(&str) -> (f64, f64)) -> Composed {
    compose_live(layers, density, icon_scale, size_of, &Still)
}

/// [`compose`] at a moment `live` describes: which frame each animation shows and what each
/// deferred icon draws.
pub fn compose_live(layers: &[IconLayer], density: f32, icon_scale: Option<IconScale>, size_of: &dyn Fn(&str) -> (f64, f64), live: &dyn Live) -> Composed {
    let nodes: Vec<Node> = layers.iter().map(|l| build(l, Inherited::default(), size_of, live, true)).collect();
    let (ow, oh) = used(&nodes, Scaling { density, context: 1.0 });
    let f = icon_scale.map_or(1.0, |sc| sc.factor(density, ow, oh, 1.0));
    let root = Ctx { scaling: Scaling { density, context: f }, x: 0, y: 0, slot_width: None, slot_height: None, fade: None };
    let mut out = Out { drawn: Vec::new(), pending: Vec::new() };
    render_icon(&nodes, &root, &mut out);
    Composed { width: round(ow as f32 * f), height: round(oh as f32 * f), drawn: out.drawn, pending: out.pending }
}

#[cfg(test)]
mod tests {
    use super::*;
    use IconUnit::{Dp, Px};

    const A: &str = "a.svg";
    const B: &str = "b.svg";
    /// `a.svg` is 16 points square, `b.svg` 8.
    fn size_of(path: &str) -> (f64, f64) { if path == B { (8.0, 8.0) } else { (16.0, 16.0) } }
    fn rects(c: &Composed) -> Vec<[i32; 4]> { c.drawn.iter().map(|d| d.rect).collect() }
    fn img(path: &str) -> IconLayer { IconLayer::image(path, IconLayout::new()) }
    fn aligned(path: &str, vertical: Vertical, horizontal: Horizontal) -> IconLayer {
        IconLayer::image(path, IconLayout::new().align(super::super::IconAlign { vertical, horizontal }))
    }

    #[test]
    fn sums_round_each_part_then_multiply() {
        let s = Scaling { density: 1.5, context: 1.0 };
        // 1 dp at 1.5x is 2 px (1.5 rounds up); 3 px stay 3; together 5.
        assert_eq!(Compound::unit(Dp(1.0)).plus(&Compound::unit(Px(3))).pixels(s), 5);
        // A multiplier rounds the rounded sum: 24 px times 1.3 is 31.2, so 31.
        assert_eq!(Compound::unit(Dp(16.0)).times(1.3).pixels(s), 31);
        let largest = Compound::largest(vec![Compound::unit(Dp(16.0)), Compound::unit(Px(30))]);
        assert_eq!(largest.pixels(s), 30);
        assert_eq!(Compound::unit(Dp(2.0)).plus(&largest).plus(&Compound::unit(Dp(2.0))).pixels(s), 36);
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
        // The slot is the layer's own space, so align moves it only where its space is larger than
        // its image: here a fit area wider than the image, and uneven margins centred.
        let fit = IconLayout::new().scale(IconScale::FitArea { width: Dp(24.0), height: Dp(16.0), relative: true });
        let center = super::super::IconAlign { vertical: Vertical::Center, horizontal: Horizontal::Center };
        let c = compose(&[IconLayer::image(A, fit.align(center))], 1.0, None, &size_of);
        assert_eq!((c.width, c.height, rects(&c)), (24, 16, vec![[4, 0, 16, 16]]));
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
        // The row takes 64 x 32 px, times 0.5. Children draw at half size, but the second one
        // moves by the first one's full width: the platform measures at the row's own scaling.
        assert_eq!((c.width, c.height), (32, 16));
        assert_eq!(rects(&c), [[0, 0, 16, 16], [32, 0, 16, 16]]);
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
    fn a_shape_ignores_tint_and_scale_when_painted_but_takes_scaled_space() {
        let red = Tint::hex("#3574F0", super::super::BlendMode::SrcIn).unwrap();
        let scaled = IconLayout::new().scale(IconScale::Factor(2.0));
        let row = IconLayer::row(IconLayout::new().tint(red), vec![IconLayer::shape(RED, Shape::rectangle(Dp(4.0), Dp(4.0)), scaled), img(B)]);
        let c = compose(&[row], 1.0, None, &size_of);
        // The shape takes 8 points of the row but paints 4; the row tint does not reach it.
        assert_eq!((c.width, c.height), (16, 8));
        assert_eq!((c.drawn[0].rect, c.drawn[0].layout.tint), ([0, 0, 4, 4], None));
        assert_eq!(c.drawn[1].rect, [8, 0, 8, 8]);
    }

    /// Shows one frame at a fixed fade, for layout tests.
    struct At(usize, Option<f32>);
    impl Live for At {
        fn animation(&self, _: &[AnimationFrame]) -> Option<(usize, Option<f32>)> { Some((self.0, self.1)) }
    }

    #[test]
    fn an_animation_takes_the_space_of_its_largest_frame_and_aligns_only_while_it_stays() {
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
        // While it fades the frame has no slot, so align does not move it; its alpha is the fade's.
        let fading = compose_live(&layers, 1.0, None, &size_of, &At(0, Some(0.25)));
        assert_eq!((rects(&fading), fading.drawn[0].fade), (vec![[0, 0, 8, 8]], Some(0.25)));
        // A layout in a fading frame draws its children in nested layers of its own, at alpha 1.
        let row = AnimationFrame::fading(100, 1000, 0, vec![img(A), IconLayer::row(IconLayout::new(), vec![img(B)])]);
        let c = compose_live(&[IconLayer::animation(IconLayout::new(), vec![row])], 1.0, None, &size_of, &At(0, Some(0.25)));
        assert_eq!(c.drawn.iter().map(|d| d.fade).collect::<Vec<_>>(), [Some(0.25), None]);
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

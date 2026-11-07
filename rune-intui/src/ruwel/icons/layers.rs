//! Layered icons: several layers stacked in one icon, and the `box`, `row`, `column`, `spacer` and
//! nested `icon` layers of the new icon API. This is how the IntelliJ Platform's renderers at
//! 263.7307.200 compose layers (`DefaultIconRenderer`, `LayoutIconLayerRenderer`,
//! `NestedIconLayerRenderer` and `SpacerIconLayerRenderer` in `platform/icons-impl`), which Jewel's
//! standalone `Icon` uses too.
//!
//! An icon is measured in two passes, as in the platform:
//!
//! 1. **Space.** Every layer's size is a [`Compound`], a sum of pixels and points that is only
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
//! own (`DefaultRenderingContext.adjustTo`). Alpha is not passed down.

use super::layout::{Horizontal, IconLayout, IconScale, IconUnit, Scaling, Vertical, round};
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
}

/// How a layout layer arranges its children (`LayoutIconLayer.LayoutDirection`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Direction { Row, Column, Box }

impl IconLayer {
    /// `image(path, modifier)`.
    pub fn image(path: impl Into<String>, layout: IconLayout) -> IconLayer { IconLayer::Image { path: path.into(), layout } }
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
struct Ctx { scaling: Scaling, x: i32, y: i32, slot_width: Option<i32>, slot_height: Option<i32> }

impl Ctx {
    /// `createNestedLayer`: an offset that is not given stays the parent's; slots are not
    /// inherited; the scale multiplies the context scale.
    fn nested(&self, x: Option<i32>, y: Option<i32>, slot_width: Option<i32>, slot_height: Option<i32>, scale: f32) -> Ctx {
        Ctx {
            scaling: Scaling { density: self.scaling.density, context: self.scaling.context * scale },
            x: x.unwrap_or(self.x), y: y.unwrap_or(self.y), slot_width, slot_height,
        }
    }
}

/// A layer with its layout worked out (an `IconLayerRenderer`).
#[derive(Clone, Debug)]
struct Node { lay: Lay, kind: Kind }

#[derive(Clone, Debug)]
enum Kind { Image(String), Spacer, Layout(Direction, Vec<Node>), Icon(Vec<Node>) }

/// One image of a laid-out icon: its file, its layout modifiers (with any tint passed down) and its
/// box in device pixels, from the icon's top-left corner.
#[derive(Clone, Debug, PartialEq)]
pub struct Drawn { pub path: String, pub layout: IconLayout, pub rect: [i32; 4] }

/// A laid-out icon: its size in device pixels and its images, in painting order.
#[derive(Clone, Debug, PartialEq)]
pub struct Composed { pub width: i32, pub height: i32, pub images: Vec<Drawn> }

fn build(layer: &IconLayer, inherited: Option<Tint>, size_of: &dyn Fn(&str) -> (f64, f64)) -> Node {
    match layer {
        IconLayer::Image { path, layout } => {
            let (w, h) = size_of(path);
            let mut layout = *layout;
            layout.tint = layout.tint.or(inherited);
            Node { lay: Lay::new(&layout, Compound::unit(IconUnit::Dp(w)), Compound::unit(IconUnit::Dp(h))), kind: Kind::Image(path.clone()) }
        }
        IconLayer::Spacer { layout } =>
            Node { lay: Lay::new(layout, Compound::unit(IconUnit::Dp(1.0)), Compound::unit(IconUnit::Dp(1.0))), kind: Kind::Spacer },
        IconLayer::Layout { direction, children, layout } => {
            let children: Vec<Node> = children.iter().map(|c| build(c, layout.tint.or(inherited), size_of)).collect();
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
            let children: Vec<Node> = layers.iter().map(|c| build(c, layout.tint.or(inherited), size_of)).collect();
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
fn render_icon(layers: &[Node], c: &Ctx, out: &mut Vec<Drawn>) {
    let (w, h) = used(layers, c.scaling);
    for layer in layers { render(layer, &c.nested(None, None, Some(w), Some(h), 1.0), out) }
}

fn render(node: &Node, c: &Ctx, out: &mut Vec<Drawn>) {
    match &node.kind {
        Kind::Image(path) => out.push(Drawn { path: path.clone(), layout: node.lay.layout, rect: node.lay.placement(c).0 }),
        Kind::Spacer => {}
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

/// Lays out an icon made of `layers` on a display of `density`, with `icon_scale` passed to the
/// whole icon (`Scaling.resolve`, then `DefaultIconRenderer.render`, as Jewel's `Icon` draws).
/// `size_of` gives an image file's own size in points.
pub fn compose(layers: &[IconLayer], density: f32, icon_scale: Option<IconScale>, size_of: &dyn Fn(&str) -> (f64, f64)) -> Composed {
    let nodes: Vec<Node> = layers.iter().map(|l| build(l, None, size_of)).collect();
    let (ow, oh) = used(&nodes, Scaling { density, context: 1.0 });
    let f = icon_scale.map_or(1.0, |sc| sc.factor(density, ow, oh, 1.0));
    let root = Ctx { scaling: Scaling { density, context: f }, x: 0, y: 0, slot_width: None, slot_height: None };
    let mut images = Vec::new();
    render_icon(&nodes, &root, &mut images);
    Composed { width: round(ow as f32 * f), height: round(oh as f32 * f), images }
}

#[cfg(test)]
mod tests {
    use super::*;
    use IconUnit::{Dp, Px};

    const A: &str = "a.svg";
    const B: &str = "b.svg";
    /// `a.svg` is 16 points square, `b.svg` 8.
    fn size_of(path: &str) -> (f64, f64) { if path == B { (8.0, 8.0) } else { (16.0, 16.0) } }
    fn rects(c: &Composed) -> Vec<[i32; 4]> { c.images.iter().map(|d| d.rect).collect() }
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
    fn a_layout_tint_reaches_its_images_unless_they_set_their_own() {
        let red = Tint::hex("#DB3B4B", super::super::BlendMode::SrcIn).unwrap();
        let blue = Tint::hex("#3574F0", super::super::BlendMode::SrcIn).unwrap();
        let row = IconLayer::row(IconLayout::new().tint(red).alpha(0.5), vec![img(A), IconLayer::image(B, IconLayout::new().tint(blue))]);
        let c = compose(&[row], 1.0, None, &size_of);
        assert_eq!(c.images.iter().map(|d| d.layout.tint).collect::<Vec<_>>(), [Some(red), Some(blue)]);
        assert!(c.images.iter().all(|d| d.layout.alpha.is_none()), "alpha is not passed down");
    }
}

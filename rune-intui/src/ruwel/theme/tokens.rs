//! How Ruwel's theme values map to the keys of Jewel's styling dump.
//!
//! Every style struct in the theme is declared with [`tokens!`]. The macro gives each field a key:
//! the field name in camelCase, after the keys of the structs that contain it. So
//! `theme.button.default.colors.background_hovered` has the key
//! `button.default.colors.backgroundHovered`, which is the key Jewel's dump uses for the same value.
//! [`Tokens::visit`] lists every key with its value, written the way the dump writes it (see the
//! `units` section of a dump file).
use rune::Color;
use serde_json::{Value, json};

/// A value, or a group of values, that has keys in Jewel's styling dump.
pub trait Tokens {
    /// Calls `out` once for every key under `path`, with the value as the dump writes it.
    fn visit(&self, path: &str, out: &mut dyn FnMut(String, Value));
    /// Calls `change` once for every key under `path`, with the value to change.
    fn change(&mut self, path: &str, change: &mut dyn FnMut(&str, TokenMut<'_>));
}

/// A theme value that [`Theme::change_tokens`](super::Theme::change_tokens) can change.
#[non_exhaustive]
#[derive(Debug)]
pub enum TokenMut<'a> {
    Color(&'a mut Color),
    /// `None` is Compose's `Color.Unspecified`.
    OptionalColor(&'a mut Option<Color>),
    /// Dp, sp or a plain number.
    Number(&'a mut f32),
    /// `None` is `Dp.Unspecified` or `TextUnit.Unspecified`.
    OptionalNumber(&'a mut Option<f32>),
    Integer(&'a mut i32),
    Flag(&'a mut bool),
    /// A name or the path of an icon.
    Text(&'a mut &'static str),
    OptionalText(&'a mut Option<&'static str>),
    Corner(&'a mut CornerSize),
    /// One of a few values, such as a [`StrokeAlignment`].
    Choice(&'a mut dyn Choice),
}

/// A value that is one of a few, by its name in Kotlin.
pub trait Choice: std::fmt::Debug {
    /// Every name that [`Choice::choose`] takes.
    fn names(&self) -> &'static [&'static str];
    /// Changes the value to the one with this name. Returns whether there is one.
    fn choose(&mut self, name: &str) -> bool;
}

/// `focusOutlineExpand` and friends: the dump key of a Rust field name.
pub fn camel(snake: &str) -> String {
    let mut out = String::with_capacity(snake.len());
    let mut up = false;
    for ch in snake.chars() {
        if ch == '_' { up = true; continue; }
        if up { out.extend(ch.to_uppercase()); up = false; } else { out.push(ch); }
    }
    out
}

/// Joins a parent key and a Rust field name into a dump key.
pub fn key(path: &str, field: &str) -> String {
    if path.is_empty() { camel(field) } else { format!("{path}.{}", camel(field)) }
}

/// `#RRGGBBAA`, as the dump writes colours.
pub fn color_hex(c: Color) -> String { c.hex().to_uppercase() }

/// Declares style structs whose fields map to dump keys. Each field keeps its own value, so an
/// app can change any one of them, as it can in Jewel.
macro_rules! tokens {
    ($( $(#[$m:meta])* pub struct $name:ident { $( $(#[$fm:meta])* $field:ident : $ty:ty ),* $(,)? } )*) => {$(
        $(#[$m])*
        #[derive(Clone, Debug, PartialEq)]
        pub struct $name { $( $(#[$fm])* pub $field: $ty ),* }
        impl $crate::ruwel::theme::tokens::Tokens for $name {
            fn visit(&self, path: &str, out: &mut dyn FnMut(String, serde_json::Value)) {
                $( $crate::ruwel::theme::tokens::Tokens::visit(&self.$field,
                    &$crate::ruwel::theme::tokens::key(path, stringify!($field)), out); )*
            }
            fn change(&mut self, path: &str, change: &mut dyn FnMut(&str, $crate::ruwel::theme::tokens::TokenMut<'_>)) {
                $( $crate::ruwel::theme::tokens::Tokens::change(&mut self.$field,
                    &$crate::ruwel::theme::tokens::key(path, stringify!($field)), change); )*
            }
        }
    )*};
}
pub(crate) use tokens;

impl Tokens for Color {
    fn visit(&self, path: &str, out: &mut dyn FnMut(String, Value)) { out(path.into(), json!(color_hex(*self))) }
    fn change(&mut self, path: &str, change: &mut dyn FnMut(&str, TokenMut<'_>)) { change(path, TokenMut::Color(self)) }
}
/// `None` is Compose's `Color.Unspecified`: the component falls back to another value or draws nothing.
impl Tokens for Option<Color> {
    fn visit(&self, path: &str, out: &mut dyn FnMut(String, Value)) {
        match self { Some(c) => c.visit(path, out), None => out(path.into(), json!("unspecified")) }
    }
    fn change(&mut self, path: &str, change: &mut dyn FnMut(&str, TokenMut<'_>)) { change(path, TokenMut::OptionalColor(self)) }
}
/// Dp, sp and plain numbers, at the shortest decimal that is this `f32` (0.1, not 0.10000000149).
impl Tokens for f32 {
    fn visit(&self, path: &str, out: &mut dyn FnMut(String, Value)) {
        out(path.into(), json!(self.to_string().parse::<f64>().expect("a finite number")))
    }
    fn change(&mut self, path: &str, change: &mut dyn FnMut(&str, TokenMut<'_>)) { change(path, TokenMut::Number(self)) }
}
/// `None` is `Dp.Unspecified` or `TextUnit.Unspecified`.
impl Tokens for Option<f32> {
    fn visit(&self, path: &str, out: &mut dyn FnMut(String, Value)) {
        match self { Some(v) => v.visit(path, out), None => out(path.into(), json!("unspecified")) }
    }
    fn change(&mut self, path: &str, change: &mut dyn FnMut(&str, TokenMut<'_>)) { change(path, TokenMut::OptionalNumber(self)) }
}
impl Tokens for i32 {
    fn visit(&self, path: &str, out: &mut dyn FnMut(String, Value)) { out(path.into(), json!(*self)) }
    fn change(&mut self, path: &str, change: &mut dyn FnMut(&str, TokenMut<'_>)) { change(path, TokenMut::Integer(self)) }
}
impl Tokens for bool {
    fn visit(&self, path: &str, out: &mut dyn FnMut(String, Value)) { out(path.into(), json!(*self)) }
    fn change(&mut self, path: &str, change: &mut dyn FnMut(&str, TokenMut<'_>)) { change(path, TokenMut::Flag(self)) }
}
impl Tokens for &'static str {
    fn visit(&self, path: &str, out: &mut dyn FnMut(String, Value)) { out(path.into(), json!(*self)) }
    fn change(&mut self, path: &str, change: &mut dyn FnMut(&str, TokenMut<'_>)) { change(path, TokenMut::Text(self)) }
}
/// `None` is a Kotlin `null`.
impl Tokens for Option<&'static str> {
    fn visit(&self, path: &str, out: &mut dyn FnMut(String, Value)) { out(path.into(), json!(*self)) }
    fn change(&mut self, path: &str, change: &mut dyn FnMut(&str, TokenMut<'_>)) { change(path, TokenMut::OptionalText(self)) }
}

/// Jewel's `CornerSize`: a size in dp, or a percentage of the shape's shorter side, as Compose's
/// `CornerSize(percent)` is. The dump writes a size as a number and a percentage as `{"percent": n}`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum CornerSize { Dp(f32), Percent(f32) }
impl CornerSize {
    /// The corner radius in points of a shape `w` by `h` points.
    pub fn resolve(self, w: f32, h: f32) -> f32 {
        match self { CornerSize::Dp(d) => d, CornerSize::Percent(p) => w.min(h) * p / 100.0 }
    }
}
impl Tokens for CornerSize {
    fn visit(&self, path: &str, out: &mut dyn FnMut(String, Value)) {
        match self {
            CornerSize::Dp(d) => d.visit(path, out),
            CornerSize::Percent(p) => out(path.into(), json!({"percent": p.to_string().parse::<f64>().expect("a finite number")})),
        }
    }
    fn change(&mut self, path: &str, change: &mut dyn FnMut(&str, TokenMut<'_>)) { change(path, TokenMut::Corner(self)) }
}

/// Enums are written with their Kotlin name.
macro_rules! token_enum {
    ($(#[$m:meta])* pub enum $name:ident { $($(#[$vm:meta])* $v:ident),* $(,)? }) => {
        $(#[$m])*
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub enum $name { $($(#[$vm])* $v),* }
        impl Tokens for $name {
            fn visit(&self, path: &str, out: &mut dyn FnMut(String, Value)) { out(path.into(), json!(format!("{self:?}"))) }
            fn change(&mut self, path: &str, change: &mut dyn FnMut(&str, $crate::ruwel::theme::tokens::TokenMut<'_>)) {
                change(path, $crate::ruwel::theme::tokens::TokenMut::Choice(self))
            }
        }
        impl $crate::ruwel::theme::tokens::Choice for $name {
            fn names(&self) -> &'static [&'static str] { &[$(stringify!($v)),*] }
            fn choose(&mut self, name: &str) -> bool {
                $( if name == stringify!($v) { *self = $name::$v; return true } )*
                false
            }
        }
    };
}
pub(crate) use token_enum;

token_enum! {
    /// Compose's `Stroke.Alignment`: where a focus outline sits on the shape's edge.
    pub enum StrokeAlignment { Inside, Center, Outside }
}
token_enum! {
    /// Jewel's `LinkUnderlineBehavior`.
    pub enum UnderlineBehavior { ShowAlways, ShowOnHover }
}
token_enum! {
    /// Compose's `FontStyle`.
    pub enum FontStyle { Normal, Italic }
}

tokens! {
    /// Compose's `DpSize`.
    pub struct Size { width: f32, height: f32 }
    /// Compose's `PaddingValues`, left to right.
    pub struct Padding { start: f32, top: f32, end: f32, bottom: f32 }
    /// A `DpSize` whose sides may be `Dp.Unspecified` (`None`), as a minimum size can be.
    pub struct MinSize { width: Option<f32>, height: Option<f32> }
    /// Compose's `DpOffset`.
    pub struct Offset { x: f32, y: f32 }
    /// Compose's `RoundedCornerShape`: its four corners, start and end as in a left-to-right layout.
    pub struct RoundedShape { top_start: CornerSize, top_end: CornerSize, bottom_end: CornerSize, bottom_start: CornerSize }
    /// Jewel's `IconKey`: the classic and new UI paths of an IntelliJ Platform icon.
    pub struct IconKey { path: &'static str, new_ui_path: &'static str }
}

impl Size { pub const fn new(width: f32, height: f32) -> Size { Size { width, height } } }
impl Padding {
    pub const fn new(start: f32, top: f32, end: f32, bottom: f32) -> Padding { Padding { start, top, end, bottom } }
    /// The same padding on every side.
    pub const fn all(v: f32) -> Padding { Padding::new(v, v, v, v) }
    /// `horizontal` on the start and end, `vertical` on the top and bottom.
    pub const fn hv(horizontal: f32, vertical: f32) -> Padding { Padding::new(horizontal, vertical, horizontal, vertical) }
}
impl Offset { pub const fn new(x: f32, y: f32) -> Offset { Offset { x, y } } }
impl IconKey {
    pub const fn new(path: &'static str, new_ui_path: &'static str) -> IconKey { IconKey { path, new_ui_path } }
    /// An icon with the same path in the classic and the new UI.
    pub const fn same(path: &'static str) -> IconKey { IconKey { path, new_ui_path: path } }
}

/// Every key and value of `t`, sorted by key.
pub fn flatten(t: &dyn Tokens) -> std::collections::BTreeMap<String, Value> {
    let mut map = std::collections::BTreeMap::new();
    t.visit("", &mut |k, v| { let old = map.insert(k.clone(), v); assert!(old.is_none(), "token key {k} is used twice"); });
    map
}

impl RoundedShape {
    /// The same corner on all four sides, as Compose's `RoundedCornerShape(size)`.
    pub const fn all(c: CornerSize) -> RoundedShape { RoundedShape { top_start: c, top_end: c, bottom_end: c, bottom_start: c } }
    /// The corner radii in points of a shape `w` by `h` points, clockwise from the top start.
    pub fn resolve(&self, w: f32, h: f32) -> [f32; 4] { [self.top_start, self.top_end, self.bottom_end, self.bottom_start].map(|c| c.resolve(w, h)) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_are_the_camel_case_of_field_names() {
        assert_eq!(camel("focus_outline_expand"), "focusOutlineExpand");
        assert_eq!(camel("h0_text_style"), "h0TextStyle");
        assert_eq!(camel("new_ui_path"), "newUiPath");
        assert_eq!(key("button.default", "min_size"), "button.default.minSize");
        assert_eq!(key("", "global_colors"), "globalColors");
    }

    #[test]
    fn values_are_written_as_the_dump_writes_them() {
        let c = rune::color::hex("#FFFFFF1A").unwrap();
        assert_eq!(color_hex(c), "#FFFFFF1A");
        let m = flatten(&Size::new(72.0, 28.0));
        assert_eq!(m["width"], json!(72.0));
        assert_eq!(flatten(&Offset::new(0.1, -8.0))["x"], json!(0.1));
        let none: Option<Color> = None;
        let mut seen = vec![];
        none.visit("x", &mut |k, v| seen.push((k, v)));
        assert_eq!(seen, vec![("x".to_string(), json!("unspecified"))]);
        let mut seen = vec![];
        StrokeAlignment::Center.visit("a", &mut |k, v| seen.push((k, v)));
        assert_eq!(seen, vec![("a".to_string(), json!("Center"))]);
    }
}

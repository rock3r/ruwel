//! SVG patching for icons, as the IntelliJ Platform's new icon pipeline does it
//! (`SvgPatcherDesigner`, `SvgPatchOperation` and `writeSvgAttribute` in `platform/icons-impl`, and
//! the Swing frontend's `ProxySvgAttributePatcher`, at the revision of the pinned icons JAR).
//!
//! A patcher is a list of operations on attributes, applied in order to every element of the SVG:
//!
//! - `add` writes an attribute only when the element does not carry it.
//! - `set` does the same: the platform's designer records it as an `add` (docs/JEWEL_FINDINGS.md).
//! - `replace` rewrites an attribute only when the element carries it. It never creates one, so an
//!   element that inherits the attribute keeps inheriting it.
//! - `remove` deletes an attribute.
//! - The `_if_matches` and `_unless_matches` forms apply only when the current value matches, or
//!   does not match, an expected value. Colour attributes compare as colours (`#fff` is `#FFFFFF`,
//!   and alpha is ignored); everything else, such as `url(#Gradient)`, compares exactly.
//!
//! Writing a `#rrggbbaa` colour into `fill`, `stroke`, `stop-color` or `flood-color` splits it into the
//! colour and its paired opacity attribute (`fill-opacity`, ...).
//!
//! Path filters (`filter`) are recorded but not applied: neither the platform's Swing frontend nor
//! Jewel applies them, and nothing in the platform defines what a filter path matches.
use quick_xml::events::{BytesStart, Event};
use quick_xml::{Reader, Writer, XmlVersion};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Kind { Add, Set, Replace, Remove }

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
struct Op {
    name: String,
    value: Option<String>,
    /// `Some((expected, negated))` for the `_if_matches` / `_unless_matches` forms.
    condition: Option<(String, bool)>,
    kind: Kind,
}

/// An ordered list of attribute operations. Build it with the methods below, then pass it to
/// [`super::Icons::icon_patched`].
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct SvgPatcher {
    ops: Vec<Op>,
    filtered: Vec<(String, Vec<Op>)>,
}

impl SvgPatcher {
    pub fn new() -> SvgPatcher { SvgPatcher::default() }

    fn op(mut self, name: &str, value: Option<&str>, condition: Option<(&str, bool)>, kind: Kind) -> SvgPatcher {
        self.ops.push(Op { name: name.into(), value: value.map(Into::into), condition: condition.map(|(e, n)| (e.into(), n)), kind });
        self
    }

    /// Rewrites `name` wherever an element carries it.
    pub fn replace(self, name: &str, value: &str) -> SvgPatcher { self.op(name, Some(value), None, Kind::Replace) }
    /// Rewrites `name` wherever an element carries it with a value that matches `expected`.
    pub fn replace_if_matches(self, name: &str, expected: &str, value: &str) -> SvgPatcher {
        self.op(name, Some(value), Some((expected, false)), Kind::Replace)
    }
    /// Rewrites `name` wherever an element carries it with a value that does not match `expected`.
    pub fn replace_unless_matches(self, name: &str, expected: &str, value: &str) -> SvgPatcher {
        self.op(name, Some(value), Some((expected, true)), Kind::Replace)
    }
    /// Deletes `name` from every element.
    pub fn remove(self, name: &str) -> SvgPatcher { self.op(name, None, None, Kind::Remove) }
    /// Deletes `name` wherever its value matches `expected`.
    pub fn remove_if_matches(self, name: &str, expected: &str) -> SvgPatcher { self.op(name, None, Some((expected, false)), Kind::Remove) }
    /// Deletes `name` wherever its value does not match `expected`.
    pub fn remove_unless_matches(self, name: &str, expected: &str) -> SvgPatcher { self.op(name, None, Some((expected, true)), Kind::Remove) }
    /// Writes `name` on every element that does not carry it.
    pub fn add(self, name: &str, value: &str) -> SvgPatcher { self.op(name, Some(value), None, Kind::Add) }
    /// Writes `name` on every element, over any value it already has.
    pub fn set(self, name: &str, value: &str) -> SvgPatcher { self.op(name, Some(value), None, Kind::Set) }
    /// Records operations for the elements at `path`. Like the platform, Ruwel does not apply them.
    pub fn filter(mut self, path: &str, build: impl FnOnce(SvgPatcher) -> SvgPatcher) -> SvgPatcher {
        self.filtered.push((path.into(), build(SvgPatcher::new()).ops));
        self
    }
    /// This patcher's operations followed by `other`'s.
    pub fn combine_with(mut self, other: &SvgPatcher) -> SvgPatcher {
        self.ops.extend(other.ops.iter().cloned());
        self.filtered.extend(other.filtered.iter().cloned());
        self
    }

    /// Applies the operations to every element of `svg`. Returns None when `svg` is not UTF-8 XML.
    pub fn apply(&self, svg: &[u8]) -> Option<Vec<u8>> {
        rewrite(svg, |attrs| for op in &self.ops { op.apply(attrs) })
    }
}

/// Calls `patch` on the attributes of every element of `svg`, in document order, and writes the
/// elements it changed. Everything else passes through byte for byte. None when `svg` is not
/// UTF-8 XML.
pub(super) fn rewrite(svg: &[u8], patch: impl Fn(&mut Attrs)) -> Option<Vec<u8>> {
    let mut reader = Reader::from_str(std::str::from_utf8(svg).ok()?);
    let mut writer = Writer::new(Vec::with_capacity(svg.len()));
    loop {
        let event = match reader.read_event().ok()? {
            Event::Eof => break,
            Event::Start(e) => Event::Start(patch_element(e, &patch)?),
            Event::Empty(e) => Event::Empty(patch_element(e, &patch)?),
            other => other,
        };
        writer.write_event(event).ok()?;
    }
    Some(writer.into_inner())
}

fn patch_element<'a>(e: BytesStart<'a>, patch: &impl Fn(&mut Attrs)) -> Option<BytesStart<'a>> {
    let mut attrs = Attrs(Vec::new());
    for a in e.attributes() {
        let a = a.ok()?;
        let name = a.key.as_ref().to_string();
        attrs.0.push((name, a.normalized_value(XmlVersion::Implicit1_0).ok()?.into_owned()));
    }
    let before = attrs.0.clone();
    patch(&mut attrs);
    if attrs.0 == before { return Some(e); }
    let mut out = BytesStart::new(e.name().as_ref().to_string());
    for (k, v) in &attrs.0 { out.push_attribute((k.as_str(), v.as_str())); }
    Some(out)
}

/// An element's attributes, in document order.
pub(super) struct Attrs(Vec<(String, String)>);
impl Attrs {
    pub(super) fn get(&self, name: &str) -> Option<&str> { self.0.iter().find(|(k, _)| k == name).map(|(_, v)| v.as_str()) }
    pub(super) fn set(&mut self, name: &str, value: String) {
        match self.0.iter_mut().find(|(k, _)| k == name) { Some(slot) => slot.1 = value, None => self.0.push((name.into(), value)) }
    }
    pub(super) fn remove(&mut self, name: &str) { self.0.retain(|(k, _)| k != name); }

    /// `writeSvgAttribute`: a `#rrggbbaa` colour goes into a colour attribute as `#rrggbb` plus its
    /// paired opacity; an opaque colour drops the opacity the element was authored with.
    fn write(&mut self, name: &str, value: &str) {
        let opacity = match name { "fill" => "fill-opacity", "stroke" => "stroke-opacity", "stop-color" => "stop-opacity",
            "flood-color" => "flood-opacity", _ => return self.set(name, value.into()) };
        let Some((rgb, alpha)) = opaque_hex_and_alpha(value) else { return self.set(name, value.into()) };
        self.set(name, rgb);
        if alpha == 0xFF { self.remove(opacity) } else { self.set(opacity, kotlin_float(alpha as f32 / 255.0)) }
    }
}

impl Op {
    fn matches(&self, actual: Option<&str>) -> bool {
        let Some((expected, _)) = &self.condition else { return true };
        match actual {
            Some(a) if COLOR_ATTRIBUTES.contains(&self.name.as_str()) && is_plain_color(expected) && is_plain_color(a) => same_color(a, expected),
            Some(a) => a == expected,
            None => false,
        }
    }

    /// Whether a conditional operation applies to the current value.
    fn condition_holds(&self, actual: Option<&str>) -> bool {
        match &self.condition { None => true, Some((_, negated)) => self.matches(actual) != *negated }
    }

    fn apply(&self, attrs: &mut Attrs) {
        let current = attrs.get(&self.name).map(str::to_string);
        match self.kind {
            Kind::Add => if current.is_none() { attrs.write(&self.name, self.value.as_deref().unwrap_or_default()) },
            Kind::Set => attrs.write(&self.name, self.value.as_deref().unwrap_or_default()),
            Kind::Replace => if current.is_some() && self.condition_holds(current.as_deref()) {
                attrs.write(&self.name, self.value.as_deref().unwrap_or_default())
            },
            Kind::Remove => if self.condition_holds(current.as_deref()) { attrs.remove(&self.name) },
        }
    }
}

const COLOR_ATTRIBUTES: [&str; 7] = ["fill", "stroke", "color", "solid-color", "stop-color", "flood-color", "lighting-color"];

/// `#` and 3 to 8 hex digits, or a bare keyword such as `white`, `none` or `context-fill`.
fn is_plain_color(v: &str) -> bool {
    let hex = v.strip_prefix('#').is_some_and(|d| (3..=8).contains(&d.len()) && d.chars().all(|c| c.is_ascii_hexdigit()));
    let keyword = !v.is_empty() && v.split('-').all(|w| !w.is_empty() && w.chars().all(|c| c.is_ascii_alphabetic()));
    hex || keyword
}

/// The lowercase `#rrggbb` a hex literal names (alpha dropped), or None for a length that names no colour.
fn rgb_hex(v: &str) -> Option<String> {
    let d = v.strip_prefix('#')?.to_ascii_lowercase();
    match d.len() {
        3 | 4 => Some(format!("#{}", d.chars().take(3).flat_map(|c| [c, c]).collect::<String>())),
        6 | 8 => Some(format!("#{}", &d[..6])),
        _ => None,
    }
}

fn same_color(a: &str, b: &str) -> bool {
    match (rgb_hex(a), rgb_hex(b)) { (Some(x), Some(y)) => x == y, _ => a.eq_ignore_ascii_case(b) }
}

fn opaque_hex_and_alpha(v: &str) -> Option<(String, u8)> {
    let d = v.strip_prefix('#')?.to_ascii_lowercase();
    if !d.chars().all(|c| c.is_ascii_hexdigit()) { return None }
    let full = match d.len() { 3 | 4 => d.chars().flat_map(|c| [c, c]).collect(), 6 | 8 => d, _ => return None };
    let alpha = if full.len() == 8 { u8::from_str_radix(&full[6..], 16).ok()? } else { 0xFF };
    Some((format!("#{}", &full[..6]), alpha))
}

/// A Float as Kotlin's `Float.toString()` writes it for the values an alpha can take (always with
/// a decimal point: `0.0`, `0.5`, `0.003921569`).
pub(super) fn kotlin_float(f: f32) -> String {
    let s = format!("{f}");
    if s.contains('.') { s } else { format!("{s}.0") }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn patch(p: &SvgPatcher, svg: &str) -> String { String::from_utf8(p.apply(svg.as_bytes()).unwrap()).unwrap() }

    const SVG: &str = r##"<svg width="16" height="16"><!-- c --><path d="M0 0" fill="#6C707E"/><rect stroke="#fff"/><g/></svg>"##;

    #[test]
    fn replace_rewrites_only_elements_that_carry_the_attribute() {
        let out = patch(&SvgPatcher::new().replace("fill", "#3574F0"), SVG);
        assert!(out.contains(r##"<path d="M0 0" fill="#3574f0"/>"##), "{out}");
        assert!(out.contains("<rect stroke=\"#fff\"/>") && out.contains("<g/>"), "never creates the attribute: {out}");
        assert!(out.contains("<!-- c -->"), "keeps everything else: {out}");
    }

    #[test]
    fn conditions_compare_colours_as_colours() {
        let p = SvgPatcher::new().replace_if_matches("fill", "#6c707e", "#000").replace_if_matches("stroke", "#FFFFFF80", "#111111");
        let out = patch(&p, SVG);
        assert!(out.contains(r##"fill="#000000""##), "case-insensitive hex: {out}");
        assert!(out.contains(r##"stroke="#111111""##), "shorthand and alpha ignored: {out}");
        let miss = patch(&SvgPatcher::new().replace_if_matches("fill", "#6C707F", "#000"), SVG);
        assert!(miss.contains(r##"fill="#6C707E""##), "{miss}");
    }

    #[test]
    fn paint_references_compare_exactly() {
        let svg = r##"<svg><path fill="url(#Grad)"/></svg>"##;
        assert!(patch(&SvgPatcher::new().replace_if_matches("fill", "url(#grad)", "red"), svg).contains("url(#Grad)"));
        assert!(patch(&SvgPatcher::new().replace_if_matches("fill", "url(#Grad)", "red"), svg).contains(r#"fill="red""#));
    }

    #[test]
    fn unless_matches_inverts_the_condition() {
        let p = SvgPatcher::new().replace_unless_matches("fill", "#6C707E", "#000").remove_unless_matches("stroke", "#ffffff");
        let out = patch(&p, SVG);
        assert!(out.contains(r##"fill="#6C707E""##) && out.contains(r##"stroke="#fff""##), "{out}");
        let removed = patch(&SvgPatcher::new().remove_unless_matches("stroke", "#000"), SVG);
        assert!(!removed.contains("stroke"), "{removed}");
    }

    #[test]
    fn remove_deletes_and_conditional_remove_checks_the_value() {
        assert!(!patch(&SvgPatcher::new().remove("fill"), SVG).contains("fill="));
        let out = patch(&SvgPatcher::new().remove_if_matches("fill", "#000"), SVG);
        assert!(out.contains("fill="), "{out}");
    }

    #[test]
    fn add_writes_only_missing_attributes_and_set_writes_all() {
        for (p, path) in [(SvgPatcher::new().add("fill", "#000"), "#6C707E"), (SvgPatcher::new().set("fill", "#000"), "#000000")] {
            let out = patch(&p, SVG);
            assert!(out.contains(&format!(r##"<path d="M0 0" fill="{path}"/>"##)), "the existing value: {out}");
            assert!(out.contains(r##"<rect stroke="#fff" fill="#000000"/>"##) && out.contains(r##"<g fill="#000000"/>"##), "{out}");
        }
    }

    #[test]
    fn a_colour_with_alpha_splits_into_colour_and_opacity() {
        let svg = r##"<svg><path fill="#000" fill-opacity="0.2"/><path stroke="#000"/></svg>"##;
        let out = patch(&SvgPatcher::new().replace("fill", "#3574F080").replace("stroke", "#3574F0FF"), svg);
        assert!(out.contains(r##"fill="#3574f0" fill-opacity="0.5019608""##), "{out}");
        assert!(out.contains(r##"<path stroke="#3574f0"/>"##), "opaque: no opacity attribute: {out}");
        let opaque = patch(&SvgPatcher::new().replace("fill", "#3574F0"), svg);
        assert!(!opaque.contains("fill-opacity"), "an opaque colour drops the authored opacity: {opaque}");
        let clear = patch(&SvgPatcher::new().replace("fill", "#00000000"), svg);
        assert!(clear.contains(r#"fill-opacity="0.0""#), "{clear}");
        let plain = patch(&SvgPatcher::new().replace("fill", "red"), svg);
        assert!(plain.contains(r#"fill="red" fill-opacity="0.2""#), "keywords are written as they are: {plain}");
    }

    #[test]
    fn operations_apply_in_order_and_combine_in_order() {
        let a = SvgPatcher::new().replace_if_matches("fill", "#6C707E", "#111111");
        let b = SvgPatcher::new().replace_if_matches("fill", "#111111", "#222222");
        assert!(patch(&a.clone().combine_with(&b), SVG).contains(r##"fill="#222222""##));
        assert!(patch(&b.combine_with(&a), SVG).contains(r##"fill="#111111""##));
    }

    #[test]
    fn path_filters_are_recorded_but_not_applied() {
        let p = SvgPatcher::new().filter("svg/path", |f| f.replace("fill", "#000"));
        assert_ne!(p, SvgPatcher::new(), "the filter is part of the patcher");
        assert_eq!(patch(&p, SVG), SVG);
    }

    #[test]
    fn an_untouched_document_comes_back_byte_for_byte() {
        let svg = "<?xml version=\"1.0\"?>\n<svg a='1'>\n  <path d=\"M0\n0\"/>\n</svg>\n";
        assert_eq!(patch(&SvgPatcher::new().replace("fill", "#000"), svg), svg);
    }
}

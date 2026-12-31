//! GroupHeader (Jewel's `GroupHeader.kt`, styled by `theme.group_header`): a section title followed
//! by a divider that fills the rest of the row, with optional components before and after.
//!
//! As in Jewel, the row centres its children vertically and spaces them by the style's indent. A
//! start component sits in a 16-point square, and an end component in a row 16 points high. The
//! title uses the default text style; a disabled header greys only its divider, not its title,
//! because Jewel's `enabled` reaches only the divider's colour.
use super::divider::{DividerLook, Orientation, divider_with};
use super::Theme;
use rune::{El, row, text};

/// A Jewel `GroupHeader` with the title `label`, and optional `start` and `end` components.
pub fn group_header(t: &Theme, label: impl Into<super::Label>, enabled: bool, start: Option<El>, end: Option<El>) -> El {
    let label = label.into();
    let style = &t.group_header;
    let color = if enabled { style.colors.divider } else { style.colors.divider_disabled };
    let line = divider_with(t, Orientation::Horizontal,
        DividerLook { color: Some(color), thickness: Some(style.metrics.divider_thickness), start_indent: Some(0.0) }).grow(1.0);
    let mut r = row().w_full().gap(style.metrics.indent).center_y();
    if let Some(s) = start { r = r.child(row().size(16.0, 16.0).child(s)); }
    r = r.child(text(label).font(t.body()).rounded_lines().text_box_trim(rune::TextBoxTrim::Both).text_box_edge(rune::TextBoxOver::Content, rune::TextBoxUnder::Content).color(t.content_color)).child(line);
    if let Some(e) = end { r = r.child(row().h(16.0).center_y().child(e)); }
    r
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_group_header_takes_the_themes_divider_colours_and_indent() {
        let (l, d) = (Theme::light(), Theme::dark());
        assert_eq!(l.group_header.colors.divider, l.palette.gray(12));
        assert_eq!(d.group_header.colors.divider, d.palette.gray(3));
        assert_eq!(d.group_header.colors.divider_disabled, d.palette.gray(3));
        assert_eq!(l.group_header.metrics.indent, 8.0);
        assert_eq!(l.group_header.metrics.divider_thickness, 1.0);
    }
}
